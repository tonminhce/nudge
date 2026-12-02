#!/usr/bin/env python3
"""Ask the reference whether it accepts each field name, at query time.

The reference's introspection omits some queryable names (Application.defaultRoleId,
View.isCustom), so the field-list comparison cannot decide on its own: the query
is the oracle.
"""

import json
import subprocess
import sys
import urllib.error
import urllib.request

REFERENCE_ROOT = "http://127.0.0.1:3001"
PORT_ROOT = "http://127.0.0.1:3000"
REFERENCE_TOKEN = "/tmp/ref-token-creds.json"
PORT_TOKEN = "/tmp/nudge-token-mine.json"

CASES = {
    "Agent.isCustom": "query { findManyApplications { agents { id isCustom } } }",
    "Application.defaultRoleId": "query { findManyApplications { id defaultRoleId } }",
    "ConnectedAccountPublicDTO.visibility": "query { myConnectedAccounts { id visibility } }",
    "FrontComponent.applicationTokenPair": "query { findManyApplications { frontComponents { id applicationTokenPair { id } } } }",
    "NavigationMenuItem.folderId": "query { navigationMenuItems { id folderId } }",
    "Object.isUIReadOnly": "query { objects { edges { node { id isUIReadOnly } } } }",
    "Field.isUIReadOnly": "query { objects { edges { node { fieldsList { id isUIReadOnly } } } } }",
    "Index.isCustom": "query { objects { edges { node { indexMetadataList { id isCustom } } } } }",
    "PageLayoutTab.isOverridden": "query { getPageLayouts { id tabs { id isOverridden } } }",
    "PageLayoutWidget.gridPosition": "query { getPageLayouts { id tabs { widgets { id gridPosition { column } } } } }",
    "PageLayoutWidget.isOverridden": "query { getPageLayouts { id tabs { widgets { id isOverridden } } } }",
    "View.isCustom": "query { getViews { id isCustom } }",
    "View.openRecordIn": "query { getViews { id openRecordIn } }",
    "ViewField.isOverridden": "query { getViews { id viewFields { id isOverridden } } }",
    "ViewFieldGroup.isOverridden": "query { getViews { id viewFieldGroups { id isOverridden } } }",
    "ObjectPermission.restrictedFields": "query { objects { edges { node { id } } } }",
    "ObjectRecordsPermissions.restrictedFields": "query { objects { edges { node { id } } } }",
}


def token_from(path):
    with open(path) as handle:
        return json.load(handle)["token"]


def probe(origin, token, query):
    request = urllib.request.Request(
        origin + "/metadata",
        data=json.dumps({"query": query}).encode(),
        headers={
            "Content-Type": "application/json",
            "Authorization": "Bearer " + token,
        },
    )
    try:
        with urllib.request.urlopen(request, timeout=30) as response:
            body = json.load(response)
    except urllib.error.HTTPError as error:
        body = json.load(error)
    errors = body.get("errors") or []
    return {
        "status": "error" if errors else "ok",
        "message": errors[0].get("message") if errors else None,
    }


def main():
    out = sys.argv[1] if len(sys.argv) > 1 else "/tmp/port-only-field-probe.json"
    reference_token = token_from(REFERENCE_TOKEN)
    port_token = token_from(PORT_TOKEN)
    cases = {}
    for name, query in CASES.items():
        reference = probe(REFERENCE_ROOT, reference_token, query)
        port = probe(PORT_ROOT, port_token, query)
        cases[name] = {
            "query": query,
            "reference": reference,
            "port": port,
            "identical": reference["status"] == port["status"]
            and reference["message"] == port["message"],
        }
    payload = {
        "capturedAt": subprocess.run(
            ["date", "-u", "+%Y-%m-%dT%H:%M:%SZ"], capture_output=True, text=True
        ).stdout.strip(),
        "cases": cases,
    }
    with open(out, "w") as handle:
        json.dump(payload, handle, indent=1)
    identical = sum(1 for case in cases.values() if case["identical"])
    print("identical verdicts:", identical, "/", len(cases))
    for name, case in cases.items():
        print(
            "  %-40s ref=%-46s port=%s"
            % (
                name,
                (case["reference"]["message"] or case["reference"]["status"])[:46],
                (case["port"]["message"] or case["port"]["status"])[:46],
            )
        )


if __name__ == "__main__":
    main()
