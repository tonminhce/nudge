import json, subprocess, os
from urllib.parse import urlparse

REF = json.load(open('/tmp/ref-token-creds.json'))
ref_token = REF['token']
p = urlparse(REF['origin'])
ref_base = f"{p.scheme}://{p.hostname}:{p.port}"
ref_host = p.netloc
port_token = json.load(open(os.environ.get("PORT_TOKEN_FILE", "/tmp/nudge-token-differ.json"))).get("token")
PORT_ORIGIN = os.environ.get("PORT_ORIGIN", "http://127.0.0.1:3000")

paths = ["/open-api/core", "/open-api/metadata", "/rest/open-api/core", "/rest/open-api/metadata"]


def served_by(base):
    port = urlparse(base).port
    if not port:
        return "unknown port"
    pids = subprocess.run(["/usr/sbin/lsof", "-nP", "-tiTCP:%d" % port, "-sTCP:LISTEN"],
                          capture_output=True, text=True).stdout.split()
    if not pids:
        return "nothing listening"
    return "pid %s %s" % (pids[0], subprocess.run(
        ["/bin/ps", "-o", "args=", "-p", pids[0]], capture_output=True, text=True).stdout.strip())


print("tool=rust/parity/backend/rest-routes/openapi_probe.py port=%s tokenFile=%s binary=%s" % (
    PORT_ORIGIN, os.environ.get("PORT_TOKEN_FILE", "/tmp/nudge-token-differ.json"),
    served_by(PORT_ORIGIN)))

def probe(base, hosthdr, path, token):
    cmd = ["curl", "-sS", "-i", "-X", "GET", base + path, "--max-time", "25"]
    if hosthdr:
        cmd += ["-H", f"Host: {hosthdr}"]
    if token:
        cmd += ["-H", f"Authorization: Bearer {token}"]
    return subprocess.run(cmd, capture_output=True, text=True).stdout

def summarize(raw):
    if "\r\n\r\n" in raw:
        hdr, body = raw.split("\r\n\r\n", 1)
    else:
        hdr, body = raw, ""
    status = hdr.splitlines()[0] if hdr else ""
    ct = next((l.split(":",1)[1].strip() for l in hdr.splitlines() if l.lower().startswith("content-type:")), "")
    return status, ct, len(body), body[:120]

for path in paths:
    print(f"\n===== {path} =====")
    for label, base, host, tok in [
        ("REF-unauth", ref_base, ref_host, None),
        ("REF-authed", ref_base, ref_host, ref_token),
        ("PORT-unauth", PORT_ORIGIN, None, None),
        ("PORT-authed", PORT_ORIGIN, None, port_token),
    ]:
        raw = probe(base, host, path, tok)
        st, ct, ln, head = summarize(raw)
        print(f"  {label:12} {st} | ct={ct} | len={ln} | {head!r}")
