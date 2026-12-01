"""Probe the LIVE reference for HTTP status + GraphQL error shapes per scenario, for the parity root ops.

Scenarios per op: (a) unknown selection field under the root, (b) missing/invalid argument,
plus a variable-coercion variant and (c) unauthenticated call. Read-only: never writes the ref DB.
"""

import json
import os
import urllib.error
import urllib.request

REF = json.load(open(os.environ.get("REF_TARGET_FILE", "/tmp/ref-token-creds.json")))

# name -> (endpoint, op_kind, base_valid_query, scenarios)
# scenarios: list of (label, query_or_None_for_same_base_with_no_auth_flag)
OPS = {
    "trackAnalytics": {
        "endpoint": "/metadata",
        "valid": 'mutation T($type: AnalyticsType!){ trackAnalytics(type:$type, name:"x"){ success __typename } }',
        "vars": {"type": "TRACK"},
        "unknown_subfield": ('mutation{ trackAnalytics(type: TRACK){ success bogusZzz } }', {}),
        "missing_required_arg": ('mutation{ trackAnalytics(name:\"x\"){ success } }', {}),
        "invalid_enum_literal": ('mutation{ trackAnalytics(type: NOT_A_REAL_TYPE){ success } }', {}),
        "variable_coercion": ('mutation T($type: AnalyticsType!){ trackAnalytics(type:$type){ success } }', {"type": "NOT_A_REAL_TYPE"}),
    },
    "findManyApplications": {
        "endpoint": "/metadata",
        "valid": "query{ findManyApplications{ id __typename } }",
        "vars": {},
        "unknown_subfield": "query{ findManyApplications{ id bogusZzz } }",
        "unknown_root_arg": "query{ findManyApplications(bogusArg: 1){ id } }",
    },
    "myConnectedAccounts": {
        "endpoint": "/metadata",
        "valid": "query{ myConnectedAccounts{ id __typename } }",
        "vars": {},
        "unknown_subfield": "query{ myConnectedAccounts{ id bogusZzz } }",
    },
    "frontComponents": {
        "endpoint": "/metadata",
        "valid": "query{ frontComponents{ id __typename } }",
        "vars": {},
        "unknown_subfield": "query{ frontComponents{ id bogusZzz } }",
    },
    "findManyLogicFunctions": {
        "endpoint": "/metadata",
        "valid": "query{ findManyLogicFunctions{ id __typename } }",
        "vars": {},
        "unknown_subfield": "query{ findManyLogicFunctions{ id bogusZzz } }",
    },
    "navigationMenuItems": {
        "endpoint": "/metadata",
        "valid": "query{ navigationMenuItems{ id __typename } }",
        "vars": {},
        "unknown_subfield": "query{ navigationMenuItems{ id bogusZzz } }",
        "root_total_count": "query{ navigationMenuItems{ totalCount } }",
    },
    "minimalMetadata": {
        "endpoint": "/metadata",
        "valid": "query{ minimalMetadata{ collectionHashes{ collectionName hash __typename } } }",
        "vars": {},
        "unknown_subfield": "query{ minimalMetadata{ collectionHashes{ collectionName bogusZzz } } }",
        "unknown_root_subfield": "query{ minimalMetadata{ bogusZzz } }",
    },
    "objects": {
        "endpoint": "/metadata",
        "valid": "query{ objects(paging:{first:1}, filter:{}){ edges{ node{ id } } __typename } }",
        "vars": {},
        "unknown_subfield": "query{ objects(paging:{first:1}, filter:{}){ bogusZzz } }",
        "missing_required_arg": "query{ objects{ totalCount } }",
        "unknown_total_count": "query{ objects(paging:{first:1}, filter:{}){ totalCount } }",
        "invalid_arg_literal": "query{ objects(paging: 5, filter:{}){ totalCount } }",
    },
    "getPageLayouts": {
        "endpoint": "/metadata",
        "valid": "query{ getPageLayouts(pageLayoutType: RECORD_PAGE){ id __typename } }",
        "vars": {},
        "unknown_subfield": "query{ getPageLayouts(pageLayoutType: RECORD_PAGE){ id bogusZzz } }",
        "invalid_enum_literal": "query{ getPageLayouts(pageLayoutType: NOT_A_TYPE){ id } }",
        "variable_coercion": "query G($t: PageLayoutType){ getPageLayouts(pageLayoutType:$t){ id } }",
        "variable_coercion_vars": {"t": "NOT_A_TYPE"},
    },
    "checkUserExists": {
        "endpoint": "/metadata",
        "valid": 'query C($email: String!){ checkUserExists(email:$email){ exists __typename } }',
        "vars": {"email": "probe@example.test"},
        "unknown_subfield": "query{ checkUserExists(email:\"a@b.test\"){ exists bogusZzz } }",
        "missing_required_arg": "query{ checkUserExists{ exists } }",
        "variable_coercion": 'query C($email: String!){ checkUserExists(email:$email){ exists } }',
        "variable_coercion_vars": {"email": 12345},
    },
    "aggregatePeople": {
        "endpoint": "/graphql",
        "valid": "query A($filter: PersonFilterInput){ people(filter:$filter){ totalCount __typename } }",
        "vars": {"filter": {}},
        "unknown_subfield": "query{ people(filter:{}){ totalCount bogusZzz } }",
        "missing_required_arg": "query{ people{ totalCount } }",
    },
    "findOneWorkspaceMember": {
        "endpoint": "/graphql",
        "valid": "query F($id: UUID!){ workspaceMember(filter:{id:{eq:$id}}){ id __typename } }",
        "vars": {"id": "00000000-0000-0000-0000-000000000000"},
        "unknown_subfield": "query{ workspaceMember(filter:{id:{eq:\"00000000-0000-0000-0000-000000000000\"}}){ id bogusZzz } }",
        "missing_required_arg": "query{ workspaceMember{ id } }",
    },
    "permissionTree": {
        "endpoint": "/metadata",
        "valid": "query{ findManyApplications{ defaultLogicFunctionRole{ objectPermissions{ canReadObjectRecords restrictedFields rowLevelPermissionPredicates{ operand } } workspaceMembers{ name{ firstName } roles{ id } } } } }",
        "vars": {},
        "unknown_subfield": "query{ findManyApplications{ defaultLogicFunctionRole{ objectPermissions{ bogusZzz } } } }",
        "unknown_nested_subfield": "query{ findManyApplications{ defaultLogicFunctionRole{ workspaceMembers{ name{ bogusZzz } } } } }",
        "unknown_deep_subfield": "query{ findManyApplications{ defaultLogicFunctionRole{ apiKeys{ bogusZzz } } } }",
    },
    "applicationTokenPair": {
        "endpoint": "/metadata",
        "valid": "query{ frontComponents{ applicationTokenPair{ applicationAccessToken{ token expiresAt } } } }",
        "vars": {},
        "unknown_subfield": "query{ frontComponents{ applicationTokenPair{ applicationAccessToken{ bogusZzz } } } }",
    },
    "pageLayoutTabWidgets": {
        "endpoint": "/metadata",
        "valid": 'query{ getPageLayoutTabs(pageLayoutId:"00000000-0000-4000-8000-000000000001"){ widgets{ id } } }',
        "vars": {},
        "unknown_subfield": 'query{ getPageLayoutTabs(pageLayoutId:"00000000-0000-4000-8000-000000000001"){ widgets{ bogusZzz } } }',
    },
    "legacyViewRoots": {
        "endpoint": "/metadata",
        "valid": "query{ getViews{ id } }",
        "vars": {},
        "unknown_root_subfield": "query{ views{ id } }",
        "unknown_root_fields": "query{ viewFields{ id } }",
        "unknown_root_filter": "query{ viewFilters{ id } }",
        "unknown_root_sort": "query{ viewSorts{ id } }",
    },
    "currentUser": {
        "endpoint": "/metadata",
        "valid": "query{ currentUser{ id deviceSessions{ id __typename } } }",
        "vars": {},
        "unknown_subfield": "query{ currentUser{ id bogusZzz } }",
    },
}

