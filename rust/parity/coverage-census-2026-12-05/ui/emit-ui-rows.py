#!/usr/bin/env python3
"""UI-1 instrument: score the DOM/geometry parity tier as ledger rows so it can go red in a gate.

Why this file exists: `rust/UI_PARITY.md` carries a `GENERATED ui-parity-diff` block of 1483 lines that is a
narrative lane log - no `OPEN`/`CLOSED` cell, no counted id - and `rust/tools/measure-batch-ledger.sh` names no
UI family, so the whole DOM tier was scored by zero rows. The primary evidence already exists on disk and is
tracked: `rust/parity/ui-tier/<run>/<scenario>-{reference,nudge,diff}.json` plus `surface-status.json`, produced
by `rust/tools/ui-parity-harness.mjs` and `ui-parity-compare`-style differ. This script reads those artifacts
offline - no browser, no port, no token - and turns each scenario into counted rows.

Runs read (all tracked, read-only):
  2026-12-05-fdfffdad-ui   primary: 5 scenarios with both halves and a diff
  2026-12-05-fdfffdad-raw  same day, same port build, capture mode `raw` (adds a `textLen` slot)
  2026-12-05-87b286d0-after previous day's objects-only run, different port build

The tier's `matched` boolean is not adopted as the verdict, because three measured properties of these
artifacts make a bare `matched=PASS/FAIL` row worth less than nothing:

* A scenario can be a restatement of another. `surface-status.json` labels `signin` `duplicate_of:welcome` and
  the two port halves carry the SAME dom fingerprint (`052ac4ed`), while the reference halves differ
  (`4cee9a5e` vs `b914dd00`). The port side of that pair was measured twice.
* A selector name is not a selector match. On `password`, `focused` resolves to the reference's password field
  (it carries `type`) and to the port's email field (it does not), so its `rect` and `style.border` differences
  compare two elements.
* The capture reads the ATTRIBUTE slot only (`ui-parity-harness.mjs:90-91` maps `node.attributes`), never
  `node.value`. An empty port `attributes.value` against a filled reference one therefore cannot distinguish
  "the field never received the text" from "the framework writes the property, not the attribute".

States:
  CLOSED      0 differences, the scenario is not a restatement, and its selector pairing is like-for-like
  OPEN        >=1 difference between nodes this pair actually compares
  OPEN-SCOPE  the ignore list drops compared paths, so whichever verdict the scenario got, it is a verdict on
              a subset - parity of the rest is not parity of the surface
  OPEN-CAP    two runs of the same port build disagree, so the count is a property of the capture mode
  CEILING     the pair cannot decide: restated scenario, mispaired selector, attribute-vs-property slot, or the
              document-wide node census being a different scope from the selector-scoped path census

Usage: python3 .../ui/emit-ui-rows.py [--json OUT] [--check] [--ledger PATH] [--strict-improvement]
Exit (see ../parity_row_contract.py): 0 = no CLOSED -> OPEN movement against the published UI-* rows,
1 = such a regression, 2 = the artifacts could not be read, 3 = rows added or opened (suppressed without
`--strict-improvement`, because the family's first run mints ids no ledger has ever held).
"""
import json
import sys
from collections import Counter
from pathlib import Path

HERE = Path(__file__).resolve().parent
REPO = next(p for p in [HERE.parents[3], HERE.parents[2]] if (p / "rust" / "tools").is_dir())
sys.path.insert(0, str(HERE.parent))
import parity_row_contract as contract  # noqa: E402  (run by path, not as a package)

LEDGER = REPO / "rust/parity/coverage-census-2026-12-05/ledger-rows.md"
if "--ledger" in sys.argv:
    LEDGER = Path(sys.argv[sys.argv.index("--ledger") + 1])
# `--check` suppresses the id-map write only. The UI family has no published rows yet, so on the first run it
# mints ids WITHOUT them being in any ledger, and `contract.comparison` reads every unlisted row back as
# `tracked_absent` - a term it treats as an improvement, which would make that first run exit non-zero against a
# ledger that never held the family. Later runs move normally, because the ids are in the region by then.
STRICT = "--strict-improvement" in sys.argv
TIERS = REPO / "rust" / "parity" / "ui-tier"
PRIMARY = TIERS / "2026-12-05-fdfffdad-ui"
CONTROL = TIERS / "2026-12-05-fdfffdad-raw"
PRIOR = TIERS / "2026-12-05-87b286d0-after"
SCEN = ("objects", "password", "signin", "toast", "welcome")
ID_MAP = HERE / "ui-row-ids.json"
HARNESS_ANCHOR = "rust/tools/ui-parity-harness.mjs:90-91 (node.attributes only, no node.value)"


