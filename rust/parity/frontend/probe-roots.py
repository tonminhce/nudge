import json
import os
import subprocess
import sys

PLANES = {
    "port": {
        "base": os.environ.get("STUB_PORT_ORIGIN", "http://127.0.0.1:3077"),
        "token": os.environ.get("STUB_PORT_TOKEN_FILE", "/tmp/stub-3077-token.json"),
    },
    "ref": {
        "base": os.environ.get(
            "STUB_REF_ORIGIN", "http://ws-17jjf9u2w16ju9hkk0noxopgi.localhost:3001"
        ),
        "token": os.environ.get("STUB_REF_TOKEN_FILE", "/tmp/nudge-stub-ref-token.json"),
    },
}


def run(base, token, plane, query):
    body = json.dumps({"query": query})
    proc = subprocess.run(
        ["curl", "-s", "--max-time", "30", base + plane,
         "-H", "content-type: application/json",
         "-H", "origin: " + base,
         "-H", "authorization: Bearer " + token,
         "-d", body],
        capture_output=True, text=True,
    )
    if proc.returncode != 0:
        return "curl-error " + proc.stderr[:160]
    out = proc.stdout.strip()
    if not out:
        return "empty-response rc=%s" % proc.returncode
    try:
        parsed = json.loads(out)
    except json.JSONDecodeError:
        return "non-json " + out[:160]
    if parsed.get("errors"):
        return "ERRORS " + json.dumps(parsed["errors"])[:260]
    return "DATA " + json.dumps(parsed.get("data"))[:260]


if __name__ == "__main__":
    side = sys.argv[1]
    plane = sys.argv[2]
    queries = sys.argv[3:]
    cfg = PLANES[side]
    token = json.load(open(cfg["token"]))["token"]
    for query in queries:
        print("###", side, plane, query[:70])
        print("   ", run(cfg["base"], token, plane, query))