SCENARIOS = [
    "valid",
    "unknown_subfield",
    "unknown_nested_subfield",
    "unknown_deep_subfield",
    "unknown_root_subfield",
    "unknown_root_fields",
    "unknown_root_filter",
    "unknown_root_sort",
    "unknown_root_arg",
    "missing_required_arg",
    "invalid_enum_literal",
    "invalid_arg_literal",
    "unknown_total_count",
    "root_total_count",
    "variable_coercion",
]


def call(endpoint, query, variables=None, token=None):
    origin = REF["origin"]
    host = origin.split("://", 1)[1]
    if host.startswith("localhost:") or ".localhost" in host:
        url = "http://127.0.0.1" + host.split(".localhost", 1)[1] + endpoint
    else:
        url = origin + endpoint
    body = json.dumps({"query": query, "variables": variables or {}}).encode()
    headers = {"Content-Type": "application/json"}
    use = REF["token"] if token is None else token
    if use:
        headers["Authorization"] = "Bearer " + use
    if host.startswith("localhost:") or ".localhost" in host:
        headers["Host"] = host
    req = urllib.request.Request(url, data=body, headers=headers, method="POST")
    try:
        with urllib.request.urlopen(req, timeout=90) as r:
            return r.status, json.loads(r.read())
    except urllib.error.HTTPError as e:
        raw = e.read()
        try:
            return e.code, json.loads(raw)
        except Exception:
            return e.code, {"_nonjson": raw[:200].decode("utf8", "replace")}


