# #136 — `__typename` beside a root field on `/metadata` (two-sided, 2026-12-03)

Verdict: **no source change needed**; main's seam already answers the reference's shape at the response
level. Measured with both servers live, not by reading code.

## What was asked

The reference excludes the meta field from its "one root field per query" rule, so
`query{ __typename objects(paging:{first:1}){…} }` returns *both* keys instead of erroring. Row #136
claimed the port rejected the same document.

## Where the seam lives

- `metadata/api/graphql.rs:275` — `select_metadata_root`, which counts the roots at `:297-301`
  (`.filter(|field| !is_meta_typename(field))`) and only then applies `data_roots > 1` at `:303`
  → `more_than_one_root_field`.
- `metadata/api/graphql.rs:322` — a meta field is `field.name == "__typename"` with an empty selection
  and no arguments; that is what keeps the two argument/selection error cases on the error path.
- `metadata/api.rs:418-426` — for every collected key, `data.insert(key, type_name.clone())` where
  `type_name` is `json!(selection::root_type_name(selected.kind))`.
- `root_typename_field_errors` (`graphql.rs:326`) — emits `Unknown argument "x" on field "Query.__typename".`
  and the `String!` no-subfields message.

## Measurement

Probe `probe-typename-alongside-root.py`, capture
`reference-captures-2026-12-03/mc-136-typename-two-sided.json`, console
`measures-2026-12-03/mc-136-twosided.log`.

Reference: `http://127.0.0.1:3001` with `Host: ws-17jjf9u2w16ju9hkk0noxopgi.localhost:3001` and a token
minted through `rust/tools/mint-reference-token.py` (workspace `146e25fe-b7ca-4e0d-8e59-2c51e63d27e2`).
Port: `http://127.0.0.1:3051`, a `nudge-server` built from this worktree by `serve-port.sh`
(`PORT_READY=1 HTTP=200`), token minted by `rust/tools/mint-port-token.py`. Every document is a query —
neither side was written to.

| case | reference | port |
| --- | --- | --- |
| `differ-case` (`__typename` first) | `data keys=['__typename','objects']` | same |
| `typename-last` | `data keys=['__typename','objects']` | same |
| `typename-aliased` (`t: __typename`) | `data keys=['objects','t']` | same |
| `typename-alone` | `data keys=['__typename']` | same |
| `typename-beside-currentUser` | `data keys=['__typename','currentUser']` | same |
| `__typename(x: 1)` | `GRAPHQL_VALIDATION_FAILED` — `Unknown argument "x" on field "Query.__typename".` | same code and message |
| `__typename { bogus }` | `GRAPHQL_VALIDATION_FAILED` — `Field "__typename" must not have a selection since type "String!" has no subfields.` | same code and message |
| core control `{ __typename people(first:1){…} }` on `/graphql` | `BAD_USER_INPUT` — `This query cannot be executed as a single request. Please split it…` | same |

8 of 8 cases match, including the alias case (the port inserts the value under the alias `t`, which is the
reference behaviour and the reason the merge in `api.rs` keys off the collected name rather than a
literal). The core plane still enforces its own single-root rule, so this is a `/metadata`-only
allowance on both sides.

## What this does not claim

The comparison is over the response `data` keys, the error `code`, and the first error message truncated
to 70 characters. Extensions beyond `code`, `locations`, and message ordering were not diffed here; those
belong to the error-transport rows.

## Addendum (same day, tree `83f93e21`): the validator-level half

The coordinator later asked whether the selection validator's leaf rule would reject the front-app's
exact document once `commandMenuItems` becomes a validated root — with instructions to STOP rather
than loosen the leaf rule if it does. Measured on the current tree (`cmd-menu-233/` artefacts):

- The document `front-app/src/records.rs:64` emits on main — `query FindManyCommandMenuItems {
  commandMenuItems { ...CommandMenuItemFields __typename } }`, an argless root with a `__typename`
  sibling beside the fragment spread — **passes** `selection::validate` with an empty error list
  (`metadata/api/selection.rs:12768`,
  `the_live_command_menu_document_passes_the_selection_validator`).
- The mechanism is `validate_selection` (`selection.rs:11915`) skipping `TYPENAME` siblings; the leaf
  rule never sees the meta field. The `__typename` branch inside `introspection_errors`
  (`selection.rs:12494`, gated on `OperationKind::Subscription` at `:12497`) is not involved.
- The three table entries that make the root validated are each flip-proven load-bearing
  (`cmd-menu-233/COMMAND-MENU-VALIDATION.md`, flips f-a/f-b/f-c red 101 / green 0).

So the STOP condition was not reached and the leaf rule stands unchanged. #136 is closed at both
levels on this tree: response level by the 8/8 capture above, validator level by the passing fixture
plus the flips — and the legacy connection-shaped caller (`records.rs:62` on this branch) fails
exactly the way the reference fails it (`cmd-menu-233/port-command-menu-after.txt`).
