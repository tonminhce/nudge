#!/usr/bin/env bash
# The permission block's post-fix verification, in the order the evidence has to be believed.
#
# Every step stamps a KEY=value line into /tmp/pr-verify.log because the display path rewrites structured
# output: the verdicts are read from the log markers, never from this wrapper's exit code.
#
# Window condition, measured rather than assumed: the canonical gate and harness must be off the box (they own
# rust/target and nudge_ui_parity's quiet), the disk must hold a build, AND docker must answer so `infra-db-1`,
# `infra-redis-1` and the reference on :3001 are reachable. Without the last group a capture writes frames over
# a dead host, which is the false-green class this block is not allowed to ship.
set -u

WT=/Users/tonminh-mac/Documents/GitHub/nudge/.worktrees/permissions-parity
LOG=/tmp/pr-verify.log
CAPS=$WT/rust/parity/permissions/2026-12-06
LANE_PORT=${LANE_PORT:-3112}
export CARGO_TARGET_DIR=/tmp/nudge-target-permissions-parity

: > "$LOG"
say() { printf '%s %s\n' "$(date -u +%H:%M:%S)" "$*" | tee -a "$LOG"; }

listening() { lsof -nP -iTCP:"$1" -sTCP:LISTEN -t 2>/dev/null | head -1; }

say "WAIT_START port=$LANE_PORT"
polls=0
while :; do
  gate=$(pgrep -f 'gate-batc[h].sh' | wc -l | tr -d ' ')
  harness=$(pgrep -f 'test-workspac[e].sh' | wc -l | tr -d ' ')
  # An orphaned canonical test binary is the case a harness-only check misses: the wrapper can die and leave
  # the `nudge_server` test process owning `nudge_workspace_test`. Measured on this lane - the refusal fired on
  # this count alone while `harness=0`.
  canon=$(pgrep -f 'debug/deps/nudge_server' | wc -l | tr -d ' ')
  marker=absent; [ -f /tmp/nudge-harness-live ] && marker=present
  avail=$(df -k /Users/tonminh-mac | awk 'NR==2{print int($4/1048576)}')
  docker_rc=1; docker info >/dev/null 2>&1 && docker_rc=0
  say "POLL gate=$gate harness=$harness canonical_binary=$canon live_marker=$marker avail_gib=$avail docker_rc=$docker_rc pg=$(listening 5432) ref=$(listening 3001)"
  if [ "$gate" -eq 0 ] && [ "$harness" -eq 0 ] && [ "$canon" -eq 0 ] && [ "$marker" = absent ] && [ "$avail" -ge 6 ] \
     && [ "$docker_rc" -eq 0 ] && [ -n "$(listening 5432)" ] && [ -n "$(listening 3001)" ]; then
    say "WINDOW_OPEN avail_gib=$avail"
    break
  fi
  polls=$((polls + 1))
  if [ "$polls" -ge 45 ]; then
    say "ABORT WINDOW_TIMEOUT polls=$polls gate=$gate harness=$harness canonical_binary=$canon marker=$marker avail=$avail docker=$docker_rc pg=$(listening 5432) ref=$(listening 3001)"
    exit 6
  fi
  sleep 60
done

cd "$WT/rust" || { say "ABORT no_worktree"; exit 2; }
command -v cargo >/dev/null 2>&1 || { say "ABORT nocargo"; exit 3; }
command -v python3 lsof df >/dev/null 2>&1 || { say "ABORT notoolsonpath"; exit 3; }

cargo build -j 2 -p nudge-server --bin nudge-server >> "$LOG" 2>&1
build_rc=$?
say "BUILD_RC=$build_rc"
# A failed build leaves the PRE-FIX binary sitting in the target dir and `boot-port.sh` only proves the file is
# executable, so every frame captured after that would read as a post-fix answer while naming the old rule set.
[ "$build_rc" -eq 0 ] || { say "ABORT build_failed rc=$build_rc - the stale binary must not be captured"; exit 5; }
BIN=/tmp/nudge-target-permissions-parity/debug/nudge-server
fix_epoch=$(git -C "$WT" log -1 --format=%ct c93bb917 2>/dev/null || echo 0)
bin_epoch=$(stat -f %m "$BIN" 2>/dev/null || echo 0)
say "BIN_EPOCH=$bin_epoch FIX_EPOCH=$fix_epoch BINARY_CONTAINS_FIX=$([ "$bin_epoch" -gt "$fix_epoch" ] && echo yes || echo NO)"
[ "$bin_epoch" -gt "$fix_epoch" ] || { say "ABORT binary_older_than_the_fix - a capture here is not evidence about c93bb917"; exit 5; }

# --- capture first: if the window closes mid-run, the two-sided evidence and the re-scored rows are already banked
say "KILL_OLD_PORT=$(listening "$LANE_PORT")"
oldpid=$(listening "$LANE_PORT")
[ -n "$oldpid" ] && kill "$oldpid" 2>>"$LOG" && sleep 4
LANE_PORT=$LANE_PORT sh "$CAPS/boot-port.sh" >> "$LOG" 2>&1
say "BOOT_RC=$?"
LANE_PORT=$LANE_PORT sh "$CAPS/capture-all.sh" > /tmp/pr-capture-r2.log 2>&1
say "CAPTURE_RC=$? DONE_MARKERS=$(grep -c 'CAPTURE_DONE\|REF_TOKEN_LIVE=1' /tmp/pr-capture-r2.log)"
say "LEG_LINE_COUNTS contract=$(grep -c '^RAW' "$CAPS/legs-record-permissions-contract.txt") nesting=$(grep -c '^RAW' "$CAPS/legs-record-permissions-nesting.txt") raw=$(grep -c '^RAW' "$CAPS/legs-record-permissions-raw.txt") breadth=$(grep -c '^RAW' "$CAPS/legs-core-validation-breadth.txt")"

