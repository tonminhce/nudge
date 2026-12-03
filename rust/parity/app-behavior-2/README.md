# app-behavior-2 — two-sided captures for the five uncaptured app behaviors

Ledger task #216. Five behaviors had no two-sided measurement: modal open/close, toast,
record side panel open, record-row/column drag, and focus flow. This directory holds the
evidence for them, captured from both sides in the same scenario, same viewport, both themes.

Nothing here changes product code. Every claim below is a file in this tree plus a command.

## What ran

```
node rust/tools/capture-app-behavior-2.mjs --mode capture --side {ref,port} --theme {light,dark} --scenarios <name> --reps 2
node rust/tools/capture-app-behavior-2-diff.mjs            # reads artifacts only, writes the summaries
```

Reference: Twenty 2.61.0 at `127.0.0.1:3001` behind the workspace virtual host, signed in
through the UI. Port: `nudge-server` at `127.0.0.1:3000`, seeded through
`rust/tools/mint-port-token.py`. Viewport 1440x900 @ dpr 2 for both sides.

The reference database is read-only for this lane: every drag leg ends with Escape before the
drop, and the differ prints each side's `non-read ops seen` plus the column order before and
after the drag, so a committed write would show up as `CHANGED` in the summary.

## Layout

```
<scenario>/<side>-<theme>-dom-{opened,closing,closed}.json   node subtree at each lifecycle point
<scenario>/<side>-<theme>-dom-opened-style.csv               computed style per node in that subtree
<scenario>/<side>-<theme>-dom-opened-boxes.csv               bounding box per node
<scenario>/<side>-<theme>-dom-summary.json                   per rep: trigger, closeHow, appearedMs, settle, steps
<scenario>/<side>-<theme>-timing.json                        in-page recorder: open window and exit window
<scenario>/<side>-<theme>-wire.json                          requests per phase, with the operation names
<scenario>/<side>-<theme>--<step>{,-full,-boxes,-style}.png/csv   pixel pair cropped to the overlay
<scenario>/<scenario>-<theme>-summary.txt                    the numbers for one theme
<scenario>/summary.txt                                       both themes for one scenario
_recon/                                                      pre-flight DOM probes that chose the selectors
_raw/                                                        untracked per-leg dumps kept out of git
```

`_INDEX.txt` and `_compare.json` at the top are the roll-up the differ writes across all scenarios.

## Reading a summary

Each `<scenario>-<theme>-summary.txt` has the same sections: node/geometry, subtree shape,
attributes, computed style, per-node style diff, timing, focus on open, wire, pixel. `Two-sided:`
at the top states whether both legs resolved the overlay; a leg that ran but never showed the
overlay is reported `BLOCKED:` with the page state recorded at the time, not as a zero.

Two counters need care when reading:

- `appearedMs` on the drag legs is the poll tick where a candidate was first seen
  (`firstDetectedMs`), not render latency. The loop deliberately keeps polling to a 1200 ms
  settle gate for an in-place restyle, so `settleGateMs` is recorded next to it.
- geometry is sampled after the box stops moving (`settle.stable`), because both sides animate
  the overlay in. A number measured mid-transition is not a size delta.

## Cross-side node pairing

The reference ships hashed class names (`_popup_zlrze_5`, `s5e6ds0`), the port ships stable ones
(`record-column-drag-clone`, `t-toast-message`). Nodes are therefore paired by visible text, and
the tag comparison is reported as a finding rather than used as a pairing key.

## Evidence addenda

- `_audit_reference_readonly.py` → `_readonly-audit.txt`: buckets every GraphQL op the reference
  legs sent (on `/graphql` and `/metadata`) into read / auth-flow / telemetry and asserts nothing
  outside those buckets fired, plus the drag column order before vs after.
- `_pixel_probe.py` → `_pixel-probe-modal-{light,dark}.txt`: decodes the opened/closed PNG pairs
  (pure stdlib) and counts changed pixels inside the overlay frame, in a belt below it, and in a
  page control band. This is what turns the computed-style `overflow: auto vs visible` delta on
  the modal into a measured non-issue: neither side paints outside the frame.
- `_served-css.txt`, `_served-vs-worktree-css.diff`: the frontend bundle served by the running
  nudge-server differs from every local ref only on the `.t-popover-content` chain
  (position / z-index / placement rules). record-table.css, animations.css and both token files
  are byte-identical to what is served, so drag/toast/z-index findings keep worktree line numbers
  and modal placement values are cited against the served bundle.
- `_concurrent-driver.txt`: a second lane driver (`feature/app-behavior-recapture`, tip 0ca00eaf)
  was observed running capture reps against the same reference container and :3000 during this
  lane's runs. Treat the millisecond columns as contention-affected; geometry/node counts are
  settle-gated and unaffected.
