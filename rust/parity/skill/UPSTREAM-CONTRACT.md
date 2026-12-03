# Upstream contract — the `skill` metadata module (Twenty 2.61.0)

Source tree: `/Users/tonminh-mac/Documents/GitHub/twenty`
Reference instance: `http://127.0.0.1:3001` (container `twenty-ref`, DB `infra-db-1`, database `default`) — **read-only**
Measured 2026-12-03 against port main `6027a0b7`.

Every line reference below is `file:line` in the upstream tree. Reference-column
labels are `file:line` in this repo's port. Where the live instance could not be
exercised (entitlement gating), that is stated as such rather than inferred.

---

## 1. Where the roots live

The skill roots are **metadata-plane only**. Measured, both planes, authed with a
freshly minted reference token (`rust/parity/skill/reference-probes.json`):

| plane | root | http | verdict |
| --- | --- | --- | --- |
| `/metadata` | `skills` | 200 | `FORBIDDEN` / `subCode: PERMISSION_DENIED` |
| `/metadata` | `skill` | 200 | `FORBIDDEN` / `subCode: PERMISSION_DENIED` |
| `/metadata` | `createSkill` | 200 | `FORBIDDEN` / `subCode: PERMISSION_DENIED` |
| `/metadata` | `updateSkill` | 200 | `FORBIDDEN` / `subCode: PERMISSION_DENIED` |
| `/metadata` | `deleteSkill` | 200 | `FORBIDDEN` / `subCode: PERMISSION_DENIED` |
| `/metadata` | `activateSkill` | 200 | `FORBIDDEN` / `subCode: PERMISSION_DENIED` |
| `/metadata` | `deactivateSkill` | 200 | `FORBIDDEN` / `subCode: PERMISSION_DENIED` |
| `/graphql` | all seven | 200 | `GRAPHQL_VALIDATION_FAILED` — `Cannot query field "skills" on type "Query".` |

Measured FORBIDDEN envelope (`reference-probes.json`):

```json
{
  "extensions": {
    "code": "FORBIDDEN",
    "subCode": "PERMISSION_DENIED",
    "userFriendlyMessage": "User does not have permission."
  },
  "message": "Entity performing the request does not have permission"
}
```

The gate is the `AI` permission flag: reads require `PermissionFlagType.AI`
(`skill.resolver.ts:41-54`) and writes additionally `AI_SETTINGS`
(`skill.resolver.ts:56-72`). The reference workspace does not carry that flag, so
**no successful skill execution is capturable two-sided from this instance.** The
introspection half of the contract *is* capturable and was captured (section 2).
Behavioural rows that need a successful call stay OPEN (see section 7).

Resolver class is `@MetadataResolver(() => SkillDTO)` (`skill.resolver.ts:78`), so
the roots are registered on the metadata schema, not the core schema — consistent
with the `/graphql` rejection measured above.

---

## 2. Root signatures (live introspection, `/metadata`)

Captured to `rust/parity/skill/reference-introspection.json`. Query type has 162
fields, mutation type 299.

| kind | root | arguments (in order) | return |
| --- | --- | --- | --- |
| Query | `skill` | `id: UUID!` | `Skill` (nullable) |
| Query | `skills` | *(none)* | `[Skill!]!` |
| Mutation | `createSkill` | `input: CreateSkillInput!` | `Skill!` |
| Mutation | `updateSkill` | `input: UpdateSkillInput!` | `Skill!` |
| Mutation | `deleteSkill` | `id: UUID!` | `Skill!` |
| Mutation | `activateSkill` | `id: UUID!` | `Skill!` |
| Mutation | `deactivateSkill` | `id: UUID!` | `Skill!` |

Source agreement: `skill.resolver.ts:131` (`skills`), `:150` (`skill`,
`nullable: true`), `:171` (`createSkill`), `:180` (`updateSkill`), `:198`
(`deleteSkill`), `:219` (`activateSkill`), `:240` (`deactivateSkill`).

Note the nullability asymmetry: `skill` returns `Skill` (nullable, `:150`) but the
five mutations return `Skill!` (non-null).

---

## 3. `Skill` DTO — field list and order

Introspection order, measured (`reference-introspection.json`, `SkillType`):

