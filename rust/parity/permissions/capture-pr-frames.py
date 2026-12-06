"""Two-sided refresh of the row-level permission plane: recordPermissions, objectRecordCounts, the
RLS payload-subfield leg, and the variable-type validation breadth.

Every leg runs on four sides in ONE process under one freshly minted reference token, so a row can be
scored against a same-plane counterpart:

  ref/metadata   the reference's /metadata plane - where `recordPermissions` actually lives
  ref/core       the reference's /core plane (/graphql) - the frame the 1-vs-2 rows were missing
  port/metadata  the lane port's /metadata plane
  port/core      the lane port's /graphql plane

The tracked `legs-record-permissions-contract.txt` compared `ref` (metadata) against `port-core` and
printed the pair as one divergence; the reference's core plane never served the root either, so that
pair was a plane mix. Here the two planes are separate sides and the emitter keys on the pair.

Queries only, plus two real-pair legs whose ids are READ from each side's own record list, so nothing
is written to the read-only reference. The token is probed with countable queries first and a dead
probe exits non-zero before any frame is written.
"""

import json
import os
import sys
import urllib.error
import urllib.parse
import urllib.request
import uuid

REF = os.environ.get("NUDGE_REF_ORIGIN", "http://127.0.0.1:3001")
PORT = os.environ.get("NUDGE_PORT_ORIGIN", "http://127.0.0.1:3112")
REF_TOKEN = os.environ.get("NUDGE_REF_TOKEN_FILE", "/tmp/ref-token-pr.json")
PORT_TOKEN = os.environ.get("NUDGE_PORT_TOKEN_FILE", "/tmp/pr-port-token.json")
OUT_DIR = os.environ.get("PR_OUT_DIR", os.path.dirname(os.path.abspath(__file__)))

SUBS = "objectMetadataId recordId permissions { canRead canUpdate canDelete canSoftDelete }"
RP_VARS = "query RP($targets: [RecordTargetInput!]!) { recordPermissions(targets: $targets) { %s } }" % SUBS
RP_INLINE = "query{ recordPermissions(targets: %s) { %s } }"
FLAGS = ["canRead", "canUpdate", "canDelete", "canSoftDelete"]

SIDES = (
    ("ref/metadata", REF, "/metadata", REF_TOKEN, REF),
    ("ref/core", REF, "/graphql", REF_TOKEN, REF),
    ("port/metadata", PORT, "/metadata", PORT_TOKEN, PORT),
    ("port/core", PORT, "/graphql", PORT_TOKEN, PORT),
)


def headers(token, origin):
    head = {
        "Content-Type": "application/json",
        "Origin": origin,
        "Authorization": "Bearer " + token["token"],
    }
    if token.get("origin"):
        head["Host"] = urllib.parse.urlsplit(token["origin"]).netloc
    return head


def ask(base, path, query, token, origin, variables=None):
    payload = {"query": query}
    if variables is not None:
        payload["variables"] = variables
    body = json.dumps(payload).encode()
    request = urllib.request.Request(base + path, data=body, headers=headers(token, origin), method="POST")
    try:
        with urllib.request.urlopen(request, timeout=180) as resp:
            return resp.status, resp.read(2_000_000)
    except urllib.error.HTTPError as err:
        return err.code, err.read(2_000_000)
    except Exception as err:  # an unreachable side is an environment event, never a verdict
        return -1, str(err).encode()


def doc_of(raw):
    try:
        return json.loads(raw.decode("utf8", "replace"))
    except ValueError:
        return {}


def frame(raw):
    doc = doc_of(raw)
    errors = doc.get("errors") or []
    out = {
        "errors": len(errors),
        "codes": [str((e.get("extensions") or {}).get("code")) for e in errors],
        "messages": [e.get("message") or "" for e in errors],
        "locations": [
            [(l.get("line"), l.get("column")) for l in (e.get("locations") or [])] for e in errors
        ],
        "extensions": [(e.get("extensions") or {}) for e in errors],
        "data": doc.get("data"),
        "has_data_key": "data" in doc,
    }
    rows = (doc.get("data") or {}).get("recordPermissions")
    if isinstance(rows, list):
        out["rp_rows"] = len(rows)
        out["rp_pairs"] = ["%s/%s" % (r.get("objectMetadataId"), r.get("recordId")) for r in rows]
        out["rp_flags"] = [
            {k: (r.get("permissions") or {}).get(k) for k in FLAGS} for r in rows
        ]
        keys = sorted({k for r in rows if isinstance(r, dict) for k in (r.get("permissions") or {})})
        out["rp_pkeys"] = keys
        out["rp_nullish"] = any(r.get("permissions") is None for r in rows if isinstance(r, dict))
    return out


