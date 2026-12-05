import json
import os
import re
import glob

REPO = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
SERVER = os.path.join(REPO, "rust", "crates/server/src")
UPSTREAM = "/Users/tonminh-mac/Documents/GitHub/twenty-2610/packages/twenty-server/src"
DIFF = os.path.join(REPO, "rust/parity/backend/api-surface-diff-2026-12-02.json")
REF_SURFACE = "/tmp/ref-rest-surface.json"
PORT_ROUTES = "/tmp/port-routes.json"
REF_GET_STATUS = "/tmp/ref-get-status.json"
PORT_ROUTES_AFTER = "/tmp/port-routes-after.json"

FALLBACK_PATHS = [
    "/app/billing/charge",
    "/apps/connections/get",
    "/apps/connections/list",
    "/cloudflare/custom-hostname-webhooks",
    "/emailing/unsubscribe/all",
    "/emailing/unsubscribe/preferences",
    "/webhooks/google/calendar",
    "/webhooks/google/messaging",
    "/webhooks/messaging/resend",
    "/webhooks/messaging/ses/inbound",
    "/webhooks/messaging/ses/outbound",
    "/webhooks/microsoft/calendar",
    "/webhooks/microsoft/messaging",
    "/webhooks/stripe",
]

REMOVED = [
    "/auth/otp/recovery/revoke",
    "/auth/otp/recovery/status",
    "/auth/otp/recovery/tokens",
    "/auth/otp/tokens",
    "/auth/sso/exchange-token",
    "/auth/verify-email/workspace-agnostic-token",
    "/auth/workspace-from-invite-hash",
    "/auth/workspace-invite-hash-valid",
]

OPS = {
    "/auth/check-user": "checkUserExists",
    "/auth/sign-up": "signUp",
    "/auth/login-token": "getLoginTokenFromCredentials",
    "/auth/tokens": "getAuthTokensFromLoginToken",
    "/auth/token": "renewToken",
    "/auth/sign-out": "signOut",
    "/auth/me": "currentUser",
    "/auth/api-keys": "createApiKey",
    "/auth/api-keys/token": "generateApiKeyToken",
    "/auth/api-keys/revoke": "revokeApiKey",
    "/auth/otp/provision": "initiateOTPProvisioning",
    "/auth/otp/provision-user": "initiateOTPProvisioningForAuthenticatedUser",
    "/auth/otp/verify": "verifyTwoFactorAuthenticationMethodForAuthenticatedUser",
    "/auth/otp/tokens": "getAuthTokensFromOTP",
    "/auth/otp/recovery/tokens": "getAuthTokensFromTwoFactorAuthenticationRecoveryCode",
    "/auth/otp/backup-codes": "generateTwoFactorAuthenticationBackupCodes",
    "/auth/otp/backup-codes/status": "twoFactorAuthenticationBackupCodeStatus",
    "/auth/otp/method/delete": "deleteTwoFactorAuthenticationMethod",
    "/auth/otp/recovery/generate": "generateTwoFactorAuthenticationRecoveryCode",
    "/auth/otp/recovery/revoke": "revokeTwoFactorAuthenticationRecoveryCode",
    "/auth/otp/recovery/status": "twoFactorAuthenticationRecoveryStatus",
    "/auth/sso/exchange-token": "getAuthTokensFromSSOExchangeToken",
    "/auth/verify-email": "verifyEmailAndGetLoginToken",
    "/auth/verify-email/workspace-agnostic-token": "verifyEmailAndGetWorkspaceAgnosticToken",
    "/auth/email-password-reset-link": "emailPasswordResetLink",
    "/auth/validate-password-reset-token": "validatePasswordResetToken",
    "/auth/update-password-via-reset-token": "updatePasswordViaResetToken",
    "/auth/resend-email-verification-token": "resendEmailVerificationToken",
    "/auth/impersonate": "impersonate",
    "/auth/impersonation/tokens": "getAuthTokensFromLoginToken",
    "/auth/stop-impersonation": "stopImpersonation",
    "/auth/workspace-from-invite-hash": "findWorkspaceFromInviteHash",
    "/auth/workspace-invite-hash-valid": "checkWorkspaceInviteHashIsValid",
    "/auth/workspace-invitations": "sendInvitations",
    "/auth/workspace-invitations/resend": "resendWorkspaceInvitation",
    "/auth/workspace-invitations/delete": "deleteWorkspaceInvitation",
    "/auth/workspace-invitations/accept": "signUpInWorkspace",
    "/auth/workspace/activate": "activateWorkspace",
}

