# `/metadata` introspection: the port refuses, the reference answers (measured 2026-12-03, main `728ecd09`)

Probe: `python3 /tmp/intro-probe.py` (log `/tmp/intro-probe.log`), port target
`http://127.0.0.1:3081` = `nudge-server` pid 81264 started 12:48:34 +0700 from main's own `rust/target/debug`,
reference target `http://127.0.0.1:3001` with the `Host:` from `/tmp/ref-token-creds.json` (re-minted by
`/tmp/ref-login.py`, `REFLOGIN_RC=0`). Read-only queries on both sides; no token printed.

| query | port `/metadata` | reference `/metadata` | reference `/graphql` |
| --- | --- | --- | --- |
| `{ __schema { queryType { name } } }` | HTTP 200, **339 B, `errors` only**, `GRAPHQL_VALIDATION_FAILED` ×2: `GraphQL introspection has been disabled, but the requested query contained the field "__schema".` + same for `queryType` | HTTP 200, 52 B, `data.__schema.queryType` present | HTTP 200, 52 B, same answer |
| `{ __schema { types { name kind } } }` | HTTP 200, **494 B, errors only** (refuses `__schema` + `types`) | not re-run (covered by the row above) | - |
| `{ __type(name: "WorkflowActionType") { name kind enumValues { name isDeprecated deprecationReason } } }` | HTTP 200, **497 B, errors only** (refuses `__type` + `kind`) | HTTP 200, **1,649 B, `data.__type.enumValues` has 23 entries** | HTTP 200, 24 B, `data.__type` is `null` (the enum lives on the metadata plane only) |

The 23 `enumValues` the reference publishes over `/metadata` is the same 23 that
`rust/crates/server/src/workflow/actions/action_type.rs` declares as `MAX_WORKFLOW_ACTION_TYPES`, so the
reference's introspection answer is a usable oracle for #159's step-type work - which the port currently
withholds.

## Where the refusal is constructed

- `rust/crates/server/src/metadata/api/selection.rs:12421` `fn introspection_disabled(field)` builds the
  message; it is pushed at `:12475` and `:12526` (the two validation arms for meta-typed selections).
- The metadata plane models the introspection shapes (`SCHEMA_FIELD` at `selection.rs:12325`, `META_TYPES` at
  `:12330`) but refuses them at validation time, so there is no answering path on `/metadata`.
- The refusal is *pinned* by tests at `selection.rs:15388` (the message formatter) and the assertion group at
  `:15399`, `:15455`, `:15474`, `:15511`, `:15524`, `:15531` (`disabled("__schema")`, `disabled("queryType")`).
  Any change to this behaviour re-points those pins at the reference's measured answer; it must not delete
  them or drop their strictness.
- The core plane has its own handling: `rust/crates/server/src/query/entry/schema.rs:1316`
  `pub const INTROSPECTION_FIELDS: [&str; 2] = ["__schema", "__type"];` with `classify_root` used at `:1416`.
  Whether the port's `/graphql` answers `__schema` end-to-end is NOT established here - the port core-plane leg
  could not be authenticated in this pass (`POST :3081/auth/login-token` -> HTTP 401
  `{"messages":["Workspace not found"],"error":"WORKSPACE_NOT_FOUND"}` with the workspace id from
  `/tmp/appbeh2-port-token.json`, which belongs to another fixture; log `/tmp/port-core-probe2.log`). A lane
  must mint an origin-matched token for the server it is measuring before reporting that leg.

## Consequence already measured

The wake-contract capture `rust/parity/workflow-wake/wait-contract-2026-12-03.json` (batch S, ledger #267;
the same leg values are also stored byte-identically at
`rust/parity/workflow-mount/wait-contract-2026-12-03.json`) carries 7 legs, 3 of them equal on both sides, and
the two blocked ones are exactly the metadata-plane introspection legs: `wake-up-surface` is 534 B on the port
against 40,251 B on the reference, `workflow-action-type-enum` is 537 B against 668 B. Their port bodies are
this refusal verbatim - `errors[].extensions.code = GRAPHQL_VALIDATION_FAILED` with messages naming `__schema`,
`types`, `kind` on the first leg and `__type`, `kind`, `enumValues` on the second - so neither is a shape gap.
The other two DIFFs (`core-wake-up-surface` 39,075 B vs 41,286 B, `workflow-run-shape` 1,871 B vs 1,914 B) are
real answer differences and stay open independently of this one.

## What closing it requires

1. Allow `__schema` / `__type` selections on `/metadata` Query at validation time, matching the reference's
   leaf rules (the reference accepts `__schema { queryType { name } }` and `__type(name:) { ... }`).
2. Answer them from the metadata schema the plane already builds. The plane models the introspection types
   (`META_TYPES`, `selection.rs:12330`) but has no answering path, so this is an executor gap. The reference's
   *complete* `{ __schema { types { name kind } } }` document size is NOT measured in this pass - only the
   small selections above - so the lane has to capture the full document from the reference first and diff
   against that, not against the SDL/open-api numbers from #250/#257 (those are a different document).
3. Re-capture both sides, store the pair under `rust/parity/backend/` next to this file, and re-point the six
   `disabled(...)` pins at the measured answer in the same commit, keeping the assertions at least as strict.
4. Re-run the two blocked wake-contract legs; #267's `2 blocked` count should drop to 0 without touching the
   other five legs' verdicts.
5. Record the answer for the port's core plane `/graphql` introspection too, with an origin-matched token for
   the server actually under test - that leg is unmeasured here (see the mint failure above), and
   `wake-up-type-on-core` matching at 51 B on both sides does not by itself prove the port answers `__schema`
   on core.
