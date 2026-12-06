#!/usr/bin/env python3
"""CC instrument: prove the census tier's own rows still carry the evidence they cite, offline.

Why this file exists: the nine family legs (KS/MO/PR/FO/UI/DB/WF/AI/AB) each re-measure their tier from a
tracked capture, and their rows live inside machine-written `census-*-rows` spans. The CC family does not:
its rows are the census findings themselves, they sit in narrative tables OUTSIDE every marker span, and
nothing re-reads them - so a CC row keeps publishing its state after the artifact it quotes stops existing.
Measured instance, 2026-12-06: CC-34 quoted `rust/crates/server/src/workflow/template.rs:96`. No file at
that path has ever been in the tree - the resolver is `workflow/variable/template.rs`, and the tracked
capture `workflow/handlebars/port-source.json` names it correctly. The row read `CEILING`, so nothing in the
batch noticed.

What this leg decides (and what it deliberately does not):

  * DECISIVE - a citation this ledger can be held to. A backticked `rust/...` path must exist in the tree,
    and a `rust/....rs:N` anchor must point at a line that exists and is not blank. When a row scored CLOSED
    loses that evidence, this run cannot support its closure, so it measures `OPEN-EVIDENCE` and the shared
    contract returns rc 1 (a closed item whose proof vanished is not closed). An OPEN/CEILING row with dead
    evidence is stamped, not flipped: its state already says the work is unfinished.
  * REPORTED ONLY - bare capture filenames quoted without a `rust/` prefix (they are relative to whoever
    wrote them), upstream reference paths (`twenty/...`, which are not in this tree), and rows quoting no
    artifact at all (owner/decision rows - a CEILING that waits on a decision has nothing on disk to rot).
  * NEVER - this leg does not re-derive a CC row's parity verdict; that belongs to the family that measured
    it. It looks a row's cited `FO-`/`DB-`/`UI-` ids up in the tracked `*-rows.json` and prints a
    contradiction count for a CLOSED parent whose cited child now reads open, which is a real signal but not
    a failure: a closed row legitimately points at its own open split halves (CC-5 -> CC-27/CC-28).

This leg writes no ledger region. The CC tables stay narrative on purpose: moving 35 hand rows into a machine
span would strip the prose that explains how each was measured, which is the failure the region writer
already caused once (`f79d6ef4`). The batch reads `CC_REGION_VERIFY_ONLY=1` for that.

Exit contract (shared with every other family leg, ../parity_row_contract.py): 0 = no closed row lost its
proof, 1 = at least one did, 2 = the ledger could not be read. `--check` only suppresses the JSON artifact.

Usage: python3 rust/parity/coverage-census-2026-12-05/census/emit-cc-rows.py [--json <out>] [--check]
                                                                            [--ledger <path>]
"""
import datetime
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
if "--ledger" in sys.argv:  # author-only: prove rc 1 is reachable without editing the published ledger
    LEDGER = Path(sys.argv[sys.argv.index("--ledger") + 1])
CAPTURE_ROOT = REPO / "rust/parity/coverage-census-2026-12-05"
FRONTUI_LEDGER = REPO / "rust/parity/frontui/2026-12-05-ledger-rows.md"
FAMILY_DIRS = {"KS": "hotkeys", "MO": "motion", "PR": "permissions", "FO": "field-order", "UI": "ui",
               "DB": "backend", "WF": "workflow", "AI": "mcp-ai", "AB": "app-behavior"}

CC_ROW = re.compile(r"^\|\s*(CC-[0-9]+[a-z]?)\s*\|\s*([A-Z][A-Z-]*)\s*\|")
BACKTICK = re.compile(r"`([^`\n]+)`")
CITED_ID = re.compile(r"\b((?:KS|MO|PR|FO|UI|DB|WF|AI|AB|FU)-[0-9]+[a-z]?)\b")
PLACEHOLDER = re.compile(r"[*<>%$]|\.\.\.")  # a pattern or an elision, not a path
QUERY_WORDS = ("http://", "https://", "query ", "mutation ", "subscription ", "fragment ", "@")
EXT = (".rs", ".py", ".sh", ".json", ".md", ".sql", ".css", ".mjs", ".txt", ".yaml", ".yml", ".toml")
ANCHOR = re.compile(r"^(.*?\.(?:rs|py|sh|json|md|sql|css|mjs|txt|yaml|yml|toml))(?::(\d+))?$")


