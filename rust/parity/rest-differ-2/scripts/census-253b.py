#!/usr/bin/env python3
"""#253 independent cross-check: which harvested paths equal a controller base, and does an
empty-argument verb decorator (found by a literal regex, not by the collector's own resolver)
register that base? Computed separately from collect_reference_routes so the agreement is evidence."""
import glob
import importlib.machinery
import importlib.util
import json
import os
import re
import sys

WT = "/Users/tonminh-mac/Documents/GitHub/nudge/.worktrees/rest-dispatch"
DIFFER = os.path.join(WT, "rust/tools/api-surface-diff.py")
OUT = open("/tmp/rd/census-253b.out", "w")
EMPTY_VERB = re.compile(r"@(Get|Post|Put|Patch|Delete|Head|Options|All)\s*\(\s*\)")
ANY_VERB = re.compile(r"@(Get|Post|Put|Patch|Delete|Head|Options|All)\s*\(([^)]*)\)")
CONTROLLER = re.compile(r"@Controller\((.*?)\)", re.S)


def say(*a):
    print(*a)
    print(*a, file=OUT)


spec = importlib.util.spec_from_loader("asd", importlib.machinery.SourceFileLoader("asd", DIFFER))
mod = importlib.util.module_from_spec(spec)
sys.modules["asd"] = mod
spec.loader.exec_module(mod)

ref_routes = mod.collect_reference_routes()
api_paths = mod.upstream_api_paths()
controllers = sorted(glob.glob(os.path.join(mod.UPSTREAM_SRC, "**/*.controller.ts"), recursive=True))

bases = {}
root_handlers = set()
other_paths = set()
for path in controllers:
    src = mod.load_source(path)
    ctl = CONTROLLER.search(src)
    if not ctl:
        continue
    short = os.path.relpath(path, os.path.dirname(mod.UPSTREAM_SRC))
    for base in mod.decorator_bases(ctl.group(1), api_paths, where=short):
        norm = mod.normalize_route("/" + base.strip("/"))
        if norm not in ("/", ""):
            bases.setdefault(norm, []).append(short)
    for m in EMPTY_VERB.finditer(src):
        for base in mod.decorator_bases(ctl.group(1), api_paths, where=short):
            norm = mod.normalize_route("/" + base.strip("/"))
            if norm not in ("/", ""):
                root_handlers.add(norm)

say("UPSTREAM_SRC=%s" % mod.UPSTREAM_SRC)
say("HARVESTED=%d CONTROLLER_BASES=%d BASES_WITH_A_LITERAL_EMPTY_ARG_VERB=%d" % (
    len(ref_routes), len(bases), len(root_handlers)))
harvested_bases = sorted(set(bases) & set(ref_routes))
say("HARVESTED_PATHS_THAT_ARE_A_CONTROLLER_BASE=%d" % len(harvested_bases))
unexplained = [p for p in harvested_bases if p not in root_handlers]
say("UNEXPLAINED_HANDLERLESS_BASES_IN_ROUTE_SET=%d %s" % (len(unexplained), unexplained[:10]))
say("ROOT_HANDLER_PATHS_ALSO_HARVESTED=%d" % len(root_handlers & set(ref_routes)))
say("BASES_WITHOUT_A_HANDLER_EXCLUDED=%d (of %d)" % (len(set(bases) - root_handlers), len(bases)))
say("EXCLUDED_SAMPLE=%s" % sorted(set(bases) - root_handlers)[:12])
say("WEBHOOKS_FAMILY_harvested=%s" % sorted(p for p in ref_routes if p.startswith("/webhooks")))
say("WEBHOOKS_FAMILY_bases=%s" % sorted(p for p in bases if p.startswith("/webhooks")))
say("FILE_FAMILY_harvested=%s" % sorted(p for p in ref_routes if p.startswith("/file")))
say("FILE_FAMILY_bases=%s" % sorted(p for p in bases if p.startswith("/file")))

# same question against the alternate 2.61.0 checkout the coordinator named
alt = "/Users/tonminh-mac/Documents/GitHub/twenty-v2.61.0/packages/twenty-server/src"
if os.path.isdir(alt):
    saved = mod.UPSTREAM_SRC
    mod.UPSTREAM_SRC = alt
    alt_routes = mod.collect_reference_routes()
    alt_controllers = glob.glob(os.path.join(alt, "**/*.controller.ts"), recursive=True)
    say("ALT_CHECKOUT=%s controllers=%d harvested=%d" % (alt, len(alt_controllers), len(alt_routes)))
    say("ALT_VS_CONFIGURED_SET_DIFFERENCE=%s" % sorted(
        set(alt_routes) ^ set(saved and ref_routes))[:10])
    mod.UPSTREAM_SRC = saved

art = json.load(open(os.path.join(WT, "rust/parity/backend/api-surface-diff-2026-12-03-dcaf4d79-seeded.json")))
missing = [r for r in art["rows"] if r.get("kind") == "route-missing"]
say("ARTIFACT_route-missing=%d cases=%s" % (len(missing), [r["case"] for r in missing]))
for r in missing:
    p = r["case"].split(":", 1)[-1]
    say("  case=%s is_a_controller_base=%s has_root_handler=%s still_harvested_on_tip=%s" % (
        p, p in bases, p in root_handlers, p in ref_routes))
say("CENSUS_B_DONE=%s" % __import__("datetime").datetime.now(
    __import__("datetime").timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ"))
OUT.flush()
