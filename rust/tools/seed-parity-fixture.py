#!/usr/bin/env python3
"""Seed a Nudge parity database with the reference fixture.

Usage: python3 rust/tools/seed-parity-fixture.py <database> [workspace-id]

Creates the database on the local parity Postgres (127.0.0.1:5432) when it is
missing, signs the parity user up when the workspace does not exist yet, inserts
the reference record (Bob Diaz, id bc41a498-9c3b-44b7-a7b4-29d3b31af2ed, created
2026-11-28T16:44:12.635Z) into the per-workspace schema and writes the token
file to /tmp/nudge-token-mine.json.

It then replicates the reference workspace's one custom object (`probe`/`probes`,
see rust/parity/backend/probe-objects-reference-2026-12-03.json) through the
port's own metadata createOneObject mutation, so the api-surface-diff fixture is
symmetric: without it the differ flags `probe`/`probes` as a one-sided user
object and reclassifies ~135 rows as unprovable data-derived noise. The object
creation is idempotent (skipped when the row already exists) and must run against
the live server, so the origin is taken from NUDGE_PORT_ORIGIN when set.
"""

import base64
import json
import os
import subprocess
import sys
import urllib.error
import urllib.request

PG_PORT = int(os.environ.get("NUDGE_TEST_DATABASE_PORT", "5432"))
PG_BIN = "/opt/homebrew/opt/postgresql@17/bin"
CREDS = os.environ.get("NUDGE_PARITY_CREDS", "/tmp/nudge-parity-creds.json")
TOKEN_OUT = os.environ.get("NUDGE_TOKEN_OUT", "/tmp/nudge-token-mine.json")
FIXTURE = {
    "id": "bc41a498-9c3b-44b7-a7b4-29d3b31af2ed",
    "created_at": "2026-11-28T16:44:12.635Z",
    "first_name": "Bob",
    "last_name": "Diaz",
}
# The reference workspace's single custom object, captured read-only from its
# /metadata objects query (probe-objects-reference-2026-12-03.json). Replicating
# it in the port removes the differ's one-sided-user-object blind spot.
PROBE_OBJECT = {
    "nameSingular": "probe",
    "namePlural": "probes",
    "labelSingular": "Probe",
    "labelPlural": "Probes",
}
# The five polymorphic-target standard objects that reference `probe` relates to
# ONE_TO_MANY (probe-fields-reference-2026-12-03.json). The reference exposes the
# inverse of each as a MANY_TO_ONE `targetProbe` on the standard object; the port
# has no object-creation side effect that synthesizes it, so the fixture creates
# it directly through createOneField. The tuple is (object nameSingular, the
# reference's own targetFieldLabel for the inverse on probe). The label is NOT a
# name: the reference names the inverse `noteTargets` while displaying "Notes",
# so passing the stored label keeps the differ honest about where the name comes
# from (probe-fields-reference-2026-12-03.json referenceFieldLabels).
TARGET_PROBE_RELATIONS = [
    ("attachment", "Attachments"),
    ("noteTarget", "Notes"),
    ("taskTarget", "Tasks"),
    ("timelineActivity", "Timeline Activities"),
    ("agentChatThreadTarget", "Chats"),
]


def gql(origin, token, path, query):
    headers = {"Content-Type": "application/json"}
    if token:
        headers["Authorization"] = "Bearer " + token
    request = urllib.request.Request(
        origin.rstrip("/") + path,
        data=json.dumps({"query": query}).encode(),
        headers=headers,
        method="POST",
    )
    try:
        with urllib.request.urlopen(request, timeout=60) as response:
            return json.load(response)
    except urllib.error.HTTPError as error:
        return {"_http": error.code, "_body": error.read()[:200].decode("utf8", "replace")}


