#!/usr/bin/env python3
"""MO-1 instrument: score the motion tier as ledger rows so a transition regression can go red.

Why this file exists: `rust/parity/frontui/motion-diff.py` already compares the two captures and writes a
`GENERATED motion-parity-diff` table with a per-surface `DIFF / PASS / NOT_MEASURED` verdict line, but
those cells are NOT in the state vocabulary the batch tally counts (`OPEN | OPEN-<UPPER> | CLOSED |
CEILING`) and no row carries a countable id, so a whole motion regression can never fail a gate. Confirm:
`grep -icE 'motion|anim' rust/tools/measure-batch-ledger.sh` -> 0, and the tracked block holds 32 lines
with 0 `OPEN` markers. This script re-emits the SAME evidence from the primary artifacts (the two JSON
captures, not the rendered table) as one `| MO-<n> | STATE | ... |` row per surface and per divergence
family, so the tier becomes countable and `--check` gives the batch a leg to run.

Inputs (tracked, read-only; the captures belong to the front-ui lane and are never rewritten here):
  rust/parity/frontui/motion-2026-12-05/frontui-motion-ref-2026-12-05.json
  rust/parity/frontui/motion-2026-12-05/frontui-motion-port-2026-12-05.json
  rust/parity/frontui/motion-2026-12-05/motion-parity-diff.md   (cross-check only)

Pairing rule, taken from the existing differ so both instruments agree: rows are paired by the LAST
`#`-segment of `desc` (its accessible label), because the reference hangs a transition on a `div` and the
port on the `button` inside it - a tag-qualified id would silently un-pair them and hide a real duration
difference. The tag difference is then its own row, never a lost pairing. `Probes` is excluded from
property rows: the same text names the record-detail panel on the reference and the drawer nav item on the
port, so it is reported as a collision, not a divergence.

States:
  CLOSED      every compared prop equal on every shared label, and the surface fingerprint is distinct
  OPEN        a prop value differs  |  the animated-element sets differ beyond the known label noise
  OPEN-TAG    the animated node is a different element kind
  OPEN-COUNT  the values match but the multiplicities do not (one port node answers where the reference
              has two) - equal bytes, different coverage, so it must not read as CLOSED
  CEILING     the pair cannot decide: the surface exists on only one side, or the label is ambiguous

Usage: python3 .../motion/emit-motion-rows.py [--json OUT] [--check] [--ledger PATH]
Exit (see ../parity_row_contract.py): 0 = no CLOSED -> OPEN movement against the published MO-* rows,
1 = such a regression, 2 = the ledger could not be read. `--check` only suppresses writing the id map and
never changes the verdict - when it did, a batch that forgot the flag got green from the same red rows.
"""
import json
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
CAPS = REPO / "rust" / "parity" / "frontui" / "motion-2026-12-05"
REF_JSON = CAPS / "frontui-motion-ref-2026-12-05.json"
PORT_JSON = CAPS / "frontui-motion-port-2026-12-05.json"
DIFF_MD = CAPS / "motion-parity-diff.md"
ID_MAP = HERE / "motion-row-ids.json"

PROPS = ("transitionProperty", "transitionDuration", "transitionTimingFunction", "transitionDelay",
         "animationName", "animationDuration", "animationTimingFunction", "animationIterationCount")
TOKENS = ("tokenFast", "tokenNormal", "tokenInstant")
COLLISION_LABELS = ("Probes",)
# The literal formats differ by build tooling (`.15` vs `0.15`), which is cosmetic, not a divergence.
NUM = re.compile(r"^[-+]?\d*\.?\d+")


def label(desc):
    parts = (desc or "").split("#")
    return parts[-1].strip() or (parts[0].strip() or "?")


def same(a, b):
    """Compare numerically where both sides start with a number, else as trimmed strings."""
    na, nb = NUM.match(str(a or "").strip()), NUM.match(str(b or "").strip())
    if na and nb:
        try:
            return float(na.group()) == float(nb.group())
        except ValueError:
            pass
    return str(a or "").strip() == str(b or "").strip()


def by_label(rows):
    out = {}
    for r in rows or []:
        out.setdefault(label(r.get("desc")), []).append(r)
    return out


def fingerprint(rows):
    parts = []
    for name in sorted(by_label(rows)):
        for r in by_label(rows)[name]:
            parts.append("|".join(f"{k}={r.get(k)}" for k in PROPS + TOKENS))
    return hash(tuple(parts))


