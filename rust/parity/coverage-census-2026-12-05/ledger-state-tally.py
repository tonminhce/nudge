#!/usr/bin/env python3
"""Counts the coverage-census tier's OWN ledger file against the same state grammar the batch uses.

Why this exists: the census findings were written as prose under headings. The batch tally
(rust/parity/frontui/block-state-tally.py) only counts `| ID | STATE |` table rows, so a finding that
lives in a heading is invisible to a gate - it cannot go red, so it can regress silently. This script
answers, per heading, whether the finding under it is countable, and which ids appear only in a heading.

Vocabulary is copied from the tracked instrument so the two numbers are comparable, NOT re-invented:
  STATE_ROW id class  : (FU|CC|UI|MO|PR|KS|DB|A)-<digits>[a-z]?
  state cell          : OPEN | OPEN-<UPPER> | CLOSED | CEILING
Anything else in the state cell (SPLIT, REFAMED, ORDER-DIVERGENT, PARTIAL) is NOT counted - that is the
`UNCOUNTED_STATE_CELLS` line this script prints, and it is the bug this script exists to catch.

Usage:
  python3 rust/parity/coverage-census-2026-12-05/ledger-state-tally.py            # worktree file
  LEDGER_PATH=<file> python3 .../ledger-state-tally.py <rev>                      # a committed version
"""
import collections
import os
import re
import subprocess
import sys
from pathlib import Path

PATH = os.environ.get(
    "LEDGER_PATH", "rust/parity/coverage-census-2026-12-05/ledger-rows.md"
)
HEADING = re.compile(r"^(#{2,4}) (.*)$")
ID_ROW = re.compile(
    r"^\|\s*((?:FU|CC|UI|MO|PR|KS|DB|A)-[0-9]+[a-z]?)\s*\|\s*([^|]*?)\s*\|", re.MULTILINE
)
# STRICT: the whole state cell must be one vocabulary token. A lenient prefix match let
# `OPEN (systematic)` and `CLOSED — premise correction (…)` read as counted rows here while a batch
# counter grepping `| ID | OPEN |` never saw them at all - the exact failure this instrument exists to
# catch, reproduced inside the instrument. Prefix-only cells are now reported separately.
COUNTABLE = re.compile(r"^(OPEN(?:-[A-Z]+)?|CLOSED|CEILING)$")
COUNTABLE_LENIENT = re.compile(r"^(OPEN(?:-[A-Z]+)?|CLOSED|CEILING)\b")
ID_ANYWHERE = re.compile(r"\b((?:CC|KS|MO|PR|UI|FU|DB|A)-[0-9]+[a-z]?)\b")

# Id families whose ROWS live in another lane's tracked source, referenced here by cross-reference only.
# Without this the moment a row in this file points at another lane's id, the tally reads that pointer as an
# unscored finding in THIS file - which is the opposite of what a pointer is for. Resolution is still an
# assertion: the target file must exist and must carry a countable state row for that exact id, so a stale
# cross-reference (a row renamed, deleted, or left with a prose state cell) still goes red here.
CENSUS_SOURCE = Path("rust/parity/coverage-census-2026-12-05/ledger-rows.md")
FRONTUI_SOURCE = Path("rust/parity/frontui/2026-12-05-ledger-rows.md")
EXTERNAL = {p.strip(): Path(t.strip()) for p, _, t in
            (pair.partition("=") for pair in os.environ.get("EXTERNAL_LEDGERS", "").split(",") if "=" in pair)} \
    or {"FU": FRONTUI_SOURCE, "CC": CENSUS_SOURCE}


def resolve_target(prefix):
    """The tracked file that owns `prefix`, or None if it is not on disk."""
    here = Path(__file__).resolve().parents[3]              # the file is rust/parity/<dir>/ -> repo root
    return next((p for p in (EXTERNAL[prefix], here / EXTERNAL[prefix]) if p.exists()), None)


def external_prefixes():
    """Prefixes whose rows live in ANOTHER file than the one being tallied.

    The default map is symmetric (`CC` -> this census source, `FU` -> the front-ui source) so either lane can
    run the same instrument. But a prefix owned by the file currently under the lens must drop out entirely:
    counting it would mark a prose-padded row as "resolved externally" and hide the defect this tally exists to
    print, and it also made the prose tally read ids that were never compared as if they had been.
    """
    out = set()
    for prefix in EXTERNAL:
        target = resolve_target(prefix)
        if target is None or target.resolve() != Path(PATH).resolve():
            out.add(prefix)
    return out


def resolve_external(mentioned, prefixes):
    """(resolved, unresolved, missing_targets) for ids whose rows belong to another lane's file."""
    resolved, unresolved, missing = [], [], set()
    by_prefix = collections.defaultdict(list)
    for ident in mentioned:
        for prefix in prefixes:
            if ident.startswith(prefix + "-"):
                by_prefix[prefix].append(ident)
    for prefix, ids in by_prefix.items():
        target = resolve_target(prefix)
        if target is None:
            missing.add(str(EXTERNAL[prefix]))
            unresolved += sorted(ids)
            continue
        other = ID_ROW.findall(target.read_text(encoding="utf8"))
        have = {i for i, s in other if COUNTABLE.match(s)}
        resolved += sorted(set(ids) & have)
        unresolved += sorted(set(ids) - have)
    return sorted(resolved), sorted(unresolved), sorted(missing)


def load(rev):
    if rev in ("WORKTREE", "HEAD_WORKTREE"):
        return open(PATH, encoding="utf8").read()
    return subprocess.run(["git", "show", f"{rev}:{PATH}"], capture_output=True,
                          text=True, check=True).stdout


