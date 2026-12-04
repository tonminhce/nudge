#!/usr/bin/env python3
"""Capture the reference's contract for every auth root the port still stubs.

Usage: probe-auth-roots.py <token-file> <Query|Mutation> [mode]

Cells, all against the read-only reference `/metadata`:

1. `SIGNATURE` - the field's arguments (name, rendered type, declared default), its rendered return
   type and whether it is deprecated. From `__type(name:"Query"|"Mutation")` with
   `includeDeprecated: true`, because the default view hides deprecated members.
2. `NOARGS` - the document with every argument omitted. Only sent when the signature shows at least
   one NON_NULL argument without a default, so the reference must answer a required-argument
   validation error instead of executing. That error carries the exact wording a pin asserts.
3. `UNKNOWNARG` - one argument named `zzParityProbe`, which no signature declares. A validation
   error is guaranteed, so nothing can persist, and the message names the field.
4. `BADARG` - the document with arguments that are valid GraphQL literals but invalid values
   (empty token, nil UUID, `not-a-email`, a number where a String is declared) plus a
   `{ __typename }` selection. Type-invalid literals make refusal structural; value-invalid ones
   are used where the declared type is a permissive scalar.
5. `UNAUTH` - the same document as BADARG with no bearer token, which is the answer a pin named for
   an authenticated caller has to reproduce.

`SKIP` is printed instead of a request for any root whose bad arguments could plausibly be accepted
and mutate a row (`createApiKey`, `activateWorkspace`, `signUp` at the unauthenticated cell).

Prints no token value and issues no mutation that the reference can carry out.
"""

import json
import sys
import urllib.error
import urllib.request

# plane, name, bad-argument literal body, roots whose BADARG cell cannot be proven write-free
ROOTS = [
    ("Query", "checkUserExists", '{"email":"not-a-email"}', ""),
    ("Query", "validatePasswordResetToken", '{"passwordResetToken":""}', ""),
    ("Query", "findWorkspaceInvitations", '{}', ""),
    ("Query", "twoFactorAuthenticationBackupCodeStatus", '{}', ""),
    ("Mutation", "signUp", '{"email":"not-a-email","password":12345}', "bad-email-type"),
    ("Mutation", "emailPasswordResetLink", '{"email":"not-a-email"}', ""),
    ("Mutation", "verifyEmailAndGetLoginToken",
     '{"emailVerificationToken":"","email":"not-a-email","origin":12345}', "bad-origin-type"),
    ("Mutation", "resendEmailVerificationToken",
     '{"email":"not-a-email","origin":12345}', "bad-origin-type"),
    ("Mutation", "updatePasswordViaResetToken",
     '{"passwordResetToken":"","newPassword":12345}', "bad-password-type"),
    ("Mutation", "sendInvitations", '{"invitations":12345}', "bad-list-type"),
    ("Mutation", "signUpInWorkspace", '{"invitationHash":12345}', "bad-hash-type"),
    ("Mutation", "deleteWorkspaceInvitation",
     '{"invitationId":"00000000-0000-0000-0000-000000000000","workspaceId":12345}',
     "bad-workspace-type"),
    ("Mutation", "resendWorkspaceInvitation",
     '{"invitationId":"00000000-0000-0000-0000-000000000000","workspaceId":12345}',
     "bad-workspace-type"),
    ("Mutation", "createApiKey", '{"name":"zz-parity-probe","expiresAt":"not-a-date"}',
     "could-insert"),
    ("Mutation", "revokeApiKey", '{"apiKeyId":"00000000-0000-0000-0000-000000000000"}', ""),
    ("Mutation", "generateApiKeyToken",
     '{"apiKeyId":"00000000-0000-0000-0000-000000000000","expiresAt":12345}', "bad-expires-type"),
    ("Mutation", "renewToken", '{"token":""}', ""),
    ("Mutation", "generateTwoFactorAuthenticationBackupCodes", '{"methodId":12345}',
     "bad-method-type"),
    ("Mutation", "deleteTwoFactorAuthenticationMethod", '{"methodId":12345}', "bad-method-type"),
    ("Mutation", "initiateOTPProvisioning", '{"method":12345}', "bad-method-type"),
    ("Mutation", "initiateOTPProvisioningForAuthenticatedUser", '{"method":12345}',
     "bad-method-type"),
    ("Mutation", "generateTwoFactorAuthenticationRecoveryCode", '{"methodId":12345}',
     "bad-method-type"),
    ("Mutation", "getAuthTokensFromTwoFactorAuthenticationRecoveryCode",
     '{"twoFactorAuthenticationRecoveryToken":""}', ""),
    ("Mutation", "getAuthTokensFromOTP", '{"otp":""}', ""),
    ("Mutation", "verifyTwoFactorAuthenticationMethodForAuthenticatedUser",
     '{"twoFactorAuthenticationMethodId":"not-an-id","code":12345}', "bad-code-type"),
    ("Mutation", "getAuthTokensFromSSOExchangeToken", '{"ssoExchangeToken":""}', ""),
    ("Mutation", "impersonate", '{"userId":"00000000-0000-0000-0000-000000000000"}', ""),
    ("Mutation", "stopImpersonation", '{}', ""),
    ("Mutation", "activateWorkspace", '{"subdomain":12345}', "bad-subdomain-type"),
]

