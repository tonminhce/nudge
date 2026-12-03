"""Two-sided capture of the /metadata commandMenuItems root contract.

Answers one question per row: what does the reference's metadata plane accept for this
root (shape, arguments, leaf rules), so a ROOT_FIELDS/ARG_SPECS entry in
metadata/api/selection.rs can be justified from measurement rather than inference.

Every document is a query. Nothing here mutates, so the reference stays read-only.

usage: probe-command-menu.py <out-prefix> <side-label> <base> <host-header|-> <token.json|->
"""

import json
import sys
import urllib.error
import urllib.request
from datetime import date

FRONT_APP_DOC = (
    "query FindManyCommandMenuItems { commandMenuItems { ...CommandMenuItemFields __typename } } "
    "fragment CommandMenuItemFields on CommandMenuItem { id universalIdentifier applicationId "
    "coreWorkflowVersionId workflowVersionId frontComponentId frontComponent { id name isHeadless "
    "__typename } engineComponentKey label icon shortLabel position isPinned payload { "
    "... on PathCommandMenuItemPayload { path __typename } __typename } hotKeys "
    "conditionalAvailabilityExpression conditionalPinnedExpression availabilityType "
    "availabilityObjectMetadataId availabilityCoreObjectName navigationTargetObjectMetadataId "
    "pageLayoutId isActive __typename}"
)

CASES = [
    ("FRONT_APP_DOC", FRONT_APP_DOC),
    ("FLAT_SCALARS", "query{commandMenuItems{id label}}"),
    ("TYPEONLY", "query{commandMenuItems{__typename}}"),
    ("NO_SELECTION", "query{commandMenuItems}"),
    ("BOGUS_FIELD", "query{commandMenuItems{bogusZzz}}"),
    ("CONNECTION_LEGACY",
     "query{commandMenuItems(paging: {first: 500}, filter: {}) { edges { node { id label } } totalCount } }"),
    ("PAGING_ARG", "query{commandMenuItems(paging: {first: 1}){id}}"),
    ("PAGING_LIMIT", "query{commandMenuItems(paging: {first: 100000}){id}}"),
    ("FILTER_ARG", 'query{commandMenuItems(filter: {isActive: {eq: true}}){id}}'),
    ("UNKNOWN_ARG", "query{commandMenuItems(bogus: 1){id}}"),
    ("UNION_INLINE",
     "query{commandMenuItems{payload{... on PathCommandMenuItemPayload{path __typename} __typename}}}"),
    ("UNION_BOGUS_INLINE",
     "query{commandMenuItems{payload{... on NopePayload{x} __typename}}}"),
    ("TYPENAME_BESIDE_FRAGMENT",
     "query{commandMenuItems{...CommandMenuItemFields __typename}} "
     "fragment CommandMenuItemFields on CommandMenuItem { id }"),
    ("ALIAS", "query{menu:commandMenuItems{id}}"),
    ("BOGUS_ON_ALIAS", 'query{menu:commandMenuItems{bogusZzz}}'),
    ("SCALAR_LEAF", "query{commandMenuItems{hotKeys{__typename}}}"),
]

CHECKED = ["http", "kind", "code", "subCode", "extensionKeys", "message",
           "messages", "userFriendlyMessage", "dataIsNull", "dataKeys", "shape"]


def token_of(path):
    data = json.load(open(path))
    return data.get("token") or data.get("accessToken")


def post(base, host, token, query):
    headers = {"Content-Type": "application/json"}
    if host:
        headers["Host"] = host
    if token:
        headers["Authorization"] = "Bearer " + token
    request = urllib.request.Request(
        base + "/metadata", data=json.dumps({"query": query}).encode(), headers=headers)
    try:
        with urllib.request.urlopen(request, timeout=25) as response:
            return response.status, response.read()
    except urllib.error.HTTPError as error:
        return error.code, error.read()
    except Exception as error:  # noqa: BLE001 - a transport failure is still a row
        return 0, json.dumps({"unreachable": str(error)}).encode()


def summarize(body):
    out = {key: None for key in CHECKED}
    try:
        payload = json.loads(body)
    except Exception:  # noqa: BLE001
        out["kind"] = "RAW"
        out["message"] = body.decode("utf8", "replace")[:400]
        return out
    out["kind"] = "ERR" if "errors" in payload else "DATA"
    data = payload.get("data")
    out["dataIsNull"] = data is None
    out["dataKeys"] = sorted(data.keys()) if isinstance(data, dict) else None
    if isinstance(data, dict):
        shape = {}
        for key, value in data.items():
            if isinstance(value, list):
                shape[key] = "list[%d]" % len(value)
                if value and isinstance(value[0], dict):
                    shape[key] = "list[%d] of %s" % (
                        len(value), ",".join(sorted(value[0])))
            elif isinstance(value, dict):
                shape[key] = "object of %s" % ",".join(sorted(value))
            else:
                shape[key] = json.dumps(value)
        out["shape"] = shape
    if "errors" in payload:
        first = payload["errors"][0]
        ext = first.get("extensions") or {}
        out["code"] = ext.get("code")
        out["subCode"] = ext.get("subCode")
        out["extensionKeys"] = ",".join(sorted(ext))
        out["message"] = first.get("message")
        out["messages"] = [error.get("message") for error in payload["errors"]]
        out["userFriendlyMessage"] = ext.get("userFriendlyMessage")
    return out


def render(row):
    if row["kind"] == "ERR":
        extra = ""
        if row.get("messages") and len(row["messages"]) > 1:
            extra = " all=%s" % json.dumps(row["messages"], ensure_ascii=False)
        return ("ERR http=%s code=%s subCode=%s ext=%s msg=%s%s friendly=%s data=%s"
                % (row["http"], row["code"], row["subCode"], row["extensionKeys"],
                   json.dumps(row["message"], ensure_ascii=False), extra,
                   json.dumps(row["userFriendlyMessage"], ensure_ascii=False),
                   "null" if row["dataIsNull"] else row["dataKeys"]))
    return "DATA http=%s %s" % (row["http"], json.dumps(row["shape"], sort_keys=True))


def main():
    prefix, label, base, host, token_path = sys.argv[1:6]
    host = None if host == "-" else host
    token = token_of(token_path) if token_path != "-" else None
    rows = {}
    lines = [f"# commandMenuItems /metadata contract, side {label} at {base}",
             f"# captured {date.today().isoformat()}. token sent: {bool(token)}",
             "# repro: python3 rust/parity/meta-converge/cmd-menu-233/probe-command-menu.py \\",
             f"#   <prefix> {label} {base} {host or '-'} <token.json|->",
             ""]
    for name, query in CASES:
        status, body = post(base, host, token, query)
        row = summarize(body)
        row["http"] = status
        row["query"] = query
        rows[name] = row
        lines.append(f"== {name}")
        lines.append(f"  query: {query}")
        lines.append("  " + render(row))
        lines.append("")
    with open(prefix + ".json", "w") as handle:
        handle.write(json.dumps({label: rows}, indent=1, sort_keys=True))
    with open(prefix + ".txt", "w") as handle:
        handle.write("\n".join(lines) + "\n")
    print("\n".join(lines))


if __name__ == "__main__":
    main()
