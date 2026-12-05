#!/usr/bin/env python3
"""Re-anchor the framing capture scripts onto the live reference credential.

Each script reads `/tmp/mc-<batch>-ref-token.json`, and the batch letters encode WHEN the capture ran,
not which tenant it probes. Those files are 30-minute tokens, so every script in the directory became
unable to answer a signed leg within the hour while still printing `status=...` lines that look
measured. The default now honours `MC_REF_TOKEN_FILE` (the two-sided decode script already did) and the
workspace host is derived from the same file's `origin`, because a hardcoded tenant id survives a
reference re-seed and silently probes a different workspace.
"""

import glob
import os
import re

ROOT = os.path.dirname(os.path.abspath(__file__))
TOKEN_DEFAULT = "/tmp/mc-av-ref-token.json"
OLD_DEFAULTS = ("/tmp/mc-ae-ref-token.json", "/tmp/mc-ax-ref-token.json")

changed = []
for path in sorted(glob.glob(os.path.join(ROOT, "*.py"))):
    if os.path.basename(path) == "reanchor-token-paths.py":
        continue
    text = open(path).read()
    original = text
    for stale in OLD_DEFAULTS:
        text = text.replace(
            'json.load(open("%s"))' % stale,
            'json.load(open(os.environ.get("MC_REF_TOKEN_FILE", "%s")))' % TOKEN_DEFAULT,
        )
    text = re.sub(
        r'^SIGNED_HOST = "[0-9a-f-]{36}\.localhost"$',
        'SIGNED_HOST = __file__  # placeholder, replaced below',
        text,
        flags=re.MULTILINE,
    )
    if "placeholder, replaced below" in text:
        text = text.replace(
            'SIGNED_HOST = __file__  # placeholder, replaced below',
            'SIGNED_HOST = json.load(open(os.environ.get("MC_REF_TOKEN_FILE", "%s")))'
            '["origin"].split("://", 1)[1].split(":3001")[0]' % TOKEN_DEFAULT,
        )
    if 'os.environ.get("MC_REF_TOKEN_FILE"' in text and not re.search(
        r"^import os$", text, flags=re.MULTILINE
    ):
        text = text.replace("import json", "import json\nimport os", 1)
    if "json.load(open(\"%s\"))" % "/tmp/mc-ae-ref-token.json" in text:
        raise SystemExit("UNREPLACED literal in %s" % path)
    if text != original:
        open(path, "w").write(text)
        changed.append(os.path.basename(path))

print("REANCHORED=%d" % len(changed))
for name in changed:
    print("  ", name)
