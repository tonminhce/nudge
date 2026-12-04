#!/bin/sh
# Reference-half driver for the chat-surface pair. Same label/argument shape as port-run.sh, so a
# two-sided leg means two runs of one instrument with side=reference instead of side=port.
#
# 127.0.0.1:3001 is READ-ONLY: the mutation guard (Fetch.enable on *metadata*/*graphql* POST) stays
# on, and the credentials are read from the parity file into the environment only. Nothing here
# prints a secret; mint-reference-token.py prints token_len.
set -e

WORKTREE=$(cd "$(dirname "$0")/../../.." && pwd)
DIR="$WORKTREE/rust/parity/chat-surface-2"
ORIGIN=${REF_ORIGIN:-http://ws-17jjf9u2w16ju9hkk0noxopgi.localhost:3001}
REF_CREDS=${REF_CREDS:-/tmp/nudge-ref-creds.json}
UUID=/chat/00000000-0000-4000-8000-000000000000
CORE_ROUTES="/chat,$UUID,/inbox,/agents,/settings/ai,/settings/ai/models"
HASH_ROUTES="/settings/ai#mcp,/settings/ai#models,/settings/ai#skills,/settings/ai#tools,/settings/ai#usage,/settings/ai#overview"
NAMED_ROUTES="/chat,$UUID,/settings/ai#mcp"
THEME_FILTER=${THEME:-"light dark"}
ONLY=${ONLY:-"core hash named bar kf typing"}

for tool in node python3; do
  command -v "$tool" >/dev/null || { printf 'missing %s\n' "$tool" >&2; exit 3; }
done
[ -f "$REF_CREDS" ] || { printf 'no reference credential file at %s\n' "$REF_CREDS" >&2; exit 1; }

export NUDGE_CHAT_CREDS="$(python3 -c 'import json,sys;d=json.load(open(sys.argv[1]));print(json.dumps({"email":d["email"],"password":d["password"]}))' "$REF_CREDS")"
export CHROME_BIN="${CHROME_BIN:-$(ls -d "$HOME"/.cache/puppeteer/chrome/mac_arm-*/chrome-mac-arm64/*/Contents/MacOS/* | head -1)}"

run() {
  theme=$1
  label=$2
  shift 2
  out="/tmp/cs2-ref-$theme-$label"
  echo "---- $theme/$label"
  set +e
  node "$DIR/capture-ai-ref.mjs" origin="$ORIGIN" theme="$theme" label="$label" out="$out" docOps="${DOC_OPS:-}" "$@"
  rc=$?
  set -e
  echo "CAPTURE_${theme}_${label}_RC=$rc"
}

for theme in $THEME_FILTER; do
  for label in $ONLY; do
    case "$label" in
      core) run "$theme" core type=1 maxTargets=12 routes="$CORE_ROUTES" ;;
      core2) run "$theme" core2 type=1 maxTargets=12 routes="$CORE_ROUTES" ;;
      hash) run "$theme" hash maxTargets=0 routes="$HASH_ROUTES" ;;
      named) run "$theme" named named=1 maxTargets=0 routes="$NAMED_ROUTES" ;;
      # Single-target named leg: the full `named` order ends on an /objects route (a Home
      # activation redirects there), so the chat-only trigger of the port is resolved before
      # anything can move the page.
      menu) run "$theme" menu named=1 maxTargets=0 routes="/chat" namedSel='header-command-menu=[data-testid="page-header-side-panel-button"]' ;;
      bar) run "$theme" bar routes=- tabs=mcp ;;
      kf) run "$theme" kf keyframes=1 maxTargets=0 type=0 routes="/chat,$UUID" ;;
      typing) run "$theme" typing type=1 maxTargets=0 routes="/chat,$UUID" ;;
      rules) run "$theme" rules rules=1 maxTargets=0 type=0 routes="/chat" ;;
    esac
  done
done
echo "REF_CAPTURE_DONE"
