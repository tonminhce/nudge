#!/bin/sh
set -eu
PARITY=$(cd "$(dirname "$0")" && pwd)
WT=$(cd "$PARITY/../../.." && pwd)
SRC_DIST=${DIST_SRC:-$WT/../people-index-recap2/rust/crates/front-app/dist}
DST_DIST=$WT/rust/crates/front-app/dist
PORT=${PORT:-3026}
MAIN=${MAIN_REPO:-$(git -C "$WT" worktree list --porcelain | /usr/bin/sed -n '1s/^worktree //p')}
BIN=${NUDGE_SERVER_BIN:-$MAIN/rust/target/debug/nudge-server}
ATTEMPTS=${ATTEMPTS:-180}
LOG=/tmp/auth-port-legs.log

check_markers() {
  wasm=$(ls "$1"/*.wasm 2>/dev/null | head -1 || true)
  [ -n "$wasm" ] || return 1
  for marker in ActivateWorkspace "First name can not be empty" "Invite your team"; do
    /usr/bin/grep -q -a -F "$marker" "$wasm" || { echo "MARKER_ABSENT=$marker in $wasm"; return 1; }
  done
  echo "MARKED_WASM=$wasm $(/usr/bin/stat -f '%z bytes mtime=%Sm' -t '%Y-%m-%dT%H:%M:%S' "$wasm")"
  return 0
}

{
  echo "PORT_LEGS_START $(/bin/date -u +%FT%TZ)"
  attempt=0
  until check_markers "$SRC_DIST"; do
    attempt=$((attempt + 1))
    [ "$attempt" -ge "$ATTEMPTS" ] && { echo "PORT_LEGS_RC=1 reason=bundle-never-ready attempts=$attempt"; exit 1; }
    pgrep -f "trunk build --release" >/dev/null 2>&1 || { echo "PORT_LEGS_RC=1 reason=no-trunk-running-and-markers-absent"; exit 1; }
    echo "waiting for trunk build attempt=$attempt"
    sleep 30
  done
  echo "BUNDLE_READY src=$SRC_DIST"
  rm -rf "$DST_DIST"
  mkdir -p "$(dirname "$DST_DIST")"
  cp -Rc "$SRC_DIST" "$DST_DIST" 2>/dev/null || cp -R "$SRC_DIST" "$DST_DIST"
  check_markers "$DST_DIST" || { echo "PORT_LEGS_RC=1 reason=clone-lost-markers"; exit 1; }

  holder=$(/usr/sbin/lsof -nP -tiTCP:"$PORT" -sTCP:LISTEN 2>/dev/null | head -1 || true)
  [ -z "$holder" ] || { echo "PORT_LEGS_RC=1 reason=port-busy port=$PORT pid=$holder"; exit 1; }

  nohup env NUDGE_SERVER_BIN="$BIN" NUDGE_ENV_FILE=/tmp/nudge-server.env \
    sh "$WT/rust/tools/serve-lane-bundle.sh" "$PORT" "$DST_DIST" \
    >/tmp/auth-port-server.log 2>&1 &
  echo "SERVER_PID=$!"
  ready=0
  for i in 1 2 3 4 5 6 7 8 9 10 11 12; do
    sleep 5
    code=$(curl -s -o /dev/null -m 4 -w '%{http_code}' "http://127.0.0.1:$PORT/welcome" || echo 000)
    [ "$code" = "200" ] && { ready=1; echo "SERVER_READY after=$((i * 5))s"; break; }
  done
  [ "$ready" = "1" ] || { echo "PORT_LEGS_RC=1 reason=server-never-ready log=/tmp/auth-port-server.log"; exit 1; }

  PORT_INVITE=${PORT_INVITE_FILE:-/tmp/nudge-auth-invite-port.txt}
  ENV_FILE=${NUDGE_ENV_FILE:-/tmp/nudge-server.env}
  PSQL=${PSQL:-/opt/homebrew/bin/psql}
  DBURL=$(/usr/bin/awk -F= '/^PG_DATABASE_URL=/{print substr($0,index($0,"=")+1)}' "$ENV_FILE" 2>/dev/null)
  if [ -n "$DBURL" ] && [ -x "$PSQL" ]; then
    ( umask 077; "$PSQL" "$DBURL" -tA \
      -c "select w.\"inviteHash\" from core.workspace w join core.\"userWorkspace\" uw on uw.\"workspaceId\" = w.id where w.\"inviteHash\" is not null and w.\"inviteHash\" <> '' group by w.id, w.\"inviteHash\" order by count(*) desc" \
      | /usr/bin/head -1 > "$PORT_INVITE" ) || true
    echo "PORT_INVITE_BYTES=$(/usr/bin/stat -f '%z' "$PORT_INVITE" 2>/dev/null || echo 0)"
  else
    echo "PORT_INVITE_SKIPPED reason=no-psql-or-no-db-url"
  fi

  for th in light dark; do
    echo "=== PORT GUEST $th"
    if node "$PARITY/capture-auth-routes.mjs" --side=port --state=guest --theme="$th" \
      --dist="$DST_DIST" --origin="http://127.0.0.1:$PORT" --cdp=9472 \
      --invite-hash-file="$PORT_INVITE" 2>&1; then
      echo "PORT_${th}_RC=0"
    else
      echo "PORT_${th}_RC=$?"
    fi
  done

  echo "=== DIFF"
  (cd "$PARITY" && node diff-auth-routes.mjs >/tmp/auth-diff-stdout.log 2>&1; echo "DIFF_RC=$?")
  echo "PORT_LEGS_RC=0"
} >>"$LOG" 2>&1
