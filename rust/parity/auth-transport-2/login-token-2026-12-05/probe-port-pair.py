#!/usr/bin/env python3
"""Boot this lane's binary on :3000 against nudge_ui_parity and capture the /auth/login-token pair.

Mints its token on the metadata plane only (signIn -> getAuthTokensFromLoginToken), then asks the
REST route and the GraphQL root the same credential so the two answers are comparable on one boot.
Prints statuses, shapes, error codes and token lengths — never a token or password value.
"""
import base64
import json
import os
import signal
import subprocess
import sys
import time
import urllib.error
import urllib.request

PORT = int(os.environ.get("PORT", "3000"))
BOOT_ENV = {}
BIN = os.environ.get("BIN", "/Users/tonminh-mac/Documents/GitHub/nudge/.worktrees/auth-transport/rust/target/debug/nudge-server")
ORIGIN = "http://127.0.0.1:%d" % PORT
BASE = "http://127.0.0.1:%d" % PORT
CREDS = json.load(open("/tmp/nudge-parity-creds.json"))


def sh(cmd):
    return subprocess.run(cmd, shell=True, capture_output=True, text=True).stdout.strip()


def boot():
    global BOOT_ENV
    pg = sh(". %s/rust/tools/pg-shared.sh && nudge_pg_url nudge_ui_parity" % os.environ["WT"])
    redis = sh(". %s/rust/tools/pg-shared.sh && nudge_redis_url_live" % os.environ["WT"])
    secret_env = sh(". %s/rust/tools/pg-shared.sh && nudge_app_secret_env '%s'" % (os.environ["WT"], pg))
    if not secret_env:
        # core."signingKey" holds no row on a database nobody has booted since it was recreated, so
        # there is no fingerprint to match. auth/signing_keys.rs creates the current key on first use
        # from APP_SECRET, so adopt the secret the parity fixture was provisioned with and let the
        # boot write the row.
        secret_env = os.environ.get("APP_SECRET_FILE", "/tmp/nudge-server-ui-parity.env")
        if not os.path.exists(secret_env):
            print("APP_SECRET_MISMATCH - no env file signs nudge_ui_parity and no fallback at %s" % secret_env)
            sys.exit(3)
    app_secret = ""
    for line in open(secret_env):
        if line.startswith("APP_SECRET="):
            app_secret = line.split("=", 1)[1].strip().strip('"')
    env = dict(os.environ)
    BOOT_ENV = env
    env.update(
        PG_DATABASE_URL=pg,
        REDIS_URL=redis,
        APP_SECRET=app_secret,
        NODE_PORT=str(PORT),
        SERVER_URL=ORIGIN,
        FRONTEND_URL=ORIGIN,
        NUDGE_FRONTEND_DIST=os.environ["WT"] + "/rust/crates/front-app/dist",
        SKIP_MIGRATIONS="true",
        NODE_ENV="development",
    )
    log = open("/tmp/at-login-token-boot.log", "w")
    proc = subprocess.Popen([BIN], stdout=log, stderr=log, env=env, preexec_fn=os.setsid)
    for _ in range(24):
        try:
            urllib.request.urlopen(BASE + "/healthz", timeout=2)
            return proc, {"pg": pg, "redis": redis, "secret_env": secret_env}
        except Exception:  # noqa: BLE001
            time.sleep(2)
    proc.kill()
    print("BOOT_NOT_READY see /tmp/at-login-token-boot.log")
    sys.exit(3)


def gql(query, variables=None, token=None, host=None):
    payload = {"query": query}
    if variables:
        payload["variables"] = variables
    headers = {"content-type": "application/json"}
    if token:
        headers["authorization"] = "Bearer " + token
    if host:
        headers["host"] = host
    req = urllib.request.Request(BASE + "/metadata", data=json.dumps(payload).encode(), headers=headers, method="POST")
    try:
        with urllib.request.urlopen(req, timeout=40) as r:
            return r.status, json.loads(r.read().decode())
    except urllib.error.HTTPError as e:
        raw = e.read().decode()
        try:
            return e.code, json.loads(raw)
        except Exception:  # noqa: BLE001
            return e.code, raw[:200]


