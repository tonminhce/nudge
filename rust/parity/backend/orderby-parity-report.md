# Nudge GraphQL orderBy parity with Twenty 2.61.0

## Reference

- Nudge: `https://github.com/tonminhce/nudge.git`, `main` at `d283061`.
- Twenty: `https://github.com/twentyhq/twenty.git`, commit `4bac2940dcdcbf4bb4c974b628cd5e1b0a2e37e0`, tags `twenty/v2.61.0` and `sdk/v2.61.0`. The literal tag `2.61.0` does not exist, so `twenty/v2.61.0` was used. The Twenty checkout was not modified.

Reference behavior comes from `OrderByArgProcessorService`, `resolveOrderByLeaves(strictValidation: true)` and `CommonQueryOrderFieldParser` in the Twenty tree.

## Changed files

- `rust/crates/server/src/query/runner/order_arg.rs` (new): full orderBy argument parser/validator mirroring Twenty's processor + leaf resolver, including tests.
- `rust/crates/server/src/query/runner/find_many.rs`: delegates `parse_order_by` to the new module; the id tiebreaker is appended only when the caller did not already order by `id`.
- `rust/crates/server/src/query/runner/group_by.rs`: same conditional id tiebreaker for record ordering.
- `rust/crates/server/src/query/runner/mod.rs`: registers `order_arg` and adds `RunnerError::field_not_found` (`FIELD_NOT_FOUND`).
- `rust/crates/server/src/query/entry/graphql.rs`: maps `FIELD_NOT_FOUND` into the friendly GraphQL error set (`extensions.code = BAD_USER_INPUT`, `subCode = FIELD_NOT_FOUND`), matching Twenty's error mapping.

No code comments were added; no tests were weakened.

## Contract implemented

- Object and array input forms produce the same order plan; a non-array object is wrapped exactly once.
- `null`, absent, `[]`, `[{}]` and `{}` produce no ordering; an array entry that is not an object is rejected with `INVALID_QUERY_INPUT` / `orderBy must be an object`.
- Direction must be exactly `AscNullsFirst`, `AscNullsLast`, `DescNullsFirst` or `DescNullsLast` (case-sensitive); anything else yields the messages below.
- Root scalar, join-column, composite, relation and unknown-field handling follows Twenty's leaf resolver, including exact wording.
- Relations: value must be a plain object, only one relation hop, non-direction siblings are silently dropped by flattening, nested target validation and composite target subfields match Twenty.
- Composite roots: require an object; unknown subfield and invalid per-property direction errors match Twenty.
- Leaves are deduplicated by dotted path with first occurrence winning, so a caller `id` ordering wins over the appended tiebreaker.
- `FIELD_NOT_FOUND` and `INVALID_QUERY_INPUT` codes match Twenty's `CommonQueryRunnerExceptionCode` values.

## Before / after measurements

Measured by calling `parse_order_by` (the same fixture schema and 25 inputs) on pristine `d283061` and on the patched tree.

| Case | Before (`d283061`) | After (patched) |
| --- | --- | --- |
| absent / `[]` / `{}` / `[{}]` | OK, no orders | OK, no orders |
| object form / array form | OK, same plan | OK, same plan |
| `[{"id":"Asc"}]` | `INVALID_DIRECTION` / `Invalid direction: Asc` | `INVALID_QUERY_INPUT` / `Scalar field "id" requires a direction value (AscNullsFirst, AscNullsLast, DescNullsFirst, DescNullsLast)` |
| `[{"id":3}]` | `INVALID_QUERY_INPUT` / `orderBy leaf must be a direction` | same `Scalar field` message as above |
| `[{"nope":"AscNullsLast"}]` | OK, emits `LOWER("person"."nope")` | `FIELD_NOT_FOUND` / `Field "nope" does not exist or is not sortable` |
| `[{"company":"AscNullsLast"}]` | OK, emits `LOWER("person"."company")` | `INVALID_QUERY_INPUT` / `Relation field "company" requires nested field ordering (...)` |
| `[{"company":{}}]` | OK, no orders | same relation error |
| `[{"company":{"name":"AscNullsLast"}}]` | OK, join plan | OK, same join plan |
| `[{"company":{"name":{"firstName":...}}}]` | `INVALID_QUERY_INPUT` / `orderBy leaf must be a direction` | `INVALID_QUERY_INPUT` / `Field "company.name" does not support nested ordering` |
| `[{"company":{"nope":...}}]` | OK, emits `"person_company"."nope"` | `FIELD_NOT_FOUND` / `Nested field "nope" not found in target object "company"` |
| `[{"name":"AscNullsLast"}]` | `UNKNOWN_SUB_FIELD` / `Sub field "" not found ...` | `INVALID_QUERY_INPUT` / `Composite field "name" requires subfield ordering (...)` |
| `[{"name":{"bogus":...}}]` | `UNKNOWN_SUB_FIELD` / `Sub field "bogus" not found ...` | `INVALID_QUERY_INPUT` / `Sub field "bogus" not found for composite field "name"` |
| `[{"name":{"firstName":"Asc"}}]` | `INVALID_DIRECTION` | `INVALID_QUERY_INPUT` / `Composite sub field "name.firstName" requires a direction value (...)` |
| `[{"name":{"firstName":...,"bogus":"x"}}]` | `INVALID_DIRECTION` / `Invalid direction: x` | `INVALID_QUERY_INPUT` / `Sub field "bogus" not found for composite field "name"` |
| multiple entries | OK, input order kept | OK, input order kept |
| duplicate `id` entries | OK, both leaves emitted | OK, first leaf wins (deduplicated) |
| `companyId` join column | OK | OK |
| relation with one valid and one invalid sibling | `INVALID_DIRECTION` | OK, invalid sibling dropped by flattening |
| string top-level / `[null]` / nested array | `INVALID_QUERY_INPUT` / `orderBy must be an object` | unchanged |

