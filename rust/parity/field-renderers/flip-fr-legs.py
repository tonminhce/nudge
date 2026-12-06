#!/usr/bin/env python3
"""Prove the FR legs read the tracked halves, not the prose that used to quote them.

Baseline is measured in the WORKTREE (the emitter resolves `git grep` anchors from its own repo root), then every
artifact flip runs against a COPY of `rust/parity/field-renderers` so no tracked half is mutated. The copy-root
runs have no `.git`, which is exactly what makes check E meaningful: it shows anchors are resolved by CONTENT on a
revision rather than remembered, by pointing the worktree emitter at the commit before the hide-list existed.

Usage: python3 rust/parity/field-renderers/flip-fr-legs.py [WORKDIR]
Exit: 0 = every flip produced the expected reading, 1 = at least one leg is soft.
"""
import json
import re
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

REPO = Path(__file__).resolve().parents[3]
FAM = "rust/parity/field-renderers"
CAP = f"{FAM}/capture-2026-12-06"
EMIT = f"{FAM}/emit-fr-rows.py"
CHECKS = []


def run(root, *args):
    return subprocess.run([sys.executable, str(root / EMIT), *args], capture_output=True,
                          text=True, cwd=str(root if root != REPO else REPO)).stdout


def cells(out, rid):
    for ln in out.splitlines():
        if ln.startswith(f"| {rid} "):
            c = [x.strip() for x in ln.strip().strip("|").split("|")]
            return c[1], ln
    return "ABSENT", ""


def expect(label, root, rid, want, contains="", *args):
    out = run(root, *args)
    got, line = cells(out, rid)
    ok = got == want and (contains in (line + out) if contains else True)
    CHECKS.append((label, want if not contains else f"{want}+[{contains[:38]}]",
                   got if ok or not contains else f"{got}/{contains[:24]}", ok, out))
    return out


def pristine_copy(root):
    shutil.rmtree(root / FAM, ignore_errors=True)
    shutil.copytree(REPO / FAM, root / FAM)
    return root


def patch_json(path, mut):
    d = json.loads(path.read_text(encoding="utf8"))
    mut(d)
    path.write_text(json.dumps(d), encoding="utf8")


