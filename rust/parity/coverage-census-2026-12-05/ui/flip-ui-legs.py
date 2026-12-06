#!/usr/bin/env python3
"""Prove the UI family's three new/changed legs bite, against a COPY of the tracked artifacts.

The `UI-26` legs get the widest treatment: the row is now judged on what a capture's own `appliedWaits` stamp
says, and a stamped half that rendered nothing has to be disclosed, so the suite strips and re-stamps every run
dir rather than only the two tracked ones.

Why: `UI-19` moved OPEN-CAP -> CLOSED and four `node-scope` rows moved CEILING -> CLOSED in the same pass. A
re-pointed instrument that only ever prints a nicer number is not evidence, so each leg is broken three ways and
the row must follow the breakage. The tracked tree is never mutated: the runs copy
`rust/parity/ui-tier`, this `ui/` directory and the lane row file into a temp root and edit that.

Usage: python3 rust/parity/coverage-census-2026-12-05/ui/flip-ui-legs.py [WORKDIR]
Exit: 0 = every flip produced the expected state, 1 = at least one leg is soft.
"""
import json
import re
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

REPO = Path(__file__).resolve().parents[4]
EMIT_REL = "rust/parity/coverage-census-2026-12-05/ui/emit-ui-rows.py"
UI_REL = "rust/parity/coverage-census-2026-12-05/ui"
TIER = "2026-12-05-fdfffdad-ui"
CTRL = "2026-12-05-fdfffdad-raw"


def build(root):
    (root / "rust/tools").mkdir(parents=True, exist_ok=True)
    (root / "rust/parity").mkdir(parents=True, exist_ok=True)
    shutil.copytree(REPO / "rust/parity/ui-tier", root / "rust/parity/ui-tier")
    shutil.copytree(REPO / UI_REL.rsplit("/", 1)[0], root / "rust/parity/coverage-census-2026-12-05")
    shutil.copy(REPO / "rust/tools/ui-parity-harness.mjs", root / "rust/tools/")
    shutil.copy(REPO / "rust/tools/ui-parity-harness.test.mjs", root / "rust/tools/")
    return root


def state(root, row_id):
    # The copy's own emitter, because the instrument resolves `rust/parity/ui-tier` from its own location.
    out = subprocess.run([sys.executable, str(root / EMIT_REL), "--check", "--ledger",
                          str(root / "rust/parity/coverage-census-2026-12-05/ledger-rows.md")],
                         capture_output=True, text=True, cwd=root).stdout
    for line in out.splitlines():
        if line.startswith(f"| {row_id} "):
            return line.split("|")[2].strip(), line
    tally = [l for l in out.splitlines() if l.startswith("UI_TALLY")]
    return "ABSENT", (tally[0] if tally else "")


def patch(path, mutator):
    data = json.loads(path.read_text(encoding="utf8"))
    mutator(data)
    path.write_text(json.dumps(data), encoding="utf8")


def node_pins(root):
    out = subprocess.run(["node", "--test", str(root / "rust/tools/ui-parity-harness.test.mjs")],
                         capture_output=True, text=True, cwd=root).stdout
    m = re.search(r"ℹ fail (\d+)", out)
    red = re.findall(r"^\s*✖ (.+?) \(", out, re.M)
    return (m.group(1) if m else "?"), red


