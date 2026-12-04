#!/usr/bin/env python3
"""Pair each closable /auth REST route with the port GraphQL root that replaces it.

Reads the access token minted by mint-port-token.py and the seeded fixture credentials,
then records for every candidate path the REST answer the port gives today and the GraphQL
answer the same server gives for the root named in the census. Only lengths and statuses
are printed; token values never leave the request headers.
"""

import json
import os
import urllib.error
import urllib.request

ORIGIN = os.environ.get("PROBE_ORIGIN", "http://127.0.0.1:3067")
CREDS = json.load(open(os.environ.get("NUDGE_PARITY_CREDS", "/tmp/nudge-parity-creds.json")))
TOKEN = json.load(open("/tmp/auth-lane-port-token.json"))
EMAIL = CREDS["email"]

CASES = [
    ("post", "/auth/check-user", {"email": EMAIL}, "checkUserExists",
     'query{ checkUserExists(email: "%s"){ exists availableWorkspacesCount isEmailVerified } }' % EMAIL),
    ("post", "/auth/check-user", {"email": "not-an-email"}, "checkUserExists-invalid",
     'query{ checkUserExists(email: "not-an-email"){ exists availableWorkspacesCount } }'),
    ("get", "/auth/me", None, "currentUser",
     'query{ currentUser{ id email firstName lastName } }'),
    ("post", "/auth/workspace-invite-hash-valid", {"inviteHash": "nope-nope"},
     "checkWorkspaceInviteHashIsValid",
     'query{ checkWorkspaceInviteHashIsValid(inviteHash: "nope-nope"){ isValid } }'),
    ("post", "/auth/workspace-from-invite-hash", {"inviteHash": "nope-nope"},
     "findWorkspaceFromInviteHash",
     'query{ findWorkspaceFromInviteHash(inviteHash: "nope-nope"){ id displayName } }'),
    ("post", "/auth/sign-out", {"refreshToken": "sess_garbage"}, "signOut",
     'mutation{ signOut(refreshToken: "sess_garbage") }'),
]


def request(url, method, payload, token):
    headers = {"authorization": "Bearer " + token}
    data = None if payload is None else json.dumps(payload).encode()
    if payload is not None:
        headers["content-type"] = "application/json"
    req = urllib.request.Request(url, data=data, headers=headers, method=method.upper())
    try:
        with urllib.request.urlopen(req, timeout=45) as resp:
            return resp.status, resp.read().decode("utf8", "replace")
    except urllib.error.HTTPError as err:
        return err.code, err.read().decode("utf8", "replace")


rows = []
for method, path, body, op, query in CASES:
    rest_status, rest_text = request(ORIGIN + path, method, body, TOKEN["token"])
    gql_status, gql_text = request(ORIGIN + "/metadata", "post", {"query": query}, TOKEN["token"])
    rows.append({"path": path, "op": op, "query": query,
                 "rest": {"http": rest_status, "body": rest_text[:240]},
                 "graphql": {"http": gql_status, "body": gql_text[:300]}})
    print("%-38s -> %-36s rest=%s gql=%s %s" % (
        path, op, rest_status, gql_status, gql_text[:170].replace("\n", " ")))

out = os.path.join(os.path.dirname(os.path.abspath(__file__)), "probe-port-parity.json")
json.dump(rows, open(out, "w"), indent=1)
print("wrote", out, "rows", len(rows))
