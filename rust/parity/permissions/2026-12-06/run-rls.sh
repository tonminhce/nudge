#!/bin/sh
# Regenerate the RLS declared-shape contract into the lane's own artifact path, both sides, under a
# freshly minted reference token. Read-only against the reference: the instrument sends one mutation whose
# input cannot resolve and prints a three-view record census before and after to prove nothing was written.
set -e

WORKTREE=/Users/tonminh-mac/Documents/GitHub/nudge/.worktrees/permissions-parity
OUT=$WORKTREE/rust/parity/permissions/rls-schema-contract.json
CAPS=$WORKTREE/rust/parity/coverage-census-2026-12-05/permissions

export NUDGE_REF_ORIGIN=${NUDGE_REF_ORIGIN:-http://127.0.0.1:3001}
export NUDGE_PORT_ORIGIN=${NUDGE_PORT_ORIGIN:-http://127.0.0.1:3074}
export NUDGE_REF_TOKEN_FILE=${NUDGE_REF_TOKEN_FILE:-/tmp/pr-lane/ref-token.json}
export NUDGE_PORT_TOKEN_FILE=${NUDGE_PORT_TOKEN_FILE:-/tmp/pr-lane/port-token.json}

printf 'PORT_LISTENER=%s\n' "$(lsof -nP -iTCP:3074 -sTCP:LISTEN -t 2>/dev/null | tr '\n' ' ')"

python3 "$WORKTREE/rust/tools/mint-reference-token.py" /tmp/nudge-ref-creds.json "$NUDGE_REF_TOKEN_FILE" \
  > /tmp/pr-lane/ref-token-rls.log 2>&1
printf 'MINT_RC=%s\n' "$?"

python3 - "$NUDGE_REF_ORIGIN" "$NUDGE_REF_TOKEN_FILE" "$NUDGE_PORT_ORIGIN" "$NUDGE_PORT_TOKEN_FILE" <<'PY'
import json, sys, urllib.request, urllib.parse
ref, refkey, port, portkey = sys.argv[1:5]
Q = 'query{ objects(paging: {first: 200}){ edges{ node{ id namePlural } } } }'
for label, origin, key in (("ref", ref, refkey), ("port", port, portkey)):
    token = json.load(open(key))
    head = {"Content-Type": "application/json", "Origin": origin,
            "Authorization": "Bearer " + token["token"]}
    if token.get("origin"):
        head["Host"] = urllib.parse.urlsplit(token["origin"]).netloc
    body = json.dumps({"query": Q}).encode()
    req = urllib.request.Request(origin + "/metadata", data=body, headers=head, method="POST")
    try:
        doc = json.loads(urllib.request.urlopen(req, timeout=60).read().decode("utf8", "replace"))
    except Exception as exc:
        print("%s_PROBE_ERR=%s" % (label, type(exc).__name__))
        continue
    rows = ((((doc.get("data") or {}).get("objects") or {}).get("edges")) or [])
    print("%s_PROBE_OBJECTS=%d" % (label, len(rows)))
PY

cd "$CAPS"
cp "$OUT" /tmp/pr-lane/rls-schema-contract.prev.json
printf 'PREV_BYTES=%s\n' "$(wc -c < /tmp/pr-lane/rls-schema-contract.prev.json | tr -d ' ')"
python3 capture-rls-schema-contract.py --out "$OUT" > /tmp/pr-lane/rls-capture.log 2>&1
printf 'RLS_RC=%s lines=%s\n' "$?" "$(wc -l < /tmp/pr-lane/rls-capture.log | tr -d ' ')"
printf 'NEW_BYTES=%s\n' "$(wc -c < "$OUT" | tr -d ' ')"
tail -12 /tmp/pr-lane/rls-capture.log
