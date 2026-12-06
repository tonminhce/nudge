"""The PORT half of the three permission artifacts that were captured reference-only.

`rust/parity/metadata-op-extra-2026-12-04/` holds four `recordPermissions` captures, and three of them were
run against the reference alone: `capture-record-permissions-shape.py:22` hardcodes `REF = :3001` and prints
only `REF leg=` lines, and `capture-record-permissions-dto.py:15` does the same for its `__type` legs. That is
why `PR-16..PR-19`, `PR-61` and `PR-62` sit as CEILING rows in the ledger - the reference half exists and the
port half was never taken, so parity is undecidable rather than divergent. With the port halves appended they
score: `PR-16`-`PR-22`, `PR-61`, `PR-62` `CLOSED`, and the tier's CEILING residue is `PR-37`/`PR-90`,
both reference-side. `SECTION=planeprobe` exists because that same re-run first read as a port-side regression and was
not one: the port's core plane had moved off `recordPermissions` to match the reference's core plane, which never served
the root either (`mcp-ai/ref-roots-full.json`: 116 core query roots, no `recordPermissions`). What the two core refusals
actually differ in is which input types each core schema still registers, and only a per-plane `__type` answer settles that.

This script asks the SAME queries of the port and prints them in each file's own dialect so they can be
appended beside the reference lines (the artifacts are append-only history; the reader takes the last reading
per side). Read-only introspection and validation legs: every leaf leg sends an empty target list, so no record
is looked up and no row is written on either side.

    SECTION=leaf     python3 capture-port-permission-shapes.py      # -> append to legs-record-permissions-leaf-selection.txt
    SECTION=shape    python3 capture-port-permission-shapes.py      # -> legs-record-permissions-typerefs-port.txt
    SECTION=dto      python3 capture-port-permission-shapes.py      # -> legs-record-permissions-dto-port.txt
    SECTION=nest     python3 capture-port-permission-shapes.py      # -> append to legs-record-permissions-nesting.txt
    SECTION=contract python3 capture-port-permission-shapes.py      # -> append to legs-record-permissions-contract.txt
    SECTION=raw      python3 capture-port-permission-shapes.py      # -> append to legs-record-permissions-raw.txt
    SECTION=planeprobe python3 capture-port-permission-shapes.py    # -> NOTE lines in the same file

`contract` and `raw` exist because those two files were captured off a port that still served
`recordPermissions` on its CORE plane and answered `[]` on `/metadata`. That was the pre-move state, and the
ledger rows scored from it describe a plane split that has since closed: re-asking the same legs is what lets
the metadata-plane rows be judged against the reference's metadata frames instead of inheriting the old reading.
The reference half is never re-asked here - `twenty_ref` is read-only and its token expires, so appending a
failed reference capture would overwrite an intact frame with an `UNAUTHENTICATED` body.

`SECTION=leaf` scores the METADATA plane, because that is where the reference's `recordPermissions` root lives
(the finding `PR-1` records). The core-plane answer is printed as a `NOTE` line, which the emitter's side
grammar ignores on purpose: a leg scored on one plane keeps its published row id, and re-keying it per plane
would retire `PR-16..PR-19` instead of resolving them.

Env: NUDGE_PORT_ORIGIN (e.g. http://127.0.0.1:3094), NUDGE_PORT_TOKEN_FILE (json with "token").
"""

import json
import os
import re
import sys
import urllib.error
import urllib.parse
import urllib.request
import uuid

ORIGIN = os.environ.get("NUDGE_PORT_ORIGIN", "http://127.0.0.1:3094")
SECTION = os.environ.get("SECTION", "leaf")
TOKEN = json.load(open(os.environ.get("NUDGE_PORT_TOKEN_FILE", "/tmp/nudge-token-mine.json"),
                       encoding="utf8")).get("token")

