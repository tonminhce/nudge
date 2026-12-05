#!/usr/bin/env python3
"""Decide what the api-surface-diff DTO columns actually count, and name what they do not.

Reads the two halves captured by rust/tools/dto-field-parity-capture.py, replays
`compute_coverage` in both the pre-1dab0dcbd and current rule, lists every (root, type) pair the
current rule adds to the denominator, and classifies each one against the port's own registries.

    python3 rust/tools/dto-field-parity.py            # replay + classify + write artifacts
    python3 rust/tools/dto-field-parity.py --live     # settle each miss against the running port

`--live` needs rust/parity/dto-field-parity/dto-port-live-metadata-<RUN_DATE>.json, written by
rust/tools/dto-field-parity-capture.py --side port-live against a lane-owned server.
"""

import glob
import importlib.util
import json
import os
import re
import sys
import time

HERE = os.path.dirname(os.path.abspath(__file__))
REPO = os.environ.get("REPO_ROOT") or os.path.abspath(os.path.join(HERE, "..", ".."))
DIR = os.path.join(REPO, "rust/parity/dto-field-parity")
RUN_DATE = os.environ.get("RUN_DATE", time.strftime("%Y-%m-%d"))
SELECTION_RS = os.path.join(REPO, "rust/crates/server/src/metadata/api/selection.rs")
RICH_KINDS = ("OBJECT", "INTERFACE")
# The ledger row this instrument explains: `DTO fields 3802/4562`, `DTO types 357/409`.
PUBLISHED = {"fields": (3802, 4562), "types": (357, 409)}


def differ():
    path = os.path.join(REPO, "rust/tools/api-surface-diff.py")
    spec = importlib.util.spec_from_file_location("api_surface_diff", path)
    mod = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(mod)
    return mod


def load(name):
    with open(os.path.join(DIR, name), encoding="utf-8") as handle:
        return json.load(handle)


def halves():
    ref = load("dto-reference-metadata-%s.json" % RUN_DATE)
    port = load("dto-port-metadata-%s.json" % RUN_DATE)
    return ref, port


def port_roots(port, kinds=("Query", "Mutation", "Subscription")):
    out = {}
    for kind in kinds:
        entries = {}
        for op, meta in port["ops"].items():
            if kind in (meta.get("kinds") or []):
                entries[op] = {"returnNamedType": meta.get("returnNamedType"),
                               "args": meta.get("args") or {}}
        out[kind] = entries
    return out


def replay(ref, port, current_rule):
    """`compute_coverage`'s DTO legs only. current_rule=False is the pre-1dab0dcbd skip."""
    reg = port["typeRegistry"]
    roots = port_roots(port)
    t = {"types": 0, "fields": 0}
    h = {"types": 0, "fields": 0}
    for kind, ref_ops in ref["roots"].items():
        for op, meta in ref_ops.items():
            port_op = roots.get(kind, {}).get(op)
            if port_op is None:
                continue
            ref_named = meta.get("returnNamedType")
            if not ref_named:
                continue
            ref_type = ref["types"].get(ref_named)
            if not ref_type or ref_type["kind"] not in RICH_KINDS:
                continue
            port_fields = (reg.get(port_op.get("returnNamedType") or "") or {}).get("fields") or {}
            if not port_fields:
                if not current_rule:
                    continue
                t["types"] += 1
                t["fields"] += len(ref_type["fields"])
                continue
            t["types"] += 1
            h["types"] += 1
            t["fields"] += len(ref_type["fields"])
            h["fields"] += sum(1 for f in ref_type["fields"] if f in port_fields)
    return {"types": dict(t, hits=h["types"]), "fields": dict(t, hits=h["fields"])}


