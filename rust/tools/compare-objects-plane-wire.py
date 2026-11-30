import json
import os
import re
import sys

REPO_ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))

REFERENCE_CAPTURE = os.path.join(
    REPO_ROOT, "parity", "reference", "reference-people-wire-2026-11-30.json"
)
NUDGE_CAPTURE = os.path.join(
    REPO_ROOT, "parity", "ui", "nudge-people-wire-2026-11-30.json"
)
OUTPUT = os.path.join(
    REPO_ROOT, "parity", "ui", "objects-plane-wire-diff-2026-11-30.json"
)

ROLES = {
    "workspace-by-domain": (["GetPublicWorkspaceDataByDomain"], ["PublicWorkspaceData"]),
    "user-exists": (["CheckUserExists"], []),
    "login-token": (["GetLoginTokenFromCredentials"], ["signIn"]),
    "token-exchange": (["getAuthTokensFromLoginToken"], ["ex"]),
    "current-user": (["GetCurrentUser"], ["currentUser"]),
    "connected-accounts": (["MyConnectedAccounts"], []),
    "minimal-metadata": (["FindMinimalMetadata"], ["objects"]),
    "applications": (["FindManyApplications"], []),
    "object-metadata": (["ObjectMetadataItems"], ["objects"]),
    "views": (
        ["FindAllViews", "FindFieldsWidgetViews", "FindTableWidgetViews"],
        ["views", "viewFields", "viewFilters", "viewSorts"],
    ),
    "record-page-layouts": (["FindAllRecordPageLayouts"], []),
    "record-form-page-layouts": (["FindAllRecordFormPageLayouts"], []),
    "logic-functions": (["FindManyLogicFunctions"], []),
    "navigation-menu-items": (["FindManyNavigationMenuItems"], []),
    "command-menu-items": (["FindManyCommandMenuItems"], ["commandMenuItems"]),
    "front-components": (["FindManyFrontComponents"], []),
    "records": (["FindManyPeople"], ["FindManyPeople"]),
    "record-total-count": (["AggregatePeople"], []),
    "record-created-by-member": (["FindOneWorkspaceMember"], []),
    "event-stream": (["AddQueryToEventStream"], ["AddQueryToEventStream"]),
    "event-subscription": ([], []),
    "analytics": (["TrackAnalytics"], []),
}

ANONYMOUS_PREFIX = {
    "commandMenuItems": "command-menu-items",
    "currentUser": "current-user",
    "objects": "minimal-metadata",
    "viewFields": "views",
    "viewFilters": "views",
    "viewSorts": "views",
    "views": "views",
}


def role_for(name):
    for role, (reference_names, nudge_names) in ROLES.items():
        if name in reference_names or name in nudge_names:
            return role
    if name in ANONYMOUS_PREFIX:
        return ANONYMOUS_PREFIX[name]
    return "unmapped:" + name


def load(path):
    with open(path) as handle:
        return json.load(handle)


def operation_name(request):
    name = request.get("operationName") or request.get("operation")
    if name:
        return name
    body = request.get("postData")
    if not body:
        return None
    try:
        parsed = json.loads(body)
    except json.JSONDecodeError:
        return None
    query = parsed.get("query") or ""
    match = re.match(r"^\s*(query|mutation|subscription)\s*(\{)?", query)
    if match and match.group(2):
        field = re.search(r"\{\s*([A-Za-z0-9_]+)", query)
        if field:
            return field.group(1)
    match = re.match(r"^\s*(query|mutation|subscription)\s+([A-Za-z0-9_]+)", query)
    return match.group(2) if match else None


def query_text(request):
    body = request.get("postData")
    if not body:
        return ""
    try:
        return json.loads(body).get("query") or ""
    except json.JSONDecodeError:
        return ""


def variables(request):
    body = request.get("postData")
    if not body:
        return None
    try:
        return json.loads(body).get("variables")
    except json.JSONDecodeError:
        return None


def endpoint(request):
    url = request.get("url") or ""
    match = re.match(r"https?://[^/]+(/[^/?]*)", url)
    return match.group(1) if match else url


def mask_literals(query):
    return re.sub(r'"[^"]*"', '""', query)


def top_level_fields(query):
    fields = []
    depth = 0
    index = 0
    query = mask_literals(query)
    while index < len(query):
        char = query[index]
        if char == "{":
            depth += 1
            index += 1
            continue
        if char == "}":
            depth -= 1
            index += 1
            continue
        if depth == 1:
            match = re.match(r"\s*([A-Za-z_][A-Za-z0-9_]*)", query[index:])
            if match:
                fields.append(match.group(1))
                index += len(match.group(0))
                continue
        index += 1
    return fields


def argument_names(query):
    names = []
    for match in re.finditer(r"([A-Za-z_][A-Za-z0-9_]*)\s*:", mask_literals(query)):
        names.append(match.group(1))
    return names


def operation_index(capture):
    index = {}
    for request in capture["requests"]:
        name = operation_name(request)
        if not name:
            continue
        index.setdefault(role_for(name), []).append(request)
    return index


def summarize(request):
    query = query_text(request)
    return {
        "operation": operation_name(request),
        "endpoint": endpoint(request),
        "queryText": " ".join(query.split()),
        "variables": variables(request),
        "variableNames": sorted(
            {
                key
                for key in (variables(request) or {})
                if key not in ("__typename",)
            }
        ),
        "declaredVariables": re.findall(
            r"\$([A-Za-z_][A-Za-z0-9_]*)\s*:", query
        ),
        "topLevelFields": top_level_fields(query),
        "arguments": sorted(set(argument_names(query))),
    }


