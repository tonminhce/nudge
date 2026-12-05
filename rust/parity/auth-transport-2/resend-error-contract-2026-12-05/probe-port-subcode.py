#!/usr/bin/env python3
"""Port legs for the resendWorkspaceInvitation error contract.

The reference refuses a dead appTokenId with INTERNAL_SERVER_ERROR / "Invalid appToken" and NO
extensions.subCode (30 calls, ref-determinism-2026-12-05.txt and ref-distribution-2026-12-05.txt). The
row that separates the two planes is the subCode slot, and the only earlier port capture used a
non-uuid value that short-circuits before the invitation lookup — so it cannot answer that question.

This boots the lane binary and reads extensions in full for the same literals the reference was given.
Every id names no invitation, so nothing is written; the workspace invitation count is read before and
after to prove it.
"""
import json
import os
import signal
import sys
import time
import urllib.request
import uuid

BASE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, BASE + "/../login-token-2026-12-05")
import importlib.util  # noqa: E402

spec = importlib.util.spec_from_file_location(
    "lt", BASE + "/../login-token-2026-12-05/probe-port-pair.py")
lt = importlib.util.module_from_spec(spec)
spec.loader.exec_module(lt)

REF_LITERAL = "00000000-dead-4000-8000-000000000000"
RESEND = 'mutation { resendWorkspaceInvitation(appTokenId: "%s") { success errors } }'


def full(body):
    """Every extension key, so the subCode slot is shown whether or not it is present."""
    if not isinstance(body, dict):
        return "non-json %s" % str(body)[:120]
    errs = body.get("errors") or []
    if not errs:
        return "no-errors data=%s" % str(body.get("data"))[:120]
    e = errs[0]
    ext = e.get("extensions") or {}
    return ("code=%s subCode=%s present=%s ufm=%s msg=%s" % (
        ext.get("code"), ext.get("subCode"), "subCode" in ext,
        json.dumps(ext.get("userFriendlyMessage"))[:70], str(e.get("message"))[:70]))


def count(label):
    st, body = lt.gql("query { findWorkspaceInvitations { id email } }", None, None)
    rows = (body.get("data") or {}).get("findWorkspaceInvitations") if isinstance(body, dict) else None
    print("%-14s http=%s rows=%s" % (label, st, len(rows) if isinstance(rows, list) else str(body)[:80]))


def main():
    proc, info = lt.boot()
    print("BOOT=ok bin=%s pg=%s" % (os.environ.get("BIN", "default"), info["pg"].rsplit("/", 1)[-1]))
    try:
        st, ws, body = lt.sign_in_workspaces()
        if not ws:
            print("MINT_FAILED signIn http=%s %s" % (st, str(body)[:200]))
            return
        rc_m, acc, note = lt.mint_via_tool(lt.ORIGIN)
        print("MINT_VIA=tools/mint-port-token.py rc=%s %s" % (rc_m, note))
        if not acc:
            print("NO_ACCESS_TOKEN")
            return
        print("MINT token_len=%d" % len(acc))

        count("COUNT-before")
        st, body = lt.gql("query { findWorkspaceInvitations { id email } }", None, acc)
        rows = (body.get("data") or {}).get("findWorkspaceInvitations") if isinstance(body, dict) else None
        print("authed       http=%s invitations=%s" % (
            st, [r.get("email") for r in rows][:3] if isinstance(rows, list) else str(body)[:90]))

        print("\n=== the literals the reference was given ===")
        for label, value in (("ref-dead-literal", REF_LITERAL),
                             ("random-v4", str(uuid.uuid4())),
                             ("nil-uuid", "00000000-0000-0000-0000-000000000000"),
                             ("non-uuid", "not-a-uuid"),
                             ("empty-string", "")):
            st, body = lt.gql(RESEND % value, None, acc)
            print("%-18s %-40s http=%s %s" % (label, value, st, full(body)))

        print("\n=== argument-shape legs ===")
        st, body = lt.gql("mutation { resendWorkspaceInvitation { success errors } }", None, acc)
        print("%-18s %-40s http=%s %s" % ("missing-arg", "-", st, full(body)))
        st, body = lt.gql("mutation { deleteWorkspaceInvitation(appTokenId: \"%s\") { success } }" % REF_LITERAL,
                          None, acc)
        print("%-18s %-40s http=%s %s" % ("delete-with-sel", REF_LITERAL, st, full(body)))
        st, body = lt.gql("mutation { deleteWorkspaceInvitation(appTokenId: \"%s\") }" % REF_LITERAL, None, acc)
        print("%-18s %-40s http=%s %s" % ("delete-plain", REF_LITERAL, st,
                                          "data=%s errors=%s" % (str(body.get("data"))[:70], full(body))))
        st, body = lt.gql(RESEND % REF_LITERAL, None, None)
        print("%-18s %-40s http=%s %s" % ("anonymous", REF_LITERAL, st, full(body)))

        count("COUNT-after")
    finally:
        os.killpg(os.getpgid(proc.pid), signal.SIGTERM)
        time.sleep(2)
        print("BOOT_STOPPED=1")


if __name__ == "__main__":
    main()
