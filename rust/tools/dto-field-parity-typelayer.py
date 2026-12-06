#!/usr/bin/env python3
"""Score the DTO type/nullability sub-layer on the SERVED plane, where both sides publish a type.

DT-10 and DT-15 were filed because `dto-field-type` could not run for most of the plane. The reason
turned out to be this instrument's own choice of port side: the source registry parsed out of
`selection.rs` declares each type's fields as a bare name list, so 1,579 of its 1,736 field entries
carry no type text at all, while the same port answers `__type(name:)` with a full `type`/`namedType`
node per field. A comparison run against the source half measures a parser limitation and reports it
as port divergence.

So this leg pairs over `dto_pair_units` (the one contract DT-13 introduced) and takes the port fields
from the live introspection half. It reports the source-registry view alongside as `hollowOnSource`
so the two readings stay visible in one artifact, and it refuses a hollow input rather than scoring
an empty read as zero divergence.

Reproduce:

    python3 rust/tools/dto-field-parity-typelayer.py \
        --out rust/parity/dto-field-parity/type-layer-served-2026-12-06.json   # rc 0

Control that the leg bites (one port field type blanked in a /tmp copy, source never edited):

    sed 's/"namedType": "UUID"/"namedType": ""/' <live> > /tmp/flip.json
    python3 rust/tools/dto-field-parity-typelayer.py --live-artifact /tmp/flip.json   # rc 1
"""

import argparse
import importlib.util
import json
import os
import sys
from collections import OrderedDict


def load_differ(repo):
    path = os.path.join(repo, "rust/tools/api-surface-diff.py")
    spec = importlib.util.spec_from_file_location("api_surface_diff", path)
    module = importlib.util.module_from_spec(spec)
    sys.argv[0] = path
    spec.loader.exec_module(module)
    return module