| # | field | GraphQL type | deprecated |
| --- | --- | --- | --- |
| 1 | `id` | `UUID!` | no |
| 2 | `name` | `String!` | no |
| 3 | `label` | `String!` | no |
| 4 | `icon` | `String` | no |
| 5 | `description` | `String` | no |
| 6 | `content` | `String!` | no |
| 7 | `isSystem` | `Boolean!` | no |
| 8 | `isActive` | `Boolean!` | no |
| 9 | `applicationId` | `UUID` | no |
| 10 | `createdAt` | `DateTime!` | no |
| 11 | `updatedAt` | `DateTime!` | no |
| 12 | `isCustom` | `Boolean!` | **yes** |

`isCustom` deprecation reason, verbatim from the reference:

> Derived from applicationId and removed in 2.54: compare applicationId with the
> workspace custom application instead.

Source: `dtos/skill.dto.ts:14-61` declares fields 1-11 in that order; `workspaceId`
is `@HideField()` (`dtos/skill.dto.ts:49-50`) and therefore absent from the schema.
`isCustom` is not on the DTO at all — it is a `@ResolveField` on the resolver
(`skill.resolver.ts:120-129`) with `deprecationReason: IS_CUSTOM_DEPRECATION_REASON`
and computes `skill.applicationId === workspace.workspaceCustomApplicationId`.

---

## 4. Input shapes

`CreateSkillInput` (`dtos/create-skill.input.ts:8-38`), measured order:

| field | GraphQL type | source |
| --- | --- | --- |
| `id` | `UUID` (optional) | `:9-12` — `@IsUUID @IsOptional` |
| `name` | `String!` | `:14-17` — `@IsString @IsNotEmpty` |
| `label` | `String!` | `:19-22` — `@IsString @IsNotEmpty` |
| `icon` | `String` | `:24-27` — `@IsString @IsOptional` |
| `description` | `String` | `:29-32` — `@IsString @IsOptional` |
| `content` | `String!` | `:34-37` — `@IsString @IsNotEmpty` |

`UpdateSkillInput` (`dtos/update-skill.input.ts:14-49`), measured order:

| field | GraphQL type | source |
| --- | --- | --- |
| `id` | `UUID!` | `:15-18` — required |
| `name` | `String` | `:20-23` |
| `label` | `String` | `:25-28` |
| `icon` | `String` | `:30-33` |
| `description` | `String` | `:35-38` |
| `content` | `String` | `:40-43` |
| `isActive` | `Boolean` | `:45-48` — `boolean \| null`, explicit null ignored |

The `isActive` null rule is deliberate: "GraphQL accepts an explicit null for any
optional input, but isActive is never null" (`flat-skill/utils/from-update-skill-input-to-flat-skill-to-update-or-throw.util.ts:60-64`),
pinned by `'ignores a null isActive instead of storing it'`
(`flat-skill/utils/__tests__/from-update-skill-input-to-flat-skill-to-update-or-throw.util.spec.ts:92-104`).

---

## 5. Persistence shape (reference DB, read-only)

Captured to `rust/parity/skill/reference-db-schema.json`. Table `core."skill"` in
the reference **core** database (not a per-workspace schema — the row carries
`workspaceId`).

Column order by `ordinal_position`:

| # | column | type | null | default |
| --- | --- | --- | --- | --- |
| 1 | `universalIdentifier` | uuid | NO | |
| 2 | `applicationId` | uuid | NO | |
| 3 | `workspaceId` | uuid | NO | |
| 4 | `id` | uuid | NO | `uuid_generate_v4()` |
| 5 | `name` | character varying | NO | |
| 6 | `label` | character varying | NO | |
| 7 | `icon` | character varying | YES | |
| 8 | `description` | text | YES | |
| 9 | `content` | text | NO | |
| 10 | `isActive` | boolean | NO | `true` |
| 11 | `createdAt` | timestamptz | NO | `now()` |
| 12 | `updatedAt` | timestamptz | NO | `now()` |
| 13 | `isSystem` | boolean | NO | `false` |
| 14 | `overrides` | jsonb | YES | |

No `isCustom` column: it was dropped by the 2.54 upgrade command
(`skill/entities/skill.entity.ts:54-59`).

Indexes (measured):

- `PK_a5167c44f4d4e61423f7f5e43bf` UNIQUE `(id)`
- `IDX_e6398c21e6bb31b525272fac84` UNIQUE `("workspaceId", "universalIdentifier")`
  — inherited from `SyncableEntity` (`workspace-manager/types/syncable-entity.interface.ts:6-8`)
