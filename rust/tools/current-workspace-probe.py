#!/usr/bin/env python3
"""Two-sided capture of User.currentWorkspace against Twenty 2.61.0.

Reference leg: the live reference's /metadata plane, read only. The workspace
type is read through authenticated introspection (__type(name:"Workspace")) and
the values through currentUser { currentWorkspace { ... } } plus the
currentWorkspace root, which is the same workspace row.

Port leg: the same documents against the port's /metadata plane.

Writes rust/parity/backend/current-workspace-<date>.json.

    python3 rust/tools/current-workspace-probe.py

Environment overrides: REF_CREDS_FILE, REF_METADATA, PORT_METADATA,
PORT_TOKEN_FILE, OUT_DIR, RUN_DATE.
"""

import json
import os
import subprocess
import sys
import urllib.error
import urllib.request

REPO = os.environ.get("REPO_ROOT") or subprocess.run(
    ["git", "rev-parse", "--show-toplevel"], capture_output=True, text=True
).stdout.strip()
REF_CREDS_FILE = os.environ.get("REF_CREDS_FILE", "/tmp/nudge-ref-creds.json")
REF_METADATA = os.environ.get("REF_METADATA", "http://127.0.0.1:3001/metadata")
PORT_METADATA = os.environ.get("PORT_METADATA", "http://127.0.0.1:3000/metadata")
PORT_TOKEN_FILE = os.environ.get("PORT_TOKEN_FILE", "/tmp/nudge-token-mine.json")
OUT_DIR = os.environ.get("OUT_DIR", os.path.join(REPO, "rust/parity/backend"))
RUN_DATE = os.environ.get("RUN_DATE", "2026-12-02")

RENEW = """
mutation RenewToken($appToken: String!) {
  renewToken(appToken: $appToken) {
    tokens {
      accessOrWorkspaceAgnosticToken { token expiresAt }
      refreshToken { token expiresAt }
    }
  }
}
"""

SIGN_IN = """
mutation GetLoginToken($email: String!, $password: String!, $origin: String!) {
  getLoginTokenFromCredentials(email: $email, password: $password, origin: $origin) {
    loginToken { token expiresAt }
  }
}
"""

EXCHANGE = """
mutation Exchange($loginToken: String!, $origin: String!) {
  getAuthTokensFromLoginToken(loginToken: $loginToken, origin: $origin) {
    tokens {
      accessOrWorkspaceAgnosticToken { token expiresAt }
      refreshToken { token expiresAt }
    }
  }
}
"""

INTROSPECT = """
query T($name: String!) {
  __type(name: $name) {
    name
    kind
    enumValues { name }
    fields(includeDeprecated: true) {
      name
      isDeprecated
      type { kind name ofType { kind name ofType { kind name ofType { kind name } } } }
    }
  }
}
"""

NEEDED_TYPES = [
    "Workspace",
    "WorkspaceUrls",
    "IframeMediaPermission",
    "FeatureFlag",
    "AiDataPolicy",
    "AiChatAssistantProfile",
    "BillingSubscription",
    "BillingCustomer",
    "BillingEntitlement",
    "Application",
    "Role",
    "AiModelTier",
    "AiChatAssistantMode",
    "WorkspaceActivationStatus",
    "WorkspaceDiscoverability",
    "BillingSubscriptionItem",
    "BillingSubscriptionSchedulePhase",
    "UserCreditsFallback",
    "SubscriptionStatus",
    "SubscriptionInterval",
    "BillingSubscriptionCollectionMethod",
    "BillingEntitlementKey",
    "FeatureFlagKey",
    "View",
    "ViewField",
    "ViewFilter",
    "ViewFilterGroup",
    "ViewGroup",
    "ViewSort",
]

