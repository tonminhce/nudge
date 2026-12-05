#!/bin/sh
# Legs for the declared-public auth-root correction: static checks, the pure split pin, and the
# anonymous-refusal db leg on the lane's own parity database. Stamps every rc into the log so a
# killed leg reads as a missing marker rather than as a green run.
set -u
WT=/Users/tonminh-mac/Documents/GitHub/nudge/.worktrees/meta-converge/rust
PDIR=$WT/parity/metadata-auth-public-six-2026-12-05
LOG=${LOG:-$PDIR/logs-public-six-legs.log}
DB=nudge_ui_parity

export CARGO_TARGET_DIR=${CARGO_TARGET_DIR:-$WT/rust/target}
export PATH="$HOME/.cargo/bin:/opt/homebrew/bin:/usr/bin:/bin:${PATH:-}"
command -v cargo >/dev/null 2>&1 || exit 3
command -v createdb >/dev/null 2>&1 || exit 3

: > "$LOG"
say() { printf '%s\n' "$*" >> "$LOG"; }
say "START=$(date -u +%FT%TZ) TIP=$(git -C "$WT" rev-parse --short HEAD)"

cd "$WT" || exit 3
cargo fmt --all --check >> "$LOG" 2>&1
say "FMT_RC=$?"

cargo clippy -j 2 -p nudge-server --all-targets -- -D warnings > /tmp/mc-p6-clippy.log 2>&1
say "CLIPPY_RC=$?"
say "CLIPPY_ERRORS=$(grep -c '^error' /tmp/mc-p6-clippy.log)"

export NUDGE_TEST_DATABASE_URL=
cargo test -j 2 -p nudge-server --lib -- metadata::api::handlers::tests::the_six_unarmed >> /tmp/mc-p6-pure.log 2>&1
say "PURE_RC=$?"
say "PURE_RESULT=$(grep -E '^test result:' /tmp/mc-p6-pure.log | head -1)"

. "$WT/tools/pg-shared.sh" >/dev/null 2>&1
nudge_pg_up
say "DB_UP_RC=$? DB=$DB DB_STATE=$(nudge_pg_state)"

REDIS_LIVE=$(nudge_redis_url_live) || REDIS_LIVE=
say "REDIS_URL_RESOLVED=${REDIS_LIVE:-none}"
[ -n "$REDIS_LIVE" ] || exit 4
export TEST_REDIS_URL="$REDIS_LIVE"
export TEST_METADATA_REDIS_URL="$REDIS_LIVE"
export NUDGE_REQUIRE_REDIS_TESTS=1

SECRET_ENV=$(nudge_app_secret_env "$DB" 2>/dev/null) || SECRET_ENV=CURRENT
say "APP_SECRET_ENV=$SECRET_ENV"
if [ "$SECRET_ENV" != CURRENT ] && [ -n "$SECRET_ENV" ]; then
  . "$SECRET_ENV" 2>/dev/null && say "SECRET_ENV_LOADED=1"
fi
export NUDGE_TEST_DATABASE_URL=$(nudge_pg_url "$DB")
cargo test -j 2 -p nudge-server --lib -- metadata::api::handlers::tests::a_root_the_reference_guards >> /tmp/mc-p6-db.log 2>&1
say "DB_RC=$?"
say "DB_RESULT=$(grep -E '^test result:' /tmp/mc-p6-db.log | head -1)"
say "DB_FAILED=$(grep -c '\.\.\. FAILED' /tmp/mc-p6-db.log)"
say "DONE=$(date -u +%FT%TZ)"
