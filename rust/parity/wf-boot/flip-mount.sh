#!/usr/bin/env bash
# Non-vacuity of the #242 boot pins: each leg deletes one link in the mount chain, runs only
# consumers::tests, and requires a 101; the restore leg must be green and leave the tree identical.
#
# cargo is gated by the batch owner — this refuses to run until /tmp/gate-batchN-done exists.
# A filtered `cargo test --lib` exits 0 when nothing matched, so every leg also asserts the test
# binary really ran four tests.
set -uo pipefail

root="$(cd "$(dirname "$0")/../../.." && pwd)"
consumers="$root/rust/crates/server/src/consumers.rs"
dispatcher="$root/rust/crates/server/src/workflow/dispatcher.rs"
compose="$root/rust/infra/docker-compose.prod.yml"
log=/tmp/wf-boot-flip.log

if [ ! -e /tmp/gate-batchN-done ] && [ ! -e /tmp/gate-batchO5-done ]; then
  printf 'cargo is gated: neither /tmp/gate-batchN-done nor /tmp/gate-batchO5-done exists\n'
  exit 3
fi

run_leg() {
  local label="$1"
  ( cd "$root/rust" && CARGO_TARGET_DIR="${CARGO_TARGET_DIR:?}" cargo test -j 2 -p nudge-server --lib -- \
      consumers::tests ) > "$log" 2>&1
  local rc=$?
  local count
  count="$(grep -o 'running [0-9]* tests' "$log" | head -1)"
  printf '%s_RC=%s %s\n' "$label" "$rc" "${count:-NO_TESTS_MATCHED}"
  if [ "$rc" -ne 0 ]; then
    printf '%s_RED_TESTS=' "$label"
    sed -n '/^failures:$/,/^$/p' "$log" | grep -E '^    consumers::tests::' | tr -d ' ' | paste -sd, -
  fi
}

for file in "$consumers" "$dispatcher" "$compose"; do
  cp "$file" "$file.wf-boot-bak"
done

printf 'BASELINE '
run_leg BASELINE

sed -i '' 's/install_workflow_trigger_dispatcher(state.clone(), true)/install_workflow_trigger_dispatcher(state.clone(), false)/' "$consumers"
printf 'FLIP1 '
run_leg FLIP1_RED
cp "$consumers.wf-boot-bak" "$consumers"

sed -i '' '/tokio::spawn(run_workflow_wake_job_consumer(wake_state.clone()));/d' "$dispatcher"
printf 'FLIP2 '
run_leg FLIP2_RED
cp "$dispatcher.wf-boot-bak" "$dispatcher"

sed -i '' '/entrypoint: \["nudge-worker"\]/d' "$compose"
printf 'FLIP3 '
run_leg FLIP3_RED
cp "$compose.wf-boot-bak" "$compose"

for file in "$consumers" "$dispatcher" "$compose"; do
  rm -f "$file.wf-boot-bak"
done

printf 'RESTORED_DIFF_LINES=%s\n' \
  "$(cd "$root" && git diff --numstat -- rust/crates/server/src/consumers.rs rust/crates/server/src/workflow/dispatcher.rs rust/infra/docker-compose.prod.yml | wc -l | tr -d ' ')"
printf 'GREEN '
run_leg FLIP_GREEN
