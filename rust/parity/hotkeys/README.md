# Chord-behaviour evidence for the keyboard-shortcut tier (2026-12-06)

Owner: `front-ui` (`.worktrees/front-ui`, `feature/front-ui`). This directory holds the **behavioural** half
of the hotkey tier: what a chord does in the browser on each side, as opposed to what a source scan or an
inventory says is registered.

## Why this exists

The published `KS` family (39 rows, 13 of them not `CLOSED` when re-scored on this tip) is emitted by
`rust/parity/coverage-census-2026-12-05/hotkeys/emit-hotkey-rows.py`, which reads three **static** sources:
the reference's bundle registry JSON, the reference help dialog's recorded glyphs, and the port's
`HotkeySpec::parse` / raw `keydown` / `SHORTCUT_GROUPS` / `aria-keyshortcuts` sites. That instrument cannot
answer the question the tier actually rests on: does the chord fire, and does it cause the same DOM change
on both sides? A `parse("…")` site proves a listener exists, not that the listener acts on this screen with
this focus. So a row scored `CLOSED` from a grep is still an unproven contract.

## The method

`capture-chords.mjs` drives Chrome for Testing over CDP and, for every candidate chord on a screen:

1. signs in through the page's own form (no token is injected into the app),
2. installs a `keydown` observer in the **capture** phase on `window` (the first listener in the path, so an
   application handler cannot hide the event from it), re-reads `defaultPrevented` on a later task because
   the flag is only final once the whole path has run, and marks whether the event still reached the window
   bubble phase (`bubbled`); plus a non-GET `fetch`/`XHR`/`sendBeacon` spy for the whole session that labels
   each write with its GraphQL operation name and never records a body,
3. snapshots a countable DOM state (row count, checked rows, focused row index, overlay/menu/panel counts,
   active element, the rendered help-modal group tree, body text length),
4. dispatches the chord as a real `Input.dispatchKeyEvent` pair (`keyDown` + `keyUp`, with the modifier
   bitmask), settles, and snapshots again,
5. records `consumed`, `bubbled`, `reachedPage`, `cleanStart`, the changed fields, the field families, and how
   many writes the chord added,
6. restores the screen (Escape, then a route reload if the first did not clear it) so legs stay independent,
   and after a reload re-snapshots the page and prints `RESET_VERIFY … clean=`, because a reload that restores
   the route does not always restore the state (a `?panel=` query re-opens the record panel).

`cleanStart` is measured, not assumed: the instrument holds the baseline captured before the first chord and
compares six precondition fields (`url`, `dialogRole`, `rows`, `checkedRows`, `inputs`, `asides`) against the
snapshot taken immediately before each press. A leg whose page was not at that baseline measures the chord on
top of leftover UI, so the scorer reports `DIRTY-BASELINE` for it and the leg cannot become a divergence row
either way. `focusedRow` is not one of the six, and that is a measured choice: on the first run with the check
in place every leg it flagged was a `primed` navigation leg whose only difference from the baseline was the row
the previous prime focused (`j`, `k`, `ArrowDown`, `ArrowUp`, `shift+Enter`, all `focusedRow: -1 -> 1`). A
focused row is the precondition a primed leg tests, so counting it would have voided exactly the legs the tier
is about.

Navigation chords additionally get a `primed` leg: one `ArrowDown` first, because without a focused subject
a silent grid chord is ambiguous between "unbound" and "nothing to act on". The prime state is recorded, so
the comparison is between equal preconditions.

A `primed` prime is itself a focus state the other side may not share - keyboard focus is exactly what some
handlers read. So a grid chord also gets a `gridfocus` leg, which clicks the row's first cell (pointerdown,
pointerup, click, deliberately no double-click) and presses from there. The two keyboard-derived verdicts
disagreed with the mouse-derived one in both directions: `ctrl+a`/`meta+a`/`Enter` are bound from a
keyboard focus and dead from a clicked row, while `x` is the reverse. A single leg would have reported one of
those as the whole story.

