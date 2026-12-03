# Frontend-query acceptance for the `/metadata` selection validator (task #246), measured 2026-12-03

Lane `feature/md-error-envelope`, worktree `.worktrees/md-error`. Batch O held the branch out because
`metadata/api/selection.rs` now validates the `commandMenuItems` root, and the port's own frontend sent
a document that root does not serve. This file records the measurement of that collision, the test that
pins it, and the proof that the test fails when the validator is bypassed.

Every number below was measured on the tree after the lane merged main twice — `e07e349a` (batch O's four
merges) and `ee1f155f` (main `4996db01`, the two post-merge fixes recorded in `HANDOFF.md` H7). Main has
since moved one commit further to `f20855b1`, whose only change is the 29-line batch O verdict stamp inside
`rust/UI_PARITY.md`; nothing re-measured here depends on it.

## Commands that produced this file

| what | command | output |
| --- | --- | --- |
| inventory of frontend query constants | `python3 rust/parity/md-error/frontend-metadata-queries.py rust/parity/md-error/frontend-metadata-queries.json` | `query constants found: 62`, `Metadata via function-body: 32`, `Metadata via helper-call: 15`, `Metadata via nearest-site: 1`, `Metadata via struct-field: 2`, `Core via function-body: 7`, `Core via nearest-site: 2`, `unattributed: 3`; `distinct metadata roots: 42` (50 metadata rows) |
| fmt leg | `cargo fmt --all --check` | `FMT_RC=0` |
| selection leg | `cargo test -j 2 -p nudge-server --lib -- metadata::api::selection::tests` with `CARGO_TARGET_DIR=/tmp/nudge-target-md-error`, `TEST_METADATA_REDIS_URL=redis://127.0.0.1:6380/15` | `test result: ok. 83 passed; 0 failed; 0 ignored; 0 measured; 2331 filtered out`, `SELECTION_RC=0` (`/tmp/mderr-test-m6.log`) |
| whole-module leg | `cargo test -j 2 -p nudge-server --lib -- metadata::api` | `test result: ok. 333 passed; 0 failed; 0 ignored; 0 measured; 2081 filtered out`, `METADATA_API_RC=0` (`/tmp/mderr-full-m6.log`) |
| clippy leg | `cargo clippy -j 2 -p nudge-server --all-targets -- -D warnings` | `CLIPPY_RC=0`, `0` lines matching `^(warning\|error)` (`/tmp/mderr-clippy-m6.log`) |
| port build + server for the live leg | `cargo build -j 2 -p nudge-server --bins --manifest-path rust/Cargo.toml` then `bash rust/parity/meta-converge/run-port-server.sh /tmp/nudge-target-md-error 3112 /tmp/mderr-server-m6.log` | `BUILD_RC=0`, `BIN_MTIME=Dec 3 14:22`, `PID=52805 PORT=3112`, log line `nudge server listening port=3112`; stopped with `/bin/kill 52805` → `KILLED=52805` |
| two-sided validation leg | `python3 rust/parity/md-error/validate-front-queries.py 3112 after` | `CAPTURE_RC=0`, `rust/parity/md-error/validate-front-queries-after.txt` + `.json`, verdict section quoted below |
| two-sided command-menu read leg | `python3 rust/parity/md-error/probe-cmd-menu-read.py 3112 feature/cmd-menu-callers` | the four lines quoted under "The test"; `/tmp/mderr-cmdmenu-m6.txt`, `PROBE_RC=0`, server stopped as `KILLED=56127` |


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
| reference `:3001` | 49/50 | 30 |
| port `:3112` (this lane) | 49/50 | 30 |

`selection-message disagreements between the two sides: 1`, and it is the row this task is about:

```
crates/front-app/src/records.rs::COMMAND_MENU_ITEMS_QUERY
  reference=['Unknown argument "paging" on field "Query.commandMenuItems".',
             'Unknown argument "filter" on field "Query.commandMenuItems".',
             'Cannot query field "edges" on type "CommandMenuItem".']
  port=['Cannot query field "edges" on type "CommandMenuItem".']
```

