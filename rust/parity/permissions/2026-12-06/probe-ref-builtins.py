#!/usr/bin/env python3
"""Which scalar names does the reference's variable-type rule actually accept, per plane?

The port's `CORE_VARIABLE_TYPE_NAMES = ["Boolean", "Float", "Int", "String"]` was written from a claim that
those four pass on the reference core path. The banked `universe-scope-probe.txt` only proves two of them
(`String` passes, `ID` is unknown), so `Float` and `Boolean` were unmeasured - and an unproven const is the
premise class this block keeps getting wrong. It also decides whether the accepted set differs between the
core path and `/metadata`, which is what the two closures are supposed to model.

Read-only: every document posts a non-routable root (`definitelyNotARoot`), so validation fails before
resolution and no row can be written however the reference answers. The token gate is the same shape
`capture-all.sh` uses - a countable read must come back or nothing is printed as an answer.
"""
import json
import os
import subprocess
import sys
import time
import urllib.error
import urllib.parse
import urllib.request

HERE = os.path.dirname(os.path.abspath(__file__))
WORKTREE = os.path.abspath(os.path.join(HERE, "..", "..", ".."))
REF = os.environ.get("NUDGE_REF_ORIGIN", "http://127.0.0.1:3001")
TOKEN = os.environ.get("LANE_REF_TOKEN", "/tmp/pr-lane/ref-token.json")
# The 13 scalars the core path introspects (probe-ref-core-schema.py), the 12 `/metadata` introspects, every
# name in their union, plus three composite names the core schema declares. A closed `known` list has to be
# measured against all of them: an accepted name missing from the list is a false `Unknown type`, and a
# rejected name in it is the divergence this block started with.
NAMES = [
    # Decisive pair: `FilterIs` and `WorkflowRunStatusEnum` are ENUMs the core path's own `__schema` declares,
    # and `Query`/`Mutation`/`__Type` are root/introspection names there. If they validate as unknown while
    # `DateTime`/`UUID`/`JSON` pass, the core `known` predicate is a fixed 7-name set rather than the schema,
    # and the suggestion pool (which offers `Mutation` for `Position`) is a different list again.
    "FilterIs",
    "WorkflowRunStatusEnum",
    "PersonCreateInput",
    "CompanyFilterInput",
    "Query",
    "Mutation",
    "__Type",
]
PLANES = ("/graphql", "/metadata")
PROBE_DOC = "query{ objects(paging: {first: 200}){ edges{ node{ id namePlural } } } }"


def heads(token_doc):
    h = {
        "Content-Type": "application/json",
        "Origin": REF,
        "Authorization": "Bearer " + token_doc["token"],
    }
    if token_doc.get("origin"):
        h["Host"] = urllib.parse.urlsplit(token_doc["origin"]).netloc
    return h


def ask(plane, document, token_doc):
    body = json.dumps({"query": document}).encode()
    req = urllib.request.Request(REF + plane, data=body, headers=heads(token_doc), method="POST")
    try:
        with urllib.request.urlopen(req, timeout=45) as r:
            return r.status, json.loads(r.read().decode("utf8", "replace"))
    except urllib.error.HTTPError as e:
        try:
            return e.code, json.loads(e.read().decode("utf8", "replace"))
        except Exception:
            return e.code, {}
    except Exception as e:
        return 0, {"errors": [{"message": "FETCH_ERROR " + type(e).__name__}]}


def countable(token_doc):
    _, doc = ask("/metadata", PROBE_DOC, token_doc)
    rows = ((((doc.get("data") or {}).get("objects") or {}).get("edges")) or [])
    return len(rows)


def main():
    try:
        token_doc = json.load(open(TOKEN))
    except Exception as e:
        print(f"TOKEN_READ=FAILED {type(e).__name__} path={TOKEN}")
        return 3
    n = countable(token_doc)
    print(f"REF_PROBE_OBJECTS={n} path={TOKEN}")
    if not n:
        mint = os.path.join(WORKTREE, "rust", "tools", "mint-reference-token.py")
        rc = subprocess.call(
            [sys.executable, mint, "/tmp/nudge-ref-creds.json", TOKEN + ".fresh.json"],
            stdout=subprocess.DEVNULL,
            stderr=subprocess.STDOUT,
        )
        print(f"MINT_RC={rc} fresh={TOKEN}.fresh.json")
        if rc != 0:
            print("ABORT no_token - nothing printed below would be a reference answer")
            return 4
        token_doc = json.load(open(TOKEN + ".fresh.json"))
        n = countable(token_doc)
        print(f"REF_PROBE_OBJECTS_AFTER_MINT={n}")
        if not n:
            print("ABORT dead_token")
            return 4
    for plane in PLANES:
        for name in NAMES:
            doc = "query Q($x: %s) { definitelyNotARoot { id } }" % name
            code, body = ask(plane, doc, token_doc)
            msgs = [e.get("message", "") for e in (body.get("errors") or [])]
            unknown = any("Unknown type" in m for m in msgs)
            noninput = any("cannot be non-input type" in m for m in msgs)
            print(
                "UNIVERSE plane=%s name=%-12s http=%s n_err=%d unknown=%s noninput=%s "
                "suggest=%s first=%s"
                % (
                    plane.strip("/"),
                    name,
                    code,
                    len(msgs),
                    "yes" if unknown else "no",
                    "yes" if noninput else "no",
                    "yes" if any("Did you mean" in m for m in msgs) else "no",
                    (msgs[0][:96] if msgs else "(accepted: no validation errors)"),
                )
            )
            time.sleep(0.25)
    print("UNIVERSE_DONE")
    return 0


sys.exit(main())
