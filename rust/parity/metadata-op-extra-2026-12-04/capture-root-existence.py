"""Per-root existence probe that cannot write a row, plus the search/abort equivalents.

Every mutation leg omits its required arguments: the reference answers a missing-argument validation
error, which proves the root is declared, and nothing is persisted. A root that is not declared answers
"Cannot query field" instead, which is the other half of the answer. The record census runs before and
after because the coordinator asked for it, even though no leg in this file can write.

Equivalents for the two genuinely port-only roots are captured from the reference metadata plane:
`commandMenuItems`, `query` and `objectRecordCounts` are the roots a record-search request could plausibly
live behind, and the upload family is listed in full so the absence of an abort counterpart is shown by
enumeration rather than asserted.
"""

import json
import urllib.error
import urllib.parse
import urllib.request

REF = "http://127.0.0.1:3001"
PORT = "http://127.0.0.1:3095"
REF_TOKEN = json.load(open("/tmp/mc-ae-ref-token.json"))
PORT_TOKEN = json.load(open("/tmp/mc-ae-port-token.json"))["token"]
REF_HOST = urllib.parse.urlsplit(REF_TOKEN["origin"]).netloc

LEGS = (
    ("currentWorkspace", "query{ currentWorkspace { id } }"),
    ("recordPermissions", "query{ recordPermissions { id } }"),
    ("search", "query{ search { edges { node { id } } } }"),
    ("completeFileUpload", "mutation{ completeFileUpload { id } }"),
    ("createFileUpload", "mutation{ createFileUpload { fileId } }"),
    ("abortFileUpload", "mutation{ abortFileUpload }"),
)

CENSUS = "query{ objectRecordCounts { totalCount } }"
EQUIV = (
    "query{ __schema{ queryType{ fields{ name args{ name type{ kind name ofType{ kind name } } }"
    " type{ kind name ofType{ kind name } } } } } }"
)
EQUIV_NAMES = ("commandMenuItems", "commandMenuItem", "query", "objectRecordCounts", "recordPermissions")


def gql(base, path, token, host, query):
    headers = {"Content-Type": "application/json", "Origin": base, "Authorization": "Bearer " + token}
    if host:
        headers["Host"] = host
    req = urllib.request.Request(
        base + path, data=json.dumps({"query": query}).encode(), headers=headers, method="POST"
    )
    try:
        with urllib.request.urlopen(req, timeout=90) as resp:
            return resp.status, resp.read(1200).decode("utf-8", "replace")
    except urllib.error.HTTPError as err:
        return err.code, err.read(1200).decode("utf-8", "replace")


def brief(raw):
    try:
        data = json.loads(raw)
    except ValueError:
        return "nonjson:" + raw[:90].replace("\n", " ")
    errs = data.get("errors")
    if errs:
        first = errs[0]
        code = (first.get("extensions") or {}).get("code")
        return "errors=%d code=%s msg=%s" % (len(errs), code, first.get("message", "")[:110])
    return "data:" + json.dumps(data.get("data"))[:110]


print("CENSUS before ref /graphql %s" % brief(gql(REF, "/graphql", REF_TOKEN["token"], REF_HOST, CENSUS)[1]))
for name, query in LEGS:
    for label, base, path, token, host in (
        ("ref /metadata", REF, "/metadata", REF_TOKEN["token"], REF_HOST),
        ("ref /graphql ", REF, "/graphql", REF_TOKEN["token"], REF_HOST),
        ("port /metadata", PORT, "/metadata", PORT_TOKEN, None),
        ("port /graphql ", PORT, "/graphql", PORT_TOKEN, None),
    ):
        status, raw = gql(base, path, token, host, query)
        print("ROOT %-18s %-14s http=%s %s" % (name, label, status, brief(raw)))
print("CENSUS after  ref /graphql %s" % brief(gql(REF, "/graphql", REF_TOKEN["token"], REF_HOST, CENSUS)[1]))

for label, base, path, token, host in (
    ("ref ", REF, "/metadata", REF_TOKEN["token"], REF_HOST),
    ("port", PORT, "/graphql", PORT_TOKEN, None),
):
    status, raw = gql(base, path, token, host, EQUIV)
    try:
        data = json.loads(raw)
    except ValueError:
        print("EQUIV %s %s unparsable http=%s %s" % (label, path, status, raw[:120]))
        continue
    fields = ((data.get("data") or {}).get("__schema") or {}).get("queryType", {}).get("fields", [])
    for f in fields:
        if f["name"] in EQUIV_NAMES:
            args = ", ".join(
                "%s:%s%s"
                % (
                    a["name"],
                    (a.get("type") or {}).get("name") or ((a.get("type") or {}).get("ofType") or {}).get("name") or "?",
                    "",
                )
                for a in (f.get("args") or [])
            )
            t = f.get("type") or {}
            print(
                "EQUIV %s %s %s(%s) -> %s"
                % (label, path, f["name"], args, t.get("name") or (t.get("ofType") or {}).get("name") or t.get("kind"))
            )
