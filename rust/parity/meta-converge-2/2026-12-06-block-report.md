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