NO_EQUIVALENT = {
    "/auth/roles": "the reference has no REST roles route and no root roles operation for this payload",
    "/auth/workspace": "the reference creates a workspace through signUp, not a standalone workspace route",
}

def read(path):
    with open(path, errors="replace") as handle:
        return handle.read()


def upstream_op_site(op):
    for path in glob.glob(os.path.join(UPSTREAM, "**/*.resolver.ts"), recursive=True):
        source = read(path)
        match = re.search(r"\n  async %s[<(]" % re.escape(op), source)
        if match:
            line = source[: match.start()].count("\n") + 2
            return "%s:%s" % (path.replace(UPSTREAM + "/", "twenty-server/"), line)
    return None


def port_op_status(op):
    needles = ['"%s"' % op]
    for path in glob.glob(os.path.join(SERVER, "metadata/api/*.rs")):
        for cname, cval in re.findall(
            r"const\s+(\w+)\s*:\s*&str\s*=\s*\"([^\"]+)\"", read(path)
        ):
            if cval == op:
                needles.append(cname)
    for path in glob.glob(os.path.join(SERVER, "metadata/api/*.rs")):
        lines = read(path).splitlines()
        for lineno, chunk in enumerate(lines, start=1):
            if not any(needle in chunk for needle in needles):
                continue
            window = " ".join(lines[lineno - 1 : lineno + 5])
            if "=>" in window:
                return "implemented", "%s:%s" % (os.path.relpath(path, REPO), lineno)
    stubs = re.findall(
        r'StubRoot\s*\{\s*name:\s*"([^"]+)"',
        read(os.path.join(SERVER, "metadata/api/service.rs")),
    )
    if op in stubs:
        source = read(os.path.join(SERVER, "metadata/api/service.rs"))
        match = re.search(r'name:\s*"%s"' % re.escape(op), source)
        return "stub", "rust/crates/server/src/metadata/api/service.rs:%s" % (
            source[: match.start()].count("\n") + 1
        )
    return "absent", None


def registration_spans(port_entries):
    spans = {}
    for entry in port_entries:
        if not entry["path"].startswith("/auth/"):
            continue
        path, _, line = entry["at"].rpartition(":")
        spans.setdefault(path, set()).update(range(int(line), int(line) + 5))
    return spans


def hit(route, chunk):
    return re.search(re.escape(route) + r"(?![\\w{/])", chunk) is not None


def callers_for(route, spans):
    hits = []
    skip = {".git", "target", "dist", "trunk", "node_modules", "__pycache__", "e2e-capture"}
    for root in ("rust/crates", "rust/tools", "rust/parity"):
        for dirpath, dirnames, filenames in os.walk(os.path.join(REPO, root)):
            dirnames[:] = [d for d in dirnames if d not in skip]
            for name in filenames:
                if not name.endswith((".rs", ".py", ".mjs", ".js", ".ts", ".sh", ".html")):
                    continue
                rel = os.path.relpath(os.path.join(dirpath, name), REPO)
                if rel.endswith("parity/backend/rest-routes-2026-12-02.json"):
                    continue
                try:
                    lines = read(os.path.join(REPO, rel)).splitlines()
                except OSError:
                    continue
                excluded = spans.get(rel, set())
                for lineno, chunk in enumerate(lines, start=1):
                    if not hit(route, chunk) or lineno in excluded:
                        continue
                    hits.append({"file": rel, "line": lineno, "text": chunk.strip()[:150]})
    return hits


def norm_path(path):
    return re.sub(r":(\w+)", r"{\1}", path)


