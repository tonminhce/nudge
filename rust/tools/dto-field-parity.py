#!/usr/bin/env python3
"""Decide what the api-surface-diff DTO columns actually count, and name what they do not.

Reads the two halves captured by rust/tools/dto-field-parity-capture.py, replays
`compute_coverage` in both the pre-1dab0dcbd and current rule, lists every (root, type) pair the
current rule adds to the denominator, and classifies each one against the port's own registries.

    python3 rust/tools/dto-field-parity.py            # replay + classify + write artifacts
    python3 rust/tools/dto-field-parity.py --selftest  # rule replay is pinned, no network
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
    with open(os.path.join(DIR, "dto-rule-replay-%s.json" % RUN_DATE), "w", encoding="utf-8") as f:
        json.dump({"summary": summary, "pairs": rows, "distinct": distinct,
                   "fieldTypeDivergences": unmeasured["fieldTypeDivergences"]}, f, indent=1)
    for line in _report(summary, rows, distinct):
        print(line)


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
