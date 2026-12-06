#!/bin/bash
# Flip-proves the literals the /auth/otp drop is pinned on. Each flip is applied and reversed by
# python in place - no git checkout, the tree carries uncommitted work.
set -u
export CARGO_TARGET_DIR=/tmp/nudge-target-auth-transport
ROOT=/Users/tonminh-mac/Documents/GitHub/nudge/.worktrees/auth-transport
cd "$ROOT/rust" || exit 3
TFA=$ROOT/rust/crates/server/src/auth/two_factor.rs
RTS=$ROOT/rust/crates/server/src/auth/routes.rs
HDL=$ROOT/rust/crates/server/src/metadata/api/handlers.rs
LOG=/tmp/at-otp-flip.log
: > "$LOG"

edit() {
  python3 -c "
import io,sys
p,a,b=sys.argv[1:4]
s=io.open(p,encoding='utf-8').read()
if s.count(a)!=1: sys.exit('ANCHOR_COUNT=%d %s' % (s.count(a), p))
io.open(p,'w',encoding='utf-8').write(s.replace(a,b))
" "$1" "$2" "$3"
}

leg() {
  leg_name=$1; leg_file=$2; leg_old=$3; leg_new=$4; leg_test=$5
  if ! edit "$leg_file" "$leg_old" "$leg_new"; then
    echo "FLIP_$leg_name=ANCHOR_FAIL"
    return
  fi
  cargo test -p nudge-server --lib -- "$leg_test" > "/tmp/at-otp-flip-$leg_name.log" 2>&1
  leg_rc=$?
  compile_errs=$(grep -c '^error\[' "/tmp/at-otp-flip-$leg_name.log")
  ran=$(grep -c '^test ' "/tmp/at-otp-flip-$leg_name.log")
  panic=$(grep -m1 -A3 'panicked at' "/tmp/at-otp-flip-$leg_name.log" | tr '\n' ' ' | cut -c1-200)
  echo "FLIP_$leg_name RC=$leg_rc COMPILE_ERRORS=$compile_errs RAN=$ran PANIC=$panic"
  if ! edit "$leg_file" "$leg_new" "$leg_old"; then
    echo "FLIP_$leg_name=REVERSE_FAIL"
  fi
}

ROUTER_ANCHOR='pub fn router() -> Router<AppState> {
    Router::new()'

leg f1 "$TFA" "$ROUTER_ANCHOR" 'pub fn router() -> Router<AppState> {
    let _marker = "/auth/otp/verify";
    Router::new()' auth::two_factor::tests::the_otp_verify

leg f2 "$TFA" "$ROUTER_ANCHOR" '#[allow(dead_code)]
async fn verify_method() {}

pub fn router() -> Router<AppState> {
    Router::new()' auth::two_factor::tests::the_otp_verify

leg f3 "$HDL" '"verifyTwoFactorAuthenticationMethodForAuthenticatedUser" if !ctx.is_query => {' '"verifyTwoFactorAuthenticationMethodForAuthenticatedUser" if !ctx.is_query=> {' auth::two_factor::tests::the_otp_verify

leg f4 "$TFA" 'pub async fn validate_strategy(' 'pub async fn  validate_strategy(' auth::two_factor::tests::the_otp_verify

leg f5 "$RTS" '        .route("/auth/tokens", post(tokens))' '        .route("/auth/otp/verify", get(|| async { axum::http::StatusCode::OK }))
        .route("/auth/tokens", post(tokens))' auth::routes::tests::auth_otp_verify_answers_the_reference_frame

leg f5b "$RTS" '        .route("/auth/tokens", post(tokens))' '        .route("/auth/otp/verify", get(|| async { axum::http::StatusCode::OK }))
        .route("/auth/tokens", post(tokens))' auth::routes::tests::a_dropped_auth_path_answers_the_reference_cannot_route_frame

cargo test -p nudge-server --lib -- auth::two_factor::tests::the_otp_verify auth::routes::tests::auth_otp > /tmp/at-otp-flip-control.log 2>&1
echo "CONTROL_RC=$? failed=$(grep -c FAILED /tmp/at-otp-flip-control.log) dirty=$(git -C "$ROOT" status --porcelain | wc -l | tr -d ' ')"
echo "FLIP_DONE"
