# Row verdict: `updateWorkspaceSchemaUpgradeRun` / `WorkspaceSchemaUpgradeResult` - REFUTED

Measured 2026-12-05T16:39Z. No port code was touched: no `selection.rs` edit, no arm, no pin, no
flip. The row describes a root and a type that exist on neither side.

## What was claimed

The ledger carried this as the last STUB-ONLY row of my carrier pass: the port's `/metadata` plane
declares a Mutation `updateWorkspaceSchemaUpgradeRun` whose return type `WorkspaceSchemaUpgradeResult`
is stub-declared only, and the reference declares both with the full field set.

## The table check first (cheapest decisive step)

- `updateWorkspaceSchemaUpgradeRun` and `WorkspaceSchemaUpgradeResult` have **zero** hits in the port's
  source. Searched case-insensitively for `schemaupgrade` across
  `rust/crates/server/src` and `rust/parity` in this worktree: 0 lines. So the names are not in
  `STUB_ROOTS` (`service.rs:13506`), not in the root tables, not in the type tables, and not in any
  tracked capture on my branch or on `origin/main` (`git grep -c origin/main` over the whole tree:
  empty). A root that is not declared cannot "answer a default" - the plane refuses it at validation.
- The reference's own captured type sets agree: `origin/main` 's
  `rust/parity/coverage-census-2026-12-05/backend/cc-ref-types.json` and `cc-ref-schema-metadata.json`
  contain no `SchemaUpgrade` name among the 730 types.

## Live two-sided probe

`probe-upgrade-names.py` shape, output here as `upgrade-names-probe.json`. Reference origin
`ws-17jjf9u2w16ju9hkk0noxopgi.localhost:3001`, bearer from
`python3 rust/tools/mint-reference-token.py /tmp/nudge-ref-creds.json /tmp/mc-ref-token.json`
(token_len 668). Nothing was written; every probe used a `bogusArgument`, which cannot route.

| leg | `/metadata` | `/graphql` (core) |
| --- | --- | --- |
| control `query { __typename }` | `{"data":{"__typename":"Query"}}` http 200 | same |
| `mutation { updateWorkspaceSchemaUpgradeRun(bogusArgument:1) }` | `Cannot query field "updateWorkspaceSchemaUpgradeRun" on type "Mutation". Did you mean "updateWorkspaceMemberRole"?` | `Cannot query field "updateWorkspaceSchemaUpgradeRun" on type "Mutation".` |
| `mutation { workspaceSchemaUpgradeRun(bogusArgument:1) }` | `Cannot query field ... on type "Mutation".` | same |
| `__type(name:"WorkspaceSchemaUpgradeResult")` | `data.__type = null` | `null` |
| `__type(name:"WorkspaceSchemaUpgradeRun")` | `data.__type = null` | `null` |
| `mutation { triggerUpgradeApplication(bogusArgument:1) }` | `Unknown argument "bogusArgument" on field "Mutation.triggerUpgradeApplication".` + `Field "triggerUpgradeApplication" argument "input" of type "TriggerUpgradeApplicationInput!" is required, but it was not provided.` | `Cannot query field ...` (lives only on `/metadata`) |
| `__type(name:"TriggerUpgradeApplicationResult")` | `kind OBJECT`, fields `jobId` | `null` (core-plane introspection is disabled, so `null` there is not evidence of absence) |
| `__type(name:"TriggerUpgradeApplicationInput")` | `kind INPUT_OBJECT` | `null` |

`findUpgradeApplicationJobStatus` was probed mutation-side only, so its row here proves absence from
`Mutation`, nothing more; that root belongs to the auth lane's closed pair and is not re-opened.

### Why an earlier run of the same probe says nothing

`upgrade-names-probe-token-expired.json` is the first attempt, against the bearer left in
`/tmp/acs-ref-token.json`. Its `expiresAt` is `2026-12-02T23:36:53.928Z` and its control leg answers
`Token has expired.` on both planes, so all eight root legs came back as auth refusals and my
verdict helper labelled them `DECLARED`. That is the known false-absence direction: with a dead
bearer every root answers with a guard body, so a guard body can never prove presence. Kept as the
control artifact for this row; only the re-minted run is decisive.

## Nearest-miss pair, for the ledger's wording

The names the reference actually declares in this area are `triggerUpgradeApplication` (Mutation,
`input: TriggerUpgradeApplicationInput!`, returning `TriggerUpgradeApplicationResult { jobId }`) and
`applicationCoreGraphqlSchema`. The port declares the upgrade family too
(`metadata/api/selection.rs`: 13 hits for `triggerUpgradeApplication` / `TriggerUpgradeApplication*`,
`service.rs`: 3). The auth lane already closed that pair two-sided against the live reference and the
installed app's real row (`app-approval/REF-UPGRADE-APPLICATION.md`), so this row adds nothing and
nothing here is re-opened.

## Ledger action

- No STUB-ONLY row to close, and none to convert into a documented deliberate stub: there is no stub
  entry to point at.
- The row should be **removed** as a non-existent target, not marked closed - the same correction
  pattern as `upsertRowLevelPermissionRules`.
- Bookkeeping note measured while doing this, unrelated to the row but worth correcting before the
  next batch: `git merge-base --is-ancestor 24b71ff4 origin/main` returns false at `origin/main` =
  `7994ad3b`, and `origin/main` 's `handlers.rs` (10,731 lines) carries neither
  `the_initiate_otp_provisioning_carrier_refuses_an_impersonation_token_and_a_recovery_hold` nor the
  five `getAuthTokens*` carrier arms. My branch tip `24b71ff4` is one commit ahead of the merge base
  `8386bb47`, so the carrier block is still an unfolded lane tip, and the arming block (7 arms + the
  null-data framing + the mcp rows) is uncommitted in `.worktrees/meta-converge`.
