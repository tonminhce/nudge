# Ledger rows proposed by the workflow-tier lane — 2026-12-06

These are the rows the lane wants in the parity ledger, written here rather than into
`rust/UI_PARITY.md` (the coordinator owns the ledgers) and here rather than into
`LEDGER-ROWS-2026-12-05.md` because that file belongs to the parallel session working in this same
worktree and is untracked — committing it would publish their work under my name. Fold whichever of
these you accept; each row states its own evidence class.

The classes are not decorative: **port-source-derived** means I read the port's code and nothing else,
so the row proves the port does X and says nothing about the reference. **two-sided** means I have a
reference artifact and a port artifact measured in the same round against the same contract.

## Machine-readable rows — the state cell is ONE bare token, the prose stays in the description cell

Only rows whose first cell matches the checker's vocabulary are counted at all, and `LW-n` / `TR-n` do **not**
match it: the vocabulary on `origin/main 87518394` is
`^(?:FU|CC|UI|MO|PR|KS|FO|DB|AI|AB|A|WF)-[0-9]+[a-z]?$` (`check-ledger-grammar.py:35`). So everything below
that heading is prose to the tally, which is the exact failure the coordinator named — a row that prints and
counts as neither open nor closed. These four rows use the `WF` family because that family already exists for
this tier: the census emitter `rust/parity/coverage-census-2026-12-05/workflow/emit-workflow-rows.py` writes
`WF-1..WF-18` into the `census-wf-rows` region, and the six cells match its grammar
(`id`, `state`, `divergence`, `reference`, `port`, `capture path`) so a splice can move a row between the two
regions without re-shaping it.

Id-allocation caveat, stated so it is not discovered later: **`WF-19..22` are proposed, not claimed from the
emitter.** Measured free — `git grep -E 'WF-19|WF-2[0-9]' origin/main -- rust` is empty and the emitter's own
seed comment (`emit-workflow-rows.py:123`) says its family starts at `WF-1`, so it will reach these numbers if
its list grows. `dups` is a reported column in `LEDGER_GRAMMAR|...`, so a collision surfaces as a count rather
than silently; the alternative numbering is `CC-35..38`, also measured free (CC runs CC-1..CC-34 plus CC-18a).
The coordinator picks one; the anchors do not change.

