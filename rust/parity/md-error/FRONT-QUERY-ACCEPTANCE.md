# Frontend-query acceptance for the `/metadata` selection validator (task #246), measured 2026-12-03

Lane `feature/md-error-envelope`, worktree `.worktrees/md-error`. Batch O held the branch out because
`metadata/api/selection.rs` now validates the `commandMenuItems` root, and the port's own frontend sent
a document that root does not serve. This file records the measurement of that collision, the test that
pins it, and the proof that the test fails when the validator is bypassed.

## Commands that produced this file

| what | command | output |
| --- | --- | --- |
| inventory of frontend query constants | `python3 rust/parity/md-error/frontend-metadata-queries.py rust/parity/md-error/frontend-metadata-queries.json` | `query constants found: 52`, `Metadata via function-body: 22`, `Metadata via helper-call: 15`, `Metadata via nearest-site: 1`, `Metadata via struct-field: 2`, `Core via function-body: 7`, `Core via nearest-site: 2`, `unattributed: 3`; `distinct metadata roots: 33` |
| two-sided validation leg | `python3 rust/parity/md-error/validate-front-queries.py 3112 after` | `rust/parity/md-error/validate-front-queries-after.txt` + `.json`, verdict section quoted below |
| port server for that leg | `bash rust/parity/meta-converge/run-port-server.sh /tmp/nudge-target-md-error 3112 /tmp/mderr-server.log` | `PID=9694 PORT=3112`, log ends `nudge server listening port=3112`; stopped with `/bin/kill 9694` |
| rust leg | `cargo test -j 2 -p nudge-server --lib -- metadata::api::selection::tests` with `CARGO_TARGET_DIR=/tmp/nudge-target-md-error`, `TEST_METADATA_REDIS_URL=redis://127.0.0.1:6380/15` | `test result: ok. 82 passed; 0 failed; 0 ignored; 0 measured; 2295 filtered out`, `SEL_RC=0` (`/tmp/mderr-acc3.log`) |

The 3 unattributed constants (`front-core/src/file_upload.rs` `COMPLETE_FILE_UPLOAD_MUTATION`,
`ABORT_FILE_UPLOAD_MUTATION`, `front-core/src/sse.rs` `ON_EVENT_SUBSCRIPTION_QUERY`) carry no
`Endpoint::` selector in their own file, so they are not in the metadata set; the script prints them
rather than guessing a plane.

## The two-sided verdict

Both sides were posted ANONYMOUSLY, which is what makes the reference leg safe: validation runs before
the credential guard on both engines, so a row that passes the selection layer stops at the guard and
no resolver writes (`rust/parity/auth-transport/probe-roots.py` uses the same argument).

| capture | rows with no selection-layer error | rows that stop at `Missing authentication token` on both sides |
| --- | --- | --- |
| reference `:3001` | 39/40 | 23 |
| port `:3112` (this lane) | 39/40 | 23 |

`selection-message disagreements between the two sides: 1`, and it is the row this task is about:

```
crates/front-app/src/records.rs::COMMAND_MENU_ITEMS_QUERY
  reference=['Unknown argument "paging" on field "Query.commandMenuItems".',
             'Unknown argument "filter" on field "Query.commandMenuItems".',
             'Cannot query field "edges" on type "CommandMenuItem".']
  port=['Cannot query field "edges" on type "CommandMenuItem".']
```

The 27 rows that answer coercion or resolver messages instead of the guard error are listed under
`== rows the selection layer cannot be read from on port`; they carry an empty `{}` object variable
(`$input: CreateViewInput!`), so the missing-input-field text wins first on both sides and the row
proves nothing about field selection. Those rows are covered by the Rust test's partition, not by the
capture.

## What the lane actually changed

`commandMenuItems` was not a validated root before this lane. Main pins that:
`git show main:rust/crates/server/src/metadata/api/selection.rs` line 12751 is
`assert!(!is_validated_root("commandMenuItems"));`, and the lane's version of the same test
(`metadata/api/selection.rs:12752`) is `assert!(is_validated_root("commandMenuItems"));`. The
registration is `("commandMenuItems", "CommandMenuItem")` in `ROOT_FIELDS`
(`metadata/api/selection.rs:4022`) and `("commandMenuItems", "[CommandMenuItem!]!")` in
`ROOT_TYPE_TEXTS` (`metadata/api/selection.rs:4610`). So on main the frontend document reached the
resolver unchecked and answered `{"commandMenuItems": []}`; on the lane it meets the validator.

The rejection is the reference's own, not the lane's invention. `rust/parity/ui/reference-command-menu-items.json`
already recorded the reference answering `Unknown argument "paging"`, `Unknown argument "filter"` and
`Cannot query field "edges" on type "CommandMenuItem".` for the same document, and upstream
`command-menu-item.resolver.ts:142-149` declares `@Query(() => [CommandMenuItemDTO])` with only
injected `@AuthUserWorkspaceId`/`@AuthWorkspace` parameters — no GraphQL arguments, and a list rather
than a connection.

## The test

`metadata/api/selection.rs:16066`
`every_metadata_query_the_frontend_emits_meets_the_selection_validator` calls
`selection::validate` through `graphql::parse_request` + `select_operation` (the same helpers the
existing `messages()` helper at `metadata/api/selection.rs:14218` uses), never through
`test_support`, and asserts four things per inventoried row:

1. the inventoried query still appears, whitespace-squashed, in the front-app file it was read from —
   a client-side edit or a trimmed inventory goes red;
