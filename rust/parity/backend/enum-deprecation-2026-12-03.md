# Enum leg — deprecation-aware re-baseline (2026-12-03) · instrument change 4

Instrument under test: `rust/tools/api-surface-diff.py` — the `BULK_TYPES` enum introspection,
`fetch_live_surface`, the enum value diff, and the new `enum_deprecation_rows` helper.
Machine artifact: `rust/parity/backend/enum-deprecation-2026-12-03.json`.
Companion to the REST-leg re-baseline in `rest-leg-auth-2026-12-03.md` (same branch, same tool).

This file records measurement results and open tasks only. Nothing here is a "closed" claim — an
enum row closes with a two-sided capture of the value list *and* its deprecation, not with a name.

## The instrument defect

`coverage.enumValues` fetched `enumValues(includeDeprecated: true){ name }` and kept only the value
**names**. Per-value deprecation was therefore invisible to the whole enum leg:

- The reference marks `PageLayoutTabLayoutMode.CANVAS` as
  `isDeprecated: true, deprecationReason: "Use VERTICAL_LIST with TAB_VIEWPORT widget height behavior."`,
  and the default (non-deprecated) view hides it.
- A reference value the port omits **and** that the reference deprecates read as a plain
  `enum-value-missing` — the same weight as dropping a live value.
- A value the port keeps but does **not** deprecate read as parity (`110/110`), hiding the real
  divergence.

Both readings are the *instrument's* folding of deprecation into the name set. The port cannot
supply the field at all on this plane: its registry is
`ENUM_VALUES: &[(&str, &[&str])]` (`rust/crates/server/src/metadata/api/selection.rs:7796`,
`enum_values_of` returns `&[&str]` at `:11706`) — names only — and the `/metadata` plane serves no
introspection.

## The change (additive)

1. `BULK_TYPES` now asks `enumValues(includeDeprecated: true){ name isDeprecated deprecationReason }`.
2. `fetch_live_surface` keeps `enumValues` as the identical **name** list and adds a parallel
   `enumValueDeprecation` map (`name → (isDeprecated, reason)`) so nothing about the name/order diff
   changes.
3. `enum_deprecation_rows` emits, for each reference-deprecated value, an
   **`enum-value-deprecated`** row and an **`enum-value-deprecation-reason`** row — new kinds, never
   folded into the name-set diff. On the metadata plane the port half is recorded as unavailable
   (`names-only`); on the core plane the reasons compare two-sided.
4. `ENUM_NAME_ORDER_KINDS` keeps `rowsEmitted` counting only the name/order kinds, so the batch G
   figure is untouched; the new rows are counted under `deprecationRows`.

## Before / after on the live reference (same tree, reference read-only)

`before` = pristine differ `64359551`; `after` = this branch. Both fetch the same live reference
`http://ws-…:3001` and the same port source (`parse_port_metadata` on `selection.rs` at `64359551`).

| plane | metric | before | after |
|-------|--------|--------|-------|
| metadata | `compared` / `valueOrderMatches` | 110 / 110 | **110 / 110** (unchanged) |
| metadata | name/order rows (`missing/extra/order/absent`) | 0 | 0 (byte-identical) |
| metadata | deprecated reference values | 0 | **1** (CANVAS) |
| metadata | `enum-value-deprecated` + `-deprecation-reason` rows | 0 | **2** |
| core | reference `ENUM` types | 21 | 21 (unchanged) |
| core | deprecated reference values | 0 | 0 (nothing deprecated in this capture) |

The name/order rows are **byte-identical before==after** (verified), so `110/110` and the `21` core
denominator stay comparable to the batch G capture. The only net movement is **+2 rows** — the CANVAS
deprecation pair.

### The row it now emits (real data, metadata plane)

```
[enum-value-deprecated]        ref: reference deprecates CANVAS: Use VERTICAL_LIST with TAB_VIEWPORT widget height behavior.
                               port: port declares CANVAS; its `/metadata` ENUM_VALUES registry is names-only (selection.rs:7796) so it carries no deprecation to compare
[enum-value-deprecation-reason] ref: Use VERTICAL_LIST with TAB_VIEWPORT widget height behavior.
                               port: port side supplies no deprecationReason on this plane
```

## Reconciliation with the ledger

`rust/UI_PARITY.md:6362` still reads `metadata/enum | enum-value-missing | GRID,VERTICAL_LIST,CANVAS |
omits CANVAS | selection.rs:7807`. That row is from the re-measure base `da1faacb`, before the port
listed CANVAS. `cd9545e1` (documented at `rust/UI_PARITY.md:7985`) gave `PageLayoutTabLayoutMode`
CANVAS in the reference's declared order, so on **this** tree the name diff reports `110/110` with no
`enum-value-missing` — which is exactly what the live capture above shows. The real remaining
divergence is the deprecation itself: the port declares CANVAS as a live value while the reference
deprecates it, invisible to a name-set diff and now recorded by `enum-value-deprecated`. This is the
**instrument half of #140** (the ledger already says #140's "deprecation half remains — the registry
has no per-value `isDeprecated`", `rust/UI_PARITY.md:8024`).

## Non-vacuity evidence

- **`--enum-selftest`** passes on this branch and cannot run on pristine (no
  `enum_deprecation_rows` / `ENUM_NAME_ORDER_KINDS`). It asserts: the metadata pair fires for a
  deprecated value; a live value emits nothing; the core plane distinguishes
  *differs-from-reference reason* / *declared-but-not-deprecated* / *omits-the-deprecated-value*; and
  the two deprecation kinds are excluded from the name/order count.
- **Live reference**: metadata `deprecatedReferenceValues 0 → 1`, `deprecationRows 0 → 2`, with the
  name/order rows byte-identical.

## What still cannot be measured (tasks, not fixes)

- **#184 — port supplies no deprecation.** The `/metadata` reason rows are reference-only until
  `selection.rs` carries `isDeprecated`/`deprecationReason` per value (the registry is `&[&str]`) and
  `parse_port_metadata` reads it. When it lands, a kept-but-undeclared-deprecated value stops firing
  `enum-value-deprecated`; that transition closes #140's deprecation half.
- **Core census needs a live port instance.** `port_core` is introspected with the same extended
  query, so two-sided core reasons work once the differ runs against a running nudge-server with a
  valid token (`sh rust/tools/differ-fidelity-run.sh`); this run measured the reference side only
  (0 deprecated on core in this capture).

## Exact invocations

```sh
# server-free self-test
REPO_ROOT=<worktree> python3 rust/tools/api-surface-diff.py --enum-selftest

# live metadata census (reference read-only + port source), before vs after
DIFFER_PATH=/tmp/pristine-differ.py RUN_LABEL=before python3 /tmp/enum-harness.py   # pristine enum leg
RUN_LABEL=after                      python3 /tmp/enum-harness.py                    # this branch

# reference token refreshed by sign-in of the existing account (no domain write):
python3 rust/tools/mint-reference-token.py /tmp/nudge-ref-creds.json /tmp/ref-token-creds.json
```

## Files changed (instrument + artifact only)

`rust/tools/api-surface-diff.py`, `rust/parity/backend/enum-deprecation-2026-12-03.{json,md}`.
No `.rs` touched, no cargo run; the port half is deferred to #184.