# Same three queries the reference captures sent. Kept verbatim so a diff of the two halves is a diff of
# behaviour, not of wording in the probe.
FRAG = 'typeRef: type { kind name ofType { kind name ofType { kind name ofType { kind name } } } }'
TYPES = ("RecordPermissionsResult", "RecordPermissionsDTO", "RecordTargetInput")
LEGS = (
    ("uuid-leaf-with-selection", "query{ recordPermissions(targets: []) { objectMetadataId { x } recordId permissions } }"),
    ("dto-leaf-with-selection", "query{ recordPermissions(targets: []) { objectMetadataId recordId permissions { canRead { y } } } }"),
    ("dto-all-flags", "query{ recordPermissions(targets: []) { objectMetadataId recordId permissions { canRead canUpdate canDelete canSoftDelete } } }"),
    ("dto-typo-suggest", "query{ recordPermissions(targets: []) { objectMetadataId recordId permissions { canRed } } }"),
)
DTO_QUERY = (
    "query($n:String!){ __type(name:$n){ name kind description fields{ name type{ kind name"
    " ofType{ kind name ofType{ kind name ofType{ name } } } } } inputFields{ name type{ kind name"
    " ofType{ kind name ofType{ name } } } } enumValues{ name } } }"
)
SUBS = "objectMetadataId recordId permissions { canRead canUpdate canDelete canSoftDelete }"
LEAF = "objectMetadataId recordId permissions"
CORE_QUERY = "query RecordPermissions($targets: [RecordTargetInput!]!) { recordPermissions(targets: $targets) { %s } }" % SUBS
BOGUS = str(uuid.uuid4())
# The contract/raw legs, copied payload-for-payload from `capture-record-permissions-contract.py:23,47-62` and
# `capture-record-permissions-raw.py:101,123-131`. Both are query-only with random UUIDs, so nothing resolves.
# `bytes=` here is the read length capped at 60000 rather than their 40000/20000; no tracked frame reaches
# either cap, so the two halves stay numerically comparable.
CONTRACT_QUERY = "query RP($targets: [RecordTargetInput!]!) { recordPermissions(targets: $targets) { %s } }" % SUBS
CA, CB, MISS = str(uuid.uuid4()), str(uuid.uuid4()), str(uuid.uuid4())
CONTRACT_LEGS = (
    ("duplicate-target", {"targets": [{"objectMetadataId": CA, "recordId": CB}] * 2}),
    ("same-object-two-records", {"targets": [{"objectMetadataId": CA, "recordId": CB},
                                             {"objectMetadataId": CA, "recordId": str(uuid.uuid4())}]}),
    ("interleaved-objects", {"targets": [{"objectMetadataId": CA, "recordId": CB},
                                         {"objectMetadataId": CB, "recordId": CA},
                                         {"objectMetadataId": CA, "recordId": str(uuid.uuid4())}]}),
    ("empty-entry", {"targets": [{}]}),
    ("over-limit-101", {"targets": [{"objectMetadataId": CA, "recordId": str(uuid.uuid4())} for _ in range(101)]}),
    ("at-limit-100", {"targets": [{"objectMetadataId": CA, "recordId": str(uuid.uuid4())} for _ in range(100)]}),
    ("non-uuid-string", {"targets": [{"objectMetadataId": "not-a-uuid", "recordId": CB}]}),
)
RAW_LEGS = (
    ("one-unknown", {"targets": [{"objectMetadataId": MISS, "recordId": MISS}]}),
    ("two-unknown", {"targets": [{"objectMetadataId": MISS, "recordId": MISS},
                                 {"objectMetadataId": str(uuid.uuid4()), "recordId": str(uuid.uuid4())}]}),
    ("null-entry", {"targets": [None]}),
    ("empty", {"targets": []}),
)


