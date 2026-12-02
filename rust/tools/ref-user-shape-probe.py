#!/usr/bin/env python3
"""Ask the reference what shape `currentUser` has and how it orders credentials.

usage: ref-user-shape-probe.py --out OUT_JSON [--port BASE_URL] [--port-token TOKEN_JSON]
                               [--ref-token TOKEN_JSON] [--limit-fields]

Three blocks are captured:

`introspection` renders the reference `User` type and every object type its children reach, which is
the source of the `TYPE_REGISTRY` rows; `cases` replays the same documents credential-less, with a
presented-but-invalid bearer and with a valid token, so the ordering of the credential guard against
document validation is measured rather than assumed; `payload` records the reference values for the
nested `currentUser { workspaceMember { ... } }` selection. The reference is only ever read.

With `--port` each case is replayed against a port build so one artifact carries both sides.
"""

import argparse
import json
import sys
import urllib.error
import urllib.request

REFERENCE = "http://127.0.0.1:3001/metadata"
REFERENCE_HOST = "ws-17jjf9u2w16ju9hkk0noxopgi.localhost:3001"

GARBAGE_BEARER = "Bearer garbage"
JWT_SHAPED_BEARER = "Bearer eyJhbGciOiJIUzI1NiJ9.eyJzdWIiOiIxIn0.notsignature"

PREF_FIELDS = [
    "timeZone",
    "dateFormat",
    "timeFormat",
    "numberFormat",
    "colorScheme",
    "uiScale",
    "openRecordIn",
    "calendarStartDay",
    "name",
    "avatarUrl",
]
USER_SCALARS = [
    "id",
    "email",
    "firstName",
    "lastName",
    "locale",
    "userVars",
    "isEmailVerified",
    "disabled",
    "canImpersonate",
    "canAccessFullAdminPanel",
    "hasPassword",
    "supportUserHash",
    "isWorkspaceCreator",
    "createdAt",
    "updatedAt",
    "deletedAt",
    "onboardingStatus",
    "previousOnboardingStatus",
]
MEMBER_FIELDS = [
    "id",
    "name { firstName lastName }",
    "userEmail",
    "colorScheme",
    "uiScale",
    "openRecordIn",
    "avatarUrl",
    "locale",
    "calendarStartDay",
    "timeZone",
    "dateFormat",
    "timeFormat",
    "numberFormat",
    "roles { id label }",
    "userId",
    "userWorkspaceId",
]
INTROSPECTION_TYPES = [
    "User",
    "WorkspaceMember",
    "UserWorkspace",
    "ObjectRecordsPermissions",
    "RowLevelRecordsPermissions",
    "TwoFactorAuthenticationMethodSummary",
    "DeletedWorkspaceMember",
    "AvailableWorkspaces",
    "AvailableWorkspace",
    "FullName",
    "OpenRecordIn",
    "OnboardingStatus",
    "WorkspaceMemberDateFormatEnum",
    "WorkspaceMemberTimeFormatEnum",
    "WorkspaceMemberNumberFormatEnum",
    "PermissionFlagType",
]
TYPE_FRAGMENT = (
    "fragment T on __Type{kind name ofType{kind name ofType{kind name ofType{kind name "
    "ofType{kind name ofType{kind name}}}}}}"
)

PORT_SIGN_IN_DOCUMENT = (
    "query { currentUser { id email firstName lastName isEmailVerified locale timeZone dateFormat "
    "timeFormat numberFormat colorScheme uiScale currentUserWorkspace { id permissionFlags "
    "objectRecordsPermissions { objectMetadataId canCreateAllRecords canUpdateAllRecords "
    "canDestroyAllRecords uneditableFields rowLevelRecordsPermissions { canCreateRecords "
    "canUpdateRecords canDestroyRecords uneditableFields } } } } }"
)
PORT_SETTINGS_DOCUMENT = (
    "query { currentUser { id email firstName lastName isEmailVerified locale timeZone dateFormat "
    "timeFormat numberFormat colorScheme uiScale openRecordIn calendarStartDay "
    "currentUserWorkspace { permissionFlags objectRecordsPermissions { objectMetadataId "
    "canCreateAllRecords canUpdateAllRecords canDestroyAllRecords uneditableFields "
    "rowLevelRecordsPermissions { canCreateRecords canUpdateRecords canDestroyRecords "
    "uneditableFields } } } } }"
)
REFERENCE_DOCUMENT = (
    "query { currentUser { __typename id email firstName lastName isEmailVerified locale userVars "
    "workspaceMember { __typename " + " ".join(MEMBER_FIELDS) + " } "
    "currentUserWorkspace { id permissionFlags } } }"
)


def call(target, query, authorization=None, host=None):
    headers = {"Content-Type": "application/json"}
    if host:
        headers["Host"] = host
    if authorization:
        headers["Authorization"] = authorization
    request = urllib.request.Request(
        target,
        data=json.dumps({"query": query}).encode(),
        headers=headers,
        method="POST",
    )
    try:
        with urllib.request.urlopen(request, timeout=90) as response:
            return response.status, json.load(response)
    except urllib.error.HTTPError as error:
        raw = error.read().decode("utf-8", "replace")
        try:
            return error.code, json.loads(raw)
        except ValueError:
            return error.code, {"raw": raw[:400]}
    except urllib.error.URLError as error:
        return None, {"unreachable": str(error.reason)}


def null_leaves(node, prefix=""):
    found = []
    if isinstance(node, dict):
        for key, value in node.items():
            path = prefix + "." + key if prefix else key
            if value is None:
                found.append(path)
            elif isinstance(value, (dict, list)):
                found.extend(null_leaves(value, path))
    elif isinstance(node, list):
        for item in node:
            found.extend(null_leaves(item, prefix))
    return found