def summarize(status, payload):
    errors = payload.get("errors") or []
    out = {
        "http": status,
        "hasData": payload.get("data") is not None,
        "errors": [
            {
                "message": e.get("message"),
                "code": (e.get("extensions") or {}).get("code"),
                "subCode": (e.get("extensions") or {}).get("subCode"),
            }
            for e in errors
        ],
    }
    return out


results = {}
for op, cfg in OPS.items():
    entry = {"endpoint": cfg["endpoint"]}
    for scen in SCENARIOS:
        q = cfg.get(scen)
        if q is None and scen != "unauthenticated":
            continue
        if scen == "variable_coercion":
            vars_ = cfg.get("variable_coercion_vars", cfg.get("vars", {}))
        elif scen == "valid":
            vars_ = cfg.get("vars", {})
        else:
            vars_ = {}
        if isinstance(q, tuple):
            q, vars_ = q
        status, payload = call(cfg["endpoint"], q, vars_)
        entry[scen] = summarize(status, payload)
    status, payload = call(cfg["endpoint"], cfg["valid"], cfg.get("vars", {}), token="")
    entry["unauthenticated_no_header"] = summarize(status, payload)
    results[op] = entry

out_path = os.environ.get(
    "OUT_FILE",
    "/Users/tonminh-mac/Documents/GitHub/nudge/.worktrees/server-validation/rust/parity/backend/validation-probe-2026-12-01.json",
)
json.dump(results, open(out_path, "w"), indent=2)
for op, e in results.items():
    print("====", op, "(" + e["endpoint"] + ")")
    for scen in [k for k in e if k != "endpoint"]:
        s = e[scen]
        errs = "; ".join(
            "%s/%s" % (x["code"], x["subCode"] or "-") for x in s["errors"]
        )
        msg = (s["errors"][0]["message"][:80] if s["errors"] else "")
        print("  %-22s http=%s data=%s [%s] %s" % (scen, s["http"], s["hasData"], errs, msg))
print("\nwrote", out_path)
