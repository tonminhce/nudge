#!/usr/bin/env python3
"""Aligns two chord-behavior captures and prints a per-chord verdict from the measured DOM deltas.

A chord is only proven by the same run showing (a) the keydown reached the page, (b) it changed the page in
a countable way, and (c) the change is the same family of change on both sides. So this compares delta KEY
SETS, not the exit code of the capture and not a key-name inventory. "The handler called preventDefault" is
deliberately NOT acting: an app that swallows a key without changing the page is recorded as inert
(QUIET-CONSUME-PORT), because the tier's question is what the user sees happen.

Usage: python3 score-chords.py PORT.json REF.json
"""
import json
import sys

FAMILY = {
    "focusedRow": "row-focus",
    "checkedRows": "selection",
    "pageChecked": "selection",
    "selectedLabel": "selection",
    "dialogRole": "overlay",
    "options": "overlay",
    "lists": "overlay",
    "asides": "panel",
    "panelText": "panel",
    "url": "route",
    "activeTag": "focus-owner",
    "activeCls": "focus-owner",
    "activeText": "focus-owner",
    "groups": "modal-content",
    "kbdCount": "modal-content",
    "headingTexts": "modal-content",
    "inputs": "field",
    "focusedIsInput": "field",
    "bodyLen": "text",
    "rows": "table-shape",
}


def fams(keys):
    return sorted({FAMILY.get(k, k) for k in keys})


def legs(doc):
    out = {}
    for leg in doc.get("legs", []):
        out.setdefault(leg["chord"], {})[leg["leg"]] = leg
    return out


def changed(leg):
    """True only when a counted DOM field moved: an app that swallows a key changes nothing."""
    return bool(leg) and bool(leg.get("deltaKeys"))


def broken(leg):
    """A leg with no post-chord snapshot cannot be compared, so it cannot be scored as anything."""
    return bool(leg) and leg.get("after") is None and not leg.get("verdict")


def dirty(leg):
    """The instrument records whether the page was at the captured baseline when the chord was pressed.

    A leg that started on leftover state (an un-closed panel from the previous chord) measures the chord
    on top of that state, so it is never a divergence verdict.
    """
    return bool(leg) and leg.get("cleanStart") is False


port_doc, ref_doc = (json.load(open(p, encoding="utf-8")) for p in sys.argv[1:3])


def pair_stamp(a, b):
    """Refuse to score a mixed pair: one side from a killed run reads as a divergence that never happened."""
    from datetime import datetime

    def parse(value):
        try:
            return datetime.fromisoformat(value.replace("Z", "+00:00"))
        except (AttributeError, ValueError):
            return None

    ta, tb = parse(a.get("capturedAt")), parse(b.get("capturedAt"))
    skew = abs((ta - tb).total_seconds()) if ta and tb else -1

    def recorded(doc):
        # A skipped leg is synthesised (no chord was pressed), so its absence of cleanStart is the
        # instrument's own shape - not evidence that this side ran an older capture.
        real = [leg for leg in doc.get("legs", []) if not leg.get("verdict")]
        return bool(real) and all("cleanStart" in leg for leg in real)

    instrumented = [recorded(a), recorded(b)]
    reasons = []
    if skew < 0:
        reasons.append("unparsable_capturedAt")
    elif skew > 1800:
        reasons.append(f"skew>{1800}s")
    if a.get("settleMs") != b.get("settleMs"):
        reasons.append("settle_differs")
    if instrumented[0] != instrumented[1]:
        reasons.append("instrument_revision_differs")
    print(f"PAIR port={a.get('capturedAt')} ref={b.get('capturedAt')} skew_s={skew:.0f} "
          f"settle={a.get('settleMs')}/{b.get('settleMs')} cleanStart={instrumented[0]}/{instrumented[1]} "
          f"PAIR_MISMATCH={int(bool(reasons))}{' ' + ','.join(reasons) if reasons else ''}")


pair_stamp(port_doc, ref_doc)
port, ref = legs(port_doc), legs(ref_doc)
screen = port_doc.get("screen") or ref_doc.get("screen")

print(f"SCREEN={screen} port_captured={port_doc.get('capturedAt')} ref_captured={ref_doc.get('capturedAt')}")
print(f"FIXTURE rows_port={port_doc.get('initial', {}).get('rows')} rows_ref={ref_doc.get('initial', {}).get('rows')}")
probe = ref_doc.get("tokenProbe") or {}
print(f"TOKEN_PROBE http={probe.get('http')} fields={probe.get('countable_fields')} errors={probe.get('errors')}")
print(f"WRITES port={len(port_doc.get('writes') or [])} ref={len(ref_doc.get('writes') or [])}")
if ref_doc.get("writes"):
    print("REF_WRITE_LINES " + " ;; ".join(ref_doc["writes"][:8]))