def main():
    revs = sys.argv[1:] or ["WORKTREE"]
    for rev in revs:
        text = load(rev)
        lines = text.splitlines()
        sections = []          # (heading_line_no, heading_text, [ids with countable state], [ids uncounted])
        padded = []            # cells that begin with a vocabulary token but are not exactly one
        current = None
        for i, line in enumerate(lines, 1):
            h = HEADING.match(line)
            if h:
                current = {"line": i, "text": h.group(2).strip(), "counted": [], "uncounted": []}
                sections.append(current)
                continue
            if current is None:
                current = {"line": 0, "text": "(preamble before first heading)",
                           "counted": [], "uncounted": []}
                sections.append(current)
            m = ID_ROW.match(line)
            if m:
                ident, state = m.group(1), m.group(2)
                if COUNTABLE.match(state):
                    current["counted"].append((ident, state.split()[0]))
                else:
                    if COUNTABLE_LENIENT.match(state):
                        padded.append((ident, state[:40]))
                    current["uncounted"].append((ident, state[:28]))

        counted_all = [c for s in sections for c in s["counted"]]
        uncounted_all = [c for s in sections for c in s["uncounted"]]
        ids_counted = {c[0] for c in counted_all}
        # Every id mentioned anywhere in the file, minus those with a row HERE or a RESOLVED row THERE.
        mentioned = set(ID_ANYWHERE.findall(text))
        # Two different things call an id's name: a ROW pointing at another lane's row (a dependency - breaks
        # if the target row vanishes), and PROSE listing another lane's ids (a report about their file). Only
        # the first is a pointer this ledger depends on; the second must not inflate this file's gap count, or
        # simply *naming* another lane's broken rows reads as an unscored finding here.
        ext_prefixes = tuple(sorted(external_prefixes()))
        row_text = "\n".join(l for l in lines if ID_ROW.match(l))
        pointed = {i for i in set(ID_ANYWHERE.findall(row_text)) if i.startswith(ext_prefixes)} - ids_counted
        prose_ext = {i for i in mentioned if i.startswith(ext_prefixes)} - pointed
        ext_resolved, ext_unresolved, ext_missing = resolve_external(pointed, ext_prefixes)
        prose_resolved, prose_unresolved, _ = resolve_external(prose_ext, ext_prefixes)
        all_ext = {i for i in mentioned if i.startswith(ext_prefixes)}
        heading_only = sorted(mentioned - ids_counted - {c[0] for c in uncounted_all} - all_ext)
        if pointed or prose_ext or ext_missing:
            print(f"EXTERNAL_POINTERS={len(pointed)} POINTER_RESOLVED={len(ext_resolved)} "
                  f"POINTER_UNRESOLVED={len(ext_unresolved)} " + " ".join(ext_unresolved))
            print(f"EXTERNAL_PROSE_MENTIONS={len(prose_ext)} PROSE_RESOLVED={len(prose_resolved)} "
                  f"PROSE_UNCOUNTABLE_THERE={len(prose_unresolved)} " + " ".join(prose_unresolved))
            for t in ext_missing:
                print(f"EXTERNAL_TARGET_MISSING={t}")

        tally = collections.Counter(c[1] for c in counted_all)
        empty = [s for s in sections if not s["counted"] and not s["uncounted"]]
        print(f"=== REV={rev} file={PATH} lines={len(lines)} headings={len(sections)}")
        print(f"STATE_ROWS={len(counted_all)} {dict(tally)}")
        print(f"UNCOUNTED_STATE_CELLS={len(uncounted_all)} " +
              ", ".join(f"{i}:{s}" for i, s in uncounted_all))
        print(f"PROSE_PADDED_CELLS={len(padded)} " +
              ", ".join(f"{i}:{s}" for i, s in padded))
        print(f"HEADINGS_TOTAL={len(sections)} HEADINGS_WITH_NO_STATE_ROW={len(empty)}")
        # A heading with no row under it is only a gap if it states a finding that has no row ANYWHERE.
        # Rows are attributed to their nearest preceding heading, so a tier heading whose divergences are
        # scored in the consolidated table reads empty - that is layout, not an unscored finding.
        ids_counted_all = {c[0] for c in counted_all} | {c[0] for c in uncounted_all}
        starts = [s["line"] for s in sections] + [len(lines) + 1]

        def body(s):
            j = starts.index(s["line"])
            return "\n".join(lines[s["line"]:starts[j + 1] - 1])

        narrative = [s for s in empty if not set(ID_ANYWHERE.findall(body(s)))]
        unscored = [s for s in empty
                    if set(ID_ANYWHERE.findall(body(s))) - ids_counted_all - all_ext]
        print(f"NARRATIVE_HEADINGS={len(narrative)} " +
              ", ".join(f"L{s['line']}:{s['text'][:40]}" for s in narrative))
        print(f"HEADINGS_WITH_AN_ID_THAT_HAS_NO_ROW={len(unscored)} " +
              ", ".join(f"L{s['line']}:{s['text'][:40]}" for s in unscored))
        for s in empty:
            print(f"  HEADING_LINE_{s['line']} :: {s['text'][:96]}")
        print(f"IDS_WITHOUT_COUNTABLE_ROW={len(heading_only)} {' '.join(heading_only[:40])}")
        print(f"ID_ROW_DUPLICATES=" +
              ", ".join(f"{k}x{v}" for k, v in
                        collections.Counter(c[0] for c in counted_all + uncounted_all).items() if v > 1))


main()
