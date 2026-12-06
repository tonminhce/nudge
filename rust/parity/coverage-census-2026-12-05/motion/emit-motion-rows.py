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

Two capture pairs are on disk, and a surface is scored once: the first pair that has it on BOTH sides owns its
rows, and a later pair contributes only surfaces no earlier pair could decide (keys carry the pair prefix, so
ids stay stable) plus the cross-pair `stability:<surface>` leg. Measured reason for the dedupe: scoring every
surface of every pair made the tier read `rows=25` with 11 of the 12 tooltip rows repeating a base row, i.e. the
open count grew without one new fact. The stability leg is where the second pair still speaks - it compares the
per-surface verdict profiles across pairs, and `welcome` disagrees (CLOSED on the base capture, OPEN on the
tooltip capture), which is exactly the reading a single capture cannot retire.

States:
  CLOSED      every compared prop equal on every shared label, and the surface fingerprint is distinct
  OPEN        a prop value differs  |  the animated-element sets differ beyond the known label noise
  OPEN-TAG    the animated node is a different element kind, same component on both sides
  OPEN-VIS    the labels match but the components do not, and one side's node is not visible - the pair
              cannot decide the kind, which is a capture gap rather than a divergence or a pass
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
# The second tracked pair: the tooltip scenario, captured the same day by the same differ into its own dir. It was
# unscored - `MO_TALLY rows=13` came from one pair only - so the tier's row set said nothing about the surface whose
# capture the diff table calls out for intra-side fingerprint repeats.
TOOLTIP_CAPS = REPO / "rust" / "parity" / "frontui" / "motion-2026-12-05-tooltip"
T_REF_JSON = TOOLTIP_CAPS / "tooltip-ref-2026-12-05.json"
T_PORT_JSON = TOOLTIP_CAPS / "tooltip-port-2026-12-05.json"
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


def fps(side):
    # Intra-side fingerprint repeats: the existing differ refuses a PASS on a surface whose capture is
    # byte-identical to another surface's on the SAME side, because the scenario never actually changed
    # what was measured. Same rule applied here - a zero-difference row on a repeated fingerprint is a
    # measurement ceiling, not parity.
    out = {}
    for s_name, s in side["surfaces"].items():
        out.setdefault(fingerprint(s.get("rows")), []).append(s_name)
    return out


def pair_surface_names(ref, port):
    """Names this pair can decide, i.e. that BOTH captures produced."""
    return set(ref["surfaces"]) & set(port["surfaces"])


def kind_scan(pairs):
    """Independent recount of the element-kind claim, read straight from the capture nodes.

    `score_pair` mints the rows, so a number computed inside it could not contradict that function's own
    guard. This walks the raw nodes again and sorts every element-kind mismatch into three buckets: labels
    visible on BOTH sides with disjoint selector classes (the divergence an `OPEN-TAG` row asserts), labels
    where the port node is hidden and the reference node visible (the pairing decides nothing), and anything
    else (mixed visibility or a shared class) so the two functions cannot disagree silently.
    """
    readings, flips, undecided, other = 0, 0, 0, 0
    for prefix, ref, port in pairs:
        for name in sorted(pair_surface_names(ref, port)):
            rl = by_label(ref["surfaces"][name].get("rows"))
            pl = by_label(port["surfaces"][name].get("rows"))
            readings += 1
            for lb in set(rl) & set(pl) - set(COLLISION_LABELS):
                rt = {str(x.get("desc", "").split("#")[0]) for x in rl[lb]}
                pt = {str(x.get("desc", "").split("#")[0]) for x in pl[lb]}
                if rt == pt:
                    continue
                rv = {bool(x.get("visible")) for x in rl[lb]}
                pv = {bool(x.get("visible")) for x in pl[lb]}
                rc = {str(x.get("selectorClass") or "") for x in rl[lb]}
                pc = {str(x.get("selectorClass") or "") for x in pl[lb]}
                if rv == pv == {True} and not (rc & pc):
                    flips += 1          # the claim an `OPEN-TAG` row is supposed to carry
                elif pv == {False} and rv == {True} and not (rc & pc):
                    undecided += 1      # one node is closed: the pairing decides nothing
                else:
                    other += 1          # neither rule: visible-but-sharing-a-class, or mixed visibility
    return readings, flips, undecided, other


def profiles(rows, prefix):
    """Per-surface verdict fingerprint for one pair: (class, state, leading count).

    The count belongs in the fingerprint: two captures can agree that a surface has an element-kind
    divergence while the number of affected nodes moved, and a stability leg that ignored that would
    call a changed measurement identical.
    """
    out = {}
    for r in rows:
        if not r["key"].startswith(prefix) or "|" not in r["key"]:
            continue
        name, cls = r["key"][len(prefix):].rsplit("|", 1)
        lead = re.match(r"^(\d+)", r["note"])
        out.setdefault(name, []).append((cls, r["state"], lead.group(1) if lead else ""))
    return {k: sorted(v) for k, v in out.items()}


