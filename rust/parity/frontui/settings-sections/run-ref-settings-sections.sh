#!/bin/sh
# Reference-side probe that settles CC-14/CC-15: does /settings/workflows render its OWN screen, or the
# same page another section renders (a fallback)? Discriminator: the four routes' resolved href plus the
# node count and the heading text of the captured root. Read-only page GETs against the live reference;
# nothing is typed into a mutation, no credential value is printed.
set -eu
REPO=/Users/tonminh-mac/Documents/GitHub/nudge/.worktrees/front-ui
OUT="$REPO/rust/parity/frontui/settings-sections"
mkdir -p "$OUT"
REF_ORIGIN=$(python3 -c "import json;print(json.load(open('/tmp/nudge-ref-creds.json'))['origin'])")
for slug in workflows ai-templates emails profile; do
  CAPTURE_TARGET=reference CAPTURE_ORIGIN="$REF_ORIGIN" CAPTURE_ROUTE="/settings/$slug" \
  CAPTURE_MODE=html CAPTURE_SKIP_CLICK=1 \
  CAPTURE_ROOT_EXPR="document.body" \
  CAPTURE_OUT="$OUT/ref-settings-$slug.json" \
    node "$REPO/rust/tools/capture-show-page.mjs" > "$OUT/ref-settings-$slug.log" 2>&1 || echo "probe_rc=$? slug=$slug"
done
python3 - <<'PY'
import json, glob, os, re
base = "/Users/tonminh-mac/Documents/GitHub/nudge/.worktrees/front-ui/rust/parity/frontui/settings-sections"
for path in sorted(glob.glob(base + "/ref-settings-*.json")):
    try:
        d = json.load(open(path, encoding="utf-8"))
    except Exception as exc:
        print(os.path.basename(path), "unreadable", exc)
        continue
    text = d.get("text") or ""
    html = d.get("html") or ""
    nodes = html.count("<")
    heads = re.findall(r"<h[1-3][^>]*>(.*?)</h[1-3]>", html, re.S)[:6]
    heads = [re.sub(r"<[^>]+>", "", h).strip()[:40] for h in heads]
    print(f"{os.path.basename(path):32s} href={str(d.get('href'))[-40:]:40s} nodes={nodes:6d} text={len(text):5d} heads={heads}")
PY
