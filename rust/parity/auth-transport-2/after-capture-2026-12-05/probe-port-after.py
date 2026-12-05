#!/usr/bin/env python3
"""AFTER capture for the four rows this branch drops.

Same boot as the login-token pair. The claim being measured is narrow: the
dropped path must answer 404 with no handler behind it (not a 200 SPA shell),
the surviving neighbours must still answer, and each capability must still be
reachable on the metadata plane the way the reference reaches it.
"""
import json
import os
import signal
import sys
import time
import urllib.request

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)) + "/../login-token-2026-12-05")
import importlib.util  # noqa: E402

spec = importlib.util.spec_from_file_location(
    "lt", os.path.dirname(os.path.abspath(__file__)) + "/../login-token-2026-12-05/probe-port-pair.py")
lt = importlib.util.module_from_spec(spec)
spec.loader.exec_module(lt)

DROPPED = [
    ("/auth/roles", None, "GET"),
    ("/auth/me", None, "GET"),
    ("/auth/login-token", {"email": "x@nudge.test", "password": "x", "workspaceId":
                           "00000000-0000-4000-8000-000000000000"}, "POST"),
    ("/auth/workspace-invitations/resend", {"appTokenId": "dead-token-value"}, "POST"),
]
SURVIVING = [
    ("/auth/sign-out", {}, "POST"),
    ("/auth/api-keys", {}, "POST"),
    ("/auth/workspace-invitations/delete", {}, "POST"),
    ("/auth/otp/backup-codes/status", None, "GET"),
    ("/auth/apps/client-metadata.json", None, "GET"),
]

ROLES = "query { getRoles { id label } }"
RESEND = ('mutation($t:String!){ resendWorkspaceInvitation(appTokenId:$t){ success errors '
          'result{ id email } } }')


def main():
    proc, info = lt.boot()
    print("BOOT=ok bin=%s pg=%s" % (os.environ.get("BIN", "default"), info["pg"].rsplit("/", 1)[-1]))
    try:
        st, ws, body = lt.sign_in_workspaces()
        if not ws:
            print("MINT_FAILED signIn http=%s %s" % (st, str(body)[:180]))
            return
        st2, tok = lt.gql(
            "mutation($loginToken:String!,$origin:String!){ getAuthTokensFromLoginToken(loginToken:$loginToken,origin:$origin)"
            "{ tokens{ accessOrWorkspaceAgnosticToken{ token } } } }",
            {"loginToken": ws[0]["loginToken"], "origin": lt.ORIGIN})
        acc = (((tok.get("data") or {}).get("getAuthTokensFromLoginToken") or {}).get("tokens") or {}) \
            .get("accessOrWorkspaceAgnosticToken", {}).get("token", "")
        print("MINT http=%s token_len=%d" % (st2, len(acc)))
        if not acc:
            print("NO_ACCESS_TOKEN")
            return

        print("\n=== dropped paths (expect 404, json/plain — never a 200 shell) ===")
        for path, payload, method in DROPPED:
            code, ctype, rbody = lt.rest(path, payload, acc, method)
            snippet = (json.dumps(rbody) if isinstance(rbody, dict) else str(rbody))[:90].replace("\n", " ")
            print("%-4s %-40s ct=%-30s body=%s" % (code, path, str(ctype)[:30], snippet))

        print("\n=== surviving neighbours (expect a handler answer, not 404) ===")
        for path, payload, method in SURVIVING:
            code, ctype, rbody = lt.rest(path, payload, acc, method)
            snippet = (json.dumps(rbody) if isinstance(rbody, dict) else str(rbody))[:80].replace("\n", " ")
            print("%-4s %-40s body=%s" % (code, path, snippet))

        print("\n=== carriers for the dropped capabilities ===")
        st_g, body_g = lt.gql(ROLES, None, acc)
        node = (body_g.get("data") or {}).get("getRoles") if isinstance(body_g, dict) else None
        print("PORT { getRoles { id label } } http=%s rows=%s codes=%s"
              % (st_g, len(node) if isinstance(node, list) else "-", lt.codes(body_g)[0]))

        st_r, body_r = lt.gql(RESEND, {"t": "dead-token-value"}, acc)
        print("PORT resendWorkspaceInvitation(dead) http=%s codes=%s sub=%s msg=%s"
              % (st_r, lt.codes(body_r)[0], lt.codes(body_r)[1],
                 (body_r.get("errors") or [{}])[0].get("message", "-")[:70]
                 if isinstance(body_r, dict) else "-"))

        st_u, body_u = lt.gql(ROLES, None, acc[:-6] + "aaaaaa")
        print("CONTROL { getRoles } with a corrupted token http=%s codes=%s" % (st_u, lt.codes(body_u)[0]))

        st_a, body_a = lt.gql(ROLES)
        print("CONTROL { getRoles } anonymous http=%s codes=%s" % (st_a, lt.codes(body_a)[0]))
    finally:
        os.killpg(os.getpgid(proc.pid), signal.SIGTERM)
        time.sleep(2)
        print("BOOT_STOPPED=1")


if __name__ == "__main__":
    main()
