#!/usr/bin/env python3
"""Capture the scalar foreign-key sibling fields of the core plane.

Reads the object-fk-id-scalar rows out of the api-surface-diff ledger, then
introspects every affected type on both planes and records the exact type
strings. Also captures live rows so the null/empty behaviour of an absent
relation is measured rather than assumed.

    python3 rust/tools/capture-core-fk-scalar.py [--side both]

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
            return resp.status, json.loads(resp.read())
    except urllib.error.HTTPError as err:
        raw = err.read().decode("utf-8", "replace")
        try:
            return err.code, json.loads(raw)
        except ValueError:
            return err.code, {"_raw": raw[:400]}
    except Exception as exc:
        return 0, {"_transport": str(exc)[:200]}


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
    return cases, fixture


def type_names(cases):
    return sorted({case.split(".")[0] for case in cases})


def fields_of(base, token, host, name):
    status, body = post(base + "/graphql", token, host, FIELDS_QUERY, {"n": name})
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
        status, body = post(base + "/graphql", token, host, query)
        out[label] = {
            "document": query,
            "httpStatus": status,
            "body": body,
        }
    return out


def main():
    sides = ["reference", "port"]
    if "--side" in sys.argv:
        sides = [sys.argv[sys.argv.index("--side") + 1]]
    cases, fixture_cases = fk_cases()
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
    ref_token = json.load(open(REF_TOKEN_FILE))
    ref_creds = json.load(open(REF_CREDS_FILE))
    ref_base, ref_host = loopback(ref_token.get("origin") or ref_creds["origin"])
    result["referenceHostHeader"] = ref_host
    port_token = json.load(open(PORT_TOKEN_FILE))
    port_base, port_host = loopback(PORT_ORIGIN)
    probe = [case for case in fixture_cases if case.split(".")[1].endswith("ProbeId")]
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
    with open(OUT, "w", encoding="utf-8") as handle:
        json.dump(result, handle, indent=1, sort_keys=True)
    for side, surface in result["surfaces"].items():
        wanted = sum(1 for c in cases if surface["cases"].get(c, {}).get("declared"))
        leaked = [c for c in probe if surface["cases"].get(c, {}).get("declared")]
        print(
            "%s: %d/%d cases declared; probe-shaped siblings: %s"
            % (side, wanted, len(cases), leaked)
        )
    print("wrote", OUT)


if __name__ == "__main__":
    main()
