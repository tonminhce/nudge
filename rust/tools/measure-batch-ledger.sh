#!/bin/sh
# Re-measure the API-surface ledger against a freshly built, freshly seeded port instance.
#
# The count in rust/UI_PARITY.md is only worth what the binary underneath it is worth: a stale
# nudge-server answering the seed and the measure is what produced the 85 phantom rows in the
# batch U pre-merge run. So this runner builds, proves freshness from the linker's own dependency
# list, owns both ports, and stamps an rc marker for every leg into its log. Read the markers, not
# the exit code of the wrapper.
#
# The generated ledger block lands in rust/parity/backend/api-surface-diff-$RUN_LABEL-ui-parity-block.md
# and is spliced into rust/UI_PARITY.md by hand; a run never rewrites the shared copy unless
# SYNC_UI_PARITY=1 is set while no other lane is editing it.
#
# Besides the API plane, this runner is also what keeps the nine UI/engine/metadata row families honest: KS
# (hotkeys), MO (motion), PR (row-level permissions), FO (`/metadata` field ORDER), UI (the DOM/geometry
# captures under `rust/parity/ui-tier`), DB (the backend schema/GraphQL plane), WF (the workflow/AI schema
# tier), AI (the MCP surface, from the tracked captures under
# `rust/parity/coverage-census-2026-12-05/mcp-ai`) and AB (the two-sided DOM scenarios and the route
# inventories under `rust/parity/coverage-census-2026-12-05/app-behavior`) are re-measured from
# tracked source and tracked captures on every run, and each leg refreshes its own marker-delimited region in
# the census ledger source (see the row-family section below).
# `ROW_FAMILIES_ONLY=1` runs those legs and nothing else - no build, no port, no database. Add
# `ROW_FAMILIES_LIVE_ORIGIN=http://127.0.0.1:<port>` (with `NUDGE_PORT_TOKEN_FILE`) to also run the PR tier's
# live pass against a port the caller already booted, which is the only writer of the PR region.
set -u

WORKTREE=$(CDPATH= cd -- "$(dirname -- "$0")/../.." && pwd)
# Overridable because a lane may not build into the gate's `rust/target` (AGENTS.md): with SKIP_BUILD=1 a lane
# points these at its own CARGO_TARGET_DIR and the freshness guard below still reads THAT build's depfile, so
# an override cannot smuggle a stale binary past BIN_FRESH.
BIN=${BIN:-$WORKTREE/rust/target/debug/nudge-server}
DEPINFO=${DEPINFO:-$WORKTREE/rust/target/debug/nudge-server.d}

DIST=$WORKTREE/rust/crates/front-app/dist
ENV_FILE=${NUDGE_MEASURE_ENV:-/tmp/nudge-server.env}
SEED_PORT=${SEED_PORT:-3027}
MEAS_PORT=${MEAS_PORT:-3021}
# The workspace the fixture seeds is taken from the parity token when one exists: re-provisioning the
# parity database through sign-up yields a new id, and a stale literal here made a run die as SEED_RC=1
# with no explanation of why. NUDGE_MEASURE_WS still wins.
TOKEN_WS=$(python3 -c 'import json;print(json.load(open("/tmp/nudge-token-mine.json")).get("workspaceId") or "")' 2>/dev/null)
WS=${NUDGE_MEASURE_WS:-${TOKEN_WS:-}}
DB=${NUDGE_MEASURE_DB:-nudge_ui_parity}
# shellcheck source=/dev/null
. "$(dirname "$0")/pg-shared.sh"
RUN_LABEL=${RUN_LABEL:-$(date -u +%Y-%m-%d)-$(git -C "$WORKTREE" rev-parse --short HEAD)-seeded}
LOG=${LOG:-/tmp/measure-ledger-$(date -u +%H%M%S).log}

: > "$LOG"
say() { printf '%s\n' "$*" >> "$LOG"; }

say "START=$(date -u +%Y-%m-%dT%H:%M:%SZ)"
say "TIP=$(git -C "$WORKTREE" rev-parse --short HEAD)"
say "RUN_LABEL=$RUN_LABEL SEED_PORT=$SEED_PORT MEAS_PORT=$MEAS_PORT"

for tool in cargo curl python3 lsof; do
  command -v "$tool" >/dev/null 2>&1 || { say "ENV_MISSING=$tool"; exit 3; }
done
[ -r "$ENV_FILE" ] || { say "ENV_FILE_MISSING=$ENV_FILE"; exit 3; }
[ -d "$DIST" ] || say "DIST_MISSING=$DIST (the REST leg needs the app-shell dist)"

