"""Is the reference's 400 on `POST /metadata` a parse refusal or a validation refusal?

The ledger's one `framing` row is a status-code question: `POST /metadata` with `{}` answers 400 on
the reference and 200 on the port. On the port the decision is at `metadata/api.rs:165`, where a body
that does not deserialize into `GraphqlRequestBody` returns `StatusCode::OK` with a GraphQL validation
error, so the two sides disagree about which layer owns a malformed body.

Four shapes separate the layers, and they are sent to both sides on both planes:

* `{}` - valid JSON, no `query` member. Rejected for the shape of the payload.
* `""` - valid JSON, not an object at all. Cannot reach a document parser.
* `not json` - the body is not parseable, so nothing GraphQL-specific can have run.
* two named operations with no `operationName` - the body parses and the document parses; only
  selection validation can object. If the reference answers 200 here and 400 for the three above,
  its 400 is parse-time.

No document in this file can persist: the two that reach a parser name no mutation root at all, and
the row count is captured around the run anyway. Bodies are printed truncated and never contain a
token.
"""

import json
import os
import subprocess
import time
import urllib.error
import urllib.parse
import urllib.request

WT = "/Users/tonminh-mac/Documents/GitHub/nudge/.worktrees/meta-converge"
REF = "http://127.0.0.1:3001"
REF_TOKEN_FILE = os.environ.get("MC_REF_TOKEN_FILE", "/tmp/mc-av-ref-token.json")
PORT_TOKEN_FILE = "/tmp/mc-ae-port-token.json"

PORT = os.environ.get("MC_PORT_ORIGIN", "http://127.0.0.1:3095")

SHAPES = [
    ("empty-object", b"{}", "raw"),
    ("empty-json-string", b'""', "raw"),
    ("not-json", b'{"query": ', "raw"),
    ("two-operations-no-name",
     json.dumps({"query": "query A{ __typename } query B{ __typename }"}).encode(), "raw"),
]
VALID_READ = json.dumps({"query": "query{ people(first:1){ edges{ node{ id } } } }"}).encode()


def post_raw(base, path, raw, token, host=None, content_type="application/json"):
    req = urllib.request.Request(base + path, data=raw, method="POST")
    req.add_header("Content-Type", content_type)
    req.add_header("Accept", "application/json")
    if host:
        req.add_header("Host", host)
    if token:
        req.add_header("Authorization", "Bearer " + token)
    try:
        with urllib.request.urlopen(req, timeout=40) as resp:
            return resp.status, dict(resp.headers), resp.read()
    except urllib.error.HTTPError as err:
        return err.code, dict(err.headers), err.read()
    except Exception as err:
        return None, {}, ("%s: %s" % (type(err).__name__, err)).encode()


def head(headers, name):
    for key, value in headers.items():
        if key.lower() == name:
            return value
    return None


def shape_of(raw):
    try:
        parsed = json.loads(raw.decode("utf-8", "replace"))
    except Exception:
        return "non-json body"
    if isinstance(parsed, dict) and "errors" in parsed:
        first = (parsed.get("errors") or [{}])[0]
        ext = first.get("extensions") or {}
        return "graphql-envelope errors=%d code=%r message=%r data=%s" % (
            len(parsed.get("errors") or []), ext.get("code"),
            (first.get("message") or "")[:70],
            "null" if parsed.get("data") is None else parsed.get("data"))
    return "http-error-keys=%s body=%r" % (
        sorted(parsed.keys()) if isinstance(parsed, dict) else type(parsed).__name__,
        (raw.decode("utf-8", "replace"))[:110])


def census(base, token, host):
    status, _, body = post_raw(base, "/graphql", VALID_READ, token, host)
    try:
        return "http=%s totalCount=%s" % (
            status, ((json.loads(body).get("data") or {}).get("people") or {}).get("totalCount"))
    except Exception:
        return "http=%s unparsed" % status


ref = json.load(open(REF_TOKEN_FILE))
ref_token = ref["token"]
ref_host = urllib.parse.urlsplit(ref["origin"]).netloc
port_token = json.load(open(PORT_TOKEN_FILE))["token"]

print("CAPTURE_START=%s" % time.strftime("%FT%TZ", time.gmtime()))
print("TIP=%s" % subprocess.run(["git", "-C", WT, "rev-parse", "--short", "HEAD"],
                                capture_output=True, text=True).stdout.strip())
print("healthz_ref=%s healthz_port=%s" % (
    subprocess.run(["curl", "-s", "-o", "/dev/null", "-w", "%{http_code}", REF + "/healthz"],
                   capture_output=True, text=True).stdout.strip(),
    subprocess.run(["curl", "-s", "-o", "/dev/null", "-w", "%{http_code}", PORT + "/healthz"],
                   capture_output=True, text=True).stdout.strip()))
print("census-before ref=%s port=%s" % (
    census(REF, ref_token, ref_host), census(PORT, port_token, None)))

for plane, path in (("metadata", "/metadata"), ("core", "/graphql")):
    for name, raw, _kind in SHAPES:
        for side, base, token, host in (
            ("reference", REF, ref_token, ref_host),
            ("port", PORT, port_token, None),
        ):
            status, headers, body = post_raw(base, path, raw, token, host)
            print("FRAME %s/%s/%s http=%s content-length=%s content-type=%r bytes=%d %s" % (
                plane, side, name, status, head(headers, "content-length"),
                head(headers, "content-type"), len(body), shape_of(body)))

print("census-after ref=%s port=%s" % (
    census(REF, ref_token, ref_host), census(PORT, port_token, None)))
print("CAPTURE_DONE=%s" % time.strftime("%FT%TZ", time.gmtime()))