def divergent_pairs(ref, port):
    """Every (root, refType) the current rule files as a DTO miss: the port publishes no fields."""
    reg = port["typeRegistry"]
    roots = port_roots(port)
    out = []
    for kind, ref_ops in sorted(ref["roots"].items()):
        for op, meta in sorted(ref_ops.items()):
            port_op = roots.get(kind, {}).get(op)
            if port_op is None:
                continue
            ref_named = meta.get("returnNamedType")
            ref_type = ref["types"].get(ref_named or "")
            if not ref_type or ref_type["kind"] not in RICH_KINDS:
                continue
            port_named = port_op.get("returnNamedType")
            entry = reg.get(port_named or "")
            if entry and entry.get("fields"):
                continue
            out.append({
                "kind": kind,
                "root": op,
                "refType": ref_named,
                "refKind": ref_type["kind"],
                "refFieldCount": len(ref_type["fields"]),
                "refFields": sorted(ref_type["fields"]),
                "portType": port_named,
                "portTypeNameMatches": port_named == ref_named,
                "portRegistryState": ("absent" if entry is None
                                      else "declared-empty" if entry.get("fields") == {}
                                      else "unknown"),
                "registryLine": (port["registryLines"].get(port_named or "")
                                 or port["registryLines"].get(ref_named) or [None, None])[1],
                "rootDeclaredLine": (port["ops"].get(op, {}).get("declared") or [None, None])[1],
            })
    return out


def classify(pair, port):
    """Name which port table owns the gap, from the registries the differ itself reads."""
    name = pair["refType"]
    port_name = pair["portType"] or ""
    where = []
    for key, label in (("typeRegistry", "TYPE_REGISTRY"), ("enumValues", "ENUM_VALUES"),
                       ("inputTypes", "INPUT_TYPES"), ("unionRegistry", "UNION_REGISTRY")):
        for probe in {n for n in (name, port_name) if n}:
            if probe in port[key]:
                where.append("%s:%s" % (label, probe))
    return {
        "declaredIn": where,
        "refTypeRegisteredInPort": name in port["typeRegistry"],
        "class": _class(pair, where),
    }


def _plain(text):
    return re.sub(r"[\[\]!]", "", text or "")


def _class(pair, where):
    labels = {w.split(":")[0] for w in where}
    port_name = pair["portType"]
    if not port_name:
        # ROOT_TYPE_TEXTS carries no type text for this root, so compute_coverage looks up
        # registry_types[""] and cannot find it. Whether the port serves the fields live is a
        # separate question this replay cannot answer.
        return "1-root-declares-no-return-type"
    if pair["portRegistryState"] == "declared-empty":
        return "2-registry-entry-has-no-field-list"
    if pair["refType"] in labels:
        return "3-port-names-another-type-and-that-one-is-absent"
    return "4-port-names-a-type-absent-from-the-registry"


def unmeasured_surface(ref, port):
    """What neither DTO column can ever see, so the ratio cannot fall when it diverges."""
    reg = port["typeRegistry"]
    roots = port_roots(port)
    in_scope = {}
    for kind, ref_ops in ref["roots"].items():
        for op, meta in ref_ops.items():
            port_op = roots.get(kind, {}).get(op)
            named = meta.get("returnNamedType")
            if port_op is None or not named:
                continue
            t = ref["types"].get(named)
            if t and t["kind"] in RICH_KINDS:
                in_scope.setdefault(named, []).append(op)
    name_only = nullability = 0
    type_diffs = []
    for tname, entry in sorted(reg.items()):
        ref_type = ref["types"].get(tname)
        if not ref_type:
            continue
        for fname, fmeta in sorted(entry["fields"].items()):
            if fname not in ref_type["fields"]:
                continue
            if not fmeta.get("namedType"):
                name_only += 1
                continue
            ref_t = ref_type["fields"][fname]["type"] or ""
            port_t = fmeta.get("type") or ""
            if _plain(ref_t) != _plain(port_t):
                type_diffs.append((tname, fname, ref_t, port_t, "named-type"))
            elif ref_t != port_t:
                nullability += 1
                type_diffs.append((tname, fname, ref_t, port_t, "wrapping"))
    ref_rich = {t for t, v in ref["types"].items() if v["kind"] in RICH_KINDS}
    port_rich = {t for t, v in reg.items()}
    port_field_entries = sum(len(e["fields"]) for e in reg.values())
    port_typed = sum(1 for e in reg.values() for v in e["fields"].values() if v.get("namedType"))
    port_wrapped = sum(1 for e in reg.values() for v in e["fields"].values()
                       if v.get("type") and ("!" in v["type"] or "[" in v["type"]))
    extra_fields = []
    for tname, entry in sorted(reg.items()):
        ref_type = ref["types"].get(tname)
        if not ref_type:
            continue
        for fname in sorted(entry["fields"]):
            if fname not in ref_type["fields"]:
                extra_fields.append("%s.%s" % (tname, fname))
    return {
        "portFieldEntriesTotal": port_field_entries,
        "portFieldEntriesWithADeclaredType": port_typed,
        "portTypeTextsCarryingNullabilityOrList": port_wrapped,
        "richTypesInScopeFromRoots": len(in_scope),
        "richTypesReferenceDeclares": len(ref_rich),
        "richTypesReachedByNoRoot": len(ref_rich - set(in_scope)),
        "matchedFieldNamesWithoutPortType": name_only,
        "matchedFieldNamesWithWrappingOnly": nullability,
        "fieldTypeDivergences": type_diffs,
        "portOnlyFieldNames": extra_fields,
        "referenceOnlyTypesNeverInAnyDenominator": len(ref_rich - port_rich),
    }