SCALAR_SELECTION = [
    "id",
    "displayName",
    "logo",
    "logoFileId",
    "inviteHash",
    "deletedAt",
    "createdAt",
    "updatedAt",
    "allowImpersonation",
    "isPublicInviteLinkEnabled",
    "isCampaignClickTrackingEnabled",
    "isCampaignOpenTrackingEnabled",
    "workspaceDiscoverability",
    "trashRetentionDays",
    "eventLogRetentionDays",
    "workspaceMembersCount",
    "activationStatus",
    "metadataVersion",
    "databaseSchema",
    "subdomain",
    "customDomain",
    "isGoogleAuthEnabled",
    "isGoogleAuthBypassEnabled",
    "isTwoFactorAuthenticationEnforced",
    "isPasswordAuthEnabled",
    "isPasswordAuthBypassEnabled",
    "isMicrosoftAuthEnabled",
    "isMicrosoftAuthBypassEnabled",
    "isCustomDomainEnabled",
    "isInternalMessagesImportEnabled",
    "allowedEmbeddingOrigins",
    "editableProfileFields",
    "aiChatModelTier",
    "aiAgentModelTier",
    "isAutoModelSelectionEnabled",
    "aiModelIdByTier",
    "aiEvaluationModelId",
    "aiChatDirectMessageAssistantMode",
    "aiChatInboxAssistantMode",
    "aiAdditionalInstructions",
    "isInternalImportEnabled",
    "isTrialAvailable",
    "hasValidSignedEnterpriseKey",
    "hasValidEnterpriseValidityToken",
    "workspaceCustomApplicationId",
]

OBJECT_SELECTION = [
    "views { id name viewGroups { id } }",
    "iframeMediaPermissions { origin microphone camera }",
    "defaultRole { id label isEditable canBeAssignedToUsers canUpdateAllSettings }",
    "aiChatAssistantProfile { displayName avatarShape avatarColor avatarFace isAvatarAnimated }",
    "workspaceCustomApplication { id name version canBeUninstalled autoUpgrade }",
    "featureFlags { key value }",
    "billingSubscriptions { id status }",
    "installedApplications { id name }",
    "currentBillingSubscription { id status }",
    "billingCustomer { id hasPaymentMethod }",
    "billingEntitlements { key value }",
    "workspaceUrls { customUrl subdomainUrl }",
]

WORKSPACE_IDENTIFYING = (
    "id",
    "inviteHash",
    "createdAt",
    "updatedAt",
    "subdomain",
    "databaseSchema",
    "workspaceCustomApplicationId",
    "views",
    "workspaceMembersCount",
    "defaultRole",
    "workspaceCustomApplication",
    "installedApplications",
)


def workspace_selection(with_timestamps: bool) -> str:
    scalars = [
        name
        for name in SCALAR_SELECTION
        if with_timestamps or name not in ("createdAt", "updatedAt")
    ]
    return "\n".join("  " + name for name in scalars + OBJECT_SELECTION)


def user_query(with_timestamps: bool) -> str:
    return (
        "query CurrentWorkspaceWire {\n  currentUser {\n    id\n    currentWorkspace {\n%s\n    }\n  }\n}\n"
        % workspace_selection(with_timestamps)
    )


def root_query(with_timestamps: bool) -> str:
    return (
        "query CurrentWorkspaceRoot {\n  currentWorkspace {\n%s\n  }\n}\n"
        % workspace_selection(with_timestamps)
    )



VALIDATION_CASES = [
    (
        "unknown-field",
        "query { currentUser { currentWorkspace { bogusZzz } } }",
    ),
    (
        "leaf-without-selection",
        "query { currentUser { currentWorkspace } }",
    ),
    (
        "enum-with-selection",
        "query { currentUser { currentWorkspace { workspaceDiscoverability { x } } } }",
    ),
    (
        "scalar-with-selection",
        "query { currentUser { currentWorkspace { id { x } } } }",
    ),
    (
        "root-leaf-without-selection",
        "query { currentWorkspace }",
    ),
    (
        "root-unknown-field",
        "query { currentWorkspace { bogusZzz } }",
    ),
    (
        "object-without-selection",
        "query { currentUser { currentWorkspace { workspaceUrls } } }",
    ),
    (
        "known-selection",
        "query { currentUser { currentWorkspace { id displayName workspaceUrls { subdomainUrl } } } }",
    ),
]


def message_of(payload):
    errors = payload.get("errors") or []
    if not errors:
        return None
    return errors[0].get("message")


