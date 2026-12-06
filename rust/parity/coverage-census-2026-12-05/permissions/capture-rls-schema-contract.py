#!/usr/bin/env python3
"""Capture the RLS *declared-shape* contract two-sided, so PR-90 and its siblings rest on schema bytes.

Why this file exists: `emit-permission-rows.py` scored `live|rls-behaviour|predicate-echo` CEILING for batches
because no tracked artifact said what the REFERENCE declares inside `RowLevelPermissionRule`. The selection that
leg sends (`rules{ ... predicates{ id operand value } }`) is only meaningful if the reference declares a
`predicates` field there. It does not: measured 2026-12-06, the reference's `RowLevelPermissionRule` carries
seven fields (id, objectMetadataId and five `can*Records` flags) and the result type carries three SIBLING lists
(`rules`, `predicates`, `predicateGroups`). So the port's null is not a missing field, and the row's premise was
wrong.

The same window measured two real gaps and one parser limit, which is what the other legs here pin:
  * `RowLevelPermissionPredicate.operand` and `RowLevelPermissionPredicateGroup.logicalOperator` answer
    `type: null` on the port's `/metadata` plane while the reference resolves both to
    `NON_NULL -> ENUM:RowLevelPermissionPredicateOperand` / `...GroupLogicalOperator`.
  * the two enum TYPES are registered on the port (they appear in `__schema.types` with `kind: ENUM`) but carry
    ZERO `enumValues`, where the reference carries 16 and 2.
  * the port's metadata parser refuses a five-level nested `ofType` selection with
    `Too many nested fragment spreads.` on a query that contains no fragments; the reference answers it.

Read-only by construction. Everything except `selection-on-undeclared-nested-field` is a query. That one leg sends
the nested selection as a MUTATION with an input that cannot resolve on either side (all-zero UUIDs), so
validation is reached without execution. A three-view record census (`objectRecordCounts`, `objects(paging:)`, and
the core plane's per-object `totalCount`) is printed before and after on both sides to prove nothing was written -
the port's counts root alone would read `0 -> 0` on any workspace, including one holding rows, which is what the
`censusRoot` block in the output measures and PR-96 scores. The reference is never sent an input that could persist.

Origins and token files come from the environment so a lane that boots its own port can re-capture this:
  NUDGE_REF_ORIGIN (default http://127.0.0.1:3001)   NUDGE_REF_TOKEN_FILE  (default /tmp/ref-token-new.json)
  NUDGE_PORT_ORIGIN (default http://127.0.0.1:3079)  NUDGE_PORT_TOKEN_FILE (default /tmp/nudge-token-mine.json)

Usage: python3 capture-rls-schema-contract.py [--out rls-schema-contract.json]
"""
import json
import os
import sys
import urllib.error
import urllib.parse
import urllib.request
from datetime import datetime, timezone

HERE = os.path.dirname(os.path.abspath(__file__))
REF = os.environ.get("NUDGE_REF_ORIGIN", "http://127.0.0.1:3001")
PORT = os.environ.get("NUDGE_PORT_ORIGIN", "http://127.0.0.1:3079")
REF_TOKEN = os.environ.get("NUDGE_REF_TOKEN_FILE", "/tmp/ref-token-new.json")
PORT_TOKEN = os.environ.get("NUDGE_PORT_TOKEN_FILE", "/tmp/nudge-token-mine.json")
ZERO = "00000000-0000-0000-0000-000000000000"
ENUMS = ("RowLevelPermissionPredicateOperand", "RowLevelPermissionPredicateGroupLogicalOperator")
TYPES = ("UpsertRowLevelPermissionRulesResult", "RowLevelPermissionRule", "RowLevelPermissionPredicate",
         "RowLevelPermissionPredicateGroup")
# Four levels of `ofType` is the depth BOTH planes resolve, so the shape legs cannot be rejected on parser
# grounds; five is where the port's metadata plane answers `Too many nested fragment spreads.` on a query with no
# fragments while the reference still resolves it - that difference is the `ofTypeDepth5` leg, not a tooling bug.
def oftype_query(depth):
    sel = "kind name"
    for _ in range(depth):
        sel = "kind name ofType{%s}" % sel
    q = 'query($n:String!){__type(name:$n){name kind fields{name type{%s}}}}' % sel
    assert q.count("{") == q.count("}"), q
    return q


