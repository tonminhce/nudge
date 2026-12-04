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

nudge_pg_up() {
  docker ps --format '{{.Names}}' 2>/dev/null | grep -qx "$nudge_pg_container"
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
  nudge_pg_up || nudge_pg_die "the $nudge_pg_container container is not running - start it, do not initdb a new cluster"
  docker exec "$nudge_pg_container" psql -U "$nudge_pg_user" -v ON_ERROR_STOP=1 -q \
    -c "drop database if exists $db with (force)" \
    -c "create database $db" || nudge_pg_die "could not recreate $db"
}

nudge_pg_url() {
  local db="$1"
  printf 'postgres://%s:%s@%s:%s/%s' "$nudge_pg_user" "$nudge_pg_user" "$nudge_pg_host" "$nudge_pg_port" "$db"
}
