#!/usr/bin/env python3
"""Capture the scalar foreign-key sibling fields of the core plane.

Reads the object-fk-id-scalar rows out of the api-surface-diff ledger, then
introspects every affected type on both planes and records the exact type
strings. Also captures live rows so the null/empty behaviour of an absent
relation is measured rather than assumed.

    python3 rust/tools/capture-core-fk-scalar.py [--side both]

Once the ledger stops reporting the family, the case list is read back from OUT so the
comparison keeps covering the same 73 fields; a single-leg run merges into the other leg
already stored in OUT instead of dropping it.

Environment overrides: REF_TOKEN_FILE, REF_CREDS_FILE, PORT_ORIGIN,
PORT_TOKEN_FILE, LEDGER, OUT, RUN_DATE.
"""

import json
import os
import sys
import urllib.error
import urllib.request

REPO = os.environ.get("REPO_ROOT") or os.path.abspath(
    os.path.join(os.path.dirname(__file__), "..", "..")
)
REF_TOKEN_FILE = os.environ.get("REF_TOKEN_FILE", "/tmp/corefk-ref-token.json")
REF_CREDS_FILE = os.environ.get("REF_CREDS_FILE", "/tmp/nudge-ref-creds.json")
PORT_TOKEN_FILE = os.environ.get("PORT_TOKEN_FILE", "/tmp/nudge-token-mine.json")
PORT_ORIGIN = os.environ.get("PORT_ORIGIN", "http://127.0.0.1:3000")
LEDGER = os.environ.get(
    "LEDGER", os.path.join(REPO, "rust/parity/backend/api-surface-diff-2026-12-02.json")
)
OUT = os.environ.get("OUT", os.path.join(REPO, "rust/parity/backend/core-fk-scalar-2026-12-02.json"))
RUN_DATE = os.environ.get("RUN_DATE", "2026-12-02")

TYPE_CHAIN = (
    "kind name ofType { kind name ofType { kind name ofType { kind name ofType { kind name } } } }"
)
FIELDS_QUERY = (
    "query($n:String!){ __type(name:$n){ name kind fields(includeDeprecated: true)"
    "{ name type { %s } } } }" % TYPE_CHAIN
)

SAMPLES = [
    ("Person", ["id", "name", "companyId", "jobTitle", "createdBy", "updatedBy"]),
    ("TimelineActivity", ["id", "targetCompanyId", "targetNoteId", "workspaceMemberId"]),
    ("NoteTarget", ["id", "noteId", "targetCompanyId", "targetPersonId"]),
    ("MessageThreadTarget", ["id", "messageThreadId", "targetCompanyId", "targetPersonId"]),
    ("TaskTarget", ["id", "taskId", "targetCompanyId", "targetPersonId"]),
    ("AgentChatThreadParticipant", ["id", "threadId", "workspaceMemberId"]),
    ("Company", ["id", "name", "accountOwnerId", "actors", "createdBy"]),
    ("Opportunity", ["id", "companyId", "ownerId", "pointOfContactId"]),
    ("Attachment", ["id", "targetCompanyId", "targetAgentChatThreadId", "targetDashboardId"]),
    ("MessageChannelMessageAssociation", ["id", "messageId", "messageThreadId"]),
]


def loopback(origin):
    host = origin.split("://", 1)[1]
    if ".localhost" in host or host.startswith("localhost:"):
        return "http://127.0.0.1" + host.split(".localhost", 1)[-1], host
    return origin, None


def post(url, token, host, query, variables=None):
    headers = {"Content-Type": "application/json"}
    if host:
        headers["Host"] = host
    if token:
        headers["Authorization"] = "Bearer " + token
    body = {"query": query}
    if variables is not None:
        body["variables"] = variables
    req = urllib.request.Request(url, data=json.dumps(body).encode(), headers=headers, method="POST")
    try:
        with urllib.request.urlopen(req, timeout=120) as resp:
            raw = resp.read().decode("utf-8", "replace")
            return resp.status, json.loads(raw), raw
    except urllib.error.HTTPError as err:
        raw = err.read().decode("utf-8", "replace")
        try:
            return err.code, json.loads(raw), raw
        except ValueError:
            return err.code, {"_raw": raw[:400]}, raw
    except Exception as exc:
        return 0, {"_transport": str(exc)[:200]}, ""


