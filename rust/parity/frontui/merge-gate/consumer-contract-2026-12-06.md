# What the merge-gate consumer expects from `recordPermissions` (front-ui → meta-converge, 2026-12-06)

Forwardable contract for the server-side fix. Every rule below is read out of the consumer's own code, not
out of a brief, and every one names the line that enforces it. Files: `rust/crates/front-app/src/record_merge.rs`
on the lane tip.

## The request my consumer sends

```
POST /metadata        (RequestOptions::new(Endpoint::Metadata), bearer token)
query RecordPermissions($targets: [RecordTargetInput!]!) {
  recordPermissions(targets: $targets) { objectMetadataId recordId permissions { canRead canUpdate canDelete canSoftDelete } }
}
variables: {"targets":[{"objectMetadataId":"<object id as the metadata store has it>","recordId":"<record uuid>"}]}
```

The query text is `record_merge.rs:30`, the target objects are built at `:325-331`, the options at `:309-314`.
`ordered_record_ids` (`:120`) de-duplicates and rejects an empty id; the merge flow itself caps a selection at
`MAX_MERGE_RECORDS = 9` (`:28`, enforced at `:145`), so **this consumer never sends more than 9 targets** — the
over-cap legs are only exercised by other callers.

## The seven things the response must do

| # | requirement | what my code does otherwise | anchor |
|---|---|---|---|
| 1 | `data.recordPermissions` is an **array** | the fetch returns `Err("The record permissions query returned no permissions")`, the alert reads *"Record permissions could not be loaded for the selected records"* | `:341-343` |
| 2 | **one entry per requested target** — never a single empty list for a non-empty request | the entry map comes back empty, every selected record is `None`, and the gate is `Unknown` for all of them | `:341`, `:344-359` |
| 3 | `entry.objectMetadataId` echoed **byte-for-byte** as sent | the entry is `continue`d over, so a normalised / case-folded / re-hyphenated uuid is indistinguishable from "never answered" | `:346` |
| 4 | `entry.recordId` is a JSON **string** | same skip as rule 3 | `:349` |
| 5 | `entry.permissions.canUpdate` and `.canDelete` are **booleans, never `null`** | `as_bool()` yields `None`, which is the *unknown* state, not *false* | `:355-356` |
| 6 | a visible refusal is **`false` with the row present**; an absent row means "not evaluated" | the two collapse into one answer again, which is the defect the tri-state gate exists to separate | `:222-228` |
| 7 | `canSoftDelete` is **not** folded into `canDelete` | a soft-deletable record would open the merge gate for a hard destroy | pin `merge_gate_follows_destroy_permission_and_never_soft_delete` (`:1585`, the soft-delete arm it asserts is at `:1596`) is what must go red |

Rules 5 and 6 are the pair the UI cannot fake from its side: `null` and absence both arrive as `None`, and
`None` renders as *could not be loaded* rather than *you are not allowed*. A refusal must therefore be a row
with `false` in it.

## What the UI does with each shape, once the resolver answers

| server shape | `MergePermissionDecision` | `MergeGate` | what the reader sees |
|---|---|---|---|
| both booleans `true` for every target | `Allowed` | `Allowed` | no alert; merge enabled |
| any target with a `false` | `Denied` | `Denied` | *"Every selected record must allow both update and permanent delete to merge."* |
| any target missing, or a `null` where a boolean belongs | `Unknown` | `Unavailable` | *"Record permissions could not be loaded for the selected records. Merge stays disabled until the server answers."* |
| an error frame (over-cap, non-uuid) | — | `Unavailable` via `selection_permissions_error` | the honest load-failure message, not a permission claim |

Anchors: `merge_permission_decision` `:222-228`, `merge_gate_message` `:255-262`, the memo
`record_index.rs:3533`, the two render arms `record_index.rs:4928-4929`. Fail-closed is preserved on purpose:
`record_allows_merge_permissions` (`:208-210`) still requires `Allowed` for the action to run, so a server that
answers nothing keeps merge off — the fix changes the *wording*, and the gate only opens when the booleans say so.

## Which measured reference legs this contract is written against

The reference frames are the census lane's `PR-*` captures in `rust/parity/metadata-op-extra-2026-12-04/`:
`at-limit-100` answers 100 rows for 100 targets, `interleaved-objects` 3 rows for 3, `rp-real-pair-sub` 1 row.
The port answers **0 rows on every one of those legs today**, which is the whole defect. `PR-6` (empty entry)
and `PR-28` (empty list) already match and should keep their frames — they are the proof that an empty
*request* is not the bug.

## Self-check without this lane's bundle

```
curl -s http://127.0.0.1:<port>/metadata \
  -H 'authorization: Bearer <port token>' -H 'content-type: application/json' \
  -d '{"query":"query RecordPermissions($targets: [RecordTargetInput!]!) { recordPermissions(targets: $targets) { objectMetadataId recordId permissions { canRead canUpdate canDelete canSoftDelete } } }","variables":{"targets":[{"objectMetadataId":"<oid>","recordId":"<rid-1>"},{"objectMetadataId":"<oid>","recordId":"<rid-2>"}]}}'
```

Passing means: `data.recordPermissions` has length 2, each entry's `objectMetadataId` equals the string sent,
and `permissions.canUpdate` / `permissions.canDelete` are `true`/`false` — not `null`, not absent. Length 0 on a
well-formed request is the failure this contract exists to close.

## Pins that lock the expectation (all on the lane tip, `cargo test -p nudge-front-app --bins`)

`an_unanswered_target_gates_as_unavailable_not_denied`, `an_explicit_refusal_still_gates_as_denied`,
`a_fully_answered_grant_opens_the_gate`, `merge_gate_follows_destroy_permission_and_never_soft_delete`,
`missing_record_permission_results_fail_closed`. Flip log: `rust/parity/frontui/merge-gate/flip.log` — each of
the two flips reddens exactly one leg (`rc=101`) and both restores came back byte-identical.