def access_token(origin, creds, signed_up_token, workspace_id):
    if signed_up_token:
        return signed_up_token
    login = gql(
        origin,
        None,
        "/metadata",
        "mutation signIn { signIn(email: %s, password: %s) { availableWorkspaces "
        "{ availableWorkspacesForSignIn { id loginToken } } } }"
        % (json.dumps(creds["email"]), json.dumps(creds["password"])),
    )
    entries = (
        (((login.get("data") or {}).get("signIn") or {}).get("availableWorkspaces") or {}).get(
            "availableWorkspacesForSignIn"
        )
        or []
    )
    login_token = entries[0].get("loginToken") if entries else None
    if not login_token:
        return None
    exchanged = gql(
        origin,
        None,
        "/metadata",
        'mutation { getAuthTokensFromLoginToken(loginToken: "%s", origin: "%s") '
        "{ tokens { accessOrWorkspaceAgnosticToken { token } } } }" % (login_token, origin),
    )
    try:
        return exchanged["data"]["getAuthTokensFromLoginToken"]["tokens"][
            "accessOrWorkspaceAgnosticToken"
        ]["token"]
    except (KeyError, TypeError):
        return None


def token_workspace(token):
    if not token or token.count(".") < 2:
        return None
    payload = token.split(".")[1]
    payload += "=" * (-len(payload) % 4)
    try:
        return json.loads(base64.urlsafe_b64decode(payload)).get("workspaceId")
    except (ValueError, TypeError):
        return None


def create_probe_object(origin, token, database, workspace_id):
    existing = psql(
        database,
        "select count(*) from core.\"objectMetadata\" where \"workspaceId\"::text = "
        "'%s' and \"nameSingular\" = 'probe';" % workspace_id,
    )
    if existing and existing.strip() != "0":
        print("probe object already present (%s row)" % existing.strip())
        return 0
    created = gql(
        origin,
        token,
        "/metadata",
        'mutation { createOneObject(input: {object: {nameSingular: "%s", namePlural: "%s", '
        'labelSingular: "%s", labelPlural: "%s"}}) { id nameSingular } }'
        % (
            PROBE_OBJECT["nameSingular"],
            PROBE_OBJECT["namePlural"],
            PROBE_OBJECT["labelSingular"],
            PROBE_OBJECT["labelPlural"],
        ),
    )
    node = (created.get("data") or {}).get("createOneObject")
    if not node:
        print("probe object creation failed:", json.dumps(created)[:240])
        return 1
    after = psql(
        database,
        "select count(*) from core.\"objectMetadata\" where \"workspaceId\"::text = "
        "'%s' and \"nameSingular\" = 'probe';" % workspace_id,
    )
    print("probe object created", node.get("id"), "objectMetadata rows now", after.strip())
    return 0


def object_map(origin, token):
    # The port's ObjectFilter does not accept nameSingular (only id), so resolve
    # addresses by paging the full objects list and matching client-side.
    found = gql(
        origin,
        token,
        "/metadata",
        "{ objects(paging:{first:1000}){ edges{ node{ id nameSingular } } } }",
    )
    edges = ((found.get("data") or {}).get("objects") or {}).get("edges") or []
    return {e["node"]["nameSingular"]: e["node"]["id"] for e in edges}


def create_target_probe_relations(origin, token, database, workspace_id):
    if not token:
        print("no port token; cannot create targetProbe relations through the metadata API")
        return 1
    ids = object_map(origin, token)
    probe_id = ids.get(PROBE_OBJECT["nameSingular"])
    if not probe_id:
        print("probe object not resolvable through /metadata; create the object first")
        return 1
    for object_name, inverse_label in TARGET_PROBE_RELATIONS:
        std_id = ids.get(object_name)
        if not std_id:
            print("standard object %s not present in this workspace, skipping" % object_name)
            continue
        present = psql(
            database,
            'select count(*) from core."fieldMetadata" where "workspaceId"::text = \'%s\' '
            'and "objectMetadataId"::text = \'%s\' and "name" = \'targetProbe\';'
            % (workspace_id, std_id),
        )
        if not (present and present.strip() != "0"):
            created = gql(
                origin,
                token,
                "/metadata",
                'mutation { createOneField(input: { field: { type: RELATION, name: "targetProbe", '
                'label: "Probe", objectMetadataId: "%s", relationCreationPayload: '
                '{ targetObjectMetadataId: "%s", type: "MANY_TO_ONE", targetFieldLabel: "%s" } } }) '
                "{ id name } }" % (std_id, probe_id, inverse_label),
            )
            node = (created.get("data") or {}).get("createOneField")
            if not node:
                print("targetProbe create failed on %s:" % object_name, json.dumps(created)[:200])
                return 1
            print("targetProbe created on %s (%s)" % (object_name, node.get("id")))
        else:
            print("targetProbe on %s already present (%s row)" % (object_name, present.strip()))
        if promote_target_probe_morph_child(database, workspace_id, std_id) != 0:
            print("targetProbe could not be promoted to a morph child on %s" % object_name)
            return 1
    return 0


