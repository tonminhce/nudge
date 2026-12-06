# FO re-capture - prediction written BEFORE the measurement

The published rows on `origin/main` (`fo-rows.json` at `50f9cbd0..origin/main`) read
`FO_TALLY rows=16 CLOSED=2 OPEN=14 pairs_divergent=294`, and every one of those 14 open rows is scored
against a **port half captured before the reorder** (`capturedAt 2026-12-06T03:39:17Z`). The emitter
reads the two JSON halves, never the source, so `selection.rs` changing 304 lists moves zero rows until
both halves are re-walked. What is predicted to move, and why:

| row | published | predicted | reason |
| --- | --- | --- | --- |
| FO-1 `tier` | OPEN (294 pairs) | OPEN, count drops | the row is OPEN while any pair diverges; two remain (below) |
| FO-2 `OBJECT\|fields` | OPEN (190 of 249) | OPEN, ~2 of ~251 | only the root types keep diverging |
| FO-3 `INPUT_OBJECT\|inputFields` | OPEN (104 of 225) | OPEN, 2 | the two member divergences are not order, so they still count as `r != p` |
| FO-4 `Mutation.fields` | OPEN | **stays OPEN** | not a table: `roots_of_type_name` ends in `names.sort_unstable()` at `operation_kind.rs:194` |
| FO-5 `Query.fields` | OPEN | **stays OPEN** | same runtime sort |
| FO-6 `Workspace.fields` | OPEN | **CLOSED** | authored list reordered to the reference's declaration order, pinned |
| FO-7 `View.fields` | OPEN | **CLOSED** | same, and the legacy deprecation pin now quotes it |
| FO-8 `Application.fields` | OPEN | **CLOSED** | authored list reordered |
| FO-9 `UpdateWorkspaceInput.inputFields` | OPEN | **CLOSED** | `INPUT_TYPES` argument order rewritten |
| FO-10 `residue` (288 pairs) | OPEN | **CLOSED** | the row is OPEN only while non-pinned pairs diverge; the residue is the two root pairs, which are pinned |
| FO-11 `non-alphabetical:UserWorkspace` | OPEN | **row absent** | the reorder reached `UserWorkspace`, so it is no longer a divergent list - absent, not closed |
| FO-12/13 `set-diff:CreateViewInput`/`UpdateViewInput` | OPEN | OPEN | differ by MEMBERS; a reorder cannot touch them |
| FO-14 `aggregate-path` | OPEN | OPEN | the port's `__schema{types{fields}}` still resolves nothing - unrelated mechanism |
| FO-15 `capture-window` | CLOSED | CLOSED if both halves walk in one run, else **OPEN** | this is why `capture-field-order.py` walks reference then port in a single process |
| FO-16 `deprecated-symmetry` | CLOSED | CLOSED | instrument property, unaffected by order |

Predicted movement: `open_to_closed=5` (FO-6, FO-7, FO-8, FO-9, FO-10), `tracked_absent=1` (FO-11),
`closed_to_open=0`. If FO-15 flips OPEN, the two halves were not contemporaneous and the recount must be
re-run rather than published.

The instrument's own anchor text also changes: `emit-field-order-rows.py:196` writes every pinned row's
anchor as `selection.rs:<type_fields> (object emission)`, which for `Query`/`Mutation` points at the
registry emission rather than the runtime sort that actually decides them. That is the row owner's file.

## Measured - the prediction was wrong about the residue, and the reason is a mechanism

Capture (`rust/tools/capture-field-order.py`, one run, both halves):

```
reference: names=480 resolved=480 answered_null=0 member_less=0 listed=730
port:      names=480 resolved=474 answered_null=6 member_less=0 listed=620
WINDOW|2026-12-06T12:13:56Z|2026-12-06T12:14:04Z
FO_TALLY rows=15 CLOSED=6 OPEN=9 pairs_divergent=9 pairs_walked=474 member_set_diffs=2 non_alphabetical=0
FO_XCHECK shared=474 ref_only=6 port_only=0 window_delta_s=8 anchors_missing=(none)
FO_MOVEMENT closed_to_open=0 open_to_closed=4 untracked_new=0 tracked_absent=1 tracked_rows=16 measured_rows=15
```

