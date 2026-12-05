#!/bin/sh
# Scores the two unknown-slug captures with the same three numbers used for the four routed ones, so the
# control table stays comparable: node count, innerText length, and the section headings on the page.
# A matched shape between /settings/roles and a deliberate garbage slug is what makes "unparseable" and
# "unpermitted" the same observable outcome; a different shape means the two cases must be fixed apart.
set -eu
REPO=/Users/tonminh-mac/Documents/GitHub/nudge/.worktrees/front-ui
DIR="$REPO/rust/parity/frontui/settings-sections"
python3 - "$DIR" <<'PY'
import json, re, sys
for name in ("roles", "zz-not-a-section"):
    d = json.load(open(f"{sys.argv[1]}/ref-settings-{name}.json"))
    text = re.sub(r"\s+", " ", d.get("text", "")).strip()
    heads = re.findall(r">\s*([A-Z][A-Za-z ]{2,28})\s*</h[12]>", d.get("html", ""))
    print(f"{name:20} nodes={len(re.findall(r'<[a-z]', d.get('html',''))):5} text={len(text):5} heads={heads[:8]}")
    print(f"{'':20} first140={text[:140]!r}")
PY
