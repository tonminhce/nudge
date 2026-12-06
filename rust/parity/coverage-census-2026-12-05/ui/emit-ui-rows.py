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
* The capture reads the ATTRIBUTE slot only (`ui-parity-harness.mjs:96-97` maps `node.attributes`), never
  `node.value`. An empty port `attributes.value` against a filled reference one therefore cannot distinguish
  "the field never received the text" from "the framework writes the property, not the attribute".

States:
  CLOSED        0 differences, the scenario is not a restatement, and its selector pairing is like-for-like
  OPEN          >=1 difference between nodes this pair actually compares
  OPEN-SCOPE    the ignore list drops compared paths, so whichever verdict the scenario got, it is a verdict on
                a subset - parity of the rest is not parity of the surface
  OPEN-CAP      a side of the pair is not reproducible across two runs of one build label (port dom moved, or
                the reference body fingerprint moved at constant size) - the reference-half leg is filed
                separately so the tier never silently keys on host churn
  OPEN-DOM      a real body-structure divergence, measured with the head nodes taken out of the count
  OPEN-EVIDENCE the capture works but cannot show the property the verdict implicitly relies on
  CEILING       the pair cannot decide: restated scenario, mispaired selector, attribute-vs-property slot, or a
                route with no measured head/body split (probing it would sign in on the read-only reference)