def brace_expand(token):
    """`cc-{port,ref}-schema-metadata.json` -> the two concrete paths a row could have meant."""
    m = re.match(r"^(.*)\{([^{}]*)\}(.*)$", token)
    if not m:
        return [token]
    head, opts, tail = m.groups()
    return [c for opt in opts.split(",") for c in brace_expand(head + opt.strip() + tail)]


def line_state(path, number):
    """(exists, in_range, non_blank) for `path:number`; a path with no line only needs to exist."""
    try:
        text = path.read_text(encoding="utf8", errors="replace")
    except OSError:
        return False, False, False
    if number is None:
        return True, True, True
    lines = text.splitlines()
    if number > len(lines):
        return True, False, False
    return True, True, bool(lines[number - 1].strip())


def capture_index():
    """{basename: relpath} under the census dir, so a bare quoted artifact name can still be resolved."""
    index = {}
    for root, dirs, files in os.walk(CAPTURE_ROOT):
        dirs[:] = [d for d in dirs if d != "__pycache__"]
        for name in files:
            if name.endswith(EXT):
                index.setdefault(name, os.path.relpath(os.path.join(root, name), REPO))
    return index


def published_family_rows():
    """{row_id: state} from every tracked `<fam>-rows.json`, plus the front-ui ledger's FU rows."""
    out = {}
    for prefix, dirname in FAMILY_DIRS.items():
        art = CAPTURE_ROOT / dirname / (prefix.lower() + "-rows.json")
        if not art.is_file():
            continue
        try:
            data = json.load(open(art, encoding="utf8"))
        except (OSError, ValueError):
            continue
        for row in (data.get("rows") if isinstance(data, dict) else data) or []:
            if isinstance(row, dict) and row.get("id"):
                out[str(row["id"]).split()[0]] = str(row.get("state") or "")
    if FRONTUI_LEDGER.is_file():
        for line in FRONTUI_LEDGER.read_text(encoding="utf8").splitlines():
            m = contract.STATE_CELL.match(line)
            if m:
                out.setdefault(m.group(1), m.group(2))
    return out


def citations(line, index):
    """(anchors, nonlocal, bare) for the backticked artifact names a row quotes."""
    anchors, nonlocal_cites, bare = [], [], []
    for token in BACKTICK.findall(line):
        if token.startswith(QUERY_WORDS) or PLACEHOLDER.search(token) or not any(c.isalnum() for c in token):
            continue
        m = ANCHOR.match(token.strip().strip(".,;:"))
        if not m:
            continue
        path, number = m.group(1), int(m.group(2)) if m.group(2) else None
        if not path.startswith("rust/"):
            if "/" in path:
                nonlocal_cites.append(path)  # the reference implementation's tree, not this one
                continue
            found = index.get(os.path.basename(path))
            if found:
                anchors.append((found, None, *line_state(REPO / found, None)))
            else:
                bare.append(path)
            continue
        for cand in brace_expand(path):
            anchors.append((cand, number, *line_state(REPO / cand, number)))
    return anchors, nonlocal_cites, bare


