#!/usr/bin/env python3
"""Read-only reference probe for the argument-error legs of one carrier root.

The arming pins need the reference's exact refusal for a malformed call, not the port's wording, and the
documented happy path is often unmeasurable because it would mutate the reference (`revokeApiKey` on a
real key writes). So this probes only shapes that cannot succeed: a missing required field, a field of the
wrong word, and a well-formed uuid that owns no row. The core row census is printed before and after so a
write is visible in the log rather than assumed away.

Each case is `(label, document, auth_modes)`. `auth_modes` defaults to both for roots whose probe is inert
either way; a root that takes no argument (so any bearer call is a real write) lists only the modes that
cannot reach a resolver.
"""

import json
import subprocess
import sys
import urllib.error
import urllib.request

TOKEN_FILE = "/tmp/mc-av-ref-token.json"
BASE = "http://127.0.0.1:3001/metadata"
CENSUS_SQL = (
    "select (select count(*) from core.\"user\") + (select count(*) from core.\"apiKey\") "
    "+ (select count(*) from core.\"twoFactorAuthenticationMethod\") "
    "+ (select count(*) from core.\"userWorkspace\") + (select count(*) from core.\"userSession\")"
)
AUTH_MODES = ("bearer", "anonymous")

CASES = {
    "revokeApiKey": [
        ("missing-input", "mutation { revokeApiKey(input: {}) { id } }", AUTH_MODES),
        (
            "id-not-a-uuid",
            'mutation { revokeApiKey(input: {id: "not-a-uuid"}) { id } }',
            AUTH_MODES,
        ),
        (
            "id-owns-no-row",
            'mutation { revokeApiKey(input: {id: "bf29b3b6-9afb-4cf2-a1f2-ce5a509f98a6"}) { id name revokedAt } }',
            AUTH_MODES,
        ),
        ("no-input-key", "mutation { revokeApiKey { id } }", AUTH_MODES),
    ],
    "generateApiKeyToken": [
        (
            "missing-api-key-id",
            "mutation { generateApiKeyToken(input: {}) { token } }",
            AUTH_MODES,
        ),
        (
            "api-key-id-not-a-uuid",
            'mutation { generateApiKeyToken(apiKeyId: "not-a-uuid", '
            'expiresAt: "2030-01-01T00:00:00.000Z") { token } }',
            AUTH_MODES,
        ),
        (
            "expires-at-not-a-date",
            'mutation { generateApiKeyToken(apiKeyId: "bf29b3b6-9afb-4cf2-a1f2-ce5a509f98a6", '
            'expiresAt: "tomorrow") { token } }',
            AUTH_MODES,
        ),
        (
            "id-owns-no-row",
            'mutation { generateApiKeyToken(apiKeyId: "bf29b3b6-9afb-4cf2-a1f2-ce5a509f98a6", '
            'expiresAt: "2030-01-01T00:00:00.000Z") { token } }',
            AUTH_MODES,
        ),
    ],
    # `initiateOTPProvisioningForAuthenticatedUser` takes no argument, so a bearer call is always the
    # real enrollment write. Only the frames that cannot reach the resolver are probed here; the happy
    # path is in `legs-reference-answers.txt`, captured once against a dedicated parity-probe user with
    # the row census on either side.
    "initiateOTPProvisioningForAuthenticatedUser": [
        (
            "anonymous-valid",
            "mutation { initiateOTPProvisioningForAuthenticatedUser { uri __typename } }",
            ("anonymous",),
        ),
        (
            "unknown-arg",
            'mutation { initiateOTPProvisioningForAuthenticatedUser(method: "TOTP") { uri } }',
            ("bearer",),
        ),
        ("selection-on-scalar", "mutation { initiateOTPProvisioningForAuthenticatedUser }", ("bearer",)),
        (
            "unknown-subfield",
            "mutation { initiateOTPProvisioningForAuthenticatedUser { secret } }",
            ("bearer",),
        ),
    ],
    # `activateWorkspace` has a measured happy frame in `legs-reference-answers.txt` (the parity workspace is
    # already ACTIVE, so that call answered without rotating state), but a second live activation could
    # start the creation flow, so only shapes the validator refuses are probed here. `empty-data` is
    # deliberately absent: it reaches the resolver.
    "activateWorkspace": [
        ("no-arg", "mutation { activateWorkspace { id activationStatus } }", AUTH_MODES),
        (
            "unknown-arg",
            'mutation { activateWorkspace(input: {displayName: "x"}) { id } }',
            ("bearer",),
        ),
        (
            "unknown-input-field",
            'mutation { activateWorkspace(data: {bogus: "x"}) { id } }',
            ("bearer",),
        ),
        (
            "unknown-subfield",
            'mutation { activateWorkspace(data: {displayName: "x"}) { notAField } }',
            ("bearer",),
        ),
        (
            "anonymous-guarded",
            'mutation { activateWorkspace(data: {displayName: "x"}) { id } }',
            ("anonymous",),
        ),
    ],
    # `twoFactorAuthenticationBackupCodeStatus` is a query root with no argument, so every shape below is a
    # read: counting app tokens cannot write. The plane leg is the one that decides the guard on the arm.
    "twoFactorAuthenticationBackupCodeStatus": [
        (
            "query-valid",
            "query { twoFactorAuthenticationBackupCodeStatus { remainingBackupCodeCount __typename } }",
            AUTH_MODES,
        ),
        (
            "mutation-plane",
            "mutation { twoFactorAuthenticationBackupCodeStatus { remainingBackupCodeCount } }",
            ("bearer",),
        ),
        (
            "unknown-subfield",
            "query { twoFactorAuthenticationBackupCodeStatus { backupCodes } }",
            ("bearer",),
        ),
    ],
    # `deleteWorkspaceInvitation` returns a scalar, so the shapes worth measuring are the argument family
    # and the sentence a non-uuid id produces. Every leg either fails validation or deletes a row that does
    # not exist; the census on either side decides whether anything was written.
    "deleteWorkspaceInvitation": [
        ("no-arg", "mutation { deleteWorkspaceInvitation }", AUTH_MODES),
        (
            "random-id",
            'mutation { deleteWorkspaceInvitation(appTokenId: "5b0e8d21-1c4a-4f9b-9f3e-7a2c5d1e4b90") }',
            ("bearer",),
        ),
        (
            "id-not-a-uuid",
            'mutation { deleteWorkspaceInvitation(appTokenId: "not-a-uuid") }',
            ("bearer",),
        ),
        (
            "anonymous-random-id",
            'mutation { deleteWorkspaceInvitation(appTokenId: "5b0e8d21-1c4a-4f9b-9f3e-7a2c5d1e4b90") }',
            ("anonymous",),
        ),
        (
            "unknown-arg",
            'mutation { deleteWorkspaceInvitation(invitationId: "5b0e8d21-1c4a-4f9b-9f3e-7a2c5d1e4b90") }',
            ("bearer",),
        ),
        (
            "subselection-on-scalar",
            'mutation { deleteWorkspaceInvitation(appTokenId: "5b0e8d21-1c4a-4f9b-9f3e-7a2c5d1e4b90") { id } }',
            ("bearer",),
        ),
    ],
    # `createApiKey` writes a row when the input is valid, so every leg here is invalid in at least one
    # dimension: an empty name, a role id that owns no row, a word where a date belongs, or a shape the
    # validator refuses before the resolver runs. The census decides whether anything leaked through.
    "createApiKey": [
        ("no-arg", "mutation { createApiKey { id } }", AUTH_MODES),
        ("empty-input", "mutation { createApiKey(input: {}) { id } }", AUTH_MODES),
        (
            "empty-name-random-role",
            'mutation { createApiKey(input: {name: "", expiresAt: "2030-01-01T00:00:00.000Z", '
            'roleId: "bf29b3b6-9afb-4cf2-a1f2-ce5a509f98a6"}) { id } }',
            AUTH_MODES,
        ),
        (
            "expires-at-not-a-date",
            'mutation { createApiKey(input: {name: "probe", expiresAt: "tomorrow", '
            'roleId: "bf29b3b6-9afb-4cf2-a1f2-ce5a509f98a6"}) { id name expiresAt } }',
            ("bearer",),
        ),
        (
            "unknown-input-field",
            'mutation { createApiKey(input: {name: "probe", expiresAt: "2030-01-01T00:00:00.000Z", '
            'roleId: "bf29b3b6-9afb-4cf2-a1f2-ce5a509f98a6", bogus: 1}) { id } }',
            ("bearer",),
        ),
        (
            "unknown-subfield",
            'mutation { createApiKey(input: {name: "probe", expiresAt: "2030-01-01T00:00:00.000Z", '
            'roleId: "bf29b3b6-9afb-4cf2-a1f2-ce5a509f98a6"}) { notAField } }',
            ("bearer",),
        ),
        (
            "role-id-not-a-uuid",
            'mutation { createApiKey(input: {name: "probe", expiresAt: "2030-01-01T00:00:00.000Z", '
            'roleId: "not-a-uuid"}) { id } }',
            ("bearer",),
        ),
        # The two remaining required-field sentences, so the arm's check order is measured rather than
        # inferred from the introspected declaration order.
        (
            "only-name",
            'mutation { createApiKey(input: {name: "probe"}) { id } }',
            ("bearer",),
        ),
        (
            "name-and-expires-at",
            'mutation { createApiKey(input: {name: "probe", '
            'expiresAt: "2030-01-01T00:00:00.000Z"}) { id } }',
            ("bearer",),
        ),
    ],
}