- `IDX_SKILL_APPLICATION_ID` `(applicationId)` — `skill/entities/skill.entity.ts:26`
- `IDX_SKILL_ID_IS_ACTIVE` `(id, "isActive")` — `:27`
- `IDX_SKILL_NAME_WORKSPACE_ID_UNIQUE` UNIQUE `(name, "workspaceId") WHERE ("isActive" = true)` — `:28-31`

Row count measured `0` before the probe battery and `0` after: the probes wrote
nothing. The probe payloads are invalid by construction (`name`/`label`/`content`
empty, or a non-existent UUID) and every root is additionally gated.

Entity inheritance chain: `SkillEntity` → `OverridableEntity` (`overrides` jsonb +
`isActive`, `workspace-manager/types/overridable-entity.type.ts:10-15`) →
`SyncableEntity` (`universalIdentifier` + `applicationId`,
`workspace-manager/types/syncable-entity.interface.ts:9-22`) → `WorkspaceRelatedEntity`
(`workspaceId`).

`overrides` typed `SkillOverrides` with keys `label`, `icon`, `description`,
`content`, `isActive` (`skill/entities/skill.entity.ts:17-23`). Note `name` is
**not** overridable — which is why renaming another application's skill is refused.

Standard skills (`workspace-manager/twenty-standard-application/constants/standard-skill.constant.ts:1-55`):
16 names — `workflow-building`, `data-manipulation`, `dashboard-building`,
`metadata-building`, `code-interpreter`, `xlsx`, `pdf`, `docx`, `pptx`,
`workspace-demo-seeding`, `view-building`, `roles`, `meeting-prep`, `deal-review`,
`crm-hygiene`, `enrich` — each with a fixed `universalIdentifier`.

---

## 6. Behaviour and error codes

### 6.1 Service (`skill.service.ts`)

| method | behaviour | source |
| --- | --- | --- |
| `findAll(workspaceId)` | all flat skills, mapped to DTO, **sorted by `label.localeCompare`** | `:34-47` |
| `findById(id, workspaceId)` | returns `null` when absent — does not throw | `:49-68` |
| `create(input, workspaceId)` | builds a flat skill under the workspace **custom** application, runs the migration, re-reads, returns DTO | `:70-123` |
| `update(input, workspaceId)` | resolves the target flat skill or throws, runs the migration, re-reads | `:125-189` |
| `delete(id, workspaceId)` | resolves or throws, runs the migration, returns the **deleted** flat skill (no re-read) | `:191-236` |
| `findAllFlatSkills` | active + effective only, sorted by label | `:238-250` |
| `findFlatSkillsByNames(names, …)` | `[]` for empty input, else active+effective filtered by name | `:252-271` |
| `findFlatSkillsByIds(ids, …)` | `[]` for empty input, else active+effective filtered by id | `:273-292` |
| `activate(id, wsId)` | `setIsActive(isActive: true)` | `:294-296` |
| `deactivate(id, wsId)` | `setIsActive(isActive: false)` | `:298-300` |
| `findByIdOrThrow(id, wsId)` | throws `SKILL_NOT_FOUND` | `:382-393` |

Every write goes through `validateBuildAndRunWorkspaceMigration` with
`isSystemBuild: false` and the workspace-custom application universal identifier,
then throws `WorkspaceMigrationBuilderException` with a per-verb summary message:

- create → `"Multiple validation errors occurred while creating skill"` (`:102-107`)
- update → `"… while updating skill"` (`:168-173`)
- delete → `"… while deleting skill"` (`:228-233`)
- activate/deactivate → `` `… while ${isActive ? 'activating' : 'deactivating'} skill` `` (`:359-364`)

`skills` is filtered per caller with `canCallerReachApplication(..., 'read', ...)`
(`skill.resolver.ts:140-147`); `skill` additionally runs `ApplicationTargetGuard`
(`:150-154`).

### 6.2 The activation/deactivation state machine

`setIsActive` (`skill.service.ts:302-380`) does not branch on the current value:
it loads the flat skill (throwing `SKILL_NOT_FOUND` via
`findFlatEntityByIdInFlatEntityMapsOrThrow` if absent), routes the desired
`isActive` through `dispatchIsActiveUpdateToAuthoredOverride`, stamps `updatedAt`
with `new Date().toISOString()`, runs the migration, re-reads and returns.