def ask(query, path="/metadata", variables=None):
    payload = {"query": query}
    if variables is not None:
        payload["variables"] = variables
    req = urllib.request.Request(
        ORIGIN + path, data=json.dumps(payload).encode(), method="POST",
        headers={"content-type": "application/json", "authorization": "Bearer " + TOKEN})
    try:
        with urllib.request.urlopen(req, timeout=120) as r:
            return r.status, dict(r.headers), r.read(60_000)
    except urllib.error.HTTPError as e:
        return e.code, dict(e.headers), e.read(60_000)
    except Exception as e:  # noqa: BLE001 - a dead port is a fact the artifact should carry, not a crash
        return -1, {}, repr(e).encode()


def doc_of(raw):
    try:
        return json.loads(raw)
    except Exception:  # noqa: BLE001
        return {}


def words(doc):
    return " || ".join(str(e.get("message"))[:150] for e in (doc_of(doc).get("errors") or []))


def raw_line(label, leg, query, variables, path, cap):
    """One line in `capture-record-permissions-{contract,raw}.py`'s own dialect, so the halves parse alike."""
    st, _, doc = ask(query, path=path, variables=variables)
    print("RAW side=%s leg=%s http=%s bytes=%d body=%s"
          % (label, leg, st, len(doc), doc.decode("utf8", "replace")[:cap]))


def render(type_ref):
    chain = []
    while type_ref:
        chain.append(type_ref.get("name") or type_ref.get("kind"))
        type_ref = type_ref.get("ofType")
    inner = "".join(name for name in chain if name and name != "NON_NULL")
    return inner + "!" if chain and chain[0] == "NON_NULL" else inner


def type_name(node, depth=0):
    if not node or depth > 6:
        return "?"
    if node.get("name"):
        return node["name"]
    inner = type_name(node.get("ofType"), depth + 1)
    return "[%s]" % inner if node.get("kind") == "LIST" else inner


# --- the nesting artifact's own summary dialect, copied so the two halves stay byte-comparable ----------
def shape(status, hdr, doc):
    parsed = doc_of(doc)
    data = parsed.get("data")
    errors = parsed.get("errors") or []
    codes = ",".join("%s/%s" % ((e.get("extensions") or {}).get("code"),
                                (e.get("extensions") or {}).get("subCode")) for e in errors)
    msgs = " || ".join(str(e.get("message"))[:150] for e in errors)
    if isinstance(data, dict):
        keys = []
        for key, value in data.items():
            if isinstance(value, dict):
                keys.append("%s{%s}" % (key, ",".join(sorted(value))))
            elif isinstance(value, list):
                inner = sorted(value[0]) if value and isinstance(value[0], dict) else ""
                detail = ""
                if value and isinstance(value[0], dict):
                    perms = value[0].get("permissions")
                    if isinstance(perms, dict):
                        detail = ",permissions{%s}" % ",".join("%s=%s" % (k, v) for k, v in sorted(perms.items()))
                    elif perms is not None:
                        detail = ",permissions=%s" % type(perms).__name__
                keys.append("%s[%d]{%s%s}" % (key, len(value), inner, detail))
            else:
                keys.append("%s=%s" % (key, type(value).__name__))
        data_shape = " ".join(keys)
    else:
        data_shape = "data=%r" % (data,)
    low = {k.lower(): v for k, v in hdr.items()}
    return "http=%s ct=%s len=%s data:%s errors=%d codes=[%s] msgs=%s" % (
        status, low.get("content-type", "-"), len(doc), data_shape, len(errors), codes, msgs)


def rows_of(node):
    if isinstance(node, dict):
        return [e.get("node") for e in (node.get("edges") or []) if isinstance(e, dict)]
    if isinstance(node, list):
        return [r for r in node if isinstance(r, dict)]
    return []


