#!/usr/bin/env python3
"""Boot this lane's binary and decide whether /auth/roles is a redundant REST surface.

Two questions, both measured on one boot:
  1. shape — REST GET /auth/roles answers {"roles":[{id,label}]}; the reference's root answers
     [Role!]! with 27 fields. Does the port's metadata getRoles carry everything a caller needs?
  2. the only thing the REST path uniquely proves today — the API-key guard. /auth/roles is the
     harness's probe for "revoked key -> 403 This API Key is revoked" and "expired key -> 403".
     If the metadata plane answers the same guard, the REST route can go without weakening a leg.

Mints its ACCESS token on the metadata plane (signIn -> getAuthTokensFromLoginToken), creates the
API key on the REST surface that is still registered, and prints no secret value.
"""
import json
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.dirname(os.path.abspath(__file__))) + "/login-token-2026-12-05")
import importlib

lt = importlib.import_module("probe-port-pair")

ROLE_SEL = "id label description icon isEditable canBeAssignedToUsers canAccessAllTools canUpdateAllSettings"


def main():
    proc, info = lt.boot()
    print("BOOT=ok pg=%s secret_env=%s" % (info["pg"].rsplit("/", 1)[-1], info["secret_env"]))
    try:
        st, ws, body = lt.sign_in_workspaces()
        if not ws:
            print("signIn refused: %s" % str(body)[:160])
            if lt.seed() != 0:
                return
            st, ws, body = lt.sign_in_workspaces()
        if not ws:
            print("MINT_FAILED body=%s" % str(body)[:200])
            return
        st2, tok_body = lt.gql(
            "mutation($loginToken:String!,$origin:String!){ getAuthTokensFromLoginToken(loginToken:$loginToken,origin:$origin)"
            "{ tokens{ accessOrWorkspaceAgnosticToken{ token } } } }",
            {"loginToken": ws[0]["loginToken"], "origin": lt.ORIGIN},
        )
        acc = ((tok_body.get("data") or {}).get("getAuthTokensFromLoginToken") or {}).get("tokens", {}) \
            .get("accessOrWorkspaceAgnosticToken", {}).get("token", "")
        print("MINT getAuthTokensFromLoginToken http=%s ACCESS_len=%d" % (st2, len(acc)))
        if not acc:
            print("NO_ACCESS_TOKEN %s" % str(tok_body)[:180])
            return

        st_r, ct_r, body_r = lt.rest("/auth/roles", None, acc, "GET")
        print("PORT GET /auth/roles -> http=%s ct=%s body=%s" % (st_r, ct_r, str(body_r)[:220]))

        st_g, body_g = lt.gql("{ getRoles { %s } }" % ROLE_SEL, None, acc)
        rows = (body_g.get("data") or {}).get("getRoles") if isinstance(body_g, dict) else None
        print("PORT { getRoles { 8 scalars } } -> http=%s rows=%s first=%s" % (
            st_g, len(rows) if isinstance(rows, list) else lt.codes(body_g)[0],
            json.dumps(rows[0])[:220] if isinstance(rows, list) and rows else "-"))
        st_g2, body_g2 = lt.gql("{ getRoles { id label } }", None, acc)
        rows2 = (body_g2.get("data") or {}).get("getRoles") if isinstance(body_g2, dict) else None
        print("PORT { getRoles { id label } } -> http=%s rows=%s" % (
            st_g2, json.dumps(rows2)[:160] if isinstance(rows2, list) else lt.codes(body_g2)[0]))

        st_a, body_a = lt.gql("{ getRoles { id label } }", None, None)
        print("PORT anonymous { getRoles } -> http=%s code=%s sub=%s" % (st_a, lt.codes(body_a)[0], lt.codes(body_a)[1]))

        # --- the api-key guard, currently only provable through /auth/roles ---
        admin_id = None
        if isinstance(rows, list):
            admin_id = next((r.get("id") for r in rows if r.get("label") == "Admin"), None)
        created, api_key_id, key_tok = None, None, None
        if admin_id:
            created, _ct, cbody = lt.rest("/auth/api-keys", {
                "name": "roles-parity-probe", "expiresAt": "2099-01-01T00:00:00Z", "roleId": admin_id}, acc)
            api_key_id = ((cbody or {}).get("apiKey") or {}).get("id") if isinstance(cbody, dict) else None
            print("PORT POST /auth/api-keys -> http=%s key_id_present=%s" % (created, bool(api_key_id)))
            if api_key_id:
                mt, _mtc, mbody = lt.rest("/auth/api-keys/token", {"apiKeyId": api_key_id}, acc)
                key_tok = (mbody or {}).get("token") if isinstance(mbody, dict) else None
                print("PORT POST /auth/api-keys/token -> http=%s token_len=%d" % (mt, len(key_tok or "")))
        if key_tok:
            gr, gct, gb = lt.rest("/auth/roles", None, key_tok, "GET")
            print("KEY REST /auth/roles (valid key) -> http=%s body=%s" % (gr, str(gb)[:120]))
            gg, gbody = lt.gql("{ getRoles { id label } }", None, key_tok)
            print("KEY { getRoles } (valid key) -> http=%s rows=%s code=%s" % (
                gg, len(gbody.get("data", {}).get("getRoles") or []) if isinstance(gbody, dict) and gbody.get("data") else "-",
                lt.codes(gbody)[0]))
            cu, cub = lt.gql("{ currentUser { id } }", None, key_tok)
            print("KEY { currentUser } (valid key) -> http=%s code=%s" % (cu, lt.codes(cub)[0]))
            rv, _rct, _rb = lt.rest("/auth/api-keys/revoke", {"id": api_key_id}, acc)
            print("PORT POST /auth/api-keys/revoke -> http=%s" % rv)
            gr2, _c2, gb2 = lt.rest("/auth/roles", None, key_tok, "GET")
            print("KEY REST /auth/roles (revoked) -> http=%s msg=%s" % (
                gr2, str(gb2).replace("\n", " ")[:130]))
            gg2, gbody2 = lt.gql("{ getRoles { id label } }", None, key_tok)
            print("KEY { getRoles } (revoked) -> http=%s code=%s sub=%s msg=%s" % (
                gg2, lt.codes(gbody2)[0], lt.codes(gbody2)[1],
                (gbody2.get("errors") or [{}])[0].get("message", "-")[:60] if isinstance(gbody2, dict) else "-"))
            gg3, gbody3 = lt.gql("{ currentWorkspace { id } }", None, key_tok)
            print("KEY { currentWorkspace } (revoked) -> http=%s code=%s msg=%s" % (
                gg3, lt.codes(gbody3)[0],
                (gbody3.get("errors") or [{}])[0].get("message", "-")[:60] if isinstance(gbody3, dict) else "-"))
        else:
            print("NO_API_KEY — the guard legs could not be exercised on this boot")
    finally:
        import signal as _signal
        import time as _time
        os.killpg(os.getpgid(proc.pid), _signal.SIGTERM)
        _time.sleep(2)
        print("BOOT_STOPPED=1")


if __name__ == "__main__":
    main()
