#!/usr/bin/env python3
"""#253 census: does a controller base with no verb handler enter the reference route set?

Answers the question from the artifact + upstream source only (no live pair, no server)."""
import glob
import importlib.machinery
import importlib.util
import json
import os
import re
import sys

WT = "/Users/tonminh-mac/Documents/GitHub/nudge/.worktrees/rest-dispatch"
DIFFER = os.path.join(WT, "rust/tools/api-surface-diff.py")
ARTIFACT = os.path.join(WT, "rust/parity/backend/api-surface-diff-2026-12-03-dcaf4d79-seeded.json")
OUT = open("/tmp/rd/census-253.out", "w")


def say(*a):
    print(*a)
    print(*a, file=OUT)


spec = importlib.util.spec_from_loader("asd", importlib.machinery.SourceFileLoader("asd", DIFFER))
mod = importlib.util.module_from_spec(spec)
sys.modules["asd"] = mod
spec.loader.exec_module(mod)

say("UPSTREAM_SRC=%s exists=%s" % (mod.UPSTREAM_SRC, os.path.isdir(mod.UPSTREAM_SRC)))
controllers = sorted(glob.glob(os.path.join(mod.UPSTREAM_SRC, "**/*.controller.ts"), recursive=True))
say("CONTROLLER_FILES=%d" % len(controllers))

api_paths = mod.upstream_api_paths()
prefix = ""
for candidate in (os.path.join(mod.UPSTREAM_SRC, "engine/core-modules/app.module.ts"),
                  os.path.join(mod.UPSTREAM_SRC, "main.ts")):
    if os.path.exists(candidate):
        m = mod._GLOBAL_PREFIX_RE.search(mod.load_source(candidate))
        if m:
            prefix = "/" + m.group(1).strip("/")
say("GLOBAL_PREFIX=%r" % prefix)

ref_routes = mod.collect_reference_routes()
say("HARVESTED_ROUTES=%d" % len(ref_routes))
say("REF_SCAN_UNRESOLVED_after_full_scan=%d" % len(mod.REF_SCAN_UNRESOLVED))

# For every controller: its bases, and separately which paths its verb decorators register.
bases = {}          # normalized base path -> list of (file, declared)
base_with_handler = set()
verb_paths = set()
for path in controllers:
    try:
        src = mod.load_source(path)
    except OSError:
        continue
    ctl = mod._CONTROLLER_DEC_RE.search(src)
    if not ctl:
        continue
    short = os.path.relpath(path, os.path.dirname(mod.UPSTREAM_SRC))
    for base in mod.decorator_bases(ctl.group(1), api_paths, where=short):
        norm = mod.normalize_route(re.sub(r"/+", "/", "/" + "/".join(
            p for p in (prefix.strip("/"), base) if p)))
        if norm in ("/", ""):
            continue
        bases.setdefault(norm, []).append((short, base))
    for verb, args in mod._HTTP_VERB_DEC_RE.findall(src):
        for sub in mod.decorator_paths(args, api_paths, where=short):
            for base in mod.decorator_bases(ctl.group(1), api_paths, where=short) or [""]:
                norm = mod.normalize_route(re.sub(r"/+", "/", "/" + "/".join(
                    p for p in (prefix.strip("/"), base, sub.strip("/")) if p)))
                verb_paths.add(norm)
                if sub.strip("/") == "" and norm not in ("/", ""):
                    base_with_handler.add(norm)

say("CONTROLLER_BASES_distinct=%d" % len(bases))
say("BASES_ALSO_REGISTERED_BY_A_VERB_HANDLER=%d" % len(set(bases) & base_with_handler))
phantoms = sorted(set(bases) & set(ref_routes) - base_with_handler)
say("PHANTOM_BASES_IN_ROUTE_SET=%d" % len(phantoms))
for p in phantoms[:20]:
    say("  PHANTOM %s harvested_from=%s declared_as=%s controllers=%s" % (
        p, p in ref_routes, ref_routes.get(p, {}).get("declared"), bases[p][:2]))

# The decisive half: is any phantom actually harvested? Cross-check the harvested entry's own provenance.
unexplained = []
for p in sorted(ref_routes):
    if p in bases and p not in base_with_handler:
        unexplained.append(p)
say("REF_ROUTES_THAT_ARE_A_BARE_BASE_WITHOUT_A_HANDLER=%d" % len(unexplained))
say("VERB_PATH_SET_Covers_ROUTE_SET=%s (route paths not in verb set: %s)" % (
    set(ref_routes) <= verb_paths, sorted(set(ref_routes) - verb_paths)[:6]))

# Artifact cross-check: any route-missing row whose path is only a controller base?
art = json.load(open(ARTIFACT))
rows = art.get("rows") or []
say("ARTIFACT=%s rows=%d build=%s capturedAtUtc=%s" % (
    os.path.basename(ARTIFACT), len(rows), art.get("buildSha") or art.get("sha"),
    art.get("capturedAtUtc")))
missing = [r for r in rows if r.get("kind") == "route-missing"]
say("ROUTE_MISSING_ROWS=%d" % len(missing))
bare = [r["case"] for r in missing if r.get("case", "").split(":", 1)[-1] in bases
        and r.get("case", "").split(":", 1)[-1] not in base_with_handler]
say("ROUTE_MISSING_ROWS_ON_A_HANDLERLESS_BASE=%d %s" % (len(bare), bare[:10]))
for r in missing[:14]:
    say("  missing-case=%s" % r["case"])
rest = (art.get("summary") or {}).get("rest") or {}
say("rest.summary keys: portDeclared=%s referenceDeclared=%s refOnly=%s portOnly=%s" % (
    rest.get("portDeclared"), rest.get("referenceDeclared"), rest.get("referenceOnlyCount"),
    rest.get("portOnlyCount")))
say("dispatchCoveredMissing=%d dispatchGapMissing=%d controlUsable=%s" % (
    len(rest.get("dispatchCoveredMissing") or []), len(rest.get("dispatchGapMissing") or []),
    (rest.get("dispatchControl") or {}).get("clears")))
for e in (rest.get("dispatchGapMissing") or [])[:8]:
    say("  gap path=%s axis=%s" % (e.get("path"), e.get("gapAxis")))
say("referenceOnly sample=%s" % sorted((rest.get("referenceOnly") or []))[:0] or "n/a")
say("CENSUS_DONE=%s" % __import__("datetime").datetime.utcnow().strftime("%Y-%m-%dT%H:%M:%SZ"))
OUT.flush()
