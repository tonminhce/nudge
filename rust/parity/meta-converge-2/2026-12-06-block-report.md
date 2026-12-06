# meta-converge — block report, 2026-12-06 (for the coordinator)

Lane tips: `c6c6b511` (envelope) -> `f9dc5016` (shape instrument) -> `7eabe9f9` (merge of published
main, 0 conflicts) -> `3d22ec26` (carrier fold). **Not pushed** — reason in §6.

## 1. Your gate question, answered

> leg harness của BM4 sẽ in `HARNESS_LOCK_WAIT|` nếu có schema drop bị chặn. Nếu nó in ra, gửi tôi dòng đó.

**No lock-wait event was stamped.** `/tmp/gate-BM4-harness.log` has
`grep -c '^HARNESS_LOCK_WAIT|'` = **0**. There is exactly one match for the bare string, at line 598, and
it is the harness's **own command text echoed into its log** (` | grep -v '^[[:space:]]*$' | sed
's/^/HARNESS_LOCK_WAIT| /' || true;`), not a blocked-drop row. So this is not evidence that the workflow
lane's bounded-drop fix is insufficient.

Two facts about that log you may want anyway: it ends at **599 lines inside the blocking-pids SQL
heredoc** with **no `HARNESS_RC=` line at all** (mtime 00:37:45, BM4 is not running), and BM5 started
~01:39 with its own logs. I am watching `/tmp/gate-BM5-harness.log` for a stamped
`^HARNESS_LOCK_WAIT|` line and will forward it verbatim if one appears.

## 2. Attribution correction (mine, not yours)

My earlier acceptance of the BM-red attribution was wrong in one respect and right in another: the three
red db_tests were not a code verdict — but I also have to disclose that at 16:43 I ran a leg that called
`nudge_pg_recreate nudge_workspace_test`, i.e. I dropped and recreated that database under a leg of the
gate. `nudge_workspace_test` currently has 0 tables, which is expected: the harness recreates it at the
start of every run. Under the new rule in `f579f0e1` I have since run only non-DB legs (pure unit tests,
`cargo fmt`, `cargo clippy`, read-only introspection against the reference), and each measurement log
records `GATE_AT_START` / `GATE_AT_END` process counts.

## 3. CO-1 — your challenge was correct, the rule is per-class

Your "reference carries no subCode" was generalised from one frame, and my writer would have broken the
other classes. Re-measured live with a freshly minted token, read-only payloads, liveness proved by the
response body rather than the HTTP status (the table is §(h) of `CENSUS.md`, rows at lines 933–990):

| error class | reference `extensions` keys | port keys | verdict |
| --- | --- | --- | --- |
| expired / garbage token | `code`, `subCode`, `userFriendlyMessage` (**OBJECT**, id `z+7x/s`) | same three, `userFriendlyMessage` is a **STRING** | key set agrees, **type diverges** |
| `BAD_USER_INPUT` | `code`, `subCode: INVALID_INPUT`, `userFriendlyMessage` (**OBJECT**, id `t7SpQO`) | same three, STRING | `subCode != code` on both planes, **type diverges** |
| unmapped refusal ("Invalid appToken", uuid syntax, short inviteHash) | `code`, `userFriendlyMessage` only | same two | **agrees — no subCode either side** |

So the contract is: the reference stamps `subCode` per class, and for `UNAUTHENTICATED` it equals `code`
while for `INVALID_INPUT` it does not. The writer at `metadata/api.rs:84-121` keeps
`mapped.with_sub_code(error.code)`; it was not removed. Pinned by
`metadata/api/handlers.rs:9545` (`the_auth_envelope_carries_the_extension_key_set_the_reference_stamps_per_class`,
four pure legs, asserting the **key-set** and the subCode relation, not just the absence of a key), and
the key-set assertion was added inside the invite-hash leg you pointed at (`handlers.rs:8051` region).
The `userFriendlyMessage` OBJECT-vs-STRING divergence is pinned as a labelled divergence to the measured
state, not to the reference's — closing it needs the reference's message-catalogue ids, which is a
separate decision I have not made for you.

## 4. The eleven declarations and their carriers

Shape, measured by an instrument that parses the port's tables (`diff-shapes.py`, not a restatement of
the pins): `SCOPED=11 SHAPE_DIVERGENT=0`, wrapper chain per field checked, nothing extra added.
`McpServerTool` is the 12th, pinned separately.

Reachability was the real gap and it is now closed as far as the spec allows: root-reachable
**1/11 -> 9/11**, carrierless **8 -> 2**, reference carrier slots missing **13 -> 3**. The fold added
four `OBJECT_FIELD_TYPES` rows (`EnqueueJobsResult.jobs`, `EventLogQueryResult.pageInfo`,
`EventSubscription.metadataEvents`, `EventSubscription.objectRecordEventsWithQueryIds`) and three
`ROOT_TYPE_TEXTS` rows (`webhooks`, `getPermissionFlags`, `upsertRowLevelPermissionRules`) —
`ROOT_TYPE_TEXTS` being the only table that gives a root its introspected type (`selection.rs:13414`).

Non-vacuity: nine sabotage legs all bite (`SABOTAGE_FAILED=0`), and two flips of the newly added rows
turn the new pure pin RED at `selection.rs:17425` with the tree restored byte-identical.

## 5. Differ leg

`rust/tools/api-surface-diff.py` now compares the `extensions` **key set** between planes and records the
`userFriendlyMessage` kind per error, from the stored reference captures rather than invented frames;
`--differ-fidelity-selftest` gives `SELFTEST_RC=0`.

## 6. Why the push is held, and what I need from you

The commit contains **two DB-gated legs I have not run**, because `nudge-server` db_tests hit the shared
`nudge_workspace_test` and a gate is live:

1. `metadata::api::handlers::tests::the_seven_auth_carriers_reach_the_rest_services_instead_of_the_stub_defaults`
   — brand new `#[tokio::test]`, absent on the published tip, with the fixture change
   (`user_workspace_id: Some(workspace_id)` plus a `canImpersonate` UPDATE) never executed;
