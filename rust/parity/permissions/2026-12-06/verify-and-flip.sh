#!/bin/bash
# Verify the committed variable-type validation fix, then prove the new pins are not vacuous.
# Written while the environment was down so it can run in one unattended pass when it returns.
#
# Rules honoured here: never rust/target, never test-workspace.sh, never nudge_workspace_test, and no
# nudge-server test binary while a canonical harness leg is live (the leg recreates that database under us).
# Each leg prints its own rc marker; a leg with no "test result:" line is a COMPILE failure, not a verdict.
set +e
WT=/Users/tonminh-mac/Documents/GitHub/nudge/.worktrees/permissions-parity
LOG=/tmp/pr-lane/verify.log
export CARGO_TARGET_DIR=/tmp/nudge-target-permissions-parity
[ -f /tmp/pr-lane.env ] && . /tmp/pr-lane.env

{
  date -u +%FT%TZ
  echo "USABLE_GIB=$(python3 -c 'import subprocess
v=subprocess.run(["vm_stat"],capture_output=True,text=True).stdout
p={}
for line in v.splitlines():
    if ":" in line:
        k,_,t=line.partition(":")
        t=t.strip().rstrip(".").split()
        if t and t[0].isdigit(): p[k.strip()]=int(t[0])
print(round((p.get("Pages free",0)+p.get("Pages speculative",0)+p.get("Pages inactive",0))*16384/2**30,2))')"
  echo "BUILDS_RUNNING=$(pgrep -x cargo | wc -l | tr -d ' ')/$(pgrep -x rustc | wc -l | tr -d ' ')"

  # Hard gate: a live canonical harness (or an orphaned leg still writing its log) takes the shared
  # database and the canonical target away from anything else in this crate.
  LIVE=$(pgrep -f 'test-workspac[e].sh' | tr '\n' ' ')
  GATE=$(pgrep -f 'gate-batc[h]' | tr '\n' ' ')
  CANON=$(pgrep -f 'nudge/rust/target/debug/deps/nudge_server' | tr '\n' ' ')
  echo "LIVE_HARNESS=${LIVE:-none} GATE_WRAPPER=${GATE:-none} CANONICAL_TEST_BINARY=${CANON:-none}"
  if [ -n "$LIVE" ] || [ -n "$GATE" ] || [ -n "$CANON" ]; then echo "ABORT=gate-or-orphaned-leg-live"; exit 9; fi
  DB=$(lsof -nP -iTCP:5432 -sTCP:LISTEN -t | head -1)
  RED=$(lsof -nP -iTCP:6379 -sTCP:LISTEN -t | head -1)
  echo "DB_LISTENER=${DB:-down} REDIS_LISTENER=${RED:-down}"
  [ -z "$DB" ] && { echo "ABORT=no-postgres"; exit 9; }

  cd "$WT/rust" || exit 9

  echo "--- build leg ---"
  cargo build -j 1 -p nudge-server 2>&1 | tail -25
  echo "BUILD_RC=${PIPESTATUS[0]}"

  # BASE leg: the pins as committed. All must be green.
  echo "--- base leg (expect all green) ---"
  cargo test -j 1 -p nudge-server --lib -- --exact \
    metadata::api::graphql::tests::an_undeclared_variable_type_is_named_before_the_unused_variable \
    metadata::api::graphql::tests::the_metadata_plane_still_declares_the_input_type_its_own_root_takes \
    query::entry::graphql::tests::the_core_plane_names_the_unknown_variable_type_before_the_unserved_root \
    query::entry::graphql::tests::the_core_unknown_type_error_points_at_the_type_token_rather_than_the_variable \
    query::entry::graphql::tests::the_core_type_universe_covers_declared_input_types_not_only_scalars \
    2>&1 | tail -30
  echo "BASE_RC=${PIPESTATUS[0]}"

  # NEIGHBOURS: every pre-existing unit pin in the two modules I edited, so a reordered error sequence or a
  # changed helper signature shows up here. Prefixed by ::tests on purpose - the loose word "variable" also
  # matches db_tests legs, and those want the gate's shared database.
  echo "--- neighbour leg (expect all green) ---"
  cargo test -j 1 -p nudge-server --lib -- metadata::api::graphql::tests 2>&1 | tail -20
  echo "NEIGHBOUR_METADATA_RC=${PIPESTATUS[0]}"
  cargo test -j 1 -p nudge-server --lib -- query::entry::graphql::tests 2>&1 | tail -20
  echo "NEIGHBOUR_CORE_RC=${PIPESTATUS[0]}"

  # FLIP: silence the unknown-type pass on the core plane only. The two core pins must go red; if they stay
  # green the fix never ran and the base leg proves nothing.
  echo "--- flip f1: core unknown-type pass removed ---"
  python3 - <<'PY'
import pathlib
p = pathlib.Path("crates/server/src/query/entry/graphql.rs")
s = p.read_text()
old = "    let type_errors = unknown_variable_type_errors(request, &known, &candidates);"
assert s.count(old) == 1, "anchor missing - flip not applied"
p.write_text(s.replace(old, "    let type_errors: Vec<GraphQlError> = Vec::new();"))
print("FLIP_APPLIED=1")
PY
  cargo test -j 1 -p nudge-server --lib -- --exact \
    query::entry::graphql::tests::the_core_plane_names_the_unknown_variable_type_before_the_unserved_root \
    query::entry::graphql::tests::the_core_unknown_type_error_points_at_the_type_token_rather_than_the_variable \
    2>&1 | tail -25
  echo "FLIP_F1_RC=${PIPESTATUS[0]} (101 = the flip bit)"
  git -C "$WT" checkout HEAD -- rust/crates/server/src/query/entry/graphql.rs
  echo "RESTORED=$(git -C "$WT" status --porcelain rust/crates/server/src/query/entry/graphql.rs | wc -l | tr -d ' ')"

  # FLIP f2: same removal on the metadata plane - proves the two metadata pins are load-bearing too.
  echo "--- flip f2: metadata unknown-type pass removed ---"
  python3 - <<'PY'
import pathlib
p = pathlib.Path("crates/server/src/metadata/api/graphql.rs")
s = p.read_text()
old = "    let mut errors = unknown_variable_type_errors(request, &super::selection::known_type, &|| {"
assert s.count(old) == 1, "anchor missing - flip not applied"
new = ("    let mut errors: Vec<GraphQlError> = Vec::new();\n"
       "    if false { unknown_variable_type_errors(request, &super::selection::known_type, &|| {")
s = s.replace(old, new, 1)
# close the dead block: the original call ends with "});" on its own line after the two argument lines.
s = s.replace("        super::selection::known_type_names().into_iter().map(str::to_string).collect()\n    });",
              "        super::selection::known_type_names().into_iter().map(str::to_string).collect()\n    }); }", 1)
p.write_text(s)
print("FLIP_APPLIED=1")
PY
  cargo test -j 1 -p nudge-server --lib -- --exact \
    metadata::api::graphql::tests::an_undeclared_variable_type_is_named_before_the_unused_variable \
    2>&1 | tail -25
  echo "FLIP_F2_RC=${PIPESTATUS[0]} (101 = the flip bit)"
  git -C "$WT" checkout HEAD -- rust/crates/server/src/metadata/api/graphql.rs
  echo "WORKTREE_DIRTY_AFTER_FLIPS=$(git -C "$WT" status --porcelain | wc -l | tr -d ' ')"
  echo "VERIFY_DONE $(date -u +%FT%TZ)"
} >> "$LOG" 2>&1
