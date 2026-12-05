#!/usr/bin/env python3
"""Raw-byte comparison of the not-found envelope on both planes.

The AFTER capture printed its bodies through json.dumps, and Python's default separators insert a
space after every colon. That made the port's 404 read `{"message": "Cannot GET /auth/roles", ...}`
against the reference's compact Nest body, and I wrote that difference into PAIRS-2026-12-05.md as a
framing caveat. It may be my printer, not the server: routes/mod.rs:281 already pins the compact
spelling for the healthz legs.

This sends the same requests and prints the response bytes without parsing them.
"""
import json
import os
import signal
import sys
import time
import urllib.error
import urllib.request

BASE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, BASE + "/../login-token-2026-12-05")
import importlib.util  # noqa: E402

spec = importlib.util.spec_from_file_location(
    "lt", BASE + "/../login-token-2026-12-05/probe-port-pair.py")
lt = importlib.util.module_from_spec(spec)
spec.loader.exec_module(lt)

REF = "http://127.0.0.1:3001"
PATHS = [
    ("GET", "/auth/roles"),
    ("POST", "/auth/roles"),
    ("GET", "/auth/me"),
    ("POST", "/auth/login-token"),
    ("POST", "/auth/workspace-invitations/resend"),
]


def raw(base, token, method, path):
    req = urllib.request.Request(
        base + path,
        data=b"{}" if method == "POST" else None,
        headers={"authorization": "Bearer " + token, "content-type": "application/json"},
        method=method,
    )
    try:
        with urllib.request.urlopen(req, timeout=30) as r:
            return r.status, r.headers.get("content-type"), r.read().decode()
    except urllib.error.HTTPError as e:
        return e.code, e.headers.get("content-type"), e.read().decode()


def main():
    ref_token = json.load(open("/tmp/skill-plane-ref-token.json"))["token"]
    print("REF_TOKEN len=%d" % len(ref_token))
    for method, path in PATHS:
        st, ct, body = raw(REF, ref_token, method, path)
        print("REF  %-5s %-38s http=%s ct=%s bytes=%r" % (method, path, st, ct, body[:120]))

    proc, info = lt.boot()
    try:
        st, ws, _b = lt.sign_in_workspaces()
        rc_m, acc, note = lt.mint_via_tool(lt.ORIGIN)
        print("BOOT=ok pg=%s mint rc=%s token_len=%d" % (
            info["pg"].rsplit("/", 1)[-1], rc_m, len(acc or "")))
        if not acc:
            print("NO_ACCESS_TOKEN")
            return
        for method, path in PATHS:
            st, ct, body = raw("http://127.0.0.1:3000", acc, method, path)
            print("PORT %-5s %-38s http=%s ct=%s bytes=%r" % (method, path, st, ct, body[:120]))
    finally:
        os.killpg(os.getpgid(proc.pid), signal.SIGTERM)
        time.sleep(2)
        print("BOOT_STOPPED=1")


if __name__ == "__main__":
    main()