| # | state | measured divergence | reference | port | capture path |
| --- | --- | --- | --- | --- | --- |
| WF-19 | OPEN | the application step-permission map is EQUAL on both sides and enforced on only one path. The maps agree 3 == 3 (`SEND_EMAIL` and `DRAFT_EMAIL` to `SEND_EMAIL_TOOL`, `CREATE_CALENDAR_EVENT` to `CREATE_CALENDAR_EVENT_TOOL`, `MCP_TOOL` in neither), but the port's `permission_flag()` has **no runtime caller**: repo-wide it is read by three assertions in `actions/tests.rs` and by nothing in the run path, so a version belonging to an application that lacks `SEND_EMAIL_TOOL` still sends mail. Direction: one call site, not a design question - invoke the existing `permission_flag()` inside the dispatch at `live.rs:1115` (the hook that already sits beside `assert_action_type_enabled`) and return the refusal as the step result the way the reference orders it (permission assert at `:429`, between the enabled check at `:287-292` and the usage gate at `:434`). The map itself needs no work because it already reads 3 == 3, so the row closes on a behaviour leg: a seeded application without the flag runs SEND_EMAIL today and must refuse after the call, which is a db-backed `nudge-server` leg and therefore the gate's, not a lane-side unit test. | `ref-source/wf-workflow-executor.workspace-service.js:429` calls `assertRunApplicationMayUseStepOrThrow` inside the step try, after `assertActionTypeEnabled` (`:287-292`) and before the usage gate (`:434`), off `ref-source/wf-application-workflow-step-permission-flags.constant.js` | `rust/crates/server/src/workflow/actions/action_type.rs:126-131` (definition, 3 entries), consumers `workflow/actions/tests.rs:249,255,261` only, dispatch `workflow/actions/live.rs:1106` with its flag hook at `:1115` | `rust/parity/workflow/definitions/mcp-execution-2026-12-06.md` |
| WF-20 | OPEN | the port's MCP error text ignores the content item's type, and a 22-shape table now says exactly which classes differ. Measured two-sided: **13 agree, 9 divergent** - the reference half is the shipped selector executed inside the container, the port half is this module's own code sliced out of `mcp_client.rs` at run time and compiled, so neither half is a quote. The agreeing classes are a `text` item alone (both answer `boom`), two `text` items (both join with a newline), an empty content list, a `text` whose value is `""` or null, and a `resource` item carrying nested text - that last one agrees by coincidence: the raw item has no top-level `text` for the port to read and the reference filters the stripped `resource` element out. The four the fix targets are a non-`text` item that also carries a top-level `text` (image, audio, resource, and a mixed list): the reference answers `The MCP server reported an error` where the port leaks the string. The other five are two different mechanisms and need a tier ruling rather than a filter: an item whose `type` is unrecognised or absent, and a result with no `content` key, make the reference **throw** (3 cases - `TypeError: Cannot read properties of undefined (reading 'type')` from the switch's missing `default` arm and `... (reading 'map')` for the absent key) where the port answers, and on the success path the same missing arm gives the reference `{"content":[null]}` and a dropped property (`{"type":"text"}`) against the port's `{"content":[]}` and `{"type":"text","text":null}`. Direction: send the error join through the strip the success path already uses and then filter on the type - one call site, `mcp_client.rs:200-210` - which the instrument proves closes exactly those four leaked-text cases (flip run: **9 divergent to 5**); the residual 5 are the throw-versus-answer and undefined-versus-null decisions, since matching the reference there means a step failing with a TypeError instead of returning a value. CORRECTION to this row's earlier text: it cited a `formatErrorText` class with a single-item bypass (`contentItems.length === 1` returning `extractTextContent(items[0])`) said to be captured from `/app/packages/twenty-shared/dist/errors/index.js`; that path does not exist in the container and both `formatErrorText` and `static extractTextContent` read **0 hits across `/app`**, so the bypass was never measured reference behaviour - `definitions/format-error-text-2026-12-06.md` is marked unprovenanced and this row no longer depends on it. The open question this row left ("which caller the MCP step reaches") is now answered: `grep -rl fromCallToolResultToToolOutput /app/packages` returns four paths (the util, its source map, `mcp-server-tool-call.service.js` and that map), and the workflow step reaches that service from `mcp-tool/services/mcp-tool-call.service.js:15`, so the util IS the step's carrier and no `formatErrorText` sits between them. | `ref-source/wf-from-call-tool-result-to-tool-output.util.js:43-47` (filter `item.type === 'text'` after the strip at `:13-41`, which has no `default` arm), live bytes md5 `cb44722516384dba8436531273c9f820` equal to the tracked copy, at `/app/packages/twenty-server/dist/engine/metadata-modules/mcp-server/utils/from-call-tool-result-to-tool-output.util.js`, called from `mcp-server-tool-call.service.js:41`; the workflow step reaches that file through `dist/modules/workflow/workflow-executor/workflow-actions/mcp-tool/services/mcp-tool-call.service.js:15` | `rust/crates/server/src/workflow/actions/mcp_client.rs:200-210` (the unfiltered join, reading `item.get("text")` off the RAW items) inside `from_call_tool_result` `:194-227`, refusal fallback `:212-216`, the success-path mirror `content_items_without_binary_payload` `:229-288` (`?` at `:237`, `_ => return None` at `:280`), const `workflow/actions/exec.rs:3072` | `rust/parity/workflow/mcp-error-shapes.{ref,port,verdict}-2026-12-06.json` over the shared matrix `rust/parity/workflow/mcp-error-shapes-2026-12-06.json`, instrument `rust/parity/workflow/run-mcp-error-shapes.py` (md5-proves the carrier, slices the port code, `--flip` witness `mcp-error-shapes.flipped-verdict-2026-12-06.json`), carrier note `rust/parity/workflow/definitions/mcp-execution-2026-12-06.md` |
| WF-21 | OPEN | the port has no MCP auth tier. The reference resolves a connected account and its token before each call, retries once on a 401 with a refreshed token, and sends `Authorization: Bearer`; with no account it refuses with `Connect an account for the <label> MCP server before using its tools.` The port sends only `accept` and `mcp-session-id`, that message has **0** matches in `rust/crates/server/src`, `connected_account` appears **0** times in `mcp_client.rs`, and every `connected_account` hit under `workflow/` belongs to the calendar tier. Direction: this is a feature build with three named parts and no open measurement - resolve the connected account for the server handle before the call, send `Authorization: Bearer` at the header build `mcp_client.rs:368-382`, retry once on a 401 with a refreshed token, and refuse with the reference's exact string when no account exists. The refusal text is captured verbatim so the leg can be pinned by equality rather than by paraphrase; the 401-retry count (one, then surface) is the one behaviour the reference cannot be made to demonstrate against this read-only host, so the retry leg ships as a port-side fixture against a stubbed MCP server and the wire contract stays a CEILING named in the same row. | `ref-source/wf-mcp-server-client.service.js:68-70` account resolve, `:84-105` 401 refresh retry (predicate `isUnauthorizedError` `:38`), `:120-122` Bearer header; refusal text `ref-source/wf-mcp-server-tool-call.service.js:66-73` | `rust/crates/server/src/workflow/actions/mcp_client.rs:368-382` (header build, `accept` `:377`, `mcp-session-id` `:382`), calendar-only accounts `workflow/actions/live.rs:832-951` and `workflow/actions/exec.rs:2310-2584` | `rust/parity/workflow/definitions/mcp-execution-2026-12-06.md` |
| WF-22 | OPEN | a step run is unmetered on the port. The reference asks a usage-admission service whether the node may run, keyed to resource `WORKFLOW` and operation `WORKFLOW_EXECUTION`, and returns the refusal as the step result ahead of execution; the port's run path consults nothing — `quota` and `credits` both read **0** hits under `rust/crates/server/src/workflow`. The machinery exists elsewhere (`ai/credits.rs` has `QuotaCounter`, `is_workspace_credit_limit`, `build_counters`), it is just not reachable from a workflow step. Direction: call the existing admission path from the step run instead of writing a new one - `ai/credits.rs:373,412,578` already build the counters, so the work is the keyed ask (resource `WORKFLOW`, operation `WORKFLOW_EXECUTION`) plus returning the refusal as the step result ahead of execution, matching the reference's `getNodeRunRefusal` at `:293-301` called at `:434` and returned at `:437-440`. What is NOT measured is which workspace the reference refuses for: the admission answer depends on live usage rows, and reading them means writing usage to the reference, so the numeric threshold is a CEILING for this lane and the row is closed by a port-side leg that asserts the refusal shape (the step returns the gate's message, the action never runs) rather than by a quota value copied across. | `ref-source/wf-workflow-executor.workspace-service.js:293-301` (`getNodeRunRefusal` to `usageQuotaAdmissionService.assertUsageAllowed`) called at `:434`, refusal returned at `:437-440` | `rust/crates/server/src/ai/credits.rs:373,412,578` against a `grep -rn -e quota -e credits` over `rust/crates/server/src/workflow` that returns 0 hits | `rust/parity/workflow/definitions/mcp-execution-2026-12-06.md` |

### WF-17 closed as an executed leg, not a source read — `WF-23..WF-28`

The census row said the Handlebars leg is unobservable (`verdict.json` recorded `verdict=NOT_MEASURED`,
reason "no dry-run endpoint on either side + reference read-only"). Both halves of that reason are false in a
way I can now show: the reference's shipped bundle **exports** the resolvers, so the leg was never about the
dry-run endpoint — it needed the resolvers executed, not the engine run. The instrument is
`rust/parity/workflow/capture-reference-template-oracle.py` (`docker exec -i twenty-ref node` importing the
2.61.0 dist bytes, provenance-stamped against `origin/main`: all six modules
`live_bytes_identical_to_origin_main`) and `rust/parity/workflow/capture-port-template-oracle.py` (the port's
real `workflow/variable/*.rs` + `workflow/filter.rs` compiled into a throwaway harness crate, source md5s in
the artifact), over one shared matrix
`rust/parity/workflow/template-matrix-2026-12-06.json`. `build-template-matrix-sweep.py` regenerates the
operand sweep inside that matrix (6 types × 20 operand names × 3 value states). The verdict is produced by
`diff-template-oracles.py`. Its current reading is **484 cases, 817 field checks, 0 unscored, 484 agree, 0
divergent**; the same instrument on the pre-refactor `filter.rs` read **460 agree, 3 divergent** over 463
cases, and before WF-24/WF-25 **425 agree, 38 divergent** over the same 390 decision cases. The 21 extra
cases are the `S-DATE_TIME-IS_RELATIVE-*` fixture family WF-26 needed, added to the matrix in this round,
so the two readings that differ by 3 rather than by 24 are the closures and not a changed matrix. Each
divergence is labelled with a mechanism derived from its own answers, so a family cannot
be renamed without the artifact changing; the current artifact reports `mechanisms: {}` for that reason.

| # | state | measured divergence | reference | port | capture path |
| --- | --- | --- | --- | --- | --- |
| WF-23 | CLOSED | the template-variable syntax family is measured equal on both planes, which retires the `NOT_MEASURED` reason: 52 token cases × 7 fields (parse, format, roundtrip, replace, malformed, pattern matches, `isVariableReference`) plus 6 format cases × 2 fields = 376 checks, **divergent=0**, across the bare/spacing/name/empty/nest/malformed/adjacent/fallback groups. The pattern is `/{{[^{}]+}}/g` on both sides, the fallback clause is `default: "…"` with `\\` and `"` escapes on both sides, and the malformed scan (replace-valid-then-look-for-stray-braces) returns the same index/`undefined` answer for all 23 found and all 34 not-found cases. | `twenty-shared/dist/utils` `parseTemplateVariableWithFallback`, `formatTemplateVariableWithFallback`, `replaceTemplateVariables`, `findMalformedTemplateVariable`, `TEMPLATE_VARIABLE_PATTERN` executed inside `twenty-ref` (md5-equal to `origin/main:rust/parity/workflow/ref-source/*`) | `rust/crates/server/src/workflow/variable/template.rs` (md5 `dca8425b61e4cce1925ca7f9b160745b`) and `variable/resolve.rs` (md5 `4d7d3099a9e3546b5f662b3cd26057a9`) compiled from `workflow-tier` head `8347af83` | `rust/parity/workflow/handlebars/template-family.verdict-2026-12-06.json` |
| WF-24 | CLOSED | the collapse of "the variable resolved to nothing" into JSON `null` is gone, measured with the same instrument on the same 390-case decision matrix with only the port's `filter.rs` differing: **sweep divergent 38 to 3** (before md5 `c2417f74fa54ab77ce6884c8ee5d6838` at `8347af83`, after `7e15ea23fc7dbcc666616f6d56432c48`). Both families this row named left the verdict: `nothing-resolves-to-null` 26 to 1 (the survivor is the WF-26 `IS_RELATIVE` leg, not this mechanism) and `undefined-in-answer` 2 to 0 — operand pair rows O11/O15 now answer `{state:"undefined"}` on both planes (`PORT_RESOLVER_UNDEFINED_ROWS=O11,O15`), so the resolver seam carries defined-ness as `Option<Value>` instead of `unwrap_or_null()`. The equality inversion closed with it (D02 `IS`, D18 `IS_NOT`) because `js_is_equal` gives lodash `isEqual(left, undefined)` false where Rust null-equality matched, and the number arm's 14 `S-NUMBER-*-undefined` throws plus D22 closed because the arm now dispatches on the operand FIRST like `evaluateNumberFilter` and converts with JS coercion (`Number(undefined)=NaN`, `Number(null)=0`) instead of early-returning false. Group readings after: decision 30 cases/0 divergent, operand 15/0, sweep:NUMBER 60/0, sweep:TEXT 60/0, sweep:ARRAY 60/0, sweep:BOOLEAN 60/0. The pin that asserted the old contract was re-anchored to the reference's own row rather than relaxed: the 48-row capture answers `{state:"undefined"}` for `{{trigger.properties.after.nope.deep}}`, and `a_missing_path_resolves_to_null` became `a_missing_path_reaches_the_filter_undefined` asserting `None`; 13 pins pass, `RESOLVER_MATRIX MATCHED=376 ROWS=48`, `OPERAND_TABLE MATCHED=12 NULL=R16 UNDEFINED=R03`. | `twenty-server/dist/modules/workflow/workflow-executor/utils/resolve-filter-value-and-operand.util.js:20-21` (switch guard on `resolvedValue !== null`) and `workflow-actions/filter/utils/evaluate-filter-conditions.util.js` (`evaluateNumberFilter:314-334` operand-first, `evaluateTextAndArrayFilter:114-129` via `lodash.isequal`, `isEmptyNumberValue:311-313`) | `rust/crates/server/src/workflow/filter.rs:59-76` (`resolve_input` to `Option<Value>` plus `is_defined`), `:122-185` (`js_string`, `js_number`, `js_is_equal`, `js_strict_eq`), `:355-376` (number arm), `:460-486` (text arm with the reference's null-equivalent term), emptiness map `:78-86` | `rust/parity/workflow/handlebars/template-family.verdict-2026-12-06.json` (`mechanisms`, `byGroup`) |
| WF-25 | CLOSED | the `RAW_JSON` arm no longer accepts operands the reference refuses: sweep:RAW_JSON runs **60 cases with divergent 0** (was **8 divergent** under mechanism `operand-accepted-by-port-only` — `IS`, `IS_NOT`, `LESS_THAN_OR_EQUAL`, `GREATER_THAN_OR_EQUAL` each on a defined literal). The port now carries the reference's own `evaluateRawJsonFilter`: `parseRawJsonOperand` (a string trimmed to `null` becomes null, otherwise `parseJson` with the `?? original` fallback, non-strings pass through unchanged), emptiness as `!isDefined(jsonValue) or jsonValue === '' (the two-term disjunction)`, the search over `JSON.stringify(jsonValue).toLowerCase()` against `String(rightOperand ?? '')`, and only the four operands `CONTAINS`, `DOES_NOT_CONTAIN`, `IS_EMPTY`, `IS_NOT_EMPTY` — every other of the 16 enum names plus the 4 un-listed ones takes the `Operand X not supported for raw JSON filter` throw. The throw contract still agrees sweep-wide: 276 of the 390 decision cases throw on both planes. | `ref-source/ref-evaluate-filter-conditions.util.js:131-156` (`parseRawJsonOperand`, `evaluateRawJsonFilter`), read out of `twenty-server/dist/modules/workflow/workflow-actions/filter/utils/evaluate-filter-conditions.util.js` | `rust/crates/server/src/workflow/filter.rs:417-458` (`parse_raw_json_operand`, `evaluate_raw_json_filter`), dispatched on `RAW_JSON` in the type table at `:901-945` | `rust/parity/workflow/handlebars/template-family.verdict-2026-12-06.json` (`byGroup`) |
| WF-26 | CLOSED | the `IS_RELATIVE` engine is ported and measured two-sided, and the three surviving sweep divergences are gone: **484 cases, 817 checks, 484 agree, divergent 0** (`WF17_MECHANISMS=0`), where the same instrument read **460 agree, 3 divergent** on the pre-fix `filter.rs`. The fixture is the reference's own spellings, not invented ones: 21 `S-DATE_TIME-IS_RELATIVE-*` legs were added to `template-matrix-2026-12-06.json` carrying the stringified `relativeDateFilter` object, because the shipped `safeParseRelativeDateFilterJsonStringified` parses **only** that shape — the legacy `PAST_3_DAY` string and a bare ISO date both yield `parsed: null`, so the pre-existing three legs were refusal legs all along and closed as `answer: false` on both planes. Six of the 24 legs answer true and eighteen false, which is what makes the agreement decisive rather than an all-false coincidence: `{"direction":"THIS","unit":"YEAR"}` against `2026-01-01T00:00:00Z` is TRUE (the period start is inside the window) and `{"direction":"PAST","amount":1,"unit":"YEAR"}` against the same instant is FALSE (the period end is exclusive), so the half-open `[start, end)` rule is pinned end to end. The value contract was measured before it was ported: the window table replays **456 rows (328 windows, 128 `Amount is required` throws) with mismatched=0** and the zod schema table **37 rows (13 accepted, 24 refused) with mismatched=0**, and it settled three readings a source check would have gotten wrong — an explicit `amount: null` parses but is refused by the `isDefined` guard for PAST and NEXT exactly like an absent amount, `THIS` ignores the amount entirely (amount 3 gives the same window as amount 1), and a `timezone` field passes zod but never reaches the window because the util pins `toZonedDateTimeISO('UTC')` at `:35`, so the port drops it. Four flips were run to prove the legs bite: dropping the `* 12` from the YEAR shift gives `W-20261206-YEAR-PAST-A1: the reference window is 2025-01-01..2026-01-01, the port's is 2025-12-01..2026-01-01`; accepting `amount >= 0` gives `{"direction":"PAST","amount":0,"unit":"DAY"}: the reference refuses it, the port parsed it`; mapping SUNDAY to 1 gives `W-20261206-WEEK-THIS-FSU-A1: the reference is 2026-12-06..2026-12-13, the port's is 2026-11-30..2026-12-07`; and the half-open flip (`left <= end`) does NOT bite the unit pins (its two boolean legs sit a century outside every window the table can build), so it was proven at the sweep level instead — re-captured port half, `VERDICT=MEASURED-DIVERGENT COMPARED=484 AGREE=480 DIVERGENT=4` on exactly the four PAST legs whose left instant equals the window end, and the new pin went red on the accepting-count equality assert. Both halves were taken in one run: `WF26_RELATIVE_LEGS=24 DIVERGENT=0 ACCEPTING=6 STAMP_GAP_S=8`, and the pin now asserts the stamp gap is under 900 s because a relative window moves with the clock. | `ref-source/ref-relative-date-window.json` (456 windowRows plus 37 evaluatorRows, read out of `twenty-shared/dist/utils/index.mjs` and `dist/modules/workflow/workflow-executor/workflow-actions/filter/utils/parse-and-evaluate-relative-date-filter.util.js` inside `twenty-ref`, md5 of the evaluator util `cb44722516384dba8436531273c9f820` against the container's live bytes; zod schema bodies in `ref-source/ref-relative-date-schema.json`, util bodies in `ref-source/ref-shared-util-bodies.json`) | `rust/crates/server/src/workflow/filter.rs:572-778` (the engine: units const `:572`, amount enum `:577`, `period_start` `:611`, `next_period_start` `:639`, `shift_units` `:654`, the four zod mirrors `:668-715`, `parse_relative_date_filter` `:717-738`, `relative_window` `:740-768`, `evaluate_relative_date_filter` `:770-778`) and the dispatch arm `:816` inside `evaluate_date_filter` `:780-821`, file md5 `3f983a8227140e6be8b3980dd67ab05e` | `rust/parity/workflow/ref-source/ref-relative-date-window.json` plus `rust/parity/workflow/handlebars/template-family.verdict-2026-12-06.json`; pins `the_relative_date_window_replays_the_reference_table`, `the_relative_date_parser_replays_the_reference_schema_rows`, `the_relative_date_sweep_legs_are_measured_equal_on_both_planes` in `rust/parity/workflow/run-filter-pins.py` (16 pins pass) |
| WF-27 | CLOSED | the operand vocabulary is measured, not assumed: the reference's `ViewFilterOperand` has **16** members (`IS IS_NOT_NULL IS_NOT LESS_THAN_OR_EQUAL GREATER_THAN_OR_EQUAL IS_BEFORE IS_AFTER CONTAINS DOES_NOT_CONTAIN IS_EMPTY IS_NOT_EMPTY IS_RELATIVE IS_IN_PAST IS_IN_FUTURE IS_TODAY VECTOR_SEARCH`) and the sweep ran all 16 plus the 4 names the enum lacks (`IN NOT_IN BETWEEN END_WITH`) so an un-listed name could not hide. The unsupported-operand contract is **equal** for the three text-shaped types: `TEXT`, `ARRAY` and `BOOLEAN` sweep 60 legs each with **divergent=0**, including identical throw sets (all 14 unsupported names throw on both planes, and the port's message carries the converted operand exactly as the reference's `Operand undefined not supported for this filter type` does). | `twenty-shared/dist/types/ViewFilterOperand.mjs` read out of the container (16 assignments) | `rust/crates/server/src/workflow/filter.rs:901-945` dispatch table, throw path `FilterError` | `rust/parity/workflow/handlebars/template-family.verdict-2026-12-06.json` (`byGroup`) |
| WF-28 | OPEN | the three capture dirs `WF-18` names hold nothing because **they are not this lane's paths to fill** — re-measured on the current tips: `workflow/run-status`, `mcp-ai/ai-agent`, `mcp-ai/mcp-client` are `0` tracked files on `origin/main` **and** on `feature/workflow-tier` head, and absent from disk, while `workflow/action-types=2`, `workflow/handlebars=3`, `workflow/triggers=5` reproduce the row's numbers exactly. The census cites them from `CITED_DIRS` (`emit-workflow-rows.py:57-58`), which lives under `rust/parity/coverage-census-2026-12-05/` — the census lane's tree, not `rust/parity/workflow/`. So the row is not a missing capture on my side: it is either that emitter dropping the three entries or its lane committing them, and every WF row I have written anchors a path that is tracked. Direction: this is not a capture Qoder can produce, so it does not close here - the number is three cited directories and zero tracked files in any tree, and the fix belongs to the emitter at `rust/parity/coverage-census-2026-12-05/workflow/emit-workflow-rows.py:57-58`, which either drops those `CITED_DIRS` entries or the census lane commits them; nothing under `rust/parity/workflow/**` is missing, so the row carries no measurement debt for this tier. | `rust/parity/coverage-census-2026-12-05/workflow/emit-workflow-rows.py:57-58` (`CITED_DIRS`), `git ls-tree -r --name-only origin/main -- rust/parity/coverage-census-2026-12-05` (36 paths, none in the three dirs) | `git ls-tree` on this lane's head for the same dirs returns 0, and `rust/parity/workflow/handlebars/` carries the WF-17 evidence instead | `rust/parity/coverage-census-2026-12-05/workflow` + `mcp-ai` |