def census():
    out = subprocess.run(
        ["psql", "-qtA", "postgres://postgres:postgres@127.0.0.1:5432/twenty_ref", "-c", CENSUS_SQL],
        capture_output=True,
        text=True,
    )
    return out.stdout.strip() or f"ERR:{out.stderr.strip()[:60]}"


def token():
    with open(TOKEN_FILE) as handle:
        return json.load(handle)["token"]


def send(document, bearer):
    body = json.dumps({"query": document}).encode()
    headers = {
        "Content-Type": "application/json",
        "Accept": "application/graphql-response+json, application/json",
    }
    if bearer:
        headers["Authorization"] = f"Bearer {bearer}"
        headers["Cookie"] = f"token={bearer}"
    request = urllib.request.Request(BASE, data=body, headers=headers)
    try:
        with urllib.request.urlopen(request, timeout=20) as response:
            return response.status, response.headers.get("content-type"), response.read().decode("utf-8", "replace")
    except urllib.error.HTTPError as error:
        return error.code, error.headers.get("content-type"), error.read().decode("utf-8", "replace")


roots = sys.argv[1:] or ["revokeApiKey"]
secret = token()
for root in roots:
    print(f"ROOT={root} CENSUS_BEFORE={census()}")
    for label, document, auth_modes in CASES.get(root, []):
        for auth_label in auth_modes:
            bearer = secret if auth_label == "bearer" else None
            status, ctype, text = send(document, bearer)
            try:
                parsed = json.loads(text)
            except json.JSONDecodeError:
                parsed = None
            errors = parsed.get("errors") if isinstance(parsed, dict) else None
            identity = "-"
            if errors:
                first = errors[0]
                ext = first.get("extensions", {})
                identity = f"{ext.get('code')}|{ext.get('subCode')}|{first.get('message')}"
            print(
                f"LEG {label} auth={auth_label} http={status} ctype={ctype} "
                f"data={parsed.get('data') if isinstance(parsed, dict) else 'non_json'} err={identity}"
            )
            print(f"  RAW={text[:400]}")
    print(f"ROOT={root} CENSUS_AFTER={census()}")
