# CC-3 two-sided re-measure: the `mcpServers` refusal frame (2026-12-06T13:33:03Z)

The census row said "reference answers FORBIDDEN, port answers `[]` (empty list, field resolved)". That
was true of the published tree when the row was filed. On this lane tip the port refuses with the same
frame, and the claim is measured, not inferred: instrument `/tmp/mc-cc3-probe.py`, both planes walked in
one process (`WINDOW_DELTA_S=0`, `REF_AT=PORT_AT=2026-12-06T13:33:03Z`), reference on
`ws-17jjf9u2w16ju9hkk0noxopgi.localhost:3001` with a lane-minted token probed before the walk, port on
`:3077` against `nudge_ui_parity` with its own minted token.

| document | reference | port | fields compared | mismatched |
| --- | --- | --- | --- | --- |
| `query { mcpServers { id name } }` | `FORBIDDEN`, `data: null` | `FORBIDDEN`, `data: null` | 7 | none |
| `query { mcpServers { tools { name } } }` | `FORBIDDEN`, `data: null` | `FORBIDDEN`, `data: null` | 7 | none |
| `query { mcpServer(id: "...") { id } }` | `FORBIDDEN`, `data: {mcpServer: null}` | `FORBIDDEN`, `data: {mcpServer: null}` | 7 | none |
| control `query { getAuthTokensFromLoginToken }` | `GRAPHQL_VALIDATION_FAILED`, no `data` key | `GRAPHQL_VALIDATION_FAILED`, no `data` key | 7 | none |

Each row compares `code`, `message`, `hasSubCodeKey`, `userFriendlyMessage`, `errorCount`, `hasDataKey`,
`dataValue`. The refusal message on both planes is
`Feature flag "IS_MCP_SERVERS_ENABLED" is not enabled for this workspace`, `subCode` is absent on both, and
the control document proves the token was alive (a dead token answers `UNAUTHENTICATED`, not
`GRAPHQL_VALIDATION_FAILED`).

The flag state is a row, not a guess: `psql` on `nudge_ui_parity` for
`core."featureFlag" where key ilike '%MCP%'` returns **0 rows**, which is the
`is_feature_enabled` fallthrough the gate is written against
(`rust/crates/server/src/metadata/api/service.rs:2456` names the key, `:2464` lists the gated roots,
`:2473` builds the refusal frame).

Halves: `ref-frames.json`, `port-frames.json`. Raw answers are kept, so the verdict can be re-derived
without re-walking: `python3 compare-frames.py` reads both halves and prints the per-document field
differences over the seven fields in the table above (it reports `README_FIELDSET_TOTAL_DIFFS=0`, and
`subCode` absent on both planes in all four frames).

Two limits of this capture, stated rather than left to the reader. The frames hold the GraphQL body only -
**HTTP status was never recorded** (`HTTP_KEY_STORED=false`), so this row compares error envelopes, not status
codes; anyone who needs the status plane must re-walk. And the two field sets used while checking this (the
seven above, and a second set substituting `path`/`msgHead` for `userFriendlyMessage`/`hasSubCodeKey`) both
give zero differences, so the closure does not depend on which seven you pick.
