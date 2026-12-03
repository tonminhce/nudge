import json, subprocess, os, re, datetime
from urllib.parse import urlparse

HERE = os.path.dirname(os.path.abspath(__file__))
CAP = os.path.join(HERE, "captures")
os.makedirs(os.path.join(CAP, "ref"), exist_ok=True)
os.makedirs(os.path.join(CAP, "port"), exist_ok=True)

REF = json.load(open(os.environ.get("REF_TOKEN_FILE", "/tmp/ref-token-creds.json")))
rp = urlparse(REF['origin'])
REF_BASE = f"{rp.scheme}://{rp.hostname}:{rp.port}"
REF_HOST = rp.netloc
REF_TOKEN = REF['token']
PORT_BASE = os.environ.get("PORT_BASE") or os.environ.get("PORT_ORIGIN") or "http://127.0.0.1:3000"
PORT_TOKEN_FILE = os.environ.get("PORT_TOKEN_FILE", "/tmp/nudge-token-differ.json")
PORT_TOKEN = json.load(open(PORT_TOKEN_FILE)).get("token")


def sh(cmd):
    return subprocess.run(cmd, capture_output=True, text=True).stdout.strip()


def listening_binary(base):
    port = urlparse(base).port
    if not port:
        return "unknown port"
    pids = sh(["/usr/sbin/lsof", "-nP", "-tiTCP:%d" % port, "-sTCP:LISTEN"]).split()
    if not pids:
        return "nothing listening"
    return "pid %s %s" % (pids[0], sh(["/bin/ps", "-o", "args=", "-p", pids[0]]))


PROVENANCE = {
    "tool": "rust/parity/backend/rest-routes/capture.py",
    "capturedAtUtc": datetime.datetime.now(datetime.timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ"),
    "branch": sh(["git", "-C", HERE, "rev-parse", "--abbrev-ref", "HEAD"]),
    "headSha": sh(["git", "-C", HERE, "rev-parse", "--short", "HEAD"]),
    "reference": {"base": REF_BASE, "hostHeader": REF_HOST, "methods": "GET only",
                  "tokenFile": os.environ.get("REF_TOKEN_FILE", "/tmp/ref-token-creds.json")},
    "port": {
        "base": PORT_BASE,
        "tokenFile": PORT_TOKEN_FILE,
        "servedBy": listening_binary(PORT_BASE),
    },
}
print("tool=%s" % PROVENANCE["tool"])
print("branch=%s head=%s" % (PROVENANCE["branch"], PROVENANCE["headSha"]))
print("port=%s tokenFile=%s binary=%s" % (
    PROVENANCE["port"]["base"], PROVENANCE["port"]["tokenFile"], PROVENANCE["port"]["servedBy"]))
print("reference=%s host=%s" % (PROVENANCE["reference"]["base"], PROVENANCE["reference"]["hostHeader"]))

ROUTES = [
    ("file-bare", "/file"),
    ("file-record-export", "/file/record-export/11111111-1111-1111-1111-111111111111"),
    ("ai-generate-text", "/rest/ai/generate-text"),
    ("openapi-core-rest", "/rest/open-api/core"),
    ("openapi-metadata-rest", "/rest/open-api/metadata"),
    ("openapi-core-plain", "/open-api/core"),
    ("openapi-metadata-plain", "/open-api/metadata"),
]

def sanitize(rawtext, token):
    out = rawtext.replace(token, "<redacted-token>") if token else rawtext
    return re.sub(r"(?im)^set-cookie:.*$", "set-cookie: <redacted>", out)


def raw(base, host, path, token, method="GET"):
    cmd = ["curl", "-sS", "-i", "-X", method, base + path, "--max-time", "30"]
    if host:
        cmd += ["-H", f"Host: {host}"]
    if token:
        cmd += ["-H", f"Authorization: Bearer {token}"]
    return sanitize(subprocess.run(cmd, capture_output=True, text=True).stdout, token)

def parse(rawtext):
    sep = "\r\n\r\n" if "\r\n\r\n" in rawtext else "\n\n"
    if sep in rawtext:
        hdr, body = rawtext.split(sep, 1)
    else:
        hdr, body = rawtext, ""
    lines = hdr.splitlines()
    status = int(re.search(r"\s(\d{3})\b", lines[0]).group(1)) if len(lines) and lines[0].startswith("HTTP") else 0
    def h(name):
        for l in lines:
            if l.lower().startswith(name.lower() + ":"):
                return l.split(":", 1)[1].strip()
        return ""
    keys = []
    ct = h("Content-Type")
    if "json" in ct and body.strip():
        try:
            obj = json.loads(body)
            if isinstance(obj, dict):
                keys = list(obj.keys())
        except Exception:
            pass
    return {"status": status, "content_type": ct, "content_length": h("Content-Length"),
            "body_bytes": len(body.encode("utf8")), "body_chars": len(body),
            "top_keys": keys, "body_head": body[:140]}

summary = {}
for name, path in ROUTES:
    row = {}
    for side, base, host, tok in [("ref", REF_BASE, REF_HOST, REF_TOKEN), ("port", PORT_BASE, None, PORT_TOKEN)]:
        for mode in ["unauth", "authed"]:
            token = None if mode == "unauth" else tok
            r = raw(base, host, path, token)
            fn = f"{name}.{side}.{mode}.txt"
            open(os.path.join(CAP, side, fn), "w").write(r)
            row[f"{side}_{mode}"] = parse(r)
    summary[name] = {"path": path, **row}
    print(f"\n### {name}  {path}")
    for k, v in row.items():
        tk = v["top_keys"][:8]
        print(f"  {k:14} {v['status']} ct={v['content_type'][:34]:34} len={v['body_bytes']:>7} keys={tk} head={v['body_head'][:70]!r}")

summary["_provenance"] = PROVENANCE
json.dump(summary, open(os.path.join(HERE, "SUMMARY.json"), "w"), indent=1, ensure_ascii=False)
print("\nWROTE SUMMARY.json + captures/")
