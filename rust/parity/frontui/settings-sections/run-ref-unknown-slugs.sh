#!/bin/sh
# Follow-up to run-ref-settings-sections.sh: separate the two unknown-slug cases on the reference, because
# they imply different port fixes. /settings/roles is a real reference section that this account may not be
# permitted to see (its nav did not list it); /settings/zz-not-a-section exists nowhere. If the bogus slug
# 404s and roles falls back, the port must distinguish "unparseable" from "unpermitted" in
# resolve_settings_section (front-app/src/settings.rs:103-116) rather than redirecting both.
set -eu
REPO=/Users/tonminh-mac/Documents/GitHub/nudge/.worktrees/front-ui
OUT="$REPO/rust/parity/frontui/settings-sections"
mkdir -p "$OUT"
REF_ORIGIN=$(python3 -c "import json;print(json.load(open('/tmp/nudge-ref-creds.json'))['origin'])")
for slug in roles zz-not-a-section; do
  CAPTURE_TARGET=reference CAPTURE_ORIGIN="$REF_ORIGIN" CAPTURE_ROUTE="/settings/$slug" \
  CAPTURE_MODE=html CAPTURE_SKIP_CLICK=1 CAPTURE_ROOT_EXPR="document.body" \
  CAPTURE_OUT="$OUT/ref-settings-$slug.json" \
    node "$REPO/rust/tools/capture-show-page.mjs" > "$OUT/ref-settings-$slug.log" 2>&1 || echo "probe_rc=$? slug=$slug"
done
python3 - "$OUT" <<'PY'
import glob, json, os, re
base = sys_argv = __import__("sys").argv[1]
NOT_FOUND = "The page you're seeking is either gone or never was"
for path in sorted(glob.glob(base + "/ref-settings-*.json")):
    d = json.load(open(path, encoding="utf-8"))
    html = d.get("html") or ""
    text = d.get("text") or ""
    nav = re.findall(r'href="(/settings/[a-z-]+)"', html)
    print(
        f"{os.path.basename(path)[:-5]:28s} href={str(d.get('href')).split('3001')[-1]:26s} "
        f"nodes={html.count('<'):5d} text={len(text):5d} not_found={NOT_FOUND in text} nav_items={len(set(nav))}"
    )
PY
