# #154 — do the stub-responder roots' declared defaults actually take effect?

Measured on `feature/core-workflows` after #196 landed, against this lane's server build
(`BIN_MD5` recorded in `/tmp/cw-154.log`) on the parity database, plus the read-only reference
`ws-17jjf9u2w16ju9hkk0noxopgi.localhost:3001`. Instrument:
`rust/parity/core-workflows/probe-stub-roots-2026-12-03.py`; capture:
`rust/parity/core-workflows/stub-roots-2026-12-03.json`.

## What the tracker's premise measured to

The table is `STUB_ROOTS` at `metadata/api/service.rs:11233` (349 rows: 115 Query, 229 Mutation,
5 Subscription), looked up by `stub_root` (`:12981`) and answered by `stub_root_value` (`:12985`).
The tracker names 13 roots; the instrument finds **15** stub rows whose name appears in the port's
own frontend sources (`crates/front-app/src`, `crates/front-ui/src`, `crates/front-core/src`) — the
subset where a wrong default is user-visible. Of those 15, only **4** are actually answered by the
stub arm `metadata/api/handlers.rs:266`; the rest are answered earlier, by a real arm or by the
metadata argument processor. So "port the 13 stub roots" is largely a false premise: the stub
mechanism itself works, and the visible divergences are elsewhere.

## The measurement

`bare` = `query { X }` / `mutation { X }`, `typed` = the same root with `{ __typename }`. Every
document is empty-argument, so no mutation can persist; the reference side is skipped for mutations
because it is read-only.

| root | kind | refs | declared default | port `typed` | reference `typed` | verdict |
|---|---|---|---|---|---|---|
| `findManyAgents` | Query | 4 | `[]` | `{"findManyAgents":[]}` | `FORBIDDEN` (agents feature gate) | default takes effect; behaviour one-sided |
| `skills` | Query | 1 | `[]` | `{"skills":[]}` | `FORBIDDEN` (`PERMISSION_DENIED`) | default takes effect; behaviour one-sided |
| `mcpServers` | Query | 1 | `[]` | `{"mcpServers":[]}` | `FORBIDDEN` (`Feature flag "IS_MCP_SERVERS…`) | default takes effect; behaviour one-sided |
| `getPublicWorkspaceDataByDomain` | Query | 9 | `{"__typename":"PublicWorkspaceData"}` | `{"__typename":null}` | `{"__typename":"PublicWorkspaceData"}` | **divergence, fixed here** |
| `findOneAgent` | Query | 9 | object | `GRAPHQL_VALIDATION_FAILED` — `argument "input" of type "AgentIdInput!" is required` | same message | identical, not a stub case |
| `recordPermissions` | Query | 14 | `[]` | `GRAPHQL_VALIDATION_FAILED` — `argument "targets" of type "[RecordTarget…]!" is required` | same message | identical, not a stub case |
| `skill` | Query | 1 | `null` | `GRAPHQL_VALIDATION_FAILED` — `argument "id" of type "UUID!" is required` | same message | identical, not a stub case |
| `frontComponent` | Query | 1 | `null` | `GRAPHQL_VALIDATION_FAILED` — `argument "id" of type "UUID!" is required` | same message | identical, not a stub case |
| `findApplicationRegistrationByClientId` | Query | 3 | `null` | `GRAPHQL_VALIDATION_FAILED` — `argument "clientId" of type "String!" is required` | same message | identical, not a stub case |
| `authorizeApp` | Mutation | 3 | object | `GRAPHQL_VALIDATION_FAILED` — `argument "clientId" of type "String!" is required` | not sent (read-only) | one-sided |
| `createFileUpload` | Mutation | 2 | object | `GRAPHQL_VALIDATION_FAILED` — `argument "filename" of type "String!" is required` | not sent | one-sided |
| `completeFileUpload` | Mutation | 2 | object | `GRAPHQL_VALIDATION_FAILED` — `argument "fileId" of type "String!" is required` | not sent | one-sided |
| `createOneAgent` | Mutation | 1 | object | `GRAPHQL_VALIDATION_FAILED` — `argument "input" of type "CreateAgentInput!" is required` | not sent | one-sided |
| `getAuthTokensFromLoginToken` | Mutation | 4 | object | `GRAPHQL_VALIDATION_FAILED` — `argument "loginToken" of type … is required` | not sent | one-sided |
| `onEventSubscription` | Subscription | 1 | `null` | not probed | not probed | served outside dispatch (`metadata/api.rs:379`) |

