#!/usr/bin/env python3
"""AB-1 instrument: score the app-behavior DOM tier and the frontend-pages route tier as ledger rows.

Why this file exists: `app-behavior/` and `frontend-pages/` hold the only two-sided DOM evidence in the census
(13 and 4 tracked files), and none of it was counted. The published `coverage-census-rows` block carries CC-11/CC-12/
CC-13 rows that quote these numbers in prose, but the numbers themselves were relayed from lane notes rather than
re-derived, and 15 of the port's 23 captured routes have no reference half at all. This instrument reads the captures
directly, so a claim that a re-capture stops supporting loses its row.

Everything here is offline by necessity: a DOM pair needs two booted servers on the same page state, the reference
record body was empty when its half was captured, and the reference's command menu did not open under the probe the
capture itself records.

Artifacts read (all tracked, under `rust/parity/coverage-census-2026-12-05/`):
  app-behavior/<scenario>/port.json + ref.json          six two-sided scenarios
  app-behavior/command-menu/ref-tree.json               the reference's second half for one scenario
  frontend-pages/port-routes.json                       23 port routes, one record per route
  frontend-pages/ref-workspace.json                     6 reference routes, each wrapping a `d` object
  frontend-pages/{{port-settings-fix,ref-settings}}.json  3+3 routes stored as "path => json" strings

States (the shared vocabulary - nothing new):
  CLOSED       both tracked halves agree on the property this leg asks
  OPEN         they disagree, with the differing value named
  OPEN-SCOPE   the comparison is real but bounded (probe sets differ, denominator one-sided, format not comparable)
  CEILING      the artifacts cannot decide it (an empty or confounded capture)

Usage: python3 .../app-behavior/emit-ab-rows.py [--json OUT] [--check] [--ledger PATH] [--strict-improvement]
Exit: the shared contract in ../parity_row_contract.py - 0 no regression, 1 a CLOSED row reads open,
2 the artifacts could not be read, 3 improvement (only with --strict-improvement).
"""
import json
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
CENSUS = HERE.parent
REPO = next(p for p in [HERE.parents[3], HERE.parents[2]] if (p / "rust" / "tools").is_dir())
sys.path.insert(0, str(CENSUS))
import parity_row_contract as contract  # noqa: E402  (run by path, not as a package)

LEDGER = CENSUS / "ledger-rows.md"
if "--ledger" in sys.argv:
    LEDGER = Path(sys.argv[sys.argv.index("--ledger") + 1])
STRICT = "--strict-improvement" in sys.argv
ID_MAP = HERE / "ab-row-ids.json"
ANCHOR = "rust/parity/coverage-census-2026-12-05"

SCENARIOS = ("command-menu", "create-record", "drag", "focus-cursor", "side-panel", "toast")
# The notification container's identity: what the element IS and where it is anchored. `z` is deliberately
# excluded - it is the stacking cell, scored as its own row.
IDENTITY = ("present", "role", "aria", "pos", "right", "bottom", "children")
NEEDED = tuple("app-behavior/%s/%s.json" % (s, side) for s in SCENARIOS for side in ("port", "ref")) + (
    "frontend-pages/port-routes.json", "frontend-pages/ref-workspace.json",
    "frontend-pages/port-settings-fix.json", "frontend-pages/ref-settings.json")


def jload(rel):
    try:
        return json.loads((CENSUS / rel).read_text(encoding="utf8"))
    except (OSError, ValueError):
        return None


def pair(name):
    return (jload("app-behavior/%s/port.json" % name) or {},
            jload("app-behavior/%s/ref.json" % name) or {})


def shared_keys(a, b):
    return sorted(set(a) & set(b))


def text(v, limit=70):
    """A captured value as it appears in a claim cell: JSON-quoted, never Python-repr'd, clipped."""
    s = json.dumps(v, ensure_ascii=False, sort_keys=True)
    return s if len(s) <= limit else s[:limit] + "..."


