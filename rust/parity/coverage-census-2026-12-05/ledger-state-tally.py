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
        # Every id mentioned anywhere in the file, minus those with a countable row = heading-only finding.
        mentioned = set(ID_ANYWHERE.findall(text))
        heading_only = sorted(mentioned - ids_counted - {c[0] for c in uncounted_all})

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
                    if set(ID_ANYWHERE.findall(body(s))) - ids_counted_all]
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