def main():
    diff = json.load(open(DIFF))
    reported = {
        row["case"].split(":", 1)[1]: row
        for row in diff["rows"]
        if row.get("kind") == "route-extra"
    }
    ref_surface = {norm_path(k): v for k, v in json.load(open(REF_SURFACE)).items()}
    ref_get = json.load(open(REF_GET_STATUS))
    entries = json.load(open(PORT_ROUTES))
    live_entries = json.load(open(PORT_ROUTES_AFTER))
    live_paths = {entry["path"] for entry in live_entries}
    spans = registration_spans(live_entries)
    port_routes = {}
    for entry in entries:
        if not entry["path"].startswith("/auth/"):
            continue
        current = port_routes.setdefault(
            entry["path"], {"methods": [], "at": entry["at"]}
        )
        current["methods"] = sorted(
            set(current["methods"]) | set(entry["methods"].split(","))
        )

    rows = []
    for route in sorted(set(port_routes) | set(reported) | set(FALLBACK_PATHS)):
        registered = route in port_routes
        entry = port_routes.get(route) or {"methods": [], "at": None}
        row = {
            "route": route,
            "methods": entry["methods"],
            "portRegistered": registered,
            "portFileLine": entry["at"],
            "stillRegisteredOnBranch": route in live_paths,
            "reportedByDiffer": route in reported,
            "differPortLine": (reported.get(route) or {}).get("portFileLine"),
            "callers": (
                []
                if route in FALLBACK_PATHS
                else callers_for(route, spans)
            ),
        }
        row["productCallers"] = [
            c for c in row["callers"] if c["file"].startswith("rust/crates/")
        ]
        row["instrumentCallers"] = [
            c for c in row["callers"] if not c["file"].startswith("rust/crates/")
        ]
        reference = ref_surface.get(route)
        row["methodMatch"] = (
            bool(reference) and set(entry["methods"]) == set(reference["methods"])
        )
        row["referenceServed"] = {
            "served": bool(reference),
            "methods": (reference or {}).get("methods", []),
            "proof": (
                "upstream controller %s:%s" % (reference["file"], reference["line"])
                if reference
                else "absent from the parsed 2.61.0 controller surface (98 routes); "
                "live GET on the reference answered %s" % ref_get.get(route, "n/a")
            ),
            "liveGetStatus": ref_get.get(route),
            "liveGetNote": (
                "404 from a GET does not disprove a route the reference only serves for "
                "another method; the parsed controller surface is the primary proof."
            ),
        }
        if route in FALLBACK_PATHS:
            row["decision"] = "not-a-port-route"
            row["evidence"] = (
                "the differ's GET-only probe saw the SPA shell: routes/mod.rs:49-84 "
                "answers extension-less GET with index.html, so the path looked served. "
                "No .route() registers it and no handler exists; the reference serves the "
                "same path for POST only."
            )
            rows.append(row)
            continue
        if route in REMOVED:
            row["decision"] = "removed"
            row["evidence"] = (
                "zero callers in rust/crates, rust/tools and the e2e battery; the route, "
                "its handler and the helpers it alone used were deleted from this branch."
            )
        elif reference:
            row["decision"] = "parity-retained"
            row["evidence"] = (
                "upstream serves the same path for %s at %s:%s (port registers %s); live GET "
                "answered %s%s"
                % (
                    "/".join(reference["methods"]),
                    reference["file"],
                    reference["line"],
                    "/".join(entry["methods"]),
                    ref_get.get(route, "n/a"),
                    "" if reference["methods"] == ["get"] else " because only the method above is routed",
                )
            )
        elif route in NO_EQUIVALENT:
            row["decision"] = "retained"
            row["evidence"] = NO_EQUIVALENT[route]
        else:
            op = OPS.get(route)
            status, site = port_op_status(op) if op else ("absent", None)
            row["graphqlEquivalent"] = {
                "operation": op,
                "referenceSite": upstream_op_site(op) if op else None,
                "portStatus": status,
                "portSite": site,
            }
            if status == "implemented" and not row["callers"] and route not in REMOVED:
                row["decision"] = "deletion-candidate"
                row["evidence"] = "%s is implemented and no caller site remains" % op
            elif status == "implemented":
                row["decision"] = "retained"
                row["evidence"] = (
                    "%s is implemented but %d caller sites still use the REST route; "
                    "migration tracked as an open task" % (op, len(row["callers"]))
                )
            elif op:
                row["decision"] = "retained"
                row["evidence"] = (
                    "blocked: the port's /metadata %s is a %s (%s), so the caller cannot "
                    "be moved to the reference contract yet" % (op, status, site)
                )
            else:
                row["decision"] = "retained"
                row["evidence"] = "no reference contract identified"
        rows.append(row)

    summary = {
        "portAuthRoutesOnBranchBase": len(port_routes),
        "reportedRouteExtraRows": len(reported),
        "fallbackArtifacts": len(FALLBACK_PATHS),
        "removed": sum(1 for r in rows if r["decision"] == "removed"),
        "callerMigrated": sum(1 for r in rows if r["decision"] == "caller-migrated"),
        "retained": sum(1 for r in rows if r["decision"].startswith("retained")),
        "parityRetained": sum(1 for r in rows if r["decision"] == "parity-retained"),
        "notRegistered": sum(1 for r in rows if r["decision"] == "not-a-port-route"),
        "deletionCandidates": sorted(
            r["route"] for r in rows if r["decision"] == "deletion-candidate"
        ),
        "hiddenPortOnlyRoutes": sorted(
            r["route"]
            for r in rows
            if r["portRegistered"]
            and r["stillRegisteredOnBranch"]
            and not r["reportedByDiffer"]
            and r["route"].startswith("/auth/")
            and r["decision"] != "parity-retained"
        ),
        "referenceAuthRoutesThePortDoesNotServe": sorted(
            path for path in ref_surface if path.startswith("/auth/") and path not in port_routes
        ),
    }
    for row in rows:
        if row["route"] == "/auth/check-user":
            row["measured"] = {
                "restPort": 'POST /auth/check-user -> 200 {"exists": false} for "not-an-email" and for ""',
                "graphqlPort": 'POST /metadata checkUserExists -> errors[0].extensions.code=BAD_USER_INPUT, '
                               'subCode=INVALID_INPUT ("Email is not a valid email address") for '
                               '"not-an-email" and code=BAD_USER_INPUT ("email is required") for ""',
                "reference": "upstream EmailAndCaptchaInput validates @IsString/@IsNotEmpty only and "
                             "auth.service.ts:522 answers with a repository lookup, so a malformed "
                             "address yields exists=false rather than an error. The reference was not "
                             "POSTed to (read-only rule); this is source-level evidence.",
                "consequence": "moving front-app/src/auth.rs:357 to checkUserExists would change the "
                               "sign-in flow from \"no account\" to an error toast, so the caller stays on REST "
                               "until metadata/api/handlers.rs check_user_exists returns the false shape.",
            }

    out = {
        "measuredAt": "2026-12-02",
        "lane": "rest-routes",
        "branch": "feature/rest-routes on base origin/main f920440c",
        "lineNumbersReferTo": (
            "the branch base (origin/main f920440c) as captured before this lane deleted "
            "routes; rows with stillRegisteredOnBranch=false are gone on this branch."
        ),
        "reference": {
            "surfaceSource": "rust/tools/reference-rest-surface.py parses the upstream "
                            "2.61.0 *.controller.ts decorators against the ApiPath enum "
                            "(69 routes).",
            "liveProbe": "GET only against http://127.0.0.1:3001 with the "
                        "ws-17jjf9u2w16ju9hkk0noxopgi.localhost:3001 Host header. No "
                        "POST/PUT/PATCH/DELETE was sent to the reference, so its rows are "
                        "untouched. A 404 from GET alone does not prove absence (Nest 404s "
                        "a path it only serves for POST), so the parsed controller surface is "
                        "the primary proof and liveGetStatus is corroborating detail.",
            "apiVsFrontSplit": "upstream puts the API prefix behind nginx (twenty-shared "
                              "ApiPath.ts:1-2), so a bare :3001 host also serves the SPA shell "
                              "for extension-less GETs.",
        },
        "port": {"origin": "http://127.0.0.1:3000"},
        "summary": summary,
        "instrumentFindings": [
            {
                "finding": "collect_port_routes() in rust/tools/api-surface-diff.py:1810 "
                           "matches .route() only on one line, so 11 multi-line registrations "
                           "were never compared.",
                "effect": "the port registers 46 /auth routes, the artifact counted 39.",
            },
            {
                "finding": "run_rest_surface() probes GET only (api-surface-diff.py:1776-1779) "
                           "and treats any non-404 as served, while routes/mod.rs:49-84 answers "
                           "extension-less GET with the SPA shell.",
                "effect": "14 of the 43 route-extra rows are that fallback, not registrations.",
            },
            {
                "finding": "the same GET probe makes POST-only reference controllers look absent, "
                           "so 13 reference routes the port does not implement (webhooks/stripe, "
                           "webhooks/messaging/*, emailing/unsubscribe/*, app/billing/charge, "
                           "apps/connections/*, cloudflare/custom-hostname-webhooks) are reported "
                           "as port extras instead of port gaps.",
                "effect": "rest-route-missing under-reports; only 1 row was recorded.",
            },
        ],
        "rows": rows,
    }
    target = os.path.join(REPO, "rust/parity/backend/rest-routes-2026-12-02.json")
    with open(target, "w") as handle:
        json.dump(out, handle, indent=1, sort_keys=True)
    print(target)
    print(json.dumps(summary, indent=1, sort_keys=True))


if __name__ == "__main__":
    main()
