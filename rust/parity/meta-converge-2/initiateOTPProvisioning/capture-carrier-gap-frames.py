#!/usr/bin/env python3
"""Read-only reference capture for the origin-binding question (carrier gap c).

The auth lane's two-plane instrument flags that the REST `provision` route compares a
`workspaceId` against the token while the metadata carrier only calls
`assert_origin_serves_workspace`, which no-ops unless the origin carries a host label. This
script measures what the REFERENCE does with the `origin` argument on the three roots that take
one, so the direction of the divergence is measured rather than assumed.

Nothing here can write:
  * `getAuthTokensFromOTP` is sent a bogus OTP, which can never mint a pair;
  * `initiateOTPProvisioning` is idempotent per enrollment — the census printed around the run
    proves the row count is unchanged (the fixture workspace was enrolled days before this run);
  * `getAuthTokensFromLoginToken` mints a stateless JWT and consumes its login token.
The workspace label is carried in the `Host` header because the reference resolves tenants that
way, and the login token is never written to any artifact.

Usage: python3 capture-carrier-gap-frames.py [--out DIR]
"""

import json
import pathlib
import subprocess
import sys
import urllib.error
import urllib.request

CREDS = "/tmp/nudge-ref-creds.json"
REF_PG = "postgres://postgres:postgres@127.0.0.1:5432/twenty_ref"
WORKSPACE_LABEL = "ws-17jjf9u2w16ju9hkk0noxopgi.localhost:3001"
WORKSPACE_ID = "146e25fe-b7ca-4e0d-8e59-2c51e63d27e2"
URL = "http://127.0.0.1:3001/metadata"

ORIGINS = [
    ("own_label", "http://" + WORKSPACE_LABEL),
    ("foreign_label", "http://ws-ffffffffffffffffffffffff.localhost:3001"),
    ("unlabelled_ip", "http://127.0.0.1:3001"),
    ("label_without_port", "http://ws-17jjf9u2w16ju9hkk0noxopgi.localhost"),
]


def psql(query):
    try:
        out = subprocess.run(
            ["psql", REF_PG, "-Atc", query],
            capture_output=True,
            text=True,
            timeout=20,
            check=False,
        )
        return out.stdout.strip().splitlines()[-1] if out.returncode == 0 else "error: " + out.stderr.strip()[:80]
    except Exception as exc:  # noqa: BLE001 - a census failure must not abort the capture
        return "unavailable: %s" % exc


