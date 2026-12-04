# Dispatch envelope window - ledger A/B on tip `dec54aa3`

Two seeded measurements of the same tip with the same binary (`GUARD=depinfo sources=317
newer_than_bin=0`, `BIN_FRESH=1`) taken 11 minutes apart, with only `rust/tools/api-surface-diff.py`
changed between them.

| run | log | rows | api | groups | gaps | `route-missing` |
| --- | --- | --- | --- | --- | --- | --- |
| before | `measure-dec54aa3-before.log` (label `…-dec54aa3-ledger`) | 82 | 80 | 47 | 2 | 32 |
| after | `measure-dec54aa3-after.log` (label `…-dec54aa3-seeded`) | 50 | 48 | 46 | 2 | 0 |

Every other family is identical across the two runs: `route-extra` 35, `op-extra` 6,
`error-contentType` 5, `error-envelope` 2, `introspection` 1, `framing` 1. So the 32 rows are the
whole delta, and they were filed by the instrument, not by the port.

## The mechanism

`PROBE_HEAD_WINDOW = 240` (`rust/tools/api-surface-diff.py`) is how much of a response body the probe
keeps. `envelope_shape()` can only name the top-level keys it can see, so on `/rest/companies` - where
the reference's row list overruns 240 bytes before its root closes - the reference read
`json[data]` while the port, whose rows come back in a different field order and closes sooner, read
`json[data,pageInfo,totalCount]`. `dispatch_clear_verdict()` turned that into
`envelope ref=json[data] port=…`, `dispatch_clear_control()` reported the control as divergent, and the
truth table in `dispatch_clear_outcome()` releases nothing without a clearing control. Result: all 32
paths the metadata dispatcher actually serves stayed rows.

The fix separates the two reads: evidence and truncation reporting stay at the head window, while the
envelope comparison reads `PROBE_ENVELOPE_WINDOW = 8192`
(`rust/tools/api-surface-diff.py`, `get`/`http_probe` now take `window=`). A key delta that involves a
side the wider read still cannot close is reported as `envelope not comparable over the read window` -
not as a proven product divergence, and not as a clear. Sites: `dispatch_clear_control()` and
`run_rest_surface()` pass `ref_envelope=`/`port_envelope=` alongside the head-window bodies.

## Pins

`--dispatch-clear-selftest` (rc 0 on this tree; its line is in both logs) now also asserts:

- the head-window pair reads `json[data]` on one side and is judged **not comparable**;
- the 8192-byte read of the same pair clears with `json[data,pageInfo,totalCount]` on both sides and
  names the wider `shapeWindow`;
- two *closed* envelopes one top-level key apart stay a proven `envelope` divergence, so the wider read
  did not become a blanket clear;
- source anchors: `ref_envelope=ref_full` / `port_envelope=port_full` present, exactly two
  `window=PROBE_ENVELOPE_WINDOW` in the REST leg, one `dispatch_clear_verdict(ref_status, ref_body,` in
  the leg, and the control leg's own `ref_envelope=ref_body, port_envelope=port_body` (line-anchored
  `^def dispatch_clear_control\(` search, because a `source.split("def …")` whose literal sits inside the
  scanned region reads permanently green).