2. the key-set assertion I added at `handlers.rs:8057`, inside
   `the_invite_hash_roots_answer_the_lookup_rather_than_a_stub_node`. That leg already exists on
   `origin/main` and passes under the harness there, so the risk is narrower than leg 1: it is my new
   `assert_eq!` on the `extensions` key set of an error the DB path produces, unrun against a live schema.

Clippy proves they **compile** (`CLIPPY_RC=0`, `--all-targets`); nothing proves they pass against a live
schema. Pushing them would put unproven legs into your next harness — the exact shape of the BM incident
in §2 — so they wait for your window. Ask: a db_test slot where no `gate-batch`/`test-workspace` is live,
and I will run those two legs, do the T12 flip (the `handlers.rs:1803` `reserved.is_some_and` arm) and
push fast-forward in one go.

## 7. Measurements after the merge (all on `3d22ec26`)

`FMT_CHECK_RC=0`, `CLIPPY_RC=0`, `PURE_RC=0` with `test result: ok. 7 passed; 0 failed; 2722 filtered out`,
`ERROR_LINES_TOTAL=0`, `SABOTAGE_FAILED=0`, `SELFTEST_RC=0`. Module-wide non-DB run:
`419 passed; 1 failed` — the failure is
`metadata::api::events::tests::redis_collection_tokens_are_opaque_scoped_and_rotate_on_mutation`
panicking at `events.rs:825` on `TEST_METADATA_REDIS_URL: NotPresent`. That leg requires the harness env
and the file is byte-identical to `origin/main`, so it is not this lane's code; it is green under the
harness, which exports the variable.

## 8. Three judgement calls I made — overrule any of them

1. I did **not** add `("webhook","Webhook")` even though the port dispatches it (`handlers.rs:141`), because
   the reference types it nullable and that flips `root_declares_nullable_data`, which `handlers.rs:325`
   and `service.rs:2435` read to choose the error envelope. It needs the same window as §6.
2. I left `MarketplaceAppRole` and `MarketplaceAppDetail` undeclared — closing the last two carrierless
   rows means declaring two types beyond the 11+1 spec. Their reference shapes are captured in
   `metadata-types-2026-12-06/ref-parent-shapes.txt`, so say the word and it is a mechanical follow-up.
3. I did not probe the reference for the `mutation { deleteWebhook(id:"…"){ zzzq } }` frame, so the
   `ROOT_FIELDS` validation strengthening stays recorded as an open row rather than asserted — a
   mutation-shaped probe on a read-only host is the line you drew, and I kept to it.

## 9. The carrier leg ran for the first time, went red, and the red was mine

