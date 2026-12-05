#!/usr/bin/env python3
"""Read-only reference capture of each auth carrier's required-argument refusal.

Arming a root means writing the refusal the reference emits when a required argument is missing, so
the port's answer matches the reference's word for word. Rather than hand-typing one document per
root, this reads the reference's own `__schema` for the argument names, types and requiredness and
then sends each root with EVERY required argument omitted.

That shape is chosen for safety as much as for coverage: an omitted required argument is refused by
the validator, so the resolver never runs and the call cannot write a row. Roots whose happy path
creates state (`initiateOTPProvisioningForAuthenticatedUser` enrolls a method, `sendInvitations`
sends mail) are therefore still probeable. The core row census is printed before and after the whole
batch so a write would be visible in the log rather than assumed away.

Nothing here edits the port. `auth=bearer` and `auth=anonymous` are both sent because the reference
answers the validator before the guard, so the anonymous frame is the same refusal and proves the
leg is not an artifact of the token.
"""

import json
import subprocess
import urllib.error
import urllib.request

REF = "http://127.0.0.1:3001/metadata"
TOKEN_FILE = "/tmp/mc-av-ref-token.json"
ROOTS_FILE = "/tmp/mc-carrier-roots.txt"
CENSUS_SQL = (
    "select (select count(*) from core.\"user\") + (select count(*) from core.\"apiKey\") "
    "+ (select count(*) from core.\"twoFactorAuthenticationMethod\") "
    "+ (select count(*) from core.\"userWorkspace\") + (select count(*) from core.\"userSession\") "
    "+ (select count(*) from core.\"workspace\") + (select count(*) from core.\"appToken\") "
    "+ (select count(*) from core.\"applicationAuthorization\")"
)
# `core."workspaceMember"` is deliberately NOT in this sum: the reference instance has no such table,
# and a census query that errors returns an empty string, which reads as "0 rows" rather than as the
# instrument being wrong. The probe prints ERR:<reason> in that case instead.


def census():
    out = subprocess.run(
        ["psql", "-qtA", "postgres://postgres:postgres@127.0.0.1:5432/twenty_ref", "-c", CENSUS_SQL],
        capture_output=True,
        text=True,
    )
    return out.stdout.strip() or "ERR:%s" % out.stderr.strip()[:60]


def type_text(node):
    if not node:
        return "?"
    if node.get("kind") == "NON_NULL":
        return type_text(node.get("ofType")) + "!"
    return node.get("name") or type_text(node.get("ofType"))


def post(query, bearer=None):
    headers = {"Content-Type": "application/json"}
    if bearer:
        headers["Authorization"] = "Bearer " + bearer
        headers["Cookie"] = "token=" + bearer
    request = urllib.request.Request(
        REF, data=json.dumps({"query": query}).encode(), headers=headers, method="POST"
    )
    try:
        with urllib.request.urlopen(request, timeout=30) as res:
            return res.status, res.headers.get("content-type"), res.read().decode("utf-8", "replace")
    except urllib.error.HTTPError as error:
        return error.code, error.headers.get("content-type"), error.read().decode("utf-8", "replace")


def main():
    creds = json.load(open(TOKEN_FILE))
    host = creds["origin"].split("://", 1)[1].split(":3001")[0]
    wanted = [line.strip() for line in open(ROOTS_FILE) if line.strip()]

    depth_three = "{ kind name ofType { kind name ofType { kind name } } }"
    field_shape = "fields { name args { name type %s } }" % depth_three
    schema_query = "{ __schema { queryType { %s } mutationType { %s } } }" % (
        field_shape,
        field_shape,
    )
    headers = {"Content-Type": "application/json", "Host": host}
    if creds.get("token"):
        headers["Authorization"] = "Bearer " + creds["token"]
    request = urllib.request.Request(
        REF, data=json.dumps({"query": schema_query}).encode(), headers=headers, method="POST"
    )
    raw_schema = urllib.request.urlopen(request, timeout=60).read().decode()
    if "data" not in raw_schema:
        raise SystemExit("INTROSPECTION_REFUSED=%s" % raw_schema[:300])
    schema = json.loads(raw_schema)["data"]["__schema"]
    # Both planes, because one carrier (`twoFactorAuthenticationBackupCodeStatus`) is a QUERY root on
    # the reference, and a mutation-only census files it as NOT_ON_REFERENCE_MUTATION_PLANE, which is
    # a property of the probe rather than of the port.
    fields = {}
    for plane in ("queryType", "mutationType"):
        for field in schema[plane]["fields"]:
            fields.setdefault(field["name"], field)
            fields[field["name"]]["__plane"] = "query" if plane == "queryType" else "mutation"

    print("CENSUS_BEFORE=%s" % census())
    missing = []
    for root in wanted:
        field = fields.get(root)
        if field is None:
            missing.append(root)
            print("ROOT %s NOT_ON_REFERENCE_MUTATION_PLANE" % root)
            continue
        args = field["args"]
        required = [a for a in args if type_text(a["type"]).endswith("!")]
        shape = " ".join("%s:%s" % (a["name"], type_text(a["type"])) for a in args)
        print(
            "ROOT %s plane=%s args=[%s] required=%d"
            % (root, field.get("__plane"), shape, len(required))
        )
        document = (
            "query { %s { __typename } }" % root
            if field.get("__plane") == "query"
            else "mutation { %s { __typename } }" % root
        )
        # A root with no required argument is NOT omitted-args probeable with a bearer: the document
        # above would then be a valid call and its resolver would write (enroll a method, send mail).
        # The anonymous leg stays safe because the reference's guard refuses before resolution.
        legs = [("anonymous", None)]
        if required:
            legs.insert(0, ("bearer", creds["token"]))
        else:
            print("  LEG omitted-args auth=bearer SKIPPED_no_required_args_would_write")
        for auth_label, bearer in legs:
            status, ctype, text = post(document, bearer)
            try:
                parsed = json.loads(text)
            except json.JSONDecodeError:
                parsed = None
            errors = (parsed or {}).get("errors") or []
            identity = "-"
            if errors:
                ext = errors[0].get("extensions", {})
                identity = "%s|%s|%s" % (
                    ext.get("code"),
                    ext.get("subCode"),
                    errors[0].get("message"),
                )
            print(
                "  LEG omitted-args auth=%s http=%s ctype=%s data=%s err=%s"
                % (auth_label, status, ctype, (parsed or {}).get("data"), identity)
            )
            print("    RAW=%s" % text[:300])
    print("ROOTS_MISSING_ON_REFERENCE=%s" % " ".join(missing))
    print("CENSUS_AFTER=%s" % census())
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