The one-line patch WF-23 needs from the coordinator, since the emitter owns the row text:
`rust/parity/coverage-census-2026-12-05/workflow/emit-workflow-rows.py:431` reads
`"CEILING" if hb.get("verdict") == "NOT_MEASURED" else "OPEN"` — an equality artifact would still emit `OPEN`.
Point it at the counted fields instead (property, not snapshot): read
`rust/parity/workflow/handlebars/template-family.verdict-2026-12-06.json` and take
`CLOSED` when `byGroup` is empty of divergences for the `template:*`/`format` groups, `OPEN` naming
`mechanisms` otherwise. The census `workflow/handlebars/verdict.json` should then be replaced by that file
rather than re-written by hand.

| WF-29 | CLOSED | the trigger-surface question is measured live on both planes and the "five trigger kinds" reading is a surface confusion: the five `*TriggerSettings` names in `objects-plane-wire-diff-2026-11-30.json` sit in `roles[7].reference.topLevelFields` (`operation: FindManyLogicFunctions`, the port half of that role is empty) so they are **fields of the `LogicFunction` object**, not kinds and not type names. Measured with a freshly minted token on each plane, zero cases either way: names ending `TriggerSettings` as a TYPE = **0 reference `/metadata`, 0 reference `/graphql`, 0 port `/metadata`, 0 port `/graphql`; ENUMs whose name contains "trigger" = 0 on all four**; `LogicFunction` is published by both sides with **18 fields each, the same 18 names, all five settings fields present on both**, and `WorkflowRun` by both sides with 18 fields and no trigger-named field. The kind set therefore stays where the WF-5 replacement puts it: the bundle's `WorkflowTriggerType` (4 members, `registerEnumType` count 0) plus `core."workflowVersion".triggers` jsonb. Field ORDER differs and is recorded as an observation only — reference declaration order vs the port's alphabetical — no name is side-only. | `scan-trigger-types.py` / `read-carrier-fields.py` over the live `twenty-ref` planes (730 metadata types / 664 core) and `ref-source/wf-workflow-trigger.type.js:12-15` | `rust/crates/server/src/metadata/api/selection.rs:3454-3467` (`("LogicFunction", "cronTriggerSettings", "JSON")` …) and the field list at `:9891-9900`, read against the live parity server `:3076` (605 metadata types / 670 core) | `rust/parity/workflow/definitions/trigger-surface-2026-12-06/README.md` |
| WF-30 | OPEN | one metadata-plane trigger-name is reference-only: the reference publishes **13** types matching `trigger` where the port publishes **12**, and the extra is `GettingStartedWorkflowPreviewTrigger` (no port-side member; the other 12 names are identical on both sides — `TriggerAddPeopleToMessageList{JobInput,JobResult,Input,Result}`, `TriggerInstallApplication*`, `TriggerUninstallApplication*`, `TriggerUpgradeApplication*`). This is a member of the `WF-8` type-name denominator rather than a new tier, so it is filed here because the scan that found it was run for WF-29; merge it into WF-8 if the coordinator prefers one row per carrier. Direction: one missing type registration, not an open question - the deciding numbers are 13 reference names against 12 port names with exactly one side-only entry, so the row closes either when the port declares `GettingStartedWorkflowPreviewTrigger` beside its siblings at `rust/crates/server/src/metadata/api/selection.rs:2053,2055` (that file is meta-converge's, so this lane reports rather than edits) or when the coordinator folds it into the WF-8 type-name denominator. | `/tmp` scan of `http://127.0.0.1:3001/metadata` `__schema.types` under a lane-minted token, tracked at `ref-trigger-scan.json` (13 names, incl. `GettingStartedWorkflowPreviewTrigger`) | same query against the live port plane `:3076/metadata`, tracked at `port_metadata-trigger-scan.json` (12 names); the port declares the siblings `GettingStartedWorkflow` and `GettingStartedWorkflowPreview` at `rust/crates/server/src/metadata/api/selection.rs:2053`, `:2055` but `GettingStartedWorkflowPreviewTrigger` reads **0** matches under `rust/crates/server/src/metadata` — it survives only as an SDK asset at `rust/crates/server/src/routes/rest_app/assets/twenty-client-sdk-metadata.mjs:2656`, which publishes nothing | `rust/parity/workflow/definitions/trigger-surface-2026-12-06/` |

### Proposed edits to rows other regions own — indented so the checker does not count them

Two live rows carry text my measurements contradict, and their ids belong to other emitters, so I supply the
replacement line rather than a duplicate row. Both blocks are **indented four spaces on purpose**: the checker
only counts a line that literally `startswith("|")` (`check-ledger-grammar.py:141`, `:174`), so an indented
proposal stays out of `inside_rows` and out of `dups` while remaining copy-pasteable.

**CC-1** — the census row is live at `rust/UI_PARITY.md:9135` on `origin/main 87518394` with state `OPEN` and
anchor cell `` `rust/crates/server/src/workflow/actions/live.rs:1116` → `:368-410` (pin `:1741`) ``. Every
element of that anchor is stale on the current tree: there is no `MCP_TOOL_DISABLED_MESSAGE` and no
`run_mcp_tool` early-return, the function moved to `:379-449`, and the refusal is a different mechanism. The
replacement, same five cells:

    | CC-1 | CEILING | MCP_TOOL dispatch is not the gap. The port has an arm for it inside an exhaustive match with no wildcard, and the only condition that ever refuses it is the sparse feature-flag guard reading `IS_MCP_SERVERS_ENABLED` — a row that `twenty_ref.core.featureFlag` does not have (6 rows, measured SELECT-only, neither action flag present), so a live reference MCP_TOOL run needs an INSERT on the read-only host. That is the ceiling's cause, and it is a write-requirement, not a name that needs registering and not a type the port's resolver cannot produce. The disabled frame and the five-status execution taxonomy are already two-sided-equal by artifact, so the residue that IS code moved to its own ids: WF-20 error-text selection, WF-21 the missing bearer tier, WF-19 the unenforced permission map. | port `rust/crates/server/src/workflow/actions/live.rs:1122` (arm) inside the match at `:1107-1152`, guard `live.rs:364-379` hooked at `:1115`, flag map `workflow/actions/action_type.rs:118-122` (2 entries) against the bundle's `ref-source/wf-WorkflowActionFeatureFlags.cjs` (2 entries, EQUAL); reference guard `ref-source/wf-workflow-executor.workspace-service.js:287-292` called at `:425` | workflow lane for WF-19..21; the live-dispatch half is the same reference-write ceiling CC-34 and WF-16 already name, so close CC-1 to CEILING pointing at those instead of leaving it OPEN on a message the tree no longer contains |

**WF-5** — the census row is live at `rust/UI_PARITY.md:11457` with state `CEILING`, and the reason it states is
"closing it needs the trigger-handling source read, which is the ceiling". That read is now done on both sides,
so its own stated blocker is met. The replacement, same six cells:

    | WF-5 | CLOSED | the trigger-kind count is derivable, just not from introspection: the kinds live in a TypeScript string enum in the shipped bundle and in one jsonb array element, never in a Postgres enum or a GraphQL enum. Measured on the reference database: 57 distinct `core` enums, and exactly one carries "trigger" in its name — `routeTrigger_httpmethod_enum` (`GET POST PUT PATCH DELETE`) — which is referenced by 0 columns and has no `routeTrigger` table, so it is an orphan and cannot witness a kind set. `%trigger%` matches 0 tables and 9 columns outside `pg_catalog`. The set is `DATABASE_EVENT`, `MANUAL`, `CRON`, `WEBHOOK` byte-equal on both sides, no side-only member, which is four — the objective's number holds and CC-2's trigger claim is no longer source-only. | `ref-source/wf-workflow-trigger.type.js:12-15` (4 members, `registerEnumType` count 0) plus jsonb storage `core."workflowVersion".triggers` over 2 rows exercising `MANUAL` 1 and `DATABASE_EVENT` 1 with 0 rows carrying `CRON` or `WEBHOOK` | `rust/crates/server/src/workflow/trigger.rs:117-122` variants and `:125-133` accepted wire spellings, read at `workflow/repository.rs:113-116` | `rust/parity/workflow/definitions/trigger-kinds-2026-12-06.md` |

If these five rows are instead folded into the census emitter (`emit-workflow-rows.py` plus `wf-rows.json`) so
the whole tier is machine-written from one place, delete this table's rows from my file when you do — the ids
would then exist in two regions and read as `dups`.

### How this section was validated (measured, no build, no edit to `rust/UI_PARITY.md`)

`check-ledger-grammar.py` takes paths as arguments, so the fold was simulated rather than performed: main's
published ledger was written to a temp file, the `GENERATED workflow-rows` span was replaced with THIS file, and
the checker ran on both. Harness state during the run: `HARNESS=0 GATE=0` (the canonical leg had ended), and the
instrument touched no database.

    BEFORE  LEDGER_GRAMMAR|regions=18|nested=9|stray_end=0|dup_begin=0|inside_rows=359|bad_state=26|bad_cells=3|dups=9[...]  TOTAL|violations=29  rc=1
    AFTER   LEDGER_GRAMMAR|regions=18|nested=9|stray_end=0|dup_begin=0|inside_rows=363|bad_state=26|bad_cells=3|dups=9[...]  TOTAL|violations=29  rc=1

`inside_rows` moves by exactly 4, which is the four rows in the table; `bad_state`, `bad_cells` and `dups` do not
move, so nothing here adds a violation to the 29 already published (all 29 belong to the regions inventoried
below). The four rows parse at 6 cells with bare `OPEN`, and the two indented proposals are not counted. The
`rc=1` is main's pre-existing state, not this fold's — the checker was already failing on `origin/main 87518394`
before I touched a file.

**Re-measured after the commit that drops the retired driver**, against `origin/main 87518394` and with main's
copy of the checker (`rust/tools/check-ledger-grammar.py` is **not** in my tip — the branch is 197 behind, so the
call has to use the absolute path in the primary checkout): `MERGE_TREE_RC=0`, `CONFLICT_LINES=0`, `DIRTY=0`,
`RS_IN_COMMIT=0`. The merged tree keeps `LEDGER-ROWS-workflow-tier-2026-12-06.md`,
`ref-source/ref-run-workflow.job.js`, `ref-source/wf-mcp-tool-call.service.js` and
`definitions/mcp-execution-2026-12-06.md`, and leaves `flip-carrier-legs.py` deleted — which is the intent. The
same synthetic splice gives `inside_rows 359 → 363`, `bad_state=26`, `bad_cells=3`, `dups=9` unmoved, and
`counted_matches=4` for `WF-19..WF-22` against `0` on the unspliced ledger. One trap in the stamp itself: passing
two files to the checker reports `violations=58 files=2`, which is my invocation doubling the scan, not 29 new
violations — per file it is still 29.

### Where these rows actually land, measured in the tools (this corrects the brief's premise)

The synthetic splice above proves the four rows *would* count if they reached the ledger. It does not prove
anything carries them there, and reading the tools on `origin/main` says they currently do not:

- `rust/tools/batch/fold.sh:96-97` splices exactly two lane row files — `coverage-census-rows` from
  `.worktrees/coverage-census/rust/parity/coverage-census-2026-12-05/ledger-rows.md` and `front-ui-rows` from
  `.worktrees/front-ui/rust/parity/frontui/2026-12-05-ledger-rows.md`. There is **no `workflow-rows` entry**, and
  `git grep 'LEDGER-ROWS-workflow-tier' origin/main -- rust` returns nothing: no tool reads this file.
- The `workflow-rows` region is regenerated by the harness instead. `measure-batch-ledger.sh:89-90` sets
  `ROW_DIR=rust/parity/coverage-census-2026-12-05` and `ROW_LEDGER=$ROW_DIR/ledger-rows.md`; the family table at
  `:193-197` includes `WF:workflow:emit-workflow-rows.py`, which resolves to the file that exists at
  `rust/parity/coverage-census-2026-12-05/workflow/emit-workflow-rows.py`; and `:253` calls
  `write_region "$fam" "$slug"`. So every batch rewrites the `workflow-rows` span **inside the census lane's
  `ledger-rows.md`**, and fold.sh splices that whole file into `UI_PARITY.md` (the comment at `:111` says the
  file is taken as a unit).
- Consequence: hand-pasting these rows into the region survives exactly one batch — the next `write_region WF`
  replaces the span with emitter output. And since `emit-workflow-rows.py` numbers rows from `WF-1` upward in
  its own `row()` call order (ids seeded from 0), a hand-written `WF-19` becomes a
  `duplicate ledger id … (declared and emitted)` the moment that emitter gains a leg.
- The durable route is therefore **emitter legs, not a hand splice**: append four `row(...)` calls after the
  existing eighteen in `rust/parity/coverage-census-2026-12-05/workflow/emit-workflow-rows.py` — a path the
  coverage-census lane owns, not me — and `WF-19..WF-22` hold by insertion order. The claims, the state each leg
  must produce and the artifact it reads are exactly the four rows in the table: WF-19, WF-21 and WF-22 read the
  bundle captures in `rust/parity/workflow/ref-source/`, and WF-20 needs no capture at all (a source grep on
  each side).
- Until that lands these four are **proposed, not published**. The tier's published count stays the emitter's,
  and this file is the specification for it.

### Why the narrative ids below are not in that table

`LW-1..LW-5` and `TR-1` are lane-local labels. They are deliberately **not** restated here as id-bearing rows
because their content is already carried or deliberately uncounted: LW-1 is seven port-source-derived assertions
the reference cannot witness (0 `workflowRun` rows in all 63 schemas), LW-2 is a premise correction whose only
live row is CC-1 above, LW-4 is routed to another lane's file, LW-5 is a fixture-shape note, TR-1 is the trigger
measurement that belongs to `WF-5` (the block above), and **LW-6 — the unenforced permission map — is `WF-19`**.
Duplicating any of them would create a second `dups` entry per id across two regions.

### The ids the checker names are not mine — measured owner list

The coordinator's note said the grammar checker names `CC-11`, `CC-12`, `CC-13` as mine. Measured on
`origin/main 87518394`: **this region declares zero id-bearing rows at all** (the file used `## CC-1` as a
heading and `| field | value |` tables, and `field` does not match the id pattern), which is precisely the
problem the section above fixes. The named ids are filed by two other regions:

| row id | `coverage-census-rows` (bare token, 5 cells) | `front-ui-rows` (prose, 4 cells) | also in `ui-parity-diff` |
| --- | --- | --- | --- |
| `CC-4` | line 9138 `CLOSED` | line 12092 `port emits role=listbox / role=option` | line 8819 prose |
| `CC-5` | line 9139 `CLOSED` | line 12093 `port opens an in-page dialog, reference navigates` | line 8820 prose |
| `CC-6` | line 9140 `CEILING` | line 12094 `reference has no toolbar Add-New button` | line 8821 prose |
| `CC-7` | line 9141 `CLOSED` | line 12095 `port caret rgb(0,0,0) vs reference color(display-p3 …)` | line 8822 prose |
| `CC-8` | line 9142 `CLOSED` | line 12096 `/home renders with an empty document title` | line 8823 prose |
| `CC-9` | line 9143 `CLOSED` | line 12097 `/settings/communications falls through to Projects` | line 8824 prose |
| `CC-11` | line 9154 `OPEN` | line 12068 `port attaches cell-drag to 4 handles; reference lacks …` | — |
| `CC-12` | line 9155 `CLOSED` | line 12067 `port toast z-index 2147483647 vs reference 10002` | — |
| `CC-13` | line 9156 `OPEN-DOM` | line 12069 `port 121 focusable / 61 negative vs reference 35 / 5` | — |

**This table's first column is quoted, and that is not decoration.** The id pattern matches the cell's whole
stripped text, so a bare `| CC-4 |` here registers a fourth live row for an id that already has three copies and
a prose state cell — my own first draft of this section did exactly that, and the validator caught it as
`bad_state 26 -> 35`. Quoting the id keeps the row readable and keeps it out of the count. The same rule is why
the CC-1 and WF-5 proposals are indented rather than flush left.

The surviving row per id is the **census** one: it is the only copy with a bare state token, so it is the only
copy the tally counts. The checker's own reading of that file, run before I touched anything, is
`regions=18 nested=9 stray_end=0 dup_begin=0 inside_rows=359 bad_state=26 bad_cells=3 dups=9[CC-4 … CC-13]`
and `LEDGER_GRAMMAR_TOTAL|violations=29`, rc 1. Of the 26 prose state cells, 15 are these CC copies and
**11 more are singletons in the same region** (`FU-7`, `FU-8`, `FU-9`, `FU-10`, `FU-11`, `FU-12`, `FU-18`,
`FU-19`, `FU-20`, `FU-26`, `FU-28` — all `OPEN (…)` / `CLOSED (…)` prose), and the 3 width violations are
`FU-11`/`FU-12` at 8 cells against that table's 7.

So `front-ui-rows` is where the fix belongs, in that lane's **source** file and never in the spliced
`GENERATED front-ui-rows` span (the next splice overwrites it): bare the state token, move the number into the
description cell, and point the nine CC ids at the census rows above. I am not editing their file.

## LW-1 — run-status transition map: PORT-SOURCE-DERIVED, 7 of 9 legs unwitnessable

Anchors re-verified on the pushed tip `a43a35b2` (`rust/crates/server/src/workflow/runner/machine.rs`),
not carried over from an older read:

| transition | writer | guard | reference witness? |
| --- | --- | --- | --- |
| ENQUEUED → RUNNING | `machine.rs:332 start()` → `:354` | rejects any status that is not ENQUEUED or NOT_STARTED (`:333`) | none |
| NOT_STARTED → RUNNING | same `start()`, same `:354` write | same `:333` guard | none |
| RUNNING → STOPPING | `mark_stopping()` `:622` → `:633` | requires RUNNING (`:623`) | none |
| STOPPING → STOPPED | `compute_run_status()` `:595` → `end_run` at `:601` | requires STOPPING (`:599`) | none |
| RUNNING → FAILED | `:595` → `end_run(RUN_STATUS_FAILED, WORKFLOW_RUN_FAILED_ERROR)` at `:608` | a failed step with no safe-fail | none |
| RUNNING → COMPLETED | `:595` → `end_run(RUN_STATUS_COMPLETED, None)` at `:617` | every terminal step reached | none |
| any → any (forced) | `end_run()` `:638` | **unguarded** — the only writer that does not check the current status | none |
| enum labels | `status.rs:6-22` | 7 labels | **two-sided: 7 == 7, same order** |
| `enqueuedAt` / `startedAt` / `endedAt` | `repository.rs:248` (enqueue), `:782` (progress, COALESCE), `:324` (fail) | — | **two-sided: same three timestamp columns** |

`claim_staled_workflow_runs` (`repository.rs:433`) is the one place `enqueuedAt` moves *after* the run
exists, which is why a recovery test cannot treat that column as immutable.

**Why the seven rows must not be read as parity.** The reference has run *tables* but no run *history*:
63 `workflowRun` tables in `twenty_ref`, 0 rows in every one of them (measured SELECT-only). Nothing in
the reference's data can witness a transition, so each of those seven is an assertion about my code. If
the reference later refuses a transition the port allows, none of these rows would have caught it.

**What would close them.** Either a reference run that actually executed (a write to the read-only host,
declined) or a decision to treat the port's machine as canonical and demote the row to a design note.

## LW-2 — INVALID_STEP_TYPE: the reference emits no extensions code (premise correction)

The published CC-1/CC-2 framing said the reference surfaces `extensions.code = INVALID_STEP_TYPE` on the
run path. Measured false, and the correction is the row. Both channels, from the shipped bundle
(`rust/parity/workflow/ref-source/`):

- **Enabled guard** — throw at `wf-workflow-executor.workspace-service.js:290` with code
  `INVALID_STEP_TYPE`, *called from inside* the step try opened at `:424`; the catch at `:450` keeps only
  `error.message` and the boolean `isUserError` (`:451`, `:466-469`); `processStepExecutionResult` persists
  `{status: FAILED, error}` (`:366-370`). The code survives only as
  `isUserFacingWorkflowExecutorError`'s membership test over exactly four codes
  (`wf-is-user-facing-workflow-executor-error.util.js:16-19`, matched at `:34`).
- **Unknown type** — `workflowActionFactory.get(step.type)` at `:414` is *before* that try, the factory
  throws at `wf-workflow-action.factory.js:96`, so the step catch is skipped and
  `ref-run-workflow.job.js:70` fails the **run**: `endWorkflowRun({status: FAILED, error: error.message,
  isSystemError: true})` at `:74-79`, rethrow at `:81`.

Port side: `ActionOutput` (`workflow/runner/machine.rs:60-72`) has no `code` field at all, so no code ever
exists in memory; `user_failure` (`:82`) and `system_failure` (`:90`) hard-code the boolean instead of
deriving it.

**Correction as of the carrier (`b9509f7e` onward):** that last sentence is now stale on this branch.
`ActionOutput` gained `pub code: Option<WorkflowStepExecutorErrorCode>` at `machine.rs:64` and a
`refused(error, code)` constructor at `:99`, and the MCP/send-chat refusals assert it
(`actions/live.rs`, pins added 2026-12-06). This does **not** change the verdict above — the code is
carried into the step output for the port's own dispatch classification and is still not serialised onto
the run frame, which is what the reference does not emit either. Read LW-2 as "no extensions code reaches
the run channel on either side", not "the port has no code field".

**Ledger claim to publish:** the parity contract for a refused step is a `{status, error}` frame whose
user/system split comes from the code list — *not* an extensions code. Any port change that adds a
persisted `code` key to the run frame would introduce a divergence rather than remove one.

## LW-3 — unknown-type placement and message: TWO-SIDED DIVERGENCE, still open

| aspect | reference | port (`57e1ac00` / `a43a35b2`) |
| --- | --- | --- |
| failure scope | run-level FAILED, `isSystemError: true` (`ref-run-workflow.job.js:74-79`) | step-level FAILED, run continues (`actions/live.rs:1107`) |
| step status | never written — the throw precedes the RUNNING write (`workspace-service.js:414` vs `:415-423`) | RUNNING is written and persisted before the refusal (`runner/execute.rs:331` → `:332` write → `:334` `run_step`) |
| message | ``Workflow step executor not found for step type '<type>'`` (`wf-workflow-action.factory.js:96`) | `"Step has no action type"` — port-invented, 1 site in `live.rs` + **9 in `actions/exec.rs`** |

Message wording is fixed on the lane's working tree. The placement divergence is **not** fixed: closing it
means reordering dispatch so an unknown type fails the run and skips the RUNNING write, which changes
run-level outcomes and every downstream retry classification. That needs a decision, not a quiet patch.

## LW-4 — routed, owned elsewhere

- `McpServerTool` object type (4 fields: `name, description, inputSchema, annotations`) and
  `McpServer.tools → [McpServerTool!]!`: absent on the port (`__type` = null), present on the reference.
  Registration lives in `metadata/api/selection.rs` → **meta-converge**.
- `core.skill` ref 16 vs port 2, `core.agent` ref 0 vs port 10: metadata surface, not `workflow/**` →
  **coordinator files these**.

## LW-5 — `core.skill` / `core.agent` / `core.mcpServer`: the DB shape is EQUAL, the rows are not product output

Re-measured by me 2026-12-05T18:5xZ, SELECT-only on both databases, because the row as briefed
("skill ref 16 vs port 2", "agent ref 0 vs port 10") reads like a schema divergence and is not one.

| table | columns ref / port | column-name diff | ref rows | port rows | port distinct workspaces |
| --- | --- | --- | --- | --- | --- |
| `core.skill` | 14 / 14 | **none** | 16 | 2 | 2 |
| `core.agent` | 23 / 23 | **none** | **0** | 10 | 8 |
| `core.mcpServer` | 14 / 14 | **none** | **0** | 70 | **70** |

The origin of each side's rows is measurable, and it disqualifies a naive row-count claim:

- The reference's 16 `skill` rows all live in **one** workspace
  (`00162a10-daa0-485a-953d-9b4fdc26883c`, the same one that owns the 2 authored `workflowVersion` rows)
  and all carry `createdAt` on **2026-11-26** — one authored/demonstration batch, not product emission.
- The port's 70 `mcpServer` rows sit in **70 distinct** `workspaceId` values — exactly one per workspace,
  which is the signature of workspace provisioning in the test path, not of a user creating servers. It is
  the same residue family as `core.workflowVersion`'s 220 rows / 201 workspaces
  (`definitions/seed-payload-2026-12-06.md`, a path `c8402077` later deleted from `main` — recover with
  `git show 55aa9a95:rust/parity/workflow/definitions/seed-payload-2026-12-06.md`).
- The reference has **0** `agent` and **0** `mcpServer` rows, so there is nothing on that side to compare a
  port row against. A "port has 10 agents the reference lacks" row asserts a fixture difference.

**What the row should say instead:** parity for these three tables is at the **shape** level (14/23/14
columns, identical names, both sides), and the only real surface gap is the GraphQL object type —
`McpServerTool` and the skill/agent object registration — which lives in `metadata/api/selection.rs`
(**meta-converge owns it**, LW-4). Closing a skill/agent row needs a *seeded, comparable* fixture on both
sides (same workspace, same count) or it will keep flipping every batch as the harness writes more rows.

## LW-6 — the permission map exists and is never consulted during a run

`WorkflowActionType::permission_flag` (`workflow/actions/action_type.rs:126-131`) returns exactly the reference's
three entries, and the reference enforces its equivalent inside the step run. Repo-wide, the port's only readers
of that method are three assertions in `workflow/actions/tests.rs` (`:249,255,261`) — `git grep` shows no call
from `run_step` or anywhere else in the execution path. The counted row is **WF-19** in the table at the top of
this file; this section is the prose so the anchor survives a renumber.

## TR-1 — trigger kinds: 4 == 4, equal sets, not introspection-scoreable

| field | value |
| --- | --- |
| reference anchor | `/app/packages/twenty-server/dist/modules/workflow/workflow-trigger/types/workflow-trigger.type.js` (TS string enum, 4 members) + the switch arms at `.../workflow-builder/workflow-schema/workflow-schema.workspace-service.js:45,52,63,128` |
| port anchor | `rust/crates/server/src/workflow/trigger.rs:117-122` (variants) and `:125-133` (the wire spellings `parse` accepts); read at `workflow/repository.rs:113-116` |
| measured set, both sides | `DATABASE_EVENT`, `MANUAL`, `CRON`, `WEBHOOK` — byte-equal strings, no side-only member |
| storage class | jsonb `"type"` inside `core.workflowVersion."triggers"` array elements — **no `workflowTrigger` table, no pg_enum** (0 rows from `information_schema.tables where table_name ilike '%trigger%'` outside `pg_catalog`) |
| evidence class | two-sided by artifact (reference bundle file + port source file); **not** two-sided by API surface |
| instrument note | `WorkflowTriggerType` is not a GraphQL enum on either side (`registerEnumType` absent in the ref file; the port references the type only inside `workflow/`), so an api-surface diff cannot open or close this row. Do not score it from `__schema`. The counted home for this measurement is the census's own **`WF-5`**, which this file proposes to move `CEILING → CLOSED` (see the indented block above); `WF-4` already records the null `__type` probe on both planes. |
| data caveat | the reference holds 2 `workflowVersion` rows exercising only `MANUAL` and `DATABASE_EVENT`; a SELECT-based count reads 2, the bundle reads 4. The 4 is the contract; the 2 is fixture sparsity. |

Artifact: `rust/parity/workflow/definitions/trigger-kinds-2026-12-06.md` (verbatim enum text, the SQL
probes and their readings, the jsonb sample).

## CC-1 — MCP_TOOL dispatch: CLOSED for the frame and the status taxonomy, one narrow live ceiling

The published row framed CC-1 as "port returns its own `MCP_TOOL_DISABLED_MESSAGE` through the `run_mcp_tool`
early-return; the reference falls through the action factory to an `INVALID_STEP_TYPE` throw". All three
elements of that text are stale, and the execution tier the row called a ceiling turned out to be in the
shipped reference bundle — so it is measurable by artifact, no reference write needed. Full table in
`definitions/mcp-execution-2026-12-06.md`; the row itself:

| field | value |
| --- | --- |
| disabled-flag frame | reference `assertActionTypeEnabled` → `WorkflowActionType 'MCP_TOOL' is not enabled`, code `INVALID_STEP_TYPE`, ahead of every permission/usage check (`ref-source/wf-workflow-executor.workspace-service.js:287-292`, called at `:425` — NOT the action factory, which throws only the unknown-type error); port `refuse_disabled_action` (`actions/live.rs:364-379`, hooked at `:1115`) emits the same template |
| status taxonomy | reference five statuses (`ref-source/wf-mcp-tool-call.service.js:39-87`) ↔ port `exec.rs:3066-3072` — `server_not_found`, `server_inactive`, `tool_not_found`, `invalid_arguments`, plus the reported-error fallback and the `Step is not an MCP tool action` guard (`mcp_client.rs:59` == bundle `mcp-tool.workflow-action.js:34-36`). Messages match; the port pins each one live (`live.rs:1886/1922/1958/1994`) |
| result mapping | reference `fromCallToolResultToToolOutput` (`ref-source/wf-from-call-tool-result-to-tool-output.util.js:42-61`) ↔ port `from_call_tool_result` (`mcp_client.rs:194-224`): newline join, `structuredContent` preferred over `{content}` (`:57` vs `:221`), binary payloads stripped (`:43` vs `:229`), fallback const `exec.rs:3072`; call timeout `60_000` both sides (bundle `mcp-server-client.service.js:35,54` vs `mcp_client.rs:21`) |
| null-argument rule | reference `removeNullToolArguments({value, schema})` (`mcp-tool-call.service.js:64-67`) ↔ port `remove_null_tool_arguments(value, Option<&Value>)` (`mcp_client.rs:145`), incl. the "required schema still keeps null" leg — same rule, positional vs object argument |
| two real divergences (open, in-lane) | (a) error-text selection: the port takes a top-level `text` from any RAW content item (`mcp_client.rs:200-210`), the reference filters `type === 'text'` over the transformed items (`from-call-tool-result-to-tool-output.util.js:43-47`) - they agree for `text` and for `resource` (whose text is nested under `item.resource`), and differ only for a non-`text` item carrying a top-level `text`; (b) the port has no connected-account/bearer tier — `Connect an account for the "<label>" MCP server before using its tools.` (bundle `mcp-server-tool-call.service.js:66-73`) has **0** matches in `rust/crates/server/src`, `grep -c connected_account` on `mcp_client.rs` is **0**, and the request builder sends only `accept` (`:377`) + `mcp-session-id` (`:382`) where the bundle sends `Authorization: Bearer` (`mcp-server-client.service.js:120-122`) with a 401 refresh retry (`:38,84-105`) |
| CEILING | reference-side **live** dispatch. Needs three writes to the read-only host: a `core.featureFlag` row for `IS_MCP_SERVERS_ENABLED` (measured: the table has **6** rows and carries neither action flag — `IS_MCP_SERVERS_ENABLED` and `IS_AI_CHAT_INBOX_ENABLED` are both absent; columns are `key text`, `value boolean`, `workspaceId uuid`, there is no `status` column), an `mcpServer` row pointing at a controllable endpoint, and a `connectedAccount` for the auth tier. No read-only path exists — the bundle has a step-test service but no `testStep` route in dist, and `rust/parity/workflow/no-dryrun-proof.json` (995 ref roots) shows nothing that renders a step |
| evidence class | two-sided by artifact for the frame, taxonomy and result mapping; port-side verified against a local stub MCP server (`mcp_client.rs:428,552-600`), which is why no reference write was needed |
| what closes the residue | divergence (a) is a small in-lane code fix plus a stub-server leg. Divergence (b) is a design decision (does the port resolve MCP auth at all?) and should be filed as its own row, not folded into CC-1 |
| not a divergence | the bundle's `message: MCP tool ${toolName} failed / executed` (`from-call-tool-result-to-tool-output.util.js:50,56`) is discarded by its caller (`mcp-tool.workflow-action.js:63-74` returns only `error` or `result`), so its absence in the port is unobservable on the run channel — do not file it |

## Evidence pointers

- `rust/parity/workflow/STATUS-2026-12-05.md` — full narrative, the retracted paragraph, the leg rcs.
- `rust/parity/workflow/definitions/mcp-execution-2026-12-06.md` — the CC-1 evidence: the six-row two-sided
  comparison, the three divergences with their anchors, the ceiling statement, and a copy-pasteable
  `docker exec twenty-ref sed …` reproduction block that needs no build.
- `rust/parity/workflow/definitions/trigger-kinds-2026-12-06.md` — TR-1 evidence, now with the **DB census**
  (57 core enums, 1 trigger-named and it is `routeTrigger_httpmethod_enum` with 0 referencing columns, 0
  `%trigger%` tables, 9 `%trigger%` columns, 2 `workflowVersion` rows exercising 2 of the 4 kinds), the
  seven-command reproduction, and the corrected connection: the reference database is `twenty_ref` **inside
  `infra-db-1`**, not a socket in the `twenty-ref` app container.
- `rust/parity/workflow/HARNESS-STAMP-PROPOSAL-2026-12-06.md` — coordinator-owned file, so the instrument
  follow-up is a patch shape plus a proof plan here rather than an edit in `rust/tools/`.
- `rust/parity/workflow/ref-source/` — seven new MCP-tier and trigger bundle captures: `wf-mcp-tool.workflow-action.js`,
  `wf-mcp-tool-call.service.js`, `wf-mcp-tool-step-test.service.js`, `wf-mcp-server-tool-call.service.js`,
  `wf-mcp-server-client.service.js`, `wf-from-call-tool-result-to-tool-output.util.js`, and
  `wf-workflow-trigger.type.js` (the trigger-kind contract itself) — all `docker exec
  twenty-ref cat`, read-only, no reference write.
- `rust/parity/workflow/ref-source/ref-run-workflow.job.js` — the run-level catch, 14,611 B, md5
  `2173533ea7abc84d5fa5029b4141eabb`. It is the same artifact as `wf-run-workflow.job.js`, which
  `c8402077` deleted from `main`; it was re-captured at the name the fold keeps and verified against the
  **live container**: `docker exec twenty-ref md5sum
  /app/packages/twenty-server/dist/modules/workflow/workflow-runner/jobs/run-workflow.job.js` returns that
  same hash, so the `:70` / `:74-79` / `:81` anchors name content the reference is running now.
- **Retired from `main` by `c8402077`, so they are NOT in the tree after the fold** — `run-carrier-legs.sh`
  (the runner that stamped the carrier legs) and `flip-carrier-legs.py` (the five flips, **never executed**).
  Both stay recoverable with `git show 55aa9a95:rust/parity/workflow/<path>`. Their removal does not change any
  verdict here: the legs they stamped are recorded as output in `CARRIER-PINS-2026-12-06.md` and in this file,
  and the flips never ran either way, so the carrier pins stay green-but-unproven and must not be folded as
  verified.

---

## What `origin/main` did to this lane's own files while I measured (2026-12-06, fold mechanics)

`git merge-tree --write-tree origin/main 55aa9a95` came back **rc 1** with one
`CONFLICT (modify/delete): rust/parity/workflow/flip-carrier-legs.py deleted in origin/main and modified in
55aa9a95`. Measured, not assumed:

- The deletion is in `c8402077 Revert "Fold workflow-tier into main for batch BM7"`, which removed exactly
  five paths from `main` — `LEDGER-ROWS-workflow-tier-2026-12-06.md` (later re-landed), `STATUS-2026-12-05.md`
  (modified), `definitions/seed-payload-2026-12-06.md`, `flip-carrier-legs.py`,
  `ref-source/wf-run-workflow.job.js`, `run-carrier-legs.sh`.
- So the fold would have silently dropped **three of my cited anchors** along with the conflict: the
  `wf-run-workflow.job.js` capture that LW-2/LW-3 and the indented CC-36 proposal hang on, plus
  `run-carrier-legs.sh` and `seed-payload-2026-12-06.md`.
- Resolution taken on this branch, and why:
  - `ref-source/ref-run-workflow.job.js` is re-captured (verified against the live container, md5 above) so the
    reference-side anchors of LW-2/LW-3 survive the fold; the old path is left deleted rather than resurrected
    at a name `main` retired.
  - `flip-carrier-legs.py` is **dropped from this branch** (`git rm`), which turns the modify/delete into a
    clean delete-delete and makes `merge-tree` rc 0. Its two fixes — `anchors | full | <flip-name>` mode
    validation, and `pre.unlink(missing_ok=True)` on every exit path — live in commit `b9509f7e` and are
    recoverable with `git show 55aa9a95:rust/parity/workflow/flip-carrier-legs.py`. Dropping a driver that
    never executed costs no evidence; re-adding it under a name `main` never deleted would have put an
    un-executed flip harness back into the tree for no measured gain.
  - This **supersedes** the "keep the lane's version" recommendation in the `f6a1bbe6` fold note of
    `STATUS-2026-12-05.md`, which was written before it was measured that the deletion came from a revert of
    this lane's own fold.
- Re-measured after those changes: the merge-tree rc and the ledger checker stamps are in the next section.

## Stamps for this round, and what the five remaining open WF rows still need

Measured on `feature/workflow-tier` head `c07e542d` (pushed, `git ls-remote origin feature/workflow-tier`
agrees), against `origin/main` read at the same moment:

- `git merge-tree --write-tree origin/main HEAD` wrote tree `820f0e33cec58f21ee6c4d29478755670bce0b41` and
  printed no `CONFLICT` section — foldable as-is, nothing in these commits touches a path another lane owns.
- `python3 <main-repo>/rust/tools/check-ledger-grammar.py rust/parity/workflow/LEDGER-ROWS-workflow-tier-2026-12-06.md <main's rust/UI_PARITY.md>`
  reads `rows=10 bad_state=0 bad_cells=0` for this file and `dups=0[]`. The published ledger itself reads
  `inside_rows=355 bad_state=6 dups=6[CC-4 CC-5 CC-6 CC-7 CC-8 CC-9]` — the CC-4..9 duplicate pair is the
  census/front-ui collision the coordinator already named, not a row from this file.
- WF-17 verdict, from the artifact and not from prose: `COMPARED=463 AGREE=425 DIVERGENT=38 CHECKS=796
  UNSCORED=0`, `byGroup` zero for all eight template/format groups and for the `TEXT`/`ARRAY`/`BOOLEAN`
  sweeps, `mechanisms` = 26 `nothing-resolves-to-null` + 8 `operand-accepted-by-port-only` + 2
  `undefined-in-answer` + 2 `operand-supported-by-reference-only`.
- The two cargo pins in `workflow/filter.rs` are `rustfmt --edition 2021 --check` clean (`FMT_RC=0`,
  `+150/−0`, so no cited anchor in that file shifted) and their assertions were replayed offline against the
  tracked artifacts: 376 checks with zero differing answers, and a tampered artifact bites on each of
  `replaced`, `malformed`, `formatted` — that replay is what caught the first version of the helper treating
  a bare scalar answer as absent, which had made the `replaced` leg blind. **Their `cargo test` run is
  unproven**: `HARNESS=2 GATE=2` at commit time, so no build leg was started in this window. The first gate
  that compiles `workflow::filter` is the measurement of the pins, and a red there is a verdict on them.

Blocked until a build window (a harness leg is live now, so nothing here can be compiled or served):

- **WF-6** (port 110 enums / 0 labels vs reference 112 / 112) — needs a port server booted against
  `nudge_ui_parity` on this lane's assigned port and a `__schema.type` walk **with the `enumValues` depth
  the reference artifact used**. The gap the row names is resolver depth on the aggregate path, so a
  presence-only re-count would answer nothing: capture `{ name enumValues { name description } }` per type
  name, then diff the label sets, and re-run the reference half under a freshly minted token
  (`mint-reference-token.py /tmp/nudge-ref-creds.json /tmp/ref-token-workflow.json`) because the shared one
  is ~30 minutes old and a dead token writes a well-formed empty artifact over the intact reference half.
- **WF-8** (605/603 vs 620/618 type-name totals) — same boot; the row is a denominator dispute, so the
  answer is which plane's aggregate the census counted. Record both totals per side from the SAME query and
  label the residue `CEILING` if the port's aggregate cannot reach the reference's `__Schema.types` length.
- **WF-10** (`WorkflowStepStatus` answers a null `__type` on both sides) — this one is nearly closed: equal
  nulls mean neither plane exposes it as a named type, so the divergence is a naming/plane question. Needs
  the step-status carrier read from the run artifact already in `rust/parity/workflow/run-status`-shaped
  captures plus one introspection probe per side; the port half is `workflow/run.rs` status mapping.
- **WF-13** (7 == 7 skill roots, artifacts carry no side/plane field) — the measurement already agrees; what
  is missing is a `side` field on the census artifacts, which lives in `emit-workflow-rows.py` (census lane's
  file, not this lane's). The fix is that emitter stamping `side`/`plane` on each probe it scores, not a new
  capture; hand it to the census lane rather than editing another region's instrument.
- **WF-15** (settings probes negative, unattributed) — needs the negative answers attributed: is the probe
  negative because the route is absent, because the token was dead, or because the workspace lacks the
  section? Only the second is answerable from the artifact (compare `elCount`/row counts against a probe
  taken with a freshly minted token); the first and third need a reference read on `/settings/*`, which the
  front-ui lane already measured for `/settings/workflows` and `/settings/ai-templates` (CC-14/CC-15), so the
  attribution may already exist in their file and only needs pointing at.


## Stamps for the filter round — `c2e76c02`, taken 2026-12-06T12:58Z

All readings below are from this round, and the instrument output is quoted rather than described.

- **Product change**: one file, `rust/crates/server/src/workflow/filter.rs`, `+486/−166` (1424 → 1744 lines) inside a 15-path
  commit totalling `+1707/−1061`; the rest is captures, the two lane scripts, and this rows file. `rustfmt --edition 2021 --check`
  reads `rc=0, 0 lines` on the committed file; the same call on the unformatted working copy read `rc=1,
  124 lines`, and the pre-change file read `rc=0, 0 lines` — so the format leg of the next gate is locked.
  Committed file is 1744 lines, md5 `7e15ea23fc7dbcc666616f6d56432c48`.
- **Pins, standalone leg** (`python3 rust/parity/workflow/run-filter-pins.py`, a generated bin crate that
  borrows rlibs read-only from `/tmp/nudge-target-workflow-tier/debug/deps`): `test result: ok. 13 passed;
  0 failed`, and `PINS_SKIPPED=2` naming
  `the_port_accepts_the_step_definitions_the_reference_ships` and
  `the_reference_shipped_templates_resolve_through_the_run_context_seam`. Neither of those two calls a helper
  this round changed (they read action-type names and step ids), so the crate-wide compile risk is limited to
  call sites of `evaluate_step_filters`, whose public signature is unchanged. **The `cargo test -p
  nudge-server` leg is UNPROVEN and was deliberately not run** — see the environment block; a red or green
  from this window would not be a measurement.
- **Two-sided oracle, re-run after the format pass**: `VERDICT=MEASURED-DIVERGENT COMPARED=463 AGREE=460
  DIVERGENT=3 CHECKS=796 UNSCORED=0`, `measuredAt=2026-12-06T12:56:04+00:00`. Group readings: every
  `template:*` group, `format`, `operand`, `decision`, and the `TEXT`/`NUMBER`/`ARRAY`/`BOOLEAN`/`RAW_JSON`
  sweeps are `divergent=0`; only `sweep:DATE_TIME cases=60 divergent=3`. Mechanisms now number 2 (was 5):
  `nothing-resolves-to-null` = 1 case (`S-DATE_TIME-IS_RELATIVE-undefined`), `operand-supported-by-reference-only`
  = 2 cases (`S-DATE_TIME-IS_RELATIVE-defined-match`, `-defined-miss`). Port provenance stamps `gitHead`
  `8347af83` with the five source md5s; `template.rs` `dca8425b61e4cce1925ca7f9b160745b` and `resolve.rs`
  `4d7d3099a9e3546b5f662b3cd26057a9` are unchanged, so WF-23's closure does not depend on this round.
- **Ledger instrument**: `check-ledger-grammar.py` on this file and main's `rust/UI_PARITY.md` reads
  `rows=12 bad_state=0 bad_cells=0` and `inside_rows=360 bad_state=0 bad_cells=0 dups=0[]`, total
  `violations=0`. WF-25 lost a literal `||` from its description cell (it widened the row to 8 cells), every
  `filter.rs:` anchor was re-derived from the formatted file and verified to resolve to the function it names,
  and WF-23's stale head sha `847a8acc` became `8347af83`.
- **Foldability**: `git merge-tree --write-tree origin/main HEAD` → rc `0`, tree `a2b20fc2c2ef`, `CONFLICT`
  count `0` against `origin/main 61f96aca`. `git merge-base --is-ancestor origin/feature/workflow-tier HEAD`
  is true, so the push is a fast-forward from `14fc4506`.

## Environment block — read this before using any workflow-tier db leg from this window

At 12:58Z the shared containers are gone and the gate is still running:

- `lsof -nP -iTCP -sTCP:LISTEN` has **no** listener on `3001` (reference), `5432` (`infra-db-1`) or `6379`
  (`infra-redis-1`); it has exactly one on `3040`, held by `nudge-ser` pid `34082`. `nc -z` agrees on all
  three closed ports. `docker exec` returns `Error response from daemon: Docker Desktop is unable to start`.
- `pgrep -f 'test-workspac[e].sh'` returns `27409` and `34110` (alive 28–32 min) and
  `pgrep -f 'gate-batc[h].sh'` returns `969` and `27390` for batch **BM040**. A harness whose database port
  has no listener cannot produce a code verdict on its db legs, so BM040's remaining legs are an
  environment event: publish nothing from it, and re-run once `infra-db-1` and `infra-redis-1` answer.
- The live harness did **not** write `/tmp/nudge-harness-live` (`test -e` = absent). That marker guard exists
  on `origin/main` in `rust/tools/pg-shared.sh` (0 hits at this lane's tip, which is 4 commits behind), so the
  running leg was most likely started from a checkout older than the guard. Worth confirming, because the
  marker is now the thing that refuses a recreate — a `pgrep` pattern is not.
- `usable_kib=5276` MiB free, so this is not memory pressure; nothing in this round built through
  `rust/target` and nothing touched `nudge_workspace_test`.
- **Consequence for these rows**: WF-26 keeps its `OPEN` state on purpose. The matrix carries no parseable
  relative-date string, the `relativeDateFilter` `direction` × `unit` value set was never captured (the probe
  after 12:50:56Z failed with the daemon message above), and WF-19/20/21/22 need live servers on both planes.
  Those four stay `OPEN` with their blockers named; WF-23/24/25/27/29 are `CLOSED` on captures taken while the
  reference was reachable.