def census():
    """A before/after count that can actually see rows on THIS port.

    `objectRecordCounts` is declared on the metadata plane (it is one of the 162 query fields) and answers
    `[]` for a workspace holding 41 objects and seeded people rows - the reference answers objects=38
    records=11 with the same query. Reusing it here would keep the read-only proof vacuous, so the fallback
    counts objects from the metadata `objects` root and records from a core-plane list. Which mechanism
    produced the number is printed next to it, because the row's claim is about the port's own state.
    """
    _, _, doc = ask("query{ objectRecordCounts{ objectNamePlural totalCount } }")
    rows = (doc_of(doc).get("data") or {}).get("objectRecordCounts")
    if isinstance(rows, list) and rows:
        return "objects=%d records=%d" % (len(rows), sum(int(r["totalCount"]) for r in rows)), "objectRecordCounts"
    _, _, odoc = ask("query{ objects{ edges{ node{ id } } } }")
    objs = rows_of((doc_of(odoc).get("data") or {}).get("objects"))
    _, _, rdoc = ask("query{ people(limit: 200){ edges{ node{ id } } } }", path="/graphql")
    recs = rows_of((doc_of(rdoc).get("data") or {}).get("people"))
    return "objects=%d records=%d" % (len(objs), len(recs)), "objects-root+people-list"


def resolve_pair():
    """One genuine (object, record) pair from the port's own metadata, not a literal placeholder.

    The reference capture asks for `pluralName`, which is not a field on the port's `Object` type (the port
    declares `namePlural`/`nameSingular`), so `RESOLVE_PORT` fell through to `record=unresolved` and
    `rp-real-pair-sub` scored a UUID-coercion error instead of nesting. Both spellings are tried, and every
    object with a row is a candidate - seeded `people`/`companies` first.
    """
    for field in ("namePlural", "pluralName"):
        _, _, doc = ask("query{ objects{ edges{ node{ id %s } } } }" % field)
        rows = rows_of((doc_of(doc).get("data") or {}).get("objects"))
        named = [(str(r.get("id")), str(r.get(field))) for r in rows if r.get("id") and r.get(field)]
        if not named:
            continue
        ordered = ([p for p in named if p[1] in ("people", "companies")]
                   + [p for p in named if p[1] not in ("people", "companies")])
        for obj_id, plural in ordered[:24]:
            _, _, rdoc = ask("query{ %s(limit: 1){ edges{ node{ id } } } }" % plural, path="/graphql")
            found = rows_of((doc_of(rdoc).get("data") or {}).get(plural))
            for row in found:
                if row.get("id"):
                    return obj_id, plural, str(row["id"]), field
        return named[0][0], named[0][1], "unresolved", field
    return "unresolved", "companies", "unresolved", "none"


if SECTION == "leaf":
    for name, query in LEGS:
        st, hdr, raw = ask(query)
        print("PORT leg=%s http=%s bytes=%d errors=%d msgs=%s"
              % (name, st, len(raw), len(doc_of(raw).get("errors") or []), words(raw)[:400]))
        cst, _, craw = ask(query, path="/graphql")
        print("NOTE port-core leg=%s http=%s errors=%d msgs=%s"
              % (name, cst, len(doc_of(craw).get("errors") or []), words(craw)[:200]))
elif SECTION == "shape":
    for name in TYPES:
        doc = doc_of(ask('query{ __type(name: "%s"){ name kind fields{ name %s } inputFields{ name %s } } }'
                         % (name, FRAG, FRAG))[2])
        entry = (doc.get("data") or {}).get("__type") or {}
        print("TYPE %s kind=%s" % (name, entry.get("kind")))
        for group in ("fields", "inputFields"):
            for field in entry.get(group) or []:
                print("  %s %s -> %s (%s)" % ("FIELD" if group == "fields" else "INPUT", field["name"],
                                              render(field["typeRef"]), field["typeRef"].get("kind")))
