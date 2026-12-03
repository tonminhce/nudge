#!/bin/sh
# Launch a private nudge-server for the app-behavior lane on port 3060, serving this
# worktree's trunk bundle against the shared parity DB. Never touches :3000/:3001.
set -eu
WT="/Users/tonminh-mac/Documents/GitHub/nudge/.worktrees/app-behavior"
BIN="/tmp/nudge-target-app-behavior/debug/nudge-server"
ENV_FILE="/tmp/app-behavior-server.env"
LOG="/tmp/app-behavior-server.log"
set -a; . "$ENV_FILE"; set +a
: "${APP_SECRET:?APP_SECRET missing from $ENV_FILE}"
echo "NODE_PORT=$NODE_PORT SERVER_URL=$SERVER_URL DIST=$NUDGE_FRONTEND_DIST"
exec "$BIN" >"$LOG" 2>&1
