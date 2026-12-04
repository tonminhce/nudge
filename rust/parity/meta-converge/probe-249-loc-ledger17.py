"""Capture locations for the 17 error-hasLocations ledger cases, both sides.

Documents mirror rust/tools/api-surface-diff.py's metadata-plane error battery exactly
(CASE_FIELDS["metadata"], mk() documents, metadata_union_cases()). All documents are
read-only by construction (argument-less mutations cannot execute; assert_cases_cannot_persist
guarantees it in the differ). usage: mc-loc-ledger17.py <ref-token.json> <port-token.json> <out-json>
"""
import json
import sys
import urllib.error
import urllib.request

NULL_ID = "11111111-1111-1111-1111-111111111111"

CASES = [
    ("unknown-field", 'query{ objects(paging: { first: 1 }) { edges { node { bogusZzz } } } }'),
    ("unknown-field-under-connection-node",
     "{ objects(paging:{first:1}){ edges{ node{ id bogusZzz } } } }"),
    ("unknown-argument", "query{ objects(paging: { bogusZzz: 1 }){ edges{ node{ id } } } }"),
    ("wrong-argument-type", 'query{ objects(paging: { first: "one" }){ edges{ node{ id } } } }'),
    ("missing-required-argument", "query{ getPageLayoutWidget { id } }"),
    ("selection-under-scalar",
     "{ objects(paging:{first:1}){ edges{ node{ id { bogus } } } } }"),
    ("anonymous-subscription-introspection",
     "subscription { __schema { queryType { name } } }"),
    ("page-layout-create-bad-payload", "mutation{ createPageLayout { id } }"),
    ("page-layout-destroy-bad-payload", "mutation{ destroyPageLayout { id } }"),
    ("chart-data-missing-input", "query{ barChartData{ data } }"),
    ("chart-data-non-numeric-aggregate",
     'query{ barChartData(filter:{}, groupBy:[{field:"name",function:COUNT}]) { data } }'),
    ("union-unknown-type-condition:CommandMenuItemPayload",
     "query{ commandMenuItems{ payload { ... on Nope { x } } } }"),
    ("union-real-member-condition:CommandMenuItemPayload",
     "query{ commandMenuItems{ payload { ... on PathCommandMenuItemPayload { x } } } }"),
    ("union-unknown-type-condition:PageLayoutWidgetPosition",
     'query{ getPageLayoutWidget(id:"%s"){ position { ... on Nope { x } } } }' % NULL_ID),
    ("union-real-member-condition:PageLayoutWidgetPosition",
     'query{ getPageLayoutWidget(id:"%s"){ position { ... on PageLayoutWidgetGridPosition { x } } } }'
     % NULL_ID),
    ("union-unknown-type-condition:WidgetConfiguration",
     'query{ getPageLayoutWidget(id:"%s"){ configuration { ... on Nope { x } } } }' % NULL_ID),
    ("union-real-member-condition:WidgetConfiguration",
     'query{ getPageLayoutWidget(id:"%s"){ configuration { ... on BarChartConfiguration { x } } } }'
     % NULL_ID),
]


def post(base, headers, query):
    request = urllib.request.Request(
        base + "/metadata",
        data=json.dumps({"query": query}).encode(),
        headers={**headers, "Content-Type": "application/json"},
    )
    try:
        with urllib.request.urlopen(request, timeout=25) as response:
            return response.status, json.loads(response.read())
    except urllib.error.HTTPError as error:
        try:
            return error.code, json.loads(error.read())
        except Exception:
            return error.code, {}
    except Exception as error:  # noqa: BLE001
        return 0, {"unreachable": str(error)}


def headers_of(path):
    data = json.load(open(path))
    token = data["token"]
    host = data.get("origin", "").replace("https://", "").replace("http://", "")
    headers = {"Authorization": f"Bearer {token}"}
    if host:
        headers["Host"] = host
    return headers


ref_headers = headers_of(sys.argv[1])
port_headers = headers_of(sys.argv[2])
rows = []
for name, doc in CASES:
    ref_code, ref_body = post("http://127.0.0.1:3001", ref_headers, doc)
    port_code, port_body = post("http://127.0.0.1:3051", port_headers, doc)
    ref_errors = ref_body.get("errors") or []
    port_errors = port_body.get("errors") or []
    ref_loc = [e.get("locations") for e in ref_errors]
    port_loc = [e.get("locations") for e in port_errors]
    match = ref_loc == port_loc and (ref_code == port_code)
    print(f"== {name} match={match}")
    print("  ref ", ref_code, [m.get("message", "")[:70] for m in ref_errors], ref_loc)
    print("  port", port_code, [m.get("message", "")[:70] for m in port_errors], port_loc)
    rows.append({
        "case": name,
        "document": doc,
        "ref": {"http": ref_code,
                "messages": [e.get("message", "") for e in ref_errors],
                "locations": ref_loc},
        "port": {"http": port_code,
                 "messages": [e.get("message", "") for e in port_errors],
                 "locations": port_loc},
        "match": match,
    })

with open(sys.argv[3], "w") as out:
    json.dump({
        "capturedAt": sys.argv[4] if len(sys.argv) > 4 else "",
        "port": ":3051 (da70b2bd binary; metadata/ unchanged through 0020463a)",
        "ledgerCases": 17,
        "legs": rows,
    }, out, indent=2)
    out.write("\n")
print("WROTE", sys.argv[3])
