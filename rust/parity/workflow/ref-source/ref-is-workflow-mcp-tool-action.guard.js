"use strict";
Object.defineProperty(exports, "__esModule", {
    value: true
});
Object.defineProperty(exports, "isWorkflowMcpToolAction", {
    enumerable: true,
    get: function() {
        return isWorkflowMcpToolAction;
    }
});
const _workflow = require("twenty-shared/workflow");
const isWorkflowMcpToolAction = (action)=>action.type === _workflow.WorkflowActionType.MCP_TOOL;

//# sourceMappingURL=is-workflow-mcp-tool-action.guard.js.map