# Frontend-query acceptance for the `/metadata` selection validator (task #246), measured 2026-12-03

Lane `feature/md-error-envelope`, worktree `.worktrees/md-error`. Batch O held the branch out because
`metadata/api/selection.rs` now validates the `commandMenuItems` root, and the port's own frontend sent
a document that root does not serve. This file records the measurement of that collision, the test that
pins it, and the proof that the test fails when the validator is bypassed.

Every number below was measured on the tree where the collision no longer exists: the lane merged batch P
main `89fd74fe` (commit `7da95315`), which is where the command-menu caller itself landed, and the inventory,
the expectation vector and the live captures were all re-run on that tree. Earlier syncs are `e07e349a` and
`ee1f155f` (main `4996db01`, the two post-merge batch O fixes recorded in `HANDOFF.md` H7); their `-m6` logs
are superseded by the `-p7` logs named in the table, and the batch O numbers they produced are kept only where
this file says "before the merge".

## Commands that produced this file

| what | command | output |
| --- | --- | --- |
| inventory of frontend query constants | `python3 rust/parity/md-error/frontend-metadata-queries.py rust/parity/md-error/frontend-metadata-queries.json` | `query constants found: 62`, `Metadata via function-body: 31`, `Metadata via helper-call: 16`, `Metadata via nearest-site: 1`, `Metadata via struct-field: 2`, `Core via function-body: 7`, `Core via nearest-site: 2`, `unattributed: 3`; `distinct metadata roots: 42` (50 metadata rows). Re-run on the batch P tree as `TOOL_RC=0` with the JSON written to `/tmp/mderr-inv-p7.txt`: the set is identical to the batch O measurement except one row, `crates/front-app/src/records.rs::COMMAND_MENU_ITEMS_QUERY`, whose `query`/`pieces` now hold the shipped argless document (1 piece → 8) and whose attribution moved `function-body` → `helper-call`, which is why those two counts differ. |
| fmt leg | `cargo fmt --all --check` | `FMT_RC=0`, 0 diff lines (`/tmp/mderr-fmt-p7.log`) |
| selection leg | `cargo test -j 2 -p nudge-server --lib -- metadata::api::selection::tests` with `CARGO_TARGET_DIR=/tmp/nudge-target-md-error`, `TEST_METADATA_REDIS_URL=redis://127.0.0.1:6380/15` | `test result: ok. 83 passed; 0 failed; 0 ignored; 0 measured; 2376 filtered out`, `SELECTION_RC=0` (`/tmp/mderr-sel-p7.log`) |
| whole-module leg | `cargo test -j 2 -p nudge-server --lib -- metadata::api` | `test result: ok. 333 passed; 0 failed; 0 ignored; 0 measured; 2126 filtered out`, `METADATA_API_RC=0` (`/tmp/mderr-full-p7.log`) |
| clippy leg | `cargo clippy -j 2 -p nudge-server --all-targets -- -D warnings` | `CLIPPY_RC=0`, `0` lines matching `^(warning\|error)` (`/tmp/mderr-clippy-p7.log`) |
| port build + server for the live leg | `cargo build -j 2 -p nudge-server --bins` then `bash rust/parity/meta-converge/run-port-server.sh /tmp/nudge-target-md-error 3112 /tmp/mderr-server-p7.log` | `BUILD_RC=0` (`Finished` in 3m 03s, `BIN_MTIME=Dec 3 14:52`), `PID=45281 PORT=3112`, log line `nudge server listening port=3112`; stopped with `/bin/kill 45281` → `KILLED=45281` |
| two-sided validation leg | `python3 rust/parity/md-error/validate-front-queries.py 3112 after` | `CAPTURE_RC=0` (`/tmp/mderr-cap-p7.log`), `rust/parity/md-error/validate-front-queries-after.txt` + `.json`, verdict section quoted below |
| two-sided command-menu read leg | `python3 rust/parity/md-error/probe-cmd-menu-read.py 3112` | the four lines quoted under "The test"; `/tmp/mderr-cmdmenu-p7.txt`, `PROBE_RC=0`, server stopped as `KILLED=45281` |
| static mirror of assertion 1 (no cargo) | a python copy of the same `squash` + ordered-cursor scan + adjacency (inter-piece gap ⊆ `"` `,` `(`) + join equality, run over the 50 metadata rows from `rust/` so `row["file"]` resolves the way `env!("CARGO_MANIFEST_DIR")/../../` does | `metadata rows checked: 50`, `static guard failures: 0`, `gap-rule violations: 0` |


