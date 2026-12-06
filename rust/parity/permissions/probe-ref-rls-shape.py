"""Read-only introspection of the reference's row-level permission surface.

Prints the declared shape of the RLS types and the upsert mutation's argument, so the payload used by
the capture's mutation legs is valid by construction except for the ONE field under test — the way to
ask "does the port schema-validate payload subfields" without writing a row to the read-only reference.
"""

import json
import os
import sys
import urllib.error
import urllib.parse
import urllib.request

REF = os.environ.get("NUDGE_REF_ORIGIN", "http://127.0.0.1:3001")
TOKEN = json.load(open(os.environ.get("NUDGE_REF_TOKEN_FILE", "/tmp/ref-token-pr.json")))

TYPES = [
    "RowLevelPermissionRule",
    "RowLevelPermissionRuleInput",
    "RowLevelPermissionPredicate",
    "RowLevelPermissionRulePredicateInput",
    "RowLevelPermissionRulePredicateGroupInput",
    "RowLevelPermissionPredicateGroup",
    "UpsertRowLevelPermissionRulesInput",
    "PermissionDTO",
    "Role",
    "WorkspaceMember",
    "UpsertRowLevelPermissionRulesResult",
    "RowLevelPermissionPredicateOperand",
    "RowLevelPermissionPredicateGroupLogicalOperator",
    "ObjectRecordCount",
    "RecordPermissionsDTO",
    "RecordPermissionsResult",
    "RecordTargetInput",
    "PermissionFlagDTO",
    "RoleDTO",
]


def ask(path, query):
    body = json.dumps({"query": query}).encode()
    head = {
        "Content-Type": "application/json",
        "Origin": TOKEN["origin"],
        "Authorization": "Bearer " + TOKEN["token"],
        "Host": urllib.parse.urlsplit(TOKEN["origin"]).netloc,
    }
    request = urllib.request.Request(REF + path, data=body, headers=head, method="POST")
    try:
        with urllib.request.urlopen(request, timeout=120) as resp:
            return resp.status, resp.read(1_500_000).decode("utf8", "replace")
    except urllib.error.HTTPError as err:
        return err.code, err.read(1_500_000).decode("utf8", "replace")


def shape(path, name):
    query = (
        'query{ __type(name: "%s") { name kind inputFields { name type { kind name ofType { kind name ofType { kind name } } } } '
        "fields { name type { kind name ofType { kind name ofType { kind name } } } } enumValues { name } } }" % name
    )
    status, text = ask(path, query)
    try:
        doc = json.loads(text)
    except ValueError:
        return status, "unparseable " + text[:200]
    return status, json.dumps((doc.get("data") or {}).get("__type"), sort_keys=True)[:1400]


for path in ("/metadata", "/graphql"):
    print("##### plane=%s" % path)
    for name in TYPES:
        status, out = shape(path, name)
        print("TYPE plane=%s name=%s http=%s shape=%s" % (path.strip("/"), name, status, out))
    status, text = ask(
        path,
        'query{ __schema { queryType { fields { name args { name type { kind name ofType { kind name } } } } } } }',
    )
    try:
        fields = json.loads(text)["data"]["__schema"]["queryType"]["fields"]
        hits = [f for f in fields if any(k in f["name"] for k in ("ermission", "ole", "ecordCount", "redicate"))]
        for f in hits:
            print("ROOT plane=%s name=%s args=%s" % (path.strip("/"), f["name"], json.dumps(f["args"])[:300]))
    except Exception as err:
        print("ROOTS FAIL plane=%s %s %s" % (path.strip("/"), err, text[:200]))
    status, text = ask(
        path,
        'query{ __schema { mutationType { fields { name args { name type { kind name ofType { kind name } } } } } } }',
    )
    try:
        fields = json.loads(text)["data"]["__schema"]["mutationType"]["fields"]
        hits = [f for f in fields if any(k in f["name"] for k in ("ermission", "ole", "redicate"))]
        for f in hits:
            print("MUT plane=%s name=%s args=%s" % (path.strip("/"), f["name"], json.dumps(f["args"])[:400]))
    except Exception as err:
        print("MUTS FAIL plane=%s %s %s" % (path.strip("/"), err, text[:200]))
