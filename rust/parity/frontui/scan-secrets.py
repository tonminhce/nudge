"""Scans one text artifact for credential-shaped strings. Prints `clean` or a hit list.

Binaries are skipped by the caller: a regex over PNG bytes produced hundreds of false email matches.
"""
import re
import sys

PATTERNS = {
    'jwt': r'eyJ[A-Za-z0-9_-]{8,}\.[A-Za-z0-9_-]{8,}\.[A-Za-z0-9_-]{8,}',
    'bearer': r'(?i)bearer [A-Za-z0-9._-]{16,}',
    'cookie': r'(?i)(twenty-token|refresh-token|access-token)["\']?\s*[:=]\s*["\'][A-Za-z0-9._-]{20,}',
    'appsecret': r'(?i)app_secret["\']?\s*[:=]\s*["\'][A-Za-z0-9+/=]{16,}',
    'email': r'[A-Za-z0-9._%+-]+@[A-Za-z0-9.-]+\.[A-Za-z]{2,}',
    'dsn': r'postgres://[^"\s]*:[^"\s]*@',
}

text = open(sys.argv[1], encoding='utf-8', errors='ignore').read()
found = [f'{name}x{len(hits)}' for name, pat in PATTERNS.items() if (hits := re.findall(pat, text))]
print(','.join(found) if found else 'clean')