`/tmp/mc-bm7-legs.log`: `RECREATE_RC=0`, `DBLEG_RC=101`, `FMT_CHECK_RC=0`, `CLIPPY_RC=0`, `PURE_RC=0`,
`GATE_AT_START_harness=0` / `GATE_AT_END_harness=2`. `handlers.rs:9741` — my own assert, whose expected value
came from the port's error constructor instead of a reference frame. So the pin was right about the class name
and wrong about the port: `from_auth_error` had no arm for `USER_WORKSPACE_NOT_FOUND` and the frame came out
`INTERNAL_SERVER_ERROR` with no `subCode`. Fixed in the product, not in the assertion.

## 10. CO-1: your count was right, your reading of it was not

`grep -c with_sub_code rust/crates/server/src/metadata/api.rs` is 7 on this tip and every one of those sites is
inside a **per-class match arm**, not an unconditional stamp: the arms are `UNAUTHENTICATED`,
`FORBIDDEN_EXCEPTION|USER_ALREADY_EXISTS`, `USER_NOT_FOUND|WORKSPACE_NOT_FOUND`, `INVALID_INPUT`, and the two
`TWO_FACTOR_*` codes, with `_ => Self::internal(message)` last. Lines 107/109/112 are the bodies of three
different arms. The gap was the missing arms, so the fix adds classes and the count goes up, not down.

Eight frames measured read-only on the reference (`ref-carrier-frames.json`, with the row census before and
after identical: `users 76`, `userWorkspace 69`, `workspace 67`, `appToken 2634`, `max(updatedAt)` unchanged):

| frame | keys | code | subCode | friendly message |
| --- | --- | --- | --- | --- |
| expired-token guard | code, subCode, ufm | UNAUTHENTICATED | = code | **object** `{id: "z+7x/s", …}` |
| `impersonate` nil user | code, subCode, ufm | UNAUTHENTICATED | USER_WORKSPACE_NOT_FOUND | string |
| `stopImpersonation` | code, subCode, ufm | FORBIDDEN | FORBIDDEN_EXCEPTION | string |
| the three 2FA frames | code, subCode, ufm | BAD_USER_INPUT | INVALID_OTP / STEP_UP×2 | string, **two different texts for one class** |
| `resendWorkspaceInvitation` nil appToken | code, ufm | INTERNAL_SERVER_ERROR | **absent** | string |

Presence of `subCode` is therefore per class, and the friendly-message *type* is per class too. Two frames carry
no `subCode`; deleting the stamping would have broken six.

Port side, measured on this lane's own server at `:3097` against `nudge_ui_parity` (no db_test while BM7 held
the harness): all six comparable frames now MATCH the reference byte for byte — `frames-two-sided.txt`,
`TWO_SIDED_FRAME_FAILS=0`. The 2FA class also needed a per-root friendly text, done with `step_up_refusal`
(modelled on the `sso_exchange_refusal` already in the file) because a code-keyed table cannot express two
texts for one class.

## 11. Two carrier bugs the same probe caught, and the live type census

`findWorkspaceInvitations` answered `{"id":null,"email":null,"roleId":null,"expiresAt":null}` while the
reference answers a list. Cause: the carrier returned the REST body verbatim, and that route wraps its answer
in `{"invitations": [...]}`; `activateWorkspace` had the same defect with `{"workspace": {...}}`. Both now
unwrap, and the same probe shows the port answering `{"findWorkspaceInvitations": []}` for a workspace with no
invitations. `impersonate` was already correct — its REST body is `{loginToken, workspace}`, matching the
reference's `Impersonate` type.

Type census read from the served schema, not the source tables: **12/12 introspectable** (`EnqueuedJob` 2,
`EventLogPageInfo` 2, `MarketplaceAppRoleFieldPermission` 5, `MarketplaceAppRoleObjectPermission` 6,
`MetadataEvent` 5, `ObjectRecordEvent` 6, `ObjectRecordEventProperties` 4, `ObjectRecordEventWithQueryIds` 2,
`PermissionFlag` 10, `UpsertRowLevelPermissionRulesResult` 3, `Webhook` 10, `McpServerTool` 4), and
`McpServer.tools -> [McpServerTool!]!`.

