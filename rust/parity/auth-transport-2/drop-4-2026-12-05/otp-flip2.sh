#!/bin/bash
# The three flip legs the first pass could not anchor: the shared-impl literal, and the two
# routes.rs legs (its handler is auth_tokens, so the earlier anchor matched nothing).
set -u
export CARGO_TARGET_DIR=/tmp/nudge-target-auth-transport
ROOT=/Users/tonminh-mac/Documents/GitHub/nudge/.worktrees/auth-transport
cd "$ROOT/rust" || exit 3
TFA=$ROOT/rust/crates/server/src/auth/two_factor.rs
RTS=$ROOT/rust/crates/server/src/auth/routes.rs
LOG=/tmp/at-otp-flip2.log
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
  n=$1; f=$2; o=$3; w=$4; t=$5
  if ! edit "$f" "$o" "$w"; then echo "FLIP_$n=ANCHOR_FAIL"; return; fi
  cargo test -p nudge-server --lib -- "$t" > "/tmp/at-otp-flip2-$n.log" 2>&1
  rc=$?
  echo "FLIP_$n RC=$rc COMPILE_ERRORS=$(grep -c '^error\[' "/tmp/at-otp-flip2-$n.log") RAN=$(grep -c '^test ' "/tmp/at-otp-flip2-$n.log") PANIC=$(grep -m1 -A2 'panicked at' "/tmp/at-otp-flip2-$n.log" | tr '\n' ' ' | cut -c1-210)"
  if ! edit "$f" "$w" "$o"; then echo "FLIP_$n=REVERSE_FAIL"; fi
}

leg f4 "$TFA" 'pub async fn validate_strategy(
    state: &AppState,' 'pub async fn  validate_strategy(
    state: &AppState,' auth::two_factor::tests::the_otp_verify

ROUTE='        .route("/auth/otp/verify", get(|| async { axum::http::StatusCode::OK }))
'
leg f5 "$RTS" '        .route("/auth/token", post(renew_token))' "${ROUTE}        .route(\"/auth/token\", post(renew_token))" auth::routes::tests::auth_otp_verify_answers_the_reference_frame
leg f5b "$RTS" '        .route("/auth/token", post(renew_token))' "${ROUTE}        .route(\"/auth/token\", post(renew_token))" auth::routes::tests::a_dropped_auth_path_answers_the_reference_cannot_route_frame

cargo test -p nudge-server --lib -- auth::two_factor::tests::the_otp_verify > /tmp/at-otp-flip2-control.log 2>&1
echo "CONTROL2_RC=$? failed=$(grep -c FAILED /tmp/at-otp-flip2-control.log) dirty=$(git -C "$ROOT" status --porcelain | wc -l | tr -d ' ')"
echo "FLIP2_DONE"