def probe(base, path, token, origin, label):
    """A countable read: a token that answers but returns nothing is dead, and a dead half must not
    overwrite an intact one."""
    status, raw = ask(base, path, "query{ __schema { types { name } } }", token, origin)
    doc = doc_of(raw)
    names = [t.get("name") for t in ((doc.get("data") or {}).get("__schema") or {}).get("types") or []]
    print("PROBE side=%s http=%d types=%d first_error=%s" % (label, status, len(names), (doc.get("errors") or [{}])[0].get("message", "")[:60]))
    return len(names), names


def real_pair(base, path, token, origin):
    """Read one object metadata id and one record id from THIS side, so the real-pair leg proves the
    capability checks run against data the side actually holds."""
    status, raw = ask(
        base, "/metadata", "query{ objects(paging: {first: 200}) { edges { node { id namePlural } } } }",
        token, origin,
    )
    nodes = [e.get("node") or {} for e in (((doc_of(raw).get("data") or {}).get("objects") or {}).get("edges") or [])]
    by_plural = {n.get("namePlural"): n for n in nodes if n.get("namePlural") in ("companies", "people")}
    if not by_plural:
        return None, None, "no companies/people object (%d objects)" % len(nodes)
    for plural in ("companies", "people"):
        wanted = by_plural.get(plural)
        if not wanted:
            continue
        status, raw = ask(base, "/graphql", "query{ %s { edges { node { id } } } }" % plural, token, origin)
        edges = (((doc_of(raw).get("data") or {}).get(plural) or {}).get("edges") or [])
        if edges:
            return wanted["id"], edges[0]["node"]["id"], plural
    return by_plural["companies"]["id"] if "companies" in by_plural else nodes[0]["id"], None, \
        "companies/people both returned 0 rows"


def targets_legs(pair):
    a, b = pair
    return [
        ("duplicate-target", {"targets": [{"objectMetadataId": a, "recordId": b}] * 2}),
        ("same-object-two-records", {"targets": [
            {"objectMetadataId": a, "recordId": b},
            {"objectMetadataId": a, "recordId": str(uuid.uuid4())},
        ]}),
        ("interleaved-objects", {"targets": [
            {"objectMetadataId": a, "recordId": b},
            {"objectMetadataId": b, "recordId": a},
            {"objectMetadataId": a, "recordId": str(uuid.uuid4())},
        ]}),
        ("empty-entry", {"targets": [{}]}),
        ("over-limit-101", {"targets": [{"objectMetadataId": a, "recordId": str(uuid.uuid4())} for _ in range(101)]}),
        ("at-limit-100", {"targets": [{"objectMetadataId": a, "recordId": str(uuid.uuid4())} for _ in range(100)]}),
        ("non-uuid-string", {"targets": [{"objectMetadataId": "not-a-uuid", "recordId": b}]}),
        ("null-entry", {"targets": None}),
        ("empty-list", {"targets": []}),
        ("one-unknown", {"targets": [{"objectMetadataId": a, "recordId": a}]}),
        ("two-unknown", {"targets": [{"objectMetadataId": a, "recordId": a},
                                     {"objectMetadataId": b, "recordId": b}]}),
        ("real-pair", {"targets": [{"objectMetadataId": a, "recordId": b}]}),
    ]


INLINE_LEGS = [
    ("inline-real-pair", RP_INLINE % ('[{objectMetadataId: "__A__", recordId: "__B__"}]', SUBS)),
    ("inline-bad-uuid", RP_INLINE % ('[{objectMetadataId: "not-a-uuid", recordId: "not-a-uuid"}]', SUBS)),
    ("rp-leaf-no-subfields", RP_INLINE % ('[]', "objectMetadataId recordId")),
    ("rp-bogus-subfield", "query{ recordPermissions(targets: []) { objectMetadataId recordId permissions { notAFlag } } }"),
    ("rp-unknown-pair-sub", RP_VARS.replace("__A__", "")),
]

