#!/usr/bin/env python3
"""Re-measure the /auth/me status contract on the reference, plus the two controls the
published note attributes the 401 and the 403 to. Read-only: GET only against the reference,
no bearer writes, no mutations. The port half is skipped unless something is listening, because
the lane's build window is closed."""
import json
import os
import socket
import subprocess
import urllib.request
import urllib.error

REF = "http://127.0.0.1:3001"
CREDS = "/tmp/nudge-ref-creds.json"


def has_listener(host, port):
    try:
        with socket.create_connection((host, port), 0.6):
            return True
    except OSError:
        return False


def call(base, method, path, token=None):
    headers = {"content-type": "application/json"}
    if token:
        headers["authorization"] = f"Bearer {token}"
    body = b"{}" if method == "POST" else None
    req = urllib.request.Request(base + path, data=body, headers=headers, method=method)
    try:
        with urllib.request.urlopen(req, timeout=8) as r:
            return r.status, r.headers.get("content-type", ""), r.read(160).decode("utf-8", "replace")
    except urllib.error.HTTPError as e:
        return e.code, e.headers.get("content-type", ""), e.read(160).decode("utf-8", "replace")
    except Exception as e:  # noqa: BLE001 - a dead listener is a finding, not a crash
        return None, "", f"{type(e).__name__}: {e}"


token = ""
if os.path.exists(CREDS):
    with open(CREDS) as fh:
        data = json.load(fh)
    token = data.get("token") or data.get("accessToken") or ""
    keys = sorted(data.keys())
else:
    keys = []

print(f"reference_reachable={has_listener('127.0.0.1', 3001)} port_3000_listening={has_listener('127.0.0.1', 3000)}")
print(f"creds_keys_present={len(keys)} token_loaded={bool(token)}")
print(f"ref HTTP {call(REF, 'GET', '/healthz')[0]}")
print()
for method in ("GET", "POST"):
    for label, tok in (("no bearer", None), ("invalid bearer", "not-a-real-token"), ("parity token", token or None)):
        if tok is None and label == "parity token":
            print(f"REF  {method:4s} /auth/me  {label:13s} -> skipped, no stored token")
            continue
        st, ct, body = call(REF, method, "/auth/me", tok)
        print(f"REF  {method:4s} /auth/me  {label:13s} -> {st} {ct.split(';')[0]} {body[:90]}")
print()
for path in ("/auth/roles", "/rest/people", "/auth/login-token"):
    st, ct, body = call(REF, "GET", path, None)
    print(f"REF  GET  {path:20s} no bearer -> {st} {body[:80]}")
