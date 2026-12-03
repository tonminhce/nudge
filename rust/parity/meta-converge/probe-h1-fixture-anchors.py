#!/usr/bin/env python3
"""Measure what the differ's H1 not-found fixture must contain after H2 lands.

`rust/tools/api-surface-diff.py` is not this lane's file, so instead of editing its selftest
fixture this probe imports the differ as a module and asks the resolver itself which source line
each candidate fixture value anchors to. Run it with REPO_ROOT pointed at the tree under test;
compare against main's tree to see which failure H2 introduces.

Usage:
  REPO_ROOT=<worktree> OUT_DIR=<scratch> UI_PARITY_MD=<absent path> RUN_DATE=2026-12-03 \
      python3 rust/parity/meta-converge/probe-h1-fixture-anchors.py
"""

import importlib.util
import json
import os
import sys

TOOLS = os.path.join(os.environ["REPO_ROOT"], "rust", "tools", "api-surface-diff.py")
spec = importlib.util.spec_from_file_location("api_surface_diff", TOOLS)
differ = importlib.util.module_from_spec(spec)
spec.loader.exec_module(differ)

CANDIDATES = {
    "measured-post-H2": {
        "http": 200,
        "code": "NOT_FOUND",
        "subCode": None,
        "extensionKeys": ["code", "userFriendlyMessage"],
        "userFriendlyMessage": "An error occurred.",
        "httpExtension": None,
        "hasData": True,
        "message": "Page layout not found",
    },
    "post-H2-write-root": {
        "http": 200,
        "code": "NOT_FOUND",
        "subCode": None,
        "extensionKeys": ["code", "userFriendlyMessage"],
        "userFriendlyMessage": "An error occurred.",
        "httpExtension": None,
        "hasData": True,
        "message": "Page layout to update not found",
    },
    "stale-pre-H2": {
        "http": 200,
        "code": "NOT_FOUND",
        "subCode": "PAGE_LAYOUT_WIDGET_NOT_FOUND",
        "extensionKeys": ["code", "subCode", "userFriendlyMessage"],
        "userFriendlyMessage": "Page layout widget not found.",
        "httpExtension": None,
        "hasData": True,
        "message": "Page layout widget not found",
    },
}

differ.build_index()
envelope = differ.ANCHORS["error_envelope"]
print("REPO_ROOT=%s" % os.environ["REPO_ROOT"])
print("ANCHORS[error_envelope]=%s\n" % envelope)

for label, fixture in CANDIDATES.items():
    print(label)
    for field in ("message", "subCode", "userFriendlyMessage", "extensionKeys"):
        anchor = differ.error_field_anchor(field, fixture, "metadata")
        print("  %-19s -> %s%s" % (field, anchor, "   == ENVELOPE (check fails)" if anchor == envelope else ""))
    keys_anchor = differ.error_field_anchor("extensionKeys", fixture, "metadata")
    for ref_field in ("subCode", "userFriendlyMessage"):
        target = differ.value_line(fixture.get(ref_field))
        print("  keyset==value_line(%s)? %s (%s)" % (ref_field, keys_anchor == target, target))
    print()

print("literal presence in this tree:")
for value in (
    "Page layout widget not found",
    "Page layout not found",
    "Page layout to update not found",
    "An error occurred.",
    "PAGE_LAYOUT_WIDGET_NOT_FOUND",
):
    print("  %-38s value_line=%s" % (json.dumps(value), differ.value_line(value)))
