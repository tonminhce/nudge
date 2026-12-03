"""Capture how the port's own /metadata endpoint answers the view-duplication arguments.

Credentials come from a /tmp JSON file (origin + email + password); no token is written to
the artifact. Step A sends an invalid visibility value so nothing can be stored, then the
flow creates a throwaway view with the exact argument shape the client now emits, links a
filter group and a filter to it, and destroys all three again so the workspace is left as
found.
"""

import json
import os
import time
import urllib.error
import urllib.request
import uuid

CREDS_FILE = os.environ.get("NUDGE_PORT_CREDS", "/tmp/nudge-parity-creds.json")
OUT = os.path.join(
    os.path.dirname(os.path.dirname(os.path.abspath(__file__))),
    "parity",
    "view-copy",
    "port-wire-capture.json",
)

VIEWS_QUERY = "query { getViews(viewTypes: [TABLE]) { id visibility key } }"
CREATE_VIEW = (
    "mutation CreateView($input: CreateViewInput!) { createView(input: $input) { "
    "id name key type icon position visibility objectMetadataId "
    "mainGroupByFieldMetadataId shouldHideEmptyGroups } }"
)
CREATE_GROUP = (
    "mutation CreateViewFilterGroup($input: CreateViewFilterGroupInput!) { "
    "createViewFilterGroup(input: $input) { id viewId parentViewFilterGroupId "
    "logicalOperator positionInViewFilterGroup } }"
)
CREATE_FILTER = (
    "mutation CreateViewFilter($input: CreateViewFilterInput!) { createViewFilter("
    "input: $input) { id fieldMetadataId operand value viewFilterGroupId positionInViewFilterGroup subFieldName relationTargetFieldMetadataId viewId createdAt updatedAt } }"
)
DESTROY_FILTER = (
    "mutation DestroyViewFilter($input: DestroyViewFilterInput!) { "
    "destroyViewFilter(input: $input) { id } }"
)
DESTROY_GROUP = (
    "mutation DestroyViewFilterGroup($id: String!) { destroyViewFilterGroup(id: $id) }"
)
DESTROY_VIEW = 'mutation DestroyView($id: String!) { destroyView(id: $id) }'

token = None


def gql(creds, document, variables=None, bearer=True):
    global token
    body = json.dumps({"query": document, "variables": variables or {}}).encode()
    headers = {
        "Content-Type": "application/json",
        "Origin": creds["origin"].rstrip("/"),
    }
    if bearer and token:
        headers["Authorization"] = "Bearer " + token
    request = urllib.request.Request(
        creds["origin"].rstrip("/") + "/metadata", data=body, headers=headers
    )
    try:
        with urllib.request.urlopen(request, timeout=60) as response:
            payload = json.loads(response.read())
    except urllib.error.HTTPError as failure:
        payload = json.loads(failure.read())
    return payload.get("errors") or [], payload.get("data") or {}


def sign_in(creds):
    errors, data = gql(
        creds,
        "mutation { signIn(email: %s, password: %s) { availableWorkspaces { "
        "availableWorkspacesForSignIn { id loginToken } } } }"
        % (json.dumps(creds["email"]), json.dumps(creds["password"])),
        bearer=False,
    )
    if errors:
        raise SystemExit("sign-in failed: " + json.dumps(errors)[:300])
    pool = data["signIn"]["availableWorkspaces"]["availableWorkspacesForSignIn"]
    workspace = next(
        (w for w in pool if w["id"] == creds.get("workspaceId")),
        pool[0],
    )
    errors, data = gql(
        creds,
        "mutation { getAuthTokensFromLoginToken(loginToken: %s, origin: %s) { "
        "tokens { accessOrWorkspaceAgnosticToken { token } } } }"
        % (json.dumps(workspace["loginToken"]), json.dumps(creds["origin"])),
        bearer=False,
    )
    if errors:
        raise SystemExit("token exchange failed: " + json.dumps(errors)[:300])
    return data["getAuthTokensFromLoginToken"]["tokens"][
        "accessOrWorkspaceAgnosticToken"
    ]["token"]


def messages(errors):
    return [error.get("message") for error in errors]


def table_views(creds):
    errors, data = gql(creds, VIEWS_QUERY)
    views = data.get("getViews") or []
    if isinstance(views, dict):
        views = [views]
    return errors, [node.get("id") for node in views if node.get("id")], views


def person_object(creds):
    errors, data = gql(
        creds,
        "query { objects(paging: { first: 100 }, filter: {}) { edges { node { "
        "id nameSingular fieldsList { id name } } } } }",
    )
    if errors:
        raise SystemExit("objects unreadable: " + json.dumps(errors)[:200])
    nodes = [edge["node"] for edge in data["objects"]["edges"]]
    return next(
        (n for n in nodes if (n.get("nameSingular") or "").lower() == "person"),
        nodes[0],
    )