def score_pair(ref, port, prefix, ref_json, port_json, skip=(), other_decides=()):
    """Every row for one capture pair. `prefix` keeps a second pair's keys off the first pair's ids.

    Fingerprints are computed per pair on purpose: the tooltip capture's reference side repeats the
    `/objects/people` fingerprint (its own tracked table says so), and scoring that against the base pair
    would demote base-pair CLOSED rows because of evidence from a different scenario.

    `skip` holds surfaces an earlier pair already owns. Without it the second capture re-emits every
    divergence of the first - measured: `rows=25` with 11 of the 12 tooltip rows restating a base row, so
    the tier's open count grew without one new fact. A surface is scored once, from the first pair that can
    decide it; the later pair still speaks, through the cross-pair stability leg in `main`.
    """
    surfaces = sorted(set(ref["surfaces"]) | set(port["surfaces"]))
    ref_rep, port_rep = fps(ref), fps(port)
    rows = []
    for name in surfaces:
        if name in skip:
            continue
        r_s, p_s = ref["surfaces"].get(name), port["surfaces"].get(name)
        if r_s is None or p_s is None:
            side = "reference" if p_s is None else "port"
            cross = "" if name not in other_decides else (
                f" - the other tracked pair does produce it on both sides, so the rows keyed "
                f"under that pair decide this surface, not this CEILING")
            rows.append({"key": f"{prefix}{name}|surface", "state": "CEILING",
                         "note": f"only the {side} capture produced this surface - the pair cannot decide" + cross,
                         "reference": "present" if r_s else "—", "port": "present" if p_s else "—",
                         "anchor": f"unmeasured (ref mode={ref.get('mode')}, port mode={port.get('mode')})"})
            continue
        rl, pl = by_label(r_s.get("rows")), by_label(p_s.get("rows"))
        shared = sorted(set(rl) & set(pl) - set(COLLISION_LABELS))
        diffs, counts, tags, hidden = [], [], [], []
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
                # A label match is not a component match. Measured on `/objects/people`: all seven of this
                # pair's `OPEN-TAG` claims compared a visible reference `div.s5e6ds0` (the record-table cell)
                # with a port `button.t-menu-item[role=menuitem]` whose `visible` is false - two different
                # components that share an accessible name because the field picker lists the field names.
                # Claiming "the animated node changed element kind" from that compares the port's hidden menu
                # against the reference's table cell, and it made five rows of this tier read as one
                # divergence class that no capture shows. So a kind claim needs the same component: same
                # selector class on at least one node, or both sides visible. Otherwise the label is recorded
                # as undecided-by-this-pair, which is a fact about the capture, not a pass.
                rc = {str(x.get("selectorClass") or "") for x in rl[lb]}
                pc = {str(x.get("selectorClass") or "") for x in pl[lb]}
                port_hidden = {bool(x.get("visible")) for x in pl[lb]} == {False}
                ref_visible = {bool(x.get("visible")) for x in rl[lb]} == {True}
                if port_hidden and ref_visible and not (rc & pc):
                    hidden.append(f"{lb}: ref {'/'.join(sorted(rc)) or '?'} visible vs port "
                                  f"{'/'.join(sorted(pc)) or '?'} not visible")
                else:
                    tags.append(f"{lb}: ref {'/'.join(sorted(rtags))} vs port {'/'.join(sorted(ptags))}")
        # The animated-element SET is a real divergence class: the reference pairs fewer animated nodes
        # than the port renders, so an element the reference animates can be missing outright.
        ref_only = sorted(set(rl) - set(pl))
        port_only = sorted(set(pl) - set(rl))
        base = {"reference": f"{len(rl)} labels ({len(r_s.get('rows') or [])} nodes)",
                "port": f"{len(pl)} labels ({len(p_s.get('rows') or [])} nodes)",
                "anchor": f"{ref_json.relative_to(REPO)} + {port_json.relative_to(REPO)}"}
        if diffs:
            rows.append(dict(key=f"{prefix}{name}|props", state="OPEN",
                             note=f"{len(diffs)} prop value(s) differ across {len(shared)} shared labels: "
                                  + "; ".join(diffs[:3]) + (" ..." if len(diffs) > 3 else ""), **base))
        if tags:
            rows.append(dict(key=f"{prefix}{name}|tag", state="OPEN-TAG",
                             note=f"{len(tags)} animated node(s) change element kind: "
                                  + "; ".join(tags[:2]) + (" ..." if len(tags) > 2 else ""), **base))
        if hidden:
            # Reuse the `|tag` id when this surface's whole kind claim was the false one: re-keying would
            # retire five ledger rows and mint five new ones for the same surface, so the fold would read as
            # five closures plus five additions instead of one state correction.
            hkey = f"{prefix}{name}|tag" if not tags else f"{prefix}{name}|hidden-label"
            rows.append(dict(key=hkey, state="OPEN-VIS",
                             note=f"{len(hidden)} label(s) differ only because the two sides matched "
                                  "DIFFERENT components on an accessible name, so this pair cannot decide "
                                  "their element kind: " + "; ".join(hidden[:2])
                                  + (" ..." if len(hidden) > 2 else "")
                                  + " - the port's node is `visible: false` (a closed field picker) and the "
                                    "reference's is the visible record-table cell. This is not a pass: the "
                                    "animated-node sets of the two surfaces really do differ, and a capture "
                                    "that reaches the port's open menu would compare like with like",
                             **base))
        if counts:
            rows.append(dict(key=f"{prefix}{name}|count", state="OPEN-COUNT",
                             note=f"values equal, multiplicities differ on {len(counts)} label/prop pair(s): "
                                  + counts[0], **base))
        if ref_only:
            rows.append(dict(key=f"{prefix}{name}|ref-only", state="OPEN",
                             note=f"{len(ref_only)} animated label(s) the reference has and the port does not: "
                                  + ", ".join(ref_only[:4]) + (" ..." if len(ref_only) > 4 else ""), **base))
        if not (diffs or tags or counts or ref_only):
            r_rep = [s for s in ref_rep.get(fingerprint(r_s.get("rows")), []) if s != name]
            p_rep = [s for s in port_rep.get(fingerprint(p_s.get("rows")), []) if s != name]
            if r_rep or p_rep:
                rows.append(dict(key=f"{prefix}{name}|repeat", state="CEILING",
                                 note=f"{len(shared)} shared labels x {len(PROPS) + len(TOKENS)} props equal, "
                                      f"BUT the capture repeats another surface on its own side "
                                      f"(ref: {r_rep or 'none'}, port: {p_rep or 'none'}) - the scenario "
                                      f"did not change what was measured, so a PASS here is not evidence",
                                 **base))
            else:
                rows.append(dict(key=f"{prefix}{name}|all", state="CLOSED",
                                 note=f"{len(shared)} shared labels x {len(PROPS) + len(TOKENS)} props equal "
                                      f"and no animated-label loss; fingerprints unique within each side",
                                 **base))
    return rows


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
        return f"MO-{ids[key]}"

    pairs = []
    meta = {}
    for prefix, rj, pj in (("", REF_JSON, PORT_JSON), ("tooltip:", T_REF_JSON, T_PORT_JSON)):
        if not rj.exists() or not pj.exists():
            print(f"MO_PAIR_ABSENT pair={prefix.rstrip(':') or 'base'} ref={rj.exists()} "
                  f"port={pj.exists()} - the tier scores only the pairs that are on disk")
            continue
        ref, port = json.load(open(rj, encoding="utf8")), json.load(open(pj, encoding="utf8"))
        pairs.append((prefix, ref, port))
        meta[prefix] = (rj, pj)
    if not pairs:
        print("MO_LEG_BROKEN=1 - no tracked capture pair is readable, so there is no evidence to score")
        return 2
    # Printed before any row so a leg that dies mid-scoring still shows what the captures contain.
    readings, flips, undecided, other = kind_scan(pairs)
    print(f"MO_KINDSCAN readings={readings} both_visible_kind_flips={flips} "
          f"hidden_port_labels={undecided} other_mismatch={other}")
    decidable = {p: pair_surface_names(r, q) for p, r, q in pairs}
    rows = []
    full = {}
    profs = {}
    owned = set()
    for prefix, ref, port in pairs:
        others = set().union(*[v for k, v in decidable.items() if k != prefix]) if len(pairs) > 1 else set()
        # Two passes per pair on purpose: the skipped pass owns the emitted rows, the unskipped pass only
        # yields this pair's verdict profile. Without the second pass a surface the first pair decided has no
        # reading from the later pair, and the stability leg below - its whole reason for existing - could
        # never see the `welcome` disagreement it reports.
        full[prefix] = profiles(score_pair(ref, port, prefix, meta[prefix][0], meta[prefix][1]), prefix)
        pair_rows = score_pair(ref, port, prefix, meta[prefix][0], meta[prefix][1],
                               skip=owned, other_decides=others)
        profs[prefix] = profiles(pair_rows, prefix)
        print(f"MO_PAIR pair={prefix.rstrip(':') or 'base'} ref_surfaces={len(ref['surfaces'])} "
              f"port_surfaces={len(port['surfaces'])} decidable={len(decidable[prefix])} "
              f"restatements_skipped={len(owned & decidable[prefix])} rows={len(pair_rows)}")
        rows.extend(pair_rows)
        owned |= {n for n, fp in profs[prefix].items() if all(cls != "surface" for cls, _, _ in fp)}
    ref, port = pairs[0][1], pairs[0][2]
    # Cross-pair stability: a surface measured by two independent captures must produce the same verdict
    # profile, and it does not always. Measured here: `welcome` is CLOSED on the base capture pair and OPEN
    # on the tooltip pair (two reference-only animated labels), so the tier's CLOSED for that surface rests
    # on one reading. Naming the disagreement is the only way a later re-capture can retire it.
    seen = {}
    for prefix, prof in full.items():
        for name, fp in prof.items():
            if name in decidable[prefix]:  # a pair that cannot decide a surface carries no reading of it
                seen.setdefault(name, []).append((prefix, fp))
    repeated = {n: h for n, h in seen.items() if len(h) > 1}
    unstable = {n: h for n, h in repeated.items() if any(fp != h[0][1] for _, fp in h[1:])}
    for name in sorted(unstable):
        hits = unstable[name]
        reading = " vs ".join(f"{p.rstrip(':') or 'base'} ["
                              + ",".join(f"{c}:{s}x{k}" for c, s, k in fp) + "]" for p, fp in hits)
        rows.append({"key": f"stability:{name}", "state": "OPEN",
                     "note": f"{len(hits)} captures of this surface disagree: {reading} - one of the two "
                             f"readings is capture noise, so neither retires the divergence on its own",
                     "reference": f"{len(hits)} captures ({', '.join(p.rstrip(':') or 'base' for p, _ in hits)})",
                     "port": "verdict profiles differ",
                     "anchor": " vs ".join(f"{meta[p][0].relative_to(REPO)}" for p, _ in hits)})
    stable = sorted(set(repeated) - set(unstable))
    if stable:
        rows.append({"key": "stability:agree", "state": "CLOSED",
                     "note": f"{len(stable)} surface(s) scored by both capture pairs carry identical verdict "
                             f"profiles ({', '.join(stable)}) - the divergence or parity reading is reproducible",
                     "reference": "2 captures agree", "port": "2 captures agree",
                     "anchor": f"{REF_JSON.relative_to(REPO)} + {T_REF_JSON.relative_to(REPO)}"})
    # Cosmetic class, stated once for the whole tier so a reviewer cannot mistake it for a divergence.
    rows.append({"key": "token-format", "state": "CEILING",
                 "note": "token literals differ in format only (`.15` vs `0.15`) - same seconds, different "
                         "source; the differ calls these cosmetic and they are not scored as parity",
                 "reference": ".15 / .3 / .075", "port": "0.15 / 0.3 / 0.075",
                 "anchor": "crates/front-app/assets/drawer-tabs.css:213"})

    def cell(text):
        return str(text).replace("|", "/")

    for r in rows:
        r["id"] = rid(r["key"])
        print(f'| {r["id"]} | {r["state"]} | {cell(r["note"])} | reference {cell(r["reference"])} | '
              f'port {cell(r["port"])} | {cell(r["anchor"])} |')
    opens = [r for r in rows if r["state"].startswith("OPEN")]
    shared_surfaces = len(set(ref["surfaces"]) & set(port["surfaces"]))
    print(f"MO_TALLY rows={len(rows)} CLOSED={sum(1 for r in rows if r['state'] == 'CLOSED')} "
          f"OPEN={sum(1 for r in rows if r['state'] == 'OPEN')} "
          f"OPEN-TAG={sum(1 for r in rows if r['state'] == 'OPEN-TAG')} "
          f"OPEN-VIS={sum(1 for r in rows if r['state'] == 'OPEN-VIS')} "
          f"OPEN-COUNT={sum(1 for r in rows if r['state'] == 'OPEN-COUNT')} "
          f"CEILING={sum(1 for r in rows if r['state'] == 'CEILING')} "
          f"pairs={len(pairs)} unstable={len(unstable)} "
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
                   "pairs": [{"name": p.rstrip(":") or "base",
                              "ref": str(meta[p][0].relative_to(REPO)),
                              "port": str(meta[p][1].relative_to(REPO)),
                              "ref_capturedAt": r.get("capturedAt"),
                              "port_capturedAt": q.get("capturedAt"),
                              "decidable_surfaces": len(decidable[p])} for p, r, q in pairs],
                   "unstable_surfaces": sorted(unstable),
                   "rows": rows}, open(out_json, "w", encoding="utf8"), indent=2)
    # Same contract as the KS/PR legs: rc 1 only for a row the ledger scored CLOSED that is
    # open now, so the leg is green until there is movement. `--check` never enters this.
    return contract.exit_code(rows, "MO", LEDGER, sys.stderr,
                              owned={f"MO-{v}" for v in ids.values()})


sys.exit(main())
