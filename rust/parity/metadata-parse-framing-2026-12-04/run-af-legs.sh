#!/bin/sh
# Everything the framing `resolve` half needs before it can be reported: the three compile legs, the
# pure module suite, the upload pins on the parity database, a server rebuilt from the same tree (so
# the two-sided census measures the code under review, not the process started before the last edit),
# the census itself, and finally both flip suites.
#
# The order is deliberate: the flip drivers rewrite `metadata/api.rs`, `metadata/api/graphql.rs` and
# `metadata/api/service.rs`, so nothing that produces a measurement may run after them, and the
# restored tree is diffed against the snapshot taken before the first mutation.
set -u
WT=/Users/tonminh-mac/Documents/GitHub/nudge/.worktrees/meta-converge
PDIR=$WT/rust/parity/metadata-parse-framing-2026-12-04
ODIR=$WT/rust/parity/metadata-op-extra-2026-12-04
LOG=${LOG:-$PDIR/logs-af-legs.log}
API=$WT/rust/crates/server/src/metadata/api.rs
GQL=$WT/rust/crates/server/src/metadata/api/graphql.rs
SVC=$WT/rust/crates/server/src/metadata/api/service.rs
PORT=${PORT:-3097}
DB=${DB:-postgres://postgres:postgres@127.0.0.1:5432/nudge_ui_parity}

export CARGO_TARGET_DIR=${CARGO_TARGET_DIR:-$WT/rust/target}
export TEST_REDIS_URL=redis://127.0.0.1:6377
export TEST_METADATA_REDIS_URL=redis://127.0.0.1:6377
export NUDGE_REQUIRE_REDIS_TESTS=1
export NUDGE_SERVER_PORT=$PORT

: > "$LOG"
say() { printf '%s\n' "$*" >> "$LOG"; }
stamp() { say "$1=$(date -u +%FT%TZ)"; }

cd "$WT/rust" || exit 3
say "TIP=$(git -C "$WT" rev-parse --short HEAD)"
say "ENV_REDIS_LISTEN=$(lsof -nP -iTCP:6377 -sTCP:LISTEN 2>/dev/null | grep -c redis)"
say "ENV_DB_REACHABLE=$(psql -qtA "$DB" -c 'select 1' 2>/dev/null | head -1)"
say "ENCRYPTION_KEY_ID_TEST=$(python3 -c 'import hashlib;print(hashlib.sha256(b"integration-test-secret").hexdigest()[:8])')"
say "SIGNING_KEY_ID_PARITY=$(psql -qtA "$DB" -c "select split_part(\"privateKey\",':',3) from core.\"signingKey\" order by \"createdAt\" desc limit 1" 2>&1 | head -1)"
say "SIGNING_KEY_ID_HARNESS=$(psql -qtA postgres://postgres:postgres@127.0.0.1:5432/nudge_workspace_test -c "select split_part(\"privateKey\",':',3) from core.\"signingKey\" order by \"createdAt\" desc limit 1" 2>&1 | head -1)"

stamp "FMT_START"
cargo fmt --all --check >> "$LOG" 2>&1
say "FMT_RC=$?"
stamp "CLIPPY_START"
cargo clippy -j 2 -p nudge-server --all-targets -- -D warnings >> "$LOG" 2>&1
say "CLIPPY_RC=$?"
stamp "BUILD_START"
cargo build -j 2 -p nudge-server --bin nudge-server >> "$LOG" 2>&1
say "BUILD_RC=$?"
stamp "MODULE_PURE_START"
NUDGE_TEST_DATABASE_URL= NUDGE_REQUIRE_REDIS_TESTS= cargo test -j 2 -p nudge-server --lib -- \
  metadata::api::tests >> "$LOG" 2>&1
say "MODULE_PURE_RC=$?"
grep -E '^test result:' "$LOG" | tail -1 | sed 's/^/MODULE_PURE_/' >> "$LOG"
stamp "MODULE_DB_START"
NUDGE_TEST_DATABASE_URL="$DB" cargo test -j 2 -p nudge-server --lib -- upload >> "$LOG" 2>&1
say "MODULE_DB_RC=$?"
grep -c 'panicked at' "$LOG" | sed 's/^/PANIC_LINES_THROUGH_DB_LEG=/' >> "$LOG"
grep -E '^test result:' "$LOG" | tail -1 | sed 's/^/MODULE_DB_/' >> "$LOG"

stamp "SERVER_START"
pkill -f "$WT/rust/target/debug/nudge-server" 2>/dev/null
sleep 2
say "SERVER_OLD_PROCS=$(ps -axo pid,command | grep -c "$WT/rust/target/debug/nudge-server")"
"$WT/rust/target/debug/nudge-server" > "$PDIR/server-$PORT.log" 2>&1 &
say "SERVER_PID=$!"
sleep 9
say "SERVER_HEALTH=$(curl -s -o /dev/null -w '%{http_code}' "http://127.0.0.1:$PORT/healthz")"
python3 tools/mint-port-token.py "http://127.0.0.1:$PORT" "/tmp/mc-port-$PORT-token.json" >> "$LOG" 2>&1
say "MINT_PORT_RC=$?"

stamp "CENSUS_START"
python3 "$PDIR/capture-framing-status-census.py" > "$PDIR/legs-framing-status-census-$(date -u +%Y-%m-%d)-af.txt" 2>&1
say "CENSUS_RC=$?"
python3 "$PDIR/capture-framing-status-census-2.py" > "$PDIR/legs-framing-status-census-af-b.txt" 2>&1
say "CENSUS2_RC=$?"
python3 "$PDIR/capture-framing-status-census-3.py" > "$PDIR/legs-framing-status-census-af-3.txt" 2>&1
say "CENSUS3_RC=$?"
for f in "$PDIR"/legs-framing-status-census-*af*.txt; do
  say "AF_LEGS $(basename "$f") lines=$(wc -l < "$f" | tr -d ' ') status_divergent=$(grep -c 'DIVERGENT_STATUS' "$f") frame_divergent=$(grep -c 'DIVERGENT_FRAME' "$f") non_json=$(grep -c 'ref=[^ ]*non_json' "$f")"
done

mkdir -p /tmp/mc-af-pristine
for f in "$API" "$GQL" "$SVC"; do cp "$f" "/tmp/mc-af-pristine/$(basename "$f")"; done
stamp "FLIP_FRAMING_START"
sh "$PDIR/flip-pins-resolution.sh" >> "$LOG" 2>&1
say "FLIP_FRAMING_RC=$?"
cp /tmp/mc-parse-framing-resolution-flip.log "$PDIR/flip-log-framing-resolution-af.txt" 2>/dev/null
say "FRAMING_FLIP_RC_MARKERS=$(grep -cE 'RC=101 COMPILE_ERRORS=0 FAILED_LEGS=[1-9]' "$PDIR/flip-log-framing-resolution-af.txt")"
say "FRAMING_FLIP_RESTORE_FAILS=$(grep -c 'RESTORE_MATCH=0' "$PDIR/flip-log-framing-resolution-af.txt")"
say "FRAMING_FLIP_INCOMPLETE=$(grep -c 'APPLIED=0' "$PDIR/flip-log-framing-resolution-af.txt")"

stamp "FLIP_UPLOAD_START"
sh "$ODIR/flip-pins-upload.sh" >> "$LOG" 2>&1
say "FLIP_UPLOAD_RC=$?"
cp /tmp/mc-upload-gate-flip.log "$ODIR/flip-log-upload-gate.txt" 2>/dev/null
say "UPLOAD_FLIP_RC_MARKERS=$(grep -cE 'RC=101 COMPILE_ERRORS=0 FAILED_LEGS=[1-9]' "$ODIR/flip-log-upload-gate.txt")"
say "UPLOAD_FLIP_RESTORE_FAILS=$(grep -c 'RESTORE_MATCH=0' "$ODIR/flip-log-upload-gate.txt")"
say "UPLOAD_FLIP_INCOMPLETE=$(grep -c 'APPLIED=0' "$ODIR/flip-log-upload-gate.txt")"

say "RESTORED_MATCHES_PRISTINE=1"
for f in "$API" "$GQL" "$SVC"; do
  cmp -s "$f" "/tmp/mc-af-pristine/$(basename "$f")" || say "RESTORED_MATCHES_PRISTINE=0 for $(basename "$f")"
done
stamp "LEGS_DONE"
