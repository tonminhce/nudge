# Answers to the 2026-12-06 coordinator asks — measured on this checkout

Every number below came from a command run in `.worktrees/meta-converge`, measured across the branch commits that carry the work, in order: `9f00efb5` → `eacf0afb` → `1c8b3639` → `0d375482` → `53b6f818` → `4beeba3e` → `03fb8957` → `0816c58a` → `0ce7b7ae` → `8d76f87b`. Where a claim in the request does not
reproduce here, the command that shows it is named so it can be re-run.

## a) Is the `roleTarget` change published, and is it pinned?

Remote state, live `git ls-remote origin` (rc 0, 214 refs):

    316c23631e3cd131377148934c16926f021ec141  refs/heads/main
    9f00efb5571dfc994b1962f601a831d1dde1ac75  refs/heads/feature/meta-converge-2

`f6842009`, `4d745c1c` and `c0894036` match **0 lines** in that listing, so the BM9 fold and the
publish described in the request are not on `origin` as of this measurement. `origin/main` is
still `316c2363`. The main worktree's own head here is `7cf36d39`
("Record the redis accept-backlog overflow as the cause of the last three reds").

What this branch actually changes outside the metadata plane
(`git diff --numstat 316c2363..HEAD -- 'crates/**/*.rs'`):

    1   1   rust/crates/server/src/auth/two_factor.rs
    5   1   rust/crates/server/src/auth/workspace_lifecycle.rs
    23  15  rust/crates/server/src/metadata/api.rs
    711 39  rust/crates/server/src/metadata/api/handlers.rs
    1086 2  rust/crates/server/src/metadata/api/selection.rs
    326 2   rust/crates/server/src/metadata/api/service.rs

