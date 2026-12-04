"""Per-root answer for the six `op-extra` rows: what does the reference declare, with which arguments?

The coordinator's ask is "capture the reference's answer to the operation name — 404, or a differently-
named root doing the same job". Everything here is introspection or a read-only count, so no mutation is
sent and nothing can persist: the `totalCount` census runs before and after to prove it.

Full root-name lists go to files; only the filtered comparison is printed, because the reference's
metadata plane carries 162 query and 299 mutation roots.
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

ROOTS = (
    "currentWorkspace",
    "recordPermissions",
    "completeFileUpload",
    "createFileUpload",
    "abortFileUpload",
    "search",
)

FIELDS_QUERY = (
    "query{ __schema{ queryType{ fields{ name } } mutationType{ fields{ name } } } }"
)
SHAPE_QUERY = (
    "query{ __schema{ queryType{ fields { name args{ name type{ kind name ofType{ kind name ofType{ kind name } } } }"
    " type{ kind name ofType{ kind name ofType{ kind name } } } } }"
    ' mutationType{ fields { name args{ name type{ kind name ofType{ kind name ofType{ kind name } } } }'
    " type{ kind name ofType{ kind name ofType{ kind name } } } } } } }"
)
CENSUS_QUERY = "query{ findManyCompanies(offset: 0, limit: 1){ totalCount } }"


def gql(base, path, token, host, query):
    headers = {
        "Content-Type": "application/json",
        "Origin": base,
        "Authorization": "Bearer " + token,
    }
    if host:
        headers["Host"] = host
    req = urllib.request.Request(
        base + path, data=json.dumps({"query": query}).encode(), headers=headers, method="POST"
    )
    try:
        with urllib.request.urlopen(req, timeout=90) as resp:
            return resp.status, json.loads(resp.read().decode("utf-8", "replace"))
    except urllib.error.HTTPError as err:
        raw = err.read(400).decode("utf-8", "replace")
        try:
            return err.code, json.loads(raw)
        except ValueError:
            return err.code, {"raw": raw}


def type_str(t):
    if not t:
        return "?"
    if t.get("name"):
        return t["name"]
    inner = t.get("ofType") or {}
    if t.get("kind") == "LIST":
        return "[%s]" % type_str(inner)
    return "%s!" % type_str(inner) if t.get("kind") == "NON_NULL" else type_str(inner)


def dump_names(label, path, token, host, outfile):
    status, data = gql(REF if label.startswith("ref") else PORT, path, token, host, FIELDS_QUERY)
    schema = (data.get("data") or {}).get("__schema")
    if not schema:
        print("DUMP %s %s http=%s -> %s" % (label, path, status, json.dumps(data)[:150]))
        return {}
    out = {}
    with open(outfile, "w") as fh:
        for kind, key in (("query", "queryType"), ("mutation", "mutationType")):
            names = sorted(f["name"] for f in (schema.get(key) or {}).get("fields", []))
            out[kind] = names
            fh.write("%s %s\n" % (kind, " ".join(names)))
    print("DUMP %s %s ok query=%d mutation=%d -> %s" % (label, path, len(out["query"]), len(out["mutation"]), outfile))
    return out


def shapes(label, base, path, token, host, outfile):
    status, data = gql(base, path, token, host, SHAPE_QUERY)
    schema = (data.get("data") or {}).get("__schema")
    if not schema:
        print("SHAPE %s %s http=%s -> %s" % (label, path, status, json.dumps(data)[:150]))
        return
    rows = []
    for kind, key in (("query", "queryType"), ("mutation", "mutationType")):
        for f in (schema.get(key) or {}).get("fields", []):
            if f["name"] in ROOTS:
                args = ",".join("%s:%s" % (a["name"], type_str(a.get("type"))) for a in (f.get("args") or []))
                rows.append("%s %s %s(%s) -> %s" % (label, path, f["name"], args, type_str(f.get("type"))))
    with open(outfile, "w") as fh:
        fh.write("\n".join(rows) + "\n")
    for row in rows:
        print("SHAPE %s" % row)
    for root in ROOTS:
        if not any(" %s(" % root in r for r in rows):
            print("SHAPE %s %s %s absent" % (label, path, root))


for label, path, token, host, fname in (
    ("ref", "/metadata", REF_TOKEN["token"], REF_HOST, "ref-metadata-roots.txt"),
    ("ref", "/graphql", REF_TOKEN["token"], REF_HOST, "ref-core-roots.txt"),
    ("port", "/graphql", PORT_TOKEN, None, "port-core-roots.txt"),
):
    base = REF if label == "ref" else PORT
    dump_names(label, path, token, host, fname)
    shapes(label, base, path, token, host, "shape-%s%s.txt" % (label, path.replace("/", "-")))

for which, base, token, host in (("before", REF, REF_TOKEN["token"], REF_HOST),):
    status, data = gql(base, "/graphql", token, host, CENSUS_QUERY)
    print("CENSUS %s http=%s %s" % (which, status, json.dumps(data)[:160]))
