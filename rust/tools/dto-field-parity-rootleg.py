#!/usr/bin/env python3
"""Score a /metadata root's RETURN TYPE, so a missing edge is a named row and not anonymous field units.

Reads the differ's own source parser out of rust/tools/api-surface-diff.py (importlib, no copy of the
rule) and replays compute_coverage's pairing against a tracked reference half. RAM-free: file parse
plus JSON, no HTTP and no build. Exit 3 if the tie-out identities do not hold.
"""
import argparse
import datetime
import importlib.util
import json
import os
import sys

DEEP = ("OBJECT", "INTERFACE")
CAUSES = ("noEdge", "edgeNamesUndeclaredType", "declaredWithEmptyFields", "rootNotPortServed")


def load_differ(repo):
    os.environ["REPO_ROOT"] = repo
    os.environ["PORT_API_DIR"] = os.path.join(repo, "rust/crates/server/src/metadata/api")
    spec = importlib.util.spec_from_file_location("asdiff", os.path.join(repo, "rust/tools/api-surface-diff.py"))
    mod = importlib.util.module_from_spec(spec)
    err = sys.stderr
    sys.stderr = open(os.devnull, "w")
    try:
        spec.loader.exec_module(mod)
    finally:
        sys.stderr = err
    return mod


def served_kinds(live_artifact):
    kinds = {}
    for kind, block in (live_artifact.get("roots") or {}).items():
        for op in block:
            kinds.setdefault(op, set()).add(kind)
    return kinds


