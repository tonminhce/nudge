#!/bin/sh
# Workflow-tier lane: the INVALID_STEP_TYPE carrier legs. Same environment contract as
# run-pin-legs.sh (the lane-allowed nudge_ui_parity on the one infra Postgres, the one shared redis read
# through the sanctioned helper, NUDGE_REQUIRE_REDIS_TESTS so a missing redis fails instead of skipping).
#
# usage: sh rust/parity/workflow/run-carrier-legs.sh
set -u
RUST_DIR=$(CDPATH= cd -- "$(dirname "$0")/../.." && pwd)
REPO_DIR=$(CDPATH= cd -- "$RUST_DIR/.." && pwd)
cd "$RUST_DIR" || exit 3
command -v cargo >/dev/null 2>&1 || { echo "cargo missing from PATH"; exit 3; }

# shellcheck source=/dev/null
. tools/pg-shared.sh

DB_URL=$(nudge_pg_url nudge_ui_parity) || { echo "no pg url"; exit 3; }
REDIS_URL=$(nudge_redis_url_live) || { echo "no live redis"; exit 3; }

export NUDGE_TEST_DATABASE_URL="$DB_URL"
export TEST_REDIS_URL="$REDIS_URL"
export TEST_METADATA_REDIS_URL="$REDIS_URL"
export NUDGE_REQUIRE_REDIS_TESTS=1
export CARGO_TARGET_DIR=/tmp/nudge-target-workflow-tier

masked() {
  printf '%s' "$1" | sed -E 's#(://)[^@/]*@#\1***@#'
}

{
  echo "LANE=workflow-tier"
  echo "KIND=carrier"
  echo "DB=$(masked "$DB_URL")"
  echo "REDIS=$(masked "$REDIS_URL")"
  echo "REQUIRE_REDIS_TESTS=$NUDGE_REQUIRE_REDIS_TESTS"
  echo "TIP=$(git -C "$REPO_DIR" rev-parse --short HEAD)"
  echo "DIRTY=$(git -C "$REPO_DIR" status --porcelain | wc -l | tr -d ' ')"
  echo "GATE_HARNESS=$(pgrep -f 'test-workspac[e].sh' | wc -l | tr -d ' ')"
  echo "GATE_BATCH=$(pgrep -f 'gate-batc[h].sh' | wc -l | tr -d ' ')"
} > /tmp/wf-carrier-env.txt 2>&1
cat /tmp/wf-carrier-env.txt

run_leg() {
  name=$1
  filter=$2
  cap=${3:-1200}
  perl -e 'alarm shift @ARGV; exec @ARGV' "$cap" \
    cargo test -j 1 -p nudge-server --lib "$filter" -- --nocapture > "/tmp/wf-carrier-$name.log" 2>&1
  rc=$?
  echo "LEG=$name RC=$rc FILTER=$filter CAP=$cap"
  grep -E "^test result:" "/tmp/wf-carrier-$name.log" | tail -1 | sed 's/^/  RESULT=/'
  echo "  MATCHED=$(grep -cE '^test [^ ]+ \.\.\. ok$' "/tmp/wf-carrier-$name.log")"
  echo "  FAILED=$(grep -cE '^test [^ ]+ \.\.\. FAILED$' "/tmp/wf-carrier-$name.log")"
  grep -E "^test [^ ]+ \.\.\. FAILED$|panicked at" "/tmp/wf-carrier-$name.log" | head -8 | sed 's/^/  /'
  grep -E "^error" "/tmp/wf-carrier-$name.log" | head -4 | sed 's/^/  /'
}

run_leg carrier-codeset "workflow::runner::tests::the_carried_code" 600
run_leg carrier-keys "workflow::runner::tests::a_refused_frame" 600
run_leg carrier-unknown-type "live_step_db_tests::a_live_step_of_an_unknown_type" 900
run_leg carrier-no-type "live_step_db_tests::a_live_step_without_an_action_type" 900
run_leg mcp-refusal "live_step_db_tests::a_live_mcp_tool_step_refuses" 900
run_leg chat-refusal "live_step_db_tests::a_live_send_chat_step" 900
run_leg plan-guard "workflow::actions::tests::a_step_of_another_type" 600
run_leg tier "workflow::" 2400