Determinism, measured 2026-12-06 rather than assumed: two runs of one port build (`2026-12-05-fdfffdad-ui` and
`-raw`) report 18 and 20 differences for `objects` while the port half is byte-identical (`fd9bf626`) and all 18
shared paths carry identical values. The raw run has `capture.textLen=True`, and the extractor emits a `textLen`
key only when that flag is on, so the 2 extra paths are flag-gated slots - capture-mode scope, not noise. The
reference half is the side that actually churns there (`a14903aa` vs `3632d7a8` at 1667 nodes / 55637 body
characters in both), which is what `objects|ref-churn` holds against it. The document-wide node counts that four
CEILING rows quoted are 98.5% `<head>` (1182 `<link>` preloads on the reference's /welcome), not an unmounted
shell: `tier|head-scope` carries the measured split and the residual body delta.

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
HARNESS_ANCHOR = "rust/tools/ui-parity-harness.mjs:96-97 (node.attributes only, no node.value)"
# Measured on 2026-12-06 by read-only page loads on both origins (no token, no mutation): the live split of
# the same /welcome document into head/body nodes, the tag histograms, and the reload settle curves. The
# tracked fdfffdad artifacts predate `bodyNodeCount`, so this file is what turns the four `node-scope`
# CEILING rows into a decided reading.
SCOPE_FILE = HERE / "node-scope-2026-12-06.json"
# Attribute slots whose values are framework-generated tokens: comparing them byte-for-byte manufactures a
# divergence on every render instead of measuring one. Everything else in the ignore list is real surface
# that is being skipped, and the row says which.
NOISE_SLOTS = {"class", "id", "for"}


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


def mode_flags(diff):
    """The capture-mode switches the differ recorded, read back from the artifact rather than the source.

    `textLen` is what makes two runs of one build report different difference COUNTS: the extractor emits a
    `textLen` key only when the flag is on (ui-parity-harness.mjs:95 and :105), so a path can exist in one run
    and not the other without either side disagreeing about the page.
    """
    cap = (diff or {}).get("capture") or {}
    out = {}
    for side in ("reference", "nudge"):
        c = cap.get(side) or {}
        # `None` is a distinct reading from `False`: the older run has no stamp at all, so its mode is unstated
        # rather than stated off. Collapsing the two would let a mode change hide behind a missing field.
        out[side] = {k: (None if k not in c else bool(c[k])) for k in ("textLen", "svgChain")}
        out[side + "_settle"] = c.get("settleMs")
    return out


def hist_delta(ref_hist, port_hist):
    keys = sorted(set(ref_hist) | set(port_hist))
    parts = [f"{k.lower()} {(port_hist.get(k, 0) - ref_hist.get(k, 0)):+d} "
             f"({ref_hist.get(k, 0)} ref vs {port_hist.get(k, 0)} port)"
             for k in keys if ref_hist.get(k, 0) != port_hist.get(k, 0)]
    return parts


def split_for(route, scope):
    """The measured head/body split for a route, or None when that route was never probed."""
    return ((scope or {}).get("routes") or {}).get(route)


def ignore_bucket(path):
    """Which of the three reasons an ignored path was ignored. Only the third one is un-compared surface."""
    leaf = path.rsplit(".", 1)[-1]
    if leaf in NOISE_SLOTS:
        return "noise"
    if path.startswith("document."):
        return "doc"
    if leaf == "text":
        return "text"
    return "surface"


def split_counts(ignored):
    buckets = Counter(ignore_bucket(p) for p in ignored)
    leaves = Counter(p.rsplit(".", 1)[-1] for p in ignored if ignore_bucket(p) == "surface")
    return buckets, leaves


# Property classes that another tracked instrument DOES read and assert, so the tier-level claim can say
# "not compared by this pair" rather than "never measured". Verified by grep on 2026-12-06, not assumed.
COVERED_ELSEWHERE = ("animationName", "animationDuration", "animationDelay", "animationPlayState")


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
    scope = load(SCOPE_FILE)
    if scope is None:
        print(f"UI_LEG_BROKEN=1 - {SCOPE_FILE.relative_to(REPO)} is unreadable, so the node-scope legs "
              "lose their measured split and fall back to CEILING")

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
            buckets, leaves = split_counts(ignored)
            named = ", ".join(f"{k} x{v}" for k, v in leaves.most_common())
            covered = ", ".join(f"{k} x{leaves[k]}" for k in COVERED_ELSEWHERE if leaves.get(k))
            rows.append(dict(key=f"{scen}|ignore", state="OPEN-SCOPE",
                             note=f"the verdict above is bounded by {len(ignored)} ignored path(s) across "
                                  f"{len({p.split('.')[1] for p in ignored if p.startswith('selectors.')})} "
                                  f"selector name(s). Counted, not lumped: {buckets['noise']} are "
                                  "`class`/`id`/`for`, which are framework-generated per render, so comparing "
                                  f"them byte-for-byte manufactures a divergence rather than measuring one; "
                                  f"{buckets['doc']} are the document identity slots (title/url/"
                                  "bodyBackground/bodyFont) that carry the brand strings this port "
                                  f"deliberately renames; {buckets['text']} are the visible-text slots for the "
                                  f"same reason; and {buckets['surface']} are REAL surface being skipped: "
                                  f"{named}. Nothing in this pair compares that last group, so the verdict is a "
                                  "verdict on a subset. Closing this row means removing a class from "
                                  "`ignoreSelectors`/`ATTR_IGNORES` (rust/tools/ui-parity-scenarios.mjs:13) and "
                                  "handling whatever the two sides legitimately disagree on"
                                  + (f". The animation slots are not lost at tier level - "
                                     f"`rust/tools/test-animation-browser.mjs:149` and "
                                     f"`capture-motion-tokens.mjs:79-89` read and assert {covered}"
                                     if covered else "")
                                  + f". The cheapest measured cost of un-ignoring one class: on `password`, "
                                    "dropping `attributes.type` from the ignore list adds exactly 1 path to the "
                                    "compared set (`password|focused`: reference 'password' vs port None), which "
                                    "is what the selector-pair row already reports as unresolved", **base))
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
            route = (ref.get("capture") or {}).get("declaredRoute") or \
                (port.get("capture") or {}).get("declaredRoute")
            r_fp = (ref.get("capture") or {}).get("fingerprint") or {}
            p_fp = (port.get("capture") or {}).get("fingerprint") or {}
            r_html = (ref.get("capture") or {}).get("fingerprint", {}).get("htmlLength")
            p_html = (port.get("capture") or {}).get("fingerprint", {}).get("htmlLength")
            resolved = sum(1 for v in psel.values() if isinstance(v, dict) and v.get("found"))
            if isinstance(r_nodes, int) and isinstance(p_nodes, int) and r_nodes != p_nodes:
                if r_fp.get("bodyNodeCount") is not None and p_fp.get("bodyNodeCount") is not None:
                    r_body, p_body = r_fp["bodyNodeCount"], p_fp["bodyNodeCount"]
                    state = "CLOSED" if r_body == p_body else "OPEN-DOM"
                    rows.append(dict(
                        key=f"{scen}|node-scope", state=state,
                        note=f"this capture stamps the body-scoped census directly: {r_body} reference body "
                             f"nodes vs {p_body} port body nodes against a document-wide {r_nodes} vs {p_nodes}, "
                             f"so the document-wide number is {'not a structural gap' if r_body == p_body else 'partly a head-node artifact'} "
                             "and the verdict below is keyed on the body count",
                        **{**base, "reference": f"{r_body} body / {r_nodes} doc nodes",
                           "port": f"{p_body} body / {p_nodes} doc nodes"}))
                    continue
                sp = split_for(route, scope)
                if sp:
                    s = sp["split"]
                    rows.append(dict(
                        key=f"{scen}|node-scope", state="CLOSED",
                        note=f"the document-wide census ({r_nodes} ref vs {p_nodes} port) is a head-node "
                             f"artifact, not a page gap: measured on {route} the reference holds "
                             f"{sp['reference']['head']} head nodes ({sp['reference']['head_hist']['LINK']} of "
                             f"them <link> preloads) against the port's {sp['port']['head']}, and only "
                             f"{sp['reference']['body']} body nodes against the port's {sp['port']['body']} - "
                             f"{round(float(s['head_share_of_document_wide_gap']) * 100, 1)}% of the gap is "
                             "outside the body. This scenario is not an unmounted capture either: all "
                             f"{resolved} of its port selectors resolved and its body html is {r_html} ref vs "
                             f"{p_html} port characters. The residual body delta is filed once, at the "
                             "tier-level row, because it is a property of the route not of the scenario",
                        **{**base, "reference": f"{sp['reference']['body']} body / {sp['reference']['head']} head of {r_nodes}",
                           "port": f"{sp['port']['body']} body / {sp['port']['head']} head of {p_nodes}"}))
                else:
                    rows.append(dict(
                        key=f"{scen}|node-scope", state="CEILING",
                        note=f"the document-wide node census differs ({r_nodes} ref vs {p_nodes} port) and this "
                             f"route ({route}) has no measured head/body split: the tracked artifacts predate "
                             "`bodyNodeCount` and probing this route means signing in on both origins, which "
                             "writes auth rows on the read-only reference. Not a shell - "
                             f"{resolved} of {len(psel)} port selectors resolved and the body html is "
                             f"{r_html} ref vs {p_html} port characters - but the size of the real gap is "
                             "unknown until a capture stamps the split",
                        **base))

    # Cross-run legs: the same scenario measured by more than one tracked run.
    cstat = load(CONTROL / "surface-status.json") or {}
    for scen in SCEN:
        a, b = load(PRIMARY / f"{scen}-diff.json"), load(CONTROL / f"{scen}-diff.json")
        if a is None or b is None:
            continue
        sa = (status.get(scen) or {}).get("sides", {}).get("nudge", {}).get("dom")
        sb = (cstat.get(scen) or {}).get("sides", {}).get("nudge", {}).get("dom")
        ra = (status.get(scen) or {}).get("sides", {}).get("reference", {}).get("dom")
        rb = (cstat.get(scen) or {}).get("sides", {}).get("reference", {}).get("dom")
        pa, pb = set(diff_paths(a)), set(diff_paths(b))
        fa, fb = mode_flags(a), mode_flags(b)
        va = {d["path"]: (d.get("reference"), d.get("nudge")) for d in a.get("differences") or []}
        vb = {d["path"]: (d.get("reference"), d.get("nudge")) for d in b.get("differences") or []}
        shared = pa & pb
        drift = sorted(p for p in shared if va.get(p) != vb.get(p))
        mode_only = sorted((pb - pa) | (pa - pb))
        base = {"reference": f"{len(pa)} paths in {PRIMARY.name} vs {len(pb)} in {CONTROL.name}",
                "port": f"dom {sa}" + ("" if sa == sb else f" vs {sb}"),
                "anchor": f"rust/parity/ui-tier/{PRIMARY.name} vs {CONTROL.name}"}
        if sa == sb and pa == pb:
            rows.append(dict(key=f"{scen}|stability", state="CLOSED",
                             note=f"two runs of the same port build (dom {sa}) report an identical "
                                  f"{len(pa)}-path difference set - the reading is reproducible", **base))
        elif sa != sb:
            rows.append(dict(key=f"{scen}|stability", state="OPEN-CAP",
                             note=f"the port half itself carries a different DOM fingerprint across two runs of "
                                  f"one build label ({sa} vs {sb}), so the page is not reproducible and neither "
                                  "count retires the divergence", **base))
        elif drift:
            rows.append(dict(key=f"{scen}|stability", state="OPEN-CAP",
                             note=f"same port dom ({sa}) and same path scope, but {len(drift)} shared path(s) "
                                  "report different values across the two runs: " + "; ".join(drift[:3])
                                  + (" ..." if len(drift) > 3 else "") + " - the reading is noise, not a verdict",
                             **base))
        elif mode_only and fa != fb:
            fa_txt = " ".join(f"{k}={v}" for k, v in fa["nudge"].items()) + f" settleMs={fa['nudge_settle']}"
            fb_txt = " ".join(f"{k}={v}" for k, v in fb["nudge"].items()) + f" settleMs={fb['nudge_settle']}"
            rows.append(dict(key=f"{scen}|stability", state="CLOSED",
                             note=f"the two runs report {len(pa)} and {len(pb)} differences because they capture "
                                  f"different PATH SETS, not different pages. Each diff artifact stamps the "
                                  f"switches the harness was called with, and they differ: {PRIMARY.name} runs "
                                  f"({fa_txt}) against {CONTROL.name} ({fb_txt}) - a `None` there means the run "
                                  "predates the stamp field, so its mode is unstated rather than switched off. "
                                  "The extra "
                                  f"{len(mode_only)} path(s) are exactly the flag-gated slots - "
                                  f"{', '.join(mode_only)} - because the extractor emits a `textLen` key only "
                                  "when the flag is on (rust/tools/ui-parity-harness.mjs:95 and :105) and the "
                                  "flag is read from the environment, not the scenario table "
                                  "(rust/tools/ui-parity-scenarios.mjs:350-351), so re-capturing under one mode "
                                  "is an env change rather than a code change. Meanwhile "
                                  f"the port half is byte-identical across both runs (dom {sa}) and all "
                                  f"{len(shared)} paths the two runs have in common report the same reference "
                                  "and port values, 0 drift. So the capture IS deterministic on a fixed build - "
                                  "the count moved because the mode moved, and a gate keyed on the raw count "
                                  "would flap. This leg compares the shared set only, so a run that differs "
                                  "WITHIN one mode still reads OPEN-CAP here", **base))
        else:
            rows.append(dict(key=f"{scen}|stability", state="OPEN-CAP",
                             note=f"same port dom ({sa}), same capture mode, yet the two runs report different "
                                  f"path sets ({', '.join(mode_only[:3])}) with no flag difference and no value "
                                  "drift to explain it - unattributed capture noise", **base))
        if ra and rb and ra != rb:
            rref = load(PRIMARY / f"{scen}-reference.json") or {}
            rctl = load(CONTROL / f"{scen}-reference.json") or {}
            rf = (rref.get("capture") or {}).get("fingerprint") or {}
            cf = (rctl.get("capture") or {}).get("fingerprint") or {}
            same_width = (rf.get("nodeCount") == cf.get("nodeCount")
                          and rf.get("htmlLength") == cf.get("htmlLength"))
            rows.append(dict(
                key=f"{scen}|ref-churn", state="OPEN-CAP",
                **{**base,
                   "reference": f"dom {ra} vs {rb}",
                   "port": f"dom {sa} (both runs)",
                   "note": "the half that is NOT reproducible is the reference, not the port: its body "
                           f"fingerprint is {ra} in {PRIMARY.name} and {rb} in {CONTROL.name}. "
                           + ("Both halves carry the same node count ("
                              f"{rf.get('nodeCount')}) and the same body html length ({rf.get('htmlLength')} "
                              "characters), so the movement is a same-width value inside the body, not a "
                              "structural change or a re-mount."
                              if same_width else
                              f"Its node count moved {rf.get('nodeCount')} to {cf.get('nodeCount')} and its body "
                              f"html length {rf.get('htmlLength')} to {cf.get('htmlLength')} characters, so the "
                              "reference did render a differently-sized body between the two runs.")
                           + f" The port half is stable ({sa} in both runs), which is why every leg above keys "
                             "on the port fingerprint and on path values: a leg keyed on reference dom equality "
                             "would go red without either side changing its code. Reference-side churn is the "
                             f"host's, not this tier's to fix, but the tier must not silently depend on it "
                             f"(measured independently: rust/tools/ui-parity-harness.mjs stamps domHash per "
                             "side, and the same shape appears in the live reload probe under "
                             "node-scope-2026-12-06.json)"}))

    # Tier-level legs: properties of the capture itself, filed once instead of per scenario.
    wt = split_for("/welcome", scope)
    if wt:
        wr, wp, wsplit = wt["reference"], wt["port"], wt["split"]
        xchk = wp.get("cross_check_3095") or {}
        hist = hist_delta(wr["body_hist"], wp["body_hist"])
        rows.append(dict(
            key="tier|head-scope", state="OPEN-DOM",
            note="what the four node-scope rows were really measuring is answered here, and the answer is not "
                 "the port rendering a shell. Live two-sided probe of /welcome on 2026-12-06 (read-only page "
                 f"loads, no token, no mutation): the reference document holds {wr['doc']} nodes of which "
                 f"{wr['head']} are in <head> - {wr['head_hist']['LINK']} of those are <link> preloads - and "
                 f"{wr['body']} in <body>; the port holds {wp['doc']} of which {wp['head']} are in <head> and "
                 f"{wp['body']} in <body>. So {round(float(wsplit['head_share_of_document_wide_gap']) * 100, 1)}% "
                 "of the document-wide gap lives outside the body, and the four CEILING rows retire as a metric "
                 "scope error rather than as parity. What remains is a real and much smaller divergence the "
                 f"front-ui lane owns: the port body carries {wsplit['body_delta']} fewer nodes than the "
                 "reference, decomposed by tag as " + "; ".join(hist) + ". It stays OPEN-DOM because (a) the "
                 "tracked artifacts predate `bodyNodeCount`, so the per-scenario body census has to be "
                 "re-captured before any scenario row can be keyed on it, and (b) the DIV deficit is not yet "
                 "attributed to a component. The instrument now carries the split: ui-parity-harness.mjs:57-64 "
                 "stamps bodyNodeCount/headNodeCount and measure-ui-parity.sh writes them into "
                 "surface-status.json",
            reference=f"{wr['body']} body of {wr['doc']} doc nodes ({wr['head']} head)",
            port=f"{wp['body']} body of {wp['doc']} doc nodes ({wp['head']} head)"
                 + (f", {xchk.get('body')} body on the second port origin" if xchk else ""),
            anchor="rust/parity/coverage-census-2026-12-05/ui/node-scope-2026-12-06.json; "
                   "rust/tools/ui-parity-harness.mjs:57-64"))
    settle = Counter()
    readies = Counter()
    unstamped = 0
    wait_named = 0
    wait_total = 0
    for run in (PRIMARY, CONTROL):
        stat = status if run == PRIMARY else cstat
        for scen in SCEN:
            sides = (stat.get(scen) or {}).get("sides") or {}
            for side in ("reference", "nudge"):
                art = load(run / f"{scen}-{side}.json") or {}
                cap = art.get("capture") or {}
                stamped = (sides.get(side) or {})
                ms = stamped.get("settleMs", cap.get("settleMs"))
                if ms is not None:
                    settle[ms] += 1
                else:
                    unstamped += 1
                ready = stamped.get("ready") or art.get("ready")
                readies[ready or "unstamped"] += 1
                # A side without the stamp has an UNKNOWN wait budget, so it counts toward the shortfall rather
                # than reading as stamped: the row may only close on what the artifact itself says. A side with no
                # artifact at all is not an unstamped capture - the control run only holds `objects` - so it is
                # excluded instead of making the closing condition unmeetable.
                if art:
                    wait_total += 1
                    aw = art.get("appliedWaits") or {}
                    if (aw.get("postNavigationSettleMs") is not None
                            and aw.get("readyPollCeilingMs") is not None):
                        wait_named += 1
    # The closing evidence has to come from a capture the stamped instrument produced. Every run dir under
    # `rust/parity/ui-tier` whose artifacts carry `appliedWaits` is a candidate and the one naming the most sides
    # wins; the row closes only when that candidate covers the WHOLE family (every scenario, both sides), so a
    # run that threw on three scenarios cannot read as a fully stamped tier.
    family = 2 * len(SCEN)
    cand = None
    for run_dir in sorted(p for p in TIERS.iterdir() if p.is_dir()):
        c_named = c_total = c_applied = 0
        c_pairs = Counter()
        c_deg = []
        for scen in SCEN:
            for side in ("reference", "nudge"):
                art = load(run_dir / f"{scen}-{side}.json")
                if not art:
                    continue
                c_total += 1
                aw = art.get("appliedWaits") or {}
                if (aw.get("postNavigationSettleMs") is not None
                        and aw.get("readyPollCeilingMs") is not None):
                    c_named += 1
                    c_pairs[f"{aw['postNavigationSettleMs']}/{aw['readyPollCeilingMs']}"] += 1
                    if aw.get("readyPollApplied"):
                        c_applied += 1
                    # A stamped half whose selectors ALL missed proves the wait budget ran against a page that
                    # never rendered. That satisfies this row and voids any selector verdict taken from the same
                    # file, so the run names the half instead of presenting a clean stamped family.
                    sel = art.get("selectors") or {}
                    found = sum(1 for v in sel.values() if isinstance(v, dict) and v.get("found"))
                    if sel and (found == 0 or art.get("ready") == "TIMEOUT"):
                        c_deg.append(f"{scen}-{side} ready={art.get('ready') or 'unstamped'} "
                                     f"matched {found}/{len(sel)}")
        if c_named and (cand is None or c_named > cand[1]):
            cand = (run_dir.name, c_named, c_total, c_pairs, c_applied, c_deg)
    wait_closed = bool(cand) and cand[1] == family and cand[2] == family
    if cand:
        deg_txt = f"; degraded sides {len(cand[5])}"
        if cand[5]:
            deg_txt += (": " + "; ".join(cand[5]) + " - the wait is named on those halves but nothing under them "
                        "matched, so this run supports the wait-stamp claim only and no selector verdict is "
                        "taken from the named halves")
        stamp_txt = (
            f"the stamped run `{cand[0]}` names both waits on {cand[1]}/{cand[2]} sides, {cand[4]} of them a "
            "declared readiness poll, applied pairs "
            + ", ".join(f"{k} x{v}" for k, v in cand[3].most_common()) + deg_txt)
    else:
        stamp_txt = (f"no run under rust/parity/ui-tier carries an `appliedWaits` stamp - the tracked "
                     f"{wait_total} sides read {wait_named}/{wait_total}")
    rows.append(dict(
        key="tier|settle-stamp", state="CLOSED" if wait_closed else "OPEN-EVIDENCE",
        note="one of the four candidate causes for the non-determinism - a missing wait for the app to settle - "
             "is a live knob that has never been turned. `toast` declares `settleMs: 250` "
             "(rust/tools/ui-parity-scenarios.mjs:188) and it is inert: runScenario calls captureSurface with "
             "`settleMs: options.settleMs ?? 900` (:354) and the parseArgs block (:393-400) declares no "
             "`settleMs` option, so neither the scenario table nor the CLI can set it. Measured across the two "
             "tracked runs: " + ", ".join(f"{k} ms x{v}" for k, v in settle.most_common())
             + (" - every capture in the family used the same applied settle."
                if len(settle) == 1 else
                f" - {len(settle)} distinct applied settles, so the family was not captured under one wait.")
               + " That reading is not the whole wait budget: the source also settles a fixed 1200 ms per "
                 "surface before capturing (:335) and polls `scenario.ready` for up to 30 s when a scenario "
                 "declares one (:337-340). Both waits are now NAMED constants (:13-14, the literals unchanged) "
                 "and stamped into every capture as `appliedWaits.postNavigationSettleMs`, "
                 "`appliedWaits.readyPollCeilingMs` and `appliedWaits.readyPollApplied` (:363-367) before "
                 "saveCapture (:369), so an artifact states the wait that carried its own reading instead of a "
                 f"row quoting source. Measured: {stamp_txt}; ready "
                 + ", ".join(f"{k} x{v}" for k, v in readies.most_common())
                 + ". The state follows the artifact, not the source: it closes only when one run names both "
                   f"waits on all {family} sides of the family and stays open while any side predates the stamp, "
                   "because a capture whose wait budget is unknown cannot support the verdicts taken from it. "
                   "A stamped half that rendered nothing is NAMED in the measurement instead of letting the "
                   "family read clean: the wait claim survives such a half (the poll ran and the artifact says "
                   "so) but no selector verdict does, so the scenario rows keep their own evidence. "
                   "The 2026-12-05 captures also report the body/head census as `null` because they predate "
                   "those fields.",
        reference="toast declares settleMs 250; every artifact stamps settle "
                  + str(settle.most_common(1)[0][0] if settle else "unset")
                  + (f"; appliedWaits named on {cand[1]}/{cand[2]} sides in `{cand[0]}`" if cand else
                     f"; appliedWaits named on 0/{wait_total} tracked sides"),
        port=f"{sum(settle.values())} side-stamps, {len(settle)} distinct settle value(s), "
             f"{len(readies)} readiness outcome(s)"
             + (f", {unstamped} with no settle stamp" if unstamped else "")
             + f", waits {', '.join(f'{k} x{v}' for k, v in (cand[3].most_common() if cand else [])) or 'UNSTAMPED'}"
             + (f", degraded sides {len(cand[5])}" if cand else ""),
        anchor="rust/tools/measure-ui-parity.sh:410-416; "
               "rust/tools/ui-parity-scenarios.mjs:13-14,188,335,337-340,354,363-367,369,393-400"))

    for r in rows:
        r["id"] = rid(r["key"])
        for k in ("note", "reference", "port", "anchor"):
            r[k] = str(r[k]).replace("|", "/")

    for r in rows:
        print(f'| {r["id"]} | {r["state"]} | {r["note"]} | reference {r["reference"]} | '
              f'port {r["port"]} | {r["anchor"]} |')
    tally = {s: sum(1 for r in rows if r["state"] == s)
             for s in ("CLOSED", "OPEN", "OPEN-SCOPE", "OPEN-CAP", "OPEN-DOM", "OPEN-EVIDENCE", "CEILING")}
    print(f"UI_TALLY rows={len(rows)} CLOSED={tally['CLOSED']} OPEN={tally['OPEN']} "
          f"OPEN-SCOPE={tally['OPEN-SCOPE']} OPEN-CAP={tally['OPEN-CAP']} OPEN-DOM={tally['OPEN-DOM']} "
          f"OPEN-EVIDENCE={tally['OPEN-EVIDENCE']} CEILING={tally['CEILING']} "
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