Consequences, each pinned by
`test/integration/metadata/suites/skill/successful-skill-activation.integration-spec.ts`:

- create defaults to `isActive: true` (`:29-50`)
- deactivate flips to `false` (`:52-62`)
- activate after deactivate flips back (`:64-79`)
- deactivating an already-inactive skill is a **no-op that succeeds** (`:81-95`)
- activating an already-active skill is a **no-op that succeeds** (`:97-111`)

So there is no "already active" error — the state machine is idempotent on both
edges. A skill with an override-authored `isActive` resolves through
`resolveEffectiveFlatEntity`, so the override value is what the DTO reports
(`flat-skill/utils/from-flat-skill-to-skill-dto.util.ts:6-9`).

Deactivation removes a skill from the effective set used by internal readers:
`findActiveEffectiveFlatSkills` filters `isActive`
(`flat-skill/utils/find-active-effective-flat-skills.util.ts:7-18`). Because the
unique index on `(name, workspaceId)` is partial on `"isActive" = true`
(`skill/entities/skill.entity.ts:28-31`), a deactivated skill stops occupying its
name slot and a new active skill may take that name.

### 6.3 Update / rename / standard-skill rules

`fromUpdateSkillInputToFlatSkillToUpdateOrThrow`
(`flat-skill/utils/from-update-skill-input-to-flat-skill-to-update-or-throw.util.ts:17-97`):

1. missing target → `SkillException('Skill not found', SKILL_NOT_FOUND)` (`:33-38`)
2. `shouldOverride = isCallerOverridingEntity(...)` (`:40-46`)
3. not overriding **and** the skill belongs to a foreign application →
   `SkillException('Cannot update standard skill', SKILL_IS_STANDARD)` (`:48-57`)
4. overriding **and** `name` differs from the stored name →
   `SkillException('Cannot rename a skill owned by another application',
   INVALID_SKILL_INPUT, userFriendlyMessage: 'A skill installed by an application
   cannot be renamed.')` (`:66-74`)
5. `id` is stripped from the updates; `isActive` is only carried when defined
   (`:59-64`)
6. workspace-owned skills take the edit **in place** (`overrides: null`); foreign
   application skills take it as an override keyed by the caller application's
   universal identifier — pinned by the unit spec
   `flat-skill/utils/__tests__/from-update-skill-input-to-flat-skill-to-update-or-throw.util.spec.ts:63-126`
   and, end-to-end, by `'should store an update of a standard skill as a workspace
   override'` (`successful-skill-update.integration-spec.ts:134-182`) which reads
   `core."skill"` directly and asserts the stored `label` is unchanged while
   `Object.values(overrides)` equals `[{ label: 'Zz workspace label' }]`.

`fromDeleteSkillInputToFlatSkillOrThrow`
(`flat-skill/utils/from-delete-skill-input-to-flat-skill-or-throw.util.ts:11-40`):
missing → `SKILL_NOT_FOUND`; `existingFlatSkill.applicationId !== workspaceCustomApplicationId`
→ `'Cannot delete standard skill'` / `SKILL_IS_STANDARD` (`:32-37`).

Editable property set: `name`, `label`, `icon`, `description`, `content`,
`isActive` (`flat-skill/constants/flat-skill-editable-properties.constant.ts:3-10`).

### 6.4 Sanitisation on create

`fromCreateSkillInputToUniversalFlatSkillToCreate`
(`flat-skill/utils/from-create-skill-input-to-flat-skill-to-create.util.ts:8-43`):

- `name`, `label`, `icon`, `description` → trim **and** collapse duplicated inner
  whitespace (`:17-21`)
- `content` → trim only; "markdown: trim only, inner whitespace is meaningful"
  (`:23-24`), pinned by `'should preserve markdown formatting with newlines in
  content'` (`successful-skill-creation.integration-spec.ts:112-142`)
- `id` → caller-supplied id wins, else a fresh v4 (`:26`)
- `universalIdentifier` → always a fresh v4 (`:30`)
- `isSystem: false`, `isActive: true`, `overrides: null`, `createdAt == updatedAt
  == now` (`:36-40`)
- application → the workspace custom application (`:41`)