def main():
    out_json = sys.argv[sys.argv.index("--json") + 1] if "--json" in sys.argv else None
    check = "--check" in sys.argv
    ref = json.load(open(REF_JSON, encoding="utf8"))
    port = json.load(open(PORT_JSON, encoding="utf8"))
    surfaces = sorted(set(ref["surfaces"]) | set(port["surfaces"]))
    ids = json.load(open(ID_MAP, encoding="utf8")) if ID_MAP.exists() else {}
    prior_ids = set(ids)
    nxt = max([1] + [int(v) for v in ids.values()]) + 1

    def rid(key):
        nonlocal nxt
        if key not in ids:
            ids[key] = nxt
            nxt += 1
        return f"MO-{ids[key]}"

    # Intra-side fingerprint repeats: the existing differ refuses a PASS on a surface whose capture is
    # byte-identical to another surface's on the SAME side, because the scenario never actually changed
    # what was measured. Same rule applied here - a zero-difference row on a repeated fingerprint is a
    # measurement ceiling, not parity.
    def fps(side):
        out = {}
        for s_name, s in side["surfaces"].items():
            out.setdefault(fingerprint(s.get("rows")), []).append(s_name)
        return out

    ref_rep, port_rep = fps(ref), fps(port)
    rows = []
    for name in surfaces:
        r_s, p_s = ref["surfaces"].get(name), port["surfaces"].get(name)
        if r_s is None or p_s is None:
            side = "reference" if p_s is None else "port"
            rows.append({"key": f"{name}|surface", "state": "CEILING",
                         "note": f"only the {side} capture produced this surface - the pair cannot decide",
                         "reference": "present" if r_s else "—", "port": "present" if p_s else "—",
                         "anchor": f"unmeasured (ref mode={ref.get('mode')}, port mode={port.get('mode')})"})
            continue
        rl, pl = by_label(r_s.get("rows")), by_label(p_s.get("rows"))
        shared = sorted(set(rl) & set(pl) - set(COLLISION_LABELS))
        diffs, counts, tags = [], [], []
        for lb in shared:
            for prop in PROPS + TOKENS:
                rv = sorted({str(x.get(prop)) for x in rl[lb] if x.get(prop) is not None})
                pv = sorted({str(x.get(prop)) for x in pl[lb] if x.get(prop) is not None})
                if not rv or not pv:
                    continue
                if not all(same(a, b) for a in rv for b in pv):
                    diffs.append(f"{lb}.{prop}: ref {rv} vs port {pv}")
                elif len(rl[lb]) != len(pl[lb]):
                    counts.append(f"{lb}.{prop}: ref x{len(rl[lb])} vs port x{len(pl[lb])}")
            rtags = {str(x.get("desc", "").split("#")[0]) for x in rl[lb]}
            ptags = {str(x.get("desc", "").split("#")[0]) for x in pl[lb]}
            if rtags != ptags:
                tags.append(f"{lb}: ref {'/'.join(sorted(rtags))} vs port {'/'.join(sorted(ptags))}")
        # The animated-element SET is a real divergence class: the reference pairs fewer animated nodes
        # than the port renders, so an element the reference animates can be missing outright.
        ref_only = sorted(set(rl) - set(pl))
        port_only = sorted(set(pl) - set(rl))
        base = {"reference": f"{len(rl)} labels ({len(r_s.get('rows') or [])} nodes)",
                "port": f"{len(pl)} labels ({len(p_s.get('rows') or [])} nodes)",
                "anchor": f"{REF_JSON.relative_to(REPO)} + {PORT_JSON.relative_to(REPO)}"}
        if diffs:
            rows.append(dict(key=f"{name}|props", state="OPEN",
                             note=f"{len(diffs)} prop value(s) differ across {len(shared)} shared labels: "
                                  + "; ".join(diffs[:3]) + (" ..." if len(diffs) > 3 else ""), **base))
        if tags:
            rows.append(dict(key=f"{name}|tag", state="OPEN-TAG",
                             note=f"{len(tags)} animated node(s) change element kind: "
                                  + "; ".join(tags[:2]) + (" ..." if len(tags) > 2 else ""), **base))
        if counts:
            rows.append(dict(key=f"{name}|count", state="OPEN-COUNT",
                             note=f"values equal, multiplicities differ on {len(counts)} label/prop pair(s): "
                                  + counts[0], **base))
        if ref_only:
            rows.append(dict(key=f"{name}|ref-only", state="OPEN",
                             note=f"{len(ref_only)} animated label(s) the reference has and the port does not: "
                                  + ", ".join(ref_only[:4]) + (" ..." if len(ref_only) > 4 else ""), **base))
        if not (diffs or tags or counts or ref_only):
            r_rep = [s for s in ref_rep.get(fingerprint(r_s.get("rows")), []) if s != name]
            p_rep = [s for s in port_rep.get(fingerprint(p_s.get("rows")), []) if s != name]
            if r_rep or p_rep:
                rows.append(dict(key=f"{name}|repeat", state="CEILING",
                                 note=f"{len(shared)} shared labels x {len(PROPS) + len(TOKENS)} props equal, "
                                      f"BUT the capture repeats another surface on its own side "
                                      f"(ref: {r_rep or 'none'}, port: {p_rep or 'none'}) - the scenario "
                                      f"did not change what was measured, so a PASS here is not evidence",
                                 **base))
            else:
                rows.append(dict(key=f"{name}|all", state="CLOSED",
                                 note=f"{len(shared)} shared labels x {len(PROPS) + len(TOKENS)} props equal "
                                      f"and no animated-label loss; fingerprints unique within each side",
                                 **base))
    # Cosmetic class, stated once for the whole tier so a reviewer cannot mistake it for a divergence.
    rows.append({"key": "token-format", "state": "CEILING",
                 "note": "token literals differ in format only (`.15` vs `0.15`) - same seconds, different "
                         "source; the differ calls these cosmetic and they are not scored as parity",
                 "reference": ".15 / .3 / .075", "port": "0.15 / 0.3 / 0.075",
                 "anchor": "crates/front-app/assets/drawer-tabs.css:213"})

    for r in rows:
        r["id"] = rid(r["key"])
        print(f"| {r['id']} | {r['state']} | {r['note']} | reference {r['reference']} | port {r['port']} | "
              f"{r['anchor']} |")
    opens = [r for r in rows if r["state"].startswith("OPEN")]
    shared_surfaces = len(set(ref["surfaces"]) & set(port["surfaces"]))
    print(f"MO_TALLY rows={len(rows)} CLOSED={sum(1 for r in rows if r['state'] == 'CLOSED')} "
          f"OPEN={sum(1 for r in rows if r['state'] == 'OPEN')} "
          f"OPEN-TAG={sum(1 for r in rows if r['state'] == 'OPEN-TAG')} "
          f"OPEN-COUNT={sum(1 for r in rows if r['state'] == 'OPEN-COUNT')} "
          f"CEILING={sum(1 for r in rows if r['state'] == 'CEILING')} "
          f"surfaces_ref={len(ref['surfaces'])} surfaces_port={len(port['surfaces'])} "
          f"shared={shared_surfaces}")
    # Cross-check against the tracked table so a re-capture that changes the evidence shows up here too.
    if DIFF_MD.exists():
        m = re.search(r"reference_surfaces=(\d+) port_surfaces=(\d+) shared=(\d+)",
                      DIFF_MD.read_text(encoding="utf8"))
        agree = bool(m) and (int(m.group(1)), int(m.group(2)), int(m.group(3))) == (
            len(ref["surfaces"]), len(port["surfaces"]), len(set(ref["surfaces"]) & set(port["surfaces"])))
        print(f"MO_XCHECK tracked_table={'AGREES' if agree else 'DISAGRES'} "
              f"tracked={(m.groups() if m else 'no CAPTURE_TOTALS line')}")
    new_keys = sorted(set(ids) - prior_ids)
    if new_keys and not check:
        json.dump(ids, open(ID_MAP, "w", encoding="utf8"), indent=2, sort_keys=True)
    print(f"MO_IDS new={len(new_keys)} persisted={bool(new_keys) and not check} "
          f"path={ID_MAP.relative_to(REPO)}")
    if out_json:
        json.dump({"ref_capture": str(REF_JSON.relative_to(REPO)),
                   "port_capture": str(PORT_JSON.relative_to(REPO)),
                   "ref_capturedAt": ref.get("capturedAt"), "port_capturedAt": port.get("capturedAt"),
                   "rows": rows}, open(out_json, "w", encoding="utf8"), indent=2)
    # Same contract as the KS/PR legs: rc 1 only for a row the ledger scored CLOSED that is
    # open now, so the leg is green until there is movement. `--check` never enters this.
    return contract.exit_code(rows, "MO", LEDGER, sys.stderr,
                              owned={f"MO-{v}" for v in ids.values()})


sys.exit(main())