def row_leg_asymmetry():
    """Do the published artifacts FILE a row for the pairs the ratio now counts as misses?"""
    out = {}
    for path in sorted(glob.glob(os.path.join(REPO, "rust/parity/**/api-surface-diff-*.json"),
                                 recursive=True)):
        try:
            data = json.load(open(path, encoding="utf-8"))
        except Exception:
            continue
        cov = ((data.get("coverage") or {}).get("metadata") or {})
        declared = (cov.get("dtoFields") or {}).get("referenceDeclared")
        if not declared:
            continue
        kinds = {}
        for row in data.get("rows") or []:
            kinds[row.get("kind")] = kinds.get(row.get("kind"), 0) + 1
        dto_kinds = {k: v for k, v in kinds.items() if str(k).startswith("dto")}
        out[os.path.relpath(path, REPO)] = {
            "measuredAt": data.get("measuredAt"),
            "dtoFields": "%s/%s" % ((cov.get("dtoFields") or {}).get("portMatches"), declared),
            "dtoTypes": "%s/%s" % ((cov.get("dtoTypes") or {}).get("portMatches"),
                                   (cov.get("dtoTypes") or {}).get("referenceDeclared")),
            "rows": len(data.get("rows") or []),
            "dtoRows": sum(dto_kinds.values()),
            "dtoRowKinds": dto_kinds,
        }
    return out


def live_half():
    return load("dto-port-live-metadata-%s.json" % RUN_DATE)


def live_verdicts(ref, port, live):
    """Ask the running port, per pair the current rule files as a miss, whether it actually serves it.

    The source-half replay can only see what `selection.rs` declares. The live half carries the
    field lists, the `!`/`[]` wrappers and the root return types the server actually answers, so it
    separates a port that does not serve the surface from an instrument that cannot read it.
    """
    live_reg = {name: entry for name, entry in live["types"].items() if entry["kind"] in RICH_KINDS}
    out = []
    for pair in divergent_pairs(ref, port):
        ref_type = ref["types"][pair["refType"]]
        ref_fields = sorted(ref_type["fields"])
        live_root = (live["roots"].get(pair["kind"]) or {}).get(pair["root"])
        live_named = (live_root or {}).get("returnNamedType")
        # Compare against the port's live type UNDER THE REFERENCE NAME as well: the root->type edge
        # is what the port fails to report, so the link alone cannot tell an undeclared type from a
        # declared one whose edge is missing.
        by_link = live_reg.get(live_named or "")
        by_name = live_reg.get(pair["refType"])
        entry = by_name or {}
        port_field_map = entry.get("fields") or {}
        port_fields = sorted(port_field_map)
        missing = [f for f in ref_fields if f not in port_fields]
        extra = [f for f in port_fields if f not in ref_fields]
        nullability = []
        type_diff = []
        for fname in ref_fields:
            if fname not in port_field_map:
                continue
            ref_t = ref_type["fields"][fname]["type"] or ""
            port_t = port_field_map[fname]["type"] or ""
            if _plain(ref_t) != _plain(port_t):
                type_diff.append("%s: %s vs %s" % (fname, ref_t, port_t))
            elif ref_t != port_t:
                nullability.append("%s: %s vs %s" % (fname, ref_t, port_t))
        out.append({
            "kind": pair["kind"],
            "root": pair["root"],
            "refType": pair["refType"],
            "refFieldCount": len(ref_fields),
            "sourceClass": _class(pair, classify(pair, port)["declaredIn"]),
            "sourceRegistryLine": pair["registryLine"],
            "rootDeclaredLine": pair["rootDeclaredLine"],
            "liveRootServed": live_root is not None,
            "liveReturnNamedType": live_named,
            "liveReturnResolved": bool(live_named),
            "liveTypeNameMatchesRef": live_named == pair["refType"],
            "liveTypeDeclaredUnderRefName": by_name is not None,
            "liveTypeKind": (by_name or {}).get("kind"),
            "liveFieldCount": len(port_fields),
            "missingFields": missing,
            "extraFields": extra,
            "nullabilityDiffs": nullability,
            "typeDiffs": type_diff,
            "verdict": _verdict(live_root, live_named, by_name, port_fields, ref_fields),
        })
    return out


