#!/usr/bin/env python3
"""Prove the FO legs read their inputs, against a THROWAWAY copy that never touches the tracked halves.

Why a copy and not the worktree: the previous suite (`/tmp/fo-flip2.sh`) edited the tracked
`{ref,port}-field-order.json` in place and restored them by snapshot. An interrupted run therefore left a
faked capture stamp committed as evidence, and the "restored_identical" stamp was a promise about a process
that had to finish. Here the tracked tree is only ever READ.

The freshness leg (FO-17) is the interesting one because its authority is `git log -L` on the authored const
spans, so the flip has to move a COMMIT DATE rather than a JSON field. The copy is a real git repo with one
commit whose date the suite controls: past = the tracked reading (halves newer than the authored change),
future = stale. The negative control (halves dated after a future commit) proves the leg cannot invent
staleness.

Usage: python3 rust/parity/coverage-census-2026-12-05/field-order/flip-fo-legs.py [WORKDIR]
Exit: 0 = every flip produced the expected reading, 1 = at least one leg is soft.
"""
import datetime
import json
import re
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

REPO = Path(__file__).resolve().parents[4]
FO = "rust/parity/coverage-census-2026-12-05/field-order"
CONTRACT = "rust/parity/coverage-census-2026-12-05/parity_row_contract.py"
LEDGER = "rust/parity/coverage-census-2026-12-05/ledger-rows.md"
SEL = "rust/crates/server/src/metadata/api/selection.rs"
OPK = "rust/crates/server/src/metadata/api/operation_kind.rs"
EMIT = f"{FO}/emit-field-order-rows.py"
PAST = "2026-02-01T00:00:00 +0000"     # before the tracked halves (2026-12-06T14:19:44Z)
FUTURE = "2027-02-01T00:00:00 +0000"   # after them
CHECKS = []
TRACKED_SUM = ""


def sh(*args, cwd, env=None):
    e = dict(subprocess.os.environ)
    e.update(env or {})
    return subprocess.run(args, capture_output=True, text=True, cwd=str(cwd), env=e)


def read_art(root, side):
    p = root / f"{FO}/{side}-field-order.json"
    return p, json.loads(p.read_text(encoding="utf8"))


def write_art(path, data):
    path.write_text(json.dumps(data, indent=1), encoding="utf8")


def build(root):
    if root.exists():
        shutil.rmtree(root)
    (root / "rust/tools").mkdir(parents=True, exist_ok=True)
    shutil.copytree(REPO / FO, root / FO, ignore=shutil.ignore_patterns("__pycache__"))
    shutil.copy(REPO / CONTRACT, root / CONTRACT)
    shutil.copy(REPO / LEDGER, root / LEDGER)
    for rel in (SEL, OPK):
        (root / rel).parent.mkdir(parents=True, exist_ok=True)
        shutil.copy(REPO / rel, root / rel)
    sh("git", "init", "-q", cwd=root)
    sh("git", "-c", "user.name=flip", "-c", "user.email=flip@local", "add", "-A", cwd=root)
    commit(root, PAST)
    return root


def commit(root, date, amend=False):
    args = ["git", "-c", "user.name=flip", "-c", "user.email=flip@local", "commit", "-q",
            "--allow-empty"] + (["--amend", "--no-edit"] if amend else ["-m", "authored field lists"])
    sh(*args, cwd=root, env={"GIT_AUTHOR_DATE": date, "GIT_COMMITTER_DATE": date})


def run(root):
    p = subprocess.run([sys.executable, str(root / EMIT), "--check"], capture_output=True,
                       text=True, cwd=str(root))
    return p.stdout, p.returncode


def state(out, rid):
    for ln in out.splitlines():
        if ln.startswith(f"| {rid} "):
            return [c.strip() for c in ln.strip().strip("|").split("|")][1]
    return "ABSENT"


def check(label, root, want_state=None, want_in="", want_rc=None, rid=""):
    out, rc = run(root)
    st = state(out, rid) if rid else None
    ok = ((want_state is None or st == want_state)
          and (not want_in or want_in in out)
          and (want_rc is None or rc == want_rc))
    CHECKS.append((label, f"{rid or ''}{'=' if rid and want_state else ''}{want_state or ''}"
                          f"{' +' + want_in[:34] if want_in else ''}{' rc' + str(want_rc) if want_rc is not None else ''}",
                   f"{rid + '=' + st if rid else ''}{' rc' + str(rc)}", ok, out))