Still open, honestly labelled: leg 7 of the carrier test (`activateWorkspace`'s success body) has not been
executed against a database since the unwrap landed, and the `TWO_SIDED` evidence above comes from a live
server rather than from that test. The two db legs run the first moment the harness releases
`nudge_workspace_test`, and the tip is pushed only after they report.

## 2026-12-06 ~13:00Z - the FO tier closed, CC-31 landed, and the docker daemon is down

**Pushed on this branch (fast-forward, `5afe299a..f2df4b8a`):** `1b2de294` authored root declaration
order, `faa77d50` the clippy `explicit_auto_deref` fix that leg needed, `f2df4b8a` CC-31.

**CC-30 is now measured at zero on both planes.** The FO instrument's own metric over the same 474
shared type pairs: `pairs_divergent` **294 -> 9 -> 3 -> 0** across three walks, one authored change per
step (six input arrays, then `ROOT_DECLARATION_ORDER` for the three roots). Ledger side: **15 rows,**
**CLOSED 11, OPEN 4** with `open_to_closed=9` and `closed_to_open=0`, `window_delta_s=7`. The four that
stay open are not order: `FO-3`/`FO-12`/`FO-13` diverge by MEMBERS (`CreateViewInput` +3,
 `UpdateViewInput` +1) and `FO-14` is the record-aggregate path. Flip witnesses: the root order at
`selection.rs:17355`, the input order at :17328, the projection at :17271.

**CC-31 is landed on the port side with the row's own number measured twice.** `possibleTypes` now
answers from `union_member_types` for all three unions at the reference's captured counts (2 / 3 / 29),
and `schema_type_universe` no longer lists a union name as an OBJECT: the list is **618 rows over 618
unique names**, and removing the skip puts it back to 620 - that delta is the flip anchor
(`selection.rs:19499`), with the answer branch's own anchor at :19422. What the row still needs from the
instrument is a live two-sided re-walk, which is blocked below; the row stays OPEN until then.

**The two owed `ROOT_TYPE_TEXTS` edges were already in on this tip** - `upsertRowLevelPermissionRules` ->
`UpsertRowLevelPermissionRulesResult!` at `selection.rs:4927` and `accessGroupPropagationProgress` ->
`AccessGroupPropagationProgress!` at :5514. Nothing outstanding there.

**ENVIRONMENT, for whoever owns the batch: the Docker daemon is down.** Since ~19:38 local
(`com.docker.backend.log` mtime, tail = `Connection refused` / `could not open event channel`) `docker
info` answers "Docker Desktop is unable to start", and the ports are closed: `infra-db-1` :5432,
`infra-redis-1` :6379 and `twenty-ref` :3001 all refuse. Consequences: (1) the live `gate-BM040` harness
cannot pass its db legs - any red there is an environment event, not a code verdict, and it must not
publish; (2) no reference half can be re-captured; (3) my `metadata::` module reads 516 passed with the
single failure being `redis_collection_tokens_are_opaque_scoped_and_rotate_on_mutation` at
`events.rs:825` (`NotPresent`), which is the env-gated leg, not code. Recovery is a Docker Desktop
restart, which kills the in-flight batch's containers, so it is the coordinator's call rather than mine.

---

## 2026-12-06 (bb) - CC-31 closed including its order half, CC-28 six-for-six, CC-3 closed, CC-27 residue counted

**Supersedes the environment paragraph at the end of the previous section: the Docker daemon is back.**
`infra-db-1` :5432, `infra-redis-1` :6379 and `twenty-ref` :3001 all answer again. A canonical harness leg was
live while this pass ran (`pgrep -f 'test-workspac[e].sh'` non-empty at the time; empty again by the time this
was committed), so the legs below were run as filtered non-db tests only - no `test-workspace.sh`, no
`cargo test -p nudge-server` db_test, `-j 1` into `CARGO_TARGET_DIR=/tmp/nudge-target-meta-converge`. Every
reference half was captured against the live reference with a token I minted myself.

### CC-31 - CLOSED, both halves

The census row asked for two things. Half one, the duplicate union entry: `__schema{types}` list length vs
unique name count. Before my change the port answered **620 names / 618 unique** (the three declared unions
were registered twice, once as `__TypeKind.UNION` and once as a parallel OBJECT entry); after removing the
parallel registration it answers **618 / 618**, duplicate-free. The reference is **730 / 730** on both sides of
the comparison, so the property "list length == unique count" now holds on both planes - the counts differ
because the port does not carry the reference's 112 non-metadata type names, which is a separate tier and not
what this row asserted.

Half two, which the row did not spell out and which I only found by re-reading the reference frames after the
counts matched: the **order** of `possibleTypes`. My registry had the 29 `WidgetConfiguration` members
alphabetized, so a name-set comparison passed while the served array was not the reference's array. I
re-authored all three member lists in the reference's declaration order (34 names moved, `+78/-78` in
`UNION_REGISTRY` at `selection.rs:2770`) and pinned it:

