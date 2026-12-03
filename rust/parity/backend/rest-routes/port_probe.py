import json, subprocess, os
from urllib.parse import urlparse

PORT_ORIGIN = os.environ.get("PORT_ORIGIN", "http://127.0.0.1:3000")
PORT_TOKEN_FILE = os.environ.get("PORT_TOKEN_FILE", "/tmp/nudge-token-differ.json")
token = None
try:
    d = json.load(open(PORT_TOKEN_FILE))
    token = d.get('token')
except Exception as e:
    print("token load fail", e)

cases = [
    ("/file", "bare file base"),
    ("/file/record-export/11111111-1111-1111-1111-111111111111", "record-export sub"),
    ("/file/avatar/11111111-1111-1111-1111-111111111111", "file-by-id sub"),
    ("/rest/ai/generate-text", "ai generate-text"),
    ("/rest/open-api/core", "openapi core"),
    ("/rest/open-api/metadata", "openapi metadata"),
]

def probe(path, authed):
    cmd = ["curl", "-sS", "-i", "-X", "GET", PORT_ORIGIN + path, "--max-time", "20"]
    if authed and token:
        cmd += ["-H", f"Authorization: Bearer {token}"]
    out = subprocess.run(cmd, capture_output=True, text=True)
    return out.stdout

for path, comment in cases:
    print(f"=== {path} ({comment}) ===")
    for authed in (False, True):
        raw = probe(path, authed)
        if "\r\n\r\n" in raw:
            hdr, body = raw.split("\r\n\r\n", 1)
        elif "\n\n" in raw:
            hdr, body = raw.split("\n\n", 1)
        else:
            hdr, body = raw, ""
        status_line = hdr.splitlines()[0] if hdr else ""
        ct = ""
        for line in hdr.splitlines():
            if line.lower().startswith("content-type:"):
                ct = line.split(":", 1)[1].strip()
        key = "authed" if authed else "unauth"
        print(f"  [{key}] {status_line} | ct={ct} | len={len(body)} | head={body[:160]!r}")
print("\nDONE")
