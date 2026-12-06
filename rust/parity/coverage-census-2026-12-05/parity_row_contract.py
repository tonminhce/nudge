#!/usr/bin/env python3
"""Shared exit contract for the three row-family instruments (hotkeys / motion / permissions).

Why this file exists: each instrument initially picked its own meaning for its exit code - the KS one
failed whenever the tier had any open row, the MO/PR ones failed only when `--check` was also passed. Both
rules are unusable in a batch: the first makes the gate red on the day the family is spliced (the ledger
ALREADY records those rows as open), the second lets a leg that forgets the flag report green while the
same measurement reported red one flag away.

The contract here separates the two axes:

  rc 0  nothing moved against the tracked ledger rows, OR the family is not spliced yet (no tracked row
        to compare). A leg can run in a gate today and stay green until there is real movement.
  rc 1  a REGRESSION: a row the ledger says CLOSED is OPEN*/CEILING in this measurement. That is the only
        condition a gate should fail on, because it means code changed and broke a closed item.
  rc 2  the instrument could not run (an input file is missing or unparseable). Red for the operator,
        NOT a verdict about the product - the batch rules say an environment event is never a code verdict.
  rc 3  the measurement IMPROVED (a row the ledger says OPEN is now CLOSED). Informational only - a leg
        returns 0 by default and this rc is reachable only with `--strict-improvement`, which is for an
        author who wants to be told to splice the ledger.

Printed line (so the batch log carries the evidence, not just the rc):

  <PREFIX>_MOVEMENT closed_to_open=N open_to_closed=M untracked_new=K tracked_absent=J closed_to_ceiling=C

`closed_to_ceiling` never changes the rc (a CEILING is not an OPEN), but it is printed with one
`<PREFIX>_CEILINGED <id>` line per row: a leg that could not ask its question must not look like a clean
measurement of the same rows.

`--check` is deliberately absent from every rule above: it only stops the id map from being written.
"""
import re

STATE_CELL = re.compile(r"^\|\s*([A-Z]+-[0-9]+[a-z]?)\s*\|\s*([A-Z][A-Z-]*)\s*\|")


def tracked_states(md_text, prefix):
    """{row_id: state} for rows the ledger ALREADY publishes under `prefix` (KS, MO, PR, ...)."""
    out = {}
    for line in md_text.splitlines():
        m = STATE_CELL.match(line)
        if m and m.group(1).startswith(prefix + "-"):
            out[m.group(1)] = m.group(2)
    return out


def exit_code(rows, prefix, ledger_path, stream, owned=None, strict_improvement=False):
    """Print the movement line and return the leg's exit code.

    `rows` is the instrument's fresh output (list of dicts with `id` and `state`); `ledger_path` is the
    markdown the batch publishes from; `owned` is the set of ids THIS instrument can emit (built from its
    id map). `owned` matters because the ledger also carries the tier's census-finding rows (KS-1a..KS-1l,
    MO-1, PR-1) which no instrument emits - comparing them would read as rows that "stopped being produced".
    A missing/unreadable ledger is rc 2 (the leg could not judge), not rc 0 - a leg that silently passes
    because its comparison target vanished is the false green this instrument family exists to remove.
    """
    measured = {r["id"]: r["state"] for r in rows}
    try:
        text = open(ledger_path, encoding="utf8").read()
    except OSError as exc:
        print(f"{prefix}_MOVEMENT unavailable: {exc}", file=stream)
        return 2
    tracked = tracked_states(text, prefix)
    if owned is not None:
        tracked = {k: v for k, v in tracked.items() if k in owned}
    if not tracked:
        print(f"{prefix}_MOVEMENT tracked_rows=0 owned={len(owned) if owned is not None else 'all'} "
              f'note="this family has no published row yet - nothing to regress against, so 0 by contract"')
        return 0
    rc, line, detail = verdict(tracked, measured, prefix, strict_improvement)
    print(line + f" tracked_rows={len(tracked)} measured_rows={len(measured)}")
    for i in detail["closed_to_open"]:
        print(f"{prefix}_REGRESSION {i}: ledger CLOSED -> measured {measured[i]}", file=stream)
    for i in detail["tracked_absent"]:
        print(f"{prefix}_ROW_NO_LONGER_EMITTED {i}: ledger {tracked[i]} -> not produced", file=stream)
    for i in detail["closed_to_ceiling"]:
        print(f"{prefix}_CEILINGED {i}: ledger CLOSED -> measured CEILING - this run could not ask the "
              f"question, which is a lost reading, not a regression", file=stream)
    return rc


def verdict(tracked, measured, prefix, strict_improvement=False):
    """Compare a fresh measurement against the ledger and return (rc, tally_line, detail_rows)."""
    def is_open(state):
        return state.startswith("OPEN")

    regressions = sorted(i for i, s in measured.items()
                         if tracked.get(i) == "CLOSED" and is_open(s))
    improvements = sorted(i for i, s in tracked.items()
                          if is_open(s) and measured.get(i) == "CLOSED")
    new = sorted(set(measured) - set(tracked))
    absent = sorted(set(tracked) - set(measured))
    # A CLOSED row the same measurement now reads CEILING lost its READING, not its parity: the leg could not
    # ask the question (no booted port, capture absent). Not a code verdict, but invisible unless it is named -
    # measured: an offline-only PR pass rewrote 22 live-resolved CLOSED rows to CEILING with every existing term
    # still reading 0, so the ledger quietly downgraded while the batch reported a clean leg.
    ceilinged = sorted(i for i, s in measured.items()
                       if tracked.get(i) == "CLOSED" and s == "CEILING")
    line = (f"{prefix}_MOVEMENT closed_to_open={len(regressions)} open_to_closed={len(improvements)} "
            f"untracked_new={len(new)} tracked_absent={len(absent)} closed_to_ceiling={len(ceilinged)}")
    if regressions:
        rc = 1
    elif improvements and strict_improvement:
        rc = 3
    else:
        rc = 0
    return rc, line, {"closed_to_open": regressions, "open_to_closed": improvements,
                      "untracked_new": new, "tracked_absent": absent,
                      "closed_to_ceiling": ceilinged}