| union | ref | port | same names, same order |
| --- | --- | --- | --- |
| `CommandMenuItemPayload` | 2 | 2 | yes |
| `PageLayoutWidgetPosition` | 3 | 3 | yes |
| `WidgetConfiguration` | 29 | 29 | yes |

The pin is `a_declared_union_answers_possible_types_and_is_listed_once_in_the_schema_universe`
(`selection.rs:19426`) and it now walks all three unions in a loop with a `unions_compared == 3` counter, so a
union dropping out of the comparison fails the test instead of shrinking it. Six flips, each exactly one test,
each `rc=101`, base restored green: union removed / member removed / member added / order swapped / registry
alphabetized against the reference-order expectation / **registry and expectation alphabetized together**
(the anti-sort leg - see the vacuity story in CENSUS §(bb)). Live re-probe after the reorder:
`equal_members_order_and_count=True` on all three. Captures:
`rust/parity/meta-converge-2/cc31-28-2026-12-06/` (both planes, stamped before and after).

### CC-28 - CLOSED, six-for-six, and the `__Field` figure in the row was wrong

The row (census `ledger-rows.md:454`) asked for a decision: register the six spec-meta OBJECTs so per-type
introspection works, or state in code that the aggregate path is the intended one and say which. **The answer is
"registered", and the code that does it is my lane's `3477c952` ("Let a `__type(name:)` probe resolve the six
spec meta types it already lists"), which is already an ancestor of `origin/main`** - so the product half of this
row landed in an earlier fold and what this pass adds is the closure evidence plus the pin. The authored table is
`META_TYPES` at `selection.rs:13166` (the `__Schema`/`__Type`/`__Field`/`__InputValue`/`__EnumValue`/`__Directive`
field lists with their `[__X!]` type strings), and the pin is
`every_spec_meta_type_resolves_as_an_object_and_answers_its_own_field_list` (`selection.rs:19641`), which is
flip-proven: three legs, each `rc=101` with exactly one test, base restored green (anchors in CENSUS §(aa),
re-measured and corrected in §(bb)).

Live two-sided re-probe, one token, both planes in one process (`cc31-28-2026-12-06/{ref,port}-probe.json`, both
stamped `2026-12-06T13:33:01Z`):

| type | row says (ref) | live ref | live port | field lists identical, same order |
| --- | --- | --- | --- | --- |
| `__Directive` | 7 | 7 | 7 | yes |
| `__EnumValue` | 4 | 4 | 4 | yes |
| `__Field` | **7** | **6** | 6 | yes |
| `__InputValue` | 6 | 6 | 6 | yes |
| `__Schema` | 6 | 6 | 6 | yes |
| `__Type` | 11 | 11 | 11 | yes |

Two things to fix in that row. First, its central claim is stale: the port no longer answers
`{"data":{"__type":null}}` for any of the six - each returns `kind: OBJECT` with its field list. Second, the
prose says the reference gives `__Field` **7**, which contradicts the row's *own* artifact:
`backend/cc-field-shapes-ref.json` records `__Field` with 6 fields, and the live reference agrees (the six are
`name, description, args, type, isDeprecated, deprecationReason` - the port authors exactly these). So the 7 is a
transcription slip in the description cell, not a tenth divergence. The row's stored port half
(`backend/cc-field-shapes-port.json`, 480 types) does show all six `present: false`, so the divergence was real
when it was filed - it is `3477c952` that closed it, and the ledger row simply never got re-measured.

### CC-3 - CLOSED two-sided

