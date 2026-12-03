"""Two-sided REST wire probe for ledger rows #251 (core-path dispatch order) and
#252 (/file/record-export refusal message + envelope key order).

Run:  python3 rust/parity/rest-dispatch/probe.py
Env:  REF_TOKEN_FILE (default /tmp/rd-ref-token.json)
      PORT_BASE, PORT_TOKEN_FILE (port leg skipped when PORT_BASE is unset)

Every probe is read-only by construction: GET on shapes that cannot resolve to a record, plus
POST/PUT/DELETE on `/rest/open-api/core`, whose trailing segment is rejected as a UUID before any
object lookup. The people/companies totalCount printed around the battery is the persistence guard.
"""

import datetime
import json
import os
import re
import subprocess
import sys
from urllib.parse import urlparse

HERE = os.path.dirname(os.path.abspath(__file__))
CAP = os.path.join(HERE, os.environ.get("CAPTURE_DIR", "captures"))
SUMMARY = os.path.join(HERE, os.environ.get("SUMMARY_NAME", "SUMMARY.json"))

REF_CREDS = json.load(open(os.environ.get("REF_TOKEN_FILE", "/tmp/rd-ref-token.json")))
REF_ORIGIN = REF_CREDS["origin"]
REF_TOKEN = REF_CREDS["token"]
PORT_BASE = os.environ.get("PORT_BASE")
PORT_TOKEN_FILE = os.environ.get("PORT_TOKEN_FILE", "/tmp/nudge-token-rest-dispatch.json")
PORT_TOKEN = None
if PORT_BASE and os.path.exists(PORT_TOKEN_FILE):
    PORT_TOKEN = json.load(open(PORT_TOKEN_FILE)).get("token")

V1 = "11111111-1111-1111-1111-111111111111"
V4 = "a2d3a72a-ef7e-4bd4-948d-66bab379e0cc"

LEGS = [
    ("251-get-ai-generate-text", "GET", "/rest/ai/generate-text"),
    ("251-get-openapi-nope", "GET", "/rest/open-api/nope"),
    ("251-get-openapi-core", "GET", "/rest/open-api/core"),
    ("251-post-openapi-core", "POST", "/rest/open-api/core"),
    ("251-put-openapi-core", "PUT", "/rest/open-api/core"),
    ("251-delete-openapi-core", "DELETE", "/rest/open-api/core"),
    ("251-get-nope-deep-path", "GET", "/rest/nope/deep/path"),
    ("251-get-people-nope", "GET", "/rest/people/nope"),
    ("251-get-nope-v1", "GET", f"/rest/nope/{V1}"),
    ("251-get-people-v1", "GET", f"/rest/people/{V1}"),
    ("251-get-people-v4", "GET", f"/rest/people/{V4}"),
    ("251-get-nope-v4", "GET", f"/rest/nope/{V4}"),
    ("251-get-bare-rest", "GET", "/rest"),
    ("251-get-bare-rest-slash", "GET", "/rest/"),
    ("251-get-batch-companies", "GET", "/rest/batch/companies"),
    ("251-get-batch-companies-id", "GET", f"/rest/batch/companies/{V4}"),
    ("251-get-batch-nope", "GET", "/rest/batch/nope"),
    ("251-get-people-trailing-slash", "GET", "/rest/people/"),
    ("251-patch-people-restore-shape", "PATCH", "/rest/people/not-a-uuid/restore"),
    ("280-get-companies-batch", "GET", "/rest/companies/batch"),
    ("280-get-batch-bare", "GET", "/rest/batch"),
    ("280-get-batch-people", "GET", "/rest/batch/people"),
    ("252-file-record-export-unauth", "GET", f"/file/record-export/{V4}"),
    ("252-file-record-export-garbage", "GET", f"/file/record-export/{V4}"),
    ("252-file-record-export-authed", "GET", f"/file/record-export/{V4}"),
    ("252-file-record-export-authed-badtok", "GET", f"/file/record-export/{V4}?token=not-a-token"),
    ("252-file-record-export-authed-v1", "GET", f"/file/record-export/{V1}"),
    ("252-file-record-export-authed-badid", "GET", "/file/record-export/not-a-uuid"),
    ("252-file-record-export-badid-unauth", "GET", "/file/record-export/not-a-uuid"),
    ("252-file-record-export-token-unauth", "GET", f"/file/record-export/{V4}?token=not-a-token"),
    ("252-file-bare", "GET", "/file"),
    ("252-file-avatar-unauth", "GET", f"/file/avatar/{V4}"),
]

