# recordPermissions flip legs — measured 2026-12-06

Tree under test: `9b53137e` (this lane's tip), `dirty=0` before and after the suite.
Driver: `/tmp/mc-rp-flips2.sh`, log `/tmp/mc-rp-flips2.log`, `-j 1` into
`/tmp/nudge-target-meta-converge` while a canonical gate was live (`GATE=2` processes at start), so
only the non-db legs were run here and `NUDGE_TEST_DATABASE_URL` was unset on purpose.

## The first attempt proved nothing, and why

Attempt 1 (`/tmp/mc-rp-flips.log`) filtered with `--exact` and a **bare function name**. libtest
compares an `--exact` filter against the whole module path, so all ten legs printed
`running 0 tests` / `test result: ok. 0 passed; 0 failed; … 2761 filtered out` and exited **0**.
`RC=0` there was the exit code of a run that executed nothing — a false green on every leg including
the base. Names were then taken from `cargo test -p nudge-server --lib -- --list`, and attempt 2
stamps `RUNNING=<n>` parsed out of each leg's own `running N tests` line so an unmatched filter can
never read as a pass again. Every leg below shows `RUNNING=1`.

## Base

| pin | result |
| --- | --- |
| `metadata::api::selection::tests::a_record_permissions_uuid_target_refuses_before_the_operation_runs` | `RC=0 RUNNING=1`, `1 passed; 0 failed` |
| `metadata::api::handlers::tests::an_inline_record_permissions_target_refuses_in_the_resolver_phase` | `RC=0 RUNNING=1`, `1 passed; 0 failed` |
| `metadata::api::handlers::tests::the_record_permissions_cap_refusal_keeps_the_reference_descriptor` | `RC=0 RUNNING=1`, `1 passed; 0 failed` |
| `metadata::api::selection::tests::record_permissions_targets_the_reference_permission_dto` (pre-existing sibling) | `RC=0 RUNNING=1`, `1 passed; 0 failed` |

## Flips

| flip | single change | verdict | reading |
| --- | --- | --- | --- |
| **f1** | `handlers.rs:292` `"recordPermissions" if ctx.is_query` → `if !ctx.is_query`, so a query falls back to the stub arm | all three pins `RC=0 RUNNING=1` passed | **NO BITE on the non-db set, by construction.** No non-db leg goes through `dispatch`: the selection pin refuses in the validation pass, and the two handler pins call the helpers directly — `record_permission_frames(json!(…))` and `super::record_permission_refusal(GraphQlError::user_input(…))`. The arm's witness is the db pin (next section), which is also the house idiom: `the_invite_hash_roots_answer_the_lookup_rather_than_a_stub_node` (`handlers.rs:7994`), `sign_out_answers_the_reference_constant_rather_than_a_stub_false` (`:8179`) and `the_auth_root_sign_up_reaches_the_auth_service_instead_of_the_stub_node` (`:11363`) are all `let Ok(url) = env("NUDGE_TEST_DATABASE_URL") else { return }` legs. |
| **f2** | `selection.rs:10743-10744` — both `RecordTargetInput` fields drop their `"UUID"` kind marker (`"UUID"` → `""`) | `RC=101 RUNNING=1`, `FAILED` | **BITES.** Panic at `selection.rs:19294`, the pin's own message: *"the reference answers http 400, which is the pre-execution status"* — with the marker gone the walker treats the field like any `E:`/`I:` target, no refusal is produced, and the assertion fails. `FLIP_APPLIED f2 file_touched=1`; `anchor_hits=15` only because empty-kind rows are the registry's common shape, so the python's per-line `assert '"UUID"' in lines[i]` is what fixed the two targets. |
| **f3** | `handlers.rs:2620` — `format!("Invalid UUID: '{raw}'")` → `format!("Invalid UUID: {raw}")` | `RC=101 RUNNING=1`, `FAILED` | **BITES.** Panic at `handlers.rs:11736` shows the flipped value in `left` against the literal in `right` (`"Invalid UUID: not-a-uuid"` vs `"Invalid UUID: 'not-a-uuid'"`), so the pin compares the served text rather than re-deriving it from the helper. |
| **f4** | `graphql.rs:4007` — `const MAX_TARGETS: usize = 100` → `101` | `RC=0 RUNNING=1` passed | **NO BITE on the non-db set, also by construction.** The cap pin builds the error by hand; only the core `record_permissions` guard at `graphql.rs:4015` reads the constant, and reaching that guard requires the dispatch path. `MAX_TARGETS` has exactly two references in the crate (`:4007`, `:4015`), so the flip could not have moved anything else. |

`RESTORED … dirty_after=0` after each flip; `DONE dirty=0`.

## What the batch gate has to prove

Grep this pin name in the harness log — it is db-backed and returns early without
`NUDGE_TEST_DATABASE_URL`, so an `ok` outside a harness is not a verdict:

    the_metadata_record_permissions_root_resolves_each_target_the_reference_groups

Its legs go through `dispatch_variables_root`, so that one run is the witness for both deferred
flips: five targets of two objects answering four entries grouped by first-appearance object (the
emission order in `graphql.rs:4018-4047`, whose own flip — back to document order — has no non-db
target either), the empty list, the 101-target cap with `BAD_USER_INPUT` +
`"Too many permission targets"` + `data: null` (the leg f4 must turn green-to-red on the same tree it
gated), the inline `INTERNAL_SERVER_ERROR` frame, and the anonymous `UNAUTHENTICATED` frame.

A flip that did not bite is recorded as no-bite with its mechanism named, not dropped: f1 and f4 say
the non-db pins test the helpers and the phase gate, and nothing more. They do not weaken the arm or
the cap — those two are only pinned where they can be reached.
