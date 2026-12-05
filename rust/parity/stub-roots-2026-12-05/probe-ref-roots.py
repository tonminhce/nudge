"""Probe the reference's declared metadata roots for the 18 stub carriers."""

import json
import sys
import urllib.error
import urllib.request

REF_ORIGIN = json.load(open("/tmp/nudge-ref-creds.json"))["origin"]
REF_HOST = REF_ORIGIN.split("://", 1)[1]
REF_TOKEN = json.load(open("/tmp/ref-token-creds.json"))["token"]

ROOTS = [
    "initiateOTPProvisioning",
    "initiateOTPProvisioningForAuthenticatedUser",
    "verifyTwoFactorAuthenticationMethodForAuthenticatedUser",
    "getAuthTokensFromOTP",
    "getAuthTokensFromTwoFactorAuthenticationRecoveryCode",
    "generateTwoFactorAuthenticationBackupCodes",
    "twoFactorAuthenticationBackupCodeStatus",
    "deleteTwoFactorAuthenticationMethod",
    "generateTwoFactorAuthenticationRecoveryCode",
    "createApiKey",
    "generateApiKeyToken",
    "revokeApiKey",
    "getApiKeyRoles",
    "impersonate",
    "stopImpersonation",
    "activateWorkspace",
    "getAuthorizationUrlForSSO",
    "getAuthTokensFromSSOExchangeToken",
    "deleteWorkspaceInvitation",
]


def gq(endpoint, query, token=None):
    headers = {"Content-Type": "application/json", "Host": REF_HOST}
    if token:
        headers["Authorization"] = "Bearer " + token
    req = urllib.request.Request(
        "http://127.0.0.1:3001" + endpoint,
        data=json.dumps({"query": query}).encode(),
        headers=headers,
        method="POST",
    )
    try:
        with urllib.request.urlopen(req, timeout=120) as r:
            return json.loads(r.read())
    except urllib.error.HTTPError as e:
        return {"httpError": e.code, "body": e.read().decode("utf-8", "replace")[:600]}


def flat(t):
    parts = []
    while t:
        parts.append({"kind": t.get("kind"), "name": t.get("name")})
        t = t.get("ofType")
    return "".join(
        ("!" if p["kind"] == "NON_NULL" else "")
        + (p["name"] or ("[" if p["kind"] == "LIST" else ""))
        for p in parts
    )


def render(t):
    if t is None:
        return None
    kind = t.get("kind")
    if kind == "NON_NULL":
        inner = render(t.get("ofType"))
        return inner + "!" if inner else None
    if kind == "LIST":
        inner = render(t.get("ofType"))
        return "[" + (inner or "") + "]"
    return t.get("name")


FIELDS = (
    "fields(includeDeprecated:true){name args{name type{kind name ofType{kind name "
    "ofType{kind name}}} type{kind name ofType{kind name ofType{kind name}}}} "
    "type{kind name ofType{kind name ofType{kind name ofType{kind name}}}}} "
    "enumValues{name}"
)


def type_shape(name, endpoint="/metadata"):
    input_fields = (
        "inputFields{name defaultValue type{kind name ofType{kind name "
        "ofType{kind name ofType{kind name}}}}}"
    )
    d = gq(
        endpoint,
        "{__type(name:\"%s\"){kind name %s enumValues{name} %s}}"
        % (name, FIELDS, input_fields),
        REF_TOKEN,
    )
    t = (d.get("data") or {}).get("__type")
    if not t:
        return {"error": d}
    out = {}
    for f in t.get("fields") or []:
        out[f["name"]] = {
            "args": {a["name"]: render(a["type"]) for a in f.get("args") or []},
            "argOrder": [a["name"] for a in f.get("args") or []],
            "type": render(f["type"]),
        }
    inputs = {}
    for f in t.get("inputFields") or []:
        inputs[f["name"]] = {
            "type": render(f["type"]),
            "default": f.get("defaultValue"),
        }
    return {"kind": t.get("kind"), "fields": out, "inputFields": inputs,
            "inputOrder": [f["name"] for f in t.get("inputFields") or []],
            "enumValues": [e["name"] for e in t.get("enumValues") or []]}


def root_decl(name):
    q = ("{ Mutation: __type(name:\"Mutation\"){fields(includeDeprecated:true)"
         "{name args{name type{kind name ofType{kind name ofType{kind name}}} "
         "type{kind name ofType{kind name ofType{kind name ofType{kind name}}}}} "
         "deprecationReason}}}")
    return q


def main():
    mode = sys.argv[1] if len(sys.argv) > 1 else "roots"
    if mode == "capability":
        d = gq("/metadata", "{__type(name:\"AuthTokens\"){name fields{name type{kind name}}}}",
               REF_TOKEN)
        print("introspection_with_token:", json.dumps(d)[:400])
        d2 = gq("/metadata", "{__typename}")
        print("baseline_meta:", json.dumps(d2)[:200])
        return
    if mode == "types":
        names = sys.argv[2].split(",")
        out = {n: type_shape(n) for n in names}
        print(json.dumps(out, indent=1, sort_keys=True))
        return
    TYPE = "type{kind name ofType{kind name ofType{kind name ofType{kind name}}}}"
    ARG = "name defaultValue " + TYPE
    root_q = (
        "{__type(name:\"@KIND@\"){fields(includeDeprecated:true){name deprecationReason "
        "args{@ARG@} @TYPE@}}}"
        .replace("@ARG@", "name defaultValue " + TYPE)
        .replace("@TYPE@", TYPE)
        .replace("@KIND@", "%s")
    )
    shape = {}
    for kind in ("Query", "Mutation"):
        d = gq("/metadata", root_q % kind, REF_TOKEN)
        t = (d.get("data") or {}).get("__type")
        if not t:
            print(kind, "ERROR", json.dumps(d)[:400])
            continue
        by_name = {f["name"]: f for f in t.get("fields") or []}
        for root in ROOTS:
            f = by_name.get(root)
            if not f:
                continue
            shape[root] = {
                "kind": kind,
                "argOrder": [a["name"] for a in f.get("args") or []],
                "args": {a["name"]: {"type": render(a["type"]),
                                     "default": a.get("defaultValue")}
                         for a in f.get("args") or []},
                "return": render(f["type"]),
                "deprecationReason": f.get("deprecationReason"),
            }
    print(json.dumps(shape, indent=1, sort_keys=True))
    missing = [r for r in ROOTS if r not in shape]
    print("NOT_DECLARED_ON_REFERENCE:", missing, file=sys.stderr)


if __name__ == "__main__":
    main()