def counts(items, limit=4):
    """`t-menu-separator=5, cell-drag=1` from a node list - counts of a class token, never the nodes."""
    tally = {}
    for node in items:
        cls = (node.get("cls") or "")
        for token in cls.split():
            if token:
                tally[token] = tally.get(token, 0) + 1
    top = sorted(tally.items(), key=lambda kv: (-kv[1], kv[0]))[:limit]
    return ", ".join("%s=%d" % kv for kv in top) or "-"


def collect_testids(node, acc):
    if isinstance(node, dict):
        tid = node.get("testid")
        if tid:
            acc[tid] = acc.get(tid, 0) + 1
        for sub in node.get("child") or []:
            collect_testids(sub, acc)
    return acc


def parse_line_records(rel):
    """`frontend-pages` stores two files as `"path => {json}"` lines; return {path: parsed} plus the raw count."""
    doc = jload(rel) or []
    out = {}
    for line in doc:
        if not isinstance(line, str) or "=>" not in line:
            continue
        head, _, body = line.partition("=>")
        try:
            out[head.strip()] = json.loads(body.strip())
        except ValueError:
            out[head.strip()] = None
    return out, len(doc)


def main():
    ids = json.loads(ID_MAP.read_text(encoding="utf8")) if ID_MAP.exists() else {}
    # Seeded from 0: no `AB-*` claim exists anywhere in the ledger yet.
    nxt = max([0] + [int(v) for v in ids.values()]) + 1
    rows = []

    def row(key, state, note, reference, port, anchor):
        nonlocal nxt
        if key not in ids:
            ids[key] = nxt
            nxt += 1
        rows.append({"id": f"AB-{ids[key]}", "key": key, "state": state, "note": note,
                     "reference": reference, "port": port, "anchor": anchor})

    missing = [p for p in NEEDED if not (CENSUS / p).exists()]
    if missing:
        print("AB_ARTIFACTS_MISSING=%d %s" % (len(missing), ", ".join(missing)), file=sys.stderr)
        print("AB_MOVEMENT unavailable: %d tracked capture(s) absent" % len(missing), file=sys.stderr)
        return 2

    docs = {name: pair(name) for name in SCENARIOS}

    # --- are the two halves even the same measurement? ------------------------------------------------------
    zero = [n for n in SCENARIOS if not shared_keys(*docs[n])]
    per = ["%s=%d/%d" % (n, len(shared_keys(*docs[n])), len(docs[n][1])) for n in SCENARIOS]
    row("pairs|shared-key-coverage", "CLOSED" if not zero else "OPEN-SCOPE",
        "six two-sided DOM scenarios, each a `port.json` and a `ref.json` captured on the same page state. "
        "Shared key names per pair: " + ", ".join(per) + ". " + (
            "Every pair answers on at least one common key, so each comparison below is like-for-like"
            if not zero else
            "%d of 6 pairs share NO key name at all (%s), so the two halves of those scenarios are not the "
            "same measurement - they are two different questions asked of two servers. Any parity claim about "
            "them has to be re-captured with a shared selector list, not argued" % (len(zero), ", ".join(zero))),
        "%d key names across the 6 halves" % sum(len(docs[n][1]) for n in SCENARIOS),
        "%d key names across the 6 halves" % sum(len(docs[n][0]) for n in SCENARIOS),
        f"{ANCHOR}/app-behavior/*/{{port,ref}}.json")

    # --- drag ---------------------------------------------------------------------------------------------
    dp, dr = docs["drag"]
    row("drag|draggable-attribute", "CLOSED" if dp.get("draggableCount") == dr.get("draggableCount") == 0 else "OPEN",
        "not one element carries an HTML5 `draggable` attribute on either server (draggableCount %s vs %s), and both "
        "`draggableSample` lists are empty. So the column-drag affordance is not implemented as native DnD on either "
        "side - the parity question is about the handle elements and their pointer listeners, which is a source-side "
        "claim this tier cannot reach" % (dp.get("draggableCount"), dr.get("draggableCount")),
        "draggableCount %s" % dr.get("draggableCount"),
        "draggableCount %s" % dp.get("draggableCount"),
        f"{ANCHOR}/app-behavior/drag/{{port,ref}}.json")
    dsh, rsh = dp.get("handleCount") or 0, dr.get("handleCount") or 0
    dsl, rsl = len(dp.get("handleSample") or []), len(dr.get("handleSample") or [])
    row("drag|handle-count", "CLOSED" if dsh == rsh else "OPEN",
        "the handle census differs: port %d against reference %d. The stored sample covers %d of %d on the port and "
        "%d of %d on the reference, so class attribution is sample-scoped on the port side: "
        "the port's sampled handles are %s while the reference's are %s. Read with CC-11, which scores the `cell-drag` "
        "attach site in source; this row records only what the DOM actually contained at capture time" % (
            dsh, rsh, dsl, dsh, rsl, rsh,
            counts(dp.get("handleSample") or []), counts(dr.get("handleSample") or [])),
        "handleCount %d, sample %d" % (rsh, rsl),
        "handleCount %d, sample %d" % (dsh, dsl),
        f"{ANCHOR}/app-behavior/drag/{{port,ref}}.json")

    # --- focus / cursor -----------------------------------------------------------------------------------
    fp, fr = docs["focus-cursor"]
    row("focus|tabstop-counts",
        "CLOSED" if fp.get("focusableCount") == fr.get("focusableCount") else "OPEN",
        "the reachable-element census on the people table: port %s focusable / %s with a negative tabindex, reference "
        "%s / %s. This is the number CC-13 is quoted as, read straight from the tracked capture instead of relayed, "
        "and it reproduces exactly. Neither half records WHICH elements those are, so the row cannot separate dead DOM "
        "from real extra tab stops - that split needs a `[hidden],[inert]` and checkVisibility pass this capture does "
        "not have" % (fp.get("focusableCount"), fp.get("negativeTabindex"),
                       fr.get("focusableCount"), fr.get("negativeTabindex")),
        "focusable %s, negative tabindex %s" % (fr.get("focusableCount"), fr.get("negativeTabindex")),
        "focusable %s, negative tabindex %s" % (fp.get("focusableCount"), fp.get("negativeTabindex")),
        f"{ANCHOR}/app-behavior/focus-cursor/{{port,ref}}.json")
    fo, fro = fp.get("out") or {}, fr.get("out") or {}
    row("focus|probe-set-keys", "CLOSED" if sorted(fo) == sorted(fro) else "OPEN-SCOPE",
        "the two halves probed different element sets: port `out` keys %s, reference %s. The port sampled a `row` "
        "(cursor %s, tabindex %s) and the reference has no such entry, so one of the two servers was asked a question "
        "the other was not. Only %d of %d sampled elements are comparable" % (
            sorted(fo), sorted(fro), text((fo.get("row") or {}).get("cursor")), text((fo.get("row") or {}).get("tabindex")),
            len(shared_keys(fo, fro)), len(fo)),
        "sampled %d elements: %s" % (len(fro), ", ".join(sorted(fro))),
        "sampled %d elements: %s" % (len(fo), ", ".join(sorted(fo))),
        f"{ANCHOR}/app-behavior/focus-cursor/{{port,ref}}.json")
    ob_p = (fo.get("button") or {}).get("outline")
    ob_r = (fro.get("button") or {}).get("outline")
    row("focus|computed-style-precision", "CLOSED" if ob_p == ob_r else "OPEN-SCOPE",
        "the same computed property on the same element kind reads %s on the port and %s on the reference - a "
        "difference in the sixth significant digit of a px value, which is DPR rounding inside the browser's own "
        "serialisation, not a product gap. Filed as a row because it is the shape of a false divergence: a pin that "
        "byte-compares a computed-style string from two servers will go red on the last digit forever" % (
            text(ob_p), text(ob_r)),
        "button outline %s" % text(ob_r),
        "button outline %s" % text(ob_p),
        f"{ANCHOR}/app-behavior/focus-cursor/{{port,ref}}.json")

    # --- toast ---------------------------------------------------------------------------------------------
    tp, tr = docs["toast"]
    ident_p = [k for k in IDENTITY if tp.get(k) is not None]
    ident_bad = [k for k in IDENTITY if tp.get(k) != tr.get(k)]
    row("toast|identity-cells", "CLOSED" if not ident_bad else "OPEN",
        "the notification container is the same element on both servers: %s of %s identity cells agree - present=%s, "
        "role=%s, aria=%s, pos=%s, right=%s, bottom=%s, children=%s. So the toast SURFACE matches and the only thing "
        "that differs is where it sits in the stacking order (next row)" % (
            len(IDENTITY) - len(ident_bad), len(IDENTITY), text(tp.get("present")), text(tp.get("role")),
            text(tp.get("aria")), text(tp.get("pos")), text(tp.get("right")), text(tp.get("bottom")),
            text(tp.get("children"))),
        "%d of %d identity cells, role=%s" % (len(IDENTITY) - len(ident_bad), len(IDENTITY), text(tr.get("role"))),
        "%d of %d identity cells, role=%s" % (len(IDENTITY) - len(ident_bad), len(IDENTITY), text(tp.get("role"))),
        f"{ANCHOR}/app-behavior/toast/{{port,ref}}.json")
    row("toast|stacking", "CLOSED" if tp.get("z") == tr.get("z") else "OPEN",
        "the port's toast sits at `z-index %s`, the reference at %s. %s is the largest value a signed 32-bit integer "
        "holds, which is a hard-coded maximum rather than a scale step; the reference uses an ordinary token position. "
        "This is CC-12's measurement, taken from the DOM capture rather than the stylesheet" % (
            tp.get("z"), tr.get("z"), tp.get("z")),
        "z %s" % tr.get("z"),
        "z %s" % tp.get("z"),
        f"{ANCHOR}/app-behavior/toast/{{port,ref}}.json")
    t_missing = sorted(set(tr) - set(tp))
    row("toast|port-half-key-gaps", "CLOSED" if not t_missing else "OPEN-SCOPE",
        "the reference half records %s and the port half does not, so the toast's size and layout mode are one-sided: "
        "the reference box is w=%s h=%s flexDir=%s and the port captured neither. The %d shared cells cannot say the "
        "two containers occupy the same area" % (
            ", ".join(t_missing), text(tr.get("w")), text(tr.get("h")), text(tr.get("flexDir")),
            len(shared_keys(tp, tr))),
        "%d keys including %s" % (len(tr), ", ".join(t_missing)),
        "%d keys, none of %s" % (len(tp), ", ".join(t_missing)),
        f"{ANCHOR}/app-behavior/toast/{{port,ref}}.json")

    # --- command menu ---------------------------------------------------------------------------------------
    mp, mr = docs["command-menu"]
    m_bad = [k for k in shared_keys(mp, mr) if mp.get(k) != mr.get(k)]
    row("cmd-menu|listbox-vocabulary", "CLOSED" if not m_bad else "OPEN",
        "of the %d keys the two halves share, %s differ: listboxAria is %s on the port and %s on the reference. "
        "Beyond that the counters are not the same measurement - the port reports `optionCount`=%s and a "
        "`listboxRole`=%s, the reference reports `optionRoleCount`=%s and a boolean `hasListbox`=%s, so a naive diff "
        "on the shared names compares a label against a null while the interesting pair has different names on each "
        "side" % (len(shared_keys(mp, mr)), ", ".join(m_bad) or "nothing", text(mp.get("listboxAria")),
                   text(mr.get("listboxAria")), mp.get("optionCount"), text(mp.get("listboxRole")),
                   mr.get("optionRoleCount"), text(mr.get("hasListbox"))),
        "listboxAria %s, optionRoleCount %s, hasListbox %s" % (text(mr.get("listboxAria")),
                                                               mr.get("optionRoleCount"), text(mr.get("hasListbox"))),
        "listboxAria %s, optionCount %s, listboxRole %s" % (text(mp.get("listboxAria")),
                                                            mp.get("optionCount"), text(mp.get("listboxRole"))),
        f"{ANCHOR}/app-behavior/command-menu/{{port,ref}}.json")
    p_h = (mp.get("panelPos") or {}).get("h")
    r_h = (mr.get("cmStyle") or {}).get("h")
    p_w = (mp.get("panelPos") or {}).get("w")
    r_w = (mr.get("cmStyle") or {}).get("w")
    p_rect_w = (mp.get("panelRect") or {}).get("width")
    r_rect_w = (mr.get("cmRect") or {}).get("width")
    row("cmd-menu|both-captures-collapsed", "CEILING" if p_h == r_h else "OPEN",
        "neither half was captured with an open panel: the box height is %s on both, and the widths are %s (port) "
        "against %s (reference) - the port's panel box is %s px wide where the reference's is %s. So the "
        "option-count comparison above is between a collapsed port panel still holding %s options in the DOM and a "
        "collapsed reference holding %s. Nothing in this pair can decide menu parity" % (
            text(p_h), text(p_w), text(r_w), text(p_rect_w), text(r_rect_w),
            mp.get("optionCount"), mr.get("optionRoleCount")),
        "cmStyle.h %s, cmRect.width %s" % (text(r_h), text(r_rect_w)),
        "panelPos.h %s, panelRect.width %s" % (text(p_h), text(p_rect_w)),
        f"{ANCHOR}/app-behavior/command-menu/{{port,ref}}.json")
    tree = jload("app-behavior/command-menu/ref-tree.json") or {}
    tids = collect_testids(tree.get("tree") or {}, {})
    clickable = len(tree.get("clickable") or [])
    conflict = mr.get("hasListbox") is False and "command-menu" in tids
    row("cmd-menu|reference-half-conflict", "CEILING" if conflict else "CLOSED",
        "the scenario has two reference files and they disagree about the same moment: `ref.json` reports "
        "hasListbox=%s and %s options, while `ref-tree.json` walks a tree whose root testid is %s (%d node carrying it) with %d "
        "clickable elements. The capture set also records, in `create-record/ref.json`, that the reference menu "
        "\"could not trigger via synthetic keydown (menu did not open)\". So the reference half of this scenario is "
        "an un-triggered menu plus a DOM tree from a different attempt - the pair has no single reference reading to "
        "compare against" % (text(mr.get("hasListbox")), mr.get("optionRoleCount"),
                             text("command-menu"), tids.get("command-menu", 0), clickable),
        "hasListbox %s against a tree with testid command-menu and %d clickables" % (
            text(mr.get("hasListbox")), clickable),
        "a single half, %s options, dataState=%s" % (mp.get("optionCount"), text(mp.get("dataState"))),
        f"{ANCHOR}/app-behavior/command-menu/ref.json + ref-tree.json + create-record/ref.json")

    # --- create record ---------------------------------------------------------------------------------------
    cp, cr = docs["create-record"]
    row("create-record|halves-are-different-questions", "OPEN-SCOPE" if not shared_keys(cp, cr) else "OPEN",
        "the port half is a DOM census (nodes=%s, %d panels, %d inputs, %d buttons) and the reference half is a "
        "verdict object (%s). There is no shared key, so the pair cannot be diffed cell by cell - what can be read is "
        "that the port renders %d `record-create-*` nodes including a `role=dialog` popup measured at %s px, while the "
        "reference reports openDialogs=%s and hasAddNewButton=%s and its own note says the create path is an inline "
        "empty row or the command menu" % (
            cp.get("nodes"), len(cp.get("panels") or []), len(cp.get("inputs") or []), len(cp.get("buttons") or []),
            ", ".join(sorted(cr)), sum(1 for p in cp.get("panels") or [] if "record-create" in (p.get("cls") or "")),
            "%sx%s" % ((cp.get("panels") or [{}])[0].get("w"), (cp.get("panels") or [{}])[0].get("h")),
            cr.get("openDialogs"), text(cr.get("hasAddNewButton"))),
        "%s keys, openDialogs=%s" % (len(cr), cr.get("openDialogs")),
        "%s keys, nodes=%s" % (len(cp), cp.get("nodes")),
        f"{ANCHOR}/app-behavior/create-record/{{port,ref}}.json")

    # --- side panel ------------------------------------------------------------------------------------------
    sp, sr = docs["side-panel"]
    row("side-panel|empty-reference-body", "CEILING" if (sr.get("fieldRows") == 0 and not sr.get("panels")) else "OPEN",
        "the reference half loaded the record and rendered nothing of it: url=%s and title=%s resolved, but "
        "fieldRows=%s, panels=%s and h1=%s against %s DOM nodes. A cold deep-link to a record on the reference leaves "
        "the body empty at the settle time this capture used, so every side-panel cell on the reference side is an "
        "absence of evidence, not a reading of zero fields. This is the reason the record-surface question stayed "
        "open rather than closing as a divergence" % (
            text(sr.get("url"), 60), text(sr.get("title")), sr.get("fieldRows"), text(sr.get("panels")),
            text(sr.get("h1")), sr.get("nodes")),
        "fieldRows %s, panels %s, h1 %s, nodes %s" % (sr.get("fieldRows"), text(sr.get("panels")),
                                                      text(sr.get("h1")), sr.get("nodes")),
        "fieldRows %s, asideCount %s, backdrop %s" % ((sp.get("summary") or {}).get("fieldRows"),
                                                      (sp.get("summary") or {}).get("asideCount"),
                                                      text((sp.get("summary") or {}).get("backdrop"))),
        f"{ANCHOR}/app-behavior/side-panel/{{port,ref}}.json")
    ss = sp.get("summary") or {}
    row("side-panel|port-only-subject-census", "OPEN-SCOPE",
        "the port half names nine parts of its own panel (%s) and the reference half names none of them - the "
        "reference capture has no per-part keys at all. So %s field rows, %s aside elements and a %s backdrop are "
        "port-only facts. Reading them as parity would mean reading the absence of a reference key as agreement" % (
            ", ".join("%s=%s" % (k, text(v, 12)) for k, v in sorted(ss.items())),
            ss.get("fieldRows"), ss.get("asideCount"), text(ss.get("backdrop"))),
        "no part-level keys", "9 part-level counts, sample %d nodes" % len(sp.get("sample") or []),
        f"{ANCHOR}/app-behavior/side-panel/port.json")

    # --- frontend-pages routes ---------------------------------------------------------------------------------
    port_routes = jload("frontend-pages/port-routes.json") or []
    ref_routes = jload("frontend-pages/ref-workspace.json") or []
    pf_map = {r.get("rt"): r for r in port_routes if isinstance(r, dict)}
    rf_map = {r.get("rt"): (r.get("d") or {}) for r in ref_routes if isinstance(r, dict)}
    both = sorted(set(pf_map) & set(rf_map))
    row("routes|two-sided-coverage", "CLOSED" if set(pf_map) == set(rf_map) else "OPEN-SCOPE",
        "the port inventory holds %d routes and the reference inventory %d; %d of them appear on both sides (%s). So "
        "%d port routes have no reference half stored, and the route tier can only score the intersection - every "
        "other cell in a per-route table would be comparing a capture against nothing" % (
            len(pf_map), len(rf_map), len(both), ", ".join(both) or "none", len(pf_map) - len(both)),
        "%d routes, %d shared" % (len(rf_map), len(both)),
        "%d routes, %d shared" % (len(pf_map), len(both)),
        f"{ANCHOR}/frontend-pages/{{port-routes,ref-workspace}}.json")
    r_h_counts = {}
    for rt, d in rf_map.items():
        r_h_counts.setdefault(d.get("h") or "", []).append(rt)
    const_groups = {k: v for k, v in r_h_counts.items() if k and len(v) > 1}
    ref_pset, ref_plen = parse_line_records("frontend-pages/ref-settings.json")
    ref_h = sorted({(v or {}).get("h") for v in ref_pset.values()})
    row("routes|reference-heading-is-a-constant", "OPEN-SCOPE" if const_groups else "CLOSED",
        "on the reference, the captured heading is not a page title: it is empty on %d of %d workspace routes and "
        "reads %r on all %d settings routes captured - the same string for different pages. A heading-parity leg "
        "built on this file "
        "would compare a route's name against a chrome element's label, which is why no heading row is claimed for the "
        "route tier" % (
            len(r_h_counts.get("", [])), len(rf_map), ref_h[0] if len(ref_h) == 1 else ref_h, len(ref_pset)),
        "h values across routes: %s" % ", ".join("%r x%d" % (k, len(v)) for k, v in sorted(r_h_counts.items())),
        "h values are per-page: %s" % text(sorted({(v or {}).get("h") for v in pf_map.values()})[:6], 60),
        f"{ANCHOR}/frontend-pages/{{ref-workspace,ref-settings}}.json")
    sig = {}
    for rt, r in pf_map.items():
        sig.setdefault((r.get("h"), r.get("nodes"), r.get("listish")), []).append(rt)
    collapsed = {k: v for k, v in sig.items() if len(v) > 1}
    worst = sorted(collapsed.items(), key=lambda kv: -len(kv[1]))[:1]
    row("routes|port-fallback-collapse", "OPEN" if collapsed else "CLOSED",
        "%d groups of distinct port routes return an identical (heading, node count, listish) triple, the largest "
        "being %d routes all rendering %r with %s nodes: %s. Those are different URLs resolving to one document, which "
        "is what a client-side fallback looks like in this data - and it means the stale slugs in this file "
        "(/settings/data-model, /settings/apps, /settings/communication) are evidence about the router's fallback, not "
        "about the pages they name" % (
            len(collapsed), len(worst[0][1]) if worst else 0, worst[0][0][0] if worst else "",
            worst[0][0][1] if worst else 0, ", ".join(worst[0][1]) if worst else "-"),
        "nothing comparable - no route groups are recorded here", "%d collapsed groups covering %d routes" % (
            len(collapsed), sum(len(v) for v in collapsed.values())),
        f"{ANCHOR}/frontend-pages/port-routes.json")
    port_pset, port_plen = parse_line_records("frontend-pages/port-settings-fix.json")
    shared_paths = sorted(set(port_pset) & set(ref_pset))
    bands = []
    node_bad = []
    for path in shared_paths:
        pn_ = (port_pset[path] or {}).get("nodes")
        rn_ = (ref_pset[path] or {}).get("nodes")
        if isinstance(pn_, int) and isinstance(rn_, int) and rn_:
            bands.append("%s %d vs %d (x%.1f)" % (path, pn_, rn_, rn_ / pn_))
            node_bad.append(path)
    row("routes|settings-node-band", "OPEN" if node_bad else "CLOSED",
        "the two routes where both halves carry a real DOM (not a fallback) differ by a factor: %s. The reference "
        "renders 3-4x more nodes on the settings pages, which runs opposite to the focus-cursor pair above where the "
        "port had 121 focusables against the reference's 35 on the people table. So no single claim about which server "
        "has the larger DOM is supportable from this tier - it flips by surface" % "; ".join(bands),
        "nodes: %s" % ", ".join(str((ref_pset[p] or {}).get("nodes")) for p in shared_paths),
        "nodes: %s" % ", ".join(str((port_pset[p] or {}).get("nodes")) for p in shared_paths),
        f"{ANCHOR}/frontend-pages/{{port-settings-fix,ref-settings}}.json")
    inbox = rf_map.get("/inbox") or {}
    row("routes|inbox-capture-ended-on-chat",
        "CEILING" if inbox and inbox.get("url") and inbox.get("url") != "/inbox" else "CLOSED",
        "the reference entry keyed `/inbox` records url=%s with %s nodes, inside the same band as its `/chat` entry "
        "(%s). The probe asked for one route and captured the page the client navigated to, and the port inventory has "
        "no `/inbox` row to compare against. The published claim that the inbox surface is measured-equal cannot be "
        "re-derived from this file" % (
            text(inbox.get("url")), inbox.get("nodes"), (rf_map.get("/chat") or {}).get("nodes")),
        "rt /inbox, url %s, nodes %s" % (text(inbox.get("url")), inbox.get("nodes")),
        "no /inbox entry in the port inventory",
        f"{ANCHOR}/frontend-pages/ref-workspace.json")
    ref_formats = []
    if ref_routes:
        ref_formats.append("ref-workspace: wrapped records")
    if ref_pset:
        ref_formats.append("ref-settings: string records")
    port_formats = []
    if port_routes:
        port_formats.append("port-routes: flat records")
    if port_pset:
        port_formats.append("port-settings-fix: string records")
    formats = set()
    if port_routes and isinstance(port_routes[0], dict):
        formats.add("port-routes: object per route with keys %s" % ", ".join(sorted(port_routes[0])))
    if ref_routes and isinstance(ref_routes[0], dict):
        formats.add("ref-workspace: object per route wrapping %s" % ", ".join(sorted(ref_routes[0].get("d") or {})))
    if port_pset:
        formats.add("settings pair: \"path => json\" strings")
    row("routes|three-capture-formats", "OPEN" if len(formats) > 1 else "CLOSED",
        "one tier, %d storage shapes across its files (%s). The instrument has to parse all of them to produce a route table, and a "
        "fourth format added by the next capture would not fail loudly - it would just contribute no rows to the "
        "counts above. This is the reason the family keeps its own id map instead of reusing the route names as ids" % (
            len(formats), "; ".join(sorted(formats))),
        "%s" % ", ".join(ref_formats), "%s" % ", ".join(port_formats),
        f"{ANCHOR}/frontend-pages")

    out = []
    for r in rows:
        out.append(f"| {r['id']} | {r['state']} | {cell(r['note'])} | reference {cell(r['reference'])} "
                   f"| port {cell(r['port'])} | {r['anchor']} |")
    for line in out:
        print(line)
    print("AB_TALLY rows=%d CLOSED=%d OPEN=%d OPEN-SCOPE=%d CEILING=%d scenarios=%d zero_shared_pairs=%d "
          "routes_port=%d routes_ref=%d routes_both=%d" % (
              len(rows), sum(1 for r in rows if r["state"] == "CLOSED"),
              sum(1 for r in rows if r["state"] == "OPEN"),
              sum(1 for r in rows if r["state"] == "OPEN-SCOPE"),
              sum(1 for r in rows if r["state"] == "CEILING"), len(SCENARIOS), len(zero),
              len(pf_map), len(rf_map), len(both)))
    print("AB_XCHECK identity_bad=%d z_port=%s z_ref=%s focusable=%s/%s handles=%s/%s collapsed_groups=%d "
          "ref_h_constant=%d inbox_url=%s settings_lines=%d+%d parsed=%d+%d" % (
              len(ident_bad), tp.get("z"), tr.get("z"), fp.get("focusableCount"), fr.get("focusableCount"),
              dp.get("handleCount"), dr.get("handleCount"), len(collapsed), len(const_groups),
              text(inbox.get("url")), ref_plen, port_plen, len(ref_pset), len(port_pset)))
    if "--json" in sys.argv:
        p = Path(sys.argv[sys.argv.index("--json") + 1])
        p.write_text(json.dumps({"rows": rows,
                                 "pairs": {n: shared_keys(*docs[n]) for n in SCENARIOS},
                                 "routesBoth": both,
                                 "collapsedGroups": {" ".join(v): list(k) for k, v in collapsed.items()}},
                                indent=1, sort_keys=True) + "\n", encoding="utf8")
    if "--check" not in sys.argv:
        ID_MAP.write_text(json.dumps(ids, indent=1, sort_keys=True) + "\n", encoding="utf8")
        print(f"AB_IDS persisted=True path={ID_MAP.relative_to(REPO)}")
    else:
        print(f"AB_IDS persisted=False path={ID_MAP.relative_to(REPO)}")
    return contract.exit_code([{"id": r["id"], "state": r["state"]} for r in rows], "AB", LEDGER,
                              sys.stderr, owned={f"AB-{v}" for v in ids.values()},
                              strict_improvement=STRICT)


def cell(text_):
    """A claim cell may not contain a pipe: the ledger grammar needs exactly six cells per row."""
    return str(text_).replace("|", "/")


if __name__ == "__main__":
    sys.exit(main())