python3 "$CAPS/summarize-legs.py" "$CAPS" > /tmp/pr-legsum-r2.txt 2>&1
say "SUMMARIZE_RC=$? EQUAL=$(grep -c '^EQUAL' /tmp/pr-legsum-r2.txt) DIFF=$(grep -c '^DIFF' /tmp/pr-legsum-r2.txt)"
grep -E '^(DIFF|SINGLE)' /tmp/pr-legsum-r2.txt | while read -r l; do say "REMAINS $l"; done
python3 "$WT/rust/parity/permissions/score-pr-shapes.py" > /tmp/pr-shapes-r2.txt 2>&1
say "SHAPES_RC=$? DATAEQUAL=$(grep -c 'DATA_EQUAL' /tmp/pr-shapes-r2.txt) DATADIFF=$(grep -c 'DATA_DIFF' /tmp/pr-shapes-r2.txt)"

# --- the pins, then the two flips that prove they bite
METADATA_PINS="metadata::api::graphql::tests::an_undeclared_variable_type_is_named_before_the_unused_variable metadata::api::graphql::tests::the_metadata_plane_still_declares_the_input_type_its_own_root_takes"
CORE_PINS="query::entry::graphql::tests::the_core_plane_names_the_unknown_variable_type_before_the_unserved_root query::entry::graphql::tests::the_core_unknown_type_error_points_at_the_type_token_rather_than_the_variable query::entry::graphql::tests::the_core_type_universe_covers_declared_input_types_not_only_scalars"

runpins() {
  local label=$1; shift
  cargo test -j 2 -p nudge-server --lib -- --exact "$@" > "/tmp/pr-pins-$label.log" 2>&1
  local rc=$?
  say "$label RC=$rc RESULTS=$(grep -c '^test result:' "/tmp/pr-pins-$label.log") FAILED=$(grep -c '^test .* FAILED' "/tmp/pr-pins-$label.log") RAN=$(grep -c '^test .* \.\.\. ok' "/tmp/pr-pins-$label.log")"
  [ "$rc" -ne 0 ] && say "$label ERROR_LINES=$(grep -c '^error' "/tmp/pr-pins-$label.log")"
  # A failure spread across modules whose panic says `VarError::NotPresent` is shell env plumbing, never
  # product code, so it is stamped apart from a real assertion red before anything is read from the rc.
  say "$label VARERROR_LINES=$(grep -c 'VarError::NotPresent' "/tmp/pr-pins-$label.log") NO_RESULT_LINE=$([ "$(grep -c '^test result:' "/tmp/pr-pins-$label.log")" = 0 ] && echo yes || echo no)"
  return $rc
}

runpins BASE $METADATA_PINS $CORE_PINS

# Each flip has to be unique in its file or the edit lands somewhere unintended and the red proves nothing.
flip() {
  local file=$1 needle=$2 repl=$3 label=$4; shift 4
  local n
  n=$(grep -c -F "$needle" "$file")
  if [ "$n" != "1" ]; then
    say "FLIP_${label}_ANCHOR=AMBIGUOUS hits=$n - not flipping, the pins stay unattributed"
    return 3
  fi
  python3 - "$file" "$needle" "$repl" <<'PY'
import sys
from pathlib import Path
p, needle, repl = Path(sys.argv[1]), sys.argv[2], sys.argv[3]
s = p.read_text(encoding="utf8")
p.write_text(s.replace(needle, repl), encoding="utf8")
PY
  say "FLIP_$label APPLIED"
  runpins "FLIP_$label" "$@"
  local rc=$?
  git -C "$WT" checkout -- "${file#$WT/}" 2>>"$LOG"
  say "FLIP_$label RESTORED red_expected=$([ "$rc" -ne 0 ] && echo yes || echo NO_PINS_DID_NOT_BITE)"
  return $rc
}

flip "$WT/rust/crates/server/src/query/entry/graphql.rs" \
  "unknown_variable_type_errors(request, &known," \
  "unknown_variable_type_errors(request, &|_: &str| false," \
  CORE $CORE_PINS
flip "$WT/rust/crates/server/src/metadata/api/graphql.rs" \
  "unknown_variable_type_errors(request, &super::selection::known_type," \
  "unknown_variable_type_errors(request, &|_: &str| false," \
  META $METADATA_PINS

say "TREE_DIRTY_RS=$(git -C "$WT" status --porcelain -- '*.rs' | wc -l | tr -d ' ')"

# --- re-score the rows from the refreshed captures and re-render the block
python3 "$WT/rust/parity/permissions/emit-permission-rows.py" --check \
  --json /tmp/pr-rows-r2.json > /tmp/pr-rows-r2.md 2>/tmp/pr-rows-r2-err.txt
say "EMIT_RC=$? $(grep '^PR_TALLY' /tmp/pr-rows-r2.md)"
python3 "$CAPS/render-rows-md.py" /tmp/pr-rows-r2.json "$WT/rust/parity/permissions/ledger-rows.md" \
  > /tmp/pr-render-r2.txt 2>&1
say "RENDER_RC=$? $(grep '^TALLY' /tmp/pr-render-r2.txt)"
python3 "$WT/rust/tools/check-ledger-grammar.py" "$WT/rust/parity/permissions/ledger-rows.md" \
  > /tmp/pr-grammar-r2.txt 2>&1
say "GRAMMAR_RC=$? $(grep '^LEDGER_GRAMMAR|' /tmp/pr-grammar-r2.txt)"

oldpid=$(listening "$LANE_PORT")
[ -n "$oldpid" ] && kill "$oldpid" 2>>"$LOG" && say "PORT_STOPPED=$oldpid"
say "ALL_DONE"