To re-measure a subset without replaying the tier, `CHORDS="/,ctrl+k,meta+k" sh rust/parity/hotkeys/run-chord-pair.sh`
filters the chord list; the capture prints `chord_filter=… selected=N of M` so a partial artifact is labelled
as one.

The reference is read-only, and that is enforced rather than asserted: a chord whose action mutates record
data is not dispatched on the reference (`verdict SKIPPED-READ-ONLY`), and every non-GET request the session
made is written into the artifact (`writes`), so a stray mutation is visible in the evidence, not hidden by
an exit code.

A dead bearer token produces a well-formed capture over an empty page, so the reference leg probes its own
token before anything is written (`tokenProbe`, countable `__schema.queryType.fields`) and the run throws if
the screen rendered zero rows or a `[role="alert"]`.

## The probe phase is a measured choice, not a style preference

The first capture of this battery used a window **bubble** listener, which is where a Leptos app puts its
own global handler. On the reference the artifact was self-contradictory: of 46 legs, 18 recorded a keydown
and every one of those had an empty DOM delta, while all 28 legs that changed the page (`x`, `ctrl+a`,
`Enter`, `/`, `meta+k`, `Escape`…) recorded no keydown at all. The reference's handlers stop propagation
below `window`, so the bubble probe only ever saw the chords nobody handled. Read literally it says the
opposite of the truth: `reachedPage=false` meant "handled", not "never arrived". The capture-phase observer
plus the `bubbled` flag is what makes the two channels agree, and `score-chords.py` now prints
`PROBE side=… legs=… keydown_seen=… bubbled=… PROBE_BLIND=0|1` for each artifact so a probe that records
nothing fails the read instead of quietly producing `SILENT-BOTH`.

## Files

| path | what it is |
|---|---|
| `capture-chords.mjs` | the instrument (one screen, one side per invocation) |
| `run-chord-pair.sh` | boots this lane's server on port 3095 from `/tmp/nudge-target-front-ui/debug/nudge-server` against `nudge_ui_parity`, mints and probes the reference token, runs both sides per screen, scores |
| `score-chords.py` | aligns the two artifacts by (chord, leg) and prints one `CHORD|<chord>|<verdict>|…` line per leg plus the modal tree comparison |
| `<screen>/<date>/{port,ref}.{json,log}` and `score.txt` | the captured evidence |

Screens: `people-table`, `command-menu`, `record-panel`, `shortcuts-dialog` (all reached from
`/objects/people`).

## Reading a verdict

| verdict | meaning |
|---|---|
| `MATCH` | both sides changed the page and the change belongs to the same field families |
| `MATCH-PARTIAL` | both sides changed something and the change sets overlap, but not identically |
| `WRONG-CHORD` | both sides changed the page, and the resulting change is a different family of change |
| `UNBOUND-PORT` | the reference changed the page, the port's page received the key, nothing was prevented and nothing changed |
| `QUIET-CONSUME-PORT` | the reference changed the page, and the port's handler ate the key (`preventDefault`) without changing anything - bound but inert, which is a different row from an unbound chord |
| `NO-EVENT-PORT` | the reference acted, and on the port the capture-phase observer never saw the keydown at all (the browser consumed it, or focus was in a shadow/isolated root) - not evidence of a missing binding |
| `PORT-ONLY` | the port changes the page on a chord the reference leaves silent |
| `REF-QUIET-CONSUME` | the port changes the page and the reference swallows the key without a counted change |
| `SWALLOWED-BOTH` | both sides prevented the default and neither changed the page |
| `SILENT-BOTH` | neither surface answered — an agreement, not a parity proof, unless the chord has a subject |
| `DIRTY-BASELINE` | one side's page was not at the captured baseline when the chord was pressed, so the leg measures leftover state and is not a verdict either way |
| `BROKEN` | a leg has no post-chord snapshot (the session died mid-leg), so it cannot be compared |
