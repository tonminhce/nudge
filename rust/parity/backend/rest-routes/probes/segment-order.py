"""Reference-leg corroboration for ledger task #251 (record-dispatcher segment order).

Run:  python3 rust/parity/backend/rest-routes/probes/segment-order.py
Env:  REF_TOKEN_FILE (default /tmp/rest-routes-ref-token.json)
      PORT_BASE, PORT_TOKEN_FILE (optional; the port leg is skipped when PORT_BASE is unset)

Every probe path is invalid by construction: the first segment is never a record object name
except where a version-4 id is supplied, and the ids used are `11111111-1111-1111-...` (version
nibble 1) and `a2d3a72a-ef7e-4bd4-948d-66bab379e0cc` (a version-4 id that exists in no table). A
GET of a non-existent record cannot persist anything; the people/companies totals printed around
the battery are the persistence guard.
"""

import datetime
import json
import os
import subprocess
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
LANE = os.path.dirname(os.path.dirname(HERE))

REF_CREDS = json.load(open(os.environ.get("REF_TOKEN_FILE", "/tmp/rest-routes-ref-token.json")))
REF_ORIGIN = REF_CREDS["origin"]
REF_TOKEN = REF_CREDS["token"]
PORT_BASE = os.environ.get("PORT_BASE")
PORT_TOKEN = None
if PORT_BASE:
    PORT_TOKEN = json.load(
        open(os.environ.get("PORT_TOKEN_FILE", "/tmp/nudge-token-rest-routes.json"))
    ).get("token")

PATHS = [
    ("GET", "/rest/open-api/nope"),
    ("GET", "/rest/open-api/core"),
    ("GET", "/rest/ai/generate-text"),
    ("GET", "/rest/people/nope"),
    ("GET", "/rest/nope/deep/path"),
    ("GET", "/rest/nope/11111111-1111-1111-1111-111111111111"),
    ("GET", "/rest/people/11111111-1111-1111-1111-111111111111"),
    ("GET", "/rest/people/a2d3a72a-ef7e-4bd4-948d-66bab379e0cc"),
    ("GET", "/rest/nope/a2d3a72a-ef7e-4bd4-948d-66bab379e0cc"),
    ("GET", "/rest/people/11111111-1111-4111-8111-111111111111"),
    ("POST", "/rest/open-api/core"),
    ("PUT", "/rest/open-api/core"),
    ("DELETE", "/rest/open-api/core"),
]

COUNTS = ["/rest/people?limit=1", "/rest/companies?limit=1"]


def request(base, host, path, token, method="GET", body_limit=220):
    cmd = ["curl", "-sS", "-w", "\n%{http_code}\t%{content_type}\t%{size_download}", "-X", method]
    if host:
        cmd += ["-H", f"Host: {host}"]
    if token:
        cmd += ["-H", f"Authorization: Bearer {token}"]
    if method in ("POST", "PUT"):
        cmd += ["-H", "Content-Type: application/json", "--data", '{"__segmentOrderProbe":1}']
    cmd.append(base + path)
    out = subprocess.run(cmd, capture_output=True, text=True).stdout
    head, _, tail = out.rpartition("\n")
    code, ctype, size = (tail.split("\t") + ["", "", ""])[:3]
    return {"method": method, "path": path, "status": int(code or 0),
            "content_type": ctype, "bytes": int(size or 0), "body": head.strip()[:body_limit]}


def ref_host_from(origin):
    return origin.split("://", 1)[1]


def node_count(base, host, token, path):
    r = request(base, host, path, token, body_limit=200000)
    try:
        obj = json.loads(r["body"])
        return obj.get("totalCount", obj.get("node_count"))
    except Exception:
        return f"unparsed status={r['status']} bytes={r['bytes']}"


def port_binary(base):
    if not base:
        return "port not probed (rebuild pending)"
    port = subprocess.run(
        ["/usr/sbin/lsof", "-nP", "-tiTCP:%d" % int(base.rsplit(":", 1)[1]), "-sTCP:LISTEN"],
        capture_output=True, text=True).stdout.split()
    if not port:
        return "nothing listening"
    args = subprocess.run(["/bin/ps", "-o", "args=", "-p", port[0]],
                          capture_output=True, text=True).stdout.strip()
    return f"pid {port[0]} {args}"


def sh(cmd):
    return subprocess.run(cmd, capture_output=True, text=True, cwd=LANE).stdout.strip()


ref_base = "http://127.0.0.1:3001"
ref_host = ref_host_from(REF_ORIGIN)
branch = sh(["git", "rev-parse", "--abbrev-ref", "HEAD"])
head = sh(["git", "rev-parse", "--short", "HEAD"])
stamp = datetime.datetime.now(datetime.timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ")
print(f"tool=rust/parity/backend/rest-routes/probes/segment-order.py capturedAtUtc={stamp}")
print(f"branch={branch} head={head}")
print(f"ref=127.0.0.1:3001 host={ref_host} tokenFile={os.environ.get('REF_TOKEN_FILE', '/tmp/rest-routes-ref-token.json')}")
print(f"port={PORT_BASE or 'not probed'} binary={port_binary(PORT_BASE)}")

sides = [("ref", ref_base, ref_host, REF_TOKEN)]
if PORT_BASE:
    sides.append(("port", PORT_BASE, None, PORT_TOKEN))

results = {}
before = {}
after = {}
for side, base, host, tok in sides:
    before[side] = {p: node_count(base, host, tok, p) for p in COUNTS}
    rows = []
    for method, path in PATHS:
        r = request(base, host, path, tok, method)
        rows.append(r)
        print(f"  {side:4} {method:6} {path:26} -> {r['status']} {r['content_type'][:34]:34} {r['body'][:110]!r}")
    after[side] = {p: node_count(base, host, tok, p) for p in COUNTS}
    results[side] = rows

print("\nrow-count guard (must be equal before/after):")
for side in results:
    for p in COUNTS:
        flag = "OK" if before[side][p] == after[side][p] else "CHANGED"
        print(f"  {side:4} {p:26} {before[side][p]} -> {after[side][p]}  {flag}")

out = {
    "_provenance": {"tool": "rust/parity/backend/rest-routes/probes/segment-order.py",
                    "capturedAtUtc": stamp, "branch": branch, "headSha": head,
                    "reference": {"base": ref_base, "hostHeader": ref_host,
                                  "tokenFile": os.environ.get("REF_TOKEN_FILE",
                                                              "/tmp/rest-routes-ref-token.json")},
                    "port": {"base": PORT_BASE or None, "servedBy": port_binary(PORT_BASE),
                             "tokenFile": os.environ.get("PORT_TOKEN_FILE") if PORT_BASE else None}},
    "nodeCountGuard": {"before": before, "after": after},
    "rows": results,
}
dest = os.path.join(HERE, "segment-order-2026-12-03.json")
json.dump(out, open(dest, "w"), indent=1, ensure_ascii=False)
print(f"\nWROTE {os.path.relpath(dest, os.path.dirname(LANE))}")
sys.exit(0)