The 3 unattributed constants (`front-core/src/file_upload.rs` `COMPLETE_FILE_UPLOAD_MUTATION`,
`ABORT_FILE_UPLOAD_MUTATION`, `front-core/src/sse.rs` `ON_EVENT_SUBSCRIPTION_QUERY`) carry no
`Endpoint::` selector in their own file, so they are not in the metadata set; the script prints them
rather than guessing a plane.

## The two-sided verdict

Both sides were posted ANONYMOUSLY, which is what makes the reference leg safe: validation runs before
the credential guard on both engines, so a row that passes the selection layer stops at the guard and
no resolver writes (`rust/parity/auth-transport/probe-roots.py` uses the same argument).

| capture | rows with no selection-layer error | rows whose only bucket is `Missing authentication token` on both sides |
| --- | --- | --- |
| reference `:3001` | 50/50 | 31 |
| port `:3112` (this lane) | 50/50 | 31 |

Measured by `python3 rust/parity/md-error/validate-front-queries.py 3112 after` on the batch P tree
(`/tmp/mderr-cap-p7.log`, `CAPTURE_RC=0`; the artifact is
`rust/parity/md-error/validate-front-queries-after.txt`, whose `== verdict` section holds the two 50/50
lines and `selection-message disagreements between the two sides: 0`, and the 31 comes from
`validate-front-queries-after.json`: 50 rows per side, 31 rows where `auth` is the only bucket on both sides,
32 on the port alone). The counts are 50 rather than the batch O capture's 49 because the rejected
`paging`/`filter`/`edges` document is no longer what the app ships: on the pre-merge tree both sides failed
that one row (`reference=['Unknown argument "paging" on field "Query.commandMenuItems".',
'Unknown argument "filter" on field "Query.commandMenuItems".',
'Cannot query field "edges" on type "CommandMenuItem".']` against `port=['Cannot query field "edges" on type
"CommandMenuItem".']`), which is the collision this task was opened for. The arg-arity half of that older
disagreement is still true of the root itself and stays open below — the shipped document simply no longer
exercises it.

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
   read from, **nothing but source scaffolding sits between them**, and their join still equals the
   inventoried `query`. A `concat!`-built document (main's `auth_pages/steps.rs` onboarding operations, and
   the shipped `records.rs` command-menu read) cannot be matched as one string — the `", "` separators are
   part of the source — so the guard walks the pieces with a cursor. Between two located pieces the squashed
   source must contain only `"`, `,` and `(` (`metadata/api/selection.rs:16196`); without that adjacency
   rule a piece whose tail was deleted still matches as a prefix of the source literal, which is exactly the
   tamper the second proof below applies. A client-side edit drops 1a, an edited inventory text drops 1b or 1c;
2. `is_validated_root(root)` holds, with the exceptions pinned as a set (today exactly `getRoles`);
3. the selection-class messages are empty for every row — the vector `expected` at
   `metadata/api/selection.rs:16223` is empty for all of them, which is what the batch P merge of the
   command-menu caller made possible (until then `crates/front-app/src/records.rs::COMMAND_MENU_ITEMS_QUERY`
   was pinned to `Cannot query field "edges" on type "CommandMenuItem".` because that was the document the
   app actually shipped);
4. every other message is a variable-coercion message (`of required type`, `Variable "$`,
   `Expected value`), so a new error class cannot slip through unclassified.