| prediction | measured | |
| --- | --- | --- |
| `open_to_closed=5` | **4** | FO-6/7/8/9 closed as predicted; FO-10 (`residue`) did NOT |
| `tracked_absent=1` (FO-11) | 1 | right - `UserWorkspace` is no longer divergent, so the row is absent |
| `closed_to_open=0` | 0 | right |
| FO-2 ~2 of 251 | 3 of 249 | right shape, wrong count - `Subscription` is a third root list |
| FO-3 2 | 8 | wrong |
| FO-15 stays CLOSED only if one window | CLOSED, `window_delta_s=8` | right |

`pairs_divergent` fell 294 to 9, not to 2. Attributing all 9 from the two fresh halves:

- **3 root lists** - `Query` (163), `Mutation` (309), `Subscription` (5). Not tables: `type_fields_answer`
  routes root type names to `operation_kind::roots_of_type_name`, which ends in `names.sort_unstable()`
  at `operation_kind.rs:194`. `Subscription` was not in the prediction because it is not one of the six
  `PINNED` names, so it only shows up in `FO-2`'s bucket and the residue.
- **6 input lists** - `CreateNavigationMenuItemInput`, `EnqueueJobsInput`, `ListAppConnectionsInput`,
  `RunAgentInput`, `UpdateNavigationMenuItemInput`, `UpdateViewFieldGroupInputUpdates`. These were
  invisible to BOTH the reorder pass and the new pin, for one reason: the FO walk asks
  `inputFields { name }`, and GraphQL's default is `includeDeprecated: false`. The reference's captured
  list therefore omits its deprecated arguments (`prompt`/`messages` on `RunAgentInput`, `payloads` on
  `EnqueueJobsInput`, `folderId` on the navigation inputs, `visibility` on `ListAppConnectionsInput`,
  `deletedAt` on `UpdateViewFieldGroupInputUpdates`) while the port's authored array keeps them - so the
  name multisets differ, the guard skipped the entry, and the list stayed alphabetical.

The second bullet is a gap in my own pin, found by the measurement rather than by reading: a pin that
compares an authored array against a capture of a filtered projection silently skips exactly the entries
the filter touches. Fixed by comparing the non-deprecated projection for `INPUT_TYPES`, and because a
projection cannot decide where a deprecated argument sits, by also pinning the full order against a new
tracked capture taken with `inputFields(includeDeprecated: true)`.

What this leaves, with the reason: `FO-12`/`FO-13` are port-only ARGUMENTS (`isPrivate`,
`isSystemSideEffect`, `universalIdentifier`), a member decision rather than an order one, so a reorder
cannot close them and they were not reordered. `FO-14` is the aggregate `__schema` walk resolving
nothing on the port. The three root lists need an authored root order plus the `sort_unstable` removed,
which is the next unit - and it is what keeps `FO-1`, `FO-2`, `FO-4`, `FO-5` and `FO-10` open.

## Second prediction, written before the six-input re-capture

The nine order pairs were then attributed exhaustively, from the two fresh halves rather than from
memory: 3 roots (`Query` 163, `Mutation` 309, `Subscription` 5) and exactly the 6 inputs whose lists the
projection could not decide. All nine read `p == sorted(p)`, i.e. every remaining divergence is still
"the port authored it alphabetically" - no third mechanism hides behind them.

With the six arrays reordered, the next port-side walk should read:

| row | now | predicted | reason |
| --- | --- | --- | --- |
| `pairs_divergent` | 9 | **3** | only the root lists are left |
| FO-2 `OBJECT\|fields` | 3 of 249 | 3 of 249 | untouched by this fix - roots live in `operation_kind` |
| FO-3 `INPUT_OBJECT\|inputFields` | 8 of 225 | **2 of 225** | the 2 are the member diffs, which the bucket also counts as `r != p` |
| FO-10 `residue` | 7 | **1** | 9 minus the 2 pinned roots leaves `Subscription`, which is not pinned |
| FO-1 tier | OPEN | OPEN | 3 pairs still diverge |
| FO-12/13/14 | OPEN | OPEN | members and the aggregate path, not order |
| FO-15 `capture-window` | CLOSED | CLOSED only if both halves walk in one run | same constraint as above |

