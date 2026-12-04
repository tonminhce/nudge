#!/usr/bin/env python3
"""Read-only reference probe for the argument-error legs of one carrier root.

The arming pins need the reference's exact refusal for a malformed call, not the port's wording, and the
documented happy path is often unmeasurable because it would mutate the reference (`revokeApiKey` on a
real key writes). So this probes only shapes that cannot succeed: a missing required field, a field of the
wrong word, and a well-formed uuid that owns no row. The core row census is printed before and after so a
write is visible in the log rather than assumed away.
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
CASES = {
    "revokeApiKey": [
        ("missing-input", "mutation { revokeApiKey(input: {}) { id } }"),
        ("id-not-a-uuid", 'mutation { revokeApiKey(input: {id: "not-a-uuid"}) { id } }'),
        (
            "id-owns-no-row",
            'mutation { revokeApiKey(input: {id: "bf29b3b6-9afb-4cf2-a1f2-ce5a509f98a6"}) { id name revokedAt } }',
        ),
        ("no-input-key", "mutation { revokeApiKey { id } }"),
    ],
    "generateApiKeyToken": [
        ("missing-api-key-id", "mutation { generateApiKeyToken(input: {}) { token } }"),
        (
            "id-owns-no-row",
            'mutation { generateApiKeyToken(apiKeyId: "bf29b3b6-9afb-4cf2-a1f2-ce5a509f98a6", '
            'expiresAt: "2030-01-01T00:00:00.000Z") { token } }',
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
    for label, document in CASES.get(root, []):
        for auth_label, bearer in (("bearer", secret), ("anonymous", None)):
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
