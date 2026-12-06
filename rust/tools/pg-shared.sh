#!/usr/bin/env bash
# The single Postgres this repository uses: the docker container infra-db-1 on 127.0.0.1:5432.
# Source this file from any tool that needs a database. Never initdb, never the Homebrew server on :5444, never a
# runtime-generated database name. See AGENTS.md.

nudge_pg_container="${NUDGE_TEST_DATABASE_CONTAINER:-infra-db-1}"
nudge_pg_base_url="${NUDGE_TEST_BASE_DATABASE_URL:-postgres://postgres:postgres@127.0.0.1:5432/postgres}"
nudge_pg_host="${NUDGE_TEST_DATABASE_HOST:-127.0.0.1}"
nudge_pg_port="${NUDGE_TEST_DATABASE_PORT:-5432}"
nudge_pg_user="${NUDGE_TEST_DATABASE_USER:-postgres}"
nudge_parity_db="${NUDGE_PARITY_DATABASE_NAME:-nudge_ui_parity}"
nudge_harness_db="${NUDGE_TEST_DATABASE_NAME:-nudge_workspace_test}"
# The harness database has a FIXED name (AGENTS.md allows exactly two writable databases). The
# variable above is overridable from the environment, so a lane that set NUDGE_TEST_DATABASE_NAME
# used to make the guard below compare against its own name and drop the harness database with no
# refusal at all. The guard compares against this constant, never against an override.
nudge_harness_db_name="nudge_workspace_test"
nudge_parity_db_name="nudge_ui_parity"
nudge_harness_live_marker="${NUDGE_HARNESS_LIVE_MARKER:-/tmp/nudge-harness-live}"

nudge_pg_die() {
  printf '%s\n' "$1" >&2
  exit 1
}

# Only these two names may be created, dropped or reset by the tooling.
# Proof that the caller IS the harness: a live pid whose own argv names the harness script. A bare
# "1" was not proof - any lane could set it and take the database away from a live leg.
nudge_harness_owns_db() {
  local token="${NUDGE_HARNESS_OWNS_DB:-}"
  case "$token" in
    ""|1) return 1 ;;
    *[!0-9]*) return 1 ;;
  esac
  kill -0 "$token" 2>/dev/null || return 1
  ps -o args= -p "$token" 2>/dev/null | grep -q 'test-workspace\.sh' || return 1
  return 0
}

# The harness marks the shared database as live for the whole leg. A marker file cannot be confused
# with the lane's own argv the way a pgrep pattern can: pgrep -f matches ANY process whose command
# line contains the pattern, including a lane's own script.
nudge_harness_mark_live() { : >"$nudge_harness_live_marker"; }
nudge_harness_mark_dead() { rm -f "$nudge_harness_live_marker"; }

nudge_pg_assert_writable() {
  case "$1" in
    "$nudge_parity_db_name"|"$nudge_harness_db_name") : ;;
    twenty_ref|postgres|template0|template1)
      nudge_pg_die "refusing to touch $1: it is not a Nudge test database (see AGENTS.md)" ;;
    *)
      nudge_pg_die "refusing to create $1: only $nudge_parity_db and $nudge_harness_db are allowed (see AGENTS.md)" ;;
  esac
  case "$1" in
    *[!A-Za-z0-9_]*) nudge_pg_die "refusing $1: database names are [A-Za-z0-9_] only" ;;
  esac
}

nudge_pg_can_connect() {
  PGPASSWORD="$nudge_pg_user" psql -h "$nudge_pg_host" -p "$nudge_pg_port" -U "$nudge_pg_user" \
    -d postgres -tAc 'select 1' >/dev/null 2>&1
}

nudge_pg_listed() {
  docker ps --format '{{.Names}}' 2>/dev/null | grep -qx "$nudge_pg_container"
}