def load(path):
    if not path.exists():
        return None
    try:
        return json.loads(path.read_text(encoding="utf8"))
    except (ValueError, OSError):
        return None


def leaf_census(obj, prefix="", depth=0):
    """Dotted paths the capture actually exposes - the selector-scoped denominator for the ignore list."""
    if depth > 4:
        return []
    if isinstance(obj, dict):
        out = []
        for k, v in obj.items():
            out += leaf_census(v, f"{prefix}.{k}" if prefix else str(k), depth + 1)
        return out
    if isinstance(obj, list):
        return [f"{prefix}[]"]
    return [prefix]


def diff_paths(diff):
    return [str(e.get("path")) for e in (diff or {}).get("differences") or [] if isinstance(e, dict)]


def identity(sel):
    """What element a selector name resolved to. `id` is deliberately excluded: the reference renders element
    ids and the port renders none, so including it flags every selector and hides the ones that really landed
    on two different fields."""
    attrs = (sel or {}).get("attributes") or {}
    return (str((sel or {}).get("tag") or "?"), str(attrs.get("placeholder") or ""),
            str(attrs.get("type") or ""))


def main():
    out_json = sys.argv[sys.argv.index("--json") + 1] if "--json" in sys.argv else None
    check = "--check" in sys.argv
    ids = json.load(open(ID_MAP, encoding="utf8")) if ID_MAP.exists() else {}
    prior_ids = set(ids)
    nxt = max([1] + [int(v) for v in ids.values()]) + 1

    def rid(key):
        nonlocal nxt
        if key not in ids:
            ids[key] = nxt
            nxt += 1
        return f"UI-{ids[key]}"

    rows = []
    if not PRIMARY.is_dir() or not any((PRIMARY / f"{s}-diff.json").exists() for s in SCEN):
        print("UI_LEG_BROKEN=1 - no tracked primary ui-tier run with diff artifacts, so there is no evidence")
        return 2
    status = load(PRIMARY / "surface-status.json") or {}

    for scen in SCEN:
        ref = load(PRIMARY / f"{scen}-reference.json")
        port = load(PRIMARY / f"{scen}-nudge.json")
        diff = load(PRIMARY / f"{scen}-diff.json")
        st = status.get(scen) or {}
        sides = st.get("sides") or {}
        base = {"reference": f"{(sides.get('reference') or {}).get('nodes')} nodes",
                "port": f"{(sides.get('nudge') or {}).get('nodes')} nodes",
                "anchor": f"rust/parity/ui-tier/{PRIMARY.name}/{scen}-*.json"}
        if diff is None:
            rows.append(dict(key=f"{scen}|verdict", state="CEILING",
                             note="the tracked primary run holds no diff artifact for this scenario", **base))
            continue
        paths = diff_paths(diff)
        ignored = [str(p) for p in diff.get("ignored") or []]
        matched, count = bool(diff.get("matched")), int(diff.get("differenceCount") or 0)
        if matched != (count == 0):
            print(f"UI_SELFCONTRADICTION scenario={scen} matched={matched} differenceCount={count}")
        # Pairing is checked over EVERY selector both halves expose, not only the ones that differ: a scenario
        # that reports 0 differences while a name resolves to two elements has not compared that name at all,
        # so its PASS is vacuous. `id` is deliberately out of the identity - the port renders no element ids and
        # including it would flag every selector.
        rsel, psel = (ref or {}).get("selectors") or {}, (port or {}).get("selectors") or {}
        mispaired = []
        for name in sorted(set(rsel) & set(psel)):
            r_id, p_id = identity(rsel[name]), identity(psel[name])
            if r_id != p_id:
                mispaired.append(f"{name}: ref {r_id[0]} ph={r_id[1]!r} type={r_id[2]!r} vs "
                                 f"port {p_id[0]} ph={p_id[1]!r} type={p_id[2]!r}")
        bad_names = {m.split(":")[0] for m in mispaired}
        decides = [p for p in paths if p.split(".")[1] not in bad_names]
        value_slot = [p for p in paths if p.endswith(".attributes.value")]
        dup_of = str(st.get("status") or "")
        if dup_of.startswith("duplicate_of:"):
            twin = dup_of.split(":", 1)[1]
            twin_sides = (status.get(twin) or {}).get("sides") or {}
            rows.append(dict(key=f"{scen}|verdict", state="CEILING",
                             note=f"the harness labels this scenario a restatement of `{twin}`: the port side "
                                  f"carries the same dom fingerprint ({(sides.get('nudge') or {}).get('dom')}) "
                                  f"as that scenario's port capture ({(twin_sides.get('nudge') or {}).get('dom')}), "
                                  "while the two reference halves do differ "
                                  f"({(sides.get('reference') or {}).get('dom')} vs "
                                  f"{(twin_sides.get('reference') or {}).get('dom')}) - so the {count} "
                                  "difference(s) here rest on a port DOM that was already measured",
                             **base))
        elif count == 0 and mispaired:
            rows.append(dict(key=f"{scen}|verdict", state="CEILING",
                             note=f"0 differences reported, but {len(mispaired)} selector name(s) resolve to a "
                                  "different element per side, so the pass never compared those names: "
                                  + "; ".join(mispaired[:2]) + (" ..." if len(mispaired) > 2 else "")
                                  + " - `matched=True` is vacuous for them, which is neither parity nor a "
                                    "divergence", **base))
        elif count == 0:
            rows.append(dict(key=f"{scen}|verdict", state="CLOSED",
                             note=f"0 differences across {len(leaf_census(ref))} reference / "
                                  f"{len(leaf_census(port))} port exposed paths; the scenario is labelled "
                                  f"`{dup_of or 'measured'}` and every one of the "
                                  f"{len(set(rsel) & set(psel))} shared "
                                  "selector names resolves to the same element kind and field on both sides",
                             **base))
        elif not decides:
            rows.append(dict(key=f"{scen}|verdict", state="CEILING",
                             note=f"all {count} reported difference(s) sit under a selector name that resolved to "
                                  "a different element per side, so this pair compares two nodes for every one of "
                                  "them and decides nothing (see the selector-pair row)", **base))
        else:
            rows.append(dict(key=f"{scen}|verdict", state="OPEN",
                             note=f"{count} difference(s), {len(decides)} of them between like-for-like nodes: "
                                  + "; ".join(".".join(p.split(".", 2)[1:3]) for p in decides[:3])
                                  + (" ..." if len(decides) > 3 else "")
                                  + (f" (and {len(paths) - len(decides)} under a selector that resolved to a "
                                     "different element per side - see the selector-pair row)" if mispaired
                                     else ""), **base))
        # Emitted for EVERY scenario with an ignore list, not only the clean ones. The first version gated this on
        # `count == 0` and the flip leg caught it: adding one difference to `toast` made the row disappear
        # (`UI_ROW_NO_LONGER_EMITTED UI-14`), i.e. the un-compared surface stopped being tracked at the exact
        # moment the scenario also had a real divergence. Measured ignore-list sizes are 59 / 79 / 31 / 81 / 86,
        # so all five scenarios carry the bound and only two were reported.
        if ignored:
            tops = ", ".join(f"{k} x{v}" for k, v in
                             Counter(p.rsplit(".", 1)[-1] for p in ignored).most_common(4))
            rows.append(dict(key=f"{scen}|ignore", state="OPEN-SCOPE",
                             note=f"the verdict above is bounded by {len(ignored)} ignored path(s) across "
                                  f"{len({p.split('.')[1] for p in ignored if p.startswith('selectors.')})} "
                                  f"selector name(s) and 4 document paths (top classes: {tops}) - each one is a "
                                  "property the two sides could have disagreed on and did not get asked, so the "
                                  "surface is not compared in full whatever the verdict says", **base))
        if mispaired:
            rows.append(dict(key=f"{scen}|selector-pair", state="CEILING",
                             note=f"{len(mispaired)} selector name(s) resolved to different elements per side, "
                                  "so every path under them compares two nodes: " + "; ".join(mispaired[:2])
                                  + (" ..." if len(mispaired) > 2 else "")
                                  + " - these are not passes and not divergences; the scenario driver needs a "
                                    "side-agnostic selector before the geometry under this name can be scored",
                             **base))
        if value_slot:
            rows.append(dict(key=f"{scen}|value-slot", state="CEILING",
                             note=f"{len(value_slot)} path(s) differ only in `attributes.value` "
                                  f"({'; '.join('.'.join(p.split('.', 2)[1:3]) for p in value_slot[:2])}) "
                                  "and the capture "
                                  f"records the attribute slot only - {HARNESS_ANCHOR} - so an empty port "
                                  "attribute cannot separate 'the field never received the text' from 'the "
                                  "framework writes the property, not the attribute'. Not a divergence and not "
                                  "a pass until a property slot is captured", **base))
        if ref is not None and port is not None and sides:
            r_nodes, p_nodes = (sides.get("reference") or {}).get("nodes"), (sides.get("nudge") or {}).get("nodes")
            if isinstance(r_nodes, int) and isinstance(p_nodes, int) and r_nodes != p_nodes:
                rows.append(dict(key=f"{scen}|node-scope", state="CEILING",
                                 note=f"the document-wide node census differs ({r_nodes} ref vs {p_nodes} port) "
                                      f"while the selector-scoped path census does not "
                                      f"({len(leaf_census(ref))} vs {len(leaf_census(port))}) - the two numbers "
                                      "measure different scopes, so a row keyed on `nodes` alone would be a "
                                      "scope error in either direction", **base))

    # Cross-run legs: the same scenario measured by more than one tracked run.
    for scen in SCEN:
        a, b = load(PRIMARY / f"{scen}-diff.json"), load(CONTROL / f"{scen}-diff.json")
        if a is None or b is None:
            continue
        sa = (status.get(scen) or {}).get("sides", {}).get("nudge", {}).get("dom")
        cstat = load(CONTROL / "surface-status.json") or {}
        sb = (cstat.get(scen) or {}).get("sides", {}).get("nudge", {}).get("dom")
        pa, pb = set(diff_paths(a)), set(diff_paths(b))
        base = {"reference": f"{len(pa)} paths in {PRIMARY.name} vs {len(pb)} in {CONTROL.name}",
                "port": f"dom {sa}" + ("" if sa == sb else f" vs {sb}"),
                "anchor": f"rust/parity/ui-tier/{PRIMARY.name} vs {CONTROL.name}"}
        if sa == sb and pa != pb:
            rows.append(dict(key=f"{scen}|stability", state="OPEN-CAP",
                             note=f"two runs of the SAME port build report {len(pa)} and {len(pb)} differences: "
                                  f"only the {CONTROL.name} run compares "
                                  + ", ".join(sorted(pb - pa)[:3])
                                  + (f"; only {PRIMARY.name} compares " + ", ".join(sorted(pa - pb)[:3])
                                     if pa - pb else "")
                                  + " - the count is a property of the capture mode, so neither number retires "
                                    "or confirms the divergence on its own", **base))
        elif sa == sb and pa == pb:
            rows.append(dict(key=f"{scen}|stability", state="CLOSED",
                             note=f"two runs of the same port build (dom {sa}) report an identical "
                                  f"{len(pa)}-path difference set - the reading is reproducible", **base))

    for r in rows:
        r["id"] = rid(r["key"])
        for k in ("note", "reference", "port", "anchor"):
            r[k] = str(r[k]).replace("|", "/")

    for r in rows:
        print(f'| {r["id"]} | {r["state"]} | {r["note"]} | reference {r["reference"]} | '
              f'port {r["port"]} | {r["anchor"]} |')
    tally = {s: sum(1 for r in rows if r["state"] == s)
             for s in ("CLOSED", "OPEN", "OPEN-SCOPE", "OPEN-CAP", "CEILING")}
    print(f"UI_TALLY rows={len(rows)} CLOSED={tally['CLOSED']} OPEN={tally['OPEN']} "
          f"OPEN-SCOPE={tally['OPEN-SCOPE']} OPEN-CAP={tally['OPEN-CAP']} CEILING={tally['CEILING']} "
          f"scenarios={len(SCEN)} runs=2")
    print(f"UI_SCOPES primary={PRIMARY.name} control={CONTROL.name} "
          f"control_scenarios={len([s for s in SCEN if (CONTROL / f'{s}-diff.json').exists()])}")
    new_keys = sorted(set(ids) - prior_ids)
    if new_keys and not check:
        json.dump(ids, open(ID_MAP, "w", encoding="utf8"), indent=2, sort_keys=True)
    print(f"UI_IDS new={len(new_keys)} persisted={bool(new_keys) and not check} "
          f"path={ID_MAP.relative_to(REPO)}")
    if out_json:
        json.dump({"primary_run": PRIMARY.name, "control_run": CONTROL.name,
                   "scenarios": list(SCEN), "rows": rows}, open(out_json, "w", encoding="utf8"), indent=2)
    return contract.exit_code(rows, "UI", LEDGER, sys.stderr, owned={f"UI-{v}" for v in ids.values()},
                              strict_improvement=STRICT)


sys.exit(main())