elif SECTION == "dto":
    for name in ("RecordPermissionsResult", "RecordPermissionsDTO", "RecordPermissionsObjectDTO", "RecordTargetInput"):
        doc = doc_of(ask(DTO_QUERY, variables={"n": name})[2])
        node = (doc.get("data") or {}).get("__type")
        if not node:
            print("TYPE %s absent %s" % (name, json.dumps(doc)[:160]))
            continue
        print("TYPE %s kind=%s fields=[%s] inputFields=[%s] enumValues=[%s]" % (
            name, node.get("kind"),
            " ".join("%s:%s" % (f["name"], type_name(f["type"])) for f in node.get("fields") or []),
            " ".join("%s:%s" % (f["name"], type_name(f["type"])) for f in node.get("inputFields") or []),
            " ".join(v["name"] for v in node.get("enumValues") or [])))
elif SECTION == "nest":
    before, mech = census()
    print("CENSUS_PORT_BEFORE=%s" % before)
    obj_id, plural, rec_id, name_field = resolve_pair()
    print("RESOLVE_PORT object=%s plural=%s record=%s via=metadata(%s)+graphql"
          % (obj_id, plural, rec_id, name_field))
    print("CENSUS_PORT_MECH=%s" % mech)
    legs = (
        ("rp-leaf-no-subfields", "query{ recordPermissions(targets: []) { %s } }" % LEAF, None),
        ("rp-empty-list-sub", "query{ recordPermissions(targets: []) { %s } }" % SUBS, None),
        ("rp-bogus-subfield", "query{ recordPermissions(targets: []) { objectMetadataId recordId permissions { notAFlag } } }", None),
        ("rp-unknown-pair-sub", CORE_QUERY, {"targets": [{"objectMetadataId": BOGUS, "recordId": BOGUS}]}),
        ("rp-real-pair-sub", CORE_QUERY, {"targets": [{"objectMetadataId": obj_id, "recordId": rec_id}]}),
    )
    for name, query, variables in legs:
        st, hdr, raw = ask(query, variables=variables)
        print("side=port plane=metadata leg=%s %s" % (name, shape(st, hdr, raw)))
    for name, query, variables in legs[3:]:
        st, hdr, raw = ask(query, path="/graphql", variables=variables)
        print("side=port plane=core leg=%s %s" % (name, shape(st, hdr, raw)))
    after, _ = census()
    print("CENSUS_PORT_AFTER=%s" % after)
elif SECTION == "planeprobe":
    # `NOTE` lines on purpose: the emitter's side grammar ignores them, so this settles a claim without
    # re-keying a published row. A core-plane refusal that says only `Cannot query field "recordPermissions"`
    # (one error) where the reference says `Unknown type "RecordTargetInput"` plus it (two errors) is an
    # inference about which types each core schema registers - asking `__type` per plane turns it into a reading.
    PROBE = 'query{ __type(name: "%s"){ name kind inputFields{ name } fields{ name } } }'
    for name in ("RecordTargetInput", "RecordPermissionsResult", "RecordPermissionsDTO"):
        for plane, path in (("core", "/graphql"), ("metadata", "/metadata")):
            node = (doc_of(ask(PROBE % name, path=path)[2]).get("data") or {}).get("__type")
            if node:
                members = [f["name"] for f in node.get("inputFields") or []] or \
                          [f["name"] for f in node.get("fields") or []]
                print("NOTE port-planeprobe plane=%s type=%s declared kind=%s members=[%s]"
                      % (plane, name, node.get("kind"), " ".join(members)))
            else:
                print("NOTE port-planeprobe plane=%s type=%s absent" % (plane, name))
elif SECTION == "contract":
    for name, variables in CONTRACT_LEGS:
        raw_line("port", name, CONTRACT_QUERY, variables, "/metadata", 420)
    for name, variables in CONTRACT_LEGS:
        raw_line("port-core", name, CONTRACT_QUERY, variables, "/graphql", 420)
elif SECTION == "raw":
    for name, variables in RAW_LEGS:
        raw_line("port/metadata", name, CORE_QUERY, variables, "/metadata", 700)
    for name, variables in RAW_LEGS:
        raw_line("port/core", name, CORE_QUERY, variables, "/graphql", 700)
else:
    sys.exit("SECTION must be leaf|shape|dto|nest|contract|raw|planeprobe")