2. `is_validated_root(root)` holds, with the exceptions pinned as a set (today exactly `getRoles`);
3. the selection-class messages equal the pinned vector — empty for every row except
   `crates/front-app/src/records.rs::COMMAND_MENU_ITEMS_QUERY`, pinned to
   `Cannot query field "edges" on type "CommandMenuItem".`;
4. every other message is a variable-coercion message (`of required type`, `Variable "$`,
   `Expected value`), so a new error class cannot slip through unclassified.

`metadata/api/selection.rs:16182` `the_command_menu_read_the_cmd_menu_lane_sends_validates` pins the
document the cmd-menu caller now sends (`feature/cmd-menu-callers` `47d5a228`,
`rust/crates/front-app/src/records.rs:63-71`: argless list root + a named `CommandMenuItemFields`
fragment) answers `Vec::<String>::new()`, that the flat `edges{node{id}}` shape still yields the one
reference message, and that the same read with a bogus field yields
`Cannot query field "bogusZzz" on type "CommandMenuItem".`. Live confirmation of the same two
requests, anonymous, from the capture run:

```
lane-3112 [cmd-menu 47d5a228] http=200 errors=["Missing authentication token"] dataKeys=[]
reference-3001 [cmd-menu 47d5a228] http=200 errors=["Missing authentication token"] dataKeys=[]
lane-3112 [cmd-menu 47d5a228 + bogus] http=200 errors=["Cannot query field \"bogusZzz\" on type \"CommandMenuItem\"."]
reference-3001 [cmd-menu 47d5a228 + bogus] http=200 errors=["Cannot query field \"bogusZzz\" on type \"CommandMenuItem\"."]
```

(`/tmp/mderr-cmdmenu-new.txt`)

## Non-vacuity proofs

Both red runs were measured and then reverted byte-for-byte (`cmp` against the `/tmp` backups).

*Bypass the validator* — delete the `ROOT_FIELDS` entry at `metadata/api/selection.rs:4022`, run
`cargo test -j 2 -p nudge-server --lib -- metadata::api::selection::tests`:

```
test metadata::api::selection::tests::every_metadata_query_the_frontend_emits_meets_the_selection_validator ... FAILED
test metadata::api::selection::tests::the_command_menu_read_the_cmd_menu_lane_sends_validates ... FAILED
test metadata::api::selection::tests::only_reference_exposed_roots_are_validated ... FAILED
test metadata::api::selection::tests::the_command_menu_items_rejections_carry_only_the_code_extension ... FAILED
test metadata::api::selection::tests::the_command_menu_items_root_validates_selections_like_the_reference ... FAILED
test result: FAILED. 77 passed; 5 failed; 0 ignored; 0 measured; 2295 filtered out
BYPASS_RC=101
```

(`/tmp/mderr-tamperA.log`; the inventory test panics on the pinned `getRoles`-only exception set, the
second test on `is_validated_root("commandMenuItems")`.)

*Lose a field* — drop `shortLabel` from the inventoried `COMMAND_MENU_ITEMS_QUERY` text in
`frontend-metadata-queries.json`, same command:

```
crates/front-app/src/records.rs::COMMAND_MENU_ITEMS_QUERY no longer sends the inventoried query: query { commandMenuItems(paging: { first: 500 }, filter: {}) { edges { node { id label icon isPinned ...
test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 2376 filtered out
TAMPER_RC=101
```

(`/tmp/mderr-tamperB.log`, panic at `metadata/api/selection.rs:16133`)

## Rows this leaves open

- The port accepts `paging`/`filter` on `commandMenuItems` while the reference emits two
  `Unknown argument` messages (the disagreement quoted above). The fix is one entry in `ARG_SPECS`
  — `("commandMenuItems", &[]),` beside the other zero-arg metadata roots
  (`metadata/api/selection.rs:5221-5227`) — and it changes a live caller contract, so it needs its
  own leg: the service-layer command-menu tests call the root with `paging`/`filter`
  (`metadata/api/service.rs:5474`, `:5565`, `:5610`, `:5703`, `:5757`, `:5830`, `:5896`) through
  `run_query`, which does not reach `selection::validate`, so they stay green, but the differ battery
  will see three new messages for that root. Handed to `rust/parity/md-error/HANDOFF.md`.
- `getRoles` is the one metadata root the frontend reads that the router never sends through
  `selection::validate` (`metadata/api/selection.rs:16177` pins that set), so
  `rust/crates/front-app/src/settings.rs` `ROLES_QUERY` is unchecked at the gate. The lane's
  `getRoles` selection is not registered in `ROOT_FIELDS`/`ARG_SPECS`.
- The same rejected document also shows an envelope gap on the validation path: the reference carries
  `locations: [{line, column}]` on all three `GRAPHQL_VALIDATION_FAILED` errors, the port's single error
  carries the `extensions.code` only. Full payloads side by side in
  `rust/parity/md-error/command-menu-items-envelope-2026-12-03.txt`. `GraphQlError` carries `locations: Option<Box<Value>>`
  (`metadata/api/errors.rs:26`) with a `with_location(line, column)` builder (`:40`), but
  `GraphQlError::validation` (`:97`) goes through `Self::new`, which leaves it `None` — so every
  selection error this file pins is location-less by construction. Closing it means threading the
  parsed offsets through the constructors the validator calls, which is the error-transport lane's
  shape, not this lane's tables; recorded here rather than changed.
- The inventoried query also selects `isSystemSideEffect`, which the reference rejects on
  `CommandMenuItem` (`rust/parity/ui/reference-command-menu-items.json`, `reference-shape`); the port
  accepts it because `TYPE_REGISTRY` carries it. That is an extra-field divergence, not a selection
  gate difference, and belongs to the differ's type-absent/type-extra pair (#232).
