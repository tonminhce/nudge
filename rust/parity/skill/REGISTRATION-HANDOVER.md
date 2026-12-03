# Skill root registration - handover

`registration-patch.txt` (this directory) wires the ported `crate::skill` module into the
`/metadata` GraphQL plane. It is delivered as a patch because
`rust/crates/server/src/metadata/api/**` belongs to another live lane in this batch, so the
skill lane never edits those files.

Generated against `rust/crates/server/src/metadata/api/{handlers.rs,operation_kind.rs,service.rs}`
as they stand on `feature/skill-plane` at `1d9be3f4` (base `6027a0b7`). Re-run the checks below
after the owning lane's commits land, the hunk offsets will move.

## Apply checks recorded on 2026-12-03

| command | working directory | rc |
| --- | --- | --- |
| `git apply --check rust/parity/skill/registration-patch.txt` | worktree at `1d9be3f4` | 0 |
| `patch -p1 --dry-run < rust/parity/skill/registration-patch.txt` | worktree at `1d9be3f4` | 0 |
| `git apply --check .worktrees/skill-plane/rust/parity/skill/registration-patch.txt` | main checkout at `004c0d0e` | 0 |

The third row is the useful one: the patch still lands on the current `main` even though the
owning lane has moved since this lane's base, because none of the three anchor regions changed.

Neither command applied anything; the worktree files are untouched by the skill lane.

The patch is not compile-tested here: applying it would edit files this batch assigns to another
lane. The constructs follow existing crate idioms - a module-level `&[&str]` table
(`metadata/api/operation_kind.rs:142 SUBSCRIPTION_ROOTS`) tested with `slice::contains` on a `&str`
(`metadata/api/handlers.rs:2321`), and a match arm of the shape used at
`metadata/api/handlers.rs:244-253`. The receiving lane's gate is the compile proof.

## What the patch does

1. `metadata/api/handlers.rs:117` - adds `const NULL_PRESERVING_ROOTS: &[&str] = &["skill"];`
   above `pub async fn dispatch`.
2. `metadata/api/handlers.rs:254` - inserts a dispatch arm before the catch-all
   `name if super::service::stub_root(name).is_some() => stub_root(ctx).await,` for the seven
   roots `skills skill createSkill updateSkill deleteSkill activateSkill deactivateSkill`,
   forwarding to `crate::skill::dispatch(ctx)`. The arm is placed before the stub arm so the
   stub default cannot answer first while the `STUB_ROOTS` entries still exist.
3. `metadata/api/handlers.rs:262` - the projection guard
   `node.is_null() && super::service::stub_root(operation_name).is_some()` gains
   `|| NULL_PRESERVING_ROOTS.contains(&operation_name)`. Without this, a `skill(id:)` miss that
   correctly returns `Value::Null` is re-expanded by `service::project`
   (`metadata/api/service.rs:2178`, a `None` per selected field, `service.rs:2203`) into an object
   whose fields are all null, instead of the JSON null the reference answers.
4. `metadata/api/operation_kind.rs:3` `ROOT_KINDS` - gains the seven names with the kinds the
   reference declares: `skill`/`skills` Query; `createSkill`/`updateSkill`/`deleteSkill`/
   `activateSkill`/`deactivateSkill` Mutation.
5. `metadata/api/service.rs:10755` `STUB_ROOTS` - loses the same seven entries, which stood at
   `11267 skill`, `11272 skills`, `11332 activateSkill`, `11582 createSkill`,
   `11602 deactivateSkill`, `11697 deleteSkill`, `12362 updateSkill`.

## Constraints the patch respects

- `metadata/api/operation_kind.rs:204-216` asserts `shared == SUBSCRIPTION_ROOTS`: a name may not
  appear in both tables. That is why the seven entries move rather than being duplicated.
- `metadata/api/operation_kind.rs:212-216` asserts the union size is 477. Moving seven names keeps
  that count at 477, so no test constant changes.
- The generic shape validation for these roots already exists and needs no addition:
  `metadata/api/selection.rs:4208-4209` (`skill`, `skills` -> `Skill`),
  `4233`, `4301`, `4305` (`activateSkill`, `createSkill`, `deactivateSkill` -> `Skill`),
  `4795-4796`, `4823`, `4894`, `4898` (the `ROOT_TYPE_TEXTS` nullability rows), and the argument
  specs at `5961-5962`, `5991`, `6326`, `6362`. `ARG_SPECS` declares `id: UUID!` required for
  `skill`, `updateSkill`, `deleteSkill`, `activateSkill`, `deactivateSkill` and `input` for
  `createSkill`/`updateSkill`, which is what the module's `input_argument` reads.
- `rust/crates/server/src/lib.rs:16` currently declares `pub mod skill;`. `pub` is required while
  nothing outside the crate calls it, otherwise `-D warnings` fails the crate on dead code. Once
  this patch lands the declaration can go back to `mod skill;`.

## Checks the receiving lane should run after applying

- `cargo test -j 2 -p nudge-server --lib metadata::api::` - the operation-kind and stub-shape
  suites are the ones this patch touches.
- `cargo test -j 2 -p nudge-server --lib skill::` - the module's own suite
  (`rust/crates/server/src/skill/tests.rs`).
- `rust/tools/api-surface-diff.py` - the seven roots stop being reported as stub-declared. The
  tool reads both tables, so confirm the declared-root leg still counts them after the move.

## Deliberately left out of the patch

- The wider null rule. `handlers.rs:262` only preserves null for stub roots today, and several
  ported single-record handlers already return a top-level `Value::Null` node:
  `handlers.rs:2487`, `handlers.rs:2585`, `handlers.rs:2653`, `handlers.rs:4300`,
  `menus.rs:167`, `page_layouts.rs:177`, `views.rs:164`. For each of those the current response is
  an all-null object rather than null, which is a divergence from a graphql-js executor. Fixing it
  generally means deriving nullability from `selection.rs:4559 ROOT_TYPE_TEXTS`
  (`!type_ref.ends_with('!')`) and re-measuring every root that flips, which is the metadata-api
  lane's call, not this one's. The patch therefore names `skill` explicitly.
- `metadata/api/errors.rs:195-198` builds each per-name summary count as
  `failures.iter().map(|failure| failure.errors.len()).sum()`, i.e. individual field errors, where
  upstream counts failed validations per metadata name
  (`packages/twenty-server/src/engine/workspace-manager/workspace-migration/interceptors/utils/build-metadata-validation-error-payload.util.ts:62-64`,
  `summary[metadataName] = failedMetadataValidation.length`). The skill module routes its
  validation failures through `GraphQlError::builder_failure`, so it inherits that difference.
  `errors.rs` is in the other lane's ownership, so the skill lane only records it.