def read_artifact(path, side):
    if not os.path.exists(path):
        print("ARTIFACT_MISSING %s %s" % (side, path))
        sys.exit(2)
    with open(path) as handle:
        data = json.load(handle)
    types = data.get("types") or {}
    rich = sum(1 for t in types.values() if t.get("fields"))
    roots = sum(len(v or {}) for v in (data.get("roots") or {}).values())
    print("INPUT %s path=%s bytes=%s mtime=%s capturedAt=%s roots=%s richTypes=%s"
          % (side, path, os.path.getsize(path),
             __import__("datetime").datetime.fromtimestamp(os.path.getmtime(path)).isoformat(),
             data.get("capturedAt"), roots, rich))
    if rich < 100:
        print("HOLLOW %s richTypes=%s < 100 - a dead token or an empty read is never scored"
              % (side, rich))
        sys.exit(2)
    return data, types


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--repo", default=os.getcwd())
    ap.add_argument("--ref-artifact",
                    default="rust/parity/dto-field-parity/dto-reference-metadata-2026-12-06-recap.json")
    ap.add_argument("--live-artifact",
                    default="rust/parity/dto-field-parity/dto-port-live-metadata-2026-12-06-recap.json")
    ap.add_argument("--expect-field-units", type=int, default=4562,
                    help="the published dtoFields numerator this pairing must reproduce")
    ap.add_argument("--expect-pairs", type=int, default=0, help="optional pair-count assertion")
    ap.add_argument("--out", default="")
    args = ap.parse_args()

    def resolve(p):
        return p if os.path.isabs(p) else os.path.join(args.repo, p)

    differ = load_differ(args.repo)
    ref, ref_types = read_artifact(resolve(args.ref_artifact), "ref")
    port, port_types = read_artifact(resolve(args.live_artifact), "live")

    def served_fields(name):
        entry = port_types.get(name or "")
        return entry.get("fields") if entry else {}

    pairs, per_root, skipped = differ.dto_pair_units(ref, port["roots"], served_fields)
    print("PAIRING pairs=%s perRootTypes=%s perRootFields=%s skipped=%s"
          % (len(pairs), per_root["types"], per_root["fields"],
             json.dumps(skipped, sort_keys=True)))

    totals = OrderedDict((k, 0) for k in (
        "comparableUnits", "nameHits", "namedTypeDivergences", "typeTextDivergences",
        "portFieldWithoutTypeNode", "refFieldAbsentOnPort", "unprovablePairTypes"))
    hollow_types = set()
    divergences = []
    for (_ref_name, port_name), pair in sorted(pairs.items()):
        if not pair["portFields"]:
            totals["unprovablePairTypes"] += 1
            continue
        for fname, fmeta in pair["refFields"].items():
            totals["comparableUnits"] += 1
            port_field = pair["portFields"].get(fname)
            if port_field is None:
                totals["refFieldAbsentOnPort"] += 1
                totals["nameHits"] += 0
                continue
            totals["nameHits"] += 1
            if not port_field.get("namedType"):
                totals["portFieldWithoutTypeNode"] += 1
                hollow_types.add(port_name)
                continue
            if (port_field.get("namedType") or "") != (fmeta.get("namedType") or ""):
                totals["namedTypeDivergences"] += 1
                divergences.append({"pair": "%s->%s" % (_ref_name, port_name), "field": fname,
                                    "reference": fmeta.get("type"), "port": port_field.get("type"),
                                    "class": "namedType"})
            elif (port_field.get("type") or "") != (fmeta.get("type") or ""):
                totals["typeTextDivergences"] += 1
                divergences.append({"pair": "%s->%s" % (_ref_name, port_name), "field": fname,
                                    "reference": fmeta.get("type"), "port": port_field.get("type"),
                                    "class": "nullabilityOrWrapper"})

    source = differ.parse_port_metadata()
    source_registry = source.get("typeRegistry") or {}
    src_units = src_hollow = 0
    for pair in pairs.values():
        src = (source_registry.get(pair["portNamed"]) or {}).get("fields") or {}
        for fname in pair["refFields"]:
            if fname not in src:
                continue
            src_units += 1
            if not (src.get(fname) or {}).get("namedType"):
                src_hollow += 1
    print("SOURCE_VIEW registryKeys=%s fieldUnits=%s withoutNamedType=%s (%.1f%%)"
          % (len(source_registry), src_units, src_hollow,
             100.0 * src_hollow / src_units if src_units else 0.0))
    print("SERVED units=%s nameHits=%s namedTypeDivergences=%s typeTextDivergences=%s "
          "portFieldWithoutTypeNode=%s refFieldAbsentOnPort=%s unprovablePairTypes=%s"
          % tuple(totals[k] for k in totals))
    provable = totals["nameHits"] - totals["portFieldWithoutTypeNode"]
    print("PROVABLE units=%s of %s (%.1f%%) hollowTypes=%s"
          % (provable, totals["comparableUnits"],
             100.0 * provable / totals["comparableUnits"] if totals["comparableUnits"] else 0.0,
             len(hollow_types)))

    fails = []
    if per_root["fields"] != args.expect_field_units:
        fails.append("perRootFields=%s != published dtoFields numerator %s"
                     % (per_root["fields"], args.expect_field_units))
    if args.expect_pairs and len(pairs) != args.expect_pairs:
        fails.append("pairs=%s != expected %s" % (len(pairs), args.expect_pairs))
    if totals["comparableUnits"] != totals["nameHits"] + totals["refFieldAbsentOnPort"]:
        fails.append("comparableUnits=%s != nameHits=%s + refFieldAbsentOnPort=%s"
                     % (totals["comparableUnits"], totals["nameHits"],
                        totals["refFieldAbsentOnPort"]))
    # A pair that lost its port field list shrinks `comparableUnits` without moving any divergence
    # count, so the layer would read clean while a root->type link had gone missing (the DT-17 class).
    if totals["unprovablePairTypes"]:
        fails.append("unprovablePairTypes=%s != 0 - a paired type the port serves no field list for"
                     % totals["unprovablePairTypes"])
    if totals["refFieldAbsentOnPort"]:
        fails.append("refFieldAbsentOnPort=%s != 0 - name parity broke on the paired set"
                     % totals["refFieldAbsentOnPort"])
    if divergences:
        fails.append("%d type divergences on the served plane" % len(divergences))
    for line in fails:
        print("TIE_OUT_FAIL %s" % line)
    verdict = "false" if fails else "true"
    print("TYPE_LAYER_CLEAN=%s" % verdict)

    if args.out:
        os.makedirs(os.path.dirname(resolve(args.out)) or ".", exist_ok=True)
        with open(resolve(args.out), "w") as handle:
            json.dump({"totals": totals, "pairUnits": len(pairs), "perRoot": per_root,
                       "skipped": skipped,
                       "provableUnits": provable,
                       "typeLayerHollowTypes": len(hollow_types),
                       "sourceRegistryView": {"keys": len(source_registry),
                                              "fieldUnits": src_units,
                                              "withoutNamedType": src_hollow},
                       "divergences": divergences[:80], "fails": fails,
                       "inputs": {"reference": args.ref_artifact, "port": args.live_artifact,
                                  "referenceCapturedAt": ref.get("capturedAt"),
                                  "portCapturedAt": port.get("capturedAt"),
                                  "portBinary": port.get("binary")}},
                      handle, indent=1, sort_keys=True)
        print("WROTE %s" % resolve(args.out))

    if divergences:
        sys.exit(1)
    if fails:
        sys.exit(1)
    sys.exit(0)


if __name__ == "__main__":
    main()
