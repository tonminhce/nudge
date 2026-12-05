#!/bin/sh
# Stamps the state a CC-13 capture needs before it can be scored: is the reference up, is a port server up
# on the parity database, and what credential files exist (keys only — no value is printed). A one-sided
# focus read is not a two-sided capture, so this tells the caller which side is missing.
set -u
REPO=/Users/tonminh-mac/Documents/GitHub/nudge/.worktrees/front-ui
REF_ORIGIN=$(python3 -c "import json;print(json.load(open('/tmp/nudge-ref-creds.json'))['origin'])" 2>/dev/null)
PORT_ORIGIN=$(python3 -c "import json;print(json.load(open('/tmp/nudge-parity-creds.json'))['origin'])" 2>/dev/null)
echo "ref_keys=$(python3 -c "import json;print(','.join(sorted(json.load(open('/tmp/nudge-ref-creds.json')))))" 2>/dev/null || echo MISSING)"
echo "port_keys=$(python3 -c "import json;print(','.join(sorted(json.load(open('/tmp/nudge-parity-creds.json')))))" 2>/dev/null || echo MISSING)"
echo "REF_ORIGIN=$REF_ORIGIN http=$(curl -s -o /dev/null -w '%{http_code}' --max-time 6 "$REF_ORIGIN/" 2>/dev/null)"
echo "PORT_ORIGIN=$PORT_ORIGIN http=$(curl -s -o /dev/null -w '%{http_code}' --max-time 6 "$PORT_ORIGIN/" 2>/dev/null)"
for p in 3061 3093 3089; do
  echo "listen_probe_$p=$(curl -s -o /dev/null -w '%{http_code}' --max-time 4 "http://127.0.0.1:$p/healthz" 2>/dev/null)"
done
echo "lane_servers=$(pgrep -f 'nudg[e]-server' | wc -l | tr -d ' ') trunk_build=$(pgrep -x trunk | wc -l | tr -d ' ')"
echo "git_branch=$(git -C "$REPO" rev-parse --abbrev-ref HEAD) tip=$(git -C "$REPO" rev-parse --short HEAD) dirty=$(git -C "$REPO" status --porcelain | wc -l | tr -d ' ')"
echo "dist_newest=$(ls -t "$REPO"/rust/crates/front-app/dist/style-*.css 2>/dev/null | head -1)"
