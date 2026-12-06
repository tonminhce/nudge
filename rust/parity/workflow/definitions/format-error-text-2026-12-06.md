# WF-20 — the reference's error-text selector, captured from the shipped bundle

Captured 2026-12-06 at ~12:47Z from the running `twenty-ref` container
(`/app/packages/twenty-shared/dist/errors/index.js`), read-only, via
`docker exec -i twenty-ref node -e "…fs.readFileSync(p,'utf8')…"` with the file sliced on the
`static formatErrorText(` and `static extractTextContent(` markers. Print-only: the probe wrote nothing
to the container and nothing to the reference database.

Length stamps recorded at capture time: `REF_FORMAT_ERROR_TEXT_LEN=419`, `REF_EXTRACT_TEXT_LEN=47`,
`REF_ENHANCED_LEN=3086`, `REF_MCP_STEP_ERROR_LEN=574`.

## Verbatim bodies

```js
static formatErrorText(errorText, contentItems) {
    if (!errorText && Array.isArray(contentItems) && contentItems.length) {
        if (contentItems.length === 1) {
            return this.extractTextContent(contentItems[0]);
        }
        return contentItems.filter((item)=>item.type === 'text').map((item)=>item.text).join('\n');
    }
    return errorText;
}
```

```js
static extractTextContent(item) {
    return item?.text ?? '';
}
```

## What the shape says

The `type === 'text'` filter exists **only on the multi-item branch**. For a single-item array the
selector delegates to `extractTextContent`, which reads `.text` off whatever the item is and never
inspects `type`. So:

| content items | reference answer |
| --- | --- |
| one item `{type:'text', text:'x'}` | `'x'` |
| one item `{type:'resource', text:'x'}` | `'x'` — the type gate is bypassed |
| one item `{type:'resource'}` (no text) | `''` |
| two items, one `text` | only the `text` item's value, joined with `\n` |
| two items, neither `text` | `''` (filter yields `[]`, `[].join('\n')`) |
| an `errorText` that is truthy | that `errorText`, items never consulted |

## Which function is on the wire — unresolved, and that is what keeps WF-20 open

These two statics belong to the `twenty-shared` error class, not to the MCP result mapper. The mapper the
workflow step actually calls is tracked at
`rust/parity/workflow/ref-source/wf-from-call-tool-result-to-tool-output.util.js:42-53`, and it filters
**for every shape**, with no single-item bypass:

```js
const content = result.content.map(toContentItemWithoutBinaryPayload);
if (result.isError) {
    const errorText = content.flatMap((item)=>item.type === 'text' ? [item.text] : []).join('\n');
    return { success: false, message: `MCP tool ${toolName} failed`,
        error: (0, _guards.isNonEmptyString)(errorText) ? errorText : 'The MCP server reported an error' };
}
```

The port's counterpart is `rust/crates/server/src/workflow/actions/mcp_client.rs:200-210`: it joins
`item.get("text")` for **any** item regardless of `type`, then substitutes
`MCP_TOOL_REPORTED_ERROR_MESSAGE` (`workflow/actions/exec.rs:3072`) when the join is empty.

Measured against the mapper, therefore:

| content items | reference mapper | port | same? |
| --- | --- | --- | --- |
| one `{type:'text', text:'x'}` | `'x'` | `'x'` | yes |
| one `{type:'resource', text:'x'}` | `''` → fallback string | `'x'` | **no** |
| one `{type:'resource'}` | `''` → fallback string | `''` → fallback string | yes |
| two items, one `text` `'a'` and one `resource` carrying `'b'` | `'a'` | `'a\nb'` | **no** |
| `errorText` truthy | that string, items ignored | n/a (the port has no `errorText` input) | untested |
| empty join | `'The MCP server reported an error'` | `'The MCP server reported an error'` | yes — the fallback const is byte-equal |

If instead the live path reaches `formatErrorText`, the single-item rows **agree** (its bypass returns the
resource item's text, which is what the port does) and only the multi-item row diverges. Which of the two
callers the reference uses for a `MCP_TOOL` step is a bundle-wide caller scan, and that scan needs the
container. So WF-20 stays OPEN, but its scope is now narrowed to one question — the identity of the caller
— rather than an unbounded message-shape comparison.

## Artifact state, stated honestly

The machine-readable dump this lane tracks,
`rust/parity/workflow/ref-source/ref-shared-util-bodies.json`, carries the filter-side utility bodies
(`parseJson`, `isDefined`, `parseBooleanFromStringValue`, the guard family, `parseToInstantOrThrow`,
`isSamePlainDate`, `isMatchingSelectFilter`, `isMatchingMultiSelectFilter`,
`convertViewFilterOperandToCoreOperand`, `safeParseRelativeDateFilterJsonStringified`,
`resolveRelativeDateTimeFilter`) but **not** these two error-class bodies — they were printed to stdout
in an interactive probe and are recorded here verbatim instead. Re-capturing them as a JSON artifact
needs the container, which has been unreachable since `2026-12-06T12:50:56Z` (`Docker Desktop is unable
to start`). A behavioural two-sided leg for WF-20 additionally needs a live MCP server on both planes and
is blocked regardless of Docker.