Counts: 3 roots answer their declared list default, 1 answered a wrong object discriminator (fixed),
10 are answered by required-argument validation before the stub arm — 5 of them verified
byte-identical against the reference apart from `locations` — and 1 is a subscription.

## What changed here

`getPublicWorkspaceDataByDomain` is not a stub case: `metadata/api.rs:349` recognises it through
`handlers::is_public_metadata_root_field` (`metadata/api/handlers.rs:1381`) and answers it with
`dispatch_public` (`:1393`) **before** the authentication and dispatch path, so its `STUB_ROOTS` row
(`metadata/api/service.rs:11590`) only feeds plane reachability through
`operation_kind::root_kind`'s `stub_root` fallback — it never produces a wire answer. Inside
`dispatch_public`, `handlers.rs:1399` routes it to `public_workspace_data` (`:1461`), which returned
`{"id","displayName","logo"}`. The reference declares the GraphQL type explicitly
(`@ObjectType('PublicWorkspaceData')`, `engine/core-modules/workspace/dtos/public-workspace-data.dto.ts`
in `twenty-v2.61.0`), so a `__typename` selection resolves to `PublicWorkspaceData`; the port's
`project` (`metadata/api/service.rs:2178`) maps the missing key to `null`. Added the discriminator at
`metadata/api/handlers.rs:1508`, following the port's own idiom for hand-built DTOs
(`handlers.rs:1881`, `:2112`, `:2129`). The front-app selects `id displayName logo`
(`crates/front-app/src/auth.rs:344`, `layout.rs:167`), so nothing on the existing consumers changes —
`project` emits only selected keys.

Pinned by `metadata::api::handlers::tests::the_public_workspace_data_root_answers_the_reference_discriminator`
(`metadata/api/handlers.rs:6096-6156`), which drives the same entry point the HTTP handler uses
(`dispatch_public`) against a seeded workspace selected by its `ws-` origin, and asserts four
literals: the discriminator, `id` equal to the fixture workspace uuid, `displayName` equal to the
fixture name, and `logo` equal to `""` (what the reference answers for a logo-less workspace).

| leg | command | rc |
|---|---|---|
| non-vacuity | `cargo test -j 2 -p nudge-server --lib the_public_workspace_data_root_answers_the_reference` with the `handlers.rs:1508` discriminator line deleted | `RED_FLIP_RC=101` (panics at `handlers.rs:6126`, the `__typename` assert) |
| same leg, file restored (md5 `8ac8c753…` before and after) | same command | `NEWTEST_RC=0`, `1 passed; 0 failed` |
| formatting | `cargo fmt --all --check` | `FMT_RC=0` |
| module suite | `cargo test -j 2 -p nudge-server --lib metadata::api` | `META_RC=0`, `290 passed; 0 failed` |
| lints | `cargo clippy -j 2 -p nudge-server --lib` | `CLIPPY_RC=0` |

The pin first lived in `metadata::api::service::db_tests` and drove `dispatch`; there it measured the
stub responder rather than the resolver, because only `api.rs:349` diverts this root. It was moved,
not relaxed — the `dispatch` version asserted a weaker `id.is_string()` and could not see the
discriminator the public resolver builds.

## Open rows handed back

