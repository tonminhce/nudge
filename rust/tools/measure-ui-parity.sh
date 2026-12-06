#!/bin/sh
# Measure the UI tier two-sided and stamp an rc marker for every leg.
#
# rust/tools/ui-parity-scenarios.mjs already captures computed style + geometry + DOM attributes on
# both surfaces and diffs them with tolerance 0, but nothing ran the whole scenario list against the
# live reference on a freshly built binary, so the UI rows in rust/UI_PARITY.md were carried by
# per-topic hand captures. This runner owns that gap the same way measure-batch-ledger.sh owns the
# API tier: boot, prove the reference answers, run every scenario, and write a block that can be
# spliced between the ui-parity markers in rust/UI_PARITY.md.
#
# Read the markers, not the exit code of the wrapper: the node process exits 0 even when a scenario
# throws, and a scenario that never signed in measures nothing.
set -u

WORKTREE=$(CDPATH= cd -- "$(dirname -- "$0")/../.." && pwd)
# A lane builds into its own CARGO_TARGET_DIR (AGENTS.md: never share rust/target with the gate), so
# the binary has to be looked up there. Without this the lane's runner reports BIN_MISSING while the
# build it just did sits in /tmp, and the tempting workaround is a `cargo build` into the gate's dir.
BIN=${BIN:-${CARGO_TARGET_DIR:-$WORKTREE/rust/target}/debug/nudge-server}
DIST=$WORKTREE/rust/crates/front-app/dist
ENV_FILE=${NUDGE_MEASURE_ENV:-/tmp/nudge-server.env}
DB=${NUDGE_MEASURE_DB:-nudge_ui_parity}
PORT=${UI_PARITY_PORT:-3023}
CDP_PORT=${UI_PARITY_CDP_PORT:-9441}
# One scenario per node process, and the list is overridable so a lane iterating on a single map can
# re-run one leg in ~1 min instead of the whole tier. The full five are still the default, and the
# python blocks below read this same value so a filtered run never stamps a scenario as NOT_RUN for
# work it was never asked to do.
SCENARIOS=${SCENARIOS:-"welcome signin password toast objects"}
REF=${REFERENCE_PARITY_ORIGIN:-http://127.0.0.1:3001}
RUN_LABEL=${RUN_LABEL:-$(date -u +%Y-%m-%d)-$(git -C "$WORKTREE" rev-parse --short HEAD)-ui}
OUT=${OUT:-$WORKTREE/rust/parity/ui-tier/$RUN_LABEL}
LOG=${LOG:-/tmp/measure-ui-$(date -u +%H%M%S).log}

: > "$LOG"
say() { printf '%s\n' "$*" >> "$LOG"; }

say "START=$(date -u +%Y-%m-%dT%H:%M:%SZ)"
say "TIP=$(git -C "$WORKTREE" rev-parse --short HEAD)"
say "RUN_LABEL=$RUN_LABEL PORT=$PORT CDP_PORT=$CDP_PORT REF=$REF OUT=$OUT SCENARIOS=$SCENARIOS"

for tool in cargo node curl lsof; do
  command -v "$tool" >/dev/null 2>&1 || { say "ENV_MISSING=$tool"; exit 3; }
done
[ -r "$ENV_FILE" ] || { say "ENV_FILE_MISSING=$ENV_FILE"; exit 3; }
[ -d "$DIST" ] || { say "DIST_MISSING=$DIST (the app shell is what the browser renders)"; }

# Chrome for Testing only: ui-parity-cdp.mjs refuses the production bundle, and the puppeteer cache
# layout is <hash>/chrome-mac-<arch>/Google Chrome for Testing.app/Contents/MacOS/…
if [ -z "${CHROME_BIN:-}" ]; then
  for cache in "$HOME/.cache/puppeteer/chrome"/*; do
    for arch in chrome-mac-arm64 chrome-mac-x64; do
      cand="$cache/$arch/Google Chrome for Testing.app/Contents/MacOS/Google Chrome for Testing"
      [ -x "$cand" ] && CHROME_BIN=$cand
    done
  done
fi
[ -x "${CHROME_BIN:-}" ] || { say "CHROME_MISSING=no executable Chrome for Testing under ~/.cache/puppeteer/chrome (set CHROME_BIN)"; exit 3; }
case "$CHROME_BIN" in
  *"/Google Chrome.app/"*) say "CHROME_REFUSED=production bundle"; exit 3 ;;
esac
say "CHROME=$CHROME_BIN"
export CHROME_BIN

if [ "${SKIP_BUILD:-0}" = 1 ]; then
  say "BUILD_SKIPPED=1"
else
  ( cd "$WORKTREE/rust" && cargo build -j 2 -p nudge-server ) >> "$LOG" 2>&1
  say "BUILD_RC=$?"
fi
[ -x "$BIN" ] || { say "BIN_MISSING=$BIN"; exit 1; }
# Freshness has to be judged against the crates that actually reach each artifact. Scanning every
# crate under rust/crates made a frontend-only commit unmeasurable: nudge-server recompiles to the
# same bytes (cargo leaves the 22:04 binary alone), so the mtime scan sees the newer front-ui .rs
# files and exits BIN_STALE before the browser ever starts — while the bundle the browser renders is
# exactly what did change. cargo metadata gives the real dependency closure of each artifact.
crate_dirs=$(python3 - "$WORKTREE" <<'PY' 2>>"$LOG"
import json, os, subprocess, sys

wt = sys.argv[1]
try:
    meta = json.loads(subprocess.check_output(
        ["cargo", "metadata", "--no-deps", "--offline", "--format-version", "1",
         "--manifest-path", os.path.join(wt, "rust", "Cargo.toml")],
        text=True, stderr=subprocess.DEVNULL))
except Exception as exc:
    sys.stderr.write("CRATE_METADATA_FAILED=%s\n" % type(exc).__name__)
    raise SystemExit(3)

roots = {p["name"]: os.path.dirname(p["manifest_path"]) for p in meta["packages"]}
edges = {p["name"]: [d["name"] for d in p["dependencies"]
                    if d["name"] in roots and d.get("kind") is None]
         for p in meta["packages"]}


def closure(root):
    seen, stack = [], [root]
    while stack:
        name = stack.pop()
        if name in seen:
            continue
        seen.append(name)
        stack.extend(edges.get(name, []))
    return [roots[n] for n in seen if n in roots]


print(" ".join(closure("nudge-server")))
print(" ".join(closure("nudge-front-app")))
PY
)
if [ $? -ne 0 ]; then
  say "CRATE_CLOSURE_FAILED=no cargo metadata closure for nudge-server/nudge-front-app. Not a code verdict."
  exit 3
fi
server_dirs=$(printf '%s\n' "$crate_dirs" | sed -n 1p)
wasm_dirs=$(printf '%s\n' "$crate_dirs" | sed -n 2p)
[ -n "$server_dirs" ] && [ -n "$wasm_dirs" ] || { say "CRATE_CLOSURE_EMPTY=server=[$server_dirs] wasm=[$wasm_dirs]"; exit 3; }
say "CRATE_CLOSURE server=$(echo "$server_dirs" | wc -w | tr -d ' ') wasm=$(echo "$wasm_dirs" | wc -w | tr -d ' ')"
stale=$(for d in $server_dirs; do find "$d" -type f -name '*.rs' -newer "$BIN" 2>/dev/null; done | head -3)
if [ -n "$stale" ]; then
  say "BIN_STALE=1$(printf '%s' "$stale" | tr '\n' ' ')"
  exit 1
fi
say "BIN_FRESH=1"

# The browser renders crates/front-app/dist, not the Rust sources, so a stale bundle measures a
# frontend that no longer exists. The first trial run of this wrapper hit exactly that:
# dist/nudge-front-app-*_bg.wasm still embedded the "auth/check-user" REST call that
# rust/crates/server/src/auth/routes.rs:424 pins as removed, and 10 front-app .rs files (including the
# whole ui-parity fold) were newer than dist/index.html. Without this guard the diff counts are a
# verdict on an old build, which is worse than no number.
dist_scan() {
  for d in $wasm_dirs "$WORKTREE/rust/crates/front-app/assets"; do
    find "$d" -type f \( -name '*.rs' -o -name '*.css' -o -name '*.html' \) -newer "$1" 2>/dev/null
  done | grep -v '/dist/' | head -3
}
dist_anchor=$(ls -t "$DIST"/*_bg.wasm "$DIST/index.html" 2>/dev/null | head -1)
[ -n "$dist_anchor" ] || { say "DIST_MISSING=$DIST: rebuild with sh rust/tools/build-frontend.sh"; exit 3; }
stale_dist=$(dist_scan "$dist_anchor")
if [ -n "$stale_dist" ]; then
  say "DIST_STALE=1$(printf '%s' "$stale_dist" | tr '\n' ' ')"
  if [ "${UI_SKIP_FRONTEND_BUILD:-0}" = 1 ]; then
    say "FRONTEND_BUILD_SKIPPED=1: the browser would measure a bundle older than the sources. Not a code verdict."
    exit 3
  fi
  command -v trunk >/dev/null 2>&1 || { say "TRUNK_MISSING=no trunk on PATH, so dist cannot be rebuilt. Not a code verdict."; exit 3; }
  ( cd "$WORKTREE/rust" && sh tools/build-frontend.sh ) >> "$LOG" 2>&1
  say "FRONTEND_BUILD_RC=$?"
  dist_anchor=$(ls -t "$DIST"/*_bg.wasm "$DIST/index.html" 2>/dev/null | head -1)
  stale_dist=$(dist_scan "$dist_anchor")
  [ -z "$stale_dist" ] || { say "DIST_STILL_STALE=1$(printf '%s' "$stale_dist" | tr '\n' ' '): the rebuild did not land. Not a code verdict."; exit 3; }
fi
say "DIST_FRESH=1 anchor=$(basename "$dist_anchor")"

# The reference has to answer before any scenario runs, otherwise the "reference" surface is an empty
# page and every diff reads as a port-side improvement.
ref_rc=$(curl -s -o /dev/null -w '%{http_code}' --max-time 8 "$REF/healthz" 2>/dev/null || echo 000)
[ "$ref_rc" = 200 ] || { say "REF_READY=0 healthz=$ref_rc: the UI tier is unmeasurable until twenty-ref answers. Not a code verdict."; exit 3; }
say "REF_READY=1"

for creds in "${NUDGE_PARITY_CREDS:-/tmp/nudge-parity-creds.json}" "${REFERENCE_PARITY_CREDS:-/tmp/nudge-ref-creds.json}"; do
  [ -r "$creds" ] || say "CREDS_MISSING=$creds (the signed-in scenarios cannot sign in; a run with 0 differences on a login page is not parity)"
done

if lsof -nP -iTCP:"$PORT" -sTCP:LISTEN -t >/dev/null 2>&1; then
  say "PORT_BUSY=$PORT pid=$(lsof -nP -iTCP:$PORT -sTCP:LISTEN -t | tr '\n' ' ')"
  exit 1
fi

set -a
. "$ENV_FILE"
set +a
# Source first, override second: the env file carries a PG_DATABASE_URL for the Homebrew :5444 server,
# which holds no parity database, so a boot that inherits it dies on "database does not exist" while
# every other stamp reads green.
# shellcheck source=/dev/null
. "$(dirname "$0")/pg-shared.sh"
PG_DATABASE_URL=$(nudge_pg_url "$DB")
if REDIS_URL=$(nudge_redis_url_live); then
  export PG_DATABASE_URL REDIS_URL
else
  say "REDIS_UNREACHABLE=no redis answered. Not a code verdict."
  exit 3
fi
secret_env=$(nudge_app_secret_env "$PG_DATABASE_URL" || true)
case "$secret_env" in
  CURRENT) : ;;
  '') say "ENV_APP_SECRET_MISMATCH=no /tmp env file signs $DB's key: the boot cannot decrypt its own signing key. Not a code verdict."
      exit 3 ;;
  *) APP_SECRET=$(nudge_env_value "$secret_env" APP_SECRET)
     [ -n "$APP_SECRET" ] || { say "ENV_APP_SECRET_ADOPT_FAILED=$secret_env"; exit 3; }
     export APP_SECRET ;;
esac

SERVER_LOG="/tmp/measure-ui-server-$$.log"
NODE_PORT="$PORT" \
SERVER_URL="http://127.0.0.1:$PORT" \
FRONTEND_URL="http://localhost:$PORT" \
NUDGE_FRONTEND_DIST="$DIST" \
SKIP_MIGRATIONS=true \
"$BIN" > "$SERVER_LOG" 2>&1 &
SERVER_PID=$!
trap 'kill "$SERVER_PID" 2>/dev/null || true' EXIT INT TERM

ready=0
for _ in 1 2 3 4 5 6 7 8 9 10 11 12 13 14 15; do
  if curl -s -o /dev/null --max-time 3 "http://127.0.0.1:$PORT/healthz"; then
    owners=$(lsof -nP -iTCP:"$PORT" -sTCP:LISTEN -t 2>/dev/null | tr '\n' ' ')
    case " $owners" in
      *" $SERVER_PID "*) ready=1 ;;
      *) say "PORT_OWNER_MISMATCH expected=$SERVER_PID got=$owners"; exit 1 ;;
    esac
    break
  fi
  sleep 2
done
[ "$ready" = 1 ] || { say "PORT_READY=0"; tail -12 "$SERVER_LOG" >> "$LOG"; exit 1; }
say "PORT_READY=1 PID=$SERVER_PID"

# The auth plane renders the workspace the origin resolves to, and that name drives the heading text,
# the badge glyph and the badge colour seed. A ledger re-seed adds a newer workspace, so the port can
# answer with its own name while the reference still shows its demo one — that is a fixture event, not
# a style verdict, and it used to arrive as ~35 divergence rows. Normalize the served row only.
IDENTITY_TARGET=${UI_IDENTITY_TARGET:-My Workspace}
identity_probe() {
  curl -s --max-time 10 -X POST "http://127.0.0.1:$PORT/metadata" \
    -H 'content-type: application/json' \
    -d "{\"query\":\"query { getPublicWorkspaceDataByDomain(origin: \\\"http://127.0.0.1:$PORT\\\") { id displayName } }\"}" \
    | python3 -c '
import json, sys
try:
    workspace = (json.load(sys.stdin).get("data") or {}).get("getPublicWorkspaceDataByDomain") or {}
except Exception:
    print("  ")
else:
    print(workspace.get("id") or "", workspace.get("displayName") or "")
' 2>/dev/null
}
read -r served_id served_name <<EOF
$(identity_probe)
EOF
case "$served_id" in
  *[!0-9a-fA-F-]*|"") say "UI_IDENTITY=skipped served_id_shape=invalid"; normalized=0 ;;
  *)
    identity_rc=0
    if [ "$served_name" = "$IDENTITY_TARGET" ]; then
      normalized=0
    else
      safe_target=$(printf '%s' "$IDENTITY_TARGET" | tr -d "'\"\\")
      nudge_psql "$DB" -qtA \
        -c "update core.workspace set \"displayName\" = '$safe_target' where id = '$served_id'" \
        >> "$LOG" 2>&1
      identity_rc=$?
      read -r _ served_name <<EOF
$(identity_probe)
EOF
      normalized=1
    fi
    say "UI_IDENTITY target=$IDENTITY_TARGET served_id=$served_id served_name=$served_name normalized=$normalized update_rc=$identity_rc"
    ;;
esac

mkdir -p "$OUT"

# A re-seed has to land between the boot and the first scenario: seed-parity-fixture.py speaks GraphQL
# to the live origin, and the row legs only score whatever person rows exist at capture time. Without
# this hook a fixture change cannot be measured by this instrument at all — it only reads a database
# somebody else seeded.
if [ -n "${UI_PRE_RUN_CMD:-}" ]; then
  say "UI_PRE_RUN_BEGIN"
  NUDGE_PORT_ORIGIN="http://127.0.0.1:$PORT" sh -c "$UI_PRE_RUN_CMD" >> "$LOG" 2>&1
  say "UI_PRE_RUN_RC=$?"
fi

# One node process per scenario: ui-parity-scenarios.mjs:335 runs its list in a bare loop, so a
# scenario whose prepare step throws kills every scenario after it. The first trial lost `objects`
# that way — `toast` threw on the port side and the run reported 3/5 with no reason attached. Separate
# logs per scenario are what makes a NOT_RUN attributable instead of a shared stderr soup.
SCEN_LOG_DIR="/tmp/measure-ui-scen-$$"
mkdir -p "$SCEN_LOG_DIR"
: > "$SCEN_LOG_DIR/rcs.txt"
for scenario in $SCENARIOS; do
  REFERENCE_PARITY_ORIGIN="$REF" NUDGE_PARITY_ORIGIN="http://127.0.0.1:$PORT" NUDGE_PARITY_PORT="$PORT" \
    node "$WORKTREE/rust/tools/ui-parity-scenarios.mjs" --port "$CDP_PORT" --directory "$OUT" \
      --scenario "$scenario" \
    > "$SCEN_LOG_DIR/$scenario.log" 2>&1
  printf '%s %s\n' "$scenario" "$?" >> "$SCEN_LOG_DIR/rcs.txt"
done
UI_RC=$(awk '$2 != 0 { n++ } END { print n + 0 }' "$SCEN_LOG_DIR/rcs.txt")
# Not an exit code: the count of scenarios whose node process failed. MEASURE_RC-style names are
# reserved for the API tier's single-process run, and reusing it here would read as an rc.
say "UI_SCENARIO_FAILURES=$UI_RC"

# One line per scenario, from the runner's own summary plus the artifact it stored, and the rc of the
# node process that owned it. A scenario with no diff artifact is NOT_RUN with its reason, never 0.
python3 - "$WORKTREE" "$OUT" "$SCEN_LOG_DIR" "$RUN_LABEL" "$UI_RC" "$SCENARIOS" >> "$LOG" 2>&1 <<'PY'
import json
import os
import re
import sys

worktree, out, scendir, label, rc, scenario_list = sys.argv[1:7]
rcs = dict(l.split()[:2] for l in open(os.path.join(scendir, "rcs.txt")) if l.strip())
names = scenario_list.split()


def scan(name):
    path = os.path.join(scendir, "%s.log" % name)
    if not os.path.exists(path):
        return None, "no per-scenario log"
    text = open(path, encoding="utf-8", errors="replace").read()
    m = re.search(r"=== %s === differences (\d+)" % re.escape(name), text)
    for pat in (r"(MISSING_[A-Z_]+ [^\n]*)", r"(Error: [^\n]*Chrome for Testing[^\n]*)",
                r"(ENOTFOUND[^\n]*)", r"(^Error: [^\n]*)"):
        e = re.search(pat, text, re.M)
        if e:
            return (m.group(1) if m else None), e.group(1).strip()[:140]
    return (m.group(1) if m else None), "no diff artifact written"


ran = 0
for name in names:
    diff_path = os.path.join(out, "%s-diff.json" % name)
    stored = None
    if os.path.exists(diff_path):
        try:
            d = json.load(open(diff_path))
            stored = d.get("differenceCount", len(d.get("differences") or []))
        except Exception:
            stored = "unreadable"
    printed, why = scan(name)
    if stored is None:
        state = "NOT_RUN rc=%s reason=%s" % (rcs.get(name, "?"), why)
    elif printed is not None and str(printed) != str(stored):
        state = "STAMP_MISMATCH node=%s artifact=%s" % (printed, stored)
    else:
        state = "ran"
    ran += 1 if state == "ran" else 0
    print("UI_DIFFERENCES %s measured=%s artifact=%s%s %s"
          % (name, printed if printed is not None else "-",
             "%s-diff.json" % name if stored is not None else "absent",
             "" if stored is None else " count=%s" % stored, state))
print("SCENARIOS_RAN=%d/%d" % (ran, len(names)))
print("UI_INCOMPLETE=%d" % (len(names) - ran))
# A diff only compares the same page. If the port redirects off the scenario route, both captures are
# still written and the count looks like a style gap, so stamp where each side actually landed and
# refuse to treat a cross-page diff as parity evidence.
from urllib.parse import urlparse  # noqa: E402

invalid_surfaces = 0
fps = {}
missing_target = set()
for name in names:
    paths = {}
    declared = {}
    row_counts = {}
    for surface in ("reference", "nudge"):
        cap = os.path.join(out, "%s-%s.json" % (name, surface))
        url = ""
        sel = {}
        ready = ""
        route = ""
        fp = {}
        reqs = []
        if os.path.exists(cap):
            try:
                data = json.load(open(cap))
                url = (data.get("document") or {}).get("url") or ""
                sel = data.get("selectors") or {}
                ready = str(data.get("ready") or "")
                route = str(data.get("declaredRoute") or "")
                meta = data.get("capture") or {}
                fp = meta.get("fingerprint") or {}
                reqs = meta.get("requires") or []
            except Exception:
                url = "unreadable"
        paths[surface] = urlparse(url).path or "-"
        declared[surface] = urlparse(route).path if route else ""
        first = sel.get("rowFirst") if isinstance(sel, dict) else None
        if isinstance(first, dict) and first.get("found"):
            row_counts[surface] = first.get("matchCount")
        print("UI_URL %s %s=%s" % (name, surface, url or "-"))
        if declared[surface]:
            print("UI_ROUTE %s %s=%s" % (name, surface, declared[surface]))
        if sel or ready:
            found = sum(1 for v in sel.values() if isinstance(v, dict) and v.get("found"))
            print("UI_SURFACE %s %s selectors=%d/%d ready=%s"
                  % (name, surface, found, len(sel), ready or "n/a"))
            if sel and found == 0:
                invalid_surfaces += 1
                print("UI_NO_SELECTOR_HIT %s %s: no selector of this surface's map resolved, so the "
                      "count for this scenario describes an unrendered page, not a style gap"
                      % (name, surface))
        for key in reqs:
            node = sel.get(key) if isinstance(sel, dict) else None
            if not (isinstance(node, dict) and node.get("found")):
                missing_target.add(name)
                invalid_surfaces += 1
                print("UI_TARGET_MISSING %s %s: the scenario declares %r as its target state and that "
                      "selector did not resolve, so nothing in this capture proves the state was reached"
                      % (name, surface, key))
        if fp.get("domHash"):
            fps.setdefault(name, {})[surface] = {
                "dom": fp["domHash"],
                "png": fp.get("pngSha256") or "-",
                "url": fp.get("url") or "-",
                "nodes": fp.get("nodeCount"),
                # `nodes` counts the whole document, and the reference's /welcome carries 1182 <link>
                # preloads inside <head> - so a page-structure reading has to come from this pair.
                "bodyNodes": fp.get("bodyNodeCount"),
                "headNodes": fp.get("headNodeCount"),
                # The two waits this instrument can prove from the artifact alone: `settleMs` is the one the
                # capture applied, `ready` is the outcome of the scenario's own readiness poll. A row about
                # whether the page had time to mount has to cite these, not a constant read out of the source.
                "settleMs": meta.get("settleMs"),
                "ready": ready or "-",
            }
    if "reference" in row_counts or "nudge" in row_counts:
        ref_rows = row_counts.get("reference", "-")
        port_rows = row_counts.get("nudge", "-")
        print("UI_ROW_COUNT %s reference=%s port=%s" % (name, ref_rows, port_rows))
        if ref_rows != port_rows:
            print("UI_ROW_COUNT_MISMATCH %s reference=%s port=%s: the two surfaces list a different "
                  "number of body rows, so the row legs score different records. Re-seed with "
                  "`python3 rust/tools/seed-parity-fixture.py <database>` — this is a fixture event, "
                  "not a style verdict" % (name, ref_rows, port_rows))
    if paths["reference"] != paths["nudge"]:
        print("UI_URL_MISMATCH %s reference=%s nudge=%s: this diff compares two different pages"
              % (name, paths["reference"], paths["nudge"]))
    # signin / password / toast all captured /welcome on BOTH surfaces in the first full run: the flow
    # never got past the welcome screen, so their differenceCount describes a sign-in page, not the
    # scenario target. Same path on both sides is not enough to make a row about the intended surface.
    # Drift is measured against the route the scenario itself declared, so a scenario that lives on
    # /welcome by design is no longer stamped as a failed sign-in.
    want = declared["nudge"] or declared["reference"]
    for surface in ("reference", "nudge"):
        landed = paths[surface]
        if not want or landed in ("-", want):
            continue
        print("UI_ROUTE_DRIFT %s %s declared=%s landed=%s: this capture is of a page the scenario "
              "never asked for, so its count is not evidence about the intended surface"
              % (name, surface, want, landed))
        if landed == "/welcome":
            print("UI_NOT_SIGNED_IN %s %s landed=/welcome: the signed-in flow did not take, so this "
                  "row is a sign-in-page diff (check the creds files and the sign-in scenario legs)"
                  % (name, surface))
# Two scenarios that render the same page are one measurement wearing two names. The first full run
# proved the shape of the bug: `signin` only focused the email field on /welcome and produced pixels
# byte-identical to `welcome`, so its count was the welcome diff counted twice. A fingerprint collision
# is recorded as unmeasured, never as a pass, and never as "measured equal".
collided = {}
shared = {}
for surface in ("reference", "nudge"):
    seen = {}
    for name, sides in fps.items():
        fp = sides.get(surface)
        if fp:
            seen.setdefault(fp["dom"], []).append(name)
    for dom, group in seen.items():
        if len(group) < 2:
            continue
        order = [one for one in names if one in group]
        landed = urlparse((fps[order[0]][surface].get("url") or "")).path.strip("/").split("/")[0]
        keep = next((one for one in order if one == landed), order[0])
        print("UI_DUPLICATE_SURFACE %s dom=%s scenarios=%s kept=%s: these captured the same rendered "
              "page, so only the row named after it measures a surface (the rest are unmeasured)"
              % (surface, dom, ",".join(sorted(group)), keep))
        for one in order:
            if one == keep:
                shared.setdefault(keep, set()).update(x for x in order if x != keep)
            else:
                collided.setdefault(one, set()).add(keep)
status = {}
for name in names:
    sides = fps.get(name, {})
    if not sides:
        state = "not_run"
    elif name in missing_target:
        state = "missing_target"
    elif name in collided:
        state = "duplicate_of:%s" % ",".join(sorted(collided[name]))
    else:
        state = "measured"
    route = "-"
    for fp in sides.values():
        path = urlparse(fp.get("url") or "").path
        if path and path != "/":
            route = path
            break
    status[name] = {"status": state, "route": route, "sides": sides,
                    "shares": sorted(shared.get(name, []))}
json.dump(status, open(os.path.join(out, "surface-status.json"), "w"), indent=2, sort_keys=True)
print("UI_SURFACE_STATUS=%s" % " ".join("%s=%s" % (n, status[n]["status"]) for n in names))
print("UI_INVALID_SURFACES=%d" % invalid_surfaces)
print("UI_SCREENSHOT_FILES=%d" % len([f for f in os.listdir(out) if f.endswith('.png')]))
print("UI_ARTIFACT_DIR=%s" % out)
print("UI_RC=%s" % rc)
PY

say "UI_TABLE_BEGIN"
python3 - "$OUT" "$SCEN_LOG_DIR" "$RUN_LABEL" "$SCENARIOS" >> "$LOG" 2>&1 <<'PY'
import json
import os
import re
import sys

out, scendir, label, scenario_list = sys.argv[1:5]
names = scenario_list.split()
lines = ["<!-- BEGIN GENERATED ui-parity-diff -->",
         "UI tier, measured two-sided against the live reference with `sh rust/tools/measure-ui-parity.sh`",
         "(computed style + geometry + DOM attributes, `tolerance: 0`, branding-only text ignored).",
         "Artifact dir: `%s`. `differences` is that directory's `<scenario>-diff.json` `differenceCount`;" % out,
         "`dom` fingerprints the captured page and `png` the screenshot, so a row whose `dom` repeats",
         "another row's is the same page measured twice and is printed as NOT_MEASURED, never as a pass.",
         ""]
if names != ["welcome", "signin", "password", "toast", "objects"]:
    lines.append("**Filtered run: this table covers `%s` only.**" % " ".join(names))
    lines.append("")
lines += ["| scenario | route | dom | png | differences | verdict |",
          "| --- | --- | --- | --- | --- | --- |"]
status = {}
status_path = os.path.join(out, "surface-status.json")
if os.path.exists(status_path):
    try:
        status = json.load(open(status_path))
    except Exception:
        status = {}
rows = []
for name in names:
    diff_path = os.path.join(out, "%s-diff.json" % name)
    n = None
    if os.path.exists(diff_path):
        try:
            d = json.load(open(diff_path))
            n = d.get("differenceCount", len(d.get("differences") or []))
        except Exception:
            n = None
    log = os.path.join(scendir, "%s.log" % name)
    why = ""
    if n is None:
        text = open(log, encoding="utf-8", errors="replace").read() if os.path.exists(log) else ""
        m = re.search(r"(MISSING_[A-Z_]+ [^\n]*)", text) or re.search(r"^Error: ([^\n]*)", text, re.M)
        why = " — %s" % (m.group(1).strip()[:90] if m else "no diff artifact written")
    entry = status.get(name) or {}
    state = entry.get("status") or ("not_run" if n is None else "measured")
    sides = entry.get("sides") or {}
    dom = (sides.get("nudge") or sides.get("reference") or {}).get("dom", "-")
    png = (sides.get("nudge") or sides.get("reference") or {}).get("png", "-")
    route = entry.get("route") or "-"
    if state == "measured":
        verdict = "measured equal" if n == 0 else "open"
        if entry.get("shares"):
            verdict += " (same page also captured by %s)" % ", ".join(
                "`%s`" % one for one in entry["shares"])
    elif state == "not_run":
        verdict = "NOT_MEASURED — scenario did not produce a diff%s" % why
    elif state == "missing_target":
        verdict = "NOT_MEASURED — target state never rendered"
    else:
        verdict = "NOT_MEASURED — same page as `%s`" % state.split(":", 1)[1]
    lines.append("| %s | %s | %s | %s | %s | %s |"
                 % (name, route, dom[:12], png[:12], n if n is not None else "-", verdict))
    rows.append("%s %s %s\n" % (name, "ran" if n is not None else "NOT_RUN", state))
lines += ["", "Generated by `rust/tools/measure-ui-parity.sh`, label `%s`." % label,
          "<!-- END GENERATED ui-parity-diff -->"]
print("\n".join(lines))
open(os.path.join(out, "ui-parity-block.md"), "w", encoding="utf-8").write("\n".join(lines) + "\n")
open(os.path.join(out, "scenario-status.txt"), "w", encoding="utf-8").write("".join(rows))
PY
say "UI_TABLE_END"

# A table with a NOT_RUN row is not a UI verdict. The first trial exited 0 on a 3/5 run and wrote
# SEEDED_UI_MEASURE_DONE=1, which is exactly the shape that gets published by mistake.
total=$(set -- $SCENARIOS; echo $#)
missing=$(awk '$2 != "ran" { n++ } END { print n + 0 }' "$OUT/scenario-status.txt" 2>/dev/null || echo "$total")
if [ "$missing" != 0 ] && [ "${UI_ALLOW_PARTIAL:-0}" != 1 ]; then
  say "UI_PARTIAL=$missing of $total scenarios produced no diff artifact: read the NOT_RUN reasons above. Set UI_ALLOW_PARTIAL=1 to write the block anyway."
  say "END=$(date -u +%Y-%m-%dT%H:%M:%SZ)"
  exit 1
fi
say "UI_PARTIAL=0"
say "SEEDED_UI_MEASURE_DONE=1"
say "END=$(date -u +%Y-%m-%dT%H:%M:%SZ)"
