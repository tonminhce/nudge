#!/usr/bin/env python3
import json
import os

WT = "/Users/tonminh-mac/Documents/GitHub/nudge/.worktrees/rest-dispatch"
A = os.path.join(WT, "rust/parity/backend/api-surface-diff-2026-12-03-dcaf4d79-seeded.json")
art = json.load(open(A))
out = open("/tmp/rd/artifact-shape.out", "w")


def say(*a):
    print(*a)
    print(*a, file=out)


say("TOP_KEYS=%s" % sorted(art.keys()))
for k, v in art.items():
    if isinstance(v, dict):
        say("  %s -> dict keys=%s" % (k, sorted(v.keys())[:14]))
    elif isinstance(v, list):
        say("  %s -> list len=%d" % (k, len(v)))
    else:
        say("  %s -> %r" % (k, str(v)[:70]))
rest = art.get("rest") or (art.get("summary") or {}).get("rest") or {}
say("REST_BLOCK_KEYS=%s" % sorted(rest.keys())[:40])
for probe in ("dispatchControl", "dispatchCoveredMissing", "dispatchGapMissing",
              "referenceScanMisses", "routeCountTrust", "restMetadataRoutes", "portDeclared",
              "referenceDeclared"):
    say("  rest[%s] present=%s value=%s" % (probe, probe in rest,
                                            str(rest.get(probe))[:120]))
say("meta-ish: %s" % {k: art.get(k) for k in ("generatedBy", "sha", "buildSha", "capturedAtUtc",
                                              "portSha", "referenceSha") if k in art})
rows = art.get("rows") or []
kinds = {}
for r in rows:
    kinds[r.get("kind")] = kinds.get(r.get("kind"), 0) + 1
say("ROW_KINDS=%s" % sorted(kinds.items(), key=lambda kv: -kv[1]))
say("FRAMING_ROWS=%d" % sum(1 for r in rows if r.get("kind") == "framing"))
