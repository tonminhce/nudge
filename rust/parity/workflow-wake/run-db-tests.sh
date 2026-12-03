#!/bin/sh
# Behavioural leg for the WAIT/wake-up pins (#220/#222).
# Env comes from /tmp/ww-test.env (DSN only, never committed).
# Each leg prints an rc marker and the "running N tests" line so a vacuous pass is visible.

set -u
WT=/Users/tonminh-mac/Documents/GitHub/nudge/.worktrees/workflow-wake
cd "$WT/rust" || exit 1
. /tmp/ww-test.env
export NUDGE_TEST_DATABASE_URL
export TEST_REDIS_URL=redis://127.0.0.1:6379/9
export TEST_METADATA_REDIS_URL=redis://127.0.0.1:6380/15
export NUDGE_REQUIRE_REDIS_TESTS=1

cargo test -j 2 -p nudge-server --lib -- workflow::wake::db_tests > /tmp/ww-db-tests.log 2>&1
echo "DBTEST_RC=$?"
grep -E "^running|^test result|panicked at" /tmp/ww-db-tests.log | head -8
