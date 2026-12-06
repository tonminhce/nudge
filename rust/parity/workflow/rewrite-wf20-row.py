#!/usr/bin/env python3
"""Rewrites the WF-20 row of the lane's ledger file with the measured two-sided table.

Kept as a script rather than a hand edit so the exact cell text is reviewable in one piece and the
row count is checked before the file is written back.
"""
import os
import sys

ROWS = "rust/parity/workflow/LEDGER-ROWS-workflow-tier-2026-12-06.md"
PREFIX = "| WF-20 | OPEN |"

DIVERGENCE = (
    "the port's MCP error text ignores the content item's type, and a 22-shape table now says exactly "
    "which classes differ. Measured two-sided: **13 agree, 9 divergent** - the reference half is the "
    "shipped selector executed inside the container, the port half is this module's own code sliced out "
    "of `mcp_client.rs` at run time and compiled, so neither half is a quote. The agreeing classes are a "
    "`text` item alone (both answer `boom`), two `text` items (both join with a newline), an empty "
    "content list, a `text` whose value is `\"\"` or null, and a `resource` item carrying nested text - "
    "that last one agrees by coincidence: the raw item has no top-level `text` for the port to read and "
    "the reference filters the stripped `resource` element out. The four the fix targets are a non-`text` "
    "item that also carries a top-level `text` (image, audio, resource, and a mixed list): the reference "
    "answers `The MCP server reported an error` where the port leaks the string. The other five are two "
    "different mechanisms and need a tier ruling rather than a filter: an item whose `type` is unrecognised "
    "or absent, and a result with no `content` key, make the reference **throw** (3 cases - "
    "`TypeError: Cannot read properties of undefined (reading 'type')` from the switch's missing `default` "
    "arm and `... (reading 'map')` for the absent key) where the port answers, and on the success path the "
    "same missing arm gives the reference `{\"content\":[null]}` and a dropped property "
    "(`{\"type\":\"text\"}`) against the port's `{\"content\":[]}` and `{\"type\":\"text\",\"text\":null}`. "
    "Direction: send the error join through the strip the success path already uses and then filter on the "
    "type - one call site, `mcp_client.rs:200-210` - which the instrument proves closes exactly those four "
    "leaked-text cases (flip run: **9 divergent to 5**); the residual 5 are the throw-versus-answer and "
    "undefined-versus-null decisions, since matching the reference there means a step failing with a "
    "TypeError instead of returning a value. CORRECTION to this row's earlier text: it cited a "
    "`formatErrorText` class with a single-item bypass (`contentItems.length === 1` returning "
    "`extractTextContent(items[0])`) said to be captured from "
    "`/app/packages/twenty-shared/dist/errors/index.js`; that path does not exist in the container and both "
    "`formatErrorText` and `static extractTextContent` read **0 hits across `/app`**, so the bypass was "
    "never measured reference behaviour - `definitions/format-error-text-2026-12-06.md` is marked "
    "unprovenanced and this row no longer depends on it. The open question this row left (\"which caller the "
    "MCP step reaches\") is now answered: `grep -rl fromCallToolResultToToolOutput /app/packages` returns "
    "four paths (the util, its source map, `mcp-server-tool-call.service.js` and that map), and the "
    "workflow step reaches that service from `mcp-tool/services/mcp-tool-call.service.js:15`, so the util "
    "IS the step's carrier and no `formatErrorText` sits between them."
)

REFERENCE = (
    "`ref-source/wf-from-call-tool-result-to-tool-output.util.js:43-47` (filter `item.type === 'text'` "
    "after the strip at `:13-41`, which has no `default` arm), live bytes md5 "
    "`cb44722516384dba8436531273c9f820` equal to the tracked copy, at "
    "`/app/packages/twenty-server/dist/engine/metadata-modules/mcp-server/utils/from-call-tool-result-to-tool-output.util.js`, "
    "called from `mcp-server-tool-call.service.js:41`; the workflow step reaches that file through "
    "`dist/modules/workflow/workflow-executor/workflow-actions/mcp-tool/services/mcp-tool-call.service.js:15`"
)

PORT = (
    "`rust/crates/server/src/workflow/actions/mcp_client.rs:200-210` (the unfiltered join, reading "
    "`item.get(\"text\")` off the RAW items) inside `from_call_tool_result` `:194-227`, refusal fallback "
    "`:212-216`, the success-path mirror `content_items_without_binary_payload` `:229-288` (`?` at `:237`, "
    "`_ => return None` at `:280`), const `workflow/actions/exec.rs:3072`"
)

CAPTURE = (
    "`rust/parity/workflow/mcp-error-shapes.{ref,port,verdict}-2026-12-06.json` over the shared matrix "
    "`rust/parity/workflow/mcp-error-shapes-2026-12-06.json`, instrument "
    "`rust/parity/workflow/run-mcp-error-shapes.py` (md5-proves the carrier, slices the port code, "
    "`--flip` witness `mcp-error-shapes.flipped-verdict-2026-12-06.json`), carrier note "
    "`rust/parity/workflow/definitions/mcp-execution-2026-12-06.md`"
)

for name, cell in (("divergence", DIVERGENCE), ("reference", REFERENCE),
                   ("port", PORT), ("capture", CAPTURE)):
    if "|" in cell:
        raise SystemExit("the %s cell carries a literal pipe" % name)

row = "| WF-20 | OPEN | %s | %s | %s | %s |\n" % (DIVERGENCE, REFERENCE, PORT, CAPTURE)

with open(ROWS, encoding="utf-8") as handle:
    lines = handle.readlines()
hits = [i for i, line in enumerate(lines) if line.startswith(PREFIX)]
if len(hits) != 1:
    raise SystemExit("expected exactly one WF-20 row, found %s" % hits)
lines[hits[0]] = row
with open(ROWS, "w", encoding="utf-8") as handle:
    handle.writelines(lines)

print("WF20_ROW_LINE=%d CELLS=%d" % (hits[0] + 1, row.count("|") - 1))
sys.exit(0)
