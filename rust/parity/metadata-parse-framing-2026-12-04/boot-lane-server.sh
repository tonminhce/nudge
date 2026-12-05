#!/bin/sh
# Boot the lane's live metadata server on a lane-chosen port against the ledger instrument's database,
# with the APP_SECRET that actually provisioned it. `core."signingKey"."privateKey"` is an `enc:v2`
# envelope keyed by the fingerprint of the secret that created it, so booting with any other secret makes
# every path that signs (auth tokens, upload targets) answer
# `no encryption key matches the envelope key id`.
#
# Only the chosen database and redis are pinned here; the rest of the environment comes from the env file
# whose secret fingerprint matches, and nothing prints a secret.
set -u
WT=/Users/tonminh-mac/Documents/GitHub/nudge/.worktrees/meta-converge
PORT=${PORT:-3097}
DB=${DB:-nudge_ui_parity}
. "$WT/rust/tools/pg-shared.sh"

url=$(nudge_pg_url "$DB") || exit 3
secret_env=$(nudge_app_secret_env "$url" || true)
case "$secret_env" in
  '') printf 'no /tmp env file carries the APP_SECRET whose fingerprint matches %s core.signingKey\n' "$DB" >&2; exit 3 ;;
  CURRENT) : ;;
  *) set -a; . "$secret_env"; set +a ;;
esac
redis=$(nudge_redis_url_live) || redis=redis://127.0.0.1:6377

PG_DATABASE_URL="$url" REDIS_URL="$redis" NODE_PORT="$PORT" \
  SERVER_URL="http://localhost:$PORT" FRONTEND_URL="http://localhost:$PORT" \
  ACCESS_TOKEN_EXPIRES_IN="${ACCESS_TOKEN_EXPIRES_IN:-3600}" \
  "$WT/rust/target/debug/nudge-server"