`metadata/api/selection.rs:16248` `the_command_menu_read_the_cmd_menu_lane_sends_validates` pins the
document the cmd-menu caller now sends (`feature/cmd-menu-callers` `47d5a228`, landed on main `89fd74fe`,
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
branch read: main, document length: 633
```

(`PROBE_RC=0` in `/tmp/mderr-cmdmenu-p7.txt`, from `python3 rust/parity/md-error/probe-cmd-menu-read.py 3112`
against the lane server booted on `:3112`, then stopped as `KILLED=45281`.)

The tool takes the branch as its second argument and defaults it to `main` now that `47d5a228` landed there
inside `89fd74fe`; the batch O run passed `feature/cmd-menu-callers` explicitly and got the same four lines
(`/tmp/mderr-cmdmenu-m6.txt`). Reading the literal from git rather than from this worktree is what lets the
probe post the document the caller actually ships, and the `document length: 633` it prints equals the
inventored `crates/front-app/src/records.rs::COMMAND_MENU_ITEMS_QUERY` `query` field — 633 characters across
those same 8 `concat!` pieces — which ties the live request back to the document the Rust test pins.

## Non-vacuity proofs

Three red runs were measured on the batch P tree, each reverted byte-for-byte (`cmp` against the `/tmp`
backups, reported as `SEL_RESTORED=ok` and `INV_RESTORED=ok` in `/tmp/mderr-nonvac-p7.log`, which carries the
whole chain's markers). After the three, the unmodified tree was re-run as
`cargo test -j 2 -p nudge-server --lib -- metadata::api` → `333 passed; 0 failed; 2126 filtered out`,
`FULL_RC=0` (`/tmp/mderr-full-m.log`).

*Bypass the validator* — delete the `ROOT_FIELDS` entry at `metadata/api/selection.rs:4024`, run
`cargo test -j 2 -p nudge-server --lib -- metadata::api::selection::tests`:

```
test metadata::api::selection::tests::every_metadata_query_the_frontend_emits_meets_the_selection_validator ... FAILED
test metadata::api::selection::tests::the_command_menu_read_the_cmd_menu_lane_sends_validates ... FAILED
test metadata::api::selection::tests::only_reference_exposed_roots_are_validated ... FAILED
test metadata::api::selection::tests::the_command_menu_items_rejections_carry_only_the_code_extension ... FAILED
test metadata::api::selection::tests::the_command_menu_items_root_validates_selections_like_the_reference ... FAILED
test result: FAILED. 78 passed; 5 failed; 0 ignored; 0 measured; 2376 filtered out
BYPASS_RC=101
```

(`/tmp/mderr-bypass-m.log`. Panic sites as printed, and since that run deletes one source line each sits one
below the restored-tree number: `:12753` is the `assert!(is_validated_root("commandMenuItems"))` pin at
`:12754`, `:16235` is the `getRoles`-only exception-set assert at `:16236`, `:16259` is the
`is_validated_root("commandMenuItems")` check inside `the_command_menu_read_the_cmd_menu_lane_sends_validates`
(`fn` at `:16248`) at `:16260`, and `:15987` / `:16032` are `:15988` / `:16033` in
`the_command_menu_items_root_validates_selections_like_the_reference` (`fn` at `:15987`) and
`the_command_menu_items_rejections_carry_only_the_code_extension` (`fn` at `:16027`).)

*Edit the inventory text* — drop `shortLabel` from the inventoried `COMMAND_MENU_ITEMS_QUERY` `query`
field only, leaving `pieces` intact, same command:

```
assertion `left == right` failed: crates/front-app/src/records.rs::COMMAND_MENU_ITEMS_QUERY inventory text is not the join of the pieces read from crates/front-app/src/records.rs
test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 2458 filtered out
TAMPER_JOIN_RC=101
```

(`/tmp/mderr-tamperB1-m.log`, panic at `metadata/api/selection.rs:16203` — the join equality, so an edited
capture file cannot silently redefine what the client sends.)

*Edit both the inventory text and its pieces* — drop `shortLabel` from `query` **and** from `pieces`. This is
the tamper that the ordered cursor scan alone cannot see once the document is `concat!`-built: the shortened
piece is still a prefix of the source literal, so it matches and the cursor simply lands inside the untouched
text. The adjacency rule is what turns it red:

```
crates/front-app/src/records.rs::COMMAND_MENU_ITEMS_QUERY pieces are not adjacent source literals: "shortLabel\",\""
test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 2458 filtered out
TAMPER_PIECE_RC=101
```

(`/tmp/mderr-tamperB2-m.log`, panic at `metadata/api/selection.rs:16196` — the gap between two located pieces
must hold only `"`, `,` and `(`, so the leftover source text `shortLabel","` between piece 3 and piece 4 is
itself the evidence that the inventory no longer matches the file. The same tamper measured on the batch O
tree — where that row was a single whole literal — failed one assert earlier, at the scan, with
`no longer sends the inventoried piece`; that output is quoted in the `a4913a24` version of this file, since
`/tmp` only keeps the newest run. Both shapes of the document are therefore covered.)

## Rows this leaves open

- The port still accepts `paging`/`filter` on `commandMenuItems` where the reference emits two
  `Unknown argument` messages — measured on the batch O capture, quoted in the `a4913a24` version of this
  file, and still true of the root because nothing about the table changed since. The shipped document no
  longer exercises it, so this is now a differ-visible contract gap rather than a caller break. The fix is one
  entry in `ARG_SPECS` — `("commandMenuItems", &[]),` beside the other zero-arg metadata roots
  (`metadata/api/selection.rs:5223-5230`) — and it still needs its own leg: the service-layer command-menu
  tests call the root with `paging`/`filter` (`metadata/api/service.rs:5560`, `:5651`, `:5696`, `:5789`,
  `:5843`, `:5916`, `:5936`) through `run_query`, which does not reach `selection::validate`, so they stay
  green, but the differ battery will see three new messages for that root. Handed to
  `rust/parity/md-error/HANDOFF.md` row H6.1.
- `getRoles` is the one metadata root the frontend reads that the router never sends through
  `selection::validate` (`metadata/api/selection.rs:16236-16244` pins that set), so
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
