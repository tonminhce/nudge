import glob
import importlib.machinery
import importlib.util
import json
import os
import sys

WT = "/Users/tonminh-mac/Documents/GitHub/nudge/.worktrees/rest-dispatch"
DIFFER = os.path.join(WT, "rust/tools/api-surface-diff.py")

loader = importlib.machinery.SourceFileLoader("asdiff", DIFFER)
spec = importlib.util.spec_from_loader("asdiff", loader)
mod = importlib.util.module_from_spec(spec)
sys.modules["asdiff"] = mod
loader.exec_module(mod)

UPSTREAM_SRC = mod.UPSTREAM_SRC
enums = mod.upstream_api_paths()
print("UPSTREAM_SRC=%s" % UPSTREAM_SRC)

base_paths = set()
root_handler_bases = {}
for controller_file in sorted(glob.glob(os.path.join(UPSTREAM_SRC, "**/*.controller.ts"), recursive=True)):
    text = mod.load_source(controller_file)
    controller = mod._CONTROLLER_DEC_RE.search(text)
    if not controller:
        continue
    for base in mod.decorator_bases(controller.group(1), enums):
        norm = mod.normalize_route("/" + base.strip("/"))
        if norm in ("/", ""):
            continue
        base_paths.add(norm)
        if mod._EMPTY_ARG_VERB_DEC_RE.search(text):
            root_handler_bases.setdefault(norm, os.path.relpath(controller_file, UPSTREAM_SRC))

harvest = mod.collect_reference_routes()
ref_paths = sorted({(r["path"] if isinstance(r, dict) else r) for r in
                    (harvest if not isinstance(harvest, tuple) else harvest[0])})
print("harvested_routes=%d controller_bases=%d bases_owning_a_handler=%d handler_less=%d"
      % (len(ref_paths), len(base_paths), len(root_handler_bases), len(base_paths - set(root_handler_bases))))
in_set_owning = sorted((base_paths & set(ref_paths)) - set(root_handler_bases))
in_set_handlerless = sorted((base_paths - set(root_handler_bases)) & set(ref_paths))
print("bases_in_route_set_without_owning_handler=%d %s" % (len(in_set_owning), in_set_owning[:6]))
print("handler_less_bases_in_route_set=%d %s" % (len(in_set_handlerless), in_set_handlerless[:6]))
print("bare_/webhooks_in_route_set=%s" % ("/webhooks" in ref_paths))
print("webhooks_id_in_route_set=%s" % any(p.startswith("/webhooks") for p in ref_paths))
print("file_bases=%s" % sorted(b for b in base_paths if b.startswith("/file")))
print("/file_in_route_set=%s" % ("/file" in ref_paths))
print("file_routes_in_set=%s" % [p for p in ref_paths if p.startswith("/file")][:8])
print("examples_handler_less=%s" % sorted(base_paths - set(root_handler_bases))[:12])

for art_path in sorted(glob.glob(os.path.join(WT, "rust/parity/backend/api-surface-diff-*-seeded.json"))):
    art = json.load(open(art_path))
    rows = art.get("rows") or []
    rm = [r for r in rows if r.get("kind") == "route-missing"]
    cases = sorted({r.get("case", "") for r in rm})
    stripped = {c.replace("missing-route:", "") for c in cases}
    handler_less = set(base_paths) - set(root_handler_bases)
    hits = sorted(p for p in stripped if p in handler_less)
    print("--- %s route-missing=%d cases=%s" % (os.path.basename(art_path), len(rm), cases[:8]))
    print("    route_missing_that_are_handler_less_bases=%s" % hits)
    print("    bare_/file_case_present=%s" % ("missing-route:/file" in cases))
