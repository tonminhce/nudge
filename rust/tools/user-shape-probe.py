#!/usr/bin/env python3
"""Capture the currentUser document shape on the reference and the port."""

import json
import os
import subprocess
import sys
import urllib.error
import urllib.request

REFERENCE_ROOT = "http://127.0.0.1:3001"
PORT_ROOT = "http://127.0.0.1:3000"
REFERENCE_CREDS = "/tmp/nudge-ref-creds.json"
REFERENCE_TOKEN = "/tmp/ref-token-creds.json"
PORT_CREDS = "/tmp/nudge-parity-creds.json"
PORT_TOKEN = "/tmp/nudge-token-mine.json"

PREFERENCE_DOCUMENT = (
    "query { currentUser { __typename id email firstName lastName isEmailVerified locale "
    "userVars workspaceMember { __typename id name { firstName lastName } userEmail "
    "colorScheme uiScale openRecordIn avatarUrl locale calendarStartDay timeZone dateFormat "
    "timeFormat numberFormat roles { id label } userId userWorkspaceId } "
    "currentUserWorkspace { id permissionFlags } } }"
)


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


def reference_token():
    subprocess.run(
        [sys.executable, "/tmp/ref-login.py"], check=True, capture_output=True
    )
    with open(REFERENCE_TOKEN) as handle:
        return json.load(handle)["token"]


def port_token():
    with open(PORT_CREDS) as handle:
        creds = json.load(handle)
    with open(PORT_TOKEN) as handle:
        workspace_id = json.load(handle)["workspaceId"]
    status, body = post(
        PORT_ROOT,
        "/auth/login-token",
        {
            "email": creds["email"],
            "password": creds["password"],
            "workspaceId": workspace_id,
        },
    )
    if status != 200:
        raise SystemExit("port login-token failed: %s" % status)
    login_token = body.get("loginToken") or body.get("data", {}).get("loginToken")
    status, body = post(
        PORT_ROOT,
        "/auth/tokens",
        {"loginToken": login_token, "workspaceId": workspace_id},
    )
    if status != 200:
        raise SystemExit("port token exchange failed: %s" % status)
    token = body.get("token") or body.get("accessToken") or body.get("data", {}).get("token")
    if not token:
        raise SystemExit("port token exchange returned no token")
    with open(PORT_TOKEN, "w") as handle:
        json.dump({"token": token, "workspaceId": workspace_id}, handle)
    os.chmod(PORT_TOKEN, 0o600)
    return token


def null_leaves(value, path="currentUser"):
    leaves = []
    if isinstance(value, dict):
        for key, item in value.items():
            leaves.extend(null_leaves(item, path + "." + key))
    elif isinstance(value, list):
        for index, item in enumerate(value):
            leaves.extend(null_leaves(item, "%s[%d]" % (path, index)))
    elif value is None:
        leaves.append(path)
    return leaves


def probe(origin, token):
    status, body = post(
        origin,
        "/metadata",
        {"query": PREFERENCE_DOCUMENT},
        token,
    )
    data = body.get("data") or {}
    user = data.get("currentUser")
    return {
        "httpStatus": status,
        "status": "error" if body.get("errors") else "ok",
        "message": (body.get("errors") or [{}])[0].get("message"),
        "code": (body.get("errors") or [{}])[0].get("extensions", {}).get("code"),
        "nullLeaves": null_leaves(user) if isinstance(user, dict) else [],
        "user": user,
    }


def main():
    out = sys.argv[1] if len(sys.argv) > 1 else "/tmp/user-shape.json"
    reference = probe(REFERENCE_ROOT, reference_token())
    port = probe(PORT_ROOT, port_token())
    payload = {
        "capturedAt": subprocess.run(
            ["date", "-u", "+%Y-%m-%dT%H:%M:%SZ"], capture_output=True, text=True
        ).stdout.strip(),
        "document": PREFERENCE_DOCUMENT,
        "reference": reference,
        "port": port,
    }
    with open(out, "w") as handle:
        json.dump(payload, handle, indent=1)
    print("reference:", reference["status"], reference["message"], reference["nullLeaves"])
    print("port:", port["status"], port["message"], port["nullLeaves"])


if __name__ == "__main__":
    main()
