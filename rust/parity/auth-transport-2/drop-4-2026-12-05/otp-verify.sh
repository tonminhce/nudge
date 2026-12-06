#!/bin/bash
# Verifies the /auth/otp trio drop: fmt, clippy (-D warnings) and the two non-db pin modules.
set -u
export CARGO_TARGET_DIR=/tmp/nudge-target-auth-transport
RUST=/Users/tonminh-mac/Documents/GitHub/nudge/.worktrees/auth-transport/rust
LOG=/tmp/at-otp-verify.log
: > "$LOG"
cd "$RUST" || exit 3
command -v cargo rustfmt >/dev/null || exit 4

FILES="crates/server/src/auth/two_factor.rs crates/server/src/auth/routes.rs"
rustfmt --edition 2021 $FILES
rustfmt --edition 2021 --check $FILES > /tmp/at-otp-fmt.log 2>&1
echo "FMT_RC=$? diff_lines=$(wc -l < /tmp/at-otp-fmt.log | tr -d ' ')"

cargo clippy -j 1 -p nudge-server --all-targets -- -D warnings > /tmp/at-otp-clippy.log 2>&1
echo "CLIPPY_RC=$? error_lines=$(grep -c '^error' /tmp/at-otp-clippy.log | tr -d ' ')"

cargo test -p nudge-server --lib -- auth::two_factor::tests > /tmp/at-otp-test-tfa.log 2>&1
echo "TEST_TFA_RC=$? result_lines=$(grep -c '^test result' /tmp/at-otp-test-tfa.log | tr -d ' ') failed=$(grep -c '^test .* FAILED' /tmp/at-otp-test-tfa.log | tr -d ' ')"
grep '^test result' /tmp/at-otp-test-tfa.log

cargo test -p nudge-server --lib -- auth::routes::tests > /tmp/at-otp-test-routes.log 2>&1
echo "TEST_ROUTES_RC=$? result_lines=$(grep -c '^test result' /tmp/at-otp-test-routes.log | tr -d ' ') failed=$(grep -c '^test .* FAILED' /tmp/at-otp-test-routes.log | tr -d ' ')"
grep '^test result' /tmp/at-otp-test-routes.log

cargo test -p nudge-server --lib -- the_otp_verify > /tmp/at-otp-test-pin.log 2>&1
echo "PIN_RC=$? ran=$(grep -c '^test the_otp_verify\|^test auth::two_factor::tests::the_otp_verify' /tmp/at-otp-test-pin.log | tr -d ' ')"
grep -E '^test .*(ok|FAILED)$' /tmp/at-otp-test-pin.log
echo "VERIFY_DONE"
