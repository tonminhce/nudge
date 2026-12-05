# Leg triage for this capture — NOT FOR SPLACING

Counts only, so the family rows in `../ui-parity-diff.md` can stay count-free while this tree is
behind `origin/main`. `per-scenario` numbers are the `differenceCount` fields of the `<scenario>-diff.json`
files in this directory; the family split groups those paths by selector.

| scenario | legs |
| --- | --- |
| welcome | 0 |
| signin | 0 |
| password | 4 |
| toast | 5 |
| objects | 68 |
| welcome-common | 0 |

| objects family | legs | why |
| --- | --- | --- |
| header-cell-menu-mount | 49 | `headerName.children[1..2]`, `headerEmails.children[1..3]`, `headerCreated.children[1..3]` index shift plus the three `headerX.text` leaks — the always-mounted inline menu |
| row-positioning | 4 | `rowFirst.style.{position,right,bottom,inset}` |
| add-column-icon-size | 3 | `headerAddColumn.svg.rect.{x,width,right}` |
| row-test-hooks | 3 | `rowFirst.attributes.{data-record-id,data-row-index,tabindex}` |
| created-by-cell-value | 2 | `container.children[1].text`, `rowFirst.text` |
| container-runtime-style-text | 2 | `container.text`, `container.children[0].text` (the menu leak plus the injected `<style>` source) |
| container-min-width | 1 | `container.style.minWidth` |
| row seam/index residue | 1 | `rowFirst.children[4]` |

Trend on this instrument, same scenarios, same port, one worktree:
`2026-12-05-865080b0-ui` objects 112 -> this capture 68 (the column handles, row grip, seam and Add
New placement closed; `welcome`/`signin` went to 0 with `80d2219b`). Earlier lineage in the same
directory: `5acc3433` -> `d1d630e4` took the toast animation legs to 0 and the signin wrapper legs
from 41 to 12; the `password` step fell 120 -> 55 once `ui-parity-scenarios.mjs` started reading a
per-side email from each credential file instead of one hardcoded literal; the head-column sticky
legs went 116 -> 112.

A re-measure on the merged tree replaces this file; until then no number here is publishable.