# ---------------------------------------------------------------------------
# Row-family legs: KS (hotkeys), MO (motion), PR (row-level permissions), FO (`/metadata` field order),
# UI (the DOM/geometry captures under `rust/parity/ui-tier`), DB/WF/AI/AB (the backend plane, the workflow
# engine, the MCP/AI surface and the app-behavior pages), and CC (the census findings themselves).
#
# These tiers are scored from TRACKED SOURCE and TRACKED CAPTURES, so they need no binary, no token and
# no database - they run before the build so a batch still gets them when the build leg is skipped, and
# ROW_FAMILIES_ONLY=1 runs nothing else. Each emitter prints its ledger rows on stdout and the
# `<P>_MOVEMENT` comparison on stderr, and returns the shared exit rule from
# rust/parity/coverage-census-2026-12-05/parity_row_contract.py: 0 = nothing moved against the published rows,
# 1 = a row the ledger scores CLOSED is open in this measurement (a CODE verdict), 2 = the leg could not judge
# (an ENVIRONMENT event - never a code red, per the batch rules), 3 = improvement (only with
# --strict-improvement, which a batch does not pass).
#
# A leg also refreshes its own region inside the ledger source, between whole-line marker pairs named
# `census-<slug>-rows`, so the rows a batch publishes are the rows the code produces NOW rather than a paste
# from an earlier pass. The write is refused unless the region holds exactly one BEGIN and one END whole line
# (batch rule 3), and the emitter reads the ledger BEFORE the region is rewritten, so `*_LEG_RC` always judges
# the published states, not the ones this run is about to print.
#
# CC (the census tier's own findings) is the one family that JUDGES but never WRITES. Its rows are the findings
# narrative, spread across three hand tables, and wrapping them in a machine span would delete the prose that says
# how each was measured - the exact damage `f79d6ef4` fixed for KS. What it enforces instead is that a published
# row still cites something that exists: a CLOSED CC row whose `rust/...` path vanished, or whose `file:line` now
# sits past EOF or on a blank line, measures `OPEN-EVIDENCE` and returns rc 1. Measured the day it was written:
# CC-34 cited `rust/crates/server/src/workflow/template.rs:96`, a path that has never existed (the resolver is
# `workflow/variable/template.rs`), and every leg stayed green on it.
ROW_DIR=rust/parity/coverage-census-2026-12-05
ROW_LEDGER=${ROW_FAMILY_LEDGER:-$ROW_DIR/ledger-rows.md}
# The override is usually an absolute /tmp path (a scratch copy, to exercise the failure branches), so joining
# it onto $WORKTREE blindly produces a doubled path that reads as "no such file".
case "$ROW_LEDGER" in
  /*) ROW_LEDGER_PATH=$ROW_LEDGER ;;
  *) ROW_LEDGER_PATH=$WORKTREE/$ROW_LEDGER ;;
esac
ROW_WRITE=${ROW_FAMILIES_WRITE:-1}

# The PR tier's instrument is the permissions lane's own copy, not the census copy. Two measured reasons: the
# published region moved there with the rows, and the census copy's `add_rule` still selects
# `rules{ … predicates{ id operand value } }` - a subfield the reference's own `RowLevelPermissionRule` does not
# expose (asked today with a live token: 7 fields, no `predicates`), so validation refuses the whole mutation and
# the enforcement leg lands `rule_sql=0`, which is a refused write, not a filter verdict.
PR_LEG=${PR_FAMILY_EMITTER:-rust/parity/permissions/emit-permission-rows.py}
PR_LEG_LEDGER=${PR_FAMILY_LEDGER:-rust/parity/permissions/ledger-rows.md}
case "$PR_LEG_LEDGER" in
  /*) PR_LEG_LEDGER_PATH=$PR_LEG_LEDGER ;;
  *) PR_LEG_LEDGER_PATH=$WORKTREE/$PR_LEG_LEDGER ;;
esac

# write_region <FAM> <slug> <rows_file> [ledger] - replace the family's marker-delimited region in the ledger
# source with the rows this run printed. The ledger defaults to `$ROW_LEDGER_PATH`; a family whose rows live in
# another file passes its own, otherwise the writer looks for the marker pair in the census file, finds none, and
# the region is never written (measured on BM121: `PR_BLOCK_UNMARKED=1 pairs=0/0 rows_not_written=120` while the
# `census-pr-rows` pair sat intact in `rust/parity/permissions/ledger-rows.md:17`). Refused unless the file holds
# exactly one whole-line pair for that family
# (batch rule 3) and the emitter actually produced rows, so a crashed or renamed emitter cannot delete the
# family's published rows.
write_region() {
  fam=$1; slug=$2; rows_file=$3; target_ledger=${4:-$ROW_LEDGER_PATH}
  python3 - "$fam" "$slug" "$target_ledger" "$rows_file" <<'PY' >>"$LOG" 2>&1
import os
import re
import sys

fam, slug, ledger, rows_file = sys.argv[1:5]
# NOT "BEGIN GENERATED ...": fold.sh splices this whole file into the `GENERATED coverage-census-rows` span of
# rust/UI_PARITY.md, and a whole-span reader ends a block at the first `END GENERATED` line it meets. With the
# word here, the published block was measured at STATE_ROWS=50 - the 104 KS/MO/PR rows were dropped from the
# census tally and counted as their own blocks. These regions are ledger-source anchors, not generated blocks.
BEGIN = "<!-- BEGIN census-%s-rows -->" % slug
END = "<!-- END census-%s-rows -->" % slug
if not os.path.exists(ledger):
    print("%s_BLOCK_LEDGER_MISSING=1 path=%s" % (fam, ledger))
    sys.exit(0)
text = open(ledger, encoding="utf8").read()
begins = len(re.findall(r"^%s$" % re.escape(BEGIN), text, re.M))
ends = len(re.findall(r"^%s$" % re.escape(END), text, re.M))
rows = [l.rstrip("\n") for l in open(rows_file, encoding="utf8") if l.startswith("| %s-" % fam)]
if begins != 1 or ends != 1:
    print("%s_BLOCK_UNMARKED=1 pairs=%d/%d rows_not_written=%d" % (fam, begins, ends, len(rows)))
    print("%s_BLOCK_NOTE=the ledger source has no single marker pair for this family, so the batch refuses to "
          "write it rather than splice beside a partial marker (rule 3)" % fam)
    sys.exit(0)
if not rows:
    # An emitter that exits 0 without printing its rows (a renamed prefix, a crashed helper) would otherwise
    # "successfully" delete every published row for this family.
    print("%s_BLOCK_EMPTY=1 the emitter printed no | %s- rows, so the region is left untouched" % (fam, fam))
    sys.exit(0)
# Whole-line anchors, not `text.index(BEGIN)`. The ledger's narrative sections quote the marker inside backticks
# (`the region between \`<!-- BEGIN census-ks-rows -->\` and its END marker`), and an unanchored substring search
# lands on that prose. Measured on the KS family: `i` fell on the quoted mention, `j` on the real END line, and
# the write replaced 442 lines - the whole `KS-1 census findings`, `BM8 post-fold` and `BM12 post-fold` history -
# with the 39 row lines, while still printing `KS_BLOCK_WRITTEN=1 rows_now=39` as a success.
b = re.search(r"^%s$" % re.escape(BEGIN), text, re.M)
e = re.search(r"^%s$" % re.escape(END), text, re.M)
if not e or e.start() <= b.start():
    print("%s_BLOCK_ORDER=1 begin=%d end=%s rows_not_written=%d - the marker pair does not enclose a body, so the "
          "region is left untouched" % (fam, b.start(), e.start() if e else "none", len(rows)))
    sys.exit(0)
i = b.start()
j = e.end()
current = text[i:j].splitlines()[1:-1]
if current == rows:
    print("%s_BLOCK_UNCHANGED=1 rows=%d" % (fam, len(rows)))
    sys.exit(0)
new = BEGIN + "\n" + "\n".join(rows) + "\n" + END
open(ledger, "w", encoding="utf8").write(text[:i].rstrip("\n") + "\n" + new + "\n" + text[j:].lstrip("\n"))
print("%s_BLOCK_WRITTEN=1 rows_before=%d rows_now=%d" % (fam, len(current), len(rows)))
PY
  say "${fam}_BLOCK_STEP_RC=$?"
}

regression_legs=0
unjudged_legs=0
legs_run=0             # counted, not hardcoded: the stamp once read `LEGS=3` after a fourth family was added
live_regressions=0   # the in-window PR --live pass, counted apart from the pre-build legs

pr_live_pass() {
  # The emitter's --live pass, and the only writer of the PR region. The origin is the port this instrument
  # seeded, unless a caller that owns its own booted port hands one over: a lane may not build into the gate's
  # `rust/target`, so it can still publish its rows without dragging the whole api-surface battery along.
  origin=${ROW_FAMILIES_LIVE_ORIGIN:-http://127.0.0.1:$SEED_PORT}
  live_out=$(mktemp)
  live_err=$(mktemp)
  ( cd "$WORKTREE" && NUDGE_PORT_ORIGIN="$origin" \
      NUDGE_PORT_TOKEN_FILE="${NUDGE_PORT_TOKEN_FILE:-/tmp/nudge-token-mine.json}" \
      python3 "$PR_LEG" --live \
      --json "$ROW_DIR/permissions/pr-rows.json" --ledger "$PR_LEG_LEDGER_PATH" ) >"$live_out" 2>"$live_err"
  live_rc=$?
  say "PR_LEG_SOURCE=$PR_LEG PR_LEG_LEDGER=$PR_LEG_LEDGER_PATH"
  grep -hE '^PR_(MOVEMENT|TALLY|IDS|XCHECK|REGRESSION|ROW_NO_LONGER_EMITTED|CEILINGED|PRECONDITION|LIVE|RLS|FIELD)' "$live_out" "$live_err" >>"$LOG"
  say "PR_LIVE_LEG_RC=$live_rc"
  case "$live_rc" in
    0) : ;;
    1) live_regressions=$((live_regressions + 1)); say "PR_LIVE_VERDICT=a CLOSED root-surface row reads open on the live port" ;;
    2) say "PR_LIVE_VERDICT=refused (a canonical leg is live) or not judgeable - the offline rows stand, and this batch has no root-surface reading" ;;
    *) say "PR_LIVE_VERDICT=unexpected rc, treated as not-judged" ;;
  esac
  if [ "$ROW_WRITE" = 1 ] && [ "$live_rc" != 2 ]; then
    say "PR_REGION_TARGET=$PR_LEG_LEDGER_PATH"
    write_region PR pr "$live_out" "$PR_LEG_LEDGER_PATH"
  else
    say "PR_REGION_UNREFRESHED=1 rc=$live_rc ROW_FAMILIES_WRITE=$ROW_WRITE - the published PR rows are the"
    say "PR_REGION_UNREFRESHED_NOTE=last live reading, not this run's; the root surface is unmeasured in this batch"
  fi
  rm -f "$live_out" "$live_err"
  say "ROW_FAMILY_LIVE_REGRESSION=$live_regressions"
}

for spec in "KS:hotkeys:emit-hotkey-rows.py" "MO:motion:emit-motion-rows.py" "PR:permissions:emit-permission-rows.py" \
            "FO:field-order:emit-field-order-rows.py" "UI:ui:emit-ui-rows.py" \
            "DB:backend:emit-db-rows.py" "WF:workflow:emit-workflow-rows.py" \
            "AI:mcp-ai:emit-ai-rows.py" "AB:app-behavior:emit-ab-rows.py" \
            "CC:census:emit-cc-rows.py"; do
  fam=${spec%%:*}                      # the ledger id prefix and the marker slug owner: KS, MO, PR, FO, UI, DB
  rest=${spec#*:}
  dir=${rest%%:*}                      # the tier directory: hotkeys, motion, permissions, field-order, ui
  script=${rest#*:}
  slug=$(printf '%s' "$fam" | tr 'A-Z' 'a-z')
  legs_run=$((legs_run + 1))
  if [ "$fam" = PR ]; then leg_path=$PR_LEG; leg_ledger=$PR_LEG_LEDGER_PATH; else leg_path="$ROW_DIR/$dir/$script"; leg_ledger=$ROW_LEDGER_PATH; fi
  [ -r "$WORKTREE/$leg_path" ] || { say "${fam}_LEG_ABSENT=$leg_path"; unjudged_legs=$((unjudged_legs + 1)); continue; }
  rows_out=$(mktemp)
  leg_err=$(mktemp)
  # The tracked `<slug>-rows.json` is what the batch publishes, so each leg writes its own. PR is the
  # exception: the tracked file holds the published LIVE reading, and an offline pass scores 22 of those
  # rows CEILING that a booted port answers CLOSED (measured: CLOSED=37 CEILING=42 against the live 68/11).
  # Measured the old way too - this leg used to write that path offline and silently replace the live
  # artifact - so PR judges from a scratch copy and the published file stays the live reading until the
  # in-window `--live` pass refreshes it.
  if [ "$fam" = PR ]; then rows_json=$(mktemp); else rows_json="$ROW_DIR/$dir/$slug-rows.json"; fi
  # ROW_FAMILY_LEDGER is an author knob, and it redirects BOTH halves - the judgement the emitter makes and
  # the region the rows are written into - so a scratch copy can exercise the failure branches without a batch
  # ever having to lie about which ledger it measured.
  if [ "$fam" = PR ] || [ -n "${ROW_FAMILY_LEDGER:-}" ]; then
    ( cd "$WORKTREE" && python3 "$leg_path" --json "$rows_json" \
        --ledger "$leg_ledger" ) >"$rows_out" 2>"$leg_err"
  else
    ( cd "$WORKTREE" && python3 "$leg_path" --json "$rows_json" ) >"$rows_out" 2>"$leg_err"
  fi
  leg_rc=$?
  if [ "$fam" = PR ]; then
    if [ -e "$ROW_DIR/$dir/$slug-rows.json" ]; then untouched=1; else untouched=0; fi
    say "PR_JSON_TARGET=scratch published_artifact_present=$untouched"
  fi
  # MO_PAIR/PR_PAIR name which capture pairs actually contributed rows this run: without them the log shows
  # the tier total only, and a pair that silently disappeared from disk would read as "the tier got shorter".
  # MO_KINDSCAN is the MO tier's independent recount of its own element-kind claim, kept out of the row text so
  # a capture that starts producing real kind flips shows up as a number rather than as five identical notes.
  grep -hE "^${fam}_(MOVEMENT|TALLY|IDS|XCHECK|REGRESSION|ROW_NO_LONGER_EMITTED|CEILINGED|RLS|FIELD|PAIR|KINDSCAN|SCOPES|SELFCONTRADICTION|DEAD_PROOF|LEG_BROKEN)" "$rows_out" "$leg_err" >>"$LOG"
  say "${fam}_LEG_RC=$leg_rc"
  case "$leg_rc" in
    0) : ;;
    1) regression_legs=$((regression_legs + 1)); say "${fam}_VERDICT=a row the published ledger scores CLOSED reads open in this measurement" ;;
    2) unjudged_legs=$((unjudged_legs + 1)); say "${fam}_VERDICT=could not judge (environment event, not a code verdict)" ;;
    *) unjudged_legs=$((unjudged_legs + 1)); say "${fam}_VERDICT=unexpected rc, treated as not-judged" ;;
  esac
  if [ "$ROW_WRITE" != 1 ]; then
    say "${fam}_BLOCK_WRITE_SKIPPED=1 ROW_FAMILIES_WRITE=$ROW_WRITE"
  elif [ "$fam" = PR ]; then
    # PR is written by the --live pass below, never here. Measured: this leg, run without a booted port,
    # printed PR_BLOCK_WRITTEN rows_before=84 rows_now=84 while turning 22 live-resolved CLOSED rows back into
    # CEILING - the same row count, so every existing movement term read 0 and the ledger downgraded silently.
    say "PR_BLOCK_WRITE_DEFERRED=1 the region belongs to the in-window --live pass; this leg only judges"
  elif [ "$fam" = CC ]; then
    # The CC rows are the census findings in their own narrative tables; no `census-cc-rows` span exists and none
    # should, because splicing them out of their prose is how 402 lines of history were lost once (`f79d6ef4`).
    say "CC_BLOCK_VERIFY_ONLY=1 no region is written - this leg asserts that every published CC row still cites"
    say "CC_BLOCK_VERIFY_ONLY_NOTE=an artifact that resolves in the tree (see CC_DEAD_PROOF lines above)"
  else
    write_region "$fam" "$slug" "$rows_out"
  fi
  rm -f "$rows_out" "$leg_err"
  # Only the scratch copy is removed: for KS/MO `rows_json` IS the tracked artifact the leg just wrote, and
  # putting it in this `rm` deleted `ks-rows.json` and `mo-rows.json` out of the working tree on the run that
  # introduced it (measured: `git status` showed both as `D`).
  [ "$fam" = PR ] && rm -f "$rows_json"
done
say "ROW_FAMILY_LEGS=$legs_run ROW_FAMILY_REGRESSION=$regression_legs ROW_FAMILY_UNJUDGED=$unjudged_legs"
say "ROW_FAMILY_LEDGER=$ROW_LEDGER_PATH"

# The row grammar of the machine-written regions, measured every run. A prose state cell inside one of them is not
# cosmetic: the published tally keys on that cell, so `CLOSED by BM8` counts as neither open nor closed and the row
# disappears from the count while still printing. Stamped, never gated - offenders here belong to other row families
# and other lanes, so the batch reports the number rather than failing on it.
python3 "$WORKTREE/rust/tools/check-ledger-grammar.py" "$ROW_LEDGER_PATH" "$WORKTREE/rust/UI_PARITY.md" \
  >>"$LOG" 2>&1 || say "LEDGER_GRAMMAR_NONZERO rc=$? - rows sit inside generated regions that the tally cannot count"
python3 "$WORKTREE/rust/tools/check-ledger-grammar.py" "$PR_LEG_LEDGER_PATH" "$WORKTREE/rust/UI_PARITY.md" \
  >>"$LOG" 2>&1 || say "PR_LEDGER_GRAMMAR_NONZERO rc=$? - the lane's own rows file has rows the tally cannot count"

if [ "${ROW_FAMILIES_ONLY:-0}" = 1 ]; then
  if [ -n "${ROW_FAMILIES_LIVE_ORIGIN:-}" ]; then
    # The caller owns the booted port (a lane measuring against its own CARGO_TARGET_DIR, never the gate's
    # rust/target), so the PR region can still be refreshed from a live reading here - and the api-surface
    # battery, which needs a reference token this run does not have, is not run at all.
    say "ROW_FAMILIES_ONLY=1 ROW_FAMILIES_LIVE_ORIGIN=$ROW_FAMILIES_LIVE_ORIGIN - no build, no seed, no api-surface measure"
    pr_live_pass
  else
    say "ROW_FAMILIES_ONLY=1 - no build, no seed, no measure: the legs above need no binary, port or database"
    say "ROW_FAMILY_LIVE_REGRESSION=0 PR_LIVE_PASS=skipped (ROW_FAMILIES_ONLY has no booted port)"
  fi
  say "END=$(date -u +%Y-%m-%dT%H:%M:%SZ)"
  exit 0
fi

if [ "${SKIP_BUILD:-0}" = 1 ]; then
  say "BUILD_SKIPPED=1"
else
  ( cd "$WORKTREE/rust" && cargo build -j 2 -p nudge-server ) >> "$LOG" 2>&1
  say "BUILD_RC=$?"
fi
[ -x "$BIN" ] || { say "BIN_MISSING=$BIN"; exit 1; }

stale=""
stale_count=0
if [ -r "$DEPINFO" ]; then
  srcs=$(sed 's/^[^:]*: //' "$DEPINFO" | tr -d '\n' | tr '\\' ' ' | tr -s ' ' '\n')
  dep_count=$(printf '%s\n' "$srcs" | grep -c '\.rs$')
  for src in $srcs; do
    case "$src" in *.rs) ;; *) continue ;; esac
    if [ -f "$src" ] && [ "$src" -nt "$BIN" ]; then
      stale="$stale $src"
      stale_count=$((stale_count + 1))
    fi
  done
  say "GUARD=depinfo sources=$dep_count newer_than_bin=$stale_count"
else
  stale=$(find "$WORKTREE/rust/crates/server" "$WORKTREE/rust/crates/core" -name '*.rs' -newer "$BIN" 2>/dev/null)
  say "GUARD=fallback-scan"
fi
if [ -n "$stale" ]; then
  say "BIN_STALE=1$stale"
  exit 1
fi
say "BIN_FRESH=1"

for port in "$SEED_PORT" "$MEAS_PORT"; do
  if lsof -nP -iTCP:"$port" -sTCP:LISTEN -t >/dev/null 2>&1; then
    say "PORT_BUSY=$port pid=$(lsof -nP -iTCP:$port -sTCP:LISTEN -t | tr '\n' ' ')"
    exit 1
  fi
done

set -a
. "$ENV_FILE"
set +a
# The differ mints its own expired port token, and it can only sign one the instance accepts if it reads
# the same file this script booted the server from. Name it instead of letting the child fall back to a
# hardcoded path: the fingerprint-matched secret is usually a different /tmp file.
export NUDGE_SERVER_ENV="$ENV_FILE"

# The env file is a hand-written /tmp artifact and it drifts: it carried PG_DATABASE_URL for the Homebrew
# server on :5444, which holds no parity database at all, so the seed server died with
# `database "nudge_ui_parity" does not exist` while BUILD_RC and BIN_FRESH both read green. AGENTS.md fixes
# one Postgres, so the measurement target is derived from the shared source of truth instead of inherited;
# REDIS_URL gets the same treatment because the file's port had no listener either.
env_pg_before="$PG_DATABASE_URL"
env_redis_before="$REDIS_URL"
PG_DATABASE_URL=$(nudge_pg_url "$DB")
if REDIS_URL=$(nudge_redis_url_live); then
  export PG_DATABASE_URL REDIS_URL
else
  say "REDIS_UNREACHABLE=no redis answered for $env_redis_before or 127.0.0.1:6379"
  exit 3
fi
say "ENV_PG_REWRITTEN=$(printf '%s' "$env_pg_before" | sed -E 's#://[^@]*@#://***@#') -> $(printf '%s' "$PG_DATABASE_URL" | sed -E 's#://[^@]*@#://***@#')"
say "ENV_REDIS_REWRITTEN=$env_redis_before -> $REDIS_URL"
# A server booted with a secret other than the one that provisioned this database cannot decrypt its
# own signing key, so /auth/sign-up answers 500 and the fixture silently has no workspace to seed.
secret_env=$(nudge_app_secret_env "$PG_DATABASE_URL" || true)
case "$secret_env" in
  CURRENT) say "ENV_APP_SECRET=matches the key id core.signingKey expects" ;;
  '') say "ENV_APP_SECRET_MISMATCH=no /tmp env file carries an APP_SECRET whose fingerprint matches $DB's signing key: sign-up will 500 with 'no encryption key matches the envelope key id'. Boot with the secret that provisioned the database. Not a code verdict."
      exit 3 ;;
  *) APP_SECRET=$(nudge_env_value "$secret_env" APP_SECRET)
     [ -n "$APP_SECRET" ] || { say "ENV_APP_SECRET_ADOPT_FAILED=$secret_env"; exit 3; }
     export APP_SECRET
     export NUDGE_SERVER_ENV="$secret_env"
     say "ENV_APP_SECRET_ADOPTED=$secret_env (that secret signed $DB's signing key)" ;;
esac

tables=""
if command -v psql >/dev/null 2>&1; then
  tables=$(psql "$PG_DATABASE_URL" -tAc \
    "select count(*) from information_schema.tables where table_schema='core';" 2>/dev/null | tr -d '[:space:]')
fi
say "SEED_DB_CORE_TABLES=${tables:-unknown}"
if [ "${tables:-0}" = "0" ]; then
  say "SEED_DB_EMPTY=$DB exists but has no core schema: run nudge_pg_recreate $DB then the fixture, do not measure"
  exit 3
fi
# What the fixture needs is a workspace row carrying a databaseSchema. A pinned id that no longer
# exists (the parity token outlived a database recreate) surfaces as `no workspace schema yet` inside
# the fixture, which reads as a tooling bug — so fall back to the fixture's own sign-up provisioning
# path and adopt the workspace id it just minted.
ws_schema=""
if command -v psql >/dev/null 2>&1; then
  ws_schema=$(psql "$PG_DATABASE_URL" -tAc \
    "select coalesce(\"databaseSchema\",'NO_SCHEMA') from core.workspace where id::text = '$WS';" 2>/dev/null | tr -d '[:space:]')
fi
say "SEED_WS=$WS ws_schema=${ws_schema:-ABSENT}"
if [ -z "$ws_schema" ] || [ "$ws_schema" = "NO_SCHEMA" ]; then
  say "SEED_WS_UNSEEDED=$WS -> provisioning through the fixture sign-up path instead of pinning"
  PIN_WS=""
else
  PIN_WS="$WS"
fi

# One identity end to end: the fixture signs in with the creds file, and the workspace it seeds is the
# pinned id. If those name different workspaces the metadata API rejects the fixture's relation create
# (the target object is not visible to that token) and SEED_RC=1 looks like a product regression.
# Called without a command substitution: the function exports the variable, and a `$(...)` capture would
# set it only in the subshell, leaving the fixture signed in as the default parity email while the pin
# names another workspace.
nudge_ledger_creds > /dev/null || true
CREDS_FILE="${NUDGE_PARITY_CREDS:-/tmp/nudge-parity-creds.json}"
say "SEED_CREDS=$CREDS_FILE"
creds_email=$(nudge_creds_email "$CREDS_FILE" | tr -d "'\"\\\\;")
own_ws=""
if [ -n "$creds_email" ] && command -v psql >/dev/null 2>&1; then
  own_ws=$(nudge_psql "$DB" -tAc \
    "select uw.\"workspaceId\" from core.\"userWorkspace\" uw join core.user u on u.id = uw.\"userId\"
     where u.email = '$creds_email' and uw.\"deletedAt\" is null order by uw.\"createdAt\" limit 1;" \
    2>/dev/null | tr -d '[:space:]')
fi
say "SEED_CREDS_EMAIL=$creds_email own_ws=${own_ws:-NO_MEMBERSHIP}"
if [ -n "$PIN_WS" ] && [ -n "$own_ws" ] && [ "$own_ws" != "$PIN_WS" ]; then
  say "SEED_IDENTITY_SPLIT=the creds email belongs to $own_ws while the pin is $PIN_WS: the fixture would seed a workspace its token cannot see. Not a code verdict."
  exit 3
fi

SEED_LOG="/tmp/measure-ledger-seed-$$.log"
NODE_PORT="$SEED_PORT" \
SERVER_URL="http://127.0.0.1:$SEED_PORT" \
FRONTEND_URL="http://localhost:$SEED_PORT" \
NUDGE_FRONTEND_DIST="$DIST" \
SKIP_MIGRATIONS=true \
"$BIN" > "$SEED_LOG" 2>&1 &
SEED_PID=$!
say "SEED_BIND=node_port=$SEED_PORT env_node_port=$(grep -oE '^NODE_PORT=.*' "$ENV_FILE" | tail -1)"
trap 'kill "$SEED_PID" 2>/dev/null || true' EXIT INT TERM

ready=0
for _ in 1 2 3 4 5 6 7 8 9 10 11 12 13 14 15; do
  if curl -s -o /dev/null --max-time 3 "http://127.0.0.1:$SEED_PORT/metadata"; then
    owners=$(lsof -nP -iTCP:"$SEED_PORT" -sTCP:LISTEN -t 2>/dev/null | tr '\n' ' ')
    case " $owners" in
      *" $SEED_PID "*) ready=1 ;;
      *) say "SEED_OWNER_MISMATCH expected=$SEED_PID got=$owners"; exit 1 ;;
    esac
    break
  fi
  sleep 2
done
[ "$ready" = 1 ] || { say "SEED_READY=0"; tail -12 "$SEED_LOG" >> "$LOG"; exit 1; }
say "SEED_READY=1 SEED_PID=$SEED_PID SEED_PORT=$SEED_PORT"

NUDGE_PORT_ORIGIN="http://localhost:$SEED_PORT" \
  python3 "$WORKTREE/rust/tools/seed-parity-fixture.py" "$DB" "$PIN_WS" \
  > "/tmp/measure-ledger-seedscript-$$.log" 2>&1
SEED_RC=$?
tail -20 "/tmp/measure-ledger-seedscript-$$.log" >> "$LOG"
say "SEED_RC=$SEED_RC PIN_WS=${PIN_WS:-UNPINNED}"
if [ "$SEED_RC" != 0 ]; then
  say "SEED_FAILED=rc=$SEED_RC: the fixture did not seed, so any ledger block from this run measures an empty workspace. Not a code verdict."
  exit 1
fi
# When the fixture took the sign-up path it created a new workspace, so the id the probe legs and the
# differ must use is the one in the token file it just rewrote, not the stale literal.
if [ -z "$PIN_WS" ]; then
  NEW_WS=$(python3 -c 'import json;print(json.load(open("/tmp/nudge-token-mine.json")).get("workspaceId") or "")' 2>/dev/null)
  if [ -n "$NEW_WS" ] && [ "$NEW_WS" != "$WS" ]; then
    say "SEED_WS_ADOPTED=$NEW_WS (was $WS)"
    WS="$NEW_WS"
  else
    say "SEED_WS_HELD=$WS"
  fi
fi
if command -v psql >/dev/null 2>&1; then
  PSQL=psql
elif [ -x /opt/homebrew/opt/postgresql@17/bin/psql ]; then
  PSQL=/opt/homebrew/opt/postgresql@17/bin/psql
else
  PSQL=""
fi
if [ -n "$PSQL" ]; then
  say "TARGET_PROBE_TYPES=$(nudge_psql "$DB" -tAc \
    "select type, count(*) from core.\"fieldMetadata\" where name=\$\$targetProbe\$\$ group by type;" | tr '\n' ';')"
fi

# The probe identity must be the reference's identity: the live reference's Admin role carries
# canAccessAllTools=false (read-only measurement on :3001) and the port's product default is false
# too (the DDL default and auth/service.rs both say false). A parity workspace whose Admin was
# promoted by a test fixture keeps canAccessAllTools=true, which hands the tool-bucket flag to the
# probe and makes the port answer 400 where the reference answers 403. Re-assert the product default
# for the probe's own workspace so the measurement compares like with like.
if [ -n "$PSQL" ]; then
  PROBE_ROLE_RESET=$(nudge_psql "$DB" -tAc "update core.role set \"canAccessAllTools\" = false where \"workspaceId\" = '$WS' and label = 'Admin';" 2>&1)
  say "PROBE_IDENTITY_ADMIN_TOOL_FLAG_RESET=$PROBE_ROLE_RESET"
  PROBE_ROLE_STATE=$(nudge_psql "$DB" -tAc "select label || ':' || \"canAccessAllTools\" from core.role where \"workspaceId\" = '$WS' order by label;" | tr '\n' ';')
  say "PROBE_IDENTITY_ROLES=$PROBE_ROLE_STATE"
fi

# The PR tier's live legs (the role/permission ROOT SURFACE: 15 reference mutations + 7 queries) need a booted
# port with a valid token, and this seeded instance is the only port this instrument owns. The port answers
# __schema only for a signed request - measured on a stale token it returns `GraphQL introspection has been
# disabled...` unsigned and `Token has expired.` signed, and the emitter turns either reading into CEILING rows
# naming the reason rather than into OPEN rows, so an environment miss can never look like a divergence. The
# emitted key set is constant, so this pass changes states and never the size of the region.
if [ "${PR_LIVE_PASS:-1}" = 1 ]; then
  pr_live_pass
fi

kill "$SEED_PID" 2>/dev/null || true
wait "$SEED_PID" 2>/dev/null || true
SEED_STOPPED_RC=$?
say "SEED_STOPPED=1 (wait rc=$SEED_STOPPED_RC)"
sleep 3

cd "$WORKTREE" || { say "WORKTREE_CD_FAILED=1"; exit 1; }
SYNC_UI_PARITY=${SYNC_UI_PARITY:-0} NUDGE_PORT=$MEAS_PORT RUN_LABEL=$RUN_LABEL \
  sh rust/tools/differ-fidelity-run.sh >> "$LOG" 2>&1
say "MEASURE_RC=$?"

# The DTO tier asserts a property of the row this batch just published rather than re-measuring the
# plane: the root leg re-derives compute_coverage's pairing from the tracked halves and the working
# tree, so a removed ROOT_TYPE_TEXTS edge goes red under a row that still claims 100%. rc 1 = the
# tie-out broke, rc 2 = an input is unusable (a missing or hollow half), never a code verdict.
python3 rust/tools/dto-field-parity-rootleg.py \
  --out "rust/parity/dto-field-parity/root-leg-batch-$RUN_LABEL.json" >> "$LOG" 2>&1
say "DTO_ROOTLEG_RC=$?"
python3 rust/tools/dto-field-parity-typelayer.py \
  --out "rust/parity/dto-field-parity/type-layer-batch-$RUN_LABEL.json" >> "$LOG" 2>&1
say "DTO_TYPELAYER_RC=$?"

say "SEEDED_MEASURE_DONE=1"
say "END=$(date -u +%Y-%m-%dT%H:%M:%SZ)"