So the branch's `auth/**` delta is `+6/−2`, not `+164/−4`. The `workspace_lifecycle.rs` part is
`activate_workspace`'s roleTarget insert made idempotent (`AND NOT EXISTS (… t."workspaceId" = $1
AND t."userWorkspaceId" = $3 AND t."isSystemSideEffect" = false)`): the harness leg activates the
principal's workspace and the fixture had already bound that member, so the bare insert hit
`23505` on `IDX_ROLE_TARGET_UNIQUE_ASSIGNED_USER_WORKSPACE`. It is pinned by the
`activateWorkspace` leg of
`metadata::api::handlers::tests::the_seven_auth_carriers_reach_the_rest_services_instead_of_the_stub_defaults`,
which is red without it and green with it.

The two identifiers the request names as "in the fold" do not exist in any reachable tree:

| identifier | `git grep -l` on `HEAD` | on `origin/main` | on `7cf36d39` | `git log --all -S` | filesystem grep of all 12 worktrees |
| --- | --- | --- | --- | --- | --- |
| `assignment_target_ids_for_user` | 0 | 0 | 0 | 0 commits | 0 files |
| `workspace_membership_deactivation_demotes_stale_member_role_links` | 0 | 0 | 0 | 0 commits | 0 files |

An earlier grep of mine for `core."userWorkspace"` writes also returned 0 and was **wrong** — the
pattern's escaped quotes did not match; re-run in python it gives 30 write statements. Both
identifier searches above were re-checked with the same python path plus `git log --all -S`, so the
zero is a real absence, not that escaping bug. Because the pin is not in this checkout, the
single-test proof the request asks for cannot be run from here. The closest real coverage of the
same behaviour is `metadata::api::roles.rs:2173`
(`member_role_assignment_and_settings_round_trip`), covered by the whole-module db pass; no
`auth::workspace_lifecycle` pin was added for the `23505` fix because the live harness recreates
`nudge_workspace_test` at the start of every run, so a row-count pin there would have nothing to
reset. The deactivation reads in that file (`:153`, `:190`, `:286`) stay keyed on the exact
`userWorkspaceId`.

## b) Should the reads include `OR "userWorkspaceId" IS NULL`? No — measured on both sides

Read-only census of `twenty_ref` (no writes; `SELECT` only):

    core."roleTarget": TOTAL=76  userWorkspaceId IS NULL=9  workspaceId IS NULL=0  isSystemSideEffect=true=0
    the 9 NULL-keyed rows: 8 have apiKeyId NOT NULL, 1 has targetApplicationId NOT NULL, 0 are member-shaped
    core."userWorkspace" columns: id,userId,workspaceId,defaultAvatarUrl,locale,createdAt,updatedAt,
                                  deletedAt,inboxNotificationLevel,isInboxNotificationPreviewEnabled
    columns named "isDisabled" in core or public: 0 rows

`userWorkspaceId` is nullable on both sides, but the nullability is not "a demoted member": both
schemas declare the same check — `pg_constraint` on the reference gives

    CHK_role_target_single_entity :: CHECK ((agentId IS NOT NULL) + (userWorkspaceId IS NOT NULL)
      + (apiKeyId IS NOT NULL) + (webhookId IS NOT NULL) + (targetApplicationId IS NOT NULL) = 1)

and the port declares it identically at
`rust/crates/server/migrations/core/20260101000100_core_baseline.sql:1629` (also
`rust/baseline/core-2.61.0.sql:2000`). A row with **every** subject column NULL — which is what a
"set `userWorkspaceId = NULL` on deactivation" write produces — is rejected by that constraint on
both sides, so the stale row the hypothesis needs cannot exist. The port has no such writer either:
`SET "userWorkspaceId" = NULL` matches 0 statements and `demote` matches 0 identifiers in
`crates/server/src/**/*.rs`.

Index shapes match too: the port declares
`IDX_ROLE_TARGET_UNIQUE_ASSIGNED_USER_WORKSPACE … WHERE ("isSystemSideEffect" = false)`
(migration :3418) and `IDX_ROLE_TARGET_UNIQUE_USER_WORKSPACE_ROLE` (:3422), the same two the
reference has.

Decision: the exact-`userWorkspaceId` reads stay. Widening a member read with
`OR "userWorkspaceId" IS NULL` would fold the api-key / agent / webhook / application bindings into
a member's role set — the reference's 9 NULL rows are exactly those other subject kinds — which is
a permissions divergence, not parity. No product code changed for this item.

Port database snapshot for the same shape: `nudge_ui_parity` roleTarget `total=1, uw_null=0`.
(`nudge_workspace_test` was mid-leg when queried and reported `core.roleTarget` absent; that is a
snapshot taken against a recreated database, not a verdict.)

## c) The `GENERATED api-surface-diff` marker audit on this branch

Whole-line marker counting (`^<!-- (BEGIN|END) GENERATED <name> -->$`) :

| tree | pairs | blocks | unpaired |
| --- | --- | --- | --- |
| `HEAD` (this branch) | 7 | api-surface-diff, ui-parity-diff, motion-parity-diff, coverage-census, coverage-census-rows, front-ui-rows, coordinator-rows | none |
| `origin/main` `316c2363` | 7 | same seven | none |
| main-local `7cf36d39` | 9 | the seven + dto-field-rows + workflow-rows | none |

`git diff --stat origin/main..HEAD -- rust/UI_PARITY.md` is **empty**: this branch never touched the
ledger, so it cannot have added a block to it. `rest-2xx` matches 0 files on all three trees, and 0
occurrences inside `rust/tools/api-surface-diff.py` and `rust/tools/measure-batch-ledger.sh`. The
`2xx` strings that do exist in the differ are prose and probe-branch labels
(`for branch in ("2xx", "http-error")` at :4001 and :4090), not a ledger row kind; the row kinds the
differ emits as literals are `controller-base`, `dto-field-missing`, `verb-path`, `op-surface`.

One counting trap worth recording: an unanchored search for `END GENERATED api-surface-diff` reports
that block unpaired, because `rust/UI_PARITY.md:14555` quotes that marker in prose. Anchored
whole-line matching gives 7/7 paired on every tree.

## d) The `missing authentication token` frame now carries the subCode — measured

The harness red moved forward after the `23505` fix and died on the next assertion, which is a third
CO-1 class rather than the fixture one: fourteen carrier sites built `GraphQlError::unauthenticated(...)`
directly, so their extensions held only `code` while the reference's captured `/metadata` answer for the
same request carries `subCode` and the object-shaped `userFriendlyMessage`. `0ce7b7ae` routes all fourteen
through `from_auth_error` (the mapper already pinned at `metadata/api.rs:1655`); `8d76f87b` then runs one
leg through the served validation gate instead of past it. Measured on `nudge_ui_parity`, `-j 1`, own
target dir:

    CARRIER_RC=0  test result: ok. 1 passed; 0 failed; 2756 filtered out; finished in 1.10s
    PIN_RC=0      (the CO-1/CO-2/CO-3/CO-7/CO-9/CO-10 pin subset, 288 passed / 0 failed)
    CLIPPY_RC=0   (metadata/api.rs, api/handlers.rs, api/selection.rs, api/service.rs,
                   auth/error.rs, auth/workspace_lifecycle.rs, query/entry/rest.rs, query/entry/graphql.rs)
    FMT_RC=0      (cargo fmt --all --check)

The whole `metadata::api` module pass and the flip legs for the new helper were run after that note,
once the canonical harness released the window at 2026-12-05T21:04:35Z: the module passes on the
pushed tree (`META2_RC=0`, `422 passed; 0 failed`) once the driver exports the two redis names the
harness itself exports, and the three flip legs each produce `rc=101` from a single changed product
value. The first module attempt's seven reds were my driver's missing environment; both the mechanism
and the control are written up in `CENSUS.md` sections (r) and (s).


Correction after the fold: the two shas this draft first named, `4d745c1c` and `c0894036`, are not commits in this branch and do not exist in this clone (`git cat-file -t` reports MISSING for both, as it does for `f6842009`). They were taken from the coordinator message rather than from `git log origin/main..HEAD`, which is the mistake the rest of this file is written to avoid.

## f) The server half of `PR-MERGE-GATE` is pushed — what the census instrument will now read differently

The fix is `9b53137e` (product) with `cbf9a83f` (the flip write-up) on `feature/meta-converge-2`, both
pushed. The row itself lives in the census lane's region
(`rust/parity/coverage-census-2026-12-05/ledger-rows.md`), so nothing here edits it — this is only the
note of which port answers moved, because those rows are instrument-scored and need a re-run rather
than a hand-edit:

- `:1274` "the port's `/metadata` `recordPermissions` resolver … answers
  `{"data":{"recordPermissions":[]}}` (`http=200 bytes=33`)" no longer describes the tip. The root is
  served, so the metadata half answers one entry per deduped target grouped by first-appearance object.
- `:535` "none of the eight closes until the port's `recordPermissions` resolver stops answering one
  empty list" — that condition is now met on this branch; whether any of the eight closes is the
  re-measure's answer, not mine.
- `PR-23` / `PR-25` are a different plane: they are core `/graphql` legs where the reference itself
  answers `GRAPHQL_VALIDATION_FAILED` with `RecordTargetInput` in its words, and the port refuses
  because `recordPermissions` is a metadata carrier only. That is pinned on purpose at
  `query/entry/graphql.rs:8896`
  (`the_core_query_table_publishes_no_record_permissions_because_the_carrier_is_metadata`), so the
  surviving difference in those two rows is error count and word list, not root presence.

Two of the four flip legs were deferred because their witness is the db-backed root pin, which cannot
run while a harness holds `nudge_workspace_test`. The gate should therefore show, for
`the_metadata_record_permissions_root_resolves_each_target_the_reference_groups`: grouped order +
dedupe, the empty list, the 101-target cap, the inline execution-phase frame, and the anonymous
`UNAUTHENTICATED` frame. A red on that pin is the cap/order legs, not the helper pins — those three are
green here with `RUNNING=1` each.

## g) The 44-root `ROOT_TYPE_TEXTS` list is closed on `origin/main` already, and it was 43

Re-ran the coordinator's own comparison (`/tmp/mc-edge-check.py`, corrected in
`/tmp/mc-edge-control.out`) on three trees, so the reading is two-sided rather than one green number:

| tree | roots in the table | of the 44 listed |
| --- | --- | --- |
| `6f0cafd3` (the sha the list was measured on) | 426 | present 1, **missing 43** |
| `origin/main` now | 469 | present 44, missing 0 |
| this lane's tip `fa8ac21b` | 469 | present 44, missing 0 |

So the fold that produced the current `origin/main` carried the edges, and the tier needs no further
commit from this lane.

Two things about the list itself:

- the 44th row, `upsertRowLevelPermissionRules` → `UpsertRowLevelPermissionRulesResult`, was **not
  missing** at `6f0cafd3` — it was there twice. `0d375482` dropped the duplicate; the edge remains at
  `metadata/api/selection.rs:4926-4929`. That is the whole difference between `MISSING_ON_MAIN=44` and
  the 43 this parse reports.
- the same class of parse miss as the flip driver above: an entry rustfmt wrapped as
  `(` / `"root",` / `"Type!",` / `)` with a trailing comma does not match a one-line
  `("root", "Type")` regex. `MAIN_TABLE_ENTRIES=364` against this parse's 426 at the same sha is that
  difference, not a change in the file. Normalising `[`, `]` and `!` matters too — the list roots
  (`getRoles`, `validationRules`, every `createMany…`) are legitimately `[Type!]!` where the
  reference's row names the element type.