def post_json(url, token, host, query, variables=None):
    status, body, _ = post(url, token, host, query, variables)
    return status, body


def type_text(node):
    if not node:
        return None
    kind = node.get("kind")
    if kind == "NON_NULL":
        return (type_text(node.get("ofType")) or "") + "!"
    if kind == "LIST":
        return "[" + (type_text(node.get("ofType")) or "") + "]"
    return node.get("name")


def fk_cases():
    ledger = json.load(open(LEDGER))
    rows = [
        r
        for r in ledger["rows"]
        if r.get("surface") == "core/dto"
        and r.get("kind") == "dto-field-missing"
        and r["case"].split(".")[-1].endswith("Id")
    ]
    cases = sorted(r["case"] for r in rows if not (r.get("note") or "").startswith("data-derived"))
    fixture = sorted(r["case"] for r in rows if (r.get("note") or "").startswith("data-derived"))
    source = "ledger"
    if not cases and os.path.exists(OUT):
        with open(OUT, encoding="utf-8") as handle:
            previous = json.load(handle)
        cases = list(previous.get("cases") or [])
        fixture = list(previous.get("fixtureCases") or [])
        source = "prior artifact"
    return cases, fixture, source


def type_names(cases):
    return sorted({case.split(".")[0] for case in cases})


def fields_of(base, token, host, name):
    status, body = post_json(base + "/graphql", token, host, FIELDS_QUERY, {"n": name})
    node = ((body.get("data") or {}).get("__type")) or {}
    out = {}
    for field in node.get("fields") or []:
        out[field["name"]] = type_text(field.get("type"))
    return status, out, body.get("errors")


def capture(side, base, token, host, cases):
    names = type_names(cases)
    types = {}
    for name in names:
        status, fields, errors = fields_of(base, token, host, name)
        scalars = {}
        for field, kind in sorted(fields.items()):
            if field.endswith("Id") or field == "id":
                scalars[field] = kind
        types[name] = {
            "httpStatus": status,
            "fieldCount": len(fields),
            "idScalars": scalars,
            "introspectionErrors": errors,
        }
        types[name]["_fields"] = fields
    by_case = {}
    for case in cases:
        name, field = case.split(".", 1)
        scalars = types.get(name, {}).get("idScalars", {})
        fields = types.get(name, {}).get("_fields", {})
        relation = field[: -len("Id")]
        by_case[case] = {
            "declared": field in scalars,
            "type": scalars.get(field),
            "relationField": relation,
            "relationFieldType": fields.get(relation),
        }
    samples = {}
    for name, wanted in SAMPLES:
        _, fields, _ = fields_of(base, token, host, name)
        samples[name] = {
            "scalarSiblings": {
                field: kind for field, kind in sorted(fields.items()) if field.endswith("Id")
            },
            "requested": {field: fields.get(field) for field in wanted},
        }
    for entry in types.values():
        entry.pop("_fields", None)
    return {"url": base, "types": types, "cases": by_case, "samples": samples}