GUARD = ["/rest/people?limit=1", "/rest/companies?limit=1"]


def sh(cmd):
    return subprocess.run(cmd, capture_output=True, text=True,
                       cwd=os.path.dirname(os.path.dirname(HERE))).stdout.strip()


def listening_binary(base):
    port = urlparse(base).port
    if not port:
        return "unknown port"
    pids = sh(["/usr/sbin/lsof", "-nP", "-tiTCP:%d" % int(port), "-sTCP:LISTEN"]).split()
    if not pids:
        return "nothing listening"
    return "pid %s %s" % (pids[0], sh(["/bin/ps", "-o", "args=", "-p", pids[0]]))


def sanitize(rawtext, token):
    out = rawtext.replace(token, "<redacted-token>") if token else rawtext
    return re.sub(r"(?im)^set-cookie:.*$", "set-cookie: <redacted>", out)


def raw(base, host, path, token, method="GET"):
    cmd = ["curl", "-sS", "-i", "-X", method, base + path, "--max-time", "30"]
    if host:
        cmd += ["-H", f"Host: {host}"]
    if method in ("POST", "PUT", "PATCH", "DELETE"):
        cmd += ["-H", "Content-Type: application/json", "--data", '{"__rdProbe":1}']
    if token is not None and token != "":
        cmd += ["-H", f"Authorization: Bearer {token}"]
    return sanitize(subprocess.run(cmd, capture_output=True, text=True).stdout, token)


def parse(rawtext):
    sep = "\r\n\r\n" if "\r\n\r\n" in rawtext else "\n\n"
    hdr, body = rawtext.split(sep, 1) if sep in rawtext else (rawtext, "")
    lines = hdr.splitlines()
    status = 0
    if lines and lines[0].startswith("HTTP"):
        found = re.search(r"\s(\d{3})\b", lines[0])
        status = int(found.group(1)) if found else 0

    def header(name):
        for line in lines:
            if line.lower().startswith(name.lower() + ":"):
                return line.split(":", 1)[1].strip()
        return ""

    keys = []
    content_type = header("Content-Type")
    if "json" in content_type and body.strip():
        try:
            obj = json.loads(body)
            if isinstance(obj, dict):
                keys = list(obj.keys())
        except ValueError:
            pass
    return {
        "status": status,
        "content_type": content_type,
        "declared_content_length": header("Content-Length"),
        "body_bytes": len(body.encode("utf8")),
        "top_keys": keys,
        "body": body.strip()[:400],
    }


def find_record_count(node):
    if isinstance(node, dict):
        total = node.get("totalCount")
        if isinstance(total, int):
            return total
        for value in node.values():
            found = find_record_count(value)
            if found is not None:
                return found
    elif isinstance(node, list):
        for value in node:
            found = find_record_count(value)
            if found is not None:
                return found
    elif isinstance(node, str):
        try:
            return find_record_count(json.loads(node))
        except ValueError:
            return None
    return None


def list_length(node):
    if isinstance(node, dict):
        return max((list_length(value) for value in node.values()), default=0)
    if isinstance(node, list):
        return max([len(node)] + [list_length(value) for value in node])
    return 0


def total_count(base, host, token, path):
    cmd = ["curl", "-sS", "-i", "-X", "GET", base + path, "--max-time", "30", "--compressed"]
    if host:
        cmd += ["-H", f"Host: {host}"]
    if token:
        cmd += ["-H", f"Authorization: Bearer {token}"]
    text = subprocess.run(cmd, capture_output=True, text=True).stdout
    sep = "\r\n\r\n" if "\r\n\r\n" in text else "\n\n"
    hdr, body = text.split(sep, 1) if sep in text else (text, "")
    status = re.search(r"\s(\d{3})\b", hdr.splitlines()[0] if hdr else "").group(1)
    try:
        parsed = json.loads(body)
    except ValueError:
        return f"unparsed status={status} bytes={len(body)}"
    found = find_record_count(parsed)
    if found is None:
        return f"nodes={list_length(parsed)} status={status}"
    return found