def shape(status, body):
    out = {"httpStatus": status}
    errors = body.get("errors")
    if errors:
        first = errors[0]
        extensions = first.get("extensions") or {}
        out["status"] = "error"
        out["code"] = extensions.get("code")
        out["subCode"] = extensions.get("subCode")
        out["message"] = first.get("message")
        out["dataKeyPresent"] = "data" in body
    elif body.get("data") is not None:
        out["status"] = "ok"
        out["nullLeaves"] = sorted(null_leaves(body["data"]))
    else:
        out["status"] = "empty"
        out["body"] = body
    return out


def type_name(node):
    if not node:
        return "?"
    kind = node["kind"]
    if kind == "NON_NULL":
        return type_name(node["ofType"]) + "!"
    if kind == "LIST":
        return "[" + type_name(node["ofType"]) + "]"
    return node.get("name") or kind


def introspect(target, host, token):
    types = {}
    for name in INTROSPECTION_TYPES:
        query = (
            '{ __type(name:"%s"){ name kind enumValues{ name } fields(includeDeprecated:true)'
            "{ name type { ...T } } } } %s" % (name, TYPE_FRAGMENT)
        )
        body = call(target, query, "Bearer " + token, host)[1]
        entry = (body.get("data") or {}).get("__type")
        if not entry:
            types[name] = {"error": json.dumps(body.get("errors"))[:200]}
            continue
        row = {"kind": entry["kind"]}
        if entry.get("enumValues") is not None:
            row["enumValues"] = [value["name"] for value in entry["enumValues"]]
        row["fields"] = {}
        for field in entry.get("fields") or []:
            row["fields"][field["name"]] = type_name(field["type"])
        types[name] = row
    return types


def cases():
    out = []
    for field in USER_SCALARS + PREF_FIELDS:
        out.append(("scalar:" + field, "query{ currentUser { %s } }" % field))
    for root, document in (
        ("user_typename", "query{ currentUser { __typename } }"),
        ("bogus_subfield", "query{ currentUser { bogusZzz } }"),
        ("near_miss_subfield", "query{ currentUser { emial } }"),
        ("workspaceMember_bare", "query{ currentUser { workspaceMember } }"),
        ("workspaceMember_bogus", "query{ currentUser { workspaceMember { bogusZzz } } }"),
        ("workspaceMember_preferences", REFERENCE_DOCUMENT),
        ("currentUserWorkspace_bare", "query{ currentUser { currentUserWorkspace } }"),
        ("unknown_root", "query{ bogusRootXyz{ id } }"),
        ("parse_error", "query{ currentUser { "),
        ("port_sign_in_document", PORT_SIGN_IN_DOCUMENT),
        ("port_settings_document", PORT_SETTINGS_DOCUMENT),
    ):
        out.append((root, document))
    return out


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--out", required=True)
    parser.add_argument("--port")
    parser.add_argument("--port-token", default="/tmp/nudge-token-mine.json")
    parser.add_argument("--ref-token", default="/tmp/nudge-ref-token-up.json")
    args = parser.parse_args()

    ref_token = json.load(open(args.ref_token))["token"]
    rows = {}
    for name, document in cases():
        entry = {"query": document}
        for label, authorization in (
            ("referenceAnonymous", None),
            ("referenceGarbageBearer", GARBAGE_BEARER),
            ("referenceJwtShapedBearer", JWT_SHAPED_BEARER),
            ("referenceSigned", "Bearer " + ref_token),
        ):
            status, body = call(REFERENCE, document, authorization, REFERENCE_HOST)
            entry[label] = shape(status, body)
        if args.port:
            port_token = json.load(open(args.port_token))["token"]
            for label, authorization in (
                ("portAnonymous", None),
                ("portGarbageBearer", GARBAGE_BEARER),
                ("portJwtShapedBearer", JWT_SHAPED_BEARER),
                ("portSigned", "Bearer " + port_token),
            ):
                status, body = call(args.port + "/metadata", document, authorization)
                entry[label] = shape(status, body)
        rows[name] = entry

    signed = call(REFERENCE, REFERENCE_DOCUMENT, "Bearer " + ref_token, REFERENCE_HOST)[1]
    artifact = {
        "measuredAt": "2026-12-02",
        "reference": REFERENCE + " (read-only, Host " + REFERENCE_HOST + ")",
        "port": args.port,
        "introspection": introspect(REFERENCE, REFERENCE_HOST, ref_token),
        "referencePayload": (signed.get("data") or {}).get("currentUser"),
        "referencePayloadErrors": [
            error.get("message") for error in signed.get("errors") or []
        ],
        "cases": rows,
    }
    with open(args.out, "w") as handle:
        json.dump(artifact, handle, indent=1, sort_keys=True)
        handle.write("\n")

    pairs = (
        ("referenceAnonymous", "portAnonymous"),
        ("referenceGarbageBearer", "portGarbageBearer"),
        ("referenceJwtShapedBearer", "portJwtShapedBearer"),
        ("referenceSigned", "portSigned"),
    )
    for name, entry in rows.items():
        if "portSigned" not in entry:
            continue
        error_shape = [
            ref for ref, port in pairs if strip_values(entry[ref]) == strip_values(entry[port])
        ]
        full = [ref for ref, port in pairs if entry[ref] == entry[port]]
        print(
            "%-30s error-shape %d/4  with-null-leaves %d/4"
            % (name, len(error_shape), len(full))
        )
    print("wrote", args.out)
    return 0


def strip_values(entry):
    return {key: value for key, value in entry.items() if key != "nullLeaves"}


if __name__ == "__main__":
    sys.exit(main())