Trim behaviour pinned by `'should sanitize input by trimming whitespace'`
(`successful-skill-creation.integration-spec.ts:64-86`).

### 6.5 Migration-layer validators

`FlatSkillValidatorService`
(`workspace-manager/workspace-migration/workspace-migration-builder/validators/services/flat-skill-validator.service.ts`):

- create (`:26-59`): required properties, then name uniqueness against all existing
  skills
- delete (`:61-110`): missing → `SKILL_NOT_FOUND`; not caller-is-standard-app and
  skill belongs to the Twenty standard app → `SKILL_IS_STANDARD`
  `'Cannot delete standard skill'`
- update (`:112-210`): missing → `SKILL_NOT_FOUND`; standard skill updated with
  non-local-state properties → `SKILL_IS_STANDARD` `'Cannot update standard skill
  properties (only overrides and activation/deactivation allowed)'`; label check
  only when `label` is in the update; content check only when `content` is in the
  update; effective-property check when `overrides` is in the update; name
  uniqueness only when `name` is in the update, excluding self.

Leaf validators:
- `validateSkillLabelIsDefined` → `INVALID_SKILL_INPUT` / `Label cannot be empty`
  (`…/validators/utils/validate-skill-required-properties.util.ts:8-24`)
- `validateSkillContentIsDefined` → `INVALID_SKILL_INPUT` / `Content cannot be empty`
  (`:26-42`)
- `validateSkillNameUniqueness` → `SKILL_ALREADY_EXISTS` /
  `Skill with name "<name>" already exists`, userFriendly
  `A skill with this name already exists`
  (`…/validators/utils/validate-skill-name-uniqueness.util.ts:7-25`)

### 6.6 Error-code → GraphQL mapping

`SkillExceptionCode` has four members (`skill/skill.exception.ts:7-12`) with
user-friendly defaults (`:14-27`):

| code | default userFriendlyMessage |
| --- | --- |
| `SKILL_NOT_FOUND` | `Skill not found.` |
| `SKILL_ALREADY_EXISTS` | `A skill with this name already exists.` |
| `SKILL_IS_STANDARD` | `Standard skills cannot be modified.` |
| `INVALID_SKILL_INPUT` | `Invalid skill input.` |

`skillGraphqlApiExceptionHandler` (`skill/utils/skill-graphql-api-exception-handler.util.ts:14-32`),
wired by `SkillGraphqlApiExceptionInterceptor`
(`skill/interceptors/skill-graphql-api-exception.interceptor.ts:12-20`):

| code | GraphQL error class | envelope `extensions.code` | error `name` |
| --- | --- | --- | --- |
| `SKILL_NOT_FOUND` | `NotFoundError` | `NOT_FOUND` + `subCode: SKILL_NOT_FOUND` | `NotFoundError` |
| `INVALID_SKILL_INPUT` | `UserInputError` | `BAD_USER_INPUT` + `subCode: INVALID_SKILL_INPUT` | `UserInputError` |
| `SKILL_ALREADY_EXISTS` | `ConflictError` | `CONFLICT` + `subCode: SKILL_ALREADY_EXISTS` | `ConflictError` |
| `SKILL_IS_STANDARD` | `ForbiddenError` | `FORBIDDEN` + `subCode: SKILL_IS_STANDARD` | `ForbiddenError` |

`subCode` comes from `BaseGraphQLError`, which copies `exception.code` when built
from a `CustomException`
(`engine/core-modules/graphql/utils/graphql-errors.util.ts:70`); the codes are
`ErrorCode.CONFLICT` (`:209-221`), `ErrorCode.BAD_USER_INPUT` (`:178-192`).
`UserInputError` additionally stamps `extensions.http.status: 400`.

Anything that is not a `SkillException` is re-thrown untouched (`:31`).