The 16 rows that answer coercion or resolver messages instead of the guard error are listed under
`== rows the selection layer cannot be read from on the port`; most carry an empty `{}` object variable
(`$input: CreateViewInput!`), so the missing-input-field text wins first on both sides and the row proves
nothing about field selection — for example `crates/front-app/src/dashboard.rs::CREATE_VIEW_MUTATION`
answers `Field "icon" of required type "String!" was not provided.` on both engines. Two of them are the
public roots that actually execute anonymously (`pages/onboarding.rs::SIGN_IN_MUTATION` →
`Email is not a valid email address`, `LOGIN_TOKEN_EXCHANGE_MUTATION` → `Token invalid.`), which are
fail-by-construction values. Those rows are covered by the Rust test's partition, not by the capture.

## What the lane actually changed

`commandMenuItems` was not a validated root before this lane. Main pins that:
`git show main:rust/crates/server/src/metadata/api/selection.rs` line 12753 is
`assert!(!is_validated_root("commandMenuItems"));`, and the lane's version of the same test
(`metadata/api/selection.rs:12754`) is `assert!(is_validated_root("commandMenuItems"));`. The
registration is `("commandMenuItems", "CommandMenuItem")` in `ROOT_FIELDS`
(`metadata/api/selection.rs:4024`) and `("commandMenuItems", "[CommandMenuItem!]!")` in
`ROOT_TYPE_TEXTS` (`metadata/api/selection.rs:4612`). So on main the frontend document reached the
resolver unchecked and answered `{"commandMenuItems": []}`; on the lane it meets the validator.

The rejection is the reference's own, not the lane's invention. `rust/parity/ui/reference-command-menu-items.json`
already recorded the reference answering `Unknown argument "paging"`, `Unknown argument "filter"` and
`Cannot query field "edges" on type "CommandMenuItem".` for the same document, and upstream
`command-menu-item.resolver.ts:142-149` declares `@Query(() => [CommandMenuItemDTO])` with only
injected `@AuthUserWorkspaceId`/`@AuthWorkspace` parameters — no GraphQL arguments, and a list rather
than a connection.

## The test

`metadata/api/selection.rs:16105`
`every_metadata_query_the_frontend_emits_meets_the_selection_validator` calls
`selection::validate` through `graphql::parse_request` + `select_operation` (the same helpers the
existing `messages()` helper at `metadata/api/selection.rs:14220` uses), never through
`test_support`, and asserts four things per inventoried row:

1. the row's literal `pieces` still appear, whitespace-squashed, **in order** in the front-app file it was
   read from, and their join still equals the inventoried `query`. A `concat!`-built document (main's
   `auth_pages/steps.rs` onboarding operations) cannot be matched as one string — the `", "` separators
   are part of the source — so the guard walks the pieces with a cursor instead. A client-side edit drops
   assertion 1a, an edited inventory text drops 1b;
2. `is_validated_root(root)` holds, with the exceptions pinned as a set (today exactly `getRoles`);
3. the selection-class messages equal the pinned vector — empty for every row except
   `crates/front-app/src/records.rs::COMMAND_MENU_ITEMS_QUERY`, pinned to
   `Cannot query field "edges" on type "CommandMenuItem".`;
4. every other message is a variable-coercion message (`of required type`, `Variable "$`,
   `Expected value`), so a new error class cannot slip through unclassified.

`metadata/api/selection.rs:16246` `the_command_menu_read_the_cmd_menu_lane_sends_validates` pins the
document the cmd-menu caller now sends (`feature/cmd-menu-callers` `47d5a228`,
`rust/crates/front-app/src/records.rs:63-71`: argless list root + a named `CommandMenuItemFields`
fragment) answers `Vec::<String>::new()`, that the flat `edges{node{id}}` shape still yields the one
reference message, and that the same read with a bogus field yields
`Cannot query field "bogusZzz" on type "CommandMenuItem".`. Live confirmation of the same two
requests, anonymous, from the capture run:

```
lane [plain] http=200 errors=["Missing authentication token"] dataKeys=[]
reference [plain] http=200 errors=["Missing authentication token"] dataKeys=[]
lane [bogus] http=200 errors=["Cannot query field \"bogusZzz\" on type \"CommandMenuItem\"."] dataKeys=[]
reference [bogus] http=200 errors=["Cannot query field \"bogusZzz\" on type \"CommandMenuItem\"."] dataKeys=[]
branch read: feature/cmd-menu-callers, document length: 633
```

