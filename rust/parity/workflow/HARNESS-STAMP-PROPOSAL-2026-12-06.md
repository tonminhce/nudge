# Harness lock-wait stamp — follow-up proposal (2026-12-06)

Proposed by the workflow-tier lane. **Not applied:** `rust/tools/test-workspace.sh` is coordinator-owned, and
`5eb30b0b` ("Make the lock-wait stamp name its own cause") is already folded. This file is the exact patch
shape plus the proof the coordinator said any instrument change needs; apply it in whichever batch has a
free cycle.

## What `5eb30b0b` fixed and what it did not

Fixed: the two counts (`test-workspace.sh:243-244`) are computed in-script from `$lock_wait_rows` rather than
grepped from the log, so the script's own heredoc text no longer inflates them, and the expectation (n=1 green,
n>1 unauthorised) is written next to the emit.

Still misreadable, and the second one is the dangerous case:

1. A reader who greps the log for `HARNESS_LOCK_WAIT` hits the per-poll forensics lines and has to know those
   are not a verdict. AGENTS.md carries that sentence; the log does not.
2. **A dead observer and a clean run print identical stamps.** The watcher's SQL is
   `` psql "$db_url" ... 2>/dev/null | grep -v ... || true `` (`:207`) inside a background subshell whose exit
   status nobody reads. If `psql` is off PATH — the exact failure already recorded twice when a wrapper exported
   `/usr/bin:/bin` and killed the homebrew binaries — then `rows` is empty on every poll, `continue` fires at
   `:221`, and the tail prints `HARNESS_LOCK_WAIT_PAIRS=0` / `POLLS=0`. That is the same output as a run with no
   contention, so a stall becomes invisible instead of visible, and the `n>1 is blocker traffic` rule is
   unenforceable because the number came from nothing.

## The patch (three edits, no behavior removed)

**A. Stamp the observer once, before the loop.** Insert after `: > "$lock_wait_rows"` (`:202`):

```bash
  if psql "$db_url" -X -tA -c 'select 1' >/dev/null 2>&1; then
    echo "HARNESS_LOCK_WATCH_OBSERVER=live"
  else
    echo "HARNESS_LOCK_WATCH_OBSERVER=dead db_url_probe_failed"
  fi
```

**B. Attribute each pair at the source.** Add one column to the SELECT so the row says whether the waiter is the
bounded-drop path the recovery pin drives:

```sql
CASE WHEN w.query ~* 'drop[[:space:]]+schema' THEN 'bounded_drop' ELSE 'other' END,
```

appended after the last `left(regexp_replace(...))` (`:214`). `cut -d'|' -f1` (`:242`) still targets the waiter
pid, so the pair count is unchanged.

**C. Print the reading rule as a token instead of prose.** Replace `:243-244` with:

```bash
if [ ! -f "$lock_wait_rows" ]; then
  lock_verdict=unobserved
elif [ "${lock_pairs:-0}" -eq 0 ]; then
  lock_verdict=clean
elif [ "${lock_pairs:-0}" -eq 1 ]; then
  lock_verdict=expected_pin_pair
else
  lock_verdict=unauthorised_blocker_traffic
fi
echo "HARNESS_LOCK_WAIT_PAIRS=${lock_pairs:-0}"
echo "HARNESS_LOCK_WAIT_POLLS=${lock_lines:-0}"
echo "HARNESS_LOCK_WATCH_VERDICT=${lock_verdict}"
```

## Design constraints this respects

- **Marker-compatible.** Every new token shares the existing `HARNESS_LOCK_` prefix, and `PAIRS`/`POLLS` are
  still printed with the same names and the same meanings, so `rust/tools/batch/`'s marker greps and any log
  comparison against older batches keep working. Nothing was renamed or removed.
- **Advisory, never load-bearing.** No leg's rc depends on `VERDICT`, so folding the instrument cannot turn a
  green gate red. A batch judged by MARKERS sees a new line it is free to ignore.
- **`exit "$harness_rc"` at `:246` is untouched** — the verdict is the harness rc, exactly as the batch README
  states.

## Proof that must accompany the fold

1. One canonical `bash rust/tools/gate-batch.sh <LETTER>` on a tree that differs only by this patch; record the
   three lock lines and `HARNESS_RC=0` from that log. Expected: `OBSERVER=live`, `PAIRS=1`,
   `VERDICT=expected_pin_pair` — because the recovery pin creates one pair deliberately.
2. A **negative control** proving the stamp distinguishes the dead-observer case: run the same tail logic with
   `PATH=/usr/bin:/bin` (no psql) on a scratch harness invocation, or simply `mv` a copy of the watcher function
   into a test script. Expected: `OBSERVER=dead` plus `VERDICT=unobserved`/`clean` — without the patch, the
   output is indistinguishable from case 1's `PAIRS=0` baseline, which is the whole point.
3. `git grep -n 'HARNESS_LOCK'` before and after to show no consumer of the old markers was orphaned, and paste
   the after-list into the commit message so the fold is auditable without re-running the gate.

Item 2 is the part that has burned this fleet twice, so it is worth more than the patch itself: an instrument
that silently prints a clean zero is worse than one that prints nothing.