def rest(path, body, token=None, method="POST"):
    headers = {"content-type": "application/json"}
    if token:
        headers["authorization"] = "Bearer " + token
    req = urllib.request.Request(
        BASE + path,
        data=json.dumps(body).encode() if method == "POST" else None,
        headers=headers,
        method=method,
    )
    try:
        with urllib.request.urlopen(req, timeout=30) as r:
            raw = r.read().decode()
            try:
                return r.status, r.headers.get("content-type"), json.loads(raw)
            except Exception:  # noqa: BLE001
                return r.status, r.headers.get("content-type"), raw[:200]
    except urllib.error.HTTPError as e:
        raw = e.read().decode()
        try:
            return e.code, e.headers.get("content-type"), json.loads(raw)
        except Exception:  # noqa: BLE001
            return e.code, e.headers.get("content-type"), raw[:200]


def claims(tok):
    p = tok.split(".")[1]
    p += "=" * (-len(p) % 4)
    return json.loads(base64.urlsafe_b64decode(p))


def codes(body):
    if isinstance(body, dict) and body.get("errors"):
        return [e.get("extensions", {}).get("code") for e in body["errors"]], [
            e.get("extensions", {}).get("subCode") for e in body["errors"]
        ]
    return [], []


def sign_in_workspaces():
    st, body = gql(
        "mutation($email:String!,$password:String!){ signIn(email:$email,password:$password)"
        "{ availableWorkspaces{ availableWorkspacesForSignIn{ id displayName loginToken } } } }",
        {"email": CREDS["email"], "password": CREDS["password"]},
    )
    ws = []
    if isinstance(body, dict) and (body.get("data") or {}).get("signIn"):
        ws = body["data"]["signIn"].get("availableWorkspaces", {}).get("availableWorkspacesForSignIn", [])
    return st, ws, body


def seed():
    """A database nobody seeded since its recreate has no fixture user, so run the same fixture the
    ledger instrument uses against this boot before claiming anything about the pair."""
    env = dict(BOOT_ENV)
    env["NUDGE_PORT_ORIGIN"] = "http://localhost:%d" % PORT
    res = subprocess.run(
        [sys.executable, os.environ["WT"] + "/rust/tools/seed-parity-fixture.py", "nudge_ui_parity"],
        capture_output=True,
        text=True,
        env=env,
    )
    tail = (res.stdout or "") + (res.stderr or "")
    print("SEED rc=%s %s" % (res.returncode, tail.strip().splitlines()[-1:]))
    return res.returncode


def mint_via_tool(origin):
    """Mint through the origin semantics the repo already owns: rust/tools/mint-port-token.py performs
    the same signIn -> getAuthTokensFromLoginToken exchange the rest of the parity suite uses, so an
    origin problem is the server's answer, not a hand-rolled curl of mine. Writes a 0600 token file."""
    out = "/tmp/at-pair-mint.json"
    res = subprocess.run(
        [sys.executable, os.environ["WT"] + "/rust/tools/mint-port-token.py", origin, out],
        capture_output=True,
        text=True,
    )
    tok = ""
    try:
        tok = json.load(open(out)).get("token", "")
    except Exception:  # noqa: BLE001
        pass
    note = ((res.stdout or "") + (res.stderr or "")).strip().splitlines()[-1:]
    return res.returncode, tok, note


