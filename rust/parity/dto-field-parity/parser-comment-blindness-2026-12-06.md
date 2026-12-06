# DT-24 — the differ read a comment as a surface member (2026-12-06)

## What happened

While widening `ROOT_FIELDS` for the DT-4 roots I left a prose comment inside the table:

```rust
    // DT-4's surviving pair: the reference refuses an invented subfield here
    // (`Cannot query field "zzzBogusDt4" on type "Role".` / `… on type "Webhook".`) and the port only
```

`rust/tools/api-surface-diff.py` parses those tables with a bracket-walking scanner that tracks string
state but has no notion of a Rust line comment. The second line above contains a parenthesised group at
the tuple depth carrying two quoted literals, so `tuples_at_depth` returned it as a table entry and
`parse_port_metadata()` published it as an operation:

```
OPS_ENTRY={"returnType": "Role", "returnNamedType": "Role", "args": {},
           "kinds": ["Mutation", "Query"], "declared": ["…/selection.rs", 4503]}
```

The consequence is not cosmetic. `ops` is the port half of the membership set the DTO row leg and the
coverage denominator are computed from, so the next batch measurement would have paired `zzzBogusDt4`
against a reference that has no such root and emitted a port-only divergence row — a fabricated
divergence, attributed to the product, from a comment.

## The fix

`skip_line_comment()` (`rust/tools/api-surface-diff.py:502`) is consulted by both table scanners,
`tuples_at_depth` (`:510`) and `paren_tuples` (`:569`), only when the cursor is outside a string
literal — so a `//` inside a GraphQL document string stays data.

## Measured, pre-patch script beside post-patch script

Reproduce: `rust/parity/dto-field-parity/tools/dt-parser-ab.py` (the three real trees plus a negative
control) and `rust/parity/dto-field-parity/tools/dt-parser-bite.py` (the exact comment). Both scripts
resolve the repo from their own location and take the pre-patch differ from
`git show a0ab0b9d:rust/tools/api-surface-diff.py` — the lane commit before the fix, so the pair still
runs after the fold, when `HEAD` carries the patched version. The input trees are read through
`PORT_SELECTION_RS`; no tracked file is edited for the flip. Both were re-run from their committed
paths at 20:08 local (13:08Z) on 2026-12-06 and reproduced the table below line for line.

| input tree | old `ops` | new `ops` | old `rootFieldNames` | new `rootFieldNames` | phantom |
| --- | --- | --- | --- | --- | --- |
| `origin/main` selection.rs | 477 | 477 | 411 | 411 | absent both |
| lane HEAD | 477 | 477 | 413 | 413 | absent both |
| worktree (comment removed) | 477 | 477 | 413 | 413 | absent both |
| worktree + a one-line comment with the same quoted text | 477 | 477 | 413 | 413 | absent both |
| worktree + the exact comment re-added (bite leg) | **478** | **477** | **414** | **413** | `declared … :4503` → gone |

The fourth row is the negative control and it narrows the hazard: a `//` line inside the table is
harmless unless the comment carries a parenthesised group at tuple depth holding two quoted literals —
which is what the second line of the real comment did.

`rootTypeLines` is unaffected by the comment — it reads 477 under both versions on the lane tree and on
the re-commented copy (469 on `origin/main`, its own pre-fold value) — and every other table count
matched exactly on the three comment-free trees apart from the lane's own `objectFieldTypes` additions
(150 on `origin/main`, 152 on the lane tree; `argSpecNames=472`, `typeRegistry=263`, `enumValues=110`,
`inputTypes=225`, `dispatch=152` identical on both), so the patch is not a re-baseline: it changes the
reading only for a tree that carries the hazard.

## Structural count of the table, with the bite proof

The same parser, not a grep, is what the DTO rows are keyed on:

```
BASE  RTT=477 OPS=478 RF=414 ARGS=472     # pre-patch script, worktree with the comment
FLIP  RTT=476 OPS=478 RF=414 ARGS=472     # ("createViewField", "ViewField!") deleted from a /tmp copy
```

`RTT` drops by exactly one when one tuple goes, which is the property the brief asked for. With the
comment-blindness fixed the op set is 477 and the table is 477, i.e. **477 of 477** — DT-1's cell, which
carried the pre-fold 469, and DT-19's method row, are keyed on this reading.

## Rule for this lane

A parsed const block is not a place for prose with quoted literals; the tables are read by an
instrument, and the instrument is now comment-blind-corrected so it cannot be fooled again. The two
scripts above are committed under `rust/parity/dto-field-parity/tools/` so this stays reproducible;
the scratch trees under `/tmp/dt-selection-flip`, `/tmp/dt-ops-probe` and the working copies under
`/tmp/dt-parser-ab` were removed after their numbers were captured.