def post(url, token, host, query, variables=None):
    headers = {"Content-Type": "application/json"}
    if host:
        headers["Host"] = host
    if token:
        headers["Authorization"] = "Bearer " + token
    body = {"query": query}
    if variables is not None:
        body["variables"] = variables
    req = urllib.request.Request(
        url, data=json.dumps(body).encode(), headers=headers, method="POST"
    )
    try:
        with urllib.request.urlopen(req, timeout=180) as resp:
            return resp.status, json.loads(resp.read())
    except urllib.error.HTTPError as err:
        raw = err.read().decode("utf-8", "replace")
        try:
            return err.code, json.loads(raw)
        except ValueError:
            return err.code, {"_raw": raw[:400]}
    except Exception as exc:
        return 0, {"_transport": str(exc)[:200]}


def type_text(node):
    if not node:
        return None
    kind = node.get("kind")
    if kind == "NON_NULL":
        return (type_text(node.get("ofType")) or "") + "!"
    if kind == "LIST":
        return "[" + (type_text(node.get("ofType")) or "") + "]"
    return node.get("name")


def sign_in_reference(creds, host):
    origin = creds.get("origin") or ("http://" + host)
    status, body = post(
        REF_METADATA,
        None,
        host,
        SIGN_IN,
        {"email": creds["email"], "password": creds["password"], "origin": origin},
    )
    login_token = (
        ((body.get("data") or {}).get("getLoginTokenFromCredentials") or {}).get(
            "loginToken"
        )
        or {}
    ).get("token")
    if not login_token:
        print(
            "getLoginTokenFromCredentials failed http %s: %s"
            % (status, json.dumps(body)[:300])
        )
        return None, None
    status, body = post(
        REF_METADATA, None, host, EXCHANGE, {"loginToken": login_token, "origin": origin}
    )
    tokens = (
        ((body.get("data") or {}).get("getAuthTokensFromLoginToken") or {}).get("tokens")
        or {}
    )
    access = (tokens.get("accessOrWorkspaceAgnosticToken") or {}).get("token")
    refresh = (tokens.get("refreshToken") or {}).get("token")
    if not access:
        print(
            "getAuthTokensFromLoginToken failed http %s: %s"
            % (status, json.dumps(body)[:300])
        )
        return None, None
    return access, refresh


def renew_reference_token(creds):
    host = creds.get("subdomain", "") + ".localhost:3001"
    status, body = post(
        REF_METADATA, None, host, RENEW, {"appToken": creds["refreshToken"]}
    )
    tokens = ((body.get("data") or {}).get("renewToken") or {}).get("tokens") or {}
    access = (tokens.get("accessOrWorkspaceAgnosticToken") or {}).get("token")
    refresh = (tokens.get("refreshToken") or {}).get("token")
    if not access:
        access, refresh = sign_in_reference(creds, host)
        if not access:
            return None, None, host
    return access, refresh, host


