#!/bin/bash
# Non-vacuity proof for the workflow stale-run recovery sweep: weaken the keyset predicate in the
# product SQL and show the pinned test goes red, then restore byte-exact and show it goes green.
set -u
WT="${WF_RECOVERY_WORKTREE:-/Users/tonminh-mac/Documents/GitHub/nudge/.worktrees/wf-recovery}"
FILE="$WT/rust/crates/server/src/workflow/repository.rs"
SNAP=/tmp/wf-recovery-flip-snapshot.rs
export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-/tmp/nudge-target-core-workflows}"
export CARGO_INCREMENTAL=0
export CARGO_PROFILE_DEV_DEBUG=0
export NUDGE_REQUIRE_REDIS_TESTS=1
export NUDGE_TEST_DATABASE_URL="${NUDGE_TEST_DATABASE_URL:-postgres://postgres:postgres@127.0.0.1:5444/nudge_cw_test_main}"
export TEST_REDIS_URL="${TEST_REDIS_URL:-redis://127.0.0.1:6379/9}"
export TEST_METADATA_REDIS_URL="${TEST_METADATA_REDIS_URL:-redis://127.0.0.1:6380/15}"
REC=workflow::repository::db_tests::only_a_stale_open_run_is_offered_for_recovery

[ -s "$FILE" ] || { echo "MISSING_TARGET_FILE"; exit 1; }
/bin/cp "$FILE" "$SNAP"
echo "SNAPSHOT_MD5=$(/sbin/md5 -q "$SNAP")"

/usr/bin/perl -0pi -e 's/AND \(\$2::uuid IS NULL OR id > \$2\)/AND (\$2::uuid IS NULL OR id >= \$2)/' "$FILE"
FLIP_LINES="$(/usr/bin/grep -c 'id >= \$2' "$FILE")"
echo "FLIP_LINES=$FLIP_LINES"
if [ "$FLIP_LINES" != "1" ]; then
  /bin/cp "$SNAP" "$FILE"
  echo "FLIP_NOT_APPLIED=$FLIP_LINES"
  exit 1
fi

cd "$WT/rust" || exit 1
cargo test -j 2 -p nudge-server --lib -- --test-threads=1 "$REC" > /tmp/wf-recovery-flip-red.log 2>&1
echo "FLIP_RED_RC=$?"
/usr/bin/grep -hoE '^running [0-9]+ test' /tmp/wf-recovery-flip-red.log | /usr/bin/grep -hoE '[0-9]+' | /usr/bin/head -1 | /usr/bin/sed 's/^/FLIP_RED_MATCHED=/'
/usr/bin/grep -E '^(running [0-9]+ test|test result:|.*must terminate on its own cursor.*)' /tmp/wf-recovery-flip-red.log | /usr/bin/head -6

/bin/cp "$SNAP" "$FILE"
/usr/bin/cmp "$FILE" "$SNAP"
echo "ARM_RESTORED=$? RESTORE_MD5=$(/sbin/md5 -q "$FILE")"

cargo test -j 2 -p nudge-server --lib -- --test-threads=1 "$REC" > /tmp/wf-recovery-flip-green.log 2>&1
echo "FLIP_GREEN_RC=$?"
/usr/bin/grep -hoE '^running [0-9]+ test' /tmp/wf-recovery-flip-green.log | /usr/bin/grep -hoE '[0-9]+' | /usr/bin/head -1 | /usr/bin/sed 's/^/FLIP_GREEN_MATCHED=/'
/usr/bin/grep -E '^(running [0-9]+ test|test result:)' /tmp/wf-recovery-flip-green.log | /usr/bin/head -4