for side, doc in (("port", port_doc), ("ref", ref_doc)):
    dispatched = [leg for leg in doc.get("legs", []) if not leg.get("verdict")]
    seen = sum(1 for leg in dispatched if leg.get("reachedPage"))
    bubbled = sum(1 for leg in dispatched if leg.get("bubbled"))
    dirty_legs = sum(1 for leg in dispatched if leg.get("cleanStart") is False)
    no_after = sum(1 for leg in dispatched if leg.get("after") is None)
    print(f"PROBE side={side} legs={len(dispatched)} keydown_seen={seen} bubbled={bubbled} "
          f"dirty_start={dirty_legs} no_after={no_after} PROBE_BLIND={int(seen == 0)}")

def verdict_for(pl, rl):
    """One verdict per (chord, leg), from the measured change sets."""
    for leg in (pl, rl):
        if leg and leg.get("verdict"):
            return leg["verdict"]
    if pl is None:
        return "NO-PORT-LEG"
    if rl is None:
        return "NO-REF-LEG"
    if dirty(pl) or dirty(rl):
        return "DIRTY-BASELINE"
    if broken(pl) or broken(rl):
        return "BROKEN"
    pc, rc = changed(pl), changed(rl)
    if pc and rc:
        if fams(pl.get("deltaKeys", [])) == fams(rl.get("deltaKeys", [])):
            return "MATCH"
        if set(pl.get("deltaKeys", [])) & set(rl.get("deltaKeys", [])):
            return "MATCH-PARTIAL"
        return "WRONG-CHORD"
    if rc and not pc:
        if not pl.get("reachedPage"):
            return "NO-EVENT-PORT"
        return "QUIET-CONSUME-PORT" if pl.get("consumed") else "UNBOUND-PORT"
    if pc and not rc:
        return "REF-QUIET-CONSUME" if rl.get("consumed") else "PORT-ONLY"
    if pl.get("consumed") and rl.get("consumed"):
        return "SWALLOWED-BOTH"
    return "SILENT-BOTH"


def clean_flag(leg):
    return leg is not None and leg.get("cleanStart") is not False


order = sorted(set(port) | set(ref))
counts = {}
for chord_name in order:
    line = []
    for leg_kind in ("primed", "gridfocus", "raw"):
        pl = port.get(chord_name, {}).get(leg_kind)
        rl = ref.get(chord_name, {}).get(leg_kind)
        if not pl and not rl:
            continue
        verdict = verdict_for(pl, rl)
        counts[verdict] = counts.get(verdict, 0) + 1
        line.append(
            f"{verdict}|{leg_kind}"
            f"| ref(consumed={bool(rl and rl.get('consumed'))},bubbled={bool(rl and rl.get('bubbled'))},"
            f"seen={bool(rl and rl.get('reachedPage'))},clean={clean_flag(rl)},"
            f"d={','.join(fams(rl.get('deltaKeys', []))) or 'none'})"
            f"| port(consumed={bool(pl and pl.get('consumed'))},bubbled={bool(pl and pl.get('bubbled'))},"
            f"seen={bool(pl and pl.get('reachedPage'))},clean={clean_flag(pl)},"
            f"d={','.join(fams(pl.get('deltaKeys', []))) or 'none'})"
        )
    for entry in line:
        print(f"CHORD|{chord_name}|{entry}")

def richest_groups(doc):
    """The help-modal leg must read the dialog, not whichever snapshot happened to be last.

    `[role="group"]` also matches the app shell's nav, so the candidate with the most rendered rows wins and
    the snapshot it came from is named, so a reader can tell a dialog from a nav rail.
    """
    best = (0, "absent", None)
    for name, snap in [("initial", doc.get("initial") or {})] + [
        (f"{leg.get('chord')}/{leg.get('leg')}", leg.get("after") or leg.get("before") or {})
        for leg in doc.get("legs", [])
    ]:
        groups = snap.get("groups") or []
        weight = sum(len(g.get("rows") or []) for g in groups)
        if weight > best[0]:
            best = (weight, name, groups)
    return best


for side, doc in (("port", port_doc), ("ref", ref_doc)):
    weight, origin, modal = richest_groups(doc)
    if modal:
        rendered = " ;; ".join(
            f"{g['heading']}[{len(g['rows'])}]:" + " / ".join(
                f"{r['label']}={{{'|'.join(''.join(c['glyphs']) for c in r['chips'])}}}" for r in g["rows"]
            ) for g in modal
        )
        print(f"MODAL|{side}|from={origin}|groups={len(modal)}|rows={weight}|{rendered}")
    else:
        print(f"MODAL|{side}|absent")
print("TALLY " + " ".join(f"{k}={v}" for k, v in sorted(counts.items())))
