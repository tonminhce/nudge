#!/usr/bin/env python3
"""Reference-half capture of the 32 core types the ledger files as `type-missing` (ledger #312).

Reads only: every document is an introspection query against the reference's core `/graphql`, so no
row is written on the reference side.

  python3 capture-reference-type-shapes.py <ref-token-json> <out-json>

The 32 names come from a measured name-set diff, not from a hand list: the port's published
`__schema.types` (648 names on `2b8a9792`) against the reference's (664), which is
`rust/parity/core-introspection/core-schema-2026-12-04-post-290.json`. The names are re-derived at
run time from that artifact so a re-baseline cannot silently keep a stale list.

For each name the artifact records the reference's own declaration order of `inputFields` /
`fields` / `enumValues`, each member's rendered GraphQL type (nullability included), its
`defaultValue`, and its `isDeprecated`/`deprecationReason` pair. Member *order* is captured because
the ledger scores `arg-order`/declaration order separately from membership, and a port that declares
the same set in another order is a different contract for a client rendering `__Type.inputFields`.
"""

import json
import os
import sys
import urllib.error
import urllib.request

REF_BASE = "http://127.0.0.1:3001"
REF_HOST = "ws-17jjf9u2rgf2cjn2k3r5m7t8b.localhost:3001"
ROOT = os.path.abspath(os.path.join(os.path.dirname(__file__), "..", ".."))
CENSUS = os.environ.get(
    "CENSUS_ARTIFACT",
    os.path.join(ROOT, "parity/core-introspection/core-schema-2026-12-04-post-290.json"),
)
TYPE_REF = (
    "kind name ofType { kind name ofType { kind name ofType { kind name ofType { kind name } } } }"
)
MEMBER = (
    "name type { %s } defaultValue isDeprecated deprecationReason" % TYPE_REF
)


def render(t):
    if not t:
        return "?"
    kind = t.get("kind")
    if kind == "NON_NULL":
        return render(t.get("ofType")) + "!"
    if kind == "LIST":
        return "[" + render(t.get("ofType")) + "]"
    return t.get("name") or "?"


def call(query, token):
    req = urllib.request.Request(
        REF_BASE + "/graphql",
        data=json.dumps({"query": query}).encode(),
        headers={
            "content-type": "application/json",
            "host": REF_HOST,
            "authorization": "Bearer " + token,
            "cookie": "token=%s" % token,
        },
        method="POST",
    )
    try:
        with urllib.request.urlopen(req, timeout=45) as response:
            return json.loads(response.read().decode()), response.status
    except urllib.error.HTTPError as error:
        body = error.read()[:400].decode("utf8", "replace")
        return {"_http": error.code, "_body": body}, error.code


def shape(name, token):
    doc = (
        "query { __type(name: \"%s\") { kind name description inputFields { %s } fields { %s } "
        "enumValues(includeDeprecated: true) { name isDeprecated deprecationReason } "
        "possibleTypes { kind name } } }" % (name, MEMBER, MEMBER)
    )
    payload, status = call(doc, token)
    return {"http": status, "body": payload}


def main():
    token = json.load(open(sys.argv[1]))["token"]
    out_path = sys.argv[2]
    census = json.load(open(CENSUS))

    def names(side):
        types = side["core-schema-types"]["body"]["data"]["__schema"]["types"]
        return {t["name"]: t.get("kind") for t in types}

    port = names(census["sides"]["port"])
    ref = names(census["sides"]["reference"])
    missing = sorted(set(ref) - set(port))
    if not missing:
        raise SystemExit("CENSUS_EMPTY: the artifact no longer reports a reference-only type set")

    captured = {}
    for name in missing:
        captured[name] = shape(name, token)
        body = captured[name]["body"]
        t = (body.get("data") or {}).get("__type")
        if not t:
            print("MISS %s http=%s %s" % (name, captured[name]["http"], json.dumps(body)[:160]))
            continue
        inputs = [
            "%s:%s%s" % (m["name"], render(m["type"]),
                         "=DEFAULT" if m.get("defaultValue") else "")
            for m in (t.get("inputFields") or [])
        ]
        fields = ["%s:%s" % (m["name"], render(m["type"])) for m in (t.get("fields") or [])]
        enums = [m["name"] for m in (t.get("enumValues") or [])]
        deprecated = [
            "%s.%s(%s)" % (name, m.get("name"), m.get("deprecationReason"))
            for group in ("inputFields", "fields")
            for m in (t.get(group) or [])
            if m.get("isDeprecated")
        ]
        print("TYPE %s kind=%s inputs=%d fields=%d enum=%d%s"
              % (name, t["kind"], len(inputs), len(fields), len(enums),
                 (" deprecated=" + ";".join(deprecated)) if deprecated else ""))
        if inputs:
            print("  INPUTS %s" % " ".join(inputs))
        if fields:
            print("  FIELDS %s" % " ".join(fields))
        if enums:
            print("  ENUM %s" % " ".join(enums))

    json.dump(
        {
            "sourceCensus": CENSUS,
            "censusPortSha": census["portGitSha"],
            "referenceBase": REF_BASE,
            "referenceHostHeader": REF_HOST,
            "readsOnly": True,
            "count": len(missing),
            "names": missing,
            "types": captured,
        },
        open(out_path, "w"),
        indent=2,
        sort_keys=True,
    )
    print("CAPTURED %d names -> %s" % (len(missing), out_path))


main()
