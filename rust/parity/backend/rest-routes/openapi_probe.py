"""Two-sided capture of the four OpenAPI document legs.

Run:  PORT_ORIGIN=http://127.0.0.1:3055 PORT_TOKEN_FILE=/tmp/nudge-token-rest-routes.json \
        REF_TOKEN_FILE=/tmp/rest-routes-ref-token.json \
        python3 rust/parity/backend/rest-routes/openapi_probe.py

Prints, per leg: status line, content-type, declared Content-Length, observed body bytes and characters,
and the top-level JSON keys. The closure condition for the two `/rest/open-api/*` rows is the authed port
leg answering 200 with `application/json; charset=utf-8` and the reference's top-level key set.
"""

import json, subprocess, os
from urllib.parse import urlparse

REF_FILE = os.environ.get("REF_TOKEN_FILE", "/tmp/rest-routes-ref-token.json")
REF = json.load(open(REF_FILE))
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


print("tool=rust/parity/backend/rest-routes/openapi_probe.py port=%s portTokenFile=%s refTokenFile=%s binary=%s" % (
    PORT_ORIGIN, os.environ.get("PORT_TOKEN_FILE", "/tmp/nudge-token-differ.json"), REF_FILE,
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
    elif "\n\n" in raw:
        hdr, body = raw.split("\n\n", 1)
    else:
        hdr, body = raw, ""
    lines = hdr.splitlines()
    status = lines[0] if lines else ""

    def header(name):
        for line in lines:
            if line.lower().startswith(name.lower() + ":"):
                return line.split(":", 1)[1].strip()
        return ""

    keys = []
    try:
        obj = json.loads(body)
        if isinstance(obj, dict):
            keys = list(obj.keys())
    except Exception:
        pass
    return status, header("content-type"), header("content-length"), len(body.encode("utf8")), keys


for path in paths:
    print(f"\n===== {path} =====")
    for label, base, host, tok in [
        ("REF-unauth", ref_base, ref_host, None),
        ("REF-authed", ref_base, ref_host, ref_token),
        ("PORT-unauth", PORT_ORIGIN, None, None),
        ("PORT-authed", PORT_ORIGIN, None, port_token),
    ]:
        st, ct, cl, ln, keys = summarize(probe(base, host, path, tok))
        print(f"  {label:12} {st} | ct={ct} | declaredCL={cl or 'none'} bytes={ln} | keys={keys}")