def main():
    proc, info = boot()
    print("BOOT=ok pg=%s secret_env=%s" % (info["pg"].rsplit("/", 1)[-1], info["secret_env"]))
    try:
        st, ws, body = sign_in_workspaces()
        print("REF-MINT signIn http=%s workspaces=%d" % (st, len(ws)))
        if not ws:
            print("signIn refused: %s" % str(body)[:180])
            if seed() != 0:
                return
            st, ws, body = sign_in_workspaces()
            print("REF-MINT signIn (after seed) http=%s workspaces=%d" % (st, len(ws)))
        if not ws:
            print("MINT_FAILED body=%s" % str(body)[:220])
            return
        rc_m, acc, note = mint_via_tool(ORIGIN)
        print("REF-MINT tools/mint-port-token.py origin=%s rc=%s %s" % (ORIGIN, rc_m, note))
        if not acc:
            st2, tok_body = gql(
                "mutation($loginToken:String!,$origin:String!){ getAuthTokensFromLoginToken(loginToken:$loginToken,origin:$origin)"
                "{ tokens{ accessOrWorkspaceAgnosticToken{ token } refreshToken{ token } } } }",
                {"loginToken": ws[0]["loginToken"], "origin": ORIGIN},
            )
            acc = ((tok_body.get("data") or {}).get("getAuthTokensFromLoginToken") or {}).get("tokens", {}).get(
                "accessOrWorkspaceAgnosticToken", {}
            ).get("token", "") if isinstance(tok_body, dict) else ""
            print("REF-MINT direct getAuthTokensFromLoginToken http=%s" % st2)
        print("PORT_TOKEN_len=%d type=%s workspaceId_claim=%s"
              % (len(acc), claims(acc).get("type") if acc.count(".") == 2 else "-",
                 "workspaceId" in claims(acc) if acc.count(".") == 2 else "-"))
        if not acc:
            print("NO_ACCESS_TOKEN")
            return
        workspace_id = claims(acc)["workspaceId"]
        # handlers.rs:workspace_labels_from_origin reads a workspace only from a first host label that
        # starts with "ws-", so the root's origin argument has to carry the workspace's own subdomain.
        sql = "select subdomain from core.workspace where id::text = '%s';" % workspace_id
        lookup = subprocess.run(
            ["bash", "-c", '. "$WT/rust/tools/pg-shared.sh" && psql "$1" -tAc "$2" | tr -d "[:space:]"',
             "bash", info["pg"], sql],
            capture_output=True,
            text=True,
            env={**os.environ, "WT": os.environ["WT"]},
        )
        subdomain = (lookup.stdout or "").strip() or os.environ.get("WS_SUBDOMAIN", "")
        ws_origin = "http://%s.localhost:%d" % (subdomain, PORT)
        # The socket stays on 127.0.0.1; only the Host label carries the workspace, which is the
        # convention rust/parity/skill/mint-ref-token.py::metadata_url uses against the reference.
        ws_host = "%s.localhost:%d" % (subdomain, PORT)
        print("PORT workspace %s subdomain=%s origin_for_root=%s lookup_err=%s"
              % (workspace_id, subdomain, ws_origin, (lookup.stderr or "").strip()[:60]))
        if not subdomain.startswith("ws-"):
            print("NO_WS_SUBDOMAIN - the carrier leg would only measure workspace resolution, not the root")
            return

        # the pair under test: same credential, both surfaces
        st_r, ct_r, body_r = rest("/auth/login-token", {"email": CREDS["email"], "password": CREDS["password"], "workspaceId": workspace_id}, acc)
        keys_r = sorted(body_r.keys()) if isinstance(body_r, dict) else str(body_r)[:100]
        print("PORT POST /auth/login-token (parity token) -> http=%s ct=%s keys=%s" % (st_r, ct_r, keys_r))

        LT = ("mutation($email:String!,$password:String!,$origin:String!){ getLoginTokenFromCredentials"
              "(email:$email,password:$password,origin:$origin){ loginToken{ token expiresAt } } }")
        st_g, body_g = gql(LT, {"email": CREDS["email"], "password": CREDS["password"], "origin": ws_origin}, acc)
        node = (body_g.get("data") or {}).get("getLoginTokenFromCredentials") if isinstance(body_g, dict) else None
        shape = sorted(node.get("loginToken", {}).keys()) if isinstance(node, dict) else None
        print("PORT { getLoginTokenFromCredentials } -> http=%s keys=%s loginToken=%s"
              % (st_g, sorted(node.keys()) if isinstance(node, dict) else codes(body_g)[0], shape))
        loop_s, loop_b = gql(LT, {"email": CREDS["email"], "password": CREDS["password"], "origin": ORIGIN}, acc)
        print("PORT { getLoginTokenFromCredentials } with the loopback origin -> http=%s code=%s sub=%s"
              % (loop_s, codes(loop_b)[0], codes(loop_b)[1]))

        # the carrier's token has to complete the flow, otherwise the route was not replaced, only moved
        root_lt = (node or {}).get("loginToken", {}).get("token", "") if isinstance(node, dict) else ""
        st_use, use_body = gql(
            "mutation($loginToken:String!,$origin:String!){ getAuthTokensFromLoginToken(loginToken:$loginToken,origin:$origin)"
            "{ tokens{ accessOrWorkspaceAgnosticToken{ token } } } }",
            {"loginToken": root_lt, "origin": ws_origin},
        )
        used = ((use_body.get("data") or {}).get("getAuthTokensFromLoginToken") or {}).get("tokens", {}) if isinstance(use_body, dict) else {}
        print("PORT root-issued loginToken consumed by getAuthTokensFromLoginToken -> http=%s got_token=%s len=%d"
              % (st_use, bool(used.get("accessOrWorkspaceAgnosticToken", {}).get("token")),
                 len(used.get("accessOrWorkspaceAgnosticToken", {}).get("token", ""))))

        st_r2, ct_r2, body_r2 = rest("/auth/login-token", {"email": CREDS["email"], "password": "wrong-by-construction", "workspaceId": workspace_id}, acc)
        st_g2, body_g2 = gql(LT, {"email": CREDS["email"], "password": "wrong-by-construction", "origin": ws_origin}, acc)
        print("PAIR wrong-password: REST http=%s body=%s | GRAPHQL http=%s code=%s sub=%s msg=%s"
              % (st_r2, str(body_r2)[:70].replace("\n", " "),
                 st_g2, codes(body_g2)[0], codes(body_g2)[1],
                 (body_g2.get("errors") or [{}])[0].get("message", "-")[:40] if isinstance(body_g2, dict) else "-"))

        loop_u, body_loop_u = gql(LT, {"email": "nobody-not-seeded@nudge.test", "password": "wrong-by-construction", "origin": ORIGIN})
        print("PAIR unknown-email + loopback origin: GRAPHQL http=%s code=%s sub=%s msg=%s"
              % (loop_u, codes(body_loop_u)[0], codes(body_loop_u)[1],
                 (body_loop_u.get("errors") or [{}])[0].get("message", "-")[:40] if isinstance(body_loop_u, dict) else "-"))

        bad_u, body_bad_u = gql(LT, {"email": "nobody-not-seeded@nudge.test", "password": "wrong-by-construction", "origin": "not a url"})
        print("PAIR unknown-email + unparseable origin: GRAPHQL http=%s code=%s sub=%s msg=%s"
              % (bad_u, codes(body_bad_u)[0], codes(body_bad_u)[1],
                 (body_bad_u.get("errors") or [{}])[0].get("message", "-")[:40] if isinstance(body_bad_u, dict) else "-"))

        empty_u, body_empty_u = gql(LT, {"email": "nobody-not-seeded@nudge.test", "password": "wrong-by-construction", "origin": ""})
        print("PAIR unknown-email + empty origin: GRAPHQL http=%s code=%s sub=%s msg=%s"
              % (empty_u, codes(body_empty_u)[0], codes(body_empty_u)[1],
                 (body_empty_u.get("errors") or [{}])[0].get("message", "-")[:40] if isinstance(body_empty_u, dict) else "-"))

        st_g4, body_g4 = gql(LT, {"email": "nobody-not-seeded@nudge.test", "password": "wrong-by-construction", "origin": ws_origin})
        print("PAIR unknown-email (anonymous root): GRAPHQL http=%s code=%s sub=%s msg=%s"
              % (st_g4, codes(body_g4)[0], codes(body_g4)[1],
                 (body_g4.get("errors") or [{}])[0].get("message", "-")[:40] if isinstance(body_g4, dict) else "-"))

        st_r3, ct_r3, body_r3 = rest("/auth/login-token", {"email": CREDS["email"], "password": CREDS["password"], "workspaceId": workspace_id})
        st_g3, body_g3 = gql(LT, {"email": CREDS["email"], "password": CREDS["password"], "origin": ws_origin})
        print("PAIR anonymous: REST http=%s ct=%s | GRAPHQL http=%s code=%s"
              % (st_r3, ct_r3, st_g3, codes(body_g3)[0]))
        print("CONTROL registered-guard GET /auth/roles -> http=%s" % rest("/auth/roles", None, acc, "GET")[0])
    finally:
        os.killpg(os.getpgid(proc.pid), signal.SIGTERM)
        time.sleep(2)
        print("BOOT_STOPPED=1")


if __name__ == "__main__":
    main()