def main():
    global TRACKED_SUM
    TRACKED_SUM = subprocess.run(["cksum", str(REPO / f"{FO}/ref-field-order.json"),
                                  str(REPO / f"{FO}/port-field-order.json")],
                                 capture_output=True, text=True).stdout
    root = Path(sys.argv[1]) if len(sys.argv) > 1 else Path(tempfile.mkdtemp(prefix="fo-flip-"))

    build(root)
    check("baseline", root, want_state="CLOSED", want_in="FO_TALLY rows=17", want_rc=0, rid="FO-15")
    check("baseline freshness", root, want_state="CLOSED", want_in="halves_stale=0", want_rc=0, rid="FO-17")
    check("baseline root counts", root, want_state="CLOSED", want_in="root_path_sort_sites=1",
          want_rc=0, rid="FO-16")

    # A. the capture window: the leg's own variable is the distance between the two stamps.
    p, art = read_art(root, "port")
    art["capturedAt"] = "2026-12-06T14:29:47Z"
    write_art(p, art)
    check("window +600s", root, want_state="OPEN", want_in="closed_to_open=1", want_rc=1, rid="FO-15")
    build(root)

    # B. the deprecation asymmetry: one extra root field on one side only.
    p, art = read_art(root, "ref")
    art["rootFieldCounts"]["Mutation"]["withDeprecated"] += 1
    write_art(p, art)
    check("root field count moves", root, want_state="OPEN", want_rc=1, rid="FO-16")
    build(root)

    # C1. the authored arrays moved AFTER the capture -> the reading is of a superseded tree.
    commit(root, FUTURE, amend=True)
    # The leg reports a stale capture as OPEN-EVIDENCE, not OPEN: the order verdict is not disputed, the
    # freshness of the evidence is. Both must differ from the closed reading for the flip to be real.
    check("authored change newer than halves", root, want_state="OPEN-EVIDENCE",
          want_in="halves_stale=1", want_rc=1, rid="FO-17")
    # C2. negative control: the same future commit, but halves taken after it -> must NOT be stale.
    for side in ("ref", "port"):
        p, art = read_art(root, side)
        art["capturedAt"] = "2027-06-01T00:00:00Z"
        write_art(p, art)
    check("future halves, future commit", root, want_state="CLOSED", want_in="halves_stale=0",
          want_rc=0, rid="FO-17")
    build(root)

    # D. a missing half is not a verdict.
    (root / f"{FO}/port-field-order.json").unlink()
    check("port half deleted", root, want_in="FO_LEG_BROKEN=port-field-order.json absent", want_rc=2)
    build(root)

    # G. the root mechanism claim must follow the tree: unhook the authored declaration table and the row has
    #    to stop crediting the reorder with the answer.
    ok_path = root / OPK
    s2 = ok_path.read_text(encoding="utf8")
    assert "let authored = root_declaration_order(kind);" in s2, "root authored call moved - update the flip"
    ok_path.write_text(s2.replace("let authored = root_declaration_order(kind);",
                                  'let authored: &[&static str] = &[]; // flipped'), encoding="utf8")
    check("authored root table unhooked", root, want_in="root_authored_table=0")
    check("root note follows the tree", root, want_in="consults no authored declaration table", rid="FO-4")
    build(root)

    # E/F. the source projections must be live reads, not remembered counts.
    ok_path = root / OPK
    s = ok_path.read_text(encoding="utf8")
    ok_path.write_text(s.replace("served.sort_unstable();", "// flipped"), encoding="utf8")
    check("root sort removed from source", root, want_in="root_path_sort_sites=0")
    build(root)
    sel = root / SEL
    s = sel.read_text(encoding="utf8")
    i = s.find("fn type_fields_answer")
    j = s.find("{", i)
    sel.write_text(s[:j + 1] + "\n        list.sort_unstable(); // flipped" + s[j + 1:], encoding="utf8")
    check("sort injected on the field path", root, want_in="field_path_sort_sites=1")
    build(root)

    after = subprocess.run(["cksum", str(REPO / f"{FO}/ref-field-order.json"),
                            str(REPO / f"{FO}/port-field-order.json")],
                           capture_output=True, text=True).stdout
    bad = [c for c in CHECKS if not c[3]]
    for label, want, got, ok, _ in CHECKS:
        print(f"FLIP {label}: want={want} got={got} {'OK' if ok else 'SOFT'}")
    print(f"FO_FLIP_SUITE checks={len(CHECKS)} soft={len(bad)} "
          f"tracked_halves_untouched={int(TRACKED_SUM == after)} workdir={root}")
    if len(sys.argv) <= 1:
        shutil.rmtree(root, ignore_errors=True)
    return 1 if bad else 0


sys.exit(main())