def compare_summaries(reference_sample, nudge_sample):
    differences = []
    if reference_sample["operation"] != nudge_sample["operation"]:
        differences.append(
            {
                "kind": "operation-name",
                "reference": reference_sample["operation"],
                "nudge": nudge_sample["operation"],
            }
        )
    if reference_sample["endpoint"] != nudge_sample["endpoint"]:
        differences.append(
            {
                "kind": "endpoint",
                "reference": reference_sample["endpoint"],
                "nudge": nudge_sample["endpoint"],
            }
        )
    if reference_sample["declaredVariables"] != nudge_sample["declaredVariables"]:
        differences.append(
            {
                "kind": "declared-variables",
                "reference": reference_sample["declaredVariables"],
                "nudge": nudge_sample["declaredVariables"],
            }
        )
    reference_variables = reference_sample["variables"] or {}
    nudge_variables = nudge_sample["variables"] or {}
    if sorted(reference_variables) != sorted(nudge_variables):
        differences.append(
            {
                "kind": "variable-keys",
                "reference": sorted(reference_variables),
                "nudge": sorted(nudge_variables),
            }
        )
    if reference_sample["topLevelFields"] != nudge_sample["topLevelFields"]:
        differences.append(
            {
                "kind": "top-level-fields",
                "reference": reference_sample["topLevelFields"],
                "nudge": nudge_sample["topLevelFields"],
            }
        )
    if reference_sample["arguments"] != nudge_sample["arguments"]:
        differences.append(
            {
                "kind": "arguments",
                "reference": reference_sample["arguments"],
                "nudge": nudge_sample["arguments"],
            }
        )
    return differences


def main():
    reference = load(REFERENCE_CAPTURE)
    nudge = load(NUDGE_CAPTURE)
    reference_index = operation_index(reference)
    nudge_index = operation_index(nudge)
    roles = sorted(set(reference_index) | set(nudge_index))
    comparison = []
    for role in roles:
        reference_requests = reference_index.get(role, [])
        nudge_requests = nudge_index.get(role, [])
        reference_by_operation = {}
        for request in reference_requests:
            reference_by_operation.setdefault(operation_name(request), request)
        nudge_by_operation = {}
        for request in nudge_requests:
            nudge_by_operation.setdefault(operation_name(request), request)
        pairs = []
        for operation in sorted(set(reference_by_operation) | set(nudge_by_operation)):
            reference_sample = (
                summarize(reference_by_operation[operation])
                if operation in reference_by_operation
                else None
            )
            nudge_sample = (
                summarize(nudge_by_operation[operation])
                if operation in nudge_by_operation
                else None
            )
            differences = []
            if reference_sample and nudge_sample:
                differences = compare_summaries(reference_sample, nudge_sample)
            else:
                differences = [{"kind": "sent-by-one-side-only"}]
            pairs.append(
                {
                    "operation": operation,
                    "reference": reference_sample,
                    "nudge": nudge_sample,
                    "differences": differences,
                }
            )
        reference_sample = summarize(reference_requests[0]) if reference_requests else None
        nudge_sample = summarize(nudge_requests[0]) if nudge_requests else None
        role_differences = []
        if reference_sample and nudge_sample:
            role_differences = compare_summaries(reference_sample, nudge_sample)
        elif reference_requests or nudge_requests:
            role_differences = [{"kind": "sent-by-one-side-only"}]
        comparison.append(
            {
                "role": role,
                "reference": {
                    "count": len(reference_requests),
                    "operations": sorted(reference_by_operation),
                    "sample": reference_sample,
                },
                "nudge": {
                    "count": len(nudge_requests),
                    "operations": sorted(nudge_by_operation),
                    "sample": nudge_sample,
                },
                "differences": role_differences,
                "pairs": pairs,
            }
        )
    one_sided = []
    for role in roles:
        reference_requests = reference_index.get(role, [])
        nudge_requests = nudge_index.get(role, [])
        if reference_requests and not nudge_requests:
            for request in reference_requests:
                summary = summarize(request)
                one_sided.append(
                    {
                        "role": role,
                        "side": "reference",
                        "operation": summary["operation"],
                        "endpoint": summary["endpoint"],
                        "variables": summary["variables"],
                        "queryText": summary["queryText"],
                    }
                )
        if nudge_requests and not reference_requests:
            for request in nudge_requests:
                summary = summarize(request)
                one_sided.append(
                    {
                        "role": role,
                        "side": "nudge",
                        "operation": summary["operation"],
                        "endpoint": summary["endpoint"],
                        "variables": summary["variables"],
                        "queryText": summary["queryText"],
                    }
                )
    report = {
        "referenceCapture": os.path.relpath(REFERENCE_CAPTURE, REPO_ROOT),
        "nudgeCapture": os.path.relpath(NUDGE_CAPTURE, REPO_ROOT),
        "referenceRequestCount": len(reference["requests"]),
        "nudgeRequestCount": len(nudge["requests"]),
        "sharedRoles": [
            entry["role"]
            for entry in comparison
            if entry["reference"]["count"] and entry["nudge"]["count"]
        ],
        "referenceOnlyRoles": [
            entry["role"]
            for entry in comparison
            if entry["reference"]["count"] and not entry["nudge"]["count"]
        ],
        "nudgeOnlyRoles": [
            entry["role"]
            for entry in comparison
            if entry["nudge"]["count"] and not entry["reference"]["count"]
        ],
        "oneSidedOperations": one_sided,
        "roles": comparison,
    }
    with open(OUTPUT, "w") as handle:
        json.dump(report, handle, indent=2)
    print(f"wrote {OUTPUT}")
    print(f"shared roles: {len(report['sharedRoles'])}")
    print(f"reference only: {report['referenceOnlyRoles']}")
    print(f"nudge only: {report['nudgeOnlyRoles']}")


if __name__ == "__main__":
    sys.exit(main())
