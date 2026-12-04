import json
import os
import socket
import subprocess
import sys
import time
import urllib.error
import urllib.parse
import urllib.request

WT = "/Users/tonminh-mac/Documents/GitHub/nudge/.worktrees/rest-dispatch-2"
D = os.path.join(WT, "rust/parity/rest-dispatch-2/export-252-2026-12-04")
BIN = "/tmp/nudge-target-rest-dispatch-2/debug/nudge-server"
PORT = 3057
ORIGIN = "http://127.0.0.1:%d" % PORT
SLOG = "/tmp/rd2/server-%d.log" % PORT
os.makedirs(D, exist_ok=True)

ref_creds = json.load(open("/tmp/nudge-ref-creds.json"))
ref_origin = ref_creds["origin"]
host = urllib.parse.urlsplit(ref_origin).netloc
if host.endswith(".localhost"):
    ref_probe_origin = "http://127.0.0.1:%s" % (host.split(".localhost")[1].lstrip(":") or "3001")
    ref_host_header = host
else:
    parts = host.split(":")
    ref_probe_origin = "http://127.0.0.1:%s" % (parts[1] if len(parts) > 1 else "3001")
    ref_host_header = host
print("REF_PROBE_ORIGIN=%s REF_HOST_HEADER=%s" % (ref_probe_origin, ref_host_header))

env = dict(os.environ)
for line in open("/tmp/nudge-server.env"):
    line = line.strip()
    if line.startswith("export "):
        line = line[len("export "):]
    if "=" in line and not line.startswith("#"):
        k, _, v = line.partition("=")
        env[k.strip()] = v.strip().strip('"').strip("'")
env["NODE_PORT"] = str(PORT)
env["SERVER_URL"] = ORIGIN
env["FRONTEND_URL"] = "http://localhost:%d" % PORT
env["NUDGE_FRONTEND_DIST"] = os.path.join(WT, "rust/crates/front-app/dist")
env["SKIP_MIGRATIONS"] = "true"

proc = subprocess.Popen([BIN], cwd=WT, env=env, stdout=open(SLOG, "w"), stderr=subprocess.STDOUT)
print("SERVER_PID=%d" % proc.pid)


def up():
    with socket.socket() as s:
        s.settimeout(1)
        return s.connect_ex(("127.0.0.1", PORT)) == 0


ready = False
for _ in range(40):
    if proc.poll() is not None:
        break
    if up():
        ready = True
        break
    time.sleep(2)
print("READY=%s" % ready)
if not ready:
    raise SystemExit(5)

subprocess.run([sys.executable, os.path.join(WT, "rust/tools/mint-port-token.py"), ORIGIN,
                "/tmp/rd2/port-token-252.json"], capture_output=True, text=True)
port_token = json.load(open("/tmp/rd2/port-token-252.json"))["token"]
subprocess.run([sys.executable, os.path.join(WT, "rust/tools/mint-reference-token.py"),
                "/tmp/nudge-ref-creds.json", "/tmp/rd2/ref-token-252.json"],
               capture_output=True, text=True)
try:
    ref_token = json.load(open("/tmp/rd2/ref-token-252.json"))["token"]
except Exception as exc:
    ref_token = None
    print("REF_TOKEN_MINT_FAILED=%s" % type(exc).__name__)

EXPORT_ID = "20202020-ef5a-4822-9e08-cf6e4a4dcd6b"
LEGS = (
    ("no-credential-no-token", "/file/record-export/%s" % EXPORT_ID, None),
    ("no-credential-bogus-token", "/file/record-export/%s?token=not-a-token" % EXPORT_ID, None),
    ("no-credential-bad-id", "/file/record-export/not-a-uuid", None),
    ("session-no-token", "/file/record-export/%s" % EXPORT_ID, "session"),
    ("session-bogus-token", "/file/record-export/%s?token=not-a-token" % EXPORT_ID, "session"),
    ("session-bad-id", "/file/record-export/not-a-uuid", "session"),
)