So the honest expectation is **`open_to_closed=0`**: this fix moves numbers inside two rows that stay
OPEN, it does not close a row. Its value is the product divergence itself (six argument lists now answer
in the reference's order) and the removed blind spot in the pin - a row closing here would mean the
prediction above is wrong, not that the fix over-delivered. The rows that can flip are the root ones, and
those need `operation_kind.rs:194`.

## Measured - every row-level claim held, the movement claim was against the wrong baseline

Second walk (`/tmp/mc-fo-recap2.sh`: rebuild, restart the lane server, mint both tokens and probe them,
one capture run, offline recount). Reference `Workspace` and port `Workspace` both answered 63 fields at
the probe, `EMPTY_PROBES=0`, so neither half is a dead-token frame.

```
reference: names=480 resolved=480 answered_null=0 member_less=0 listed=730
port:      names=480 resolved=474 answered_null=6 member_less=0 listed=620
WINDOW|2026-12-06T12:28:56Z|2026-12-06T12:29:26Z
FO_TALLY rows=15 CLOSED=6 OPEN=9 pairs_divergent=3 pairs_walked=474 member_set_diffs=2 non_alphabetical=0
         selection_sort_sites=11 field_path_sort_sites=0
FO_XCHECK shared=474 ref_only=6 port_only=0 window_delta_s=30 anchors_missing=(none)
FO_MOVEMENT closed_to_open=0 open_to_closed=4 untracked_new=0 tracked_absent=1 closed_to_ceiling=0
FO_ROW_NO_LONGER_EMITTED FO-11: ledger OPEN -> not produced
```

| predicted | measured | |
| --- | --- | --- |
| `pairs_divergent` 9 -> **3** | 3 | right - recomputed from the halves, the three are exactly `Mutation.fields`, `Query.fields`, `Subscription.fields` |
| FO-2 3 of 249 | 3 of 249 | right (unchanged: roots are not tables) |
| FO-3 8 -> **2** | 2 of 225 | right - what remains is the two member divergences |
| FO-10 7 -> **1** | 1 | right - the residue is `Subscription`, which is not a `PINNED` name |
| FO-1/12/13/14 stay OPEN | OPEN | right |
| FO-15 CLOSED | CLOSED, `window_delta_s=30` | right - the bound is 300 s; the port walk costs 30 s because it is one round-trip per name |
| **`open_to_closed=0`** | **4** | **wrong, and the reason is the baseline** |

`FO_MOVEMENT` compares against the PUBLISHED ledger (`ledger-rows.md` on `origin/main`), which still
carries the states measured from the pre-reorder capture. Those 4 are FO-6/7/8/9 - the closures from the
*first* re-capture, which no batch has spliced yet - not closures this fix produced. My prediction
compared the two recounts to each other, where the row-level deltas did land exactly as written. The
reading `EMIT_RC=0` is the contract's "no regression" verdict (`closed_to_open=0`), not "nothing moved", so
it is consistent with `open_to_closed=4`; `parity_row_contract.exit_code` only returns 1 for a row the
ledger scores CLOSED that now measures open.

`selection_sort_sites` went 4 -> 11 while `field_path_sort_sites` stayed 0: the eleven are suggestion and
candidate lists elsewhere in the file, and the emission path still has no runtime sort, so the alphabetical
output remained what it was all along - authored.

What the tier now needs is the root order, which is a different mechanism in a different file: the three
root lists come from `operation_kind::roots_of_kind`, which ends in `names.sort_unstable()`
(`operation_kind.rs:194`). Its tables already carry the reference's 477 roots set-equal (163 Query,
309 Mutation, 5 Subscription - verified against this capture, zero names served that the reference lacks
and zero the reference has that the port does not), so closing FO-4/FO-5 and the residue is an ordering
decision, not a membership one.

