#!/usr/bin/env python3
"""Whole-token per-path consumer census for the /auth paths the ledger scores.

`carrier-equivalence.py`'s legs() matched the path as a SUBSTRING, so `/auth/workspace` inherited every
`/auth/workspace-invitations` leg (it reported 30). This matcher requires the path to appear as a complete
token, which also catches the shell legs that write `post /auth/otp/provision "…"` without quoting the
path. Read-only.
"""
import re
import subprocess
import sys

WT = subprocess.run(["git", "rev-parse", "--show-toplevel"], capture_output=True,
                    text=True).stdout.strip()
rev = sys.argv[1] if len(sys.argv) > 1 else "HEAD"

PATHS = [
    "/auth/sign-up", "/auth/tokens", "/auth/token", "/auth/sign-out",
    "/auth/impersonation/tokens", "/auth/workspace", "/auth/workspace/activate",
    "/auth/impersonate", "/auth/stop-impersonation", "/auth/sso/exchange-token",
    "/auth/otp/provision", "/auth/otp/verify", "/auth/otp/tokens",
    "/auth/otp/recovery/tokens", "/auth/otp/backup-codes", "/auth/otp/recovery/generate",
    "/auth/workspace-invitations", "/auth/workspace-invitations/accept",
    # the already-dropped set, as the control that the matcher still counts a real consumer
    "/auth/me", "/auth/api-keys", "/auth/roles",
]

# A path is a consumer only as a whole token: the shell legs write `post /auth/otp/provision "…"` with no
# quotes, and `/auth/workspace` must not inherit the `/auth/workspace-invitations` or
# `/auth/workspace/activate` lines the way the substring matcher did.
BOUNDARY = "[A-Za-z0-9_/{}.-]"


def mentions(text, path):
    for m in re.finditer(re.escape(path), text):
        before = text[:m.start()][-1:]
        after = text[m.end():m.end() + 1]
        if before in ("/", "-", "_", "{"):
            continue
        if after and re.match(r"[A-Za-z0-9_/{}.-]", after):
            continue
        return True
    return False


hits = subprocess.run(["git", "-C", WT, "grep", "-n", "-e", "/auth", rev, "--", "rust/tools", "front-app",
                       "rust/crates/server/src"], capture_output=True, text=True).stdout

by_file = {}
for line in hits.splitlines():
    parts = line.split(":", 3)
    if len(parts) < 4:
        continue
    by_file.setdefault(parts[1], []).append((int(parts[2]), parts[3]))

print("=== whole-token consumer census on %s (`/auth/...` bounded, so /auth/workspace does not inherit"
      " /auth/workspace-invitations)" % rev)
print("%-36s %-7s %-11s %-9s %s" % ("path", "suite", "instrument", "front-app", "server-src / notes"))
for path in PATHS:
    suite = instrument = front = server = 0
    where = []
    for f, rows in by_file.items():
        for n, text in rows:
            if not mentions(text, path):
                continue
            if "build-rest-route-artifact.py" in f or "api-surface-diff.py" in f:
                instrument += 1
            elif f.startswith("rust/tools"):
                suite += 1
                where.append("%s:%d" % (f.split("/")[-1], n))
            elif f.startswith("front-app"):
                front += 1
                where.append("%s:%d" % (f.split("/")[-1], n))
            else:
                server += 1
                where.append("%s:%d" % (f.split("/")[-1], n))
    print("%-36s %-7d %-11d %-9d %-10d %s" % (path, suite, instrument, front, server,
                                              "; ".join(where[:5])))