def main():
    out_json = sys.argv[sys.argv.index("--json") + 1] if "--json" in sys.argv else None
    check = "--check" in sys.argv
    try:
        text = LEDGER.read_text(encoding="utf8")
    except OSError as exc:
        print(f"CC_LEG_BROKEN={type(exc).__name__} - the ledger could not be read, so nothing can be judged")
        return 2
    rows = [(m.group(1), m.group(2), line) for line in text.splitlines() if (m := CC_ROW.match(line))]
    if not rows:
        print("CC_LEG_BROKEN=no CC rows in this ledger - a CC leg with nothing to score is a wiring defect, "
              "not a clean tier")
        return 2
    measured = published_family_rows()
    index = capture_index()
    dead, anchors_total, narrative, nonlocal_all, contradictions = [], 0, 0, [], []
    bare_all, cited_all, cited_unresolved = [], set(), set()
    dead_by_row = {}
    for ident, state, line in rows:
        anchors, nonlocal_cites, bare = citations(line, index)
        anchors_total += len(anchors)
        bare_all += [f"{ident}:{b}" for b in bare]
        nonlocal_all += nonlocal_cites
        def name(a, n):
            return f"{a}:{n}" if n else a
        bad = [name(a, n) for a, n, ok, _inr, _nb in anchors if not ok]
        bad += [f"{name(a, n)} (past EOF)" for a, n, _ok, inr, _nb in anchors if n and not inr]
        bad += [f"{name(a, n)} (blank line)" for a, n, _ok, inr, nb in anchors if n and inr and not nb]
        if not anchors:
            narrative += 1
        if bad:
            dead += bad
            dead_by_row[ident] = bad
            if state == "CLOSED":
                # The closure is no longer supported by anything on disk: re-anchor the row or re-open it.
                print(f"CC_DEAD_PROOF {ident}: ledger CLOSED, {len(bad)} unresolvable citation(s) -> measured "
                      f"OPEN-EVIDENCE - {'; '.join(bad[:3])}")
        cited = {c for c in CITED_ID.findall(line)} - {ident}
        cited_all |= cited
        cited_unresolved |= {c for c in cited if c not in measured}
        for c in cited:
            if state == "CLOSED" and measured.get(c, "").startswith("OPEN"):
                contradictions.append(f"{ident}(CLOSED) cites {c}({measured[c]})")
    measured_states = {i: ("OPEN-EVIDENCE" if s == "CLOSED" and i in dead_by_row else s) for i, s, _ in rows}
    tracked = contract.tracked_states(text, "CC")
    rc, mv_line, _detail = contract.verdict(tracked, measured_states, "CC")
    print(mv_line + f" tracked_rows={len(tracked)} measured_rows={len(measured_states)}")
    print(f"CC_TALLY rows={len(rows)} CLOSED={sum(1 for _, s, _ in rows if s == 'CLOSED')} "
          f"OPEN={sum(1 for _, s, _ in rows if s.startswith('OPEN'))} "
          f"CEILING={sum(1 for _, s, _ in rows if s == 'CEILING')} "
          f"anchors_checked={anchors_total} dead={len(dead)} narrative_rows_no_artifact={narrative} "
          f'rows_with_dead_evidence={len(dead_by_row) or "(none)"}')
    print(f"CC_XCHECK ids_published_by_family_legs={len(measured)} ids_cited={len(cited_all)} "
          f'ids_unresolved={len(cited_unresolved)} ({" ".join(sorted(cited_unresolved)[:8]) or "none"}) '
          f'bare_unmatched={len(set(bare_all))} '
          f'nonlocal_paths_reported={len(set(nonlocal_all))}')
    print(f"CC_SELFCONTRADICTION={len(contradictions)} " + " ".join(contradictions[:8]))
    print(f"CC_REGION_VERIFY_ONLY=1 rows_not_written - the CC tables stay narrative (no census-cc-rows span), "
          f"so this leg judges evidence resolution only")
    if out_json and not check:
        json.dump({"ledger": str(LEDGER.relative_to(REPO)) if LEDGER.is_relative_to(REPO) else str(LEDGER),
                   "rows": [{"id": i, "state_ledger": s, "state_measured": measured_states[i]}
                            for i, s, _ in rows],
                   "dead_proofs": dead, "rows_with_dead_evidence": dead_by_row,
                   "ids_cited": sorted(cited_all), "ids_unresolved": sorted(cited_unresolved),
                   "narrative_rows": narrative, "anchors_checked": anchors_total,
                   "capturedAt": datetime.datetime.utcnow().strftime("%Y-%m-%dT%H:%M:%SZ")},
                  open(out_json, "w", encoding="utf8"), indent=2)
    return rc


sys.exit(main())
