#!/usr/bin/env python3
"""Capture the reference's real answers for the read-only auth cells a pin has to reproduce.

Usage: probe-answer-cells.py <token-file>

Every document here is a Query (never a mutation), so the reference cannot persist a row. Both the
authenticated and the unauthenticated form of each document are sent, because the port's stub and
real answers differ per caller and a pin has to name which one it keeps. Prints no token value.
"""

import json
import sys
import urllib.error
import urllib.request

DOCUMENTS = [
    ("checkUserExists-invalid-email", 'query P { checkUserExists(email: "not-a-email") '
     "{ exists availableWorkspacesCount isEmailVerified } }"),
    ("checkUserExists-absent-email", 'query P { checkUserExists(email: "zz-parity-probe@invalid.test") '
     "{ exists availableWorkspacesCount isEmailVerified } }"),
    ("checkUserExists-empty-email", 'query P { checkUserExists(email: "") '
     "{ exists availableWorkspacesCount isEmailVerified } }"),
    ("validatePasswordResetToken-unknown", 'query P { validatePasswordResetToken'
     '(passwordResetToken: "zz-parity-probe") { id email hasPassword } }'),
    ("validatePasswordResetToken-empty", 'query P { validatePasswordResetToken'
     '(passwordResetToken: "") { id email hasPassword } }'),
    ("findWorkspaceInvitations", 'query P { findWorkspaceInvitations '
     "{ id email roleId expiresAt } }"),
    ("twoFactorAuthenticationBackupCodeStatus", 'query P { twoFactorAuthenticationBackupCodeStatus '
     "{ remainingBackupCodeCount } }"),
]


def call(url, headers, query):
    request = urllib.request.Request(
        url, data=json.dumps({"query": query}).encode(), headers=headers, method="POST"
    )
    try:
        with urllib.request.urlopen(request, timeout=60) as response:
            return response.status, json.loads(response.read().decode("utf8", "replace"))
    except urllib.error.HTTPError as error:
        raw = error.read().decode("utf8", "replace")
        try:
            return error.code, json.loads(raw)
        except ValueError:
            return error.code, {"raw": raw[:300]}
    except Exception as error:
        return 0, {"transport": str(error)[:200]}


def main():
    signed = json.load(open(sys.argv[1]))
    host = signed["origin"].split("://", 1)[1]
    if ".localhost" in host or host.startswith("localhost:"):
        url = "http://127.0.0.1" + host.split(".localhost", 1)[1] + "/metadata"
        base = {"host": host}
    else:
        url = signed["origin"].rstrip("/") + "/metadata"
        base = {}
    base["content-type"] = "application/json"
    authed = dict(base)
    authed["authorization"] = "Bearer " + signed["token"]

    for label, document in DOCUMENTS:
        for cell, headers in (("SIGNED", authed), ("ANON", base)):
            status, payload = call(url, headers, document)
            payload = payload if isinstance(payload, dict) else {}
            errors = payload.get("errors") or []
            first = errors[0] if errors else {}
            extensions = first.get("extensions") or {}
            print(
                "%s %s http=%s code=%s data=%s message=%s" % (
                    cell, label, status, extensions.get("code", "-"),
                    json.dumps(payload.get("data"))[:200],
                    json.dumps(first.get("message", "-"))[:190],
                )
            )
    return 0


if __name__ == "__main__":
    sys.exit(main())