DEEP_OK = oftype_query(4)
DEEP_REFUSED = oftype_query(5)
SCHEMA_WALK = 'query{__schema{types{name kind enumValues{name}}}}'
ENUM_QUERY = 'query($n:String!){__type(name:$n){name kind enumValues{name}}}'
NESTED = ("mutation($i:UpsertRowLevelPermissionRulesInput!){ upsertRowLevelPermissionRules(input:$i)"
          "{ rules{ id canReadRecords predicates{ id operand value } } } }")
# Three controls around NESTED, because "the port accepted it" has two opposite explanations and only these
# separate them:
#   BOGUS_SUB  - a subfield no schema can declare, inside the SAME payload selection. Refused = the port's
#                validator does check payload subfields and `predicates` is a real (unlisted) field; accepted =
#                the validator does not check that position at all, which would be the divergence.
#   SIBLING    - the same list asked where BOTH schemas declare it, which is what PR-90 should have asked.
#   TYPE_BOGUS - the identical unknown subfield on an introspection OBJECT, which both planes refuse, so a
#                difference above cannot be blamed on a validator that never checks anything.
BOGUS_SUB = ("mutation($i:UpsertRowLevelPermissionRulesInput!){ upsertRowLevelPermissionRules(input:$i)"
             "{ rules{ notAFieldAtAll } } }")
SIBLING = ("mutation($i:UpsertRowLevelPermissionRulesInput!){ upsertRowLevelPermissionRules(input:$i)"
           "{ predicates{ id } } }")
TYPE_BOGUS = 'query{ __type(name:"RowLevelPermissionRule"){ notAFieldAtAll } }'
# The PR-98 witness set. Two things had to be true before the row could name a mechanism instead of a symptom:
# the port must refuse unknown subfields SOMEWHERE on the same plane (so the validator exists), and the roots that
# do not refuse must be argless reads (so the leg is re-runnable in a gate without writing anything). `getViews` is
# the control - the only one of the four the port walks - and the RLS mutation is the instance the row was filed on.
BOGUS = "notAFieldAtAll"
MUT_RLS = ("mutation($i:UpsertRowLevelPermissionRulesInput!){ upsertRowLevelPermissionRules(input:$i){ %s } }")
RLS_VARS = {"i": {"roleId": ZERO, "objectMetadataId": ZERO, "rules": []}}
PAYLOAD_PROBES = (
    ("getPermissionFlags", "query{ getPermissionFlags{ %s } }"),
    ("getRoles", "query{ getRoles{ %s } }"),
    ("webhooks", "query{ webhooks{ %s } }"),
    ("getViews-control", 'query{ getViews(viewTypes: [KANBAN]){ %s } }'),
)
# The record census cannot rest on the one root whose emptiness PR-96 scores: `objectRecordCounts` answers `[]` on
# the port for a workspace that provably holds rows, so `censusBefore == censusAfter == "objects=0 records=0"` would
# be a tautology and the `noWrite` flag would mean nothing on that side. `objects(paging:)` (metadata plane) and the
# per-object `totalCount` (core plane) are two independent tallies that both answer on the port.
COUNTS_QUERY = "query{ objectRecordCounts{ objectNamePlural totalCount } }"
OBJECTS_QUERY = "query{ objects(paging: {first: 200}){ edges{ node{ namePlural } } } }"
# The objects the parity fixture seeds, asked one root per query because the port's metadata parser refuses a
# multi-root selection. Names are intersected with what each side actually declares, so a side missing one object
# reads as absent rather than as zero.
CORE_OBJECTS = ("people", "companies")


def headers(tok, base):
    head = {"Content-Type": "application/json", "Origin": base, "Authorization": "Bearer " + tok["token"]}
    # A locally minted port token carries no `origin`; the reference's does and that container routes by Host.
    if tok.get("origin"):
        head["Host"] = urllib.parse.urlsplit(tok["origin"]).netloc
    return head


def post(base, path, query, variables, head):
    body = json.dumps({"query": query, "variables": variables or {}}).encode()
    req = urllib.request.Request(base + path, data=body, headers=head, method="POST")
    try:
        with urllib.request.urlopen(req, timeout=90) as r:
            return r.status, json.loads(r.read().decode("utf8", "replace") or "{}")
    except urllib.error.HTTPError as e:
        raw = e.read(4000).decode("utf8", "replace")
        try:
            return e.code, json.loads(raw or "{}")
        except Exception:  # noqa: BLE001
            return e.code, {"unparsed": raw[:400]}
    except Exception as e:  # noqa: BLE001
        return 0, {"exc": type(e).__name__ + ":" + str(e)[:120]}