def _verdict(live_root, live_named, by_name, port_fields, ref_fields):
    if live_root is None:
        return "1-root-absent-from-the-port-schema"
    if by_name is None:
        return "2-type-absent-from-the-port-schema"
    if not port_fields:
        return "3-type-present-live-with-no-fields"
    if set(ref_fields) == set(port_fields):
        return ("4-fields-identical-root-link-unresolved" if not live_named
                else "5-fields-identical")
    return "6-field-names-differ"


def type_rollup(verdicts):
    """One entry per reference type, with the field names the port's own live schema lacks."""
    out = {}
    for row in verdicts:
        e = out.setdefault(row["refType"], {
            "pairs": 0, "roots": [], "refFields": row["refFieldCount"],
            "liveFields": row["liveFieldCount"], "liveDeclared": row["liveTypeDeclaredUnderRefName"],
            "liveKind": row["liveTypeKind"], "rootLinkResolved": row["liveReturnResolved"],
            "missing": [], "extra": [], "verdict": row["verdict"],
        })
        e["pairs"] += 1
        e["roots"].append("%s/%s" % (row["kind"], row["root"]))
        e["missing"] = sorted(set(e["missing"]) | set(row["missingFields"]))
        e["extra"] = sorted(set(e["extra"]) | set(row["extraFields"]))
    return dict(sorted(out.items()))


def live_coverage(ref, live, mod):
    """The differ's own function over the LIVE port half instead of the source parse."""
    roots = {kind: ops for kind, ops in live["roots"].items()}
    reg = {name: entry for name, entry in live["types"].items()}
    out = mod.compute_coverage(ref, roots, registry_types=reg)
    return {"dtoFields": out["dtoFields"], "dtoTypes": out["dtoTypes"]}


def reconcile_live_roots(ref, port, live):
    """Source type registry, live root membership: does the published 4562/3802 come back?"""
    reg = port["typeRegistry"]
    live_ops = {op for kind in live["roots"] for op in live["roots"][kind]}
    t = {"types": 0, "fields": 0}
    h = {"types": 0, "fields": 0}
    for kind, ref_ops in ref["roots"].items():
        for op, meta in ref_ops.items():
            if op not in live_ops:
                continue
            src = port["ops"].get(op)
            if not src:
                continue
            ref_named = meta.get("returnNamedType")
            ref_type = ref["types"].get(ref_named or "")
            if not ref_type or ref_type["kind"] not in RICH_KINDS:
                continue
            t["types"] += 1
            t["fields"] += len(ref_type["fields"])
            port_fields = (reg.get(src.get("returnNamedType") or "") or {}).get("fields") or {}
            if port_fields:
                h["types"] += 1
                h["fields"] += sum(1 for f in ref_type["fields"] if f in port_fields)
    return {"types": dict(t, hits=h["types"]), "fields": dict(t, hits=h["fields"])}


