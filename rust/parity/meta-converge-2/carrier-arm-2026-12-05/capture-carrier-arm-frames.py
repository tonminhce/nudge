#!/usr/bin/env python3
"""Read-only: the reference's four observable legs for the seven unarmed carrier roots.

Introspection is disabled on the reference plane, so the argument list and the field set are recovered
the way the auth lane recovered them: by VALIDATION PROBE. A document naming a field or argument that
does not exist makes the parser report the declared ones, and that happens BEFORE the auth guard runs,
so the probe is decisive even without a token and writes no row.

Legs per root:

1. `no-token`   — a well-formed document with no `Authorization` header: the guard refusal frame.
2. `token`      — the same document with the minted access token and invalid-by-construction arguments:
                   the business refusal frame, which is the closest observable to the success path.
3. `field-shape` — a bogus sub-field name: the reference names the real fields of the return type.
4. `arg-shape`   — a bogus argument name: the reference names the real arguments.

`findWorkspaceInvitations` is a query, so leg 5 sends the real fields with the token and gets the
success frame itself.

usage: capture-carrier-arm-frames.py <origin> <token> <out.json>
"""
import json
import ssl
import subprocess
import sys
import urllib.error
import urllib.request

ROOTS = [
    ("verifyTwoFactorAuthenticationMethodForAuthenticatedUser", "mutation",
     'otp: "000000"', "{ success backupCodes }"),
    ("generateTwoFactorAuthenticationBackupCodes", "mutation",
     'otp: "000000"', "{ backupCodes }"),
    ("generateTwoFactorAuthenticationRecoveryCode", "mutation",
     'userId: "00000000-0000-4000-8000-000000000000" otp: "000000"', "{ recoveryCode expiresAt }"),
    ("activateWorkspace", "mutation",
     'data: { workspaceId: "00000000-0000-4000-8000-000000000000" }', "{ id }"),
    ("impersonate", "mutation",
     'input: { userId: "00000000-0000-4000-8000-000000000000" }', "{ __typename }"),
    ("stopImpersonation", "mutation", "", "{ canRestoreImpersonatorSession }"),
    ("findWorkspaceInvitations", "query", "", "{ id }"),
]

TABLES = [
    ("workspaceMember", 'SELECT count(*) FROM core."workspaceMember"'),
    ("user", 'SELECT count(*) FROM core."user"'),
    ("loginTokenMethod", 'SELECT count(*) FROM core."loginTokenMethod"'),
    ("userAccountMFAEnrollments", 'SELECT count(*) FROM core."userAccountMFAEnrollments"'),
    ("workspace", 'SELECT count(*) FROM core."workspace"'),
]

ctx = ssl.create_default_context()
ctx.check_hostname = False
ctx.verify_mode = ssl.CERT_NONE


def metadata_url(origin):
    host = origin.split("://", 1)[1]
    if ".localhost" in host:
        return "http://127.0.0.1" + host.split(".localhost", 1)[1].split("/")[0] + "/metadata", host
    return origin + "/metadata", None


def post(url, host, token, query):
    body = json.dumps({"query": query}).encode()
    headers = {"Content-Type": "application/json", "Accept": "application/json"}
    if host:
        headers["Host"] = host
    if token:
        headers["Authorization"] = "Bearer " + token
    req = urllib.request.Request(url, data=body, headers=headers, method="POST")
    try:
        with urllib.request.urlopen(req, timeout=40, context=ctx) as res:
            raw = res.read()
            try:
                return res.status, res.headers.get("Set-Cookie"), json.loads(raw)
            except ValueError:
                return res.status, res.headers.get("Set-Cookie"), {"_nonJson": raw[:300].decode("utf-8", "replace")}
    except urllib.error.HTTPError as err:
        raw = err.read()
        try:
            return err.code, err.headers.get("Set-Cookie"), json.loads(raw)
        except ValueError:
            return err.code, err.headers.get("Set-Cookie"), {"_nonJson": raw[:300].decode("utf-8", "replace")}


def census(sql):
    out = subprocess.run(
        ["docker", "exec", "-i", "twenty-ref", "sh", "-lc",
         'PGPASSWORD="$PG_DATABASE_PASSWORD" psql -h "$PG_DATABASE_HOST" -U "$PG_DATABASE_USER" '
         '-d "$PG_DATABASE_NAME" -tAc ' + "'" + sql + "'"],
        capture_output=True, text=True, timeout=90,
    )
    return out.stdout.strip() or ("ERR:" + out.stderr.strip()[:80])


def first_error(payload):
    errors = payload.get("errors") or []
    if not errors:
        return None
    e = errors[0]
    return {"message": e.get("message"), "extensions": e.get("extensions"),
            "hasData": "data" in payload, "data": payload.get("data")}


origin, token, out_path = sys.argv[1], sys.argv[2], sys.argv[3]
url, host = metadata_url(origin)
before = {name: census(sql) for name, sql in TABLES}
result = {"origin": origin, "host": host, "censusBefore": before, "legs": {}}

for root, kind, args, fields in ROOTS:
    entry = {}
    well_formed = "%s { %s%s %s }" % (kind, root, ("(" + args + ")") if args else "", fields)
    status, cookie, payload = post(url, host, None, well_formed)
    entry["noToken"] = {"http": status, "setCookie": cookie, "answer": payload}
    status, cookie, payload = post(url, host, token, well_formed)
    entry["token"] = {"http": status, "setCookie": cookie, "answer": payload,
                      "error": first_error(payload)}
    bogus_fields = "%s { %s%s { notARealField } }" % (kind, root, ("(" + args + ")") if args else "")
    status, _, payload = post(url, host, token, bogus_fields)
    entry["fieldShapeProbe"] = {"document": bogus_fields, "http": status, "answer": payload}
    bogus_args = '%s { %s(bogusArgumentName: "x") { __typename } }' % (kind, root)
    status, _, payload = post(url, host, token, bogus_args)
    entry["argShapeProbe"] = {"document": bogus_args, "http": status, "answer": payload}
    result["legs"][root] = entry
    err = (entry["token"].get("error") or {}).get("message") if entry["token"].get("error") else None
    print("%-55s noToken=%s tokenError=%s" % (root, entry["noToken"]["http"], str(err)[:60]))

success = "%s { findWorkspaceInvitations { id email status expiresAt roleId } }" % "query"
status, cookie, payload = post(url, host, token, success)
result["legs"]["findWorkspaceInvitations"]["successFrame"] = {
    "document": success, "http": status, "setCookie": cookie, "answer": payload}
print("findWorkspaceInvitations success frame http=%s errors=%s" % (status, len(payload.get("errors") or [])))

after = {name: census(sql) for name, sql in TABLES}
result["censusAfter"] = after
result["writesOccurred"] = any(before[name] != after[name] for name in before)
with open(out_path, "w") as handle:
    json.dump(result, handle, indent=1, sort_keys=True)
print("WRITES_OCCURRED", result["writesOccurred"], "-> wrote", out_path)