def leaf(t):
    while t and t.get("kind") in ("LIST", "NON_NULL") and t.get("ofType"):
        t = t["ofType"]
    return t or {}


def chain(t):
    parts = []
    while t:
        parts.append("%s:%s" % (t.get("kind"), t.get("name")))
        t = t.get("ofType")
    return "->".join(parts)


def errors(doc):
    return [{"message": str(e.get("message"))[:180],
             "code": (e.get("extensions") or {}).get("code")} for e in (doc.get("errors") or [])]


def counts_view(base, head):
    st, doc = post(base, "/metadata", COUNTS_QUERY, None, head)
    rows = (doc.get("data") or {}).get("objectRecordCounts")
    if not isinstance(rows, list):
        return {"served": False, "http": st, "errors": [e["message"][:60] for e in errors(doc)]}
    totals = [int(r.get("totalCount") or 0) for r in rows]
    return {"served": True, "rows": len(rows), "records": sum(totals),
            "zeroRows": sum(1 for t in totals if t == 0),
            "perObject": {r.get("objectNamePlural"): r.get("totalCount") for r in rows
                          if int(r.get("totalCount") or 0)},
            "names": sorted(str(r.get("objectNamePlural")) for r in rows)}


def objects_view(base, head):
    st, doc = post(base, "/metadata", OBJECTS_QUERY, None, head)
    edges = ((doc.get("data") or {}).get("objects") or {}).get("edges")
    if not isinstance(edges, list):
        return {"served": False, "http": st, "errors": [e["message"][:60] for e in errors(doc)]}
    return {"served": True, "rows": len(edges),
            "names": sorted(str((e.get("node") or {}).get("namePlural")) for e in edges)}


def core_view(base, head):
    """Per-object record totals read off the core plane, so a port-side empty counts root cannot masquerade as an
    empty workspace."""
    out = {}
    for obj in CORE_OBJECTS:
        st, doc = post(base, "/graphql", "query{ %s{ totalCount } }" % obj, None, head)
        node = (doc.get("data") or {}).get(obj)
        if isinstance(node, dict) and node.get("totalCount") is not None:
            out[obj] = int(node["totalCount"])
        else:
            out[obj] = "refused(http=%s %s)" % (st, [e["message"][:50] for e in errors(doc)])
    return out


def census(base, head):
    views = {"countsRoot": counts_view(base, head), "objectsRoot": objects_view(base, head),
             "coreRecords": core_view(base, head)}
    c, o = views["countsRoot"], views["objectsRoot"]
    # The name lists are folded into a flag and dropped here: the artifact is tracked, and 38 names x 2 roots x 2
    # views x 2 sides was most of its size while `entryPerDeclaredObject` is the only thing the leg asserts.
    views["countsMatchesObjects"] = bool(c.get("names")) and c.get("names") == o.get("names")
    for view in (c, o):
        view.pop("names", None)
    views["line"] = "counts=%s objects=%s core=%s" % (
        "%d/%d" % (c.get("rows", -1), c.get("records", -1)) if c.get("served") else "unserved",
        o.get("rows") if o.get("served") else "unserved",
        ",".join("%s:%s" % (k, v) for k, v in sorted(views["coreRecords"].items())))
    return views