Full raw logs: `baseline-measure.log` (before), `after-measure.log` (after).

## Verification

- `cargo fmt --all` and `cargo fmt --all -- --check`: clean.
- `cargo clippy -j 2 -p nudge-server --all-targets -- -D warnings`: clean.
- `cargo test -j 2 -p nudge-server query::runner::order_arg::tests`: 9 passed, 0 failed.
- `cargo test -j 2 -p nudge-server`: 1545 passed, 25 failed. All 25 failures are infrastructure-gated (`NotPresent` for the isolated workspace test database or Redis fixture, e.g. `access group database tests require the isolated workspace test database: NotPresent`), not assertions about orderBy; the same tests cannot run in this sandbox on pristine HEAD either.
- `git apply --check orderby-parity.patch` against pristine `d283061`: applies cleanly.

## Notes / limitations

- Twenty's GraphQL schema omits one-to-many relation fields from the orderBy input type, so those requests fail at GraphQL validation. Nudge's runner receives raw JSON, so it rejects them with the existing runner message `only to-one relations are supported in orderBy`. This is the closest runner-level equivalent.
- Twenty passes `[null]` through its list coercion and would crash in `Object.entries(null)`; Nudge keeps the explicit `INVALID_QUERY_INPUT` / `orderBy must be an object` rejection instead of reproducing an internal error.
- No remote was pushed; the Twenty checkout remains clean.
- Environment note: the Rust 1.99.1 distribution mirror returned 404 for `rustfmt`/`clippy`, so the matching components were installed from `static.rust-lang.org/dist/2026-10-15/` before running the gates.

## Local verification addendum (2026-12-02)

- Applied cleanly to local `main` at `d2830617` in `feature/orderby-parity`.
- Local `cargo test -j 2 -p nudge-server query::runner::order_arg::tests`: 9 passed, 0 failed.
- Local `cargo clippy -j 2 -p nudge-server --all-targets -- -D warnings`: exit 0.
- `rust/tools/orderby-parity-probe.py` sent the same 19 read-only documents to the live reference and the lane server. Baseline `main`: 8/19 status+error verdicts matched. Patched lane: 18/19 matched.
- The live probe found one additional mismatch not covered by the original parser table: a top-level string returned `orderBy must be an object` on the port while the reference returned `Invalid argument: "orderBy" must be an array`. `order_by_entries` now preserves object/array coercion and emits the reference message for other top-level scalars; the regression test pins it.
- The remaining mismatch is `[null]`: the reference returns `INTERNAL_SERVER_ERROR` / `Cannot convert undefined or null to object`; the port keeps the explicit `BAD_USER_INPUT` / `INVALID_QUERY_INPUT` rejection rather than reproducing the crash.
- Successful documents returned the same response shape on both sides. Row-order parity is not claimed from this capture: the read-only reference fixture has one person and the lane database has none, so the order plan is covered by the parser tests instead.

Artifacts: `rust/parity/backend/orderby-parity-before-2026-12-02.json`,
`rust/parity/backend/orderby-parity-after-2026-12-02.json`, and the probe script above.