def main():
    root = Path(sys.argv[1]) if len(sys.argv) > 1 else Path(tempfile.mkdtemp(prefix="ui-flip-"))
    if not (root / "rust/parity/ui-tier").exists():
        build(root)
    ctrl_diff = root / f"rust/parity/ui-tier/{CTRL}/objects-diff.json"
    prim_diff = root / f"rust/parity/ui-tier/{TIER}/objects-diff.json"
    scope = root / f"{UI_REL}/node-scope-2026-12-06.json"
    welcome_ref = root / f"rust/parity/ui-tier/{TIER}/welcome-reference.json"
    welcome_port = root / f"rust/parity/ui-tier/{TIER}/welcome-nudge.json"
    pstat = root / f"rust/parity/ui-tier/{TIER}/surface-status.json"
    # Every capture the settle-stamp leg reads. The control run only holds `objects`, so the list comes from what
    # exists rather than from the scenario table - a missing file is not an unstamped capture.
    caps = [p for p in (root / f"rust/parity/ui-tier/{run}/{scen}-{side}.json"
                        for run in (TIER, CTRL)
                        for scen in ("objects", "password", "signin", "toast", "welcome")
                        for side in ("reference", "nudge")) if p.exists()]
    # EVERY side artifact under ui-tier, across every run dir: the settle-stamp leg picks whichever run names the
    # most waits, so a suite that only ever touched the two tracked runs could leave a stamped family in place and
    # read CLOSED no matter what it broke.
    allcaps = [p for p in sorted((root / "rust/parity/ui-tier").glob("*/*.json"))
               if p.stem.rsplit("-", 1)[-1] in ("reference", "nudge")
               and p.stem.rsplit("-", 1)[0] in ("objects", "password", "signin", "toast", "welcome")]
    named = {d: sum(1 for p in allcaps if p.parent.name == d and "appliedWaits" in json.loads(p.read_text("utf8")))
             for d in sorted({p.parent.name for p in allcaps})}
    STAMPED = next((d for d, n in sorted(named.items(), key=lambda kv: (-kv[1], kv[0])) if n), TIER)

    def strip_all():
        for p in allcaps:
            patch(p, lambda d: d.pop("appliedWaits", None))

    def stamp_run(run_dir, settle_val):
        for p in [q for q in allcaps if q.parent.name == run_dir]:
            patch(p, lambda d: d.update(appliedWaits={
                "postNavigationSettleMs": settle_val, "readyPollCeilingMs": 30000,
                "readyPollApplied": d.get("ready") not in (None, "not-required")}))

    pristine = {p: p.read_text(encoding="utf8") for p in
                (ctrl_diff, prim_diff, pstat, scope, welcome_ref, welcome_port, *caps, *allcaps)}
    results = []

    def expect(label, row_id, want, contains=""):
        got, line = state(root, row_id)
        ok = got == want and (contains in line if contains else True)
        results.append((label, want, got, ok))
        for p, text in pristine.items():
            p.write_text(text, encoding="utf8")

    expect("baseline UI-19", "UI-19", "CLOSED", "different PATH SETS")
    expect("baseline UI-18", "UI-18", "CLOSED", "head-node artifact")

    # 1. a shared path reports a different port value in the control run -> the reading is noise.
    def drift(d):
        for e in d["differences"]:
            if "container" in e["path"] and not e["path"].endswith("textLen"):
                e["nudge"] = 9999.5
                return
    patch(ctrl_diff, drift)
    expect("shared-path value drift", "UI-19", "OPEN-CAP", "report different values")

    # 2. capture mode made identical -> the extra paths have no flag to explain them. Both artifacts are given the
    #    same EXPLICIT stamp: the primary one has no `textLen` key at all (it predates the field), and the leg
    #    reads a missing stamp as unstated rather than as off, so only stating the same value on both sides is a
    #    same-mode reading.
    same_mode = lambda d: d["capture"].update({"nudge": {**d["capture"]["nudge"], "textLen": True},
                                               "reference": {**d["capture"]["reference"], "textLen": True}})
    patch(ctrl_diff, same_mode)
    patch(prim_diff, same_mode)
    expect("identical capture mode", "UI-19", "OPEN-CAP", "no flag difference")

    # 3. the port fingerprint itself moves -> the page is not reproducible.
    st = root / f"rust/parity/ui-tier/{CTRL}/surface-status.json"
    orig_status = st.read_text(encoding="utf8")
    patch(st, lambda d: d["objects"]["sides"]["nudge"].update(dom="deadbeef"))
    expect("port dom moved", "UI-19", "OPEN-CAP", "different DOM fingerprint")
    st.write_text(orig_status, encoding="utf8")

    # 4. the /welcome probe disappears -> the retired node rows must fall back to CEILING and the tier row vanish.
    patch(scope, lambda d: d.update(routes={}))
    got, _ = state(root, "UI-25")          # read BEFORE expect() restores the probe
    results.append(("probe removed (tier|head-scope)", "ABSENT", got, got == "ABSENT"))
    expect("probe removed (UI-18)", "UI-18", "CEILING", "no measured head/body split")

    # 5. artifacts stamp a body census, unequal -> the leg keys on the body count, not the prose.
    patch(welcome_ref, lambda d: d["capture"]["fingerprint"].update(bodyNodeCount=36, headNodeCount=41))
    patch(welcome_port, lambda d: d["capture"]["fingerprint"].update(bodyNodeCount=29, headNodeCount=4))
    expect("body census unequal", "UI-18", "OPEN-DOM", "36 reference body nodes vs 29")
    patch(welcome_ref, lambda d: d["capture"]["fingerprint"].update(bodyNodeCount=36, headNodeCount=41))
    patch(welcome_port, lambda d: d["capture"]["fingerprint"].update(bodyNodeCount=36, headNodeCount=41))
    expect("body census equal", "UI-18", "CLOSED", "stamps the body-scoped census")

    # 5b-5f. the wait stamp is what the row is judged on, and it is judged several ways: absent must NOT read as
    #        closed, present must name the pair, a flipped applied wait must reappear in the row BY NAME, and a
    #        stamped half that rendered nothing must be disclosed. `expect()` restores the pristine artifacts
    #        after every read, so each stamping has to be re-applied in the same pass as the leg it tests - and
    #        the leg must strip EVERY run dir, because the emitter's candidate is whichever dir names the most
    #        waits, so a stamped dir left outside the tracked pair would keep the row closed regardless.
    strip_all()
    patch(pstat, lambda d: d["objects"]["sides"]["nudge"].update(ready="TIMEOUT", settleMs=1500))
    expect("wait stamp consumed", "UI-26", "OPEN-EVIDENCE", "TIMEOUT x1")

    strip_all()
    expect("no wait stamp in artifacts", "UI-26", "OPEN-EVIDENCE", "carries an `appliedWaits` stamp")

    # Only a run covering the whole family can close the row.
    run_caps = [p for p in allcaps if p.parent.name == TIER]
    # 5d. coverage is judged on the family, not on what a run happened to capture: a run that stamped only the
    #     `objects` pair is fully stamped on its own two sides and must still read open.
    strip_all()
    for p in [q for q in run_caps if q.name.startswith("objects-")]:
        patch(p, lambda d: d.update(appliedWaits={"postNavigationSettleMs": 1200,
                                                 "readyPollCeilingMs": 30000, "readyPollApplied": True}))
    expect("partial run stays open", "UI-26", "OPEN-EVIDENCE", "names both waits on 2/10 sides")
    strip_all()
    stamp_run(TIER, 1200)
    expect(f"family covered and stamped ({len(run_caps)} sides)", "UI-26", "CLOSED",
           f"1200/30000 x{len(run_caps)}")
    strip_all()
    stamp_run(TIER, 7777)
    expect("flipped applied wait repeats by name", "UI-26", "CLOSED", f"7777/30000 x{len(run_caps)}")
    strip_all()
    stamp_run(TIER, 1200)
    patch(run_caps[0], lambda d: d.pop("appliedWaits"))
    expect("one stamp removed re-opens", "UI-26", "OPEN-EVIDENCE", f"{len(run_caps) - 1}/{len(run_caps)} sides")

    # 5g-5i. the degraded-side clause. The stamped run on the tracked tree has a port half whose readiness poll
    #        timed out with every selector missing, and the row has to say so: a capture that proves the WAIT ran
    #        while showing nothing rendered must not read as a clean family. Each flip changes the reading in a
    #        different direction, so the clause cannot be a literal the emitter prints either way.
    expect("degraded half disclosed", "UI-26", "CLOSED", "degraded sides 1: objects-nudge ready=TIMEOUT")
    strip_all()
    stamp_run(STAMPED, 1200)
    patch(Path(next(p for p in allcaps if p.parent.name == STAMPED and p.name == "objects-nudge.json")),
          lambda d: d.update(ready="ready",
                             selectors={k: {"found": True, "matchCount": 1}
                                        for k in (d.get("selectors") or {})}))
    expect("rendering the half drops the clause", "UI-26", "CLOSED", "degraded sides 0")
    strip_all()
    stamp_run(STAMPED, 1200)
    patch(Path(next(p for p in allcaps if p.parent.name == STAMPED and p.name == "toast-nudge.json")),
          lambda d: d.update(ready="TIMEOUT",
                             selectors={k: {"found": False, "matchCount": 0}
                                        for k in (d.get("selectors") or {})}))
    expect("a second degraded half is named by itself", "UI-26", "CLOSED", "; toast-nudge ready=TIMEOUT")

    # 6. the fingerprint pin: each half of the new field must be required.
    harness = root / "rust/tools/ui-parity-harness.mjs"
    orig_harness = harness.read_text(encoding="utf8")
    fails, red = node_pins(root)
    results.append(("node pins clean", "0", fails, fails == "0"))
    harness.write_text(orig_harness.replace(
        "bodyNodeCount: document.body ? document.body.querySelectorAll('*').length : 0,", "// flipped"),
        encoding="utf8")
    fails, red = node_pins(root)
    results.append(("page-side census deleted", "1", fails, fails == "1"
                    and any("capture script" in r for r in red)))
    harness.write_text(orig_harness.replace("bodyNodeCount: dom?.bodyNodeCount ?? null,", "// flipped"),
                       encoding="utf8")
    fails, red = node_pins(root)
    results.append(("pass-through deleted", "2", fails, fails == "2"))
    harness.write_text(orig_harness, encoding="utf8")
    fails, _ = node_pins(root)
    results.append(("node pins restored", "0", fails, fails == "0"))

    bad = [r for r in results if not r[3]]
    for label, want, got, ok in results:
        print(f"FLIP {label}: want={want} got={got} {'OK' if ok else 'SOFT'}")
    print(f"UI_FLIP_SUITE checks={len(results)} soft={len(bad)} workdir={root}")
    if len(sys.argv) > 1:
        for p, text in pristine.items():
            p.write_text(text, encoding="utf8")
    else:
        shutil.rmtree(root, ignore_errors=True)
    return 1 if bad else 0


sys.exit(main())