## Third prediction, written after the walk started and before its output was read

Not a clean pre-registration - the capture was already running when this was written, so it is recorded
with that caveat rather than claimed as foreseen. With `ROOT_DECLARATION_ORDER` authored and the sort
replaced by the tables' own membership plus an alphabetical tail for anything un-authored, the third
port-side walk should read:

- `pairs_divergent` 3 -> **0**, and the recomputed set empty (no member-set diff counts as order);
- FO-1 `tier`, FO-2 `OBJECT|fields`, FO-4 `Mutation.fields`, FO-5 `Query.fields`, FO-10 `residue` all
  **CLOSED** - five rows, the first ones this tier can close on the root side;
- FO-3 stays OPEN at 2 (`CreateViewInput`/`UpdateViewInput` differ by members), FO-12/FO-13 stay OPEN,
  FO-14 stays OPEN (the aggregate `__schema` walk still resolves nothing on the port);
- FO-15 CLOSED only if the two halves walk in one run again;
- against `origin/main`'s published states (2 CLOSED of 16) the expected movement is
  `open_to_closed=9` with `tracked_absent=1` (FO-11), i.e. CLOSED=11 OPEN=4 in the tally.

If `pairs_divergent` lands above 0, the sort was not the only root mechanism and this section needs the
name of the one that is.

## Measured - the third walk moved exactly the rows named, and no others

```
reference: names=480 resolved=480 answered_null=0 listed=730
port:      names=480 resolved=474 answered_null=6 listed=620
WINDOW|2026-12-06T12:41:01Z|2026-12-06T12:41:08Z
FO_TALLY rows=15 CLOSED=11 OPEN=4 pairs_divergent=0 pairs_walked=474 member_set_diffs=2
         non_alphabetical=0 selection_sort_sites=12 field_path_sort_sites=0
FO_XCHECK shared=474 ref_only=6 port_only=0 window_delta_s=7 anchors_missing=(none)
FO_MOVEMENT closed_to_open=0 open_to_closed=9 untracked_new=0 tracked_absent=1 closed_to_ceiling=0
```

| predicted | measured | |
| --- | --- | --- |
| `pairs_divergent` 3 -> 0 | **0** | the 294-pair mechanism is gone from the tier |
| FO-1/FO-2/FO-4/FO-5/FO-10 CLOSED | CLOSED | five rows, the first root-side closures this tier ever had |
| FO-3 OPEN at 2 | OPEN, 2 of 225 | right - `CreateViewInput`/`UpdateViewInput` differ by members |
| FO-12/13/14 OPEN | OPEN | right |
| FO-15 CLOSED | CLOSED, `window_delta_s=7` | right |
| tally `CLOSED=11 OPEN=4` | `CLOSED=11 OPEN=4` | right |
| `open_to_closed=9`, `tracked_absent=1`, `closed_to_open=0` | 9, 1, 0 | right |

`selection_sort_sites` read 12 where the previous run read 11. The extra one is mine: the new root leg in
the pin contains `alphabetical.sort_unstable()` for its "must not fall back to a runtime sort" guard, and
the instrument's regex counts test-module sorts. `field_path_sort_sites` stayed 0, which is the count the
mechanism claim actually rests on - everything between `type_fields_answer` and `introspected_type_ref_answer`.

`EMIT_RC=0` again means the contract saw no regression, not no movement: `closed_to_open=0` with
`open_to_closed=9` is an improving leg. The four rows still OPEN are named by cause, not by silence - two
member divergences, the aggregate `__schema` walk resolving nothing on the port, and `FO-11`'s absence,
which is a row the ledger still carries from before the reorder.

The tier's rows therefore close on measurement, and `CC-30` (the census lane's row for this mechanism) has
a two-sided reading to close against: 474 shared names walked in one 7-second window, zero order
divergences, `field_path_sort_sites=0`.





