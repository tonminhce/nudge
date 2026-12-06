#!/bin/bash
# Boots the tree as it now stands, then runs the whole auth battery through the tracked runner.
set -u
ROOT=/Users/tonminh-mac/Documents/GitHub/nudge/.worktrees/auth-transport
cd "$ROOT/rust" || exit 3
unset CARGO_TARGET_DIR
cargo build -j 1 --bin nudge-server > /tmp/at-otp-binbuild.log 2>&1
echo "BIN_BUILD_RC=$? bin_mtime=$(stat -f '%Sm' -t '%Y-%m-%dT%H:%M:%S' target/debug/nudge-server 2>/dev/null)"
sh parity/auth-transport-2/drop-4-2026-12-05/drop4-suite-run.sh otp-drop-2026-12-06 > /tmp/at-otp-battery.log 2>&1
echo "BATTERY_WRAPPER_RC=$?"
grep -E 'CHECKS=|FAILURES=|ENV_EVENT|DB_STATE|SCHEMA_|HARNESS|BOOT_RC|SUITE_RC|checks, ' /tmp/at-otp-battery.log | tr '\n' '|'
echo
grep -c 'FAIL ' /tmp/at-otp-battery.log | sed -n 's/^/FAIL_LINES=/p'
grep 'FAIL ' /tmp/at-otp-battery.log | cut -c1-90 > /tmp/at-otp-fail-labels.txt
grep -n 'otp\|two-factor\|2fa' /tmp/at-otp-battery.log | cut -c1-150 | tail -30
echo "BATTERY_DONE"
