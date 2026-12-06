#!/usr/bin/env python3
"""KS-1 instrument: score the hotkey tier as ledger rows, offline, so a batch can fail on regression.

Why this file exists: the tier had no scored row family (`grep -icE 'hotkey|shortcut'
rust/tools/measure-batch-ledger.sh` = 0) and the port's own shortcut table is a DOCUMENTATION table, not
the registration table - so reading only `SHORTCUT_GROUPS` finds 8 rows while the actual bindings live in
`HotkeySpec::parse(...)` call sites and raw `add_event_listener_with_callback("keydown", ...)` bodies.
An instrument that reads one of the three sources silently drops the others (KS-1l).

Sources read (all tracked, no server needed):
  PORT      rust/crates/front-app/src/**/*.rs
              (a) HotkeySpec::parse("<combo>")            -> bound handler
              (b) add_event_listener_with_callback("keydown" -> raw bound handler (invisible to (a))
              (c) SHORTCUT_GROUPS rows                     -> documented in the help modal
  REFERENCE rust/parity/coverage-census-2026-12-05/hotkeys/ref-hotkey-registry-2026-12-06.json
              (31 unique combos across 99 registration sites, extracted from the shipped :3001 bundle)

Output: one `| KS-<n> | STATE | ... |` row per combo on stdout, in the grammar the batch tally counts
(OPEN | OPEN-<UPPER> | CLOSED | CEILING), plus a `KS_TALLY ...` line.

Exit contract (shared with the MO/PR legs, implemented in ../parity_row_contract.py): 0 = nothing moved
against the published ledger rows, 1 = a row the ledger scores CLOSED is open in this measurement, 2 = the
leg could not judge (ledger unreadable). Open rows that the ledger ALREADY records as open are NOT a
failure - a leg that is red from the day it is spliced tells a batch nothing.

Numbering starts at KS-2 because KS-1a..KS-1l are the census findings already carried in `ledger-rows.md`
(KS-1l is the raw-listener discovery this instrument now scores quantitatively).

Usage: python3 rust/parity/coverage-census-2026-12-05/hotkeys/emit-hotkey-rows.py [--json <out>]
"""
import json
import os
import re
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
REPO = next(p for p in [HERE.parents[3], HERE.parents[2]] if (p / "rust" / "tools").is_dir())
sys.path.insert(0, str(HERE.parent))  # the contract module sits one level up, beside ledger-rows.md
import parity_row_contract as contract  # noqa: E402  (not a package import: these run by path)
LEDGER = REPO / "rust/parity/coverage-census-2026-12-05/ledger-rows.md"
if "--ledger" in sys.argv:  # author-only: point the comparison at another copy, used to prove rc 1 is reachable
    LEDGER = Path(sys.argv[sys.argv.index("--ledger") + 1])
SRC = REPO / "rust" / "crates" / "front-app" / "src"
REF_REGISTRY = HERE / "ref-hotkey-registry-2026-12-06.json"
# The batch tally only counts `| (KS|CC|MO|...)-<digits>[a-z]? | STATE |`, and ids must be STABLE across
# batches or a diff shows every row as added+removed. Combos are therefore mapped once and the map is
# tracked here; a new combo takes the next number, an old one keeps its own.
ID_MAP = HERE / "hotkey-row-ids.json"
TEST_MOD = re.compile(r"^\s*mod tests\s*\{", re.M)
PARSE = re.compile(r'HotkeySpec::parse\(\s*"([^"]+)"')
RAW = re.compile(r'add_event_listener_with_callback\(\s*"keydown"')
DOC = re.compile(r'\(\s*"([^"]{2,40})",\s*"([^"]{1,12})"\s*\)')

# `meta+k` and `Meta+k` and `Ctrl+k` are the same binding; the reference registry uses its own casing.
MOD_ORDER = ["ctrl", "meta", "shift", "alt"]


def norm(combo):
    c = combo.strip().replace("⌘", "meta+").replace("⇧", "shift+")
    parts = re.split(r"[+]", c.lower())
    mods = [p for p in parts if p in MOD_ORDER]
    key = "+".join(p for p in parts if p not in MOD_ORDER)
    if not key:
        return None
    return "+".join([m for m in MOD_ORDER if m in mods] + [key])


def expand(spec):
    """`"ArrowDown, j"` registers two combos for one action."""
    return {n for n in (norm(p) for p in spec.split(",")) if n}


