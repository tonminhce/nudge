"""The reference's own shape for each stub-blocked root, read from live introspection.

Arming a root means answering it the way the reference does, so the arm needs the reference's argument
list (names and types, including which are non-null) and the field set of its return type, nested one
level further where the return object contains objects. This capture reads that from `__schema` on
twenty-ref :3001 for every root in the de-stub demand and prints it as a compact spec:

    ROOT <name> args=<name:Type,...> returns=<Type>{field:Type, sub.Field:{field:Type}}

Introspection only, so the reference is never written to. `__inputValues` is deliberately not requested:
defaults do not change what an arm must return.
"""

import json
import urllib.error
import urllib.request

REF = "http://127.0.0.1:3001"
REF_TOKEN = json.load(open("/tmp/mc-av-ref-token.json"))
REF_HOST = REF_TOKEN["origin"].split("://", 1)[1].split(".localhost", 1)[0]

ROOTS = [
    "createApiKey",
    "revokeApiKey",
    "generateApiKeyToken",
    "impersonate",
    "stopImpersonation",
    "generateTwoFactorAuthenticationBackupCodes",
    "twoFactorAuthenticationBackupCodeStatus",
    "deleteTwoFactorAuthenticationMethod",
    "initiateOTPProvisioning",
    "initiateOTPProvisioningForAuthenticatedUser",
    "generateTwoFactorAuthenticationRecoveryCode",
    "getAuthTokensFromTwoFactorAuthenticationRecoveryCode",
    "getAuthTokensFromOTP",
    "verifyTwoFactorAuthenticationMethodForAuthenticatedUser",
    "getAuthTokensFromSSOExchangeToken",
    "sendInvitations",
    "deleteWorkspaceInvitation",
    "activateWorkspace",
    "signUpInWorkspace",
    "getAuthorizationUrlForSSO",
    "verifyEmailAndGetWorkspaceAgnosticToken",
]

FIELDS = (
    "fields{ name args{ name type{ kind name ofType{ kind name ofType{ name } } } }"
    " type{ kind name ofType{ kind name ofType{ name } } } }"
)
QUERY = (
    "query{ __schema{ mutationType{ %s } queryType{ %s } } }" % (FIELDS, FIELDS)
)
TYPE_QUERY = 'query{ __type(name:"%s"){ kind name fields{ name type{ kind name ofType{ kind name ofType{ name } } } } } }'
INPUT_QUERY = 'query{ __type(name:"%s"){ inputFields{ name type{ kind name ofType{ kind name ofType{ name } } } } } }'


def post(path, document):
    req = urllib.request.Request(
        REF + path,
        data=json.dumps({"query": document}).encode(),
        headers={
            "Content-Type": "application/json",
            "Host": REF_HOST,
            "Authorization": "Bearer " + REF_TOKEN["token"],
        },
        method="POST",
    )
    try:
        with urllib.request.urlopen(req, timeout=60) as res:
            return json.loads(res.read(8388608).decode("utf-8", "replace"))
    except urllib.error.HTTPError as err:
        return {"httpError": err.code, "body": err.read(4000).decode("utf-8", "replace")[:200]}
    except Exception as err:  # noqa: BLE001
        return {"error": type(err).__name__, "message": str(err)[:160]}


def flatten(node):
    if not node:
        return "?"
    if node.get("name"):
        return node["name"]
    inner = flatten(node.get("ofType"))
    return "%s<%s>" % (node.get("kind"), inner)


def main():
    print("REF_HOST=%s" % REF_HOST)
    schema = (post("/metadata", QUERY).get("data") or {}).get("__schema") or {}
    table = {}
    for kind in ("queryType", "mutationType"):
        for field in (schema.get(kind) or {}).get("fields") or []:
            table[field["name"]] = field

    for name in ROOTS:
        field = table.get(name)
        if not field:
            print("ROOT %s ref_declared=False" % name)
            continue
        args = [(a["name"], flatten(a.get("type"))) for a in field.get("args") or []]
        returns = flatten(field.get("type"))
        print("ROOT %s plane=%s args=%s returns=%s" % (
            name,
            "query" if name in {f["name"] for f in ((schema.get("queryType") or {}).get("fields") or [])} else "mutation",
            ",".join("%s:%s" % (k, v) for k, v in args) or "-",
            returns,
        ))

        leaf = returns.replace("NON_NULL<", "").rstrip(">")
        if leaf.endswith("Input"):
            continue
        detail = (post("/metadata", TYPE_QUERY % leaf).get("data") or {}).get("__type") or {}
        printed = []
        for f in detail.get("fields") or []:
            shape = flatten(f.get("type"))
            printed.append("%s:%s" % (f["name"], shape))
            inner = shape.replace("NON_NULL<", "").replace("LIST<", "").rstrip(">")
            if inner in ("String", "Boolean", "Int", "Float", "UUID", "DateTime", "JSON") or not inner:
                continue
            nested = (post("/metadata", TYPE_QUERY % inner).get("data") or {}).get("__type") or {}
            sub = ",".join(
                "%s:%s" % (sf["name"], flatten(sf.get("type"))) for sf in nested.get("fields") or []
            )
            if sub:
                printed[-1] += "{%s}" % sub
        print("  SHAPE %s" % ",".join(printed))

        for arg_name, arg_type in args:
            leaf_arg = arg_type.replace("NON_NULL<", "").replace("LIST<", "").rstrip(">")
            if not leaf_arg.endswith("Input"):
                continue
            detail = (post("/metadata", INPUT_QUERY % leaf_arg).get("data") or {}).get("__type") or {}
            print("  INPUT %s %s" % (
                leaf_arg,
                ",".join(
                    "%s:%s" % (i["name"], flatten(i.get("type"))) for i in detail.get("inputFields") or []
                ),
            ))


if __name__ == "__main__":
    main()
