#!/usr/bin/env bash
# Canonical batch gate: fmt, host clippy, three wasm32 front clippy legs, canonical harness;
# each verdict echoed as a numeric rc marker into the log.
# Usage: bash rust/tools/gate-batch.sh <batch-letter> [repo-path]
# Nothing here commits or pushes. The `-legs-green` marker proves the three legs only; a
# `/tmp/gate-<batch>-done` marker means the verdict was committed and pushed, and is written by the caller.
set -u

BATCH="${1:-}"
REPO="${2:-$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)}"

if [ -z "$BATCH" ]; then
  echo "usage: gate-batch.sh <batch-letter> [repo-path]" >&2
  exit 2
fi

GLOG="/tmp/gate-${BATCH}-chain.log"
FLOG="/tmp/gate-${BATCH}-fmt.log"
CLOG="/tmp/gate-${BATCH}-clippy.log"
HLOG="/tmp/gate-${BATCH}-harness.log"
: > "$GLOG"

STAMP() { printf '[%s] %s\n' "$(/bin/date -u +%FT%TZ)" "$*" | /usr/bin/tee -a "$GLOG"; }
FAIL() { STAMP "$1"; echo "GATE_RED" >> "$GLOG"; exit 1; }

cd "$REPO" || FAIL "abort: cannot cd to $REPO"

TIP=$(/usr/bin/git rev-parse --short HEAD)
ORIGIN=$(/usr/bin/git rev-parse --short origin/main)
STAMP "start batch=$BATCH tip=$TIP origin_main=$ORIGIN"
/usr/bin/git merge-base --is-ancestor origin/main HEAD \
  || FAIL "abort: local main ($TIP) does not contain origin/main ($ORIGIN)"

(cd "$REPO/rust" && cargo fmt --all --check) > "$FLOG" 2>&1
FRC=$?
echo "FMT_RC=$FRC" >> "$GLOG"
STAMP "fmt leg rc=$FRC ($(wc -l < "$FLOG" | tr -d ' ') output lines)"
[ "$FRC" -eq 0 ] || FAIL "gate RED before clippy: fmt violation"

/usr/bin/touch "$REPO/rust/crates/server/src/lib.rs"
(cd "$REPO/rust" && cargo clippy -j 2 --workspace --all-targets -- -D warnings) > "$CLOG" 2>&1
CRC=$?
CHECKED=$(/usr/bin/grep -c 'Checking nudge-server' "$CLOG")
if [ "$CRC" -eq 0 ] && [ "$CHECKED" -eq 0 ]; then
  CRC=99
  echo "clippy produced no nudge-server checking line: the leg replayed the warm cache and measured nothing" >> "$CLOG"
fi
echo "CLIPPY_RC=$CRC" >> "$GLOG"
STAMP "clippy leg rc=$CRC ($(/usr/bin/grep -c 'error\[' "$CLOG") error tags, $CHECKED nudge-server checking lines)"
[ "$CRC" -eq 0 ] || FAIL "gate RED before harness: clippy"

