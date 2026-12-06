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

[ -f "$LOG" ] && cp "$LOG" /tmp/pr-verify.prev.log
: > "$LOG"
say() { printf '%s %s\n' "$(date -u +%H:%M:%S)" "$*" | tee -a "$LOG"; }

listening() { lsof -nP -iTCP:"$1" -sTCP:LISTEN -t 2>/dev/null | head -1; }

# One driver may flip these files at a time: two copies would restore over each other's edits and every
# later red would be unattributable. The lock names its holder so a dead one is visible, not silently reused.
LOCK=/tmp/pr-lane/verify.lock
if [ -f "$LOCK" ] && kill -0 "$(cat "$LOCK" 2>/dev/null)" 2>/dev/null; then
  say "ABORT another verify driver holds the lock pid=$(cat "$LOCK")"
  exit 7
fi
mkdir -p /tmp/pr-lane
printf '%s\n' "$$" > "$LOCK"
trap 'rm -f "$LOCK"' EXIT

say "WAIT_START port=$LANE_PORT pid=$$"
polls=0
while :; do
  gate=$(pgrep -f 'gate-batc[h].sh' | wc -l | tr -d ' ')
  harness=$(pgrep -f 'test-workspac[e].sh' | wc -l | tr -d ' ')
  # An orphaned canonical test binary is the case a harness-only check misses: the wrapper can die and leave
  # the `nudge_server` test process owning `nudge_workspace_test`. Measured on this lane - the refusal fired on
  # this count alone while `harness=0`.
  canon=$(pgrep -f 'debug/deps/nudge_server' | wc -l | tr -d ' ')
  marker=absent; [ -f /tmp/nudge-harness-live ] && marker=present
  # A peer session works this same worktree. The driver kills the lane port and rewrites the capture files, so
  # it waits for a moment when no capture is in flight rather than banking a half-written artifact.
  captures=$(pgrep -f 'capture-al[l].sh|capture-pr-frames|summarize-leg[s]' | wc -l | tr -d ' ')
  # The floor is one GiB, not six: measured on this box while a batch ran, usable is ~4 GiB (16 KiB pages), so a
  # six-GiB requirement is a window that cannot open and the lane never measures anything. What actually protects
  # the gate is the harness check above plus `JOBS=1` while a gate leg is live.
  # `df` is DISK. Read this way the floor was `avail_gib=85` on a 16 GiB machine and never bit, which is the
  # exact hole that let concurrent lane builds OOM a gate harness. macOS `vm_stat` counts end with a period and
  # this box pages at 16 KiB, so both the strip and the page size are load-bearing; the page size is printed so
  # a future reader can tell a real figure from a mis-scaled one.
  mem=$(python3 -c '
import os, re, subprocess
o = subprocess.run(["vm_stat"], capture_output=True, text=True).stdout
pg = os.sysconf("SC_PAGE_SIZE")
def g(k):
    m = re.search(k + r":\s+([0-9]+)", o)
    return float(m.group(1)) if m else 0.0
print(int((g("Pages free") + g("Pages inactive") + g("Pages speculative")) * pg / 1073741824), pg)' 2>/dev/null || echo "0 0")
  set -- $mem; avail=${1:-0}; page_bytes=${2:-0}
  disk=$(df -k /Users/tonminh-mac | awk 'NR==2{print int($4/1048576)}')
  docker_rc=1; docker info >/dev/null 2>&1 && docker_rc=0
  say "POLL gate=$gate harness=$harness canonical_binary=$canon live_marker=$marker captures_in_flight=$captures usable_gib=$avail page_bytes=$page_bytes disk_gib=$disk docker_rc=$docker_rc pg=$(listening 5432) ref=$(listening 3001)"
  # The condition the brief actually sets is the HARNESS leg (it owns port 3040 and `nudge_workspace_test`), not
  # the whole batch: a batch runs clippy legs for many minutes with no harness live, and a gate-wide hold made
  # this lane unrunnable for the length of a batch. `canonical_binary` and the live marker are checked because an
  # orphaned test binary keeps owning the harness database after its wrapper dies - measured on this lane.
  if [ "$harness" -eq 0 ] && [ "$canon" -eq 0 ] && [ "$captures" -eq 0 ] && [ "$marker" = absent ] \
     && [ "$avail" -ge 1 ] \
     && [ "$docker_rc" -eq 0 ] && [ -n "$(listening 5432)" ] && [ -n "$(listening 3001)" ]; then
    say "WINDOW_OPEN usable_gib=$avail page_bytes=$page_bytes gate_legs_still_running=$gate"
    # A gate batch still on the box means its legs want the cores: build low-footprint beside it.
    [ "$gate" -gt 0 ] && JOBS=1 || JOBS=2
    break
  fi
  polls=$((polls + 1))
  if [ "$polls" -ge 150 ]; then
    say "ABORT WINDOW_TIMEOUT polls=$polls gate=$gate harness=$harness canonical_binary=$canon marker=$marker avail=$avail docker=$docker_rc pg=$(listening 5432) ref=$(listening 3001)"
    exit 6
  fi
  sleep 60
done

cd "$WT/rust" || { say "ABORT no_worktree"; exit 2; }
command -v cargo >/dev/null 2>&1 || { say "ABORT nocargo"; exit 3; }
command -v python3 lsof df >/dev/null 2>&1 || { say "ABORT notoolsonpath"; exit 3; }

cargo build -j "$JOBS" -p nudge-server --bin nudge-server >> "$LOG" 2>&1
build_rc=$?
say "BUILD_RC=$build_rc JOBS=$JOBS WORK_REV=$(git -C "$WT" rev-parse --short HEAD)"
# A failed build leaves the PRE-FIX binary sitting in the target dir and `boot-port.sh` only proves the file is
# executable, so every frame captured after that would read as a post-fix answer while naming the old rule set.
[ "$build_rc" -eq 0 ] || { say "ABORT build_failed rc=$build_rc - the stale binary must not be captured"; exit 5; }
BIN=/tmp/nudge-target-permissions-parity/debug/nudge-server
fix_epoch=$(git -C "$WT" log -1 --format=%ct HEAD 2>/dev/null || echo 0)
bin_epoch=$(stat -f %m "$BIN" 2>/dev/null || echo 0)
say "BIN_EPOCH=$bin_epoch FIX_EPOCH=$fix_epoch BINARY_CONTAINS_FIX=$([ "$bin_epoch" -gt "$fix_epoch" ] && echo yes || echo NO)"
[ "$bin_epoch" -gt "$fix_epoch" ] || { say "ABORT binary_older_than_the_fix - a capture here is not evidence about the tree at $(git -C "$WT" rev-parse --short HEAD)"; exit 5; }

# --- capture first: if the window closes mid-run, the two-sided evidence and the re-scored rows are already banked
say "KILL_OLD_PORT=$(listening "$LANE_PORT")"
oldpid=$(listening "$LANE_PORT")
[ -n "$oldpid" ] && kill "$oldpid" 2>>"$LOG" && sleep 4
LANE_PORT=$LANE_PORT sh "$CAPS/boot-port.sh" >> "$LOG" 2>&1
say "BOOT_RC=$?"
LANE_PORT=$LANE_PORT sh "$CAPS/capture-all.sh" > /tmp/pr-capture-r2.log 2>&1
say "CAPTURE_RC=$? DONE_MARKERS=$(grep -c 'CAPTURE_DONE\|REF_TOKEN_LIVE=1' /tmp/pr-capture-r2.log)"
# The universe legs have to be re-measured in the SAME window as every other frame: PR-119 is a claim about the
# name list this build ships, and an artifact left from the pre-fix binary scores the regression as if it were
# still current. `capture-universe-legs.sh` refuses a run whose reference token answers nothing countable.
LANE_PORT=$LANE_PORT sh "$CAPS/capture-universe-legs.sh" >> "$LOG" 2>&1
say "UNIVERSE_RC=$? legs=$(grep -c '^LEG ' "$CAPS/legs-universe.txt") agree=$(grep -c ' -> AGREE$' "$CAPS/legs-universe.txt") diverge=$(grep -c ' -> DIVERGE$' "$CAPS/legs-universe.txt")"
say "LEG_LINE_COUNTS contract=$(grep -c '^RAW' "$CAPS/legs-record-permissions-contract.txt") nesting=$(grep -c '^RAW' "$CAPS/legs-record-permissions-nesting.txt") raw=$(grep -c '^RAW' "$CAPS/legs-record-permissions-raw.txt") breadth=$(grep -c '^RAW' "$CAPS/legs-core-validation-breadth.txt")"

python3 "$CAPS/summarize-legs.py" "$CAPS" > /tmp/pr-legsum-r2.txt 2>&1
say "SUMMARIZE_RC=$? EQUAL=$(grep -c '^EQUAL' /tmp/pr-legsum-r2.txt) DIFF=$(grep -c '^DIFF' /tmp/pr-legsum-r2.txt)"
grep -E '^(DIFF|SINGLE)' /tmp/pr-legsum-r2.txt | while read -r l; do say "REMAINS $l"; done
python3 "$WT/rust/parity/permissions/score-pr-shapes.py" > /tmp/pr-shapes-r2.txt 2>&1
say "SHAPES_RC=$? DATAEQUAL=$(grep -c 'DATA_EQUAL' /tmp/pr-shapes-r2.txt) DATADIFF=$(grep -c 'DATA_DIFF' /tmp/pr-shapes-r2.txt)"

# A live pass is only honest when the port actually answers. `000` is the connect-failure code, and a proxy port
# that LISTENs but never answers produced a run whose CEILING rows read as verdicts; that is why the probe is a
# request and not `lsof`.
LIVE_FLAG=
if command -v curl >/dev/null 2>&1; then
  code=$(curl -s -o /dev/null -w '%{http_code}' -X POST "http://127.0.0.1:$LANE_PORT/graphql" \
         -H 'content-type: application/json' -d '{"query":"{ __typename }"}' 2>/dev/null || echo 000)
  [ "$code" != "000" ] && LIVE_FLAG=--live
  say "PORT_PROBE http=$code LIVE_FLAG=${LIVE_FLAG:-offline-refused}"
else
  say "PORT_PROBE=nocurl LIVE_FLAG=offline"
fi

# --- the pins, then the two flips that prove they bite
# `--live` alone does not make the enforcement legs ask: the emitter reads the port it drives through
# NUDGE_PORT_ORIGIN (emit-permission-rows.py:1540) and its token from NUDGE_PORT_TOKEN_FILE. Without them the
# row-level and field legs score CEILING with "NUDGE_PORT_ORIGIN is unset" while the run still prints
# `live=1` - which is how a green-looking pass loses a whole family's readings. Same names the batch instrument
# exports (measure-batch-ledger.sh:170).
export NUDGE_PORT_ORIGIN="http://127.0.0.1:$LANE_PORT"
export NUDGE_PORT_TOKEN_FILE="${LANE_PORT_TOKEN:-/tmp/pr-lane/port-token.json}"
say "LIVE_ENV origin=$NUDGE_PORT_ORIGIN token=$NUDGE_PORT_TOKEN_FILE token_present=$([ -f "$NUDGE_PORT_TOKEN_FILE" ] && echo yes || echo NO)"
METADATA_PINS="metadata::api::graphql::tests::an_undeclared_variable_type_is_named_before_the_unused_variable metadata::api::graphql::tests::the_metadata_plane_still_declares_the_input_type_its_own_root_takes"
CONTROL_PIN=query::entry::graphql::tests::a_served_workspace_root_reports_no_unknown_variable_type
CORE_PINS="query::entry::graphql::tests::the_core_plane_names_the_unknown_variable_type_before_the_unserved_root query::entry::graphql::tests::the_core_unknown_type_error_points_at_the_type_token_rather_than_the_variable query::entry::graphql::tests::the_core_plane_names_a_workspace_input_type_as_unknown query::entry::graphql::tests::the_core_variable_type_universe_is_the_measured_names_and_not_the_declared_schema $CONTROL_PIN"

runpins() {
  local label=$1; shift
  # A harness leg that starts while this lane waits on its compile owns the database the db-backed pins read, so
  # a red after that is an environment event. The leg is skipped and stamped, never scored.
  local h; h=$(pgrep -f 'test-workspac[e].sh' | wc -l | tr -d ' ')
  if [ "$h" -ne 0 ]; then
    say "$label SKIPPED_HARNESS_LIVE=$h - no verdict from this leg"
    return 9
  fi
  cargo test -j "$JOBS" -p nudge-server --lib -- --exact "$@" > "/tmp/pr-pins-$label.log" 2>&1
  local rc=$?
  say "$label RC=$rc RESULTS=$(grep -c '^test result:' "/tmp/pr-pins-$label.log") FAILED=$(grep -c '^test .* \.\.\. FAILED$' "/tmp/pr-pins-$label.log") RAN=$(grep -c '^test .* \.\.\. ok' "/tmp/pr-pins-$label.log")"
  [ "$rc" -ne 0 ] && say "$label ERROR_LINES=$(grep -c '^error' "/tmp/pr-pins-$label.log")"
  # A failure spread across modules whose panic says `VarError::NotPresent` is shell env plumbing, never
  # product code, so it is stamped apart from a real assertion red before anything is read from the rc.
  say "$label VARERROR_LINES=$(grep -c 'VarError::NotPresent' "/tmp/pr-pins-$label.log") NO_RESULT_LINE=$([ "$(grep -c '^test result:' "/tmp/pr-pins-$label.log")" = 0 ] && echo yes || echo no)"
  return $rc
}

runpins BASE $METADATA_PINS $CORE_PINS

# Each flip has to be unique in its file or the edit lands somewhere unintended and the red proves nothing.
#
# Restore is by byte copy of the pre-flip file, NOT `git checkout --`: HEAD carries c93bb917 but the working
# tree carries uncommitted refinement on top of it (the control pin and the served-root narrowing in
# query/entry/graphql.rs). A checkout restores the committed content and silently destroys that work - and the
# sha pair below is what proves the copy came back, since a truncated write would still exit 0.
flip() {
  local file=$1 needle=$2 repl=$3 label=$4; shift 4
  local n snap before after
  n=$(grep -c -F "$needle" "$file")
  if [ "$n" != "1" ]; then
    say "FLIP_${label}_ANCHOR=AMBIGUOUS hits=$n - not flipping, the pins stay unattributed"
    return 3
  fi
  snap=/tmp/pr-lane/flip-$label.snap
  cp "$file" "$snap" || { say "FLIP_${label}_SNAPSHOT=FAILED"; return 4; }
  before=$(shasum "$file" | awk '{print $1}')
  python3 - "$file" "$needle" "$repl" <<'PY'
import sys
from pathlib import Path
p, needle, repl = Path(sys.argv[1]), sys.argv[2], sys.argv[3]
s = p.read_text(encoding="utf8")
assert s.count(needle) == 1, "anchor lost between the count and the write"
p.write_text(s.replace(needle, repl), encoding="utf8")
PY
  say "FLIP_$label APPLIED anchor_hits=$n"
  runpins "FLIP_$label" "$@"
  local rc=$?
  cp "$snap" "$file"
  after=$(shasum "$file" | awk '{print $1}')
  local bite; if [ "$rc" -eq 9 ]; then bite=SKIPPED; elif [ "$rc" -ne 0 ]; then bite=yes; else bite=NO_PINS_DID_NOT_BITE; fi
  say "FLIP_$label RESTORED sha_match=$([ "$before" = "$after" ] && echo yes || echo "NO before=$before after=$after") red_expected=$bite leg_rc=$rc"
  rm -f "$snap"
  return $rc
}

# The working tree carries uncommitted product work (the control pin plus the served-root narrowing). Its
# fingerprint is taken before the first flip and compared after the last one, because a restore that lands
# the committed content instead would still print RESTORED and still exit 0.
PRE_UNCOMMITTED_SHA=$(git -C "$WT" diff HEAD -- '*.rs' | shasum | awk '{print $1}')
say "PRE_UNCOMMITTED_RS_SHA=$PRE_UNCOMMITTED_SHA lines=$(git -C "$WT" diff HEAD -- '*.rs' | grep -c '^+[^\+]')"

# Polarity matters and was wrong here before: the helper's argument is `is_known_type`, and it skips the
# types it is told are known. Passing a predicate that says "nothing is known" ADDS errors, so the ordering
# pins stayed green and the flip proved nothing. Suppressing the pass is the predicate that says "everything
# is known"; the blind predicate is kept because it is the only flip that bites the type-universe pin.
ORDER_PINS="query::entry::graphql::tests::the_core_plane_names_the_unknown_variable_type_before_the_unserved_root query::entry::graphql::tests::the_core_unknown_type_error_points_at_the_type_token_rather_than_the_variable query::entry::graphql::tests::the_core_plane_names_a_workspace_input_type_as_unknown"

# The core predicate is now a constant list, so the flip edits the predicate rather than a call argument.
flip "$WT/rust/crates/server/src/query/entry/graphql.rs" \
  "|name: &str| CORE_VARIABLE_TYPE_NAMES.contains(&name);" \
  "|_: &str| true;" \
  CORE_SUPPRESS $ORDER_PINS
flip "$WT/rust/crates/server/src/query/entry/graphql.rs" \
  "|name: &str| CORE_VARIABLE_TYPE_NAMES.contains(&name);" \
  "|_: &str| false;" \
  CORE_BLIND query::entry::graphql::tests::the_core_variable_type_universe_is_the_measured_names_and_not_the_declared_schema
flip "$WT/rust/crates/server/src/metadata/api/graphql.rs" \
  "unknown_variable_type_errors(request, &super::selection::known_type," \
  "unknown_variable_type_errors(request, &|_: &str| true," \
  META_SUPPRESS $METADATA_PINS
# The location leg is a separate claim: a pin that names the type token's column is only load-bearing if
# removing that attribute changes the answer, so the attribute is deleted rather than the whole pass.
flip "$WT/rust/crates/server/src/metadata/api/graphql.rs" \
  "Some((definition.type_line, definition.type_column))" \
  "None" \
  META_LOCATION query::entry::graphql::tests::the_core_unknown_type_error_points_at_the_type_token_rather_than_the_variable

POST_UNCOMMITTED_SHA=$(git -C "$WT" diff HEAD -- '*.rs' | shasum | awk '{print $1}')
say "UNCOMMITTED_WORK_INTACT=$([ "$PRE_UNCOMMITTED_SHA" = "$POST_UNCOMMITTED_SHA" ] && echo yes || echo "NO pre=$PRE_UNCOMMITTED_SHA post=$POST_UNCOMMITTED_SHA")"
say "TREE_DIRTY_RS=$(git -C "$WT" status --porcelain -- '*.rs' | wc -l | tr -d ' ')"

# --- re-score the rows from the refreshed captures and re-render the block
python3 "$WT/rust/parity/permissions/emit-permission-rows.py" --check $LIVE_FLAG \
  --json /tmp/pr-rows-r2.json > /tmp/pr-rows-r2.md 2>/tmp/pr-rows-r2-err.txt
say "EMIT_RC=$? $(grep '^PR_TALLY' /tmp/pr-rows-r2.md)"
# The stamps that say WHETHER the live legs actually asked, printed with the count of rows this pass lost against
# the tracked file. A `PR_TALLY` line alone hid the fact that a whole family went CEILING because no origin was set.
say "EMIT_CEILINGED_ROWS=$(grep -c '^PR_CEILINGED' /tmp/pr-rows-r2-err.txt)"
grep -E '^PR_LIVE |^PR_RLS |^PR_RLS_ABORTED=|^PR_RLS_RUN_FAILED=|^PR_FIELD ' /tmp/pr-rows-r2-err.txt | while read -r l; do say "LIVE_STAMP $l"; done
if [ "$LIVE_FLAG" != "--live" ]; then
  # An offline pass cannot improve the tracked rows - it can only replace measured states with CEILINGs, which is
  # the exact artifact the coordinator was handed. Keep the measurement, print the reason, render nothing.
  say "RENDER_SKIPPED_OFFLINE=1 - tracked ledger-rows.md left at its last live reading"
else
python3 "$CAPS/render-rows-md.py" /tmp/pr-rows-r2.json "$WT/rust/parity/permissions/ledger-rows.md" \
  > /tmp/pr-render-r2.txt 2>&1
say "RENDER_RC=$? $(grep '^TALLY' /tmp/pr-render-r2.txt)"
fi
python3 "$WT/rust/tools/check-ledger-grammar.py" "$WT/rust/parity/permissions/ledger-rows.md" \
  > /tmp/pr-grammar-r2.txt 2>&1
say "GRAMMAR_RC=$? $(grep '^LEDGER_GRAMMAR|' /tmp/pr-grammar-r2.txt)"

oldpid=$(listening "$LANE_PORT")
[ -n "$oldpid" ] && kill "$oldpid" 2>>"$LOG" && say "PORT_STOPPED=$oldpid"
say "ALL_DONE"
