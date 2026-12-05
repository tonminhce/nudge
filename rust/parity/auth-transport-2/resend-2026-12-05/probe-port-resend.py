#!/usr/bin/env python3
"""Pair the REST /auth/workspace-invitations/resend route against the metadata resendWorkspaceInvitation root.

Both legs run on one boot with one token so the answers are comparable. The credential is a dead
uuid (no app_token row can match it) and a non-uuid string, so neither leg can mutate anything:
the invitation cannot be found, therefore no email is queued and no row changes.
"""
import json
import os
import sys
import uuid

sys.path.insert(0, os.path.dirname(os.path.dirname(os.path.abspath(__file__))) + "/login-token-2026-12-05")
import importlib

lt = importlib.import_module("probe-port-pair")

ROOT = ("mutation($id:String!){ resendWorkspaceInvitation(appTokenId:$id)"
        "{ success errors result{ id email roleId expiresAt } } }")


def show(tag, st, body):
    if isinstance(body, dict) and body.get("errors"):
        e = body["errors"][0]
        ext = e.get("extensions", {})
        print("%s http=%s code=%s sub=%s msg=%s" % (tag, st, ext.get("code"), ext.get("subCode"),
                                                    e.get("message", "-")[:80]))
    else:
        print("%s http=%s data=%s" % (tag, st, json.dumps(body)[:200] if isinstance(body, dict) else str(body)[:200]))


def main():
    proc, info = lt.boot()
    print("BOOT=ok pg=%s" % info["pg"].rsplit("/", 1)[-1])
    try:
        st, ws, body = lt.sign_in_workspaces()
        if not ws:
            lt.seed()
            st, ws, body = lt.sign_in_workspaces()
        if not ws:
            print("MINT_FAILED %s" % str(body)[:160])
            return
        st2, tb = lt.gql(
            "mutation($loginToken:String!,$origin:String!){ getAuthTokensFromLoginToken(loginToken:$loginToken,origin:$origin)"
            "{ tokens{ accessOrWorkspaceAgnosticToken{ token } } } }",
            {"loginToken": ws[0]["loginToken"], "origin": lt.ORIGIN})
        acc = ((tb.get("data") or {}).get("getAuthTokensFromLoginToken") or {}).get("tokens", {}) \
            .get("accessOrWorkspaceAgnosticToken", {}).get("token", "")
        print("MINT ACCESS http=%s len=%d" % (st2, len(acc)))
        if not acc:
            return
        dead = str(uuid.uuid4())
        for label, arg in (("dead-uuid", dead), ("non-uuid", "not-a-uuid")):
            s1, ct1, b1 = lt.rest("/auth/workspace-invitations/resend", {"appTokenId": arg}, acc)
            print("REST %s -> http=%s ct=%s body=%s" % (label, s1, ct1, str(b1).replace("\n", " ")[:150]))
            s2, b2 = lt.gql(ROOT, {"id": arg}, acc)
            show("GRAPHQL %s ->" % label, s2, b2)
        s3, b3 = lt.gql(ROOT, {"id": dead}, None)
        show("GRAPHQL anonymous ->", s3, b3)
        s4, _c4, b4 = lt.rest("/auth/workspace-invitations/resend", {"appTokenId": dead}, None)
        print("REST anonymous -> http=%s body=%s" % (s4, str(b4)[:120]))
        print("CONTROL GET /auth/roles -> http=%s" % lt.rest("/auth/roles", None, acc, "GET")[0])
    finally:
        import signal as _s
        import time as _t
        os.killpg(os.getpgid(proc.pid), _s.SIGTERM)
        _t.sleep(2)
        print("BOOT_STOPPED=1")


if __name__ == "__main__":
    main()
