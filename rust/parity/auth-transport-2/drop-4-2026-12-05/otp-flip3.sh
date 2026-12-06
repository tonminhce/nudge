#!/bin/bash
# Retry of the two routes.rs flip legs: the first pass died in cargo's fingerprint write while a peer
# build held the same target dir, so nothing ran (RAN=0) and that is not a verdict.
set -u
export CARGO_TARGET_DIR=/tmp/nudge-target-auth-transport
ROOT=/Users/tonminh-mac/Documents/GitHub/nudge/.worktrees/auth-transport
cd "$ROOT/rust" || exit 3
RTS=$ROOT/rust/crates/server/src/auth/routes.rs
ANCHOR='        .route("/auth/token", post(renew_token))'
FLIP='        .route("/auth/otp/verify", get(|| async { axum::http::StatusCode::OK }))
        .route("/auth/token", post(renew_token))'

edit() {
  python3 -c "
import io,sys
p,a,b=sys.argv[1:4]
s=io.open(p,encoding='utf-8').read()
if s.count(a)!=1: sys.exit('COUNT=%d' % s.count(a))
io.open(p,'w',encoding='utf-8').write(s.replace(a,b))
" "$1" "$2" "$3"
}

for t in auth::routes::tests::auth_otp_verify_answers_the_reference_frame auth::routes::tests::a_dropped_auth_path_answers_the_reference_cannot_route_frame; do
  edit "$RTS" "$ANCHOR" "$FLIP" || { echo "LEG=$t ANCHOR_FAIL"; break; }
  cargo test -p nudge-server --lib -- "$t" > "/tmp/at-otp-flip3-$(echo "$t" | cut -c15-40).log" 2>&1
  rc=$?
  echo "LEG=${t##*tests::} RC=$rc RAN=$(grep -c '^test ' "/tmp/at-otp-flip3-$(echo "$t" | cut -c15-40).log") ERRLINES=$(grep -c '^error' "/tmp/at-otp-flip3-$(echo "$t" | cut -c15-40).log") PANIC=$(grep -m1 -A2 'panicked at' "/tmp/at-otp-flip3-$(echo "$t" | cut -c15-40).log" | tr '\n' ' ' | cut -c1-170)"
  edit "$RTS" "$FLIP" "$ANCHOR" || echo "LEG=$t REVERSE_FAIL"
done
cargo test -p nudge-server --lib -- auth::routes::tests::a_dropped_auth_path auth::routes::tests::auth_otp_verify > /tmp/at-otp-flip3-control.log 2>&1
echo "CONTROL3_RC=$? failed=$(grep -c FAILED /tmp/at-otp-flip3-control.log) dirty=$(git -C "$ROOT" status --porcelain | wc -l | tr -d ' ')"
echo "FLIP3_DONE"