def probe(origin, path, host_header, token):
    headers = {"Accept": "application/json"}
    if host_header:
        headers["Host"] = host_header
    if token:
        headers["Authorization"] = "Bearer " + token
    req = urllib.request.Request(origin + path, headers=headers, method="GET")
    try:
        with urllib.request.urlopen(req, timeout=30) as r:
            return r.status, r.headers.get("content-type"), r.read().decode("utf-8", "replace")
    except urllib.error.HTTPError as e:
        return e.code, e.headers.get("content-type"), (e.read() if e.fp else b"").decode("utf-8", "replace")
    except Exception as exc:
        return 0, None, "%s: %s" % (type(exc).__name__, exc)


def shape(body):
    text = (body or "").strip()
    if not text.startswith("{"):
        return None
    keys, depth, i, n = [], 0, 0, len(text)
    while i < n:
        ch = text[i]
        if ch == '"':
            j = i + 1
            buf = ""
            while j < n:
                if text[j] == "\\":
                    buf += text[j:j + 2]
                    j += 2
                    continue
                if text[j] == '"':
                    break
                buf += text[j]
                j += 1
            k = j + 1
            while k < n and text[k] in " \n\t":
                k += 1
            if depth == 1 and k < n and text[k] == ":":
                keys.append(buf)
            i = j + 1
            continue
        if ch in "{[":
            depth += 1
        elif ch in "}]":
            depth -= 1
        i += 1
    return keys


rows = []
for label, path, cred in LEGS:
    if cred == "session" and ref_token is None:
        rows.append({"label": label, "path": path, "skipped": "no reference credential"})
        print("%-26s SKIPPED (reference token unavailable)" % label)
        continue
    port_tok = port_token if cred == "session" else None
    ref_tok = ref_token if cred == "session" else None
    p_st, p_ct, p_body = probe(ORIGIN, path, None, port_tok)
    r_st, r_ct, r_body = probe(ref_probe_origin, path, ref_host_header, ref_tok)
    rows.append({"label": label, "path": path, "credential": cred or "none",
                 "reference": {"status": r_st, "contentType": r_ct, "body": r_body[:400],
                               "bodyLength": len(r_body), "keyOrder": shape(r_body)},
                 "port": {"status": p_st, "contentType": p_ct, "body": p_body[:400],
                          "bodyLength": len(p_body), "keyOrder": shape(p_body)},
                 "statusAgrees": r_st == p_st, "contentTypeAgrees": r_ct == p_ct,
                 "bodyAgrees": r_body == p_body,
                 "keyOrderAgrees": shape(r_body) == shape(p_body)})
    print("%-26s ref=%s port=%s ctAgree=%s bodyAgree=%s orderAgree=%s"
          % (label, r_st, p_st, r_ct == p_ct, r_body == p_body, shape(r_body) == shape(p_body)))

agree = sum(1 for r in rows if r.get("bodyAgrees"))
scored = [r for r in rows if "statusAgrees" in r]
print("LEGS=%d SCORED=%d BODY_AGREE=%d STATUS_AGREE=%d ORDER_AGREE=%d"
      % (len(rows), len(scored), agree, sum(1 for r in scored if r["statusAgrees"]),
         sum(1 for r in scored if r["keyOrderAgrees"])))
json.dump({"port": PORT, "referenceOrigin": ref_origin, "binary": BIN,
           "tokenFiles": ["/tmp/rd2/port-token-252.json", "/tmp/rd2/ref-token-252.json"],
           "legs": rows,
           "summary": {"legs": len(rows), "scored": len(scored),
                       "statusAgree": sum(1 for r in scored if r["statusAgrees"]),
                       "contentTypeAgree": sum(1 for r in scored if r["contentTypeAgrees"]),
                       "bodyAgree": agree,
                       "keyOrderAgree": sum(1 for r in scored if r["keyOrderAgrees"])},
           "writesIssued": "GET only against both halves; no POST, no mutation, no token minted on the reference beyond its own read-only sign-in tool"},
          open(D + "/capture-252.json", "w"), indent=1, sort_keys=True)
print("WROTE %s/capture-252.json" % D)
proc.terminate()
time.sleep(2)
if proc.poll() is None:
    proc.kill()
print("SERVER_STOPPED_RC=%s" % proc.poll())
