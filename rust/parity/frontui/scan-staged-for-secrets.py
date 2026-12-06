#!/usr/bin/env python3
"""Pre-commit secret scan over a set of paths (default: the staged set).

Keyed on VALUES that look like credentials, and prints the surrounding context so a sha-like build id or a
workspace slug is not confused with a token. Exits 1 when anything token-shaped is found.

  python3 rust/parity/frontui/scan-staged-for-secrets.py            # staged files
  python3 rust/parity/frontui/scan-staged-for-secrets.py a.md b.mjs # explicit paths
"""
import re
import subprocess
import sys

HEX40 = re.compile(r"\b[A-Fa-f0-9]{40,}\b")
JWT = re.compile(r"\beyJ[A-Za-z0-9_\-]{16,}\.[A-Za-z0-9_\-]{8,}")
BEARER = re.compile(r"Bearer\s+[A-Za-z0-9._\-]{20,}")
LONG_B64 = re.compile(r"[A-Za-z0-9+/]{44,}={0,2}")
NAMED = re.compile(
    r"(?i)(app[_-]?secret|refresh[_-]?token|access[_-]?token|password|api[_-]?key|set-cookie)\"?\s*[:=]\s*\"?([^\s\",;}]{12,})"
)

if len(sys.argv) > 1:
    paths = sys.argv[1:]
else:
    paths = [
        l.strip()
        for l in subprocess.run(
            ["git", "diff", "--cached", "--name-only"], capture_output=True, text=True
        ).stdout.splitlines()
        if l.strip()
    ]

hits = []
for p in paths:
    if p.endswith((".png", ".jpg", ".webp")):
        continue
    try:
        text = open(p, encoding="utf-8", errors="replace").read()
    except OSError as err:
        print(f"SKIP {p}: {err}")
        continue
    for rx, label in ((HEX40, "hex40"), (JWT, "jwt"), (BEARER, "bearer"), (LONG_B64, "b64"), (NAMED, "named")):
        for m in rx.finditer(text):
            start = max(0, m.start() - 90)
            ctx = text[start:m.end() + 40].replace("\n", " ")
            hits.append((label, p, ctx[:190]))

print(f"SCANNED={len(paths)} TOKEN_SHAPED_HITS={len(hits)}")
for label, p, ctx in hits[:20]:
    print(f"  {label} {p}\n      >>{ctx}<<")
sys.exit(1 if hits else 0)