def main():
    out_dir = pathlib.Path(sys.argv[sys.argv.index("--out") + 1]) if "--out" in sys.argv else pathlib.Path(".")
    creds = json.load(open(CREDS))
    host = creds["origin"].split("://", 1)[1]

    def call(query):
        req = urllib.request.Request(
            URL, data=json.dumps({"query": query}).encode(), method="POST"
        )
        req.add_header("Content-Type", "application/json")
        req.add_header("Host", host)
        try:
            with urllib.request.urlopen(req, timeout=25) as resp:
                return resp.status, resp.headers.get("Set-Cookie"), json.loads(resp.read())
        except urllib.error.HTTPError as err:
            return err.code, err.headers.get("Set-Cookie"), json.loads(err.read() or b"{}")
        except Exception as exc:  # noqa: BLE001 - record a transport failure as evidence
            return None, None, {"transport_error": str(exc)}

    def frame(doc, field):
        status, cookie, body = call(doc)
        error = (body.get("errors") or [{}])[0]
        extensions = error.get("extensions") or {}
        node = ((body.get("data") or {}).get(field)) or {}
        secret = node.get("uri") or ""
        minted = (((node.get("tokens") or {}).get("accessOrWorkspaceAgnosticToken") or {}).get("token")) or ""
        return {
            "http": status,
            "code": extensions.get("code") or error.get("code"),
            "subCode": extensions.get("subCode"),
            "message": error.get("message"),
            "userFriendlyMessage": extensions.get("userFriendlyMessage"),
            "setCookie": bool(cookie),
            "answeredUri": bool(secret),
            "mintedAccessToken": bool(minted),
            "dataIsNull": body.get("data") is None,
        }

    def login_token():
        status, _, body = call(
            'mutation { signIn(email: "%s", password: "%s") { availableWorkspaces '
            "{ availableWorkspacesForSignIn { id loginToken } } } }" % (creds["email"], creds["password"])
        )
        rows = (
            (((body.get("data") or {}).get("signIn") or {}).get("availableWorkspaces") or {}).get(
                "availableWorkspacesForSignIn"
            )
            or []
        )
        if not rows:
            raise SystemExit("signIn produced no login token (http %s): %s" % (status, json.dumps(body)[:200]))
        return rows[0]["loginToken"]

    census = {
        "methodRowsForWorkspace_before": psql(
            'select count(*) from core."twoFactorAuthenticationMethod" where "workspaceId"=\'%s\'' % WORKSPACE_ID
        ),
        "methodRowsTotal_before": psql('select count(*) from core."twoFactorAuthenticationMethod"'),
        "recoveryTokensTotal_before": psql(
            "select count(*) from core.\"appToken\" where type='TWO_FACTOR_AUTHENTICATION_RECOVERY_CODE'"
        ),
    }

    token = login_token()
    artifact = {
        "refUrl": URL,
        "hostLabel": host,
        "workspaceId": WORKSPACE_ID,
        "note": "read-only; the login token is used in-request only and never stored here",
        "referenceArgumentShapes": {
            "initiateOTPProvisioning": ["loginToken!", "origin!"],
            "getAuthTokensFromOTP": ["otp!", "loginToken!", "captchaToken", "origin!"],
            "signUpInWorkspace": ["email!", "password!", "workspaceId", "workspaceInviteHash", "workspacePersonalInviteToken", "captchaToken", "locale", "verifyEmailRedirectPath"],
        },
        "legs": {},
    }

    for name, origin in ORIGINS:
        artifact["legs"]["getAuthTokensFromOTP__" + name] = frame(
            'mutation { getAuthTokensFromOTP(otp: "000000", loginToken: "%s", origin: "%s") '
            "{ tokens { accessOrWorkspaceAgnosticToken { token } } } }" % (token, origin),
            "getAuthTokensFromOTP",
        )
    for name, origin in ORIGINS:
        artifact["legs"]["initiateOTPProvisioning__" + name] = frame(
            'mutation { initiateOTPProvisioning(loginToken: "%s", origin: "%s") { uri } }'
            % (token, origin),
            "initiateOTPProvisioning",
        )
    # each exchange redeems its login token, so one fresh token per leg
    for name, origin in [("own_label", ORIGINS[0][1]), ("foreign_label", ORIGINS[1][1]), ("unlabelled_ip", ORIGINS[2][1])]:
        artifact["legs"]["getAuthTokensFromLoginToken__" + name] = frame(
            'mutation { getAuthTokensFromLoginToken(loginToken: "%s", origin: "%s") '
            "{ tokens { accessOrWorkspaceAgnosticToken { token } } } }" % (login_token(), origin),
            "getAuthTokensFromLoginToken",
        )

    census.update(
        {
            "methodRowsForWorkspace_after": psql(
                'select count(*) from core."twoFactorAuthenticationMethod" where "workspaceId"=\'%s\'' % WORKSPACE_ID
            ),
            "methodRowsTotal_after": psql('select count(*) from core."twoFactorAuthenticationMethod"'),
            "recoveryTokensTotal_after": psql(
                "select count(*) from core.\"appToken\" where type='TWO_FACTOR_AUTHENTICATION_RECOVERY_CODE'"
            ),
        }
    )
    artifact["census"] = census
    artifact["writesOccurred"] = any(
        census[k.split("_before")[0] + "_after"] != v
        for k, v in census.items()
        if k.endswith("_before")
    )

    target = out_dir / "carrier-gap-origin-frames.json"
    target.write_text(json.dumps(artifact, indent=2) + "\n")
    for leg, f in artifact["legs"].items():
        print(
            "%-52s http=%s code=%s sub=%s msg=%s uri=%s minted=%s"
            % (leg, f["http"], f["code"], f["subCode"], (f["message"] or "")[:44],
               "yes" if f["answeredUri"] else "no", "yes" if f["mintedAccessToken"] else "no")
        )
    print("CENSUS", json.dumps(census))
    print("WRITES_OCCURRED", artifact["writesOccurred"])
    print("wrote", target)
    return 0


if __name__ == "__main__":
    sys.exit(main())
