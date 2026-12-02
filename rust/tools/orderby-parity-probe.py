#!/usr/bin/env python3
import json
import os
import urllib.error
import urllib.request

REFERENCE_CREDS = os.environ.get("REFERENCE_CREDS", "/tmp/nudge-ref-creds.json")
PORT_CREDS = os.environ.get("PORT_CREDS", "/tmp/nudge-token-mine.json")
OUTPUT = os.environ.get(
    "ORDERBY_OUTPUT",
    "rust/parity/backend/orderby-parity-live-2026-12-02.json",
)

DOCUMENTS = [
    ("object-form", "query { people(orderBy: { name: { firstName: AscNullsLast } }, first: 5) { edges { node { id } } } }"),
    ("array-form", "query { people(orderBy: [{ name: { firstName: AscNullsLast } }], first: 5) { edges { node { id } } } }"),
    ("invalid-direction", "query { people(orderBy: [{ id: Asc }]) { totalCount } }"),
    ("unknown-field", "query { people(orderBy: [{ nope: AscNullsLast }]) { totalCount } }"),
    ("relation-scalar", "query { people(orderBy: [{ company: AscNullsLast }]) { totalCount } }"),
    ("relation-empty", "query { people(orderBy: [{ company: {} }]) { totalCount } }"),
    ("relation-nested-unknown", "query { people(orderBy: [{ company: { nope: AscNullsLast } }]) { totalCount } }"),
    ("relation-valid", "query { people(orderBy: [{ company: { name: AscNullsLast } }], first: 5) { edges { node { id } } } }"),
    ("composite-scalar", "query { people(orderBy: [{ name: AscNullsLast }]) { totalCount } }"),
    ("composite-unknown", "query { people(orderBy: [{ name: { bogus: AscNullsLast } }]) { totalCount } }"),
    ("composite-invalid-direction", "query { people(orderBy: [{ name: { firstName: Asc } }]) { totalCount } }"),
    ("composite-valid", "query { people(orderBy: [{ name: { firstName: AscNullsLast, lastName: DescNullsFirst } }], first: 5) { edges { node { id } } } }"),
    ("multiple", "query { people(orderBy: [{ jobTitle: AscNullsLast }, { id: DescNullsFirst }], first: 5) { edges { node { id } } } }"),
    ("duplicate-id", "query { people(orderBy: [{ id: AscNullsFirst }, { id: DescNullsLast }], first: 5) { edges { node { id } } } }"),
    ("join-column", "query { people(orderBy: [{ companyId: AscNullsFirst }], first: 5) { edges { node { id } } } }"),
    ("null", "query { people(orderBy: null, first: 5) { edges { node { id } } } }"),
    ("empty-array", "query { people(orderBy: [], first: 5) { edges { node { id } } } }"),
    ("array-null", "query { people(orderBy: [null]) { totalCount } }"),
    ("top-level-string", "query { people(orderBy: \"id\") { totalCount } }"),
]


def load(path):
    with open(path, encoding="utf-8") as handle:
        return json.load(handle)


def post(origin, token, query):
    request = urllib.request.Request(
        origin.rstrip("/") + "/graphql",
        data=json.dumps({"query": query}).encode(),
        headers={
            "Content-Type": "application/json",
            "Authorization": "Bearer " + token,
        },
        method="POST",
    )
    try:
        with urllib.request.urlopen(request, timeout=30) as response:
            return response.status, json.loads(response.read())
    except urllib.error.HTTPError as error:
        return error.code, json.loads(error.read())


def errors(payload):
    return [
        {
            "message": item.get("message"),
            "code": item.get("extensions", {}).get("code"),
            "subCode": item.get("extensions", {}).get("subCode"),
        }
        for item in payload.get("errors", [])
    ]


def main():
    reference = load(REFERENCE_CREDS)
    port = load(PORT_CREDS)
    reference_token = reference.get("accessToken") or reference.get("token")
    port_token = port.get("token") or port.get("accessToken")
    reference_origin = os.environ.get("REFERENCE_ORIGIN") or reference.get(
        "origin", "http://127.0.0.1:3001"
    )
    port_origin = os.environ.get("PORT_ORIGIN") or port.get(
        "origin", "http://127.0.0.1:3000"
    )
    rows = []
    for name, query in DOCUMENTS:
        reference_status, reference_payload = post(
            reference_origin, reference_token, query
        )
        port_status, port_payload = post(port_origin, port_token, query)
        reference_errors = errors(reference_payload)
        port_errors = errors(port_payload)
        verdict = (
            "MATCH"
            if reference_status == port_status and reference_errors == port_errors
            else "DIFF"
        )
        rows.append(
            {
                "name": name,
                "query": query,
                "verdict": verdict,
                "reference": {
                    "status": reference_status,
                    "errors": reference_errors,
                    "data": reference_payload.get("data"),
                },
                "port": {
                    "status": port_status,
                    "errors": port_errors,
                    "data": port_payload.get("data"),
                },
            }
        )
    result = {
        "referenceOrigin": reference_origin,
        "portOrigin": port_origin,
        "documents": len(rows),
        "matches": sum(row["verdict"] == "MATCH" for row in rows),
        "rows": rows,
    }
    os.makedirs(os.path.dirname(OUTPUT) or ".", exist_ok=True)
    with open(OUTPUT, "w", encoding="utf-8") as handle:
        json.dump(result, handle, ensure_ascii=False, indent=2)
    print(f"{result['matches']}/{result['documents']} status+error verdicts match")


if __name__ == "__main__":
    main()
