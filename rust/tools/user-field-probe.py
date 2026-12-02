#!/usr/bin/env python3
"""Probe every currentUser field name against the reference and the port."""

import json
import os
import subprocess
import sys
import urllib.error
import urllib.request

REFERENCE_ROOT = "http://127.0.0.1:3001"
PORT_ROOT = "http://127.0.0.1:3000"
REFERENCE_TOKEN = "/tmp/ref-token-creds.json"
PORT_TOKEN = "/tmp/nudge-token-mine.json"

FIELDS = [
    "avatarUrl",
    "availableWorkspaces",
    "canAccessFullAdminPanel",
    "canImpersonate",
    "calendarStartDay",
    "colorScheme",
    "createdAt",
    "currentUserWorkspace",
    "currentWorkspace",
    "dateFormat",
    "deletedAt",
    "deletedWorkspaceMembers",
    "disabled",
    "displayName",
    "email",
    "firstName",
    "hasPassword",
    "id",
    "isEmailVerified",
    "isWorkspaceCreator",
    "lastName",
    "locale",
    "name",
    "numberFormat",
    "onboardingStatus",
    "openRecordIn",
    "previousOnboardingStatus",
    "supportUserHash",
    "timeFormat",
    "timeZone",
    "uiScale",
    "updatedAt",
    "userId",
    "userEmail",
    "userVars",
    "userWorkspaceId",
    "userWorkspaces",
    "workspaceMember",
    "workspaceMembers",
    "workspaces",
]


def post(origin, path, body, token=None):
    headers = {"Content-Type": "application/json"}
    if token:
        headers["Authorization"] = "Bearer " + token
    request = urllib.request.Request(
        origin + path, data=json.dumps(body).encode(), headers=headers
    )
    try:
        with urllib.request.urlopen(request, timeout=30) as response:
            return response.status, json.load(response)
    except urllib.error.HTTPError as error:
        return error.code, json.load(error)


def token_from(path):
    with open(path) as handle:
        return json.load(handle)["token"]


def probe_field(origin, token, field):
    status, body = post(
        origin,
        "/metadata",
        {"query": "query { currentUser { %s } }" % field},
        token,
    )
    errors = body.get("errors") or []
    data = body.get("data") or {}
    user = data.get("currentUser")
    value = user.get(field) if isinstance(user, dict) else None
    return {
        "httpStatus": status,
        "status": "error" if errors else "ok",
        "message": errors[0].get("message") if errors else None,
        "value": value,
    }


def main():
    out = sys.argv[1] if len(sys.argv) > 1 else "/tmp/user-fields.json"
    reference_token = token_from(REFERENCE_TOKEN)
    port_token = token_from(PORT_TOKEN)
    cases = {}
    for field in FIELDS:
        cases[field] = {
            "reference": probe_field(REFERENCE_ROOT, reference_token, field),
            "port": probe_field(PORT_ROOT, port_token, field),
        }
    payload = {
        "capturedAt": subprocess.run(
            ["date", "-u", "+%Y-%m-%dT%H:%M:%SZ"], capture_output=True, text=True
        ).stdout.strip(),
        "cases": cases,
    }
    with open(out, "w") as handle:
        json.dump(payload, handle, indent=1)
    lines = []
    for field, case in cases.items():
        reference = case["reference"]
        port = case["port"]
        lines.append(
            "%-28s ref=%-52s port=%s"
            % (
                field,
                (reference["message"] or "ok")[:52],
                (port["message"] or "ok")[:40],
            )
        )
    with open(out.replace(".json", ".txt"), "w") as handle:
        handle.write("\n".join(lines))
    print("wrote", out)


if __name__ == "__main__":
    main()
