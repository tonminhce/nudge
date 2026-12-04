"""Two-sided framing probe for ledger #281 Cause 1 (method-mismatch shape) and
Cause 2 (etag coverage conditions).

Run:  python3 rust/parity/routes-framing-281/probe.py
Env:  REF_TOKEN_FILE (default /tmp/rd-ref-token.json), PORT_BASE, PORT_TOKEN_FILE

Every leg is uncredentialed and body-less, so no leg can write: the method-mismatch legs answer
before any handler runs, and the control legs are GET/HEAD/OPTIONS. The people/companies
totalCount guard around the battery is the persistence check.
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

V4 = "a2d3a72a-ef7e-4bd4-948d-66bab379e0cc"

LEGS = [
    ("c1-post-healthz", "POST", "/healthz"),
    ("c1-put-healthz", "PUT", "/healthz"),
    ("c1-delete-healthz", "DELETE", "/healthz"),
    ("c1-options-healthz", "OPTIONS", "/healthz"),
    ("c2-get-healthz", "GET", "/healthz"),
    ("c2-head-healthz", "HEAD", "/healthz"),
    ("c1-post-apps-authorize", "POST", "/auth/apps/authorize"),
    ("c1-options-apps-authorize", "OPTIONS", "/auth/apps/authorize"),
    ("c1-get-oauth-introspect", "GET", "/oauth/introspect"),
    ("c1-options-oauth-introspect", "OPTIONS", "/oauth/introspect"),
    ("c1-post-oauth-introspect", "POST", "/oauth/introspect"),
    ("c1-post-emailing-unsubscribe", "POST", "/emailing/unsubscribe"),
    ("c2-get-emailing-unsubscribe", "GET", "/emailing/unsubscribe"),
    ("c1-post-api-catalog", "POST", "/.well-known/api-catalog"),
    ("c2-get-api-catalog", "GET", "/.well-known/api-catalog"),
    ("c2-get-openapi-core", "GET", "/rest/open-api/core"),
    ("c1-post-graphql", "POST", "/graphql"),
    ("c1-delete-graphql", "DELETE", "/graphql"),
    ("c2-get-graphql", "GET", "/graphql"),
    ("c2-get-metadata", "GET", "/metadata"),
    ("c1-post-metadata", "POST", "/metadata"),
    ("c1-put-metadata", "PUT", "/metadata"),
    ("c2-get-file-avatar", "GET", f"/file/avatar/{V4}"),
    ("c2-get-nope-record-export", "GET", f"/file/record-export/{V4}"),
    ("c2-get-frontend-nope", "GET", "/nope-frontend-xyz"),
    ("c2-get-people-unauth", "GET", "/rest/people"),
    ("c2-conditional-304", "GET", "/healthz"),
    ("c2-bare-json-accept", "GET", "/healthz"),
    ("c2-problem-json-accept", "GET", "/healthz"),
]

GUARD = ["/rest/people?limit=1", "/rest/companies?limit=1"]

ACCEPT_LEGS = {
    "c2-bare-json-accept": "application/json",
    "c2-problem-json-accept": "application/problem+json",
}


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


def raw(base, host, path, method="GET", token=None, extra=None):
    cmd = ["curl", "-sS", "-i", "-X", method, base + path, "--max-time", "30"]
    if host:
        cmd += ["-H", f"Host: {host}"]
    for header in extra or []:
        cmd += ["-H", header]
    if token:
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

    headers = {}
    for line in lines[1:]:
        if ":" in line:
            name, value = line.split(":", 1)
            headers[name.strip().lower()] = value.strip()
    return {
        "status": status,
        "headers": headers,
        "content_type": headers.get("content-type", ""),
        "etag": headers.get("etag", ""),
        "allow": headers.get("allow", ""),
        "declared_content_length": headers.get("content-length", ""),
        "body_bytes": len(body.encode("utf8")),
        "body": body.strip()[:200],
        "header_order": [line.split(":", 1)[0].strip().lower() for line in lines[1:] if ":" in line],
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
    return None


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
        found = find_record_count(json.loads(body))
    except ValueError:
        return f"unparsed status={status} bytes={len(body)}"
    return found if found is not None else f"no totalCount status={status}"


ref_host = REF_ORIGIN.split("://", 1)[1]
stamp = datetime.datetime.now(datetime.timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ")
branch = sh(["git", "rev-parse", "--abbrev-ref", "HEAD"])
head = sh(["git", "rev-parse", "HEAD"])
head_short = sh(["git", "rev-parse", "--short", "HEAD"])
dirty = bool(sh(["git", "status", "--porcelain", "crates/server/src/routes/mod.rs",
                 "crates/server/src/routes/json_etag.rs",
                 "crates/server/src/routes/json_charset.rs"]))

print(f"tool=rust/parity/routes-framing-281/probe.py")
print(f"measuredAt={stamp}")
print(f"branch={branch} head={head_short} productFilesDirty={str(dirty).lower()}")
print(f"ref=127.0.0.1:3001 host={ref_host}")
print(f"port={PORT_BASE or 'not probed'} binary={listening_binary(PORT_BASE) if PORT_BASE else 'n/a'}")

sides = [("ref", "http://127.0.0.1:3001", ref_host, REF_TOKEN)]
if PORT_BASE:
    sides.append(("port", PORT_BASE, None, PORT_TOKEN))

for side in ("ref", "port"):
    os.makedirs(os.path.join(CAP, side), exist_ok=True)

results = {}
guard = {}
for side, base, host, tok in sides:
    rows = []
    before = {path: total_count(base, host, tok, path) for path in GUARD}
    tag_seed = ""
    for name, method, path in LEGS:
        extra = []
        if name in ACCEPT_LEGS:
            extra.append(f"Accept: {ACCEPT_LEGS[name]}")
        if name == "c2-conditional-304" and tag_seed:
            extra.append(f"If-None-Match: {tag_seed}")
        text = raw(base, host, path, method, None, extra)
        open(os.path.join(CAP, side, f"{name}.txt"), "w").write(text)
        row = {"name": name, "method": method, "path": path, "extraHeaders": extra, **parse(text)}
        if name == "c2-get-healthz":
            tag_seed = row["etag"]
        rows.append(row)
        print(f"  {side:4} {method:7} {path:34} -> {row['status']} ct={row['content_type'][:36]:36} "
              f"etag={'YES' if row['etag'] else 'no ':3} allow={row['allow'][:12]:12} "
              f"len={row['declared_content_length'] or '-':>5} body={row['body_bytes']:>5} "
              f"msg={row['body'][:64]!r}")
    after = {path: total_count(base, host, tok, path) for path in GUARD}
    guard[side] = {"before": before, "after": after}
    results[side] = rows

print("\nrow-count guard (uncredentialed legs cannot resolve these, value must be a parsed int):")
guard_ok = True
for side, counts in guard.items():
    for path in GUARD:
        value = counts["before"][path]
        counted = isinstance(value, int)
        same = value == counts["after"][path]
        guard_ok = guard_ok and counted and same
        print(f"  {side:4} {path:26} {value} -> {counts['after'][path]}  "
              f"{'OK' if counted and same else 'NOT-COUNTED' if not counted else 'CHANGED'}")

summary = {
    "measuredAt": stamp,
    "portGitSha": head,
    "portGitBranch": branch,
    "productFilesDirtyAtCapture": dirty,
    "provenance": {
        "tool": "rust/parity/routes-framing-281/probe.py",
        "reference": {"base": "http://127.0.0.1:3001", "hostHeader": ref_host,
                      "methods": "GET/HEAD/OPTIONS + non-idempotent mismatches, no bodies, no credentials",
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
