#!/usr/bin/env bash
# Proves the harness-database guard bites. Safe to run while a canonical gate is live: a stub `docker`
# on PATH refuses every container call, so no database can be dropped even if the guard were broken,
# and the stub's call log proves that the refusal happened BEFORE the drop was attempted.
#
# The hole this closes: `nudge_harness_db` used to come from the environment, so a lane that set
# NUDGE_TEST_DATABASE_NAME made the guard compare against its own name and dropped the harness
# database with no refusal at all - which is what killed a harness leg mid-run on 2026-12-06.
set -u
cd "$(dirname "$0")/.." || exit 1

stub_dir=$(mktemp -d /tmp/nudge-guard-stub.XXXXXX)
stub_log="$stub_dir/calls.log"
cat >"$stub_dir/docker" <<STUB
#!/bin/sh
printf '%s\n' "\$*" >>"$stub_log"
echo "the stub docker refused: \$*" >&2
exit 1
STUB
chmod +x "$stub_dir/docker"
export PATH="$stub_dir:$PATH"
cleanup_stub() { rm -rf "$stub_dir"; }
trap cleanup_stub EXIT

# shellcheck source=tools/pg-shared.sh
. tools/pg-shared.sh

fails=0
report() {
  if [ "$1" = "0" ]; then
    printf 'ok   %s\n' "$2"
  else
    printf 'FAIL %s\n' "$2"
    fails=$((fails + 1))
  fi
}

# 1. a bare "1" is not proof of ownership
if ( export NUDGE_HARNESS_OWNS_DB=1; nudge_harness_owns_db ); then
  report 1 "a bare 1 was accepted as ownership proof"
else
  report 0 "a bare 1 is not ownership proof"
fi

# 2. a pid that is not the harness is not ownership
if ( export NUDGE_HARNESS_OWNS_DB=999999; nudge_harness_owns_db ); then
  report 1 "a dead pid was accepted as ownership proof"
else
  report 0 "a dead pid is not ownership proof"
fi

# 3. the live harness's own pid IS ownership
harness_pid=$(pgrep -f 'test-workspac[e].sh' | head -1)
if [ -n "$harness_pid" ]; then
  if ( export NUDGE_HARNESS_OWNS_DB="$harness_pid"; nudge_harness_owns_db ); then
    report 0 "the harness's own pid proves ownership"
  else
    report 1 "the harness's own pid was refused"
  fi
else
  printf 'skip the harness pid case: no harness is live\n'
fi

# 4. the live marker refuses a lane recreate even when the database name is overridden
: >"$nudge_harness_live_marker"
out=$(NUDGE_TEST_DATABASE_NAME=nudge_ui_parity nudge_pg_recreate nudge_workspace_test 2>&1)
rc=$?
rm -f "$nudge_harness_live_marker"
if [ "$rc" != "0" ] && printf '%s' "$out" | grep -qi 'harness'; then
  report 0 "the live marker refused the recreate (rc=$rc)"
else
  report 1 "the recreate was NOT refused by the marker (rc=$rc): $out"
fi

# 5. a fake ownership token does not open the gate
: >"$nudge_harness_live_marker"
out=$(NUDGE_HARNESS_OWNS_DB=1 nudge_pg_recreate nudge_workspace_test 2>&1)
rc=$?
rm -f "$nudge_harness_live_marker"
if [ "$rc" != "0" ] && printf '%s' "$out" | grep -qi 'harness'; then
  report 0 "a fake ownership token was refused (rc=$rc)"
else
  report 1 "a fake ownership token was NOT refused (rc=$rc): $out"
fi

# 6. only the two writable names may be touched at all
out=$(nudge_pg_recreate some_other_database 2>&1)
rc=$?
if [ "$rc" != "0" ] && printf '%s' "$out" | grep -qi 'only'; then
  report 0 "a third database name is refused (rc=$rc)"
else
  report 1 "a third database name was NOT refused (rc=$rc): $out"
fi

# 7. the guard refused BEFORE any container call: the stub log must be empty. If it is not, a
#    recreate reached the drop path and only the stub stopped it.
if [ -s "$stub_log" ]; then
  report 1 "the recreate reached the container call: $(head -2 "$stub_log" | tr '\n' ' ')"
else
  report 0 "no recreate reached the container call"
fi

printf 'HARNESS_DB_GUARD fails=%s\n' "$fails"
exit "$fails"