VALIDATION_LEGS = [
    ("vartype-nonsense", 'query Q($x: DefinitelyNotAType123!) { __typename }', {}),
    ("vartype-metadata-input", 'query Q($w: WorkspaceWhereInput!) { __typename }', {}),
    ("vartype-known-scalar", 'query Q($x: String!) { __typename }', {}),
    ("vartype-in-root", RP_VARS, {"targets": [{"objectMetadataId": "__A__", "recordId": "__B__"}]}),
    ("vartype-core-input", 'query Q($f: ObjectRecordFilterInput!) { __typename }', {}),
    ("vartype-typosuggest", 'query Q($w: WorkspaceWhereInpu!) { __typename }', {}),
    ("vartype-unknown-plus-used", 'query Q($t: DefinitelyNotAType123!) { __typename }', {"t": 1}),
]

BOGUS_ROLE = str(uuid.uuid4())
BOGUS_OBJECT = str(uuid.uuid4())
RLS_VARS = {"input": {"roleId": BOGUS_ROLE, "objectMetadataId": BOGUS_OBJECT,
                      "rules": [{"canReadRecords": True, "canUpdateRecords": False}]}}

SHAPE_LEGS = [
    ("type-absence", 'query{ __type(name: "RecordTargetInput") { name kind } }', None),
    ("orc-shape", 'query{ __type(name: "ObjectRecordCount") { name kind fields { name type { kind name ofType { kind name } } } } }', None),
    ("orc-root", "query{ objectRecordCounts { objectNamePlural totalCount } }", None),
    ("rls-rule-shape", 'query{ __type(name: "RowLevelPermissionRule") { name kind fields { name type { kind name ofType { kind name ofType { kind name } } } } } }', None),
    ("rls-pred-shape", 'query{ __type(name: "RowLevelPermissionPredicate") { name kind fields { name type { kind name ofType { kind name ofType { kind name } } } } } }', None),
    # PR-102 names two more members of the same class: an enum leaf on the predicate group and four
    # type-null fields on an unrelated type, so the fix is scored against both and not only the root.
    ("rls-group-shape", 'query{ __type(name: "RowLevelPermissionPredicateGroup") { name kind fields { name type { kind name ofType { kind name } } } } }', None),
    ("workspace-member-shape", 'query{ __type(name: "WorkspaceMember") { name kind fields { name type { kind name ofType { kind name } } } } }', None),
    ("rls-input-shape", 'query{ __type(name: "UpsertRowLevelPermissionRulesInput") { name kind inputFields { name type { kind name ofType { kind name ofType { kind name } } } } } }', None),
    ("rls-result-shape", 'query{ __type(name: "UpsertRowLevelPermissionRulesResult") { name kind fields { name type { kind name ofType { kind name ofType { kind name } } } } } }', None),
    ("roles-root", "query{ getRoles { id isDisabled } }", None),
    ("flags-root", "query{ getPermissionFlags { id key } }", None),
    ("unknown-subfield-roles", "query{ getRoles { notAFieldAtAll } }", None),
    # PR-90's exact selection: the reference declares no `predicates` inside RowLevelPermissionRule,
    # so the question is whether the port refuses it once the payload parent is registered.
    ("rls-rule-predicates-sub",
     "mutation UpsertRules($input: UpsertRowLevelPermissionRulesInput!) { upsertRowLevelPermissionRules(input: $input) { rules { predicates { id } } } }",
     RLS_VARS),
    # PR-115: the workflow step status label set is not public on either side. One leg keeps that
    # ceiling two-sided instead of quoting a stale window.
    ("workflow-step-status-type", 'query{ __type(name: "WorkflowStepStatus") { name kind enumValues { name } } }', None),
    # A mutation whose roleId exists nowhere: the write is refused by construction, so the read-only
    # reference keeps its rows while the payload-subfield question is still answered.
    ("rls-payload-subfield",
     "mutation UpsertRules($input: UpsertRowLevelPermissionRulesInput!) { upsertRowLevelPermissionRules(input: $input) { rules { notAFieldAtAll } } }",
     RLS_VARS),
    ("rls-payload-valid",
     "mutation UpsertRules($input: UpsertRowLevelPermissionRulesInput!) { upsertRowLevelPermissionRules(input: $input) { rules { id canReadRecords } } }",
     RLS_VARS),
    ("rls-input-subfield",
     "mutation UpsertRules($input: UpsertRowLevelPermissionRulesInput!) { upsertRowLevelPermissionRules(input: $input) { rules { id } } }",
     {"input": {"roleId": BOGUS_ROLE, "objectMetadataId": BOGUS_OBJECT, "notAFieldAtAll": 1,
                "rules": [{"canReadRecords": True}]}}),
    ("rls-rule-input-subfield",
     "mutation UpsertRules($input: UpsertRowLevelPermissionRulesInput!) { upsertRowLevelPermissionRules(input: $input) { rules { id } } }",
     {"input": {"roleId": BOGUS_ROLE, "objectMetadataId": BOGUS_OBJECT,
                "rules": [{"canReadRecords": True, "notAFieldAtAll": 1}]}}),
    ("unknown-root", "query{ notARootAtAll { id } }", None),
    ("unknown-subfield-type", 'query{ __type(name: "RowLevelPermissionRule") { notAFieldAtAll } }', None),
    ("core-type-count", 'query{ __schema { types { name } } }', None),
]