1. **The reference's feature gates have no port counterpart for `findManyAgents`, `skills`,
   `mcpServers`.** The reference answers `FORBIDDEN`/`PERMISSION_DENIED` or
   `Feature flag "IS_MCP_SERVERS_ENABLED"…`; the port answers `[]`. The stub arm cannot carry a gate,
   so this needs a real resolver plus the flag check. Owners: `metadata/api/handlers.rs:266` (the
   stub arm that currently swallows them), `metadata/api/service.rs:11233` (their `STUB_ROOTS` rows:
   `findManyAgents [Agent!]!`, `skills [Skill!]!`, `mcpServers [McpServer!]!`), and
   `permissions::current_user_workspace_permissions_for_auth` (`metadata/api/service.rs:2232`) for
   the flag read. `crates/server/src/skill/` already implements skills behind another plane.
2. **The five AI roots re-routed by #196 and the five mutations above were never sent to the
   reference as mutations** (read-only instance), so their behaviour stays one-sided. Reference
   evidence would need a disposable Twenty workspace, not `:3001`.
3. **`locations` is missing from `/metadata` validation errors.** The reference answers
   `"locations": [{"column": 9, "line": 1}]` on every row in the table above; the port answers none.
   The renderer lives in `metadata/api/errors.rs:22-36` and `:88-98`, which are outside this lane's
   ownership — handed to the error-contract lane rather than patched here.
4. **`onEventSubscription` stays a stub row** because subscriptions are answered before dispatch
   (`metadata/api.rs:379`); the row exists for plane reachability via
   `operation_kind::root_kind`'s `stub_root` fallback, not as a responder.
5. **The public workspace data node is narrower than the reference's DTO.** Against the live
   reference with a real origin, `getPublicWorkspaceDataByDomain { __typename id displayName logo
   workspaceUrls { subdomainUrl customUrl } authProviders { google } }` answers
   `{"__typename":"PublicWorkspaceData","id":"146e25fe-…","displayName":"My Workspace","logo":"",
   "workspaceUrls":{"subdomainUrl":"http://localhost:3001/","customUrl":null},"authProviders":{"google":false}}`
   (`rust/parity/core-workflows/public-workspace-data-reference-shape-2026-12-03.log`), while `metadata/api/handlers.rs:1507-1512` builds only
   `__typename`, `id`, `displayName`, `logo`. Upstream declares `workspaceUrls` (`WorkspaceUrlsDTO`),
   `authProviders` (`AuthProvidersDTO`, with `sso: [SSOIdentityProvider]`) and nullable
   `authBypassProviders` in `engine/core-modules/workspace/dtos/public-workspace-data.dto.ts`, and
   fills them from `twentyConfigService` flags plus `workspaceDomainsService`
   (`workspace.resolver.ts:548-600`). Landing it needs the port's config flag reads
   (`nudge_core::Config` fields for `AUTH_GOOGLE_ENABLED`/`AUTH_PASSWORD_ENABLED`/
   `AUTH_MICROSOFT_ENABLED`) and the SSO provider list, so it is a behaviour task rather than a
   default-shape fix — handed to the sign-in plane owner, with the resolver at
   `metadata/api/handlers.rs:1461` as the change site.
6. **The origin-less case diverges in the opposite direction.** The reference's resolver returns a
   literal `id: 'default-workspace'` when no `origin` argument is given
   (`workspace.resolver.ts:564-575`), which then fails its own `UUIDScalarType`, so the wire answer
   is `{"errors":[{"message":"Invalid UUID: 'default-workspace'","extensions":{"code":
   "INTERNAL_SERVER_ERROR"}}],"data":null}` — measured in `rust/parity/core-workflows/public-workspace-data-reference-shape-2026-12-03.log`. The port
   instead falls back to the newest workspace row (`metadata/api/handlers.rs:1483-1489`) and answers
   successfully. This is upstream's own bug; the port's behaviour is kinder but not identical, so the
   row stays open as a documented deviation rather than being "fixed" to match an error.

## Reproduction

```sh
sh /tmp/cw-154-capture.sh   # boots the build on :3054, mints one token per origin, writes the capture
# or, against any running port:
python3 rust/parity/core-workflows/probe-stub-roots-2026-12-03.py \
    rust/parity/core-workflows/stub-roots-2026-12-03.json \
    port <port-token> http://localhost:3054 \
    reference <ref-token> http://ws-17jjf9u2w16ju9hkk0noxopgi.localhost:3001
```
