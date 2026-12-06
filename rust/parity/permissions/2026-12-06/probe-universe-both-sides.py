#!/usr/bin/env python3
"""Both sides of the core-plane variable-type universe, from the port's own core schema.

The block's fix has to know what the port's `/graphql` plane actually declares, because `schema_type_specs`
(the metadata dictionary, ~2,000 entries) is the wrong source: the reference rejects `ID`, `PageInfo`,
`WorkspaceMember`, `Person`, `PersonFilterInput`, `JSONObject`, `Time`, `Decimal`, `BigInt`, `Cursor`,
`ConnectionCursor`, `Position`, `TSVector`, `Upload`, `CompanyFilterInput`, `PersonCreateInput` on its core
path while accepting `FilterIs`, `WorkflowRunStatusEnum`, `UUID`, `JSON`, `DateTime`, `Query`, `Mutation`,
`__Type` (the last three as known-but-non-input). A const that hardcodes the four builtins regresses the
five accepts; a universe read from the port's own core schema is the principled analogue of what the
reference validates with.

Prints, for each side and plane: the introspected type-name count, then one leg per probed name classified
ACCEPT / UNKNOWN / NON_INPUT against the same reference verdict, so a leg that agrees on both sides is
countable rather than narrated. Read-only: every document uses the non-routable `definitelyNotARoot`.
"""
import json
import os
import sys
import urllib.error
import urllib.parse
import urllib.request

REF = os.environ.get("NUDGE_REF_ORIGIN", "http://127.0.0.1:3001")
PORT = os.environ.get("LANE_PORT_ORIGIN", "http://127.0.0.1:%s" % os.environ.get("LANE_PORT", "3112"))
NAMES = [
    "String", "Int", "Float", "Boolean", "ID", "UUID", "JSON", "JSONObject", "DateTime", "BigFloat",
    "BigInt", "Cursor", "ConnectionCursor", "Position", "TSVector", "Upload", "Time", "Decimal",
    "Person", "PersonFilterInput", "CompanyFilterInput", "PersonCreateInput", "PageInfo",
    "WorkspaceMember", "FilterIs", "WorkflowRunStatusEnum", "Query", "Mutation", "__Type",
]
SCHEMA_DOC = "query { __schema { types { name kind } } }"


def read_token(path):
    doc = json.load(open(path))
    return doc["token"], doc.get("origin") or ""


def ask(base, token, host, plane, document):
    head = {"Content-Type": "application/json", "Origin": base, "Authorization": "Bearer " + token}
    if host:
        head["Host"] = urllib.parse.urlsplit(host).netloc
    body = json.dumps({"query": document}).encode()
    req = urllib.request.Request(base + plane, data=body, headers=head, method="POST")
    try:
        with urllib.request.urlopen(req, timeout=45) as r:
            return r.status, json.loads(r.read().decode("utf8", "replace"))
    except urllib.error.HTTPError as e:
        try:
            return e.code, json.loads(e.read().decode("utf8", "replace"))
        except Exception:
            return e.code, {}
    except Exception as exc:
        return 0, {"errors": [{"message": "FETCH_ERROR " + type(exc).__name__}]}


def verdict(body):
    msgs = [e.get("message", "") for e in (body.get("errors") or [])]
    if any("Unknown type" in m for m in msgs):
        return "UNKNOWN", next(m for m in msgs if "Unknown type" in m)
    if any("cannot be non-input type" in m for m in msgs):
        return "NON_INPUT", next(m for m in msgs if "cannot be non-input" in m)
    if any(m.startswith("Cannot query field") for m in msgs):
        return "ACCEPT", ""
    return "OTHER:" + (msgs[0][:60] if msgs else "no-errors"), ""


def main():
    rt, rh = read_token(os.environ.get("LANE_REF_TOKEN", "/tmp/pr-lane/ref-token.json"))
    pt, ph = read_token(os.environ.get("LANE_PORT_TOKEN", "/tmp/pr-lane/port-token.json"))
    sides = (("ref", REF, rt, rh), ("port", PORT, pt, ph))
    for plane in ("/graphql", "/metadata"):
        for side, base, tok, host in sides:
            code, body = ask(base, tok, host, plane, SCHEMA_DOC)
            errs = [e.get("message", "") for e in (body.get("errors") or [])]
            types = ((((body.get("data") or {}).get("__schema")) or {}).get("types")) or []
            if not types:
                print(f"SCHEMA side={side} plane={plane.strip('/')} http={code} types=0 first={errs[:1]}")
                continue
            names = sorted({t.get("name", "?") for t in types})
            scalars = sorted(t.get("name", "?") for t in types if t.get("kind") == "SCALAR")
            print(
                "SCHEMA side=%s plane=%s http=%s types=%d scalars=%s"
                % (side, plane.strip("/"), code, len(names), scalars)
            )
            print("  known_probe=" + ",".join(n for n in NAMES if n in names))
            print("  not_declared=" + ",".join(n for n in NAMES if n not in names))
        for name in NAMES:
            doc = "query Q($x: %s) { definitelyNotARoot { id } }" % name
            out = []
            for side, base, tok, host in sides:
                code, body = ask(base, tok, host, plane, doc)
                v, detail = verdict(body)
                out.append("%s=%s%s" % (side, v, (" " + detail[:40]) if v.startswith("OTHER") else ""))
            agree = "AGREE" if out[0].split("=")[1] == out[1].split("=")[1] else "DIVERGE"
            print("LEG plane=%s name=%-22s %s | %s -> %s" % (plane.strip("/"), name, out[0], out[1], agree))
    print("UNIVERSE2_DONE")
    return 0


sys.exit(main())
