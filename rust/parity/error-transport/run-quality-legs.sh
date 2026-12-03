#!/bin/sh
# Quality legs for the error-code-transport lane, run from the lane worktree.
# Each verdict is echoed into the log as an rc marker; the log is the record.
set -u
lane=/Users/tonminh-mac/Documents/GitHub/nudge/.worktrees/error-code-transport
export CARGO_TARGET_DIR=/tmp/nudge-target-error-code-transport
export NUDGE_TEST_DATABASE_URL=postgres://postgres:postgres@127.0.0.1:5444/nudge_err_transport_lane
export TEST_METADATA_REDIS_URL=redis://127.0.0.1:6380/15
export TEST_REDIS_URL=redis://127.0.0.1:6379
log="${1:-/tmp/et-legs.log}"
: > "$log"
cd "$lane" || exit 9

echo "=== fmt ===" >> "$log"
( cd rust && cargo fmt --all --check ) >> "$log" 2>&1
echo "fmt_rc=$?" >> "$log"

echo "=== front-core tests ===" >> "$log"
( cd rust && cargo test -j 2 -p nudge-front-core --lib ) >> "$log" 2>&1
echo "front_core_test_rc=$?" >> "$log"

echo "=== metadata parser tests (db_tests reachable) ===" >> "$log"
( cd rust && cargo test -j 2 -p nudge-server --lib metadata::api::graphql ) >> "$log" 2>&1
echo "graphql_test_rc=$?" >> "$log"

echo "=== metadata error-envelope tests ===" >> "$log"
( cd rust && cargo test -j 2 -p nudge-server --lib metadata::api::errors ) >> "$log" 2>&1
echo "errors_test_rc=$?" >> "$log"

echo "=== core-plane entry tests (same parser, off-limits file) ===" >> "$log"
( cd rust && cargo test -j 2 -p nudge-server --lib query::entry::graphql ) >> "$log" 2>&1
echo "entry_test_rc=$?" >> "$log"

echo "=== host clippy ===" >> "$log"
( cd rust && cargo clippy -j 2 -p nudge-server -p nudge-front-core -p nudge-front-app --all-targets -- -D warnings ) >> "$log" 2>&1
echo "clippy_host_rc=$?" >> "$log"

echo "=== wasm clippy ===" >> "$log"
( cd rust && cargo clippy -j 2 -p nudge-front-core -p nudge-front-app --target wasm32-unknown-unknown -- -D warnings ) >> "$log" 2>&1
echo "clippy_wasm_rc=$?" >> "$log"

echo "ALL_DONE" >> "$log"