Measured envelopes for the mapping (from the upstream snapshot files, which are the
reference's own recorded output):

- `NOT_FOUND` / `subCode: SKILL_NOT_FOUND` / `userFriendlyMessage: "Skill not found."`
  / message `"Skill not found"` / name `NotFoundError`
  — `test/integration/metadata/suites/skill/__snapshots__/failing-skill-update.integration-spec.ts.snap:3-13`,
  `…/failing-skill-deletion.integration-spec.ts.snap:15-25`
- `FORBIDDEN` / `subCode: SKILL_IS_STANDARD` / `userFriendlyMessage: "Standard skills
  cannot be modified."` / message `"Cannot delete standard skill"` / name
  `ForbiddenError`
  — `…/__snapshots__/failing-skill-deletion.integration-spec.ts.snap:1-13`
- validation failures surface as `METADATA_VALIDATION_FAILED` with the
  `WorkspaceMigrationBuilderException` summary as the top message and a nested
  `errors.skill[]` array
  — `…/__snapshots__/failing-skill-creation.integration-spec.ts.snap:3-37`

The `METADATA_VALIDATION_FAILED` envelope shape, verbatim from
`failing-skill-creation.integration-spec.ts.snap:3-37`:

```json
{
  "extensions": {
    "code": "METADATA_VALIDATION_FAILED",
    "errors": {
      "skill": [
        {
          "errors": [
            { "code": "INVALID_SKILL_INPUT",
              "message": "Content cannot be empty",
              "userFriendlyMessage": "Content cannot be empty" }
          ],
          "flatEntityMinimalInformation": {
            "name": "emptyContentSkill",
            "universalIdentifier": "Any<String>"
          },
          "metadataName": "skill",
          "status": "fail",
          "type": "create"
        }
      ]
    },
    "message": "Validation failed for 1 skill",
    "summary": { "skill": 1, "totalErrors": 1 },
    "userFriendlyMessage": "Content cannot be empty"
  },
  "message": "Multiple validation errors occurred while creating skill",
  "name": "GraphQLError"
}
```

For `update`, `flatEntityMinimalInformation` carries **only** `universalIdentifier`
(no `name`) — `failing-skill-update.integration-spec.ts.snap:29-31`. For `create`
it carries both — `failing-skill-creation.integration-spec.ts.snap:17-20`.

### 6.7 Missing-required-field cases

These never reach the service; GraphQL rejects them. `content`, `label`, `name`
missing → `extensions.code: "BAD_USER_INPUT"`, `extensions.http.status: 400`,
`userFriendlyMessage: "An error occurred."`, message
`Field "content" of required type "String!" was not provided.`, name `GraphQLError`
— `failing-skill-creation.integration-spec.ts.snap:39-51` (`content`),
`:89-101` (`label`), `:139-151` (`name`).

---

## 7. What the port has today

`rust/crates/server/src/metadata/api/service.rs` declares the seven roots as
`STUB_ROOTS` entries (`:11266-11275` queries, plus the mutation entries found at
`:11332`, `:11582`, `:11602`, `:11697`, `:12362`), so they *resolve* but answer the
stub value from `stub_root_value(root.return_type)`
(`rust/crates/server/src/metadata/api/handlers.rs:275-296`). There is no skill
module, no table, no validation, and no state machine.

Correction to the block brief: the brief said `STUB_ROOTS` "contains no skill
root". It does contain all seven. The missing part is the implementation behind
them, not the declarations.

Baseline check: `grep -in skill rust/baseline/workspace-schema-2.61.0.sql` → no
matches; `grep -rn skill rust/crates/server/src/workspace_migrations/` → no
matches. So the port has no persistence for skills anywhere.

---

## 8. Rows that stay OPEN

| row | why |
| --- | --- |
| successful `createSkill`/`updateSkill`/`deleteSkill`/`activateSkill`/`deactivateSkill` wire shape | the reference workspace lacks the `AI` permission flag; every root answers `FORBIDDEN` before the resolver runs. Two-sided capture is impossible from this instance. |
| `skills` per-caller `canCallerReachApplication` filtering | same gate; needs an AI-entitled reference workspace |
| the override write-through semantics against a *real* standard skill (`successful-skill-update.integration-spec.ts:134-182`) | the reference DB has zero skill rows, so no standard skill exists to override |
| `CONFLICT` / `ConflictError` envelope for `SKILL_ALREADY_EXISTS` reached through the resolver rather than the validator | the code is read from source (`graphql-errors.util.ts:209-221`), but upstream always routes duplicates through the migration validator, so the direct `ConflictError` path is unexercised upstream too |
| `label`/`description` translation resolution (`skill.resolver.ts:86-118`, `:261-287`) | depends on `ApplicationTranslationCatalogService`, which the port does not have |
| `isCustom` resolver field | deprecated at 2.54; captured as present-and-deprecated, but its computed value needs a successful query |
