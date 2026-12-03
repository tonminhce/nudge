# `/metadata` commandMenuItems: unvalidated root → validated root

Scope: `rust/crates/server/src/metadata/api/selection.rs` (owned by this lane).
Delegated as the md-error-envelope unblock: `metadata/api.rs:681` allowlists the root and
`front-app/src/records.rs` emits a document for it, but `is_validated_root("commandMenuItems")`
was false, so `metadata/api.rs:308` skipped `selection::validate` for every caller of that root.

## What the reference publishes (live, read-only)

Captured against `:3001` (Host `ws-17jjf9u2w16ju9hkk0noxopgi.localhost:3001`) with a minted
token; every document is a query, nothing writes. Repro:

```
python3 rust/parity/meta-converge/cmd-menu-233/probe-command-menu.py \
  rust/parity/meta-converge/cmd-menu-233/ref-command-menu REFERENCE http://127.0.0.1:3001 \
  ws-17jjf9u2w16ju9hkk0noxopgi.localhost:3001 <ref-token.json>
```

| measured fact | source row |
| --- | --- |
| return type is the flat list `[CommandMenuItem!]!`, not a connection | `NO_SELECTION` message, and `("Application","commandMenuItems","[CommandMenuItem!]!")` already in `OBJECT_FIELD_TYPES` (`selection.rs:2837`) |
| the root accepts **no** arguments — `paging` and `filter` are both `Unknown argument "x" on field "Query.commandMenuItems".` | `PAGING_ARG`, `FILTER_ARG`, `CONNECTION_LEGACY` in `ref-command-menu.txt` |
| the front-app document (argless root, `__typename` sibling beside the fragment spread, one inline fragment on the `CommandMenuItemPayload` union) answers a list carrying all 23 selected keys | `FRONT_APP_DOC` |
| unknown subfields and unknown inline-fragment types are rejected with the generic wording | `BOGUS_FIELD`, `UNION_BOGUS_INLINE`, `BOGUS_ON_ALIAS` |
| the REST facade answers 400 `{error,messages,statusCode}` for `/rest/metadata/commandMenuItems` | probed with the same token; no GraphQL validation involved |

## What this lane changed

`commandMenuItems` now follows the `navigationMenuItems` idiom — the same three tables, in the
same neighbourhood:

| entry | anchor |
| --- | --- |
| `ROOT_FIELDS` → `("commandMenuItems", "CommandMenuItem")` | `selection.rs:4013` |
| `ROOT_TYPE_TEXTS` → `("commandMenuItems", "[CommandMenuItem!]!")` | `selection.rs:4649` |
| `ARG_SPECS` → `("commandMenuItems", &[])` (empty spec = no argument accepted, which is the repo's existing way to say it, cf. `navigationMenuItems` at `:5227`) | `selection.rs:5228` |
| pin flipped: `assert!(is_validated_root("commandMenuItems"))` | `selection.rs:12764` |
| leaf-rule row added to the shared table | `selection.rs:14759` |

No leaf rule, no `validate_selection` branch and no registry entry was changed: the
`CommandMenuItem` type, its `frontComponent`/`payload` children, the `CommandMenuItemPayload`
union members and the `CommandMenuItemAvailabilityType`/`EngineComponentKey` enums were already
in `TYPE_REGISTRY` (`selection.rs:200`).

Tests added, all reaching `validate` through the module's own helpers:

- `the_live_command_menu_document_passes_the_selection_validator` (`:12768`) — front-app's exact
  document, asserts an empty error list and `!coerce`.
- `a_subfield_the_reference_command_menu_type_lacks_is_rejected_on_the_root` (`:12788`) — asserts
  the reference's message verbatim.
- `the_command_menu_root_rejects_the_legacy_connection_caller` (`:12796`) — asserts all four
  messages in the reference's order.

## Non-vacuity (each entry independently load-bearing)

`bash` legs recorded in `/tmp/mc-cmd-flip.log` (worktree copy of the flip:
`rust/parity/meta-converge/flip-cmd-menu.sh`). Removing one table line at a time, running the
named tests, restoring:

| flip | rc | the failure that names it |
| --- | --- | --- |
| `f-a-root-fields` | 101 | `selection.rs:12788` `assertion left == right failed, left: []` — the root stops being selection-validated |
| `f-b-root-type-texts` | 101 | `selection.rs:14772` `assertion left == right failed: commandMenuItems, left: []` — the leaf rule disappears |
| `f-c-arg-specs` | 101 | `selection.rs:12796` `left: ["Cannot query field \"edges\" …", "Cannot query field \"totalCount\" …"]` — the two `Unknown argument` rows vanish |
| all restored, 5 tests | 0 | `running 5 tests … ok. 5 passed` |
| `RESTORED_DIFF_LINES` | 0 | worktree identical to the snapshot |

Before/after on the whole module: `metadata::api::selection` 83/0, `metadata::api::handlers` 29/0,
`cargo fmt --all --check` 0, `cargo build --bin nudge-server` 0
(`/tmp/mc-cmd-leg.log`, `/tmp/mc-cmd-flip.log`).

## Wire evidence, two sides

`compare-sides.py` output kept at `compare.txt`: over the 16 documents, error rows compare
`kind/code/subCode/extensionKeys/message/messages`, data rows compare the envelope only —
`cases=16 matched_before=6 matched_after=16`.

Port side captured live against this lane's server on `:3051` (the binary built at 08:45Z):
`port-command-menu-before.txt` answers `DATA list[0]` for `NO_SELECTION`, `BOGUS_FIELD`,
`CONNECTION_LEGACY` and even `PAGING_LIMIT` (a port-only `BAD_USER_INPUT` about page size);
`port-command-menu-after.txt` reproduces the reference message lists on all ten error rows.

## Still open

| row | state |
| --- | --- |
| row content of the DATA rows | the reference returns one `CommandMenuItem`, the port's workspace returns none (`list[0]`), so the field values of the projected DTO are still unpinned — needs a fixture with command menu rows, not a validator change |
| `handlers.rs:3373` `wants_connection` branch | unreachable from `/metadata` now that a connection-shaped document is rejected before dispatch; whether `wants_connection` is still needed for this root by the REST facade (`menus.rs:645` uses the same helper) is unmeasured |
| the caller on this branch | `front-app/src/records.rs:62` here still sends the connection-shaped document; `main` already sends the flat one, and this lane does not own `front-app` — after the batch merge the caller is main's document, which is the one pinned by `:12768` |
| task #136 (`__typename` beside a root field) | stays OPEN. It is not what unblocked this root: `validate_selection` (`selection.rs:11915`) already skips `TYPENAME` siblings, and the `__typename` branch the parked notes found is inside `introspection_errors` (`selection.rs:12494`), gated on `kind == OperationKind::Subscription` at `:12497` |
| task #233 | WITHDRAWN, not implemented: `commandMenuItems` appears in `generated-metadata/*` only (3 + 12 hits) and zero times in the core-plane `generated/schema.ts` / `generated/graphql.ts`, and upstream's document (`findManyCommandMenuItems.ts:7`) is argless — so landing #233 would have published a root the reference does not have |

## Verdict

The delegated result (a) and (b) are both met on measurement: the front-app document passes
`selection::validate`, and `commandMenuItems` became a validated root through three table entries
that each independently break a pin when removed. The validator's leaf rule did not need to change,
so the STOP condition was not reached.
