#!/usr/bin/env python3
"""Waits for a freshly minted reference access token to pass its own exp, then asks the
reference both planes for the error envelope of that genuinely-expired token.

The API-surface battery feeds the reference the accessToken stored in /tmp/nudge-ref-creds.json,
which is older than the reference's current signing key, so the reference rejects it through
`resolveVerificationKey` ("Token invalid.") rather than through the expiry path. This script
separates the two: it probes the same token BEFORE expiry (control) and AFTER expiry, so the
expired-token rows can be attributed to the right constraint.

Writes rust/parity/backend/error-contract-2026-12-03/reference/expired-token-live.json.
"""

import base64
import importlib.util
import json
import os
import time

HERE = os.path.dirname(os.path.abspath(__file__))
REPO = os.environ.get("REPO_ROOT") or os.path.abspath(os.path.join(HERE, "..", "..", ".."))
DIFFER = os.path.join(REPO, "rust", "tools", "api-surface-diff.py")

spec = importlib.util.spec_from_file_location("surface_diff", DIFFER)
differ = importlib.util.module_from_spec(spec)
spec.loader.exec_module(differ)

CASES = {
    "expired-token:metadata": differ.CASE_FIELDS["metadata"][1],
    "expired-token:core": differ.CASE_FIELDS["core"][1],
}


def claims(token):
    part = token.split(".")[1]
    part += "=" * (-len(part) % 4)
    return json.loads(base64.urlsafe_b64decode(part))


def header(token):
    part = token.split(".")[0]
    part += "=" * (-len(part) % 4)
    return json.loads(base64.urlsafe_b64decode(part))


def probe(origin, host, token, label):
    out = {}
    for case, query in CASES.items():
        plane = "metadata" if case.endswith("metadata") else "graphql"
        status, body = differ.post(origin + "/" + plane, token, host, query)
        out[case] = {"label": label, "status": status, "body": body,
                     "envelope": differ.envelope(status, body)}
    return out


def main():
    token = json.load(open(os.environ.get("REF_TOKEN_FILE", "/tmp/ref-token-errcontract.json")))
    origin, host = differ.loopback(token["origin"])
    stale = json.load(open(os.environ.get("REF_CREDS_FILE", "/tmp/nudge-ref-creds.json")))
    results = {
        "freshTokenHeader": header(token["token"]),
        "staleTokenHeader": header(stale["accessToken"]),
        "sameKid": header(token["token"]).get("kid") == header(stale["accessToken"]).get("kid"),
        "staleTokenNow": probe(origin, host, stale["accessToken"], "stale creds accessToken"),
    }
    expires_at = claims(token["token"])["exp"]
    print("fresh kid %s, stale kid %s, same_kid=%s, fresh exp in %.1f min"
          % (header(token["token"]).get("kid"), header(stale["accessToken"]).get("kid"),
             results["sameKid"], (expires_at - time.time()) / 60), flush=True)
    results["freshTokenBeforeExpiry"] = probe(origin, host, token["token"], "fresh, still valid")
    while time.time() < expires_at + 20:
        time.sleep(60)
    results["freshTokenAfterExpiry"] = probe(origin, host, token["token"],
                                            "fresh, past its own exp")
    path = os.path.join(HERE, "reference", "expired-token-live.json")
    os.makedirs(os.path.dirname(path), exist_ok=True)
    json.dump(results, open(path, "w"), indent=1, sort_keys=True)
    for case in CASES:
        env = results["freshTokenAfterExpiry"][case]["envelope"]
        print("after-expiry %-26s http=%s code=%s message=%r"
              % (case, env["http"], env["code"], env["message"]), flush=True)


if __name__ == "__main__":
    main()
