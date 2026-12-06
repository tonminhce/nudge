#!/bin/bash
# Attribution control: same merged tree, WITHOUT the /auth/otp drop, to see whether the seven new
# subCode failures came from origin/main rather than from the plane shift. Restores the tip after.
set -u
ROOT=/Users/tonminh-mac/Documents/GitHub/nudge/.worktrees/auth-transport
cd "$ROOT" || exit 3
FILES="rust/crates/server/src/auth/routes.rs rust/crates/server/src/auth/two_factor.rs rust/tools/auth-e2e.sh rust/tools/e2e/two-factor.inc.sh"
git checkout 124e20b3 -- $FILES || { echo "CHECKOUT_CTL_FAIL"; exit 4; }
echo "CTL_PIN_PRESENT=$(grep -c 'the_otp_verify_backup_code' rust/crates/server/src/auth/two_factor.rs)"
cd "$ROOT/rust" || exit 3
unset CARGO_TARGET_DIR
cargo build -j 1 --bin nudge-server > /tmp/at-otp-ctl-build.log 2>&1
echo "CTL_BUILD_RC=$? bin_mtime=$(stat -f '%Sm' -t '%Y-%m-%dT%H:%M:%S' target/debug/nudge-server 2>/dev/null)"
sh parity/auth-transport-2/drop-4-2026-12-05/drop4-suite-run.sh otp-ctl-2026-12-06 > /tmp/at-otp-ctl.log 2>&1
echo "CTL_RUN_RC=$?"
grep -E 'SCHEMA_|ENV_EVENT|checks, ' /tmp/drop4-suite-otp-ctl-2026-12-06.log | tr '\n' '|'; echo
grep 'FAIL ' /tmp/drop4-suite-otp-ctl-2026-12-06.log | sed 's/FAIL[[:space:]]*//' | sort | uniq -c > /tmp/at-ctl-fail-labels.txt
cd "$ROOT" || exit 3
git checkout a7921c83 -- $FILES
echo "RESTORED_dirty=$(git status --porcelain | wc -l | tr -d ' ') pin=$(grep -c 'the_otp_verify_backup_code' rust/crates/server/src/auth/two_factor.rs) helper=$(grep -c 'md_verify_otp' rust/tools/auth-e2e.sh) legs=$(grep -c 'md_verify_otp\|md_otp_backup_codes\|md_otp_recovery_code' rust/tools/e2e/two-factor.inc.sh)"
echo "CTL_DONE"