ref_host = REF_ORIGIN.split("://", 1)[1]
stamp = datetime.datetime.now(datetime.timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ")
branch = sh(["git", "rev-parse", "--abbrev-ref", "HEAD"])
head = sh(["git", "rev-parse", "HEAD"])
head_short = sh(["git", "rev-parse", "--short", "HEAD"])
dirty = bool(sh(["git", "status", "--porcelain", "crates/server/src/query/entry/rest.rs",
                 "crates/server/src/file/mod.rs"]))

print(f"tool=rust/parity/rest-dispatch/probe.py")
print(f"measuredAt={stamp}")
print(f"branch={branch} head={head_short} productFilesDirty={str(dirty).lower()}")
print(f"ref=127.0.0.1:3001 host={ref_host} tokenFile={os.environ.get('REF_TOKEN_FILE', '/tmp/rd-ref-token.json')}")
print(f"port={PORT_BASE or 'not probed'} binary={listening_binary(PORT_BASE) if PORT_BASE else 'n/a'}")

sides = [("ref", "http://127.0.0.1:3001", ref_host, REF_TOKEN)]
if PORT_BASE:
    sides.append(("port", PORT_BASE, None, PORT_TOKEN))

for side in ("ref", "port"):
    os.makedirs(os.path.join(CAP, side), exist_ok=True)

results = {}
guard = {}
for side, base, host, tok in sides:
    if not tok and side == "port" and PORT_TOKEN is None:
        print(f"  skipping {side} leg: no token file at {PORT_TOKEN_FILE}")
        continue
    rows = []
    before = {path: total_count(base, host, tok, path) for path in GUARD}
    for name, method, path in LEGS:
        credential = tok
        if name.endswith("-unauth"):
            credential = ""
        elif name.endswith("-garbage"):
            credential = "garbage-not-a-jwt"
        text = raw(base, host, path, credential, method)
        open(os.path.join(CAP, side, f"{name}.txt"), "w").write(text)
        row = {"name": name, "method": method, "path": path, **parse(text)}
        rows.append(row)
        print(f"  {side:4} {method:6} {path:52} -> {row['status']} "
              f"bytes={row['body_bytes']:>4} keys={row['top_keys'][:4]} body={row['body'][:120]!r}")
    after = {path: total_count(base, host, tok, path) for path in GUARD}
    guard[side] = {"before": before, "after": after}
    results[side] = rows

print("\nrow-count guard (must be a parsed totalCount, equal before/after):")
guard_ok = True
for side, counts in guard.items():
    for path in GUARD:
        before_value = counts["before"][path]
        counted = isinstance(before_value, int)
        same = before_value == counts["after"][path]
        guard_ok = guard_ok and counted and same
        label = "OK" if counted and same else ("NOT-COUNTED" if not counted else "CHANGED")
        print(f"  {side:4} {path:26} {before_value} -> {counts['after'][path]}  {label}")

summary = {
    "measuredAt": stamp,
    "portGitSha": head,
    "portGitBranch": branch,
    "productFilesDirtyAtCapture": dirty,
    "provenance": {
        "tool": "rust/parity/rest-dispatch/probe.py",
        "reference": {"base": "http://127.0.0.1:3001", "hostHeader": ref_host,
                      "methods": "GET + non-resolvable POST/PUT/DELETE",
                      "tokenFile": os.environ.get("REF_TOKEN_FILE", "/tmp/rd-ref-token.json")},
        "port": {"base": PORT_BASE, "servedBy": listening_binary(PORT_BASE) if PORT_BASE else None,
                 "tokenFile": PORT_TOKEN_FILE if PORT_BASE else None},
    },
    "nodeCountGuard": guard,
    "nodeCountGuardHeld": guard_ok,
    "rows": results,
}
json.dump(summary, open(SUMMARY, "w"), indent=1, ensure_ascii=False)
print(f"\nWROTE {os.path.relpath(SUMMARY, os.path.dirname(HERE))}")
sys.exit(0 if guard_ok else 5)