# The workspace leg strips #[cfg(target_arch = "wasm32")], so the front crates need their own wasm32 pass.
for SPEC in "nudge-front-core|front-core|--lib" "nudge-front-ui|front-ui|--lib" "nudge-front-app|front-app|--bins"; do
  PKG=${SPEC%%|*}
  REST=${SPEC#*|}
  DIR=${REST%%|*}
  KIND=${REST#*|}
  WLOG="/tmp/gate-${BATCH}-wasm-${PKG}.log"
  /bin/rm -f "$WLOG"
  [ -f "$REPO/rust/crates/$DIR/src/lib.rs" ] && /usr/bin/touch "$REPO/rust/crates/$DIR/src/lib.rs"
  [ -f "$REPO/rust/crates/$DIR/src/main.rs" ] && /usr/bin/touch "$REPO/rust/crates/$DIR/src/main.rs"
  (cd "$REPO/rust" && cargo clippy -j 2 -p "$PKG" --target wasm32-unknown-unknown "$KIND" -- -D warnings) > "$WLOG" 2>&1
  WRC=$?
  WCHECKED=$(/usr/bin/grep -c "Checking $PKG" "$WLOG")
  if [ "$WRC" -eq 0 ] && [ "$WCHECKED" -eq 0 ]; then
    WRC=99
    echo "wasm leg produced no Checking line for $PKG: the leg replayed the warm cache and measured nothing" >> "$WLOG"
  fi
  echo "WASM_CLIPPY_RC[$PKG $KIND]=$WRC" >> "$GLOG"
  STAMP "wasm clippy leg $PKG $KIND rc=$WRC ($(/usr/bin/grep -cE '^error' "$WLOG") error lines, $WCHECKED checking lines)"
  [ "$WRC" -eq 0 ] || FAIL "gate RED before harness: wasm clippy $PKG $KIND"
done

FREE=$(/bin/df -k /System/Volumes/Data | /usr/bin/tail -1 | /usr/bin/awk '{print $4}')
# shellcheck source=/dev/null
. "$REPO/rust/tools/pg-shared.sh"
DB_STATE="$(nudge_pg_state)"
STAMP "harness precheck free_kib=$FREE db_state=$DB_STATE"
[ "$FREE" -ge 6000000 ] || FAIL "harness SKIPPED on disk guard (environment event, not a code verdict)"
[ "$DB_STATE" = "reachable" ] ||
  FAIL "harness SKIPPED: no Postgres answers on $nudge_pg_host:$nudge_pg_port ($DB_STATE; environment event, not a code verdict)"

# A database that disappears mid-run fails the connection-dependent tests while every rc still reads
# like a code verdict, so each reachability transition is stamped with its timestamp.
(
  prev=up
  while :; do
    sleep 15
    kill -0 "$PPID" 2>/dev/null || exit 0
    if nudge_pg_can_connect; then cur=up; else cur=down; fi
    if [ "$cur" != "$prev" ]; then
      printf 'DB_TRANSITION=%s@%s\n' "$cur" "$(/bin/date -u +%FT%TZ)" >> "$GLOG"
      prev="$cur"
    fi
  done
) &
DBWATCH=$!

STAMP "harness leg start (canonical test-workspace.sh)"
bash "$REPO/rust/tools/test-workspace.sh" > "$HLOG" 2>&1
HRC=$?
# The builtin, not /usr/bin/kill: that path does not exist here, and with stderr discarded the failed
# kill leaked the watcher as an orphan that kept stamping DB_TRANSITION lines after the leg had ended.
kill "$DBWATCH" 2>/dev/null || true
wait "$DBWATCH" 2>/dev/null || true
DB_END="$(nudge_pg_state)"
LOST=$(/usr/bin/grep -cE 'connection closed|ConnectionRefused|PoolTimedOut|getaddrinfo|db error' "$HLOG")
# The postgres probe only covers the database. A harness whose test redis is gone fails the
# redis-dependent legs with `Connection refused (os error 61)` while every rc still reads like a code
# verdict; that string appears 0 times in every green harness log, so it is a clean environment signal.
REDIS_REFUSED=$(/usr/bin/grep -c 'Connection refused (os error 61)' "$HLOG")
TALLY=$(/usr/bin/grep -E '^test result:' "$HLOG" | /usr/bin/awk '{p+=$4; f+=$6} END {print "passed="p" failed="f}')
echo "HARNESS_RC=$HRC" >> "$GLOG"
echo "HARNESS_RESULT_LINES=$(/usr/bin/grep -cE '^test result:' "$HLOG")" >> "$GLOG"
echo "HARNESS_DB_STATE=$DB_END" >> "$GLOG"
echo "HARNESS_DB_LOSS_LINES=$LOST" >> "$GLOG"
echo "HARNESS_REDIS_REFUSALS=$REDIS_REFUSED" >> "$GLOG"
STAMP "harness leg rc=$HRC $TALLY db_state=$DB_END db_loss_lines=$LOST redis_refusals=$REDIS_REFUSED transitions=$(/usr/bin/grep -c '^DB_TRANSITION=down' "$GLOG")"
[ "$HRC" -eq 0 ] || FAIL "gate RED: harness, nothing to record as green"

: > "/tmp/gate-${BATCH}-legs-green"
STAMP "batch $BATCH legs GREEN, marker /tmp/gate-${BATCH}-legs-green written"
STAMP "the caller writes /tmp/gate-${BATCH}-done only after the verdict commit and a PUSH_RC=0"
echo "GATE_DONE" >> "$GLOG"