def main():
    ref, port = halves()
    mod = differ()
    live = mod.compute_coverage(ref, port_roots(port), registry_types=port["typeRegistry"])
    old = replay(ref, port, current_rule=False)
    new = replay(ref, port, current_rule=True)
    pairs = divergent_pairs(ref, port)
    rows = []
    for pair in pairs:
        row = dict(pair)
        row.update(classify(pair, port))
        rows.append(row)
    unmeasured = unmeasured_surface(ref, port)
    artifacts = row_leg_asymmetry()
    distinct = {}
    for row in rows:
        distinct.setdefault(row["refType"], {"pairs": 0, "fields": 0, "roots": []})
        distinct[row["refType"]]["pairs"] += 1
        distinct[row["refType"]]["fields"] += row["refFieldCount"]
        distinct[row["refType"]]["roots"].append("%s/%s" % (row["kind"], row["root"]))
    summary = {
        "measuredAt": time.strftime("%Y-%m-%dT%H:%M:%S%z"),
        "runDate": RUN_DATE,
        "referenceCapturedAt": ref["capturedAt"],
        "portCapturedAt": port["capturedAt"],
        "ruleChangeCommit": "1dab0dcbd",
        "differModule": "rust/tools/api-surface-diff.py",
        "publishedLedgerRow": PUBLISHED,
        "differOwnFunction": {"dtoFields": live["dtoFields"], "dtoTypes": live["dtoTypes"]},
        "replayPreRule": old,
        "replayCurrentRule": new,
        "pairCount": len(rows),
        "fieldCountOverPairs": sum(r["refFieldCount"] for r in rows),
        "distinctTypes": len(distinct),
        "distinctTypeFields": sum(v["fields"] for v in distinct.values()),
        "classCensus": _census(rows),
        "unmeasuredSurface": {k: v for k, v in unmeasured.items() if k != "fieldTypeDivergences"}
                             | {"fieldTypeDivergenceCount": len(unmeasured["fieldTypeDivergences"])},
        "publishedArtifacts": artifacts,
        "artifactsWithLedgerDenominator": sorted(
            name for name, block in artifacts.items()
            if block["dtoFields"].endswith("/4562")),
    }
    if "--live" in sys.argv:
        live_report(ref, port, mod, rows)
        return
    with open(os.path.join(DIR, "dto-rule-replay-%s.json" % RUN_DATE), "w", encoding="utf-8") as f:
        json.dump({"summary": summary, "pairs": rows, "distinct": distinct,
                   "fieldTypeDivergences": unmeasured["fieldTypeDivergences"]}, f, indent=1)
    for line in _report(summary, rows, distinct):
        print(line)