# PR-101 claims the __schema WALK (not the per-type path) answers fields:null for every OBJECT type and
# labels for no ENUM. That is only decidable by counting the projection, so it gets its own legs.
PROJECTION_LEGS = [
    ("schema-fields-proj", 'query{ __schema { types { name kind fields { name } } } }'),
    ("schema-enum-proj", 'query{ __schema { types { name kind enumValues { name } } } }'),
]


# PR-100's claim is that a root with no (root, type) entry in ROOT_FIELDS never gets a parent type to
# refuse a payload subfield against. These are roots taken from the published name list plus two that
# ARE in ROOT_FIELDS, so the leg separates "not in the table" from "the validator is off".
UNVALIDATED_PROBES = [
    ("getRoles", "id"),
    ("getPermissionFlags", "id"),
    ("webhooks", "id"),
    ("navigationMenuItem", "id"),
    ("validationRules", "id"),
    ("fields", "id"),
    ("objects", "edges { node { id } }"),
    ("views", "id"),
]



def main():
    frames = {}
    stamp = {}

    for label, base, path, key, origin in SIDES:
        token = json.load(open(key))
        side = label.split("/")[0]
        endpoint = "metadata" if label.endswith("metadata") else "core"
        count, names = probe(base, path, token, origin, label)
        if count < 50:
            print("ABORT dead or unreachable side=%s types=%d" % (label, count), file=sys.stderr)
            return 3
        stamp.setdefault(side, {})[endpoint] = {"type_count": count, "names": names[:5]}
        frames.setdefault("_probe", {})[label] = count

    pairs = {}
    for label, base, path, key, origin in SIDES:
        token = json.load(open(key))
        obj, rec, note = real_pair(base, path, token, origin)
        pairs[label] = (obj, rec, note)
        print("PAIR side=%s object=%s record=%s via=%s" % (label, obj, rec, note))

    log_lines = []

    def run(leg, query, variables, sides):
        for label, base, path, key, origin in sides:
            token = json.load(open(key))
            obj, rec, _ = pairs[label]
            if "__A__" in query and obj:
                query2 = query.replace("__A__", obj).replace("__B__", rec or "")
            else:
                query2 = query
            if variables is None:
                body, q = None, query2
            elif isinstance(variables, str):
                body, q = None, query2
            else:
                q = query2
                body = json.loads(json.dumps(variables).replace("__A__", obj or "").replace("__B__", rec or ""))
            status, raw = ask(base, path, q, token, origin, body)
            f = frame(raw)
            frames.setdefault(leg, {})[label] = dict(f, http=status, bytes=len(raw))
            line = "RAW side=%s leg=%s http=%s bytes=%d errors=%d codes=[%s] %smsgs=%s" % (
                label, leg, status, len(raw), f["errors"], "/".join(f["codes"]) or "none",
                ("rcount=%s " % f.get("rp_rows")) if "rp_rows" in f else "",
                json.dumps(f["messages"], ensure_ascii=False)[:500],
            )
            if "rp_pairs" in f:
                line += " order=%s" % ",".join(f["rp_pairs"][:6])
                line += " flags=%s" % json.dumps(f.get("rp_flags", [])[:2])
            log_lines.append(line)
            print(line)

    plane_sides = {
        "metadata": [s for s in SIDES if s[0].endswith("metadata")],
        "core": [s for s in SIDES if s[0].endswith("core")],
        "all": list(SIDES),
    }

    def census(tag):
        for label, base, path, key, origin in plane_sides["metadata"]:
            token = json.load(open(key))
            parts = []
            for name, q in (
                ("objects", "query{ objects(paging: {first: 200}) { edges { node { id } } } }"),
                ("fields", "query{ fields(paging: {first: 400}) { edges { node { id } } } }"),
                ("roles", "query{ getRoles { id } }"),
            ):
                doc = doc_of(ask(base, path, q, token, origin)[1])
                node = (doc.get("data") or {}).get(name)
                if isinstance(node, list):
                    parts.append("%s=%d" % (name, len(node)))
                else:
                    parts.append("%s=%d" % (name, len(((node or {}).get("edges")) or [])))
            print("CENSUS tag=%s side=%s %s" % (tag, label, " ".join(parts)))
            frames.setdefault("census", {})[tag + "/" + label] = " ".join(parts)

    census("before")

    for label in list(pairs):
        side = [s for s in SIDES if s[0] == label]
        obj, rec, note = pairs[label]
        if not (obj and rec):
            print("SKIP legs needing a real pair on %s (%s)" % (label, note))
            continue
        for leg, variables in targets_legs((obj, rec)):
            run(leg, RP_VARS, variables, side)

    for leg, query in [l for l in INLINE_LEGS if l[0] != "rp-unknown-pair-sub"]:
        run(leg, query, None, plane_sides["all"])

    for leg, query, variables in VALIDATION_LEGS:
        run(leg, query, variables, plane_sides["all"])

    for leg, query, variables in SHAPE_LEGS:
        run(leg, query, variables, plane_sides["all"])

    for root, leaf in UNVALIDATED_PROBES:
        run("unvalidated-%s" % root, "query{ %s { notAFieldAtAll %s } }" % (root, leaf), {}, plane_sides["all"])

    for leg, query in PROJECTION_LEGS:
        for label, base, path, key, origin in plane_sides["all"]:
            token = json.load(open(key))
            status, raw = ask(base, path, query, token, origin)
            types = ((doc_of(raw).get("data") or {}).get("__schema") or {}).get("types") or []
            objs = [t for t in types if t.get("kind") == "OBJECT"]
            enums = [t for t in types if t.get("kind") == "ENUM"]
            if "fields" in query:
                populated = [t for t in objs if isinstance(t.get("fields"), list)]
                total = sum(len(t.get("fields") or []) for t in objs)
                verdict = "PROJ leg=%s side=%s http=%d types=%d objects=%d obj_with_fields=%d fields_total=%d" % (
                    leg, label, status, len(types), len(objs), len(populated), total)
                frames.setdefault(leg, {})[label] = {
                    "types": len(types), "objects": len(objs),
                    "obj_with_fields": len(populated), "fields_total": total,
                }
            else:
                with_labels = [t for t in enums if isinstance(t.get("enumValues"), list)]
                total = sum(len(t.get("enumValues") or []) for t in enums)
                verdict = "PROJ leg=%s side=%s http=%d enums=%d enums_with_labels=%d labels_total=%d" % (
                    leg, label, status, len(enums), len(with_labels), total)
                frames.setdefault(leg, {})[label] = {
                    "enums": len(enums), "enums_with_labels": len(with_labels),
                    "labels_total": total,
                }
            log_lines.append(verdict)
            print(verdict)

    census("after")

    date = os.environ.get("PR_STAMP", "2026-12-06")
    out_prefix = os.path.join(OUT_DIR, date)
    os.makedirs(out_prefix, exist_ok=True)
    with open(os.path.join(out_prefix, "frames.json"), "w") as fh:
        json.dump({"stamp": date, "probe": frames.get("_probe"), "pairs": {k: list(v) for k, v in pairs.items()},
                   "frames": {k: v for k, v in frames.items() if k != "_probe"}, "stamps": stamp}, fh, indent=1, sort_keys=True)
    with open(os.path.join(out_prefix, "legs-pr-frames.txt"), "w") as fh:
        fh.write("# captured by capture-pr-frames.py, sides ref|port x metadata|core, live minted token\n")
        fh.write("\n".join(log_lines) + "\n")
    print("WROTE %s/frames.json %s/legs-pr-frames.txt" % (out_prefix, out_prefix))
    return 0


if __name__ == "__main__":
    sys.exit(main())