def promote_target_probe_morph_child(database, workspace_id, std_id):
    # The reference synthesizes targetProbe as the inverse of `probe`'s own
    # ONE_TO_MANY relation to the standard object, so it shares that object's
    # polymorphic `target` head: type MORPH_RELATION with morphId = the head's
    # universalIdentifier. The port's createOneField with an explicit RELATION
    # payload has no such side effect, so it lands as a plain column and the
    # differ omits the five aggregates the reference exposes for the morph child.
    head_uid = psql(
        database,
        'select "universalIdentifier" from core."fieldMetadata" where "workspaceId"::text = \'%s\' '
        'and "objectMetadataId"::text = \'%s\' and "name" = \'target\' '
        'and type = \'MORPH_RELATION\' and "morphId"::text = "universalIdentifier"::text limit 1;'
        % (workspace_id, std_id),
    )
    if not head_uid:
        print("no polymorphic target head on %s to hang targetProbe under" % std_id)
        return 1
    if psql(
        database,
        'update core."fieldMetadata" set type = \'MORPH_RELATION\', "morphId" = \'%s\'::uuid '
        'where "workspaceId"::text = \'%s\' and "objectMetadataId"::text = \'%s\' '
        'and "name" = \'targetProbe\' and ("morphId" is null or "morphId"::text <> \'%s\');'
        % (head_uid.strip(), workspace_id, std_id, head_uid.strip()),
    ) is None:
        return 1
    return 0


def workspace_schema(database, workspace_id):
    return psql(
        database,
        'select "databaseSchema" from core.workspace where id::text = \'%s\';' % workspace_id,
    )


def psql(database, statement, tuples=False):
    command = [
        f"{PG_BIN}/psql",
        "-h",
        "127.0.0.1",
        "-p",
        str(PG_PORT),
        "-U",
        "postgres",
        "-d",
        database,
        "-tAc",
        statement,
    ]
    result = subprocess.run(command, capture_output=True, text=True, env={**os.environ, "PGPASSWORD": "postgres"})
    if result.returncode != 0:
        return None
    return result.stdout.strip()