def side(base, key_file, label):
    tok = json.load(open(key_file, encoding="utf8"))
    head = headers(tok, base)
    out = {"base": base, "plane": "/metadata", "tokenLen": len(tok.get("token", ""))}
    alive_st, alive = post(base, "/metadata", "query{__schema{mutationType{fields{name}}}}", None, head)
    muts = (((alive.get("data") or {}).get("__schema") or {}).get("mutationType") or {}).get("fields")
    # A dead token answers 299 mutation fields; refuse to record a half that did not.
    out["alive"] = isinstance(muts, list) and len(muts) > 100
    out["mutationFieldCount"] = len(muts) if isinstance(muts, list) else None
    if not out["alive"]:
        out["refusedReason"] = "no countable __schema answer (http=%s errors=%s)" % (alive_st, errors(alive))
        return out
    before = census(base, head)
    out["censusBefore"] = before["line"]
    out["censusViewsBefore"] = before
    # A variable-free `__schema` walk: this is the shape a codegen consumes, and it answers a DIFFERENT question
    # from `__type(name:)` - the port's two RLS enums resolve to 16 / 2 members through `__type` but show ZERO
    # members inside `__schema.types`. The control beneath it (how many enums in the same walk carry any members)
    # is what tells that apart from a walk that never fills `enumValues`.
    st, doc = post(base, "/metadata", SCHEMA_WALK, None, head)
    types = ((doc.get("data") or {}).get("__schema") or {}).get("types")
    out["typeCount"] = len(types) if isinstance(types, list) else None
    names = {t.get("name"): t.get("kind") for t in (types or [])}
    walk = {t.get("name"): [e.get("name") for e in (t.get("enumValues") or [])] for t in (types or [])}
    enum_names = [n for n, k in names.items() if k == "ENUM"]
    out["schemaWalkControl"] = {"kindCounts": {k: sum(1 for v in names.values() if v == k)
                                               for k in ("ENUM", "OBJECT", "INPUT_OBJECT", "SCALAR")},
                                "enumsTotal": len(enum_names),
                                "enumsWithMembers": sum(1 for n in enum_names if walk.get(n)),
                                # The name lists let the emitter diff the two sides offline instead of reporting a
                                # bare count difference: 112 reference ENUMs against 110 port ENUMs is only useful
                                # once the two missing names are on the page.
                                "enumNames": sorted(enum_names),
                                "objectNames": sorted(n for n, k in names.items() if k == "OBJECT")}
    out["enums"] = {}
    for n in ENUMS:
        s, d = post(base, "/metadata", ENUM_QUERY, {"n": n}, head)
        t = (d.get("data") or {}).get("__type")
        out["enums"][n] = {"inSchemaTypeList": n in names, "kindInList": names.get(n),
                           "resolved": t is not None,
                           "kind": (t or {}).get("kind"),
                           "membersViaTypeQuery": [e.get("name") for e in ((t or {}).get("enumValues") or [])],
                           "membersViaSchemaWalk": walk.get(n, [])}
    out["types"] = {}
    for n in TYPES:
        s, d = post(base, "/metadata", DEEP_OK, {"n": n}, head)
        t = (d.get("data") or {}).get("__type")
        if not t:
            out["types"][n] = {"resolved": False, "errors": errors(d)}
            continue
        out["types"][n] = {"resolved": True, "kind": t.get("kind"),
                           "fields": [{"name": f["name"], "chain": chain(f.get("type")),
                                       "typeNull": f.get("type") is None,
                                       "leafKind": leaf(f.get("type")).get("kind"),
                                       "leaf": leaf(f.get("type")).get("name")}
                                      for f in (t.get("fields") or [])]}
    # Each leg carries its own variables: sharing one dict made the reference answer "Variable \"$n\" was not
    # provided", which reads as a refusal. The three payload legs separate the two possible explanations for the
    # port accepting `rules{ predicates{...} }`: a validator that ignores undeclared subfields inside a mutation
    # payload (`bogusSubfieldInPayload`), versus a field the executor knows and introspection omits.
    for tag, q, vars_ in (("ofTypeDepth5", DEEP_REFUSED, {"n": "RowLevelPermissionPredicate"}),
                          ("ofTypeDepth4", DEEP_OK, {"n": "RowLevelPermissionPredicate"}),
                          ("nestedSelection", NESTED,
                           {"i": {"roleId": ZERO, "objectMetadataId": ZERO, "rules": []}}),
                          ("bogusSubfieldInPayload", BOGUS_SUB,
                           {"i": {"roleId": ZERO, "objectMetadataId": ZERO, "rules": []}}),
                          ("siblingPredicatesList", SIBLING,
                           {"i": {"roleId": ZERO, "objectMetadataId": ZERO, "rules": []}}),
                          ("typeBogusSubfield", TYPE_BOGUS, None)):
        st, doc = post(base, "/metadata", q, vars_, head)
        out[tag] = {"http": st, "errors": errors(doc), "dataKeys": sorted((doc.get("data") or {}) or [])}
    out["payloadWalk"] = payload_walk(base, head)
    after = census(base, head)
    out["censusAfter"] = after["line"]
    out["censusViewsAfter"] = after
    out["countsRootEmptied"] = not (before.get("countsRoot") or {}).get("rows")
    out["noWrite"] = out["censusBefore"] == out["censusAfter"]
    return out


