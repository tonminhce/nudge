#!/usr/bin/env python3
"""Distribution probe for the reference's dead-appTokenId answer.

The identical literal produced two different refusals in two captures on 2026-12-05: a Postgres cast
message and "Invalid appToken". Six repetitions inside one session agreed on "Invalid appToken", so
per-request state, not the value, decides. This samples the same value many times to see whether the
answer is a rare alternative or a genuinely mixed distribution — which decides whether a message-level
comparison of this leg is admissible at all.

Read-only: the id names no invitation.
"""
import collections
import json
import urllib.error
import urllib.request

REF = "http://127.0.0.1:3001"
TOKEN = json.load(open("/tmp/skill-plane-ref-token.json"))["token"]
DEAD = "00000000-dead-4000-8000-000000000000"
QUERY = 'mutation { resendWorkspaceInvitation(appTokenId: "%s") { success errors } }' % DEAD


def gql():
    req = urllib.request.Request(
        REF + "/metadata",
        data=json.dumps({"query": QUERY}).encode(),
        headers={"content-type": "application/json", "authorization": "Bearer " + TOKEN},
        method="POST",
    )
    try:
        with urllib.request.urlopen(req, timeout=40) as r:
            return r.status, json.loads(r.read().decode())
    except urllib.error.HTTPError as e:
        raw = e.read().decode()
        try:
            return e.code, json.loads(raw)
        except Exception:  # noqa: BLE001
            return e.code, raw[:240]


seen = collections.Counter()
for i in range(24):
    st, body = gql()
    errs = (body.get("errors") or []) if isinstance(body, dict) else []
    e = (errs[0].get("extensions") or {}) if errs else {}
    msg = (errs[0].get("message", "-") if errs else str(body.get("data"))[:60])
    key = "http=%s code=%s sub=%s msg=%s" % (st, e.get("code"), e.get("subCode"), msg[:70])
    seen[key] += 1
    if i < 3 or key != list(seen)[-1]:
        print("call %02d %s" % (i + 1, key))

print("distinct=%d over 24 calls" % len(seen))
for key, n in seen.most_common():
    print("   x%-3d %s" % (n, key))
