#!/usr/bin/env python3
"""Second pass on the two roots the first capture mis-specified, plus a working no-write census.

The first run sent `activateWorkspace(data: {workspaceId: …})` and `impersonate(input: {…})`. Both are
refused at VALIDATION, and the reference's own messages named the real shape:
`Field "workspaceId" is not defined by type "ActivateWorkspaceInput"` and
`Unknown argument "input" on field "Mutation.impersonate"` - so those legs proved the argument shape but
never reached the resolver. This pass sends the corrected documents so the resolver refusal frames
(the thing the carriers must reproduce) are captured.

The census runs inside `infra-db-1` (the `twenty-ref` app container has no psql socket), against the
reference's own database (`twenty_ref` on the shared `infra-db-1`), read-only. The app container has no psql
socket, so the census runs from the host against the same server the reference uses.
"""
import json
import ssl
import subprocess
import urllib.error
import urllib.request

DOCS = [
    ("activateWorkspace", 'mutation { activateWorkspace(data: {displayName: "zz-no-such-workspace"}) { id } }'),
    ("impersonate", 'mutation { impersonate(userId: "00000000-0000-4000-8000-000000000000", '
                    'workspaceId: "00000000-0000-4000-8000-000000000000") { __typename } }'),
    ("impersonateNoWorkspace", 'mutation { impersonate(userId: "00000000-0000-4000-8000-000000000000") { __typename } }'),
    ("activateWorkspaceNoData", 'mutation { activateWorkspace { id } }'),
]
TABLES = [
    ("workspace", 'SELECT count(*) FROM core."workspace"'),
    ("workspaceMember", 'SELECT count(*) FROM core."workspaceMember"'),
    ("user", 'SELECT count(*) FROM core."user"'),
    ("userAccountMFAEnrollments", 'SELECT count(*) FROM core."userAccountMFAEnrollments"'),
    ("loginTokenMethod", 'SELECT count(*) FROM core."loginTokenMethod"'),
    ("workspaceInvitation", 'SELECT count(*) FROM core."workspaceInvitation"'),
    ("impersonation", 'SELECT count(*) FROM core."userWorkspace"'),
]
ctx = ssl.create_default_context()
ctx.check_hostname = False
ctx.verify_mode = ssl.CERT_NONE
creds = json.load(open("/tmp/skill-plane-ref-token.json"))
host = creds["origin"].split("://", 1)[1]
url = "http://127.0.0.1" + host.split(".localhost", 1)[1].split("/")[0] + "/metadata"
host = host.split("/", 1)[0]


def census(sql):
    out = subprocess.run(
        ["psql", "postgres://postgres:postgres@127.0.0.1:5432/twenty_ref", "-tAc", sql],
        capture_output=True, text=True, timeout=90,
    )
    return out.stdout.strip() or ("ERR:" + out.stderr.strip()[:90])


def send(query):
    body = json.dumps({"query": query}).encode()
    req = urllib.request.Request(
        url,
        data=body,
        headers={"Content-Type": "application/json", "Host": host,
                 "Authorization": "Bearer " + creds["token"]},
        method="POST",
    )
    try:
        with urllib.request.urlopen(req, timeout=40, context=ctx) as res:
            return res.status, res.headers.get("Set-Cookie"), json.loads(res.read())
    except urllib.error.HTTPError as err:
        raw = err.read()
        try:
            return err.code, err.headers.get("Set-Cookie"), json.loads(raw)
        except ValueError:
            return err.code, err.headers.get("Set-Cookie"), {"_nonJson": raw[:300].decode("utf-8", "replace")}


before = {name: census(sql) for name, sql in TABLES}
legs = {}
for name, doc in DOCS:
    status, cookie, payload = send(doc)
    legs[name] = {"document": doc, "http": status, "setCookie": cookie, "answer": payload}
    errs = payload.get("errors") or []
    print("%-26s http=%s %s" % (name, status, (errs[0].get("message", "")[:70] if errs else "NO ERROR")))
after = {name: census(sql) for name, sql in TABLES}
writes = any(before[name] != after[name] for name in before)
print("census before", before)
print("census after ", after)
print("WRITES_OCCURRED", writes)
out = {"url": url, "host": host, "censusBefore": before, "censusAfter": after,
       "writesOccurred": writes, "legs": legs}
with open("parity/meta-converge-2/carrier-arm-2026-12-05/ref-carrier-arm-frames-2.json", "w") as h:
    json.dump(out, h, indent=1, sort_keys=True)
print("wrote ref-carrier-arm-frames-2.json")