def payload_walk(base, head):
    """Ask each probe root for a field no schema declares, and record whether the plane refuses it.

    `refused` is keyed on the message naming BOTH the bogus field and a parent type, because an unrelated error
    (a missing argument, a transport frame) must not read as validation.
    """
    out = {}
    for tag, tmpl in PAYLOAD_PROBES:
        st, doc = post(base, "/metadata", tmpl % BOGUS, None, head)
        msgs = [e["message"] for e in errors(doc)]
        out[tag] = {"http": st,
                    "refused": any(BOGUS in m and "Cannot query field" in m for m in msgs),
                    "errors": [m[:110] for m in msgs[:1]],
                    "dataKeys": sorted((doc.get("data") or {}) or [])}
    st, doc = post(base, "/metadata", MUT_RLS % ("rules{ %s }" % BOGUS), RLS_VARS, head)
    msgs = [e["message"] for e in errors(doc)]
    out["rlsMutation"] = {"http": st,
                          "refused": any(BOGUS in m and "Cannot query field" in m for m in msgs),
                          "errors": [m[:110] for m in msgs[:1]],
                          "dataKeys": sorted((doc.get("data") or {}) or [])}
    return out


def census_root_pair(art):
    """Score the `objectRecordCounts` difference from one window's bytes on both sides.

    The claim has to survive the obvious objection: "the port workspace is just empty". Three measured facts rule it
    out - the reference emits one entry per declared object and 36 of its 38 carry `totalCount: 0` (so an entry is
    not conditioned on rows existing), the port declares the same root with the same return type, and the port's own
    core plane reports records. The `portStubDefault` keys name why the answer is empty in code.
    """
    ref, port = art["sides"]["reference"], art["sides"]["port"]
    rv, pv = ref.get("censusViewsBefore") or {}, port.get("censusViewsBefore") or {}
    rc, ro = rv.get("countsRoot") or {}, rv.get("objectsRoot") or {}
    pc, po, pc_recs = pv.get("countsRoot") or {}, pv.get("objectsRoot") or {}, pv.get("coreRecords") or {}
    core_ints = {k: v for k, v in pc_recs.items() if isinstance(v, int)}
    r_core = {k: v for k, v in (rv.get("coreRecords") or {}).items() if isinstance(v, int)}
    invisible = {}
    for name, total in (rc.get("perObject") or {}).items():
        if name in r_core and int(total) != r_core[name]:
            invisible[name] = {"countsRoot": total, "corePlane": r_core[name]}
    return {
        "reference": {"countsRows": rc.get("rows"), "records": rc.get("records"),
                      "zeroCountEntries": rc.get("zeroRows"), "objectsRows": ro.get("rows"),
                      "entryPerDeclaredObject": sorted(rc.get("names") or []) == sorted(ro.get("names") or [])},
        "port": {"countsRows": pc.get("rows"), "objectsRows": po.get("rows"),
                 "corePlaneRecords": core_ints,
                 "workspaceHasRecords": bool(sum(core_ints.values()))},
        "portStubDefault": {
            "registration": "rust/crates/server/src/metadata/api/service.rs:13977",
            "value": "rust/crates/server/src/metadata/api/service.rs:15218",
            "validation": "rust/crates/server/src/metadata/api.rs:951",
            "why": "`objectRecordCounts` is registered as a StubRoot with return_type `[ObjectRecordCount!]!`; "
                   "`stub_root_value` returns `json!([])` for every list-typed stub root; and api.rs:951 accepts "
                   "the name as a root, so the response is a clean empty list rather than an error.",
        },
        # The reference's own numbers disagree across planes, which constrains any port implementation that tries to
        # close the row by returning the API-visible list.
        "referenceCountsExceedVisibleRows": invisible,
        "verdict": ("open" if rc.get("rows") and not pc.get("rows") and sum(core_ints.values()) > 0 else "unjudged"),
    }


