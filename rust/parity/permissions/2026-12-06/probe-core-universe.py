#!/usr/bin/env python3
"""Two-sided probe of the CORE plane's type universe, so a validator residual is attributed to a name list.

The re-captured frames say the port's core plane calls `ObjectRecordFilterInput` unknown while the reference's
core plane does not, and that for a misspelled name the reference offers no neighbours where the port offers
`WorkspaceMember*`. Both claims are about which types a plane declares, not about which rule runs, so this
asks each plane directly: `__type(name: ...)` per name, plus the core `__schema` type-name set. Read-only.
"""
import json
import os
import sys
import urllib.error
import urllib.request

NAMES = ["ObjectRecordFilterInput", "WorkspaceMember", "WorkspaceWhereInput", "PersonFilterInput",
         "ActorFilterInput", "AgentTurnFilterInput", "RecordTargetInput"]


def ask(url, path, query, token, origin, host=None):
    body = json.dumps({"query": query}).encode()
    head = {"Content-Type": "application/json", "Origin": origin,
            "Authorization": "Bearer " + token["token"]}
    if host:
        head["Host"] = host
    req = urllib.request.Request(url + path, data=body, headers=head, method="POST")
    try:
        with urllib.request.urlopen(req, timeout=60) as resp:
            return json.loads(resp.read().decode("utf8", "replace"))
    except urllib.error.HTTPError as e:
        return {"_http": e.code, "_body": e.read().decode("utf8", "replace")[:200]}


def main():
    ref = json.load(open(os.environ.get("NUDGE_REF_TOKEN_FILE", "/tmp/pr-lane/ref-token.json")))
    port = json.load(open(os.environ.get("NUDGE_PORT_TOKEN_FILE", "/tmp/pr-lane/port-token.json")))
    port_origin = os.environ.get("NUDGE_PORT_ORIGIN", "http://127.0.0.1:3112")
    ref_origin = os.environ.get("NUDGE_REF_ORIGIN", "http://127.0.0.1:3001")
    ref_host = (ref.get("origin") or "").split("//")[-1] or None

    universe = {}
    for label, base, tok, origin, host in (
            ("ref", ref_origin, ref, ref_origin, ref_host),
            ("port", port_origin, port, port_origin, None)):
        doc = ask(base, "/graphql", "query{ __schema{ types{ name } } }", tok, origin, host)
        names = [t.get("name") for t in ((doc.get("data") or {}).get("__schema") or {}).get("types") or []]
        universe[label] = set(n for n in names if n)
        print("CORE_UNIVERSE side=%s types=%d" % (label, len(universe[label])))
        if not universe[label]:
            print("PROBE_DEAD side=%s frame=%s" % (label, json.dumps(doc)[:160]))
            return 3

    for name in NAMES:
        inr, inp = name in universe["ref"], name in universe["port"]
        print("NAME=%-24s ref_core=%s port_core=%s %s" % (
            name, "yes" if inr else "no ", "yes" if inp else "no ",
            "" if inr == inp else "<- DIVERGENT"))
    only_ref = sorted(universe["ref"] - universe["port"])
    only_port = sorted(universe["port"] - universe["ref"])
    print("SET_DIFF ref_only=%d port_only=%d" % (len(only_ref), len(only_port)))
    print("REF_ONLY_SAMPLE=%s" % ", ".join(only_ref[:12]))
    print("PORT_ONLY_SAMPLE=%s" % ", ".join(only_port[:12]))

    # A name missing from `__schema.types` is not the same claim as a name the validator refuses: NestJS builds
    # its core type map lazily, so a filter input can be declared for an argument and still not be listed by the
    # walk. These two legs settle which it is, and they are what says whether the port's core-plane
    # `Unknown type "ObjectRecordFilterInput".` is a parity answer or an over-report.
    for label, base, tok, origin, host in (
            ("ref", ref_origin, ref, ref_origin, ref_host),
            ("port", port_origin, port, port_origin, None)):
        typed = ask(base, "/graphql",
                    'query Q($f: ObjectRecordFilterInput){ people(filter: $f, paging: {first: 1})'
                    '{ edges{ node{ id } } } }', tok, origin, host)
        msgs = [e.get("message", "")[:110] for e in (typed.get("errors") or [])]
        print("USELEG side=%s errors=%d has_data=%s msgs=%s" % (
            label, len(msgs), "data" in (typed or {}), json.dumps(msgs)[:220]))
        direct = ask(base, "/graphql", 'query{ __type(name: "ObjectRecordFilterInput"){ name kind } }',
                    tok, origin, host)
        print("TYPEREF side=%s __type=%s" % (label, json.dumps((direct.get("data") or {}).get("__type"))))

    # The control that separates the two readings: if the core plane enforces variable-type existence at all,
    # a name that is nonsense everywhere must come back `Unknown type` even when it is used in a real argument
    # position. Then `ObjectRecordFilterInput` passing while nonsense fails means the reference DECLARES it in
    # its runtime type map without listing it in `__schema.types`, and the divergence is a missing declaration
    # on the port - not a rule the port runs and the reference skips.
    LEGS = (
        ("ctrl-nonsense-used", 'query Q($f: DefinitelyNotAType123){ people(filter: $f){ edges{ node{ id } } } }'),
        ("ctrl-known-used", 'query Q($f: PersonFilterInput){ people(filter: $f){ edges{ node{ id } } } }'),
        ("orfi-used", 'query Q($f: ObjectRecordFilterInput){ people(filter: $f){ edges{ node{ id } } } }'),
    )
    for leg, q in LEGS:
        for label, base, tok, origin, host in (
                ("ref", ref_origin, ref, ref_origin, ref_host),
                ("port", port_origin, port, port_origin, None)):
            doc = ask(base, "/graphql", q, tok, origin, host)
            msgs = [e.get("message", "")[:90] for e in (doc.get("errors") or [])]
            print("CTRL leg=%s side=%s errors=%d unknown_type=%s msgs=%s" % (
                leg, label, len(msgs),
                any("Unknown type" in m for m in msgs), json.dumps(msgs)[:170]))

    # The same three legs on the METADATA plane, where the reference is known to enforce the rule. Without this
    # half the asymmetry above is only measured on one plane, and a branch narrowed on core alone would be an
    # inference rather than a two-sided reading.
    META_LEGS = (
        ("meta-ctrl-nonsense-used",
         'query Q($f: DefinitelyNotAType123){ objects(paging: {first: 1}){ edges{ node{ id } } } }'),
        ("meta-ctrl-known-used", 'query Q($w: WorkspaceWhereInput){ workspaces(where: $w){ id } }'),
        ("meta-rti-unserved", 'query Q($t: [RecordTargetInput!]!){ recordPermissions(targets: $t){ recordId } }'),
    )
    for leg, q in META_LEGS:
        for label, base, tok, origin, host in (
                ("ref", ref_origin, ref, ref_origin, ref_host),
                ("port", port_origin, port, port_origin, None)):
            doc = ask(base, "/metadata", q, tok, origin, host)
            msgs = [e.get("message", "")[:90] for e in (doc.get("errors") or [])]
            print("CTRL leg=%s side=%s errors=%d unknown_type=%s msgs=%s" % (
                leg, label, len(msgs),
                any("Unknown type" in m for m in msgs), json.dumps(msgs)[:170]))
    return 0


if __name__ == "__main__":
    sys.exit(main())
