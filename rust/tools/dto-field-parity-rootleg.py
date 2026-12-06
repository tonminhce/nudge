#!/usr/bin/env python3
"""Score a /metadata root's RETURN TYPE, so a missing edge is a named row and not anonymous field units.

Reads the differ's own source parser out of rust/tools/api-surface-diff.py (importlib, no copy of the
rule) and replays compute_coverage's pairing against a tracked reference half. RAM-free: file parse
plus JSON, no HTTP and no build. Exit codes follow the batch's row-family idiom: 1 = the tie-out is broken (a regression in the
code or the ledger), 2 = the input is unusable (missing artifact, hollow half, unparsable
published row, an artifact older than the row it is judging).

The expected cells are DERIVED, not remembered: with no `--expect-*` flag the leg reads the
`/metadata` row of the published api-surface table (`--published`, default `rust/UI_PARITY.md`) and
asserts the artifacts and the current tree still support it. The port's registries are re-parsed from
the working tree at replay time, so removing a root edge from `selection.rs` drops `paired` under a
published row that still claims 100% and the leg goes red — a property check, not a snapshot.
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


def disp(path, repo):
    """Show a path relative to the repo when it lives there, absolute when it does not."""
    rel = os.path.relpath(path, repo)
    return rel if not rel.startswith("..") else path


def published_cells(path):
    """Read the `/metadata` DTO cells out of the published api-surface coverage table.

    Returns `{"dtoFields": "n/d", "dtoTypes": "n/d", "run": label}` or None. A row is accepted only
    when it is the coverage table's plane row: first cell `/metadata`, then exactly four
    `n/d (p%)` cells, so a narrative line that merely mentions the plane cannot be mistaken for it.
    """
    import re

    cell = re.compile(r"^(\d+)/(\d+) \([\d.]+ ?%\)$")
    try:
        lines = open(path, encoding="utf-8").read().splitlines()
    except OSError:
        return None

    def frac(text):
        m = cell.match(text)
        return "%s/%s" % (m.group(1), m.group(2))

    run = ""
    for i, line in enumerate(lines):
        if line.startswith("## API surface divergence") and "measured" in line:
            run = line.split("measured", 1)[1].split(",")[0].strip().rstrip(")")
        if not line.startswith("|"):
            continue
        cells = [c.strip() for c in line.strip().strip("|").split("|")]
        if len(cells) != 6 or cells[0].strip("`") != "/metadata":
            continue
        if not all(cell.match(c) for c in cells[1:]):
            continue
        return {"operations": frac(cells[1]), "arguments": frac(cells[2]), "argOrder": frac(cells[3]),
                "dtoFields": frac(cells[4]), "dtoTypes": frac(cells[5]),
                "rawFields": cells[4], "rawTypes": cells[5], "run": run, "line": i + 1}
    return None


def stamp_inputs(name, path, repo, payload, min_rich):
    """Print an artifact's provenance and refuse a hollow half.

    A capture taken with a dead reference token is well formed and exits 0 while every selector
    matches nothing, so the count — not the exit code — is the proof.
    """
    if payload is None:
        print("INPUT %s=missing (%s)" % (name, path))
        return 1
    roots = sum(len(v) for v in (payload.get("roots") or {}).values())
    rich = sum(1 for t in (payload.get("types") or {}).values()
               if t.get("kind") in DEEP and (t.get("fields") or {}))
    stat = os.stat(path)
    extra = payload.get("binary") or payload.get("tokenExp") or ""
    print("INPUT %s path=%s bytes=%d mtime=%s capturedAt=%s roots=%d richTypes=%d %s"
          % (name, disp(path, os.getcwd()), stat.st_size,
             datetime.datetime.fromtimestamp(stat.st_mtime).strftime("%Y-%m-%dT%H:%M:%S"),
             payload.get("capturedAt", "unrecorded"), roots, rich, extra))
    if rich < min_rich:
        print("HOLLOW %s richTypes=%d < %d" % (name, rich, min_rich))
        return 1
    return 0


def replay(repo, ref_path, live_path):
    mod = load_differ(repo)
    pm = mod.parse_port_metadata()
    ops = pm["ops"]
    reg = pm["typeRegistry"]
    edges = pm["rootTypeLines"]
    field_edges = pm["rootFieldLines"]
    ref = json.load(open(ref_path)) if os.path.exists(ref_path) else None
    live = json.load(open(live_path)) if live_path and os.path.exists(live_path) else None
    if ref is None:
        return None, None, None, None, {"ref": None, "live": live}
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
                                    "opsWithResolvedName": sum(1 for v in ops.values() if v.get("returnNamedType"))}, \
           {"ref": ref, "live": live}


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--repo", default=os.getcwd())
    ap.add_argument("--ref-artifact", default="rust/parity/dto-field-parity/dto-reference-metadata-2026-12-06-recap.json")
    ap.add_argument("--live-artifact", default="rust/parity/dto-field-parity/dto-port-live-metadata-2026-12-06-recap.json")
    ap.add_argument("--no-live", action="store_true")
    ap.add_argument("--out", default="")
    ap.add_argument("--published", default="rust/UI_PARITY.md",
                    help="ledger file whose /metadata coverage row supplies the expected cells")
    ap.add_argument("--expect-types", default=None,
                    help="override the derived dtoTypes cell (n/d); use it to prove the pin bites")
    ap.add_argument("--expect-fields", default=None,
                    help="override the derived dtoFields cell (n/d); use it to prove the pin bites")
    ap.add_argument("--min-ref-rich", type=int, default=100,
                    help="a reference half below this many field-bearing types is an empty read")
    args = ap.parse_args()

    ref_path = args.ref_artifact if os.path.isabs(args.ref_artifact) else os.path.join(args.repo, args.ref_artifact)
    live_path = "" if args.no_live else (
        args.live_artifact if os.path.isabs(args.live_artifact) else os.path.join(args.repo, args.live_artifact))
    pub_path = args.published if os.path.isabs(args.published) else os.path.join(args.repo, args.published)

    pub = published_cells(pub_path)
    if args.expect_types and args.expect_fields:
        expect_types, expect_fields, expect_source = args.expect_types, args.expect_fields, "flags"
    elif pub is None:
        print("PUBLISHED_ROW=unparsable (%s)" % disp(pub_path, args.repo))
        print("Pass --published, or both --expect-types and --expect-fields.")
        return 2
    else:
        expect_types = args.expect_types or pub["dtoTypes"]
        expect_fields = args.expect_fields or pub["dtoFields"]
        expect_source = "published_row(line %s, run %s)" % (pub["line"], pub["run"] or "unlabelled")
        if args.expect_types or args.expect_fields:
            expect_source += " +flag override"

    totals, rows, by_cause, meta, payloads = replay(args.repo, ref_path, live_path)
    if payloads["ref"] is None:
        print("ARTIFACT_MISSING ref=%s" % disp(ref_path, args.repo))
        return 2
    hollow = stamp_inputs("ref", ref_path, args.repo, payloads["ref"], args.min_ref_rich)
    if not args.no_live:
        if payloads["live"] is None:
            print("ARTIFACT_MISSING live=%s (pass --no-live to score source membership only)"
                  % disp(live_path, args.repo))
            return 2
        hollow += stamp_inputs("live", live_path, args.repo, payloads["live"], 100)
    if hollow:
        return 2

    pub_date = (pub or {}).get("run", "")[:10]
    ref_date = ((payloads["ref"] or {}).get("capturedAt") or "")[:10]
    if pub_date and ref_date and pub_date > ref_date:
        print("STALE_INPUT=1 published_row=%s reference_half=%s - the row claims a run later than the "
              "half being replayed, so a miss here is not a code verdict" % (pub_date, ref_date))
        return 2
    print("STALE_INPUT=0 published_row=%s reference_half=%s" % (pub_date or "-", ref_date or "-"))

    tnum, tden = (int(x) for x in expect_types.split("/"))
    fnum, fden = (int(x) for x in expect_fields.split("/"))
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

    if pub:
        print("PUBLISHED line=%s run=%s operations=%s arguments=%s argOrder=%s dtoFields=%s dtoTypes=%s"
              % (pub["line"], pub["run"] or "unlabelled", pub["operations"], pub["arguments"],
                 pub["argOrder"], pub["dtoFields"], pub["dtoTypes"]))
    print("EXPECT dtoTypes=%s dtoFields=%s source=%s" % (expect_types, expect_fields, expect_source))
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
                       "refCapturedAt": (payloads["ref"] or {}).get("capturedAt"),
                       "liveCapturedAt": (payloads["live"] or {}).get("capturedAt"),
                       "liveBinary": (payloads["live"] or {}).get("binary"),
                       "publishedRow": pub},
            "expect": {"dtoTypes": expect_types, "dtoFields": expect_fields, "source": expect_source},
            "totals": totals, "parser": meta, "byCause": by_cause, "rows": rows,
            "tieOutFails": fails,
        }, open(out_path, "w"), indent=1)
        print("WROTE %s" % out_path)
    return 1 if fails else 0


if __name__ == "__main__":
    sys.exit(main())
