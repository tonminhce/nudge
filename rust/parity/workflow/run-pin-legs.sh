#!/bin/sh
# Workflow-tier lane runner: executes the D1/D2 pin leg sets and stamps each with the environment
# it actually ran under. The database is the lane-allowed nudge_ui_parity on the one infra Postgres,
# and the redis is the one shared infra-redis-1 read through the sanctioned helper rather than a
# literal port. NUDGE_REQUIRE_REDIS_TESTS makes a missing redis fail instead of silently skipping.
#
# usage: sh rust/parity/workflow/run-pin-legs.sh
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
  echo "DB=$(masked "$DB_URL")"
  echo "REDIS=$(masked "$REDIS_URL")"
  echo "REQUIRE_REDIS_TESTS=$NUDGE_REQUIRE_REDIS_TESTS"
  echo "TIP=$(git -C "$REPO_DIR" rev-parse --short HEAD)"
  echo "DIRTY=$(git -C "$REPO_DIR" status --porcelain | wc -l | tr -d ' ')"
  echo "GATE_HARNESS=$(pgrep -f 'test-workspac[e].sh' | wc -l | tr -d ' ')"
  echo "GATE_BATCH=$(pgrep -f 'gate-batc[h].sh' | wc -l | tr -d ' ')"
} > /tmp/wf-tier-env.txt 2>&1
cat /tmp/wf-tier-env.txt

run_leg() {
  name=$1
  filter=$2
  cap=${3:-1200}
  # macOS has no timeout(1); perl's alarm + exec bounds one leg so a hung db_test cannot hold the lane.
  perl -e 'alarm shift @ARGV; exec @ARGV' "$cap" \
    cargo test -j 1 -p nudge-server --lib "$filter" -- --nocapture > "/tmp/wf-tier-$name.log" 2>&1
  rc=$?
  echo "LEG=$name RC=$rc FILTER=$filter CAP=$cap"
  grep -E "^test result:" "/tmp/wf-tier-$name.log" | tail -1 | sed 's/^/  RESULT=/'
  echo "  MATCHED=$(grep -cE '^test [^ ]+ \.\.\. ok$' "/tmp/wf-tier-$name.log")"
  echo "  FAILED=$(grep -cE '^test [^ ]+ \.\.\. FAILED$' "/tmp/wf-tier-$name.log")"
  grep -E "^test [^ ]+ \.\.\. FAILED$|panicked at" "/tmp/wf-tier-$name.log" | head -8 | sed 's/^/  /'
  grep -E "^error" "/tmp/wf-tier-$name.log" | head -4 | sed 's/^/  /'
}

run_leg matrix "workflow::filter::tests::the_" 600
run_leg variable "workflow::variable::tests" 600
run_leg mcp-refusal "live_step_db_tests::a_live_mcp_tool_step_refuses" 900
run_leg chat-refusal "live_step_db_tests::a_live_send_chat_step" 900
run_leg tier "workflow::" 2400