def field_id(object_node, wanted):
    fields = object_node.get("fieldsList") or []
    return next(
        (f["id"] for f in fields if (f.get("name") or "").lower() == wanted),
        fields[0]["id"],
    )


def main():
    global token
    creds = json.load(open(CREDS_FILE))
    token = sign_in(creds)

    pre_errors, pre_ids, _ = table_views(creds)
    object_node = person_object(creds)
    person_object_id = object_node["id"]

    rejected_errors, _ = gql(
        creds,
        CREATE_VIEW,
        {
            "input": {
                "id": str(uuid.uuid4()),
                "name": "vc-visibility-probe",
                "icon": "List",
                "key": None,
                "type": "TABLE",
                "objectMetadataId": person_object_id,
                "anyFieldFilterValue": "",
                "visibility": "PRIVATE",
            }
        },
    )
    _, after_reject, _ = table_views(creds)

    minted = str(uuid.uuid4())
    created_errors, created = gql(
        creds,
        CREATE_VIEW,
        {
            "input": {
                "id": minted,
                "name": "vc-visibility-probe",
                "icon": "List",
                "key": None,
                "type": "TABLE",
                "objectMetadataId": person_object_id,
                "anyFieldFilterValue": "",
                "visibility": "UNLISTED",
            }
        },
    )
    view = created.get("createView") or {}
    view_id = view.get("id", "")

    group_id = str(uuid.uuid4())
    group_errors, group = gql(
        creds,
        CREATE_GROUP,
        {
            "input": {
                "id": group_id,
                "viewId": view_id,
                "logicalOperator": "AND",
                "positionInViewFilterGroup": 0.0,
            }
        },
    )
    group_node = group.get("createViewFilterGroup") or {}

    filter_id = str(uuid.uuid4())
    filter_errors, filter_data = gql(
        creds,
        CREATE_FILTER,
        {
            "input": {
                "id": filter_id,
                "viewId": view_id,
                "fieldMetadataId": field_id(object_node, "jobTitle"),
                "operand": "CONTAINS",
                "value": "probe",
                "subFieldName": None,
                "relationTargetFieldMetadataId": None,
                "viewFilterGroupId": group_node.get("id"),
                "positionInViewFilterGroup": 0.0,
            }
        },
    )
    filter_node = filter_data.get("createViewFilter") or {}

    filter_destroy_errors, _ = gql(
        creds, DESTROY_FILTER, {"input": {"id": filter_node.get("id", "")}}
    )
    group_destroy_errors, _ = gql(
        creds, DESTROY_GROUP, {"id": group_node.get("id", "")}
    )
    view_destroy_errors, _ = gql(creds, DESTROY_VIEW, {"id": view_id})
    post_errors, post_ids, _ = table_views(creds)

    artifact = {
        "source": creds["origin"].rstrip("/") + "/metadata",
        "capturedAt": int(time.time()),
        "generatedBy": "rust/tools/capture-view-copy-port-contract.py",
        "clientDocumentSource": "rust/crates/front-app/src/records.rs:741-752",
        "rejectedVisibility": {
            "sent": "PRIVATE",
            "errors": messages(rejected_errors),
            "tableViewCountAfterRejection": len(after_reject),
        },
        "acceptedCreateViewInput": {
            "clientMintedId": minted,
            "echo": view,
            "errors": messages(created_errors),
            "echoedIdEqualsClientMintedId": view_id == minted,
        },
        "createViewFilterGroup": {
            "echo": group_node,
            "errors": messages(group_errors),
            "echoedIdEqualsClientMintedId": group_node.get("id") == group_id,
        },
        "createViewFilter": {
            "echo": filter_node,
            "errors": messages(filter_errors),
            "echoedIdEqualsClientMintedId": filter_node.get("id") == filter_id,
        },
        "cleanup": {
            "destroyFilterErrors": messages(filter_destroy_errors),
            "destroyFilterGroupErrors": messages(group_destroy_errors),
            "destroyViewErrors": messages(view_destroy_errors),
            "tableViewCountBefore": len(pre_ids),
            "tableViewCountAfter": len(post_ids),
            "probeViewRemoved": view_id not in post_ids,
            "countsReadableBefore": not pre_errors,
            "countsReadableAfter": not post_errors,
        },
        "unreadable": {
            "beforeErrors": messages(pre_errors),
            "afterErrors": messages(post_errors),
        },
    }
    with open(OUT, "w") as handle:
        json.dump(artifact, handle, indent=2, sort_keys=True)
        handle.write("\n")
    print("PORT_CAPTURED -> " + OUT)
    for key in ("rejectedVisibility", "acceptedCreateViewInput", "cleanup"):
        print(key + ":", json.dumps(artifact[key])[:400])


main()