(`PROBE_RC=0` in `/tmp/mderr-cmdmenu-m6.txt`, from `python3 rust/parity/md-error/probe-cmd-menu-read.py
3112 feature/cmd-menu-callers` against the lane server booted on `:3112`, then stopped as `KILLED=56127`.
The tool reads the literal from the branch rather than from this worktree, so the document it posts is the
one #233 sends and not the stale `records.rs` main still carries.)

## Non-vacuity proofs

Three red runs were measured on the synced tree, each reverted byte-for-byte (`cmp` against the `/tmp`
backups, reported as `SEL_RESTORED=ok` and `INV_RESTORED=ok` in `/tmp/mderr-nonvac-m6.log`). After the
three, the unmodified tree was re-run as `cargo test -j 2 -p nudge-server --lib -- metadata::api` →
`333 passed; 0 failed`, `FULL_RC=0`.

*Bypass the validator* — delete the `ROOT_FIELDS` entry at `metadata/api/selection.rs:4024`, run
`cargo test -j 2 -p nudge-server --lib -- metadata::api::selection::tests`:

```
test metadata::api::selection::tests::every_metadata_query_the_frontend_emits_meets_the_selection_validator ... FAILED
test metadata::api::selection::tests::the_command_menu_read_the_cmd_menu_lane_sends_validates ... FAILED
test metadata::api::selection::tests::only_reference_exposed_roots_are_validated ... FAILED
test metadata::api::selection::tests::the_command_menu_items_rejections_carry_only_the_code_extension ... FAILED
test metadata::api::selection::tests::the_command_menu_items_root_validates_selections_like_the_reference ... FAILED
test result: FAILED. 78 passed; 5 failed; 0 ignored; 0 measured; 2331 filtered out
BYPASS_RC=101
```

(`/tmp/mderr-bypass-m.log`. Panic sites as printed, and since that run deletes one source line each sits one
below the restored-tree number: `:12753` is the `assert!(is_validated_root("commandMenuItems"))` pin at
`:12754`, `:16233` is the `getRoles`-only exception-set assert at `:16234`, `:16257` is the
`is_validated_root("commandMenuItems")` check inside the #233-document test at `:16258`, and `:15987` /
`:16032` are `:15988` / `:16033` in `the_command_menu_items_root_validates_selections_like_the_reference`
(`fn` at `:15987`) and `the_command_menu_items_rejections_carry_only_the_code_extension` (`fn` at
`:16027`).)

*Edit the inventory text* — drop `shortLabel` from the inventoried `COMMAND_MENU_ITEMS_QUERY` `query`
field only, leaving `pieces` intact, same command:

```
test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 2413 filtered out
TAMPER_JOIN_RC=101
```

(`/tmp/mderr-tamperB1-m.log`, panic at `metadata/api/selection.rs:16196` — the join equality, so an edited
capture file cannot silently redefine what the client sends.)

*Edit both the inventory text and its pieces* — drop `shortLabel` from `query` **and** from `pieces`, which
is the tamper the old whole-string containment check would have survived:

```
crates/front-app/src/records.rs::COMMAND_MENU_ITEMS_QUERY no longer sends the inventoried piece: query { commandMenuItems(paging: { first: 500 }, filter: {}) { edges { node { id label icon isPinned ...
test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 2413 filtered out
TAMPER_PIECE_RC=101
```

(`/tmp/mderr-tamperB2-m.log`, panic at `metadata/api/selection.rs:16192` — the ordered-piece cursor scan,
which is what proves the row still describes a document the frontend file contains.)

## Rows this leaves open

- The port accepts `paging`/`filter` on `commandMenuItems` while the reference emits two
  `Unknown argument` messages (the disagreement quoted above). The fix is one entry in `ARG_SPECS`
  — `("commandMenuItems", &[]),` beside the other zero-arg metadata roots
  (`metadata/api/selection.rs:5223-5230`) — and it changes a live caller contract, so it needs its
  own leg: the service-layer command-menu tests call the root with `paging`/`filter`
  (`metadata/api/service.rs:5560`, `:5651`, `:5696`, `:5789`, `:5843`, `:5916`, `:5936`) through
  `run_query`, which does not reach `selection::validate`, so they stay green, but the differ battery
  will see three new messages for that root. Handed to `rust/parity/md-error/HANDOFF.md`.
- `getRoles` is the one metadata root the frontend reads that the router never sends through
  `selection::validate` (`metadata/api/selection.rs:16234-16242` pins that set), so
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