def replay(repo, ref_path, live_path):
    mod = load_differ(repo)
    pm = mod.parse_port_metadata()
    ops = pm["ops"]
    reg = pm["typeRegistry"]
    edges = pm["rootTypeLines"]
    field_edges = pm["rootFieldLines"]
    ref = json.load(open(ref_path))
    live = json.load(open(live_path)) if live_path else None
    served = served_kinds(live) if live else {o: set(v.get("kinds") or []) for o, v in ops.items()}

    totals = {"richRoots": 0, "paired": 0, "fieldUnits": 0, "nameHits": 0, "chargedUnits": 0}
    rows = []
    cause_of = {}
    for kind in ("Query", "Mutation", "Subscription"):
        for op, meta in sorted((ref["roots"].get(kind) or {}).items()):
            rn = meta.get("returnNamedType")
            if not rn:
                continue
            rtype = ref["types"].get(rn)
            if not rtype or rtype.get("kind") not in DEEP or not (rtype.get("fields") or {}):
                continue
            if kind not in served.get(op, set()):
                cause_of[op] = "rootNotPortServed"
                continue
            totals["richRoots"] += 1
            units = len(rtype["fields"])
            pn = (ops.get(op) or {}).get("returnNamedType") or ""
            fields = ((reg.get(pn) or {}).get("fields") or {}) if pn else {}
            if fields:
                totals["paired"] += 1
                totals["fieldUnits"] += units
                totals["nameHits"] += sum(1 for f in rtype["fields"] if f in fields)
                continue
            if not pn:
                cause = "noEdge"
            elif pn not in reg:
                cause = "edgeNamesUndeclaredType"
            else:
                cause = "declaredWithEmptyFields"
            totals["chargedUnits"] += units
            anchor = edges.get(op) or field_edges.get(op)
            rows.append({
                "root": op, "kind": kind, "refType": rn, "refFieldUnits": units,
                "portReturnNamedType": pn, "cause": cause,
                "typeInPortRegistry": bool(pn and pn in reg),
                "sourceEdgeLine": ("%s:%s" % (os.path.relpath(anchor[0], repo), anchor[1])) if anchor else None,
                "registryHasTypeCount": len(reg),
            })
    by_cause = {}
    for r in rows:
        b = by_cause.setdefault(r["cause"], {"roots": 0, "fieldUnits": 0, "types": set()})
        b["roots"] += 1
        b["fieldUnits"] += r["refFieldUnits"]
        b["types"].add(r["refType"])
    for b in by_cause.values():
        b["types"] = sorted(b["types"])
    totals["unpaired"] = totals["richRoots"] - totals["paired"]
    return totals, rows, by_cause, {"opsParsed": len(ops), "registryKeys": len(reg),
                                    "opsWithResolvedName": sum(1 for v in ops.values() if v.get("returnNamedType"))}


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--repo", default=os.getcwd())
    ap.add_argument("--ref-artifact", default="rust/parity/dto-field-parity/dto-reference-metadata-2026-12-06.json")
    ap.add_argument("--live-artifact", default="rust/parity/dto-field-parity/dto-port-live-metadata-2026-12-06.json")
    ap.add_argument("--no-live", action="store_true")
    ap.add_argument("--out", default="")
    ap.add_argument("--expect-types", default="357/409")
    ap.add_argument("--expect-fields", default="3802/4562")
    args = ap.parse_args()

    ref_path = args.ref_artifact if os.path.isabs(args.ref_artifact) else os.path.join(args.repo, args.ref_artifact)
    live_path = "" if args.no_live else (
        args.live_artifact if os.path.isabs(args.live_artifact) else os.path.join(args.repo, args.live_artifact))

    totals, rows, by_cause, meta = replay(args.repo, ref_path, live_path)
    tnum, tden = (int(x) for x in args.expect_types.split("/"))
    fnum, fden = (int(x) for x in args.expect_fields.split("/"))
    fails = []
    if totals["richRoots"] != tden:
        fails.append("richRoots=%s != published dtoTypes denominator %s" % (totals["richRoots"], tden))
    if totals["paired"] != tnum:
        fails.append("paired=%s != published dtoTypes numerator %s" % (totals["paired"], tnum))
    if totals["unpaired"] != tden - tnum:
        fails.append("unpaired=%s != %s" % (totals["unpaired"], tden - tnum))
    if totals["chargedUnits"] != fden - fnum:
        fails.append("chargedUnits=%s != published dtoFields gap %s" % (totals["chargedUnits"], fden - fnum))
    if totals["fieldUnits"] != fnum or totals["nameHits"] != fnum:
        fails.append("fieldUnits=%s nameHits=%s != published dtoFields numerator %s"
                     % (totals["fieldUnits"], totals["nameHits"], fnum))

    print("REPLAY richRoots=%d paired=%d unpaired=%d fieldUnits=%d nameHits=%d chargedUnits=%d"
          % (totals["richRoots"], totals["paired"], totals["unpaired"],
             totals["fieldUnits"], totals["nameHits"], totals["chargedUnits"]))
    for cause in CAUSES:
        if cause in by_cause:
            b = by_cause[cause]
            print("CAUSE %-28s roots=%2d fieldUnits=%4d types=%d" % (cause, b["roots"], b["fieldUnits"], len(b["types"])))
    for r in sorted(rows, key=lambda x: (-x["refFieldUnits"], x["root"]))[:8]:
        print("ROW %s/%s refType=%s units=%d portNamed=%r cause=%s edge=%s"
              % (r["kind"], r["root"], r["refType"], r["refFieldUnits"], r["portReturnNamedType"],
                 r["cause"], r["sourceEdgeLine"]))
    print("PARSER ops=%d withResolvedName=%d registryKeys=%d liveMembership=%s"
          % (meta["opsParsed"], meta["opsWithResolvedName"], meta["registryKeys"], "off" if args.no_live else "on"))
    for f in fails:
        print("TIE_OUT_FAIL %s" % f)
    print("TIE_OUT_OK=%s" % ("false" if fails else "true"))

    if args.out:
        out_path = args.out if os.path.isabs(args.out) else os.path.join(args.repo, args.out)
        json.dump({
            "measuredAt": datetime.datetime.now().astimezone().strftime("%Y-%m-%dT%H:%M:%S%z"),
            "tip": os.popen("git -C %s rev-parse --short HEAD" % args.repo).read().strip(),
            "inputs": {"refArtifact": os.path.relpath(ref_path, args.repo),
                       "liveArtifact": os.path.relpath(live_path, args.repo) if live_path else None,
                       "sourceParser": "rust/tools/api-surface-diff.py::parse_port_metadata"},
            "expect": {"dtoTypes": args.expect_types, "dtoFields": args.expect_fields},
            "totals": totals, "parser": meta, "byCause": by_cause, "rows": rows,
            "tieOutFails": fails,
        }, open(out_path, "w"), indent=1)
        print("WROTE %s" % out_path)
    return 3 if fails else 0


if __name__ == "__main__":
    sys.exit(main())