Three independent flips each went RED with a distinct FAIL message (`FLIP f1 RC=1` drops the leg's
envelope args, `f2 RC=1` drops the control's, `f3 RC=1` forces the pre-fix always-divergent rule) and the
file restored byte-identical (`RESTORE_MATCH=1`).
`--differ-fidelity-selftest` and `--route-selftest` also read rc 0 in the same run
(`rust/tools/differ-fidelity-run.sh` executes all three before the two-sided differ).

## Ledger identity (second defect, same measure)

`SEED_RC=1` on the intervening runs was not the port: the fixture signs in through
`NUDGE_PARITY_CREDS`, whose canonical `/tmp/nudge-parity-creds.json` is the UI parity lane's identity
(`probe@local.test` → `56dd297d-…`), while the runner pinned the ledger workspace
`c9cfa6a7-…` (`ledger@local.test`). The idempotence counts queried the pinned workspace and the
`createOneField` wrote to the token's, so an existing `targetProbe` looked absent and the metadata plane
refused it as a duplicate - a validation error that reads as a product bug.

- `nudge_ledger_creds()` / `nudge_creds_email()` in `rust/tools/pg-shared.sh` resolve and export one
  identity file (honours `NUDGE_PARITY_CREDS` when the caller set it, else `NUDGE_LEDGER_CREDS`, else
  `/tmp/nudge-ledger-creds.json`).
- `rust/tools/measure-batch-ledger.sh` stamps `SEED_CREDS=` / `SEED_CREDS_EMAIL=… own_ws=…` and exits 3
  with `SEED_IDENTITY_SPLIT=` instead of dying inside the fixture; it also no longer carries a
  falsified workspace literal in `WS=`.
- `rust/tools/differ-fidelity-run.sh` adopts the same file before `mint-port-token.py`, so the seed and
  the measure authenticate one identity.
- `rust/tools/seed-parity-fixture.py` decodes the minted token's `workspaceId` and names the split
  before it writes anything.

Stamps of the passing run: `BUILD_RC=0 GUARD=depinfo sources=317 newer_than_bin=0 BIN_FRESH=1
SEED_CREDS=/tmp/nudge-ledger-creds.json SEED_RC=0 TARGET_PROBE_TYPES=MORPH_RELATION|10 MEASURE_RC=0
SEEDED_MEASURE_DONE=1`.

## Open rows in the published block (`rust/UI_PARITY.md`, inside the GENERATED markers)

- 35 `route-extra`: the auth REST registrations in `rust/crates/server/src/auth/routes.rs:21-32`,
  `rust/crates/server/src/auth/account_tokens.rs:58-87` and
  `rust/crates/server/src/auth/workspace_lifecycle.rs:1581`. They close when each root answers over
  `/metadata` and the registration is dropped with a two-sided 404 capture.
- 5 `error-contentType`: the printed anchor `rust/crates/server/src/metadata/api.rs:1005` is the
  metadata plane's writer and is **not** what decides these five. `error_field_anchor()` cites one
  file:line per kind, so the whole kind inherits it; the published block's `byFamily` split is
  `core/error/error-contentType: 5` and the five cases are core-plane legs. The deciding writer is
  `SERIALISED_JSON` at `rust/crates/server/src/query/entry/graphql.rs:97`, which reaches the wire
  because `routes/json_charset.rs::keeps_bare_content_type` exempts `/graphql*`. Captured
  two-sided 2026-12-04 in `rust/parity/core-transport-shape-2026-12-04/`: the reference's bare
  subtype is its **execution-phase** writer, not an error-path quirk - every leg where execution
  started answers bare (even a 200 with only `errors`), and the charset appears only on refusals
  raised before execution. Read `surface` and `totals.byFamily`, never `portFileLine`.
- 2 `error-envelope` measurement gaps: `rust/crates/server/src/metadata/api/errors.rs:9` - the
  expired-token probe reports `reference reachedExpiry=True` and did not reach the expiry rejection on
  both sides, so parity for that case is unproven rather than divergent. Needs a token aged on both
  planes in one run.
- 6 `op-extra` roots: `metadata/api/selection.rs:4284`, `:4313`, `:4229`, `query/entry/graphql.rs:3833`,
  `metadata/api/handlers.rs:251`, `metadata/builders.rs:96`.
- 1 `introspection`: `metadata/api/selection.rs:12697`; the related live row is
  `metadata/api/graphql.rs:196` counting `__typename` as a root field.
- 1 `framing` (`empty-body-acceptance`): `rust/crates/server/src/routes/mod.rs:45`.
- Measurement surface still short of the denominator, unrelated to any row: `/metadata` DTO fields
  3802/4562 (83.3%) and DTO types 357/409 (87.3%).

## Which artifact is authoritative

A lane that re-measured before this fix landed sees the **`…-dec54aa3-ledger`** triple — 82 rows /
80 api / 47 groups / 2 gaps with `route-missing 32` — and that number is the pre-fix instrument, not a
regression in the port. The publishable ledger is the **`…-dec54aa3-seeded`** triple: 50 rows / 48 api /
46 groups / 2 gaps, `route-missing 0`, and it is the block spliced into `rust/UI_PARITY.md` inside the
GENERATED markers. The 32-row delta is entirely the head-window envelope read described above. Any
follow-up count must be compared against `-seeded`; if a report cites 82 rows or 32 `route-missing`
after this tip, ask which artifact produced it.
