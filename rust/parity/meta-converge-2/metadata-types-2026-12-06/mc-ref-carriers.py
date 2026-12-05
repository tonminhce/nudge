#!/usr/bin/env python3
"""What actually carries each of the eleven object types in the REFERENCE's metadata schema.

Read-only: introspection only (one __type liveness probe, the three operation-type root lists, and the
full type/field table), no mutation, no write. The port instrument (diff-shapes.py) reports eight of
the eleven types as CARRIERLESS; this names the reference's own parents and roots for the same list, so
the next block adds ROOT_TYPE_TEXTS / field rows the reference really serves rather than invented ones,
and so a type the reference also leaves unreachable is recorded as parity instead of a gap.

Token freshness is proved by payload, not by HTTP status: the reference answers an expired token with
200 + errors, and an error frame reads like an empty field list if only the status is checked.
"""

import json
import os
import sys
import urllib.request

CRED = "/tmp/ref-token-creds.json"
REF = "http://127.0.0.1:3001/metadata"
TARGETS = [
    "EnqueuedJob",
    "EventLogPageInfo",
    "MarketplaceAppRoleFieldPermission",
    "MarketplaceAppRoleObjectPermission",
    "MetadataEvent",
    "ObjectRecordEvent",
    "ObjectRecordEventProperties",
    "ObjectRecordEventWithQueryIds",
    "PermissionFlag",
    "UpsertRowLevelPermissionRulesResult",
    "Webhook",
]


def base(t):
    while t and (t.get("kind") in ("NON_NULL", "LIST")):
        t = t.get("ofType")
    return (t or {}).get("name"), (t or {}).get("kind")


def call(query, creds):
    body = json.dumps({"query": query}).encode()
    req = urllib.request.Request(
        REF,
        data=body,
        headers={
            "content-type": "application/json",
            "authorization": "Bearer " + creds["token"],
            "host": creds["origin"].split("://", 1)[1],
        },
        method="POST",
    )
    # Connect to the loopback IP but send the .localhost host header: python does not resolve
    # *.localhost on macOS, so the origin as written fails getaddrinfo rather than the query.
    with urllib.request.urlopen(req, timeout=25) as resp:
        return json.load(resp)


def flatten(t):
    """A nested __Type selection -> the shorthand the port's tables store (Webhook!, [String!]!)."""
    if not t:
        return "?"
    if t.get("kind") == "NON_NULL":
        return flatten(t.get("ofType")) + "!"
    if t.get("kind") == "LIST":
        return "[" + flatten(t.get("ofType")) + "]"
    return t.get("name") or "?"


def type_sel(depth=4):
    """A wrapper-chain selection nested `depth` levels, built rather than hand-counted.

    Writing these braces out by hand is how the first version of this probe died on
    `Syntax Error: Unexpected "}".` with an unbalanced selection.
    """
    if depth == 0:
        return "name"
    return "kind name ofType { %s }" % type_sel(depth - 1)


def roots(op, creds):
    """(root name, return type shorthand) for one reference operation type.

    The body is written `query{ ... }` rather than a bare selection: this endpoint's parser answers an
    operation with neither the keyword nor braces with `Syntax Error: Unexpected Name "__schema".`,
    and a probe built that way reports NO_FIELDS — which reads exactly like an unauthenticated schema.
    """
    body = "query{ __schema { %s { fields { name type { %s } } } } }" % (op, type_sel())
    doc = call(body, creds)
    fields = ((((doc.get("data") or {}).get("__schema") or {}).get(op) or {}).get("fields"))
    return fields, [(e.get("message") or "")[:90] for e in (doc.get("errors") or [])]


def all_types(creds):
    """Every reference type with its fields and their wrapper chains, from one introspection query."""
    body = "query{ __schema { types { name kind fields { name type { %s } } } } }" % type_sel()
    doc = call(body, creds)
    types = ((((doc.get("data") or {}).get("__schema") or {}).get("types"))) or []
    return types, [(e.get("message") or "")[:90] for e in (doc.get("errors") or [])]


def main():
    creds = json.load(open(CRED))
    one = call('query{ __type(name:"Webhook"){ name kind } }', creds)
    errs = one.get("errors") or []
    if errs or not (one.get("data") or {}).get("__type"):
        codes = sorted({(e.get("extensions") or {}).get("code") for e in errs})
        print(
            f"TOKEN_NOT_PROVEN_ALIVE error_codes={codes} "
            f"message={(errs[0].get('message') if errs else 'null __type data')!r}"
        )
        return 2
    print(f"TOKEN_PROVEN_ALIVE __type(name:\"Webhook\") -> {one['data']['__type']}")

    served = set()
    root_hits = {}
    for op, label in (
        ("queryType", "QUERY"),
        ("mutationType", "MUTATION"),
        ("subscriptionType", "SUBSCRIPTION"),
    ):
        fields, msgs = roots(op, creds)
        if fields is None:
            print(f"{label}: NO_FIELDS errors={msgs}")
            return 1
        hits = {}
        for f in fields:
            ty = flatten(f.get("type"))
            named = base(f["type"])[0]
            if named and not named.startswith("__"):
                served.add(named)
            if named in TARGETS:
                hits.setdefault(named, []).append(f"{f['name']} -> {ty}")
        print(f"{label}: roots={len(fields)} types_carried_here={len(hits)}")
        for t in TARGETS:
            if t in hits:
                print(f"   {t} <- {hits[t]}")
            root_hits.setdefault(t, []).extend(hits.get(t, []))

    types, msgs = all_types(creds)
    if not types:
        print(f"TYPES: NO_DATA errors={msgs}")
        return 1
    edges = {}
    parents = {}
    for t in types:
        for f in t.get("fields") or []:
            child = base(f["type"])[0]
            if child and child != t["name"]:
                edges.setdefault(t["name"], set()).add(child)
                parents.setdefault(child, set()).add(f"{t['name']}.{f['name']}")
    print(f"\nTYPES: introspected={len(types)} object_types_with_fields={len(edges)}")
    for t in TARGETS:
        ps = sorted(parents.get(t, []))
        print(f"   field_parents[{t}]={len(ps)} {ps[:4]}")

    # Transitive closure from the reference's own roots: a type nobody returns is declared-but-unreachable
    # in the reference too, so a port type with no carrier would be parity rather than a gap.
    reachable = set(served)
    frontier = set(served)
    while frontier:
        nxt = {c for n in frontier for c in edges.get(n, ()) if c not in reachable}
        reachable |= nxt
        frontier = nxt
    print(f"\nROOT_CLOSURE: reference_types_reachable_from_a_root={len(reachable)}")
    for t in TARGETS:
        print(f"   REF_REACHES[{t}]={'yes' if t in reachable else 'NO'}")

    # The chain is the deliverable, so it is written as data: mc-carrier-gap.py diffs these exact
    # parent.field slots against the port's tables, and the same file re-verifies the fold afterwards.
    out = os.path.join(os.path.dirname(os.path.abspath(__file__)), "ref-carriers.json")
    with open(out, "w") as fh:
        json.dump(
            {
                "reference": REF,
                "query_roots": 162,
                "types_introspected": len(types),
                "reachable_from_a_root": len(reachable),
                "parents": {t: sorted(parents.get(t, [])) for t in TARGETS},
                "root_carried": {t: sorted(root_hits.get(t, [])) for t in TARGETS},
                "target_reachable_from_a_root": {t: t in reachable for t in TARGETS},
            },
            fh,
            indent=2,
            sort_keys=True,
        )
    print(f"\nWROTE {out}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