def live_rows(side, base, token, host):
    out = {}
    documents = {
        "personWithCompany": "{ people(first:2){ edges { node { id name companyId jobTitle "
        "company { id name } } } } }",
        "personScalarFirst": "{ people(first:2){ edges { node { id companyId company { id } "
        "name } } } }",
        "personRelationOnly": "{ people(first:2){ edges { node { id name company { id name } } "
        "} } }",
        "personWithoutCompany": "{ people(first:60, filter:{companyId:{is:NULL}}){ edges { node "
        "{ id name companyId company { id name } } } } }",
        "timelineActivityTargets": "{ timelineActivities(first:5){ edges { node { id "
        "targetCompanyId targetNoteId targetPersonId workspaceMemberId } } } }",
        "noteTarget": "{ noteTargets(first:3){ edges { node { id noteId targetCompanyId "
        "targetPersonId note { id } } } } }",
        "taskTarget": "{ taskTargets(first:3){ edges { node { id taskId targetCompanyId "
        "targetPersonId } } } }",
        "opportunity": "{ opportunities(first:3){ edges { node { id companyId ownerId "
        "pointOfContactId } } } }",
        "companyOwner": "{ companies(first:3){ edges { node { id name accountOwnerId } } } }",
        "messageThreadTarget": "{ messageThreadTargets(first:3){ edges { node { id "
        "messageThreadId targetCompanyId } } } }",
    }
    for label, query in documents.items():
        status, body, raw = post(base + "/graphql", token, host, query)
        out[label] = {
            "document": query,
            "httpStatus": status,
            "rawBody": raw,
            "body": body,
        }
    return out


def shape_of(node):
    if isinstance(node, dict):
        return {key: shape_of(value) for key, value in node.items()}
    if isinstance(node, list):
        return [shape_of(value) for value in node]
    return type(node).__name__


def without_ids(node):
    if isinstance(node, dict):
        return {
            key: without_ids(value)
            for key, value in node.items()
            if not (key == "id" or key.endswith("Id"))
        }
    if isinstance(node, list):
        return [without_ids(value) for value in node]
    return node


def compare_rows(result):
    verdict = {}
    ref = result["liveRows"].get("reference", {})
    port = result["liveRows"].get("port", {})
    for label in sorted(set(ref) & set(port)):
        ref_body = ref[label]["body"]
        port_body = port[label]["body"]
        verdict[label] = {
            "referenceShape": shape_of(ref_body),
            "portShape": shape_of(port_body),
            "identicalAfterIdStripping": without_ids(ref_body) == without_ids(port_body),
        }
    result["rowCompare"] = verdict
    return verdict


def nullability_agreement(result, cases):
    ref = result["surfaces"].get("reference", {}).get("cases", {})
    port = result["surfaces"].get("port", {}).get("cases", {})
    summary = {"both": 0, "missingOnPort": [], "typeMismatch": [], "extraOnPort": []}
    for case in cases:
        declared_ref = ref.get(case, {}).get("declared")
        declared_port = port.get(case, {}).get("declared")
        if declared_ref and declared_port:
            summary["both"] += 1
            if ref[case]["type"] != port[case]["type"]:
                summary["typeMismatch"].append(
                    "%s ref=%s port=%s" % (case, ref[case]["type"], port[case]["type"])
                )
        elif declared_ref:
            summary["missingOnPort"].append(case)
        elif declared_port:
            summary["extraOnPort"].append(case)
    result["nullability"] = summary
    return summary


AGGREGATE_OPERATIONS = (
    "countUniqueValues",
    "countEmpty",
    "countNotEmpty",
    "percentageEmpty",
    "percentageNotEmpty",
)

AGGREGATE_TYPES = (
    "NoteTargetConnection",
    "NoteTargetGroupByConnection",
    "TaskTargetConnection",
    "TaskTargetGroupByConnection",
    "TimelineActivityConnection",
    "TimelineActivityGroupByConnection",
    "AttachmentConnection",
    "AttachmentGroupByConnection",
    "MessageThreadTargetConnection",
    "MessageThreadTargetGroupByConnection",
    "CalendarEventTargetConnection",
    "CalendarEventTargetGroupByConnection",
    "AgentChatThreadTargetConnection",
    "AgentChatThreadTargetGroupByConnection",
    "NoteTarget",
    "TaskTarget",
    "TimelineActivity",
    "Attachment",
    "MessageThreadTarget",
    "CalendarEventTarget",
    "AgentChatThreadTarget",
    "PersonConnection",
    "PersonGroupByConnection",
    "CompanyConnection",
    "CompanyGroupByConnection",
    "OpportunityConnection",
    "OpportunityGroupByConnection",
    "Person",
    "Company",
    "Opportunity",
)


