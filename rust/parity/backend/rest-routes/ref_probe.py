import json, subprocess, os, sys

REF = json.load(open('/tmp/ref-token-creds.json'))
origin = REF['origin']
token = REF['token']
from urllib.parse import urlparse
p = urlparse(origin)
host = p.hostname
port = p.port
scheme = p.scheme
base = f"{scheme}://{host}:{port}"
hosthdr = p.netloc

# paths to probe: (path, comment)
cases = [
    ("/file", "bare file base"),
    ("/file/record-export/11111111-1111-1111-1111-111111111111", "record-export sub"),
    ("/file/avatar/11111111-1111-1111-1111-111111111111", "file-by-id sub"),
    ("/rest/ai/generate-text", "ai generate-text"),
    ("/rest/open-api/core", "openapi core"),
    ("/rest/open-api/metadata", "openapi metadata"),
]

def probe(path, authed):
    cmd = ["curl", "-sS", "-i", "-X", "GET", base + path,
           "-H", f"Host: {hosthdr}",
           "--max-time", "20"]
    if authed:
        cmd += ["-H", f"Authorization: Bearer <redacted>}"]
    out = subprocess.run(cmd, capture_output=True, text=True)
    return out.stdout

results = {}
for path, comment in cases:
    entry = {"comment": comment}
    for authed in (False, True):
        raw = probe(path, authed)
        # split headers/body on first blank line
        if "\r\n\r\n" in raw:
            hdr, body = raw.split("\r\n\r\n", 1)
        elif "\n\n" in raw:
            hdr, body = raw.split("\n\n", 1)
        else:
            hdr, body = raw, ""
        status_line = hdr.splitlines()[0] if hdr else ""
        ct = ""
        cl = ""
        for line in hdr.splitlines():
            if line.lower().startswith("content-type:"):
                ct = line.split(":", 1)[1].strip()
            if line.lower().startswith("content-length:"):
                cl = line.split(":", 1)[1].strip()
        key = "authed" if authed else "unauth"
        entry[key] = {
            "status_line": status_line,
            "content_type": ct,
            "content_length": cl,
            "body_head": body[:600],
            "body_len": len(body),
        }
        # save full raw to file
        fn = f"ref_{path.strip('/').replace('/','_')}_{key}.txt"
        open(os.path.join(os.path.dirname(__file__), fn), "w").write(raw)
    results[path] = entry
    print(f"=== {path} ({comment}) ===")
    for k in ("unauth", "authed"):
        e = entry[k]
        print(f"  [{k}] {e['status_line']} | ct={e['content_type']} | cl={e['content_length']} | len={e['body_len']}")
        print(f"      body_head={e['body_head'][:200]!r}")

print("\nDONE")
