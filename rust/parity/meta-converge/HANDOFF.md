# HANDOFF — meta-converge → other owners, 2026-12-03

Everything here is a hunk or a follow-up that this lane **cannot** make because the file is outside
`rust/crates/server/src/metadata/api/**`.

## 1. `rust/crates/server/src/rest_metadata/entities.rs` — the bulk of the #168 REST rows

The REST facade builds its rows by asking the port's own `/metadata` for a fixed key list. Several of
those keys **do not exist on the reference** — measured this session against
`http://127.0.0.1:3001/metadata` (see `reference-captures-2026-12-03/mc-ref-view-graphql-keys.json`,
`mc-ref-viewfield-graphql-keys.json`, `mc-ref-overrides-probe.json`):

| selection list | line | key the reference rejects | reference's own error |
| --- | --- | --- | --- |
| `VIEW_SEL` | `entities.rs:261` `overrides` | `View.overrides` | `Cannot query field "overrides" on type "View".` |
| `VIEW_SEL` | `entities.rs:264` `objectMetadataUniversalIdentifier` | same | `Cannot query field … Did you mean …` variant |
| `VIEW_SEL` | `entities.rs:269`(approx) `universalOverrides` | `View.universalOverrides` | `Cannot query field …` |
| `VIEW_FIELD_SEL` | `entities.rs:62-66` | `applicationUniversalIdentifier`, `fieldMetadataUniversalIdentifier`, `viewUniversalIdentifier`, `viewFieldGroupUniversalIdentifier`, `relationTargetFieldMetadataUniversalIdentifier` | all five rejected on `ViewField` |
| `VIEW_FIELD_SEL` | `entities.rs:67` `universalOverrides` | `ViewField.universalOverrides` | rejected; the reference suggests `isOverridden` |
| `PAGE_LAYOUT_WIDGET_SEL` | `entities.rs:149-154` | `overrides`, `applicationUniversalIdentifier`, `pageLayoutTabUniversalIdentifier`, `objectMetadataUniversalIdentifier`, `universalConfiguration`, `universalOverrides` | same family |

Each of these asks lands as a port-only key (or a null) in the REST row, which is what the differ
counts as the "#168 17 view / 10 viewField" rows. **The fix is to stop asking, not to make the node
answer.** Do not add these keys to the GraphQL node builders to satisfy the facade — the reference
proves they are not part of the contract.

Two caveats for whoever takes this:
- `VIEW_FIELD_SEL:47-72` also asks for `workspaceId`, `applicationId`, `universalIdentifier`,
  `isSystemSideEffect`, `isOverridden`, `createdAt`, `updatedAt`, `deletedAt`. Before this branch the
  port's `view_field_dto` did **not** emit those, so the facade got nulls for real contract keys. That
  half is fixed here (`metadata/api/service.rs:1534`, `metadata/api/views.rs:105`), so a REST
  re-measure after merging will move in the good direction.
- `VIEW_SEL:235` similarly asks `workspaceId` / `isSystemSideEffect`, fixed by `views.rs:75`/`:178`.

## 2. `rest_metadata` — the `position` / `configuration` asymmetry is real, not a leak

`entities.rs:144-145` selects `position` and `configuration` as **leaf** fields. After this branch the
GraphQL node answers:

- `position` → `position_node` injects `__typename` (`page_layout_position.rs:12-14`), so a REST row
  carries `position.__typename`. Main pins that shape at `collections.rs:1163-1167`.
- `configuration` → the stored JSONB **verbatim**, no `__typename` (`service.rs:1723`). The member name
  is only produced when a selection asks for it, inside `project()`
  (`service.rs:2219-2231`), so REST rows are unaffected.

That means the REST projection now differs from the reference for `position` only, and this lane
cannot say which way the reference answers a *leaf* `position` over REST — no two-sided capture exists
for that path (the reference's fixture workspace has no dashboards). If the rest-metadata owner finds
the reference omitting `position.__typename` on the REST row, the fix is in the REST projection, not
in `position_node`, because `position_node` is what main's GraphQL tests pin.

Also note for the differ: a `Source::Metadata` row for a page-layout widget can contain a nested
`__typename` inside `position` and none inside `configuration`. If the ledger treats those two the same
way it will report a false row.

## 3. `metadata/api.rs` (not in this lane's enumerated set, no change needed)

#136 was already satisfied on main: `graphql.rs:275` `select_metadata_root` discounts
`is_meta_typename` when counting roots and returns the type name; `metadata/api.rs:254-306` uses it for
the `__typename`-alone case and `:415-425` merges the sibling key into `data`. Recorded so nobody
re-implements it. The only thing owed is the two-sided capture (`#136` in `LEDGER-ROWS.md`).

## 4. `metadata/page_layouts.rs` — deliberately untouched

The md-error-convergence lane's footprint includes this file. `page_layout_nodes` is reached through
`service.rs::project()` and is exercised by `page_layout_nodes_returns_typed_layouts`
(`service.rs:9383`), which is where the #207 assertions live instead — no page_layouts.rs edit was
required.

## 5. Coordinator notes

- **The brief's reference origin is wrong.** It says `ws-17jjf9u2rgf2cjn2k3r5m7t8b.localhost`; the live
  read-only app origin is `ws-17jjf9u2w16ju9hkk0noxopgi.localhost:3001` with workspace
  `146e25fe-b7ca-4e0d-8e59-2c51e63d27e2`. Any lane that follows the brief's value gets a DNS failure or
  a workspace-claim mismatch.
- **`8618cab7` (the salvaged #227 commit) compiles.** `cargo check --all-targets` returned
  `CHECK_RC=0` on this worktree. The batch notes list it as "compiled-untested"; the compiled half is
  now true.
- **`rust/tools/api-surface-diff.py` has no stub logic at all.** `grep -c stub` returns 0. The only
  place it sends `{ root { __typename } }` is `probe_port_metadata_ops` (`:3415`), which discovers
  roots and then hits `/rest/<plural>`. So the differ cannot be the judge of what the stub responder
  answers — that is what `reference-captures-2026-12-03/mc-ref-argless.json` and
  `mc-score.txt` are for.
- **Disk is the binding constraint**, not CPU: `/System/Volumes/Data` at 99%, ~5 GiB free with ~16 live
  worktrees. This lane removed only its own `debug/incremental` (5.3 GiB) after checking `pgrep` showed
  no user for it.
- **Merge note:** `git diff --stat 1441a87b..main -- rust/crates/server/src/metadata/api/` is empty, so
  main has not touched this lane's file set since the branch point. The batch plan says take **my**
  `handlers.rs` in the `handlers.rs` collision — my edit there is the `VIEW_FIELD_COLUMNS` extension at
  `:2432` plus the exhaustive `ViewFieldRow` literal in `record_view_projection_matches_the_frontend_node_shapes`
  at `:5037`; both must survive the resolution or the crate stops compiling.