def port_sources():
    bound, raw, doc = {}, {}, {}
    for f in sorted(SRC.rglob("*.rs")):
        text = f.read_text(encoding="utf8", errors="replace")
        body = text[: TEST_MOD.search(text).start()] if TEST_MOD.search(text) else text
        for m in PARSE.finditer(body):
            for c in expand(m.group(1)):
                bound.setdefault(c, []).append(f"{f.relative_to(REPO)}:{text[:m.start()].count(chr(10)) + 1}")
        for m in RAW.finditer(body):
            ln = text[: m.start()].count(chr(10)) + 1
            raw.setdefault(f.stem, []).append(f"{f.relative_to(REPO)}:{ln}")
        grp = re.search(r"SHORTCUT_GROUPS[^{]*\{(.*?)\n\];", text, re.S)
        if grp:
            for m in DOC.finditer(grp.group(1)):
                for c in expand(m.group(2)):
                    doc.setdefault(c, []).append(m.group(1))
    return bound, raw, doc


def main():
    out_json = None
    if "--json" in sys.argv:
        out_json = sys.argv[sys.argv.index("--json") + 1]
    check = "--check" in sys.argv
    ref = json.load(open(REF_REGISTRY, encoding="utf8"))
    ref_combos = {norm(c) for c in ref["uniqueCombos"]} - {None}
    bound, raw, doc = port_sources()
    ids = json.load(open(ID_MAP, encoding="utf8")) if ID_MAP.exists() else {}
    # KS-1a..KS-1l are the census findings already in the ledger, so scoring starts at KS-2.
    next_id = max([1] + [int(v) for v in ids.values()]) + 1
    new_combos = [c for c in sorted(ref_combos | set(bound)) if c not in ids]
    for c in new_combos:
        ids[c] = next_id
        next_id += 1
    rows, missing = [], []
    for combo in sorted(ref_combos | set(bound)):
        where = bound.get(combo, [])
        documented = doc.get(combo)
        if combo in ref_combos and where:
            state = "CLOSED" if documented else "OPEN-DOC"
            note = ("bound and documented" if documented
                    else "bound in code but the help modal does not list it")
        elif combo in ref_combos:
            state, note, missing = "OPEN", "reference registers it, the port binds nothing", True
        else:
            state, note = "OPEN-PORT", "port binds it, the reference registry has no such combo"
        rows.append({
            "id": f"KS-{ids[combo]}", "combo": combo, "state": state,
            "note": note, "port_bind": ", ".join(where[:3]) or "(none)",
            "documented_label": ", ".join(documented or []) or "(not listed)",
            "raw_keydown_sites": ", ".join(s for k in raw for s in raw[k]) if not where else "(n/a)",
        })
    for r in rows:
        print(f"| {r['id']} | {r['state']} | {r['note']} | reference combo `{r['combo']}` | "
              f"port bind {r['port_bind']} | help modal: {r['documented_label']} |")
    ref_only = [r for r in rows if r["state"] == "OPEN"]
    print(f"KS_TALLY combos={len(rows)} CLOSED={sum(1 for r in rows if r['state'] == 'CLOSED')} "
          f"OPEN={len(ref_only)} OPEN-DOC={sum(1 for r in rows if r['state'] == 'OPEN-DOC')} "
          f"OPEN-PORT={sum(1 for r in rows if r['state'] == 'OPEN-PORT')} "
          f"raw_listener_files={len(raw)} ref_registry_combos={len(ref_combos)}")
    print(f"KS_IDS map={'would_create' if new_combos and check else 'created'} new={len(new_combos)} "
          f"path={ID_MAP.relative_to(REPO)}")
    if new_combos and not check:
        json.dump(ids, open(ID_MAP, "w", encoding="utf8"), indent=2, sort_keys=True)
    if out_json:
        json.dump({"reference": str(REF_REGISTRY.relative_to(REPO)), "rows": rows},
                  open(out_json, "w", encoding="utf8"), indent=2)
    # A lost binding is a regression, not an observation: fail only when a row the published
    # ledger scored CLOSED is open now. `--check` never enters this decision.
    return contract.exit_code(rows, "KS", LEDGER, sys.stderr,
                              owned={f"KS-{v}" for v in ids.values()})


sys.exit(main())
