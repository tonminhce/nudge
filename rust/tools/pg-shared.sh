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

nudge_pg_die() {
  printf '%s\n' "$1" >&2
  exit 1
}

# Only these two names may be created, dropped or reset by the tooling.
nudge_pg_assert_writable() {
  case "$1" in
    "$nudge_parity_db"|"$nudge_harness_db") : ;;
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
  nudge_pg_up || nudge_pg_die "no Postgres answers on $nudge_pg_host:$nudge_pg_port (state: $(nudge_pg_state)) - start the container, do not initdb a new cluster"
  docker exec "$nudge_pg_container" psql -U "$nudge_pg_user" -v ON_ERROR_STOP=1 -q \
    -c "drop database if exists $db with (force)" \
    -c "create database $db" || nudge_pg_die "could not recreate $db"
}

nudge_pg_url() {
  local db="$1"
  printf 'postgres://%s:%s@%s:%s/%s' "$nudge_pg_user" "$nudge_pg_user" "$nudge_pg_host" "$nudge_pg_port" "$db"
}