def main():
    # Baseline, straight from the tracked tree.
    base = expect("baseline tally", REPO, "FR-1", "CLOSED", "unsurfaced", "--check")
    m = re.search(r"FR_TALLY rows=(\d+) CLOSED=(\d+) OPEN=(\d+) CEILING=(\d+)", base)
    CHECKS.append(("baseline rows=5/2/1/2", "5/2/1/2", "/".join(m.groups()) if m else "?",
                   bool(m) and m.groups() == ("5", "2", "1", "2"), base))
    a = re.search(r"FR_ANCHORS checked=(\d+) missing=(\d+)", base)
    CHECKS.append(("baseline anchors resolved", "0-missing", a.group(2) if a else "?",
                   bool(a) and a.group(2) == "0", base))
    CHECKS.append(("picker chrome counted separately", "chrome", "chrome" in base and "Customize fields" in base,
                   "Customize fields" in base, base))

    root = Path(sys.argv[1]) if len(sys.argv) > 1 else Path(tempfile.mkdtemp(prefix="fr-flip-"))
    root.mkdir(parents=True, exist_ok=True)
    pristine_copy(root)
    pp = root / f"{CAP}/addcol2/port/people/addcol.json"
    rp = root / f"{CAP}/agent/ref/agentTurns/addcol.json"
    port_rows = root / f"{CAP}/port-rows.json"
    ref_rows = root / f"{CAP}/ref-rows.json"
    led = root / f"{FAM}/ledger-rows.md"

    # A. surface a POSITION column on the port half -> the 'nothing is surfaced' closure must fall open.
    def surface(d):
        names = [r for r in json.loads(port_rows.read_text("utf8"))
                 if r["object"] == "people" and r.get("type") == "POSITION"]
        d["menu"]["rows"].append({"text": names[0]["label"] if names else "Position", "tag": "button",
                                  "attrs": {}})
    patch_json(pp, surface)
    expect("port surfaces a POSITION column", root, "FR-1", "OPEN", "", "--check")
    pristine_copy(root)

    # B. break the field-name equality between the halves -> 'unsurfaced ref==port' is no longer measured.
    def rename(d):
        for r in d:
            if r["object"] == "people" and r["name"] == "company":
                r["name"] = "companyRenamed"
                r["label"] = "Company Renamed"
    patch_json(port_rows, rename)
    expect("port field names diverge", root, "FR-2", "OPEN", "", "--check")
    pristine_copy(root)

    # C. give the reference a NUMERIC route -> the ceiling becomes an un-taken comparison, not a dead end.
    def serve(d):
        d["recon"]["triggerCount"] = 1
        d["menu"] = {"rows": [{"text": "Input Credits", "tag": "button", "attrs": {}}], "rowCount": 1}
    patch_json(rp, serve)
    expect("reference now serves NUMERIC", root, "FR-3", "OPEN", "available and has not been taken", "--check")
    pristine_copy(root)

    # D. seed a RATING field on the reference half -> the star-track ceiling is now comparable.
    def add_rating(d):
        d.append({"object": "people", "singular": "person", "name": "quality", "label": "Quality",
                  "type": "RATING", "isSystem": False, "isUIEditable": True, "isNullable": True})
    patch_json(ref_rows, add_rating)
    expect("reference holds a RATING field", root, "FR-4", "OPEN",
           "1 RATING fields in the field census", "--check")
    pristine_copy(root)

    # E. the write guard: a region whose marker pair is gone must refuse and report, never splice blind.
    txt = led.read_text(encoding="utf8")
    led.write_text(txt.replace("<!-- BEGIN census-fr-rows -->", "<!-- BEGIN census-fr-rows DELETED -->"),
                   encoding="utf8")
    out = run(root, "--write")
    CHECKS.append(("write refused without markers", "pairs=0/1",
                   "FR_BLOCK_UNMARKED=1" in out and "rows_not_written=5" in out,
                   "FR_BLOCK_UNMARKED=1" in out and "rows_not_written=5" in out, out))
    led.write_text(txt.replace("<!-- END census-fr-rows -->", "<!-- END census-fr-rows -->\n<!-- END census-fr-rows -->"),
                   encoding="utf8")
    out = run(root, "--write")
    CHECKS.append(("write refused on a doubled marker", "pairs=1/2",
                   "pairs=1/2" in out, "pairs=1/2" in out, out))
    pristine_copy(root)

    # F. anchors are resolved by content on a revision: run the worktree emitter against the commit BEFORE the
    #    hide-list literal existed and the row must say ANCHOR_MISSING instead of quoting a remembered line.
    old = subprocess.run(["git", "log", "-S", "HIDDEN_SYSTEM_FIELD_NAMES", "--format=%H", "--",
                          "rust/crates/front-app/src/record_index.rs"],
                         capture_output=True, text=True, cwd=str(REPO)).stdout.split()
    if old:
        rev = f"{old[-1]}^"
        out = run(REPO, "--check", "--rev", rev)
        CHECKS.append(("anchor gone on the older rev", "ANCHOR_MISSING",
                       "ANCHOR_MISSING" in out, "ANCHOR_MISSING" in out, out))
    else:
        CHECKS.append(("anchor gone on the older rev", "rev-found", "NO_LOG_HIT", False, ""))

    # G. a missing half is judged blind, and the instrument says so instead of keeping the verdict.
    (root / f"{CAP}/port-rows.json").unlink()
    out = run(root, "--check")
    rc = subprocess.run([sys.executable, str(root / EMIT), "--check"], capture_output=True,
                        text=True, cwd=str(root)).returncode
    CHECKS.append(("half deleted -> rc=3 and stamped", "rc3/missing=1",
                   rc == 3 and "missing_halves=1" in out, f"rc{rc}", out))
    pristine_copy(root)

    bad = [c for c in CHECKS if not c[3]]
    for label, want, got, ok, _ in CHECKS:
        print(f"FLIP {label}: want={want} got={got} {'OK' if ok else 'SOFT'}")
    print(f"FR_FLIP_SUITE checks={len(CHECKS)} soft={len(bad)} workdir={root}")
    if len(sys.argv) > 1:
        pristine_copy(root)
    else:
        shutil.rmtree(root, ignore_errors=True)
    return 1 if bad else 0


sys.exit(main())
