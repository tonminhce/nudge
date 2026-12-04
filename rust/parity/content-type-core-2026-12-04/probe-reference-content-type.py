"""Measure the reference's Content-Type for the five `error-contentType` legs, per plane.

The ledger files all five rows against one anchor (`metadata/api.rs:999`), but every case name in
the row carries the `core/` surface prefix, so the anchor has to be proven before anything is
changed. This probe sends the exact documents `rust/tools/api-surface-diff.py` sends for the same
case names on each plane and prints only the response framing.

Every mutation leg is argument-less, which the core schema rejects at validation time before any
handler runs, and the people row count is captured around the run as an independent counter.
"""

import json
import subprocess
import urllib.error
import urllib.parse
import urllib.request

WT = "/Users/tonminh-mac/Documents/GitHub/nudge/.worktrees/meta-converge"
BASE = "http://127.0.0.1:3001"
TOKEN_FILE = "/tmp/mc-content-type-token.json"

CORE = {
    "unknown-field-under-connection-node": "query{ people(first:1){ edges { node { id bogusZzz } } } }",
    "missing-required-argument": "mutation{ destroyPerson { id } }",
    "typename-alongside-root-field": "query{ __typename people(first:1){ edges{ node{ id } } } }",
    "page-layout-create-bad-payload": "mutation{ createPerson { id } }",
    "page-layout-destroy-bad-payload": "mutation{ destroyPerson { id } }",
}
METADATA = {
    "unknown-field-under-connection-node": "{ objects(paging:{first:1}){ edges{ node{ id bogusZzz } } } }",
    "missing-required-argument": "query{ getPageLayoutWidget { id } }",
    "typename-alongside-root-field": "query{ __typename objects(paging:{first:1}){ edges{ node{ id } } } }",
    "page-layout-create-bad-payload": "mutation{ createPageLayout { id } }",
    "page-layout-destroy-bad-payload": "mutation{ destroyPageLayout { id } }",
}

subprocess.run(
    ["python3", WT + "/rust/tools/mint-reference-token.py", "/tmp/nudge-ref-creds.json", TOKEN_FILE],
    check=True,
    capture_output=True,
)
minted = json.load(open(TOKEN_FILE))
token = minted["token"]
host = urllib.parse.urlsplit(minted["origin"]).netloc


def post(path, document):
    req = urllib.request.Request(
        BASE + path,
        data=json.dumps({"query": document}).encode(),
        method="POST",
    )
    req.add_header("Content-Type", "application/json")
    req.add_header("Accept", "application/json")
    req.add_header("Host", host)
    req.add_header("Authorization", "Bearer " + token)
    try:
        with urllib.request.urlopen(req, timeout=40) as resp:
            return resp.status, dict(resp.headers), resp.read().decode("utf-8", "replace")
    except urllib.error.HTTPError as err:
        return err.code, dict(err.headers), err.read().decode("utf-8", "replace")


def census():
    status, _, body = post("/graphql", "query{ people { totalCount } }")
    try:
        return "http=%s totalCount=%s" % (
            status,
            ((json.loads(body).get("data") or {}).get("people") or {}).get("totalCount"),
        )
    except Exception:
        return "http=%s unparsed=%s" % (status, body[:120])


print("healthz=%s" % subprocess.run(
    ["curl", "-s", "-o", "/dev/null", "-w", "%{http_code}", BASE + "/healthz"],
    capture_output=True, text=True,
).stdout.strip())
print("census-before:", census())
for plane, path, cases in (("core", "/graphql", CORE), ("metadata", "/metadata", METADATA)):
    for name, document in cases.items():
        status, headers, body = post(path, document)
        try:
            parsed = json.loads(body)
            shape = "errors=%d data=%s" % (
                len(parsed.get("errors") or []),
                "null" if parsed.get("data") is None else "object",
            )
            first = (parsed.get("errors") or [{}])[0]
            code = first.get("extensions", {}).get("code") or first.get("extensions", {}).get("code")
            message = (first.get("message") or "")[:60]
        except Exception:
            shape = "non-json bodyLen=%d" % len(body)
            code = ""
            message = body[:60]
        print(
            "LEG %s/%s http=%s content-type=%r transfer=%s bodyLen=%d %s code=%r message=%r"
            % (
                plane,
                name,
                status,
                headers.get("content-type") or headers.get("Content-Type"),
                headers.get("transfer-encoding") or headers.get("Transfer-Encoding"),
                len(body),
                shape,
                code,
                message,
            )
        )
print("census-after:", census())
