#!/usr/bin/env python3
"""Counts state markers per GENERATED block of a ledger file, and separates real state cells from prose.

Two counts are printed per block because they mean different things and only one is decisive:

  STATE_ROWS  matches `| ID | STATE |` — a state written in the state column of an id-bearing table row.
              This is the countable form; a tally over it can be diffed between batches.
  PROSE_TOKENS / WORDS — bare OPEN/CLOSED/CEILING words anywhere in the block, which includes the prose that
              explains a row. Prose inflates this number, so it must never be quoted as coverage. Measured:
              a backticked marker name inside a sentence added one to its own block's count.

Usage: python3 block-state-tally.py [rev ...]   (default: origin/main)
       WORKTREE counts the file as it sits on disk; PATH=<file> overrides which file is read.
"""
import os
import re
import subprocess
import sys

PATH = os.environ.get("LEDGER_PATH", "rust/UI_PARITY.md")
BLOCK_START = re.compile(r"^<!-- BEGIN GENERATED ([a-z0-9-]+) -->")
BLOCK_END = re.compile(r"^<!-- END GENERATED")
STATE_ROW = re.compile(
    r"^\|\s*((?:FU|CC|UI|MO|PR|KS|DB|A)-[0-9]+[a-z]?)\s*\|\s*(OPEN(?:-[A-Z]+)?|CLOSED|CEILING)\b",
    re.MULTILINE,
)
WORD = re.compile(r"\b(OPEN|CLOSED|CEILING)\b")

revs = sys.argv[1:] or ["origin/main"]
for rev in revs:
    shown = rev if ":" in rev or rev in ("WORKTREE", "HEAD") else rev
    if rev == "WORKTREE":
        text = open(PATH, encoding="utf-8").read()
    else:
        text = subprocess.run(
            ["git", "show", f"{rev}:{PATH}"], capture_output=True, text=True, check=True
        ).stdout
    lines = text.splitlines()
    print(f"=== REV={shown} file={PATH} lines={len(lines)}")
    blocks = {}
    order = []
    current = None
    for line in lines:
        m = BLOCK_START.match(line)
        if m:
            current = m.group(1)
            blocks[current] = []
            order.append(current)
            continue
        if BLOCK_END.match(line):
            current = None
            continue
        if current is not None:
            blocks[current].append(line)
    if not order:
        # A lane source file has no marker pair of its own — it BECOMES a block at splice time. Counting its
        # rows before the splice is the only way to know whether the grammar is actually state-countable.
        blocks["(whole file)"] = lines
        order = ["(whole file)"]
    for name in order:
        body = blocks[name]
        joined = "\n".join(body)
        states = STATE_ROW.findall(joined)
        counts = {}
        for _cid, state in states:
            counts[state] = counts.get(state, 0) + 1
        table_rows = len([l for l in body if l.startswith("| ")])
        state_line = " ".join(f"{k}={v}" for k, v in sorted(counts.items())) or "none"
        print(
            f"BLOCK {name} lines={len(body)} tablerows={table_rows} "
            f"STATE_ROWS={len(states)} [{state_line}] PROSE_TOKENS={len(WORD.findall(joined))}"
        )
    ids = {}
    for line in lines:
        m = STATE_ROW.match(line)
        if m:
            ids.setdefault(m.group(1), []).append(m.group(2))
    print(f"IDS_WITH_STATE={len(ids)} " + " ".join(f"{k}:{v[0]}" for k, v in sorted(ids.items())))