def main():
    out_path = os.path.join(HERE, "rls-schema-contract.json")
    if "--out" in sys.argv:
        out_path = sys.argv[sys.argv.index("--out") + 1]
    art = {"capturedAt": datetime.now(timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ"),
           "plane": "/metadata",
           "why": "PR-90's reference half, the two port-side schema gaps found in the same window, and the "
                  "two-sided `objectRecordCounts` evidence behind PR-96.",
           "writeSafety": "queries only; the one mutation leg carries all-zero UUIDs and an empty rules array, so "
                          "it cannot resolve a target, and the record census is printed before and after on both "
                          "sides through three independent views (the counts root, the objects root, and the core "
                          "plane's per-object totalCount) so a side whose counts root always answers `[]` cannot "
                          "produce a tautological noWrite",
           "sides": {}}
    for label, base, key in (("reference", REF, REF_TOKEN), ("port", PORT, PORT_TOKEN)):
        art["sides"][label] = side(base, key, label)
        s = art["sides"][label]
        print("%s alive=%s mutations=%s types=%s censusBefore=%s after=%s noWrite=%s"
              % (label, s.get("alive"), s.get("mutationFieldCount"), s.get("typeCount"),
                 s.get("censusBefore"), s.get("censusAfter"), s.get("noWrite")))
        if not s.get("alive"):
            print("   REFUSED: %s" % s.get("refusedReason"))
            continue
        w = s.get("schemaWalkControl") or {}
        print("   schemaWalk enums=%d withMembers=%d kinds=%s"
              % (w.get("enumsTotal", -1), w.get("enumsWithMembers", -1), w.get("kindCounts")))
        for n, e in s["enums"].items():
            print("   enum %-50s inList=%s via__type=%d via__schema=%d"
                  % (n, e["inSchemaTypeList"], len(e["membersViaTypeQuery"]), len(e["membersViaSchemaWalk"])))
        for tn in TYPES:
            t = s["types"][tn]
            if not t.get("resolved"):
                print("   MISS %s %s" % (tn, t.get("errors")))
                continue
            nul = [f["name"] for f in t["fields"] if f["typeNull"]]
            print("   type %-40s fields=%d nullTyped=%s predicates=%s"
                  % (tn, len(t["fields"]), nul,
                     any(f["name"] == "predicates" for f in t["fields"])))
        for tag in ("ofTypeDepth5", "nestedSelection", "bogusSubfieldInPayload", "siblingPredicatesList",
                    "typeBogusSubfield"):
            leg = s[tag]
            print("   %-24s http=%s dataKeys=%s errors=%s"
                  % (tag, leg["http"], leg["dataKeys"], [e["message"][:78] for e in leg["errors"]]))
    if all(art["sides"][s].get("alive") for s in ("reference", "port")):
        art["censusRoot"] = census_root_pair(art)
        for label in ("reference", "port"):
            pw = art["sides"][label].get("payloadWalk") or {}
            print("%s payloadWalk refused=%s" % (label, {k: v["refused"] for k, v in sorted(pw.items())}))
        cr = art["censusRoot"]
        print("censusRoot ref rows=%s records=%s zeroEntries=%s entryPerObject=%s | port rows=%s coreRecords=%s "
              "wsHasRecords=%s | refCountsExceedVisible=%s verdict=%s"
              % (cr["reference"]["countsRows"], cr["reference"]["records"], cr["reference"]["zeroCountEntries"],
                 cr["reference"]["entryPerDeclaredObject"], cr["port"]["countsRows"], cr["port"]["corePlaneRecords"],
                 cr["port"]["workspaceHasRecords"], cr["referenceCountsExceedVisibleRows"], cr["verdict"]))
    staged = out_path + ".new"
    json.dump(art, open(staged, "w", encoding="utf8"), indent=2, ensure_ascii=False)
    open(staged, "a", encoding="utf8").write("\n")
    # A dead reference token answers an UNAUTHENTICATED frame with http 0 errors, so the exit code cannot tell it
    # apart from a good capture. Stage first, then replace the tracked artifact only when BOTH halves were
    # verifiable: an intact reference half is worth more than a fresh port half.
    if not all(art["sides"][s].get("alive") for s in ("reference", "port")):
        dead = [s for s in ("reference", "port") if not art["sides"][s].get("alive")]
        print("PR_RLS_CAPTURE_REFUSED=%s - tracked artifact left untouched, staged capture at %s"
              % (",".join(dead), staged))
        return 2
    os.replace(staged, out_path)
    print("WROTE %s" % out_path)
    return 0


sys.exit(main())
