(async () => {
  // WF-20 reference half: execute the SHIPPED MCP result selector against the shared fixture list.
  // Run read-only inside the container (the matrix arrives on stdin):
  //   docker exec -i -w /app/packages/twenty-server twenty-ref node -e "$(cat <this file>)" \
  //     < rust/parity/workflow/mcp-error-shapes-2026-12-06.json
  // The selector lives in engine/metadata-modules - the workflow MCP_TOOL step reaches it through
  // mcp-tool.workflow-action -> mcp-tool/services/mcp-tool-call.service -> mcp-server-tool-call.service:41
  // - so this is the code a real step runs, not a lookalike.
  const fs = require("fs");
  const matrix = JSON.parse(fs.readFileSync(0, "utf8"));
  const util = require(
    "/app/packages/twenty-server/dist/engine/metadata-modules/mcp-server/utils/from-call-tool-result-to-tool-output.util.js",
  );

  const rows = [];
  for (const c of matrix.cases) {
    let out;
    try {
      // JSON round trip is the serialization the step output actually carries, so an undefined
      // element reads as null and an undefined property disappears - the same view serde_json gives.
      out = JSON.parse(JSON.stringify(
        util.fromCallToolResultToToolOutput({ toolName: "parity", result: c.result }),
      ));
    } catch (error) {
      out = { throw: `${error.constructor.name}: ${error.message}` };
    }
    rows.push({ id: c.id, out });
  }

  console.log(JSON.stringify({
    capturedAt: new Date().toISOString(),
    side: "reference",
    captureMethod: "node -e inside twenty-ref requiring dist/engine/metadata-modules/mcp-server/utils/from-call-tool-result-to-tool-output.util.js and calling fromCallToolResultToToolOutput once per fixture; read-only, the container was not written to",
    caseCount: rows.length,
    throwCount: rows.filter((r) => r.out.throw).length,
    rows,
  }, null, 2));
})();