def live_report(ref, port, mod, source_rows):
    """Settle each source-half miss against the running port, then write the verdict artifact."""
    lp = live_half()
    verdicts = live_verdicts(ref, port, lp)
    rollup = type_rollup(verdicts)
    cov = live_coverage(ref, lp, mod)
    rec = reconcile_live_roots(ref, port, lp)
    census = {}
    for row in verdicts:
        census[row["verdict"].split(":")[0]] = census.get(row["verdict"].split(":")[0], 0) + 1
    over_pairs = sum(len(r["missingFields"]) for r in verdicts)
    summary = {
        "measuredAt": time.strftime("%Y-%m-%dT%H:%M:%S%z"),
        "runDate": RUN_DATE,
        "referenceCapturedAt": ref["capturedAt"],
        "portSourceCapturedAt": port["capturedAt"],
        "portLiveCapturedAt": lp["capturedAt"],
        "portLiveBinary": lp.get("binary"),
        "portLiveWorkspace": lp.get("workspaceId"),
        "portLiveTypeCount": len(lp["types"]),
        "portLiveRootCount": {k: len(v) for k, v in lp["roots"].items()},
        "publishedLedgerRow": PUBLISHED,
        "sourceHalfCoverage": {
            "dtoFields": mod.compute_coverage(ref, port_roots(port),
                                              registry_types=port["typeRegistry"])["dtoFields"],
            "dtoTypes": mod.compute_coverage(ref, port_roots(port),
                                             registry_types=port["typeRegistry"])["dtoTypes"]},
        "liveHalfCoverage": cov,
        "sourceRegistryLiveRootMembership": rec,
        "pairCount": len(verdicts),
        "distinctTypes": len(rollup),
        "verdictCensus": dict(sorted(census.items())),
        "missingFieldNamesOverPairs": over_pairs,
        "liveOnlyExtraFieldNamesOverPairs": sum(len(r["extraFields"]) for r in verdicts),
        "nullabilityLegsOverPairs": sum(len(r["nullabilityDiffs"]) for r in verdicts),
        "typeLegsOverPairs": sum(len(r["typeDiffs"]) for r in verdicts),
    }
    with open(os.path.join(DIR, "dto-live-verdicts-%s.json" % RUN_DATE), "w",
              encoding="utf-8") as f:
        json.dump({"summary": summary, "pairs": verdicts, "types": rollup}, f, indent=1)
    print("=== live port half ===")
    print("  types %d, roots %s, captured %s, binary %s" % (
        summary["portLiveTypeCount"], summary["portLiveRootCount"],
        summary["portLiveCapturedAt"], (summary["portLiveBinary"] or "")[:70]))
    print("  differ over the SOURCE half: fields %d/%d, types %d/%d" % (
        summary["sourceHalfCoverage"]["dtoFields"]["portMatches"],
        summary["sourceHalfCoverage"]["dtoFields"]["referenceDeclared"],
        summary["sourceHalfCoverage"]["dtoTypes"]["portMatches"],
        summary["sourceHalfCoverage"]["dtoTypes"]["referenceDeclared"]))
    print("  differ over the LIVE half:   fields %d/%d (%s%%), types %d/%d (%s%%)" % (
        cov["dtoFields"]["portMatches"], cov["dtoFields"]["referenceDeclared"],
        cov["dtoFields"]["pct"], cov["dtoTypes"]["portMatches"],
        cov["dtoTypes"]["referenceDeclared"], cov["dtoTypes"]["pct"]))
    print("  source registry + live root membership: fields %d/%d, types %d/%d" % (
        rec["fields"]["hits"], rec["fields"]["fields"], rec["types"]["hits"], rec["types"]["types"]))
    print("=== verdicts over the %d pairs the published rule files as misses ===" % len(verdicts))
    print("  %s" % json.dumps(summary["verdictCensus"]))
    print("  missing field names over pairs=%d, live-only extra=%d, nullability=%d, type=%d" % (
        summary["missingFieldNamesOverPairs"], summary["liveOnlyExtraFieldNamesOverPairs"],
        summary["nullabilityLegsOverPairs"], summary["typeLegsOverPairs"]))
    print("  %-28s %-24s %5s %5s %-5s %-5s %-5s %-5s %-5s %s" % (
        "reference type", "live return type", "refF", "portF", "root", "link", "type", "miss",
        "extra", "verdict"))
    for row in sorted(verdicts, key=lambda r: (r["verdict"], -r["refFieldCount"], r["root"])):
        print("  %-28s %-24s %5d %5d %-5s %-5s %-5s %-5d %-5d %s" % (
            row["refType"], str(row["liveReturnNamedType"])[:24], row["refFieldCount"],
            row["liveFieldCount"], "yes" if row["liveRootServed"] else "NO",
            "yes" if row["liveReturnResolved"] else "no",
            "yes" if row["liveTypeDeclaredUnderRefName"] else "NO",
            len(row["missingFields"]), len(row["extraFields"]), row["verdict"]))
    print("=== per reference type, against the port's own live schema ===")
    print("  %-28s %-8s %-13s %4s %5s %5s %5s %6s %s" % (
        "reference type", "kind", "declared?", "refF", "liveF", "miss", "extra", "rootLink", "pairs"))
    for name, e in rollup.items():
        print("  %-28s %-8s %-13s %4d %5d %5d %5d %6s %5d" % (
            name, str(e["liveKind"]), "yes" if e["liveDeclared"] else "NO",
            e["refFields"], e["liveFields"], len(e["missing"]), len(e["extra"]),
            "yes" if e["rootLinkResolved"] else "no", e["pairs"]))
        if e["missing"]:
            print("      missing: %s" % ", ".join(e["missing"]))
        if e["extra"]:
            print("      live-only: %s" % ", ".join(e["extra"]))