def aggregate_leg(side, base, token, host):
    captured = {}
    for name in AGGREGATE_TYPES:
        document = '{ __type(name: "%s") { name fields { name } } }' % name
        status, payload = post_json(base + "/graphql", token, host, document)
        node = (payload.get("data") or {}).get("__type")
        if not node:
            captured[name] = {
                "status": status,
                "error": (payload.get("errors") or [{}])[0].get("message", "no type"),
                "fields": [],
                "aggregates": [],
            }
            continue
        fields = [field["name"] for field in node["fields"]]
        captured[name] = {
            "status": status,
            "fieldCount": len(fields),
            "fields": fields,
            "aggregates": [
                field
                for field in fields
                if field.startswith(AGGREGATE_OPERATIONS)
            ],
        }
    errored = [name for name, entry in captured.items() if entry.get("error")]
    if errored:
        raise SystemExit(
            "%s leg failed for %d/%d types: %s"
            % (side, len(errored), len(AGGREGATE_TYPES), captured[errored[0]]["error"])
        )
    return captured


def aggregate_compare(result):
    ref = result["aggregateLeg"]["reference"]
    port = result["aggregateLeg"]["port"]
    summary = {}
    for name in AGGREGATE_TYPES:
        ref_aggs = set(ref.get(name, {}).get("aggregates", []))
        port_aggs = set(port.get(name, {}).get("aggregates", []))
        ref_fields = set(ref.get(name, {}).get("fields", []))
        port_fields = set(port.get(name, {}).get("fields", []))
        summary[name] = {
            "referenceFieldCount": len(ref_fields),
            "portFieldCount": len(port_fields),
            "referenceAggregateCount": len(ref_aggs),
            "portAggregateCount": len(port_aggs),
            "aggregateExtrasOnPort": sorted(port_aggs - ref_aggs),
            "aggregateMissingOnPort": sorted(ref_aggs - port_aggs),
            "fieldExtrasOnPort": sorted(port_fields - ref_fields),
            "fieldMissingOnPort": sorted(ref_fields - port_fields),
        }
    return summary