# What the caller actually needs is a server that answers. A `docker ps` that errors while the daemon is
# busy starting containers must not read as "the server is gone", so the port probe comes first and the
# listing is only consulted to explain a failure.
nudge_pg_up() {
  local attempt
  for attempt in 1 2 3 4 5 6; do
    if command -v psql >/dev/null 2>&1 && nudge_pg_can_connect; then
      return 0
    fi
    if docker ps --format '{{.Names}}' >/dev/null 2>&1; then
      nudge_pg_listed || return 1
    fi
    sleep 5
  done
  nudge_pg_can_connect || nudge_pg_listed
}

nudge_pg_state() {
  if nudge_pg_up; then
    if nudge_pg_can_connect; then
      printf 'reachable'
    else
      printf 'listed_not_answering'
    fi
    return 0
  fi
  docker ps --format '{{.Names}}' >/dev/null 2>&1 || {
    printf 'docker_cli_error'
    return 1
  }
  printf 'not_running'
  return 1
}

# psql against a database on the single server (host binary, docker port).
nudge_psql() {
  local db="$1"
  shift
  psql "postgres://$nudge_pg_user:$nudge_pg_user@$nudge_pg_host:$nudge_pg_port/$db" "$@"
}

# Reuse-in-place: drop the shared database and create it again, so nothing accumulates.
nudge_pg_recreate() {
  local db="$1"
  nudge_pg_assert_writable "$db"
  # The harness database belongs to the canonical gate. A lane that recreates it while a harness leg
  # is live takes the database away from that leg, and the leg dies with "database does not exist ...
  # It seems to have just been dropped or renamed" - which reads as a red but is an environment
  # event. Refuse instead of letting it happen, and say what to wait for.
  if [ "$db" = "$nudge_harness_db_name" ] && ! nudge_harness_owns_db; then
    if [ -f "$nudge_harness_live_marker" ]; then
      nudge_pg_die "a canonical harness leg is live (marker $nudge_harness_live_marker) and owns $db; recreating it now would drop the database under that leg - wait for the gate to finish"
    fi
    if pgrep -f 'test-workspac[e].sh' >/dev/null 2>&1; then
      nudge_pg_die "a canonical harness leg is running and owns $db; recreating it now would drop the database under that leg - wait for the gate to finish"
    fi
  fi
  nudge_pg_up || nudge_pg_die "no Postgres answers on $nudge_pg_host:$nudge_pg_port (state: $(nudge_pg_state)) - start the container, do not initdb a new cluster"
  docker exec "$nudge_pg_container" psql -U "$nudge_pg_user" -v ON_ERROR_STOP=1 -q \
    -c "drop database if exists $db with (force)" \
    -c "create database $db" || nudge_pg_die "could not recreate $db"
}

nudge_pg_url() {
  local db="$1"
  printf 'postgres://%s:%s@%s:%s/%s' "$nudge_pg_user" "$nudge_pg_user" "$nudge_pg_host" "$nudge_pg_port" "$db"
}

# The hand-written /tmp env files drift the same way a test can hardcode a port: one has been observed
# carrying a redis URL for a port nothing binds, so a tool fails with `Connection refused` and the failure
# reads like the code under test. This returns the first candidate that answers a TCP connect.
nudge_redis_url_live() {
  candidate=""
  host=""
  port=""
  for candidate in "${REDIS_URL:-}" "${NUDGE_TEST_REDIS_URL:-}" "redis://127.0.0.1:6379"; do
    [ -n "$candidate" ] || continue
    host=$(printf '%s' "$candidate" | sed -E 's#^redis://([^@]*@)?##; s#:[0-9]+(/[0-9]+)?$##')
    port=$(printf '%s' "$candidate" | sed -E 's#^redis://([^@]*@)?##; s#.*:([0-9]+)(/[0-9]+)?$#\1#')
    case "$port" in '' | *[!0-9]*) continue ;; esac
    if command -v nc >/dev/null 2>&1; then
      nc -z -G 2 "$host" "$port" >/dev/null 2>&1 || continue
    elif command -v python3 >/dev/null 2>&1; then
      python3 -c "import socket; s=socket.socket(); s.settimeout(2); s.connect(('$host', $port)); s.close()" \
        >/dev/null 2>&1 || continue
    else
      continue
    fi
    printf 'redis://%s:%s' "$host" "$port"
    return 0
  done
  return 1
}

