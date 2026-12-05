#!/usr/bin/env python3
"""Print the auth-token exchange family of Mutation fields on a metadata plane.

Field names, argument names with their types, and the return type chain — no credential is ever
printed, only its presence and length. Usage: schema-family-cmp.py <base-url> [creds-json]
"""
import json
import re
import sys
import urllib.request

MATCH = re.compile(r"SSOExchange|OTPToken|RecoveryCode|AuthTokens|renewToken|signIn|signOut", re.I)
CARE_ABOUT = (
    "getAuthTokensFromOTP",
    "getAuthTokensFromTwoFactorAuthenticationRecoveryCode",
    "getAuthTokensFromSSOExchangeToken",
    "getAuthTokensFromLoginToken",
)


def post(url, payload, token=None):
    headers = {"content-type": "application/json"}
    if token:
        headers["authorization"] = f"Bearer {token}"
    req = urllib.request.Request(url, data=json.dumps(payload).encode(), headers=headers)
    with urllib.request.urlopen(req, timeout=25) as resp:
        return json.loads(resp.read().decode())


QUERY = {
    "query": """query { __schema { mutationType { fields { name
      args { name type { kind name ofType { kind name ofType { kind name } } } }
      type { kind name ofType { kind name ofType { kind name } } } } } } }"""
}


def type_name(node):
    parts = []
    while node:
        parts.append(node.get("name") or node.get("kind"))
        node = node.get("ofType")
    return "".join(p for p in parts if p)


def main():
    base = sys.argv[1].rstrip("/")
    token = ""
    if len(sys.argv) > 2:
        blob = open(sys.argv[2]).read()
        m = re.search(r'"token"\s*:\s*"([^"]{20,})"', blob)
        if not m:
            m = re.search(r"eyJ[A-Za-z0-9_-]{20,}\.[A-Za-z0-9_-]{4,}\.[A-Za-z0-9_-]{4,}", blob)
        token = m.group(1) if m else ""
        print(f"token_present={1 if token else 0} token_len={len(token)}")
    try:
        doc = post(f"{base}/metadata", QUERY, token or None)
    except Exception as exc:
        print(f"REQUEST_FAILED {type(exc).__name__}: {exc}")
        return 1
    if "errors" in doc:
        print("INTROSPECTION_ERRORS", json.dumps(doc["errors"])[:300])
        return 1
    fields = doc["data"]["__schema"]["mutationType"]["fields"]
    names = {f["name"] for f in fields}
    hits = sorted(n for n in names if MATCH.search(n))
    print(f"mutation_fields_total={len(fields)} family_hits={len(hits)}")
    for name in hits:
        f = next(x for x in fields if x["name"] == name)
        args = ", ".join(f"{a['name']}:{type_name(a['type'])}" for a in f.get("args") or [])
        print(f"  {name}({args}) -> {type_name(f['type'])}")
    for name in CARE_ABOUT:
        if name not in names:
            print(f"  ABSENT {name}")
    return 0


sys.exit(main())
