#!/bin/sh
# Two serial legs of the CC-4/5/6/7/9 semantics instrument: port (minted parity token) then reference
# (real sign-in). One browser at a time; CDP ports 9581/9582 are free and above the 9460 floor.
set -u
BASE=/Users/tonminh-mac/Documents/GitHub/nudge/.worktrees/front-ui/rust/parity/frontui/cc4-9
LOG=/tmp/fui-sem.log
: > "$LOG"
say() { printf '%s %s\n' "$(date -u +%H:%M:%S)" "$1" >> "$LOG"; }

# A port token lives about half an hour, and an expired one does not fail the leg: the app answers with an
# empty shell plus a record-error alert, so the artifact is rc=0 and every row selector reads matches=0.
# Refuse to open a browser on a token that cannot read the fixture row.
preflight() {
  python3 - "$1" "$2" <<'PY'
import json, sys, urllib.request
token_path, origin = sys.argv[1], sys.argv[2]
try:
    tok = json.load(open(token_path))["token"]
except Exception as exc:
    print("PREFLIGHT|port|FAIL=token_unreadable|%s" % exc); sys.exit(1)
req = urllib.request.Request(origin + "/rest/people?limit=1",
                             headers={"Authorization": "Bearer " + tok})
try:
    with urllib.request.urlopen(req, timeout=20) as res:
        body = json.loads(res.read().decode())
except Exception as exc:
    print("PREFLIGHT|port|FAIL=request|%s" % exc); sys.exit(1)
if "errors" in body:
    print("PREFLIGHT|port|FAIL=%s" % json.dumps(body["errors"][0].get("extensions", {}))[:120]); sys.exit(1)
rows = (body.get("data") or {}).get("people") or []
print("PREFLIGHT|port|rows=%d" % len(rows))
sys.exit(0 if rows else 1)
PY
}

if ! pf=$(preflight /tmp/fui-cc49-port-token.json http://127.0.0.1:3093); then
  say "$pf"
  say "ABORT=port_token_cannot_read_the_fixture_row"
  say "SEM_DONE"
  exit 8
else
  say "$pf"
fi

say "LEG port start"
( cd "$BASE" && node probe-semantics.mjs --token /tmp/fui-cc49-port-token.json \
    --origin http://127.0.0.1:3093 --port 9581 --theme dark --out sem-port.json ) \
    >> "$LOG" 2>&1
say "LEG|port|rc=$?"

say "LEG reference start"
( cd "$BASE" && node probe-semantics.mjs --creds /tmp/nudge-ref-creds.json \
    --port 9582 --out sem-reference.json ) >> "$LOG" 2>&1
say "LEG|reference|rc=$?"

for a in sem-port sem-reference; do
  if [ -f "$BASE/$a.json" ]; then
    say "ARTIFACT|$a|bytes=$(wc -c < "$BASE/$a.json" | tr -d ' ')|mtime=$(stat -f '%Sm' "$BASE/$a.json")"
  else
    say "ARTIFACT|$a|MISSING"
  fi
done
say "SEM_DONE"