def main():
    creds = json.load(open(REF_CREDS_FILE))
    access, refresh, host = renew_reference_token(creds)
    if not access:
        return 1
    creds["accessToken"] = access
    if refresh:
        creds["refreshToken"] = refresh
    fd = os.open(REF_CREDS_FILE, os.O_WRONLY | os.O_TRUNC)
    with os.fdopen(fd, "w") as fh:
        json.dump(creds, fh, indent=2)
    os.chmod(REF_CREDS_FILE, 0o600)

    reference_types = {}
    for name in NEEDED_TYPES:
        status, body = post(REF_METADATA, access, host, INTROSPECT, {"name": name})
        node = (body.get("data") or {}).get("__type") or {}
        if not node:
            reference_types[name] = {"_missing": True}
            continue
        entry = {"kind": node.get("kind")}
        if node.get("kind") == "ENUM":
            entry["values"] = [v.get("name") for v in node.get("enumValues") or []]
        else:
            entry["fields"] = [
                {
                    "name": f.get("name"),
                    "type": type_text(f.get("type")),
                    "isDeprecated": f.get("isDeprecated"),
                }
                for f in node.get("fields") or []
            ]
        reference_types[name] = entry

    port_token = json.load(open(PORT_TOKEN_FILE))["token"]

    capture = {
        "capturedAt": RUN_DATE,
        "reference": {
            "url": REF_METADATA,
            "host": host,
            "types": reference_types,
            "currentUserCurrentWorkspace": None,
            "currentUserCurrentWorkspaceWithTimestamps": None,
            "currentWorkspaceRoot": None,
        },
        "port": {
            "url": PORT_METADATA,
            "currentUserCurrentWorkspace": None,
            "currentWorkspaceRoot": None,
        },
        "divergences": [],
    }

    _, body = post(REF_METADATA, access, host, user_query(False))
    capture["reference"]["currentUserCurrentWorkspace"] = body
    _, body = post(REF_METADATA, access, host, user_query(True))
    capture["reference"]["currentUserCurrentWorkspaceWithTimestamps"] = body
    _, body = post(REF_METADATA, access, host, root_query(True))
    capture["reference"]["currentWorkspaceRoot"] = body

    _, body = post(PORT_METADATA, port_token, None, user_query(True))
    capture["port"]["currentUserCurrentWorkspace"] = body
    _, body = post(PORT_METADATA, port_token, None, root_query(True))
    capture["port"]["currentWorkspaceRoot"] = body

    def workspace_of(payload, path):
        node = payload
        for key in path:
            node = node.get(key) if isinstance(node, dict) else None
        return node

    ref = (
        workspace_of(
            capture["reference"]["currentUserCurrentWorkspace"],
            ["data", "currentUser", "currentWorkspace"],
        )
        or {}
    )
    port = (
        workspace_of(
            capture["port"]["currentWorkspaceRoot"], ["data", "currentWorkspace"]
        )
        or workspace_of(
            capture["port"]["currentUserCurrentWorkspace"],
            ["data", "currentUser", "currentWorkspace"],
        )
        or {}
    )

    ref_keys = sorted(key for key in ref if key != "__typename")
    port_keys = sorted(key for key in port if key != "__typename")
    capture["divergences"].append(
        {
            "case": "field-set",
            "referenceCount": len(ref_keys),
            "portCount": len(port_keys),
            "missingOnPort": sorted(set(ref_keys) - set(port_keys)),
            "extraOnPort": sorted(set(port_keys) - set(ref_keys)),
        }
    )

    identical = []
    different = []
    for key in ref_keys:
        if key not in port:
            continue
        if ref[key] == port[key]:
            identical.append(key)
        else:
            different.append(
                {
                    "field": key,
                    "reference": ref[key],
                    "port": port[key],
                    "workspaceIdentifying": key in WORKSPACE_IDENTIFYING,
                }
            )

    capture["divergences"].append(
        {
            "case": "values",
            "identicalCount": len(identical),
            "identical": sorted(identical),
            "differentCount": len(different),
            "different": different,
        }
    )

    validation = []
    for name, query in VALIDATION_CASES:
        _, ref_body = post(REF_METADATA, access, host, query)
        _, port_body = post(PORT_METADATA, port_token, None, query)
        ref_message = message_of(ref_body)
        port_message = message_of(port_body)
        validation.append(
            {
                "case": name,
                "query": query,
                "referenceMessage": ref_message,
                "portMessage": port_message,
                "identical": ref_message == port_message,
            }
        )
    capture["validation"] = validation

    path = os.path.join(OUT_DIR, "current-workspace-%s.json" % RUN_DATE)
    os.makedirs(OUT_DIR, exist_ok=True)
    with open(path, "w") as fh:
        json.dump(capture, fh, indent=2)
    print("reference fields: %d, port fields: %d" % (len(ref_keys), len(port_keys)))
    print("missing on port: %s" % sorted(set(ref_keys) - set(port_keys)))
    print("identical values: %d, different: %d" % (len(identical), len(different)))
    for case in validation:
        print("validation %-28s identical=%s" % (case["case"], case["identical"]))
        if not case["identical"]:
            print("  reference: %s" % case["referenceMessage"])
            print("  port:      %s" % case["portMessage"])
    print("wrote %s" % path)
    return 0


if __name__ == "__main__":
    sys.exit(main())