def _census(rows):
    out = {}
    for row in rows:
        out[row["class"]] = out.get(row["class"], 0) + 1
    return dict(sorted(out.items()))


def _report(s, rows, distinct):
    live = s["differOwnFunction"]
    old = s["replayPreRule"]
    new = s["replayCurrentRule"]
    pub = s["publishedLedgerRow"]
    yield "=== the differ's own function over the captured halves ==="
    yield "  dtoFields %d/%d (%s%%)   dtoTypes %d/%d (%s%%)" % (
        live["dtoFields"]["portMatches"], live["dtoFields"]["referenceDeclared"],
        live["dtoFields"]["pct"], live["dtoTypes"]["portMatches"],
        live["dtoTypes"]["referenceDeclared"], live["dtoTypes"]["pct"])
    yield "  published ledger row: fields %d/%d, types %d/%d -> fields match %s, types match %s" % (
        pub["fields"][0], pub["fields"][1], pub["types"][0], pub["types"][1],
        (live["dtoFields"]["portMatches"], live["dtoFields"]["referenceDeclared"]) == pub["fields"],
        (live["dtoTypes"]["portMatches"], live["dtoTypes"]["referenceDeclared"]) == pub["types"])
    yield "=== rule replay, same halves, two rule versions ==="
    yield "  pre-1dab0dcbd (skip): fields %d/%d, types %d/%d" % (
        old["fields"]["hits"], old["fields"]["fields"], old["types"]["hits"], old["types"]["types"])
    yield "  current (count as miss): fields %d/%d, types %d/%d" % (
        new["fields"]["hits"], new["fields"]["fields"], new["types"]["hits"], new["types"]["types"])
    yield "  the rule change moved +%d field(s) and +%d type pair(s) into the denominator" % (
        new["fields"]["fields"] - old["fields"]["fields"],
        new["types"]["types"] - old["types"]["types"])
    yield "=== the pairs the current rule adds: %d pairs over %d type name(s), %d field(s)" % (
        s["pairCount"], s["distinctTypes"], s["fieldCountOverPairs"])
    yield "  class census (per pair): %s" % json.dumps(s["classCensus"])
    yield "  %-32s %5s %6s %-18s %-30s %s" % ("reference type", "pairs", "fields",
                                              "registry state", "class(es)", "roots")
    for name, v in sorted(distinct.items(), key=lambda kv: (-kv[1]["fields"], kv[0])):
        same = [r for r in rows if r["refType"] == name]
        yield "  %-32s %5d %6d %-18s %-30s %s" % (
            name, v["pairs"], v["fields"], same[0]["portRegistryState"],
            ",".join(sorted({r["class"] for r in same}))[:30],
            ",".join(r["root"] for r in same)[:56])
    yield "=== surface no DTO column can ever score ==="
    for key in ("portFieldEntriesTotal", "portFieldEntriesWithADeclaredType",
                "portTypeTextsCarryingNullabilityOrList",
                "richTypesInScopeFromRoots", "richTypesReferenceDeclares",
                "richTypesReachedByNoRoot", "matchedFieldNamesWithoutPortType",
                "matchedFieldNamesWithWrappingOnly", "fieldTypeDivergenceCount",
                "referenceOnlyTypesNeverInAnyDenominator"):
        yield "  %s = %s" % (key, s["unmeasuredSurface"][key])
    yield "  port-only field names = %d" % len(s["unmeasuredSurface"]["portOnlyFieldNames"])
    yield "=== do published runs FILE a row for the pairs they count as misses ==="
    yield "  tracked artifacts scanned: %d; runs whose dtoFields denominator is 4562: %d" % (
        len(s["publishedArtifacts"]), len(s["artifactsWithLedgerDenominator"]))
    for name in s["artifactsWithLedgerDenominator"][:6]:
        block = s["publishedArtifacts"][name]
        yield "  %-66s fields %s types %s rows=%d dtoRows=%d %s" % (
            name[-66:], block["dtoFields"], block["dtoTypes"], block["rows"],
            block["dtoRows"], json.dumps(block["dtoRowKinds"])[:70])


if __name__ == "__main__":
    main()