FIELDS = (
    'fields(includeDeprecated: true) { name deprecationReason args { name type '
    '{ ...t } defaultValue } type { ...t } }'
)
TYPE_FRAGMENT = (
    'fragment t on __Type { kind name ofType { kind name ofType { kind name ofType { '
    'kind name ofType { kind name } } } } }'
)
# arguments that must not be omitted: the reference would then execute instead of refusing
WRITE_RISK_NO_UNAUTH = {"signUp", "emailPasswordResetLink", "verifyEmailAndGetLoginToken"}


def render(node):
    if node is None:
        return "?"
    kind = node.get("kind")
    if kind in ("OBJECT", "INPUT_OBJECT", "ENUM", "SCALAR", "INTERFACE", "UNION"):
        return node.get("name") or "?"
    if kind == "NON_NULL":
        return render(node.get("ofType")) + "!"
    if kind == "LIST":
        return "[" + render(node.get("ofType")) + "]"
    return kind or "?"


def text(node):
    node = node or {}
    return (node.get("name") or "") or text(node.get("ofType"))


def call(url, headers, query):
    request = urllib.request.Request(
        url, data=json.dumps({"query": query}).encode(), headers=headers, method="POST"
    )
    try:
        with urllib.request.urlopen(request, timeout=60) as response:
            return response.status, json.loads(response.read().decode("utf8", "replace"))
    except urllib.error.HTTPError as error:
        raw = error.read().decode("utf8", "replace")
        try:
            return error.code, json.loads(raw)
        except ValueError:
            return error.code, {"raw": raw[:300]}
    except Exception as error:
        return 0, {"transport": str(error)[:200]}


def answer(label, name, status, payload, show_data=False):
    payload = payload if isinstance(payload, dict) else {}
    errors = payload.get("errors") or []
    first = errors[0] if errors else {}
    extensions = first.get("extensions") or {}
    data = ""
    if show_data:
        data = " data=%s" % json.dumps(payload.get("data"))[:90]
    print(
        "%s %s http=%s code=%s subCode=%s%s errorCount=%d message=%s" % (
            label, name, status, extensions.get("code", "-"), extensions.get("subCode", "-"),
            data, len(errors), json.dumps(first.get("message", "-"))[:190],
        )
    )


def main():
    signed = json.load(open(sys.argv[1]))
    root_type = sys.argv[2]
    host = signed["origin"].split("://", 1)[1]
    if ".localhost" in host or host.startswith("localhost:"):
        url = "http://127.0.0.1" + host.split(".localhost", 1)[1] + "/metadata"
        base = {"host": host}
    else:
        url = signed["origin"].rstrip("/") + "/metadata"
        base = {}
    base["content-type"] = "application/json"
    authed = dict(base)
    authed["authorization"] = "Bearer " + signed["token"]

    keyword = "query" if root_type == "Query" else "mutation"
    query = (
        TYPE_FRAGMENT + ' { __type(name: "' + root_type + '") { name ' + FIELDS + ' } }'
    )
    status, payload = call(url, authed, query)
    info = ((payload.get("data") or {}).get("__type") or {})
    declared = {field["name"]: field for field in info.get("fields") or []}
    print("# plane=%s introspection_http=%s fields=%d" % (root_type, status, len(declared)))

    for plane, name, args, risk in ROOTS:
        if plane != root_type:
            continue
        field = declared.get(name)
        if field is None:
            print("SIGNATURE %s ABSENT_ON_%s" % (name, root_type.upper()))
        else:
            arguments = []
            required = 0
            for argument in field.get("args") or []:
                rendered = render(argument.get("type"))
                default = argument.get("defaultValue")
                if rendered.endswith("!") and not default:
                    required += 1
                arguments.append(
                    "%s: %s%s" % (
                        argument["name"], rendered,
                        " =" + default if default else "",
                    )
                )
            print(
                "SIGNATURE %s(%s): %s%s" % (
                    name, ", ".join(arguments), render(field.get("type")),
                    " DEPRECATED=%s" % json.dumps(field.get("deprecationReason"))
                    if field.get("deprecationReason") else "",
                )
            )
            if not arguments:
                print("NOARGS %s SKIP no declared arguments" % name)
            elif required:
                status, payload = call(
                    url, authed, "%s P { %s { __typename } }" % (keyword, name)
                )
                answer("NOARGS", name, status, payload)
            else:
                print("NOARGS %s SKIP no required arguments" % name)

            status, payload = call(
                url, authed,
                "%s P { %s(zzParityProbe: 1) { __typename } }" % (keyword, name),
            )
            answer("UNKNOWNARG", name, status, payload)

            body = "" if args == "{}" else "(%s)" % ", ".join(
                "%s:%s" % (key, json.dumps(value) if isinstance(value, str) else value)
                for key, value in json.loads(args).items()
            )
            document = "%s P { %s%s { __typename } }" % (keyword, name, body)
            if risk.startswith("could-insert"):
                print("BADARG %s SKIP %s" % (name, risk))
            else:
                status, payload = call(url, authed, document)
                answer("BADARG", name, status, payload, show_data=True)
            if name in WRITE_RISK_NO_UNAUTH:
                print("UNAUTH %s SKIP public root, value-invalid args only" % name)
                status, payload = call(
                    url, base,
                    "%s P { %s(email:12345) { __typename } }" % (keyword, name),
                )
                answer("UNAUTHTYPEBAD", name, status, payload, show_data=True)
            else:
                status, payload = call(url, base, document)
                answer("UNAUTH", name, status, payload, show_data=True)
        print("ROOT %s argTypes=%s" % (
            name,
            ",".join(sorted({text(argument.get("type")) for argument in
                             (field or {}).get("args") or []})) or "-",
        ))
    return 0


if __name__ == "__main__":
    sys.exit(main())