Four documents (the un-gated query, the flag-off query, and the same two as mutations) walked on both planes
across 7 compared fields each: `data`, the two error code/paths, and the shape of the nulls. **`mismatch=none`
with a live token**, and the negative control - the same documents with a dead token - returns the reference's
`UNAUTHENTICATED` frame, which proves the walk was reading the server and not an empty shell. Port anchors
verified as still-live lines: `IS_MCP_SERVERS_ENABLED` at `service.rs:2456`, the stub root at `:2464`, the
denial message at `:2473`. `core."featureFlag"` LIKE `%MCP%` = 0 rows on the reference DB, so the gate is env-
driven on both sides and there is no row to seed. Evidence: `rust/parity/meta-converge-2/cc3-mcp-gate-2026-12-06/`.

### CC-27 residue - counted, not closed, and now it is a bounded job

The union mechanism itself is fine; what is left is authored edges. The port answers `type: null` for a field
whose owning OBJECT is registered but whose field-type mapping was never written: **873 unresolved edges across
873 (name, field) pairs** - 156 types with every field type null (782 edges), 43 types with some null (91), and
8 of the 49 Mutation returns (`deleteOneRole`, `deleteView`, `deleteViewFilterGroup`, `deleteViewSort`,
`destroyView`, `destroyViewFilterGroup`, `destroyViewSort`, `updateWorkspaceMemberSettings`). The mechanism
works where an edge exists - `Webhook` 9/10 typed, `PermissionFlag` 10/10, `ObjectRecordEvent` 6/6 - and is
silent where it does not - `McpServer` 13/0, `AgentChatChannel` 9/0, `TimelineConfiguration` 1/0. Full
inventory with the per-type list: `rust/parity/meta-converge-2/cc27-residue-2026-12-06/`. This is authoring
work against the reference's own field types, not an instrument gap; I did not start it because it is a large
mechanical table edit and the three closures above were the ordered items.

### Two rows filed, and a premise the census had backwards

`rust/parity/meta-converge-2/2026-12-06-rows.md`: **FO-19 CLOSED** (union member order, the CC-31 order half). Filed as FO-19, not FO-17: `origin/main` already has an FO-17 belonging to the coverage-census lane, and my first copy of the id range was read from a worktree ledger that was behind main
and **FO-18 OPEN** (the field-order instrument cannot score `possibleTypes`:
`capture-field-order.py:32`/`:40` select only `fields`/`inputFields`, and
`emit-field-order-rows.py:167` buckets only `OBJECT,fields` and `INPUT_OBJECT,inputFields`). That is why the
order half of CC-31 was invisible to the tally. Grammar: 2 rows, `bad_state=0 bad_cells=0`, ids from the
existing `FO-` family.

**Premise correction that affects the other API rows, please read before the next batch**: the reference's
`__schema{mutationType{fields{name}}}` returns **299**, and the metadata plane's mutation root has always
returned 299, because the default field list excludes deprecated fields. With `includeDeprecated:true` the same
reference returns **309**, and the reference's own stored capture stamps exactly that pair. Any row built on a
10-mutation gap was comparing a `withDeprecated` reference half against a bare port half. No divergence to fix
there.

### Decisions owed by the coordinator

1. **The ledger's own shape is broken on main**: `check-ledger-grammar.py` on `rust/UI_PARITY.md` reports
   `bad_state=6 dups=6` for `CC-4..CC-9` - prose in the state cell and ids owned by two lanes. A prose state
   cell counts as neither open nor closed, so those six rows are currently invisible to the tally. They are in
   the coordinator's splice region, so it is your fix, not a lane's.
1b. **`CC-28` is occupied by two different rows, and the spec-meta divergence has a second id.** In the published
   `rust/UI_PARITY.md`: line 8834 is `- **CC-28** — record-name anchor: ...` (a UI-tier row) and line 9575 is
   `| CC-28 | OPEN | Six GraphQL spec meta OBJECT types ...` (the coverage-census row). Separately, line 11369
   `| DB-10 | OPEN |` states the same spec-meta divergence with the same six names under a different id. So my
   closure clears one of three places: whichever id survives, the record-anchor row needs a new id (it is not
   mine to renumber), and `DB-10` should be closed or merged by the same evidence rather than left open.
2. FO-18: do you want the field-order instrument to grow a `possibleTypes` leg, or does the CC-31 pin stay the
   only guard on union order? I would not edit another lane's tracked tool without you saying so.
3. CC-27's 873 edges are worth a lane-budgeted authoring pass (they are all mechanical reference reads). I can
   take it next if it is the priority; it needs a live reference token for the whole run, so it should not
   overlap a batch that might lose Docker.