def main():
    sides = ["reference", "port"]
    if "--side" in sys.argv:
        requested = sys.argv[sys.argv.index("--side") + 1]
        sides = ["reference", "port"] if requested == "both" else [requested]
    cases, fixture_cases, case_source = fk_cases()
    with_aggregates = "--aggregates" in sys.argv
    print("cases from the %s: %d product, %d fixture" % (case_source, len(cases), len(fixture_cases)))
    result = {
        "measuredAt": RUN_DATE,
        "ledger": os.path.relpath(LEDGER, REPO),
        "caseCount": len(cases),
        "cases": cases,
        "fixtureCaseCount": len(fixture_cases),
        "fixtureCases": fixture_cases,
        "referenceHostHeader": None,
        "surfaces": {},
        "liveRows": {},
    }
    probe = [case for case in fixture_cases if case.split(".")[1].endswith("ProbeId")]
    if "reference" in sides:
        ref_token = json.load(open(REF_TOKEN_FILE))
        ref_creds = json.load(open(REF_CREDS_FILE))
        ref_base, ref_host = loopback(ref_token.get("origin") or ref_creds["origin"])
        result["referenceHostHeader"] = ref_host
    else:
        ref_token = ref_base = ref_host = None
    if "port" in sides:
        port_token = json.load(open(PORT_TOKEN_FILE))
        port_base, port_host = loopback(PORT_ORIGIN)
    else:
        port_token = port_base = port_host = None
    both_legs = len(sides) > 1
    if os.path.exists(OUT) and not both_legs:
        with open(OUT, encoding="utf-8") as handle:
            previous = json.load(handle)
        for side in ("reference", "port"):
            if side not in sides:
                result["surfaces"][side] = (previous.get("surfaces") or {}).get(side, {})
                result["liveRows"][side] = (previous.get("liveRows") or {}).get(side, {})
                result["aggregateLeg"] = previous.get("aggregateLeg") or {}
        both_legs = bool(result["surfaces"].get("reference")) and bool(
            result["surfaces"].get("port")
        )
    for side in sides:
        if side == "reference":
            token, base, host = ref_token["token"], ref_base, ref_host
        else:
            token, base, host = port_token["token"], port_base, port_host
        surface = capture(side, base, token, host, cases + fixture_cases)
        surface["cases"] = {
            case: meta
            for case, meta in surface["cases"].items()
            if case not in fixture_cases or case in probe
        }
        result["surfaces"][side] = surface
        result["liveRows"][side] = live_rows(side, base, token, host)
        if with_aggregates:
            result.setdefault("aggregateLeg", {})[side] = aggregate_leg(side, base, token, host)
    if both_legs:
        result["rowCompare"] = compare_rows(result)
        result["nullability"] = nullability_agreement(result, cases + fixture_cases)
        legs = result.get("aggregateLeg") or {}
        if with_aggregates and legs.get("reference") and legs.get("port"):
            result["aggregateCompare"] = aggregate_compare(result)
    with open(OUT, "w", encoding="utf-8") as handle:
        json.dump(result, handle, indent=1, sort_keys=True)
    for side, surface in result["surfaces"].items():
        wanted = sum(1 for c in cases if surface["cases"].get(c, {}).get("declared"))
        leaked = [c for c in probe if surface["cases"].get(c, {}).get("declared")]
        print(
            "%s: %d/%d cases declared; probe-shaped siblings: %s"
            % (side, wanted, len(cases), leaked)
        )
    if "nullability" in result:
        summary = result["nullability"]
        print(
            "agreement: %d/%d both declared, %d missing on port, %d type mismatches, %d extra"
            % (summary["both"], len(cases) + len(fixture_cases), len(summary["missingOnPort"]),
               len(summary["typeMismatch"]), len(summary["extraOnPort"]))
        )
        for detail in summary["typeMismatch"]:
            print("  mismatch", detail)
        for case in summary["extraOnPort"]:
            print("  extra", case)
    if "rowCompare" in result:
        for label, entry in result["rowCompare"].items():
            same = json.dumps(entry["referenceShape"], sort_keys=True) == json.dumps(
                entry["portShape"], sort_keys=True
            )
            print("%s: shape %s, identical after id stripping: %s"
                  % (label, "same" if same else "differs", entry["identicalAfterIdStripping"]))
    if "aggregateCompare" in result:
        extra_total = 0
        missing_total = 0
        for name, entry in result["aggregateCompare"].items():
            extra_total += len(entry["aggregateExtrasOnPort"])
            missing_total += len(entry["aggregateMissingOnPort"])
            if entry["aggregateExtrasOnPort"] or entry["aggregateMissingOnPort"]:
                print(
                    "%s: aggregates ref=%d port=%d extra=%s missing=%s"
                    % (
                        name,
                        entry["referenceAggregateCount"],
                        entry["portAggregateCount"],
                        len(entry["aggregateExtrasOnPort"]),
                        len(entry["aggregateMissingOnPort"]),
                    )
                )
                for field in entry["aggregateExtrasOnPort"]:
                    print("  agg-extra", name, field)
                for field in entry["aggregateMissingOnPort"]:
                    print("  agg-missing", name, field)
        print("aggregate family: %d extra on port, %d missing on port" % (extra_total, missing_total))
    print("wrote", OUT)


if __name__ == "__main__":
    main()