# A database is signed by whichever APP_SECRET first booted a server against it: core."signingKey"
# stores the private key inside an `enc:v2:<keyid>:...` envelope whose id is the sha256 prefix of that
# secret. A tool that boots with a different secret gets `no encryption key matches the envelope key id`
# out of /auth/sign-up, and the parity fixture then cannot provision a workspace at all — which reads as
# a product bug and is not one. This prints CURRENT when the environment's secret matches, otherwise the
# /tmp env file whose secret the database accepts, and returns 1 when nothing does. It never prints a
# secret, only key fingerprints.
nudge_app_secret_env() {
  db_url="$1"
  want=""
  have=""
  candidate=""
  want=$(psql "$db_url" -tAc \
    "select split_part(\"privateKey\",':',3) from core.\"signingKey\" where \"isCurrent\" = true and \"revokedAt\" is null order by \"createdAt\" desc limit 1;" 2>/dev/null | tr -d '[:space:]')
  [ -n "$want" ] || return 1
  have=$(python3 -c 'import hashlib,os;print(hashlib.sha256(os.environ.get("APP_SECRET","").encode()).hexdigest()[:8])' 2>/dev/null)
  if [ "$have" = "$want" ]; then
    printf 'CURRENT'
    return 0
  fi
  nudge_wanted_key_id="$want"
  export nudge_wanted_key_id
  for candidate in /tmp/*.env; do
    [ -r "$candidate" ] || continue
    if NUDGE_ENV_FILE="$candidate" python3 -c '
import hashlib, os, re
try:
    text = open(os.environ["NUDGE_ENV_FILE"]).read()
except OSError:
    raise SystemExit(1)
match = re.search(r"^APP_SECRET=\"?([^\"\n]+)\"?", text, re.M)
if match and hashlib.sha256(match.group(1).encode()).hexdigest()[:8] == os.environ["nudge_wanted_key_id"]:
    raise SystemExit(0)
raise SystemExit(1)
' >/dev/null 2>&1; then
      printf '%s' "$candidate"
      return 0
    fi
  done
  return 1
}

# Pull one key's value out of an env file without printing it.
nudge_env_value() {
  NUDGE_ENV_FILE="$1" NUDGE_ENV_KEY="$2" python3 -c '
import os, re
match = re.search(r"^%s=\"?([^\"\n]+)\"?" % os.environ["NUDGE_ENV_KEY"], open(os.environ["NUDGE_ENV_FILE"]).read(), re.M)
print(match.group(1) if match else "")
' 2>/dev/null
}

# The ledger fixture and the differ both authenticate through the creds file named by
# NUDGE_PARITY_CREDS. The canonical /tmp/nudge-parity-creds.json belongs to the UI parity lane's
# identity, whose workspace is not the one the ledger seeds: signing in as that email while pinning
# another workspace makes the metadata API refuse the fixture's relation create with a field-validation
# error that reads like a product bug. The ledger therefore carries its own identity file.
nudge_ledger_creds() {
  if [ -n "${NUDGE_PARITY_CREDS:-}" ] && [ -r "${NUDGE_PARITY_CREDS}" ]; then
    printf '%s' "${NUDGE_PARITY_CREDS}"
    return 0
  fi
  want="${NUDGE_LEDGER_CREDS:-/tmp/nudge-ledger-creds.json}"
  if [ -r "$want" ]; then
    export NUDGE_PARITY_CREDS="$want"
    printf '%s' "$want"
    return 0
  fi
  printf '%s' "${NUDGE_PARITY_CREDS:-/tmp/nudge-parity-creds.json}"
  return 1
}

nudge_creds_email() {
  NUDGE_CREDS_FILE="$1" python3 -c '
import json, os
try:
    print(json.load(open(os.environ["NUDGE_CREDS_FILE"])).get("email") or "")
except Exception:
    print("")
' 2>/dev/null
}