def main():
    database = sys.argv[1] if len(sys.argv) > 1 else "nudge_ui_parity"
    pinned_workspace = sys.argv[2] if len(sys.argv) > 2 else None
    creds = json.load(open(CREDS))
    origin = (os.environ.get("NUDGE_PORT_ORIGIN") or creds["origin"]).rstrip("/")

    if psql("postgres", "select 1") is None:
        print("parity postgres on 5432 is unreachable - start it with LC_ALL=C")
        return 1

    if psql(database, "select 1") is None:
        subprocess.run(
            [f"{PG_BIN}/createdb", "-h", "127.0.0.1", "-p", str(PG_PORT), "-U", "postgres", database],
            check=True,
        )

    if pinned_workspace:
        # Re-seed a specific existing workspace (the parity DB holds many; sign-up
        # would create another). Token minted by login-token so the object lands
        # in this workspace, and its schema is resolved from core.workspace.
        workspace_id = pinned_workspace
        token = None
        schema = psql(
            database,
            'select "databaseSchema" from core.workspace where id::text = \'%s\';' % workspace_id,
        )
        sign_up = {}
    else:
        # The reference has no REST sign-up controller, so the fixture provisions its workspace the
        # way the product authenticates: the carrier root, whose six arguments are all non-null. The
        # workspace display name is not one of them - it belongs to signUpInNewWorkspace.
        sign_up = gql(
            origin,
            None,
            "/metadata",
            "mutation { signUp(email: %s, password: %s, captchaToken: \"\", locale: \"en\", "
            "verifyEmailRedirectPath: \"/verify\", affiliatePartnerName: \"\") "
            "{ tokens { accessOrWorkspaceAgnosticToken { token } } availableWorkspaces "
            "{ availableWorkspacesForSignUp { id } } } }"
            % (json.dumps(creds["email"]), json.dumps(creds["password"])),
        )
        signed = (sign_up.get("data") or {}).get("signUp") or {}
        token = (signed.get("tokens") or {}).get("accessOrWorkspaceAgnosticToken", {}).get("token")
        available = (signed.get("availableWorkspaces") or {}).get("availableWorkspacesForSignUp") or []
        workspace_id = available[0].get("id") if available else None
        if not workspace_id:
            # A reused parity database already holds this email, so sign-up is refused. Follow the
            # membership row: `core.workspace limit 1` names an unrelated workspace once the
            # database holds hundreds, and the record then lands where the minted token cannot see it.
            owning = psql(
                database,
                'select uw."workspaceId" from core."userWorkspace" uw '
                'join core.user u on u.id = uw."userId" '
                "where u.email = '%s' and uw.\"deletedAt\" is null order by uw.\"createdAt\" limit 1;"
                % creds["email"].replace("'", "''"),
            )
            if not owning:
                print("sign-up failed:", json.dumps(sign_up)[:200])
                return 1
            workspace_id = owning.strip()
            print("workspace already present:", workspace_id)
            token = None

    if not pinned_workspace:
        # The fresh workspace owns its own schema. Listing `workspace_% limit 1` named an unrelated
        # workspace once the parity database held hundreds of them, so the record landed where the
        # minted token cannot see it; a schema still absent after sign-up is provisioned by the
        # server's first metadata query.
        schema = workspace_schema(database, workspace_id)
        if not schema and token:
            gql(origin, token, "/metadata", "{ __typename }")
            schema = workspace_schema(database, workspace_id)
    if not schema:
        print("no workspace schema yet - query the metadata API once so the server seeds it")
        return 1
    schema = schema.strip()

    member_id = ""
    try:
        member_id = psql(
            database,
            'select uw.id from core."userWorkspace" uw join core."user" u on u.id = uw."userId" '
            "where u.email = '%s' and uw.\"workspaceId\" = '%s' and uw.\"deletedAt\" is null limit 1;"
            % (creds["email"].replace("'", "''"), workspace_id),
        ).strip()
    except Exception:
        member_id = ""
    member_value = member_id if member_id else "null"
    psql(
        database,
        # The reference's own seeded person row carries a created-by name of a SINGLE SPACE and a
        # member-backed actor; this schema's column default is 'System', which renders the port's own
        # actor label. The created-by cell is therefore a DATA difference, not a renderer difference,
        # and it closes only when this row carries the reference's shape. `on conflict do update` is
        # required because the row already exists from an earlier seed and `do nothing` would keep the
        # old created-by forever.
        f'''insert into "{schema}".person (id, "createdAt", "updatedAt", "nameFirstName", "nameLastName", position, "createdByWorkspaceMemberId", "createdByName")
            values ('{FIXTURE["id"]}', '{FIXTURE["created_at"]}', '{FIXTURE["created_at"]}',
                    '{FIXTURE["first_name"]}', '{FIXTURE["last_name"]}', 0, '{member_value}'::uuid, ' ')
            on conflict (id) do update set "createdByWorkspaceMemberId" = '{member_value}'::uuid, "createdByName" = ' ';''',
    )

    seed_token = access_token(origin, creds, token, workspace_id)
    # The token authenticates one workspace and the idempotence checks below query another, so a split
    # makes an existing relation look absent and the create is refused as a duplicate — which reads as a
    # metadata validation bug in the port rather than a fixture identity problem.
    token_ws = token_workspace(seed_token)
    if token_ws and token_ws != workspace_id:
        print(
            "identity split: the minted token authenticates workspace %s while the seed targets %s. "
            "Point NUDGE_PARITY_CREDS at a creds file whose email founds the pinned workspace (or let "
            "the runner pin the token's own id); the seed cannot proceed." % (token_ws, workspace_id)
        )
        return 1
    if create_probe_object(origin, seed_token, database, workspace_id) != 0:
        return 1
    if create_target_probe_relations(origin, seed_token, database, workspace_id) != 0:
        return 1
    if seed_token:
        token = seed_token

    if token:
        json.dump(
            {"origin": origin, "token": token, "workspaceId": workspace_id},
            open(TOKEN_OUT, "w"),
        )
        os.chmod(TOKEN_OUT, 0o600)
        print("seeded", database, "workspace", workspace_id, "token ->", TOKEN_OUT)
    else:
        print("seeded", database, "workspace", workspace_id, "(token not refreshed)")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
