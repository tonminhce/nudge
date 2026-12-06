#!/usr/bin/env python3
"""Ask the reference itself what its core plane declares, instead of guessing scalar names.

`CORE_VARIABLE_TYPE_NAMES` is a closed list, so a missing accepted name becomes a false `Unknown type` at
HTTP level - the same failure class the block is fixing, pointed the other way. Ten hand-picked probes are
not enough to write a closed list, but the schema is enumerable: `__schema { types { name kind } }` on the
core path returns the type universe the `KnownTypeNames` rule can see. Whatever this prints is what the
const must hold; a const that disagrees with this artifact is a bug in the const.

Read-only introspection (no fields selected, no mutation, no root executed).
"""
import json
import os
import sys
import urllib.error
import urllib.parse
import urllib.request

REF = os.environ.get("NUDGE_REF_ORIGIN", "http://127.0.0.1:3001")
TOKEN = os.environ.get("LANE_REF_TOKEN", "/tmp/pr-lane/ref-token.json")
DOC = "query { __schema { types { name kind } queryType { name fields { name } } } }"


def heads(doc):
    h = {
        "Content-Type": "application/json",
        "Origin": REF,
        "Authorization": "Bearer " + doc["token"],
    }
    if doc.get("origin"):
        h["Host"] = urllib.parse.urlsplit(doc["origin"]).netloc
    return h


def ask(plane, token_doc):
    body = json.dumps({"query": DOC}).encode()
    req = urllib.request.Request(REF + plane, data=body, headers=heads(token_doc), method="POST")
    try:
        with urllib.request.urlopen(req, timeout=60) as r:
            return r.status, json.loads(r.read().decode("utf8", "replace"))
    except urllib.error.HTTPError as e:
        try:
            return e.code, json.loads(e.read().decode("utf8", "replace"))
        except Exception:
            return e.code, {}
    except Exception as exc:
        return 0, {"errors": [{"message": "FETCH_ERROR " + type(exc).__name__}]}


def main():
    token_doc = json.load(open(TOKEN))
    for plane in ("/graphql", "/metadata"):
        code, body = ask(plane, token_doc)
        errs = [e.get("message", "") for e in (body.get("errors") or [])]
        if errs:
            print(f"SCHEMA plane={plane.strip('/')} http={code} ERRORS={len(errs)} first={errs[0][:120]}")
            continue
        types = ((((body.get("data") or {}).get("__schema")) or {}).get("types")) or []
        by_kind = {}
        for t in types:
            by_kind.setdefault(t.get("kind", "?"), []).append(t.get("name", "?"))
        print(f"SCHEMA plane={plane.strip('/')} http={code} total_types={len(types)}")
        for kind in sorted(by_kind):
            names = sorted(by_kind[kind])
            shown = names if len(names) <= 40 else names[:40] + [f"+{len(names) - 40} more"]
            print(f"  {kind} n={len(names)} {shown}")
        q = (((body.get("data") or {}).get("__schema")) or {}).get("queryType") or {}
        qf = [f["name"] for f in (q.get("fields") or [])]
        print(f"  QUERY_ROOT name={q.get('name')} n_fields={len(qf)} sample={sorted(qf)[:12]}")
    print("SCHEMA_DONE")
    return 0


sys.exit(main())
