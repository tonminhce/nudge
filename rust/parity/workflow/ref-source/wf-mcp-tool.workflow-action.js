"use strict";
Object.defineProperty(exports, "__esModule", {
    value: true
});
Object.defineProperty(exports, "McpToolWorkflowAction", {
    enumerable: true,
    get: function() {
        return McpToolWorkflowAction;
    }
});
const _common = require("@nestjs/common");
const _utils = require("twenty-shared/utils");
const _workflowstepexecutorexception = require("../../exceptions/workflow-step-executor.exception");
const _workflowexecutioncontextservice = require("../../services/workflow-execution-context.service");
const _findsteporthrowutil = require("../../utils/find-step-or-throw.util");
const _getuserfromauthcontextutil = require("../../utils/get-user-from-auth-context.util");
const _isworkflowmcptoolactionguard = require("./guards/is-workflow-mcp-tool-action.guard");
const _mcptoolcallservice = require("./services/mcp-tool-call.service");
function _ts_decorate(decorators, target, key, desc) {
    var c = arguments.length, r = c < 3 ? target : desc === null ? desc = Object.getOwnPropertyDescriptor(target, key) : desc, d;
    if (typeof Reflect === "object" && typeof Reflect.decorate === "function") r = Reflect.decorate(decorators, target, key, desc);
    else for(var i = decorators.length - 1; i >= 0; i--)if (d = decorators[i]) r = (c < 3 ? d(r) : c > 3 ? d(target, key, r) : d(target, key)) || r;
    return c > 3 && r && Object.defineProperty(target, key, r), r;
}
function _ts_metadata(k, v) {
    if (typeof Reflect === "object" && typeof Reflect.metadata === "function") return Reflect.metadata(k, v);
}
let McpToolWorkflowAction = class McpToolWorkflowAction {
    async execute({ currentStepId, steps, context, runInfo }) {
        const step = (0, _findsteporthrowutil.findStepOrThrow)({
            stepId: currentStepId,
            steps
        });
        if (!(0, _isworkflowmcptoolactionguard.isWorkflowMcpToolAction)(step)) {
            throw new _workflowstepexecutorexception.WorkflowStepExecutorException('Step is not an MCP tool action', _workflowstepexecutorexception.WorkflowStepExecutorExceptionCode.INVALID_STEP_TYPE);
        }
        const { mcpServerId, toolName, toolInput } = step.settings.input;
        const { workspaceId } = runInfo;
        const lookup = await this.mcpToolCallService.findServerTool({
            workspaceId,
            mcpServerId,
            toolName
        });
        if (lookup.status !== 'found') {
            throw new _workflowstepexecutorexception.WorkflowStepExecutorException(lookup.message, _workflowstepexecutorexception.WorkflowStepExecutorExceptionCode.INVALID_STEP_INPUT);
        }
        const { mcpServer, tool } = lookup;
        const { authContext, application } = await this.workflowExecutionContextService.getExecutionContext(runInfo);
        this.workflowExecutionContextService.assertRunApplicationCanTriggerStepTargetOrThrow({
            executionContext: {
                authContext,
                application
            },
            targetApplicationId: mcpServer.applicationId,
            targetLabel: `MCP server "${mcpServer.label}"`
        });
        const callResult = await this.mcpToolCallService.callTool({
            mcpServer,
            tool,
            toolArguments: (0, _utils.resolveInput)(toolInput, context),
            userWorkspaceId: (0, _getuserfromauthcontextutil.getUserFromAuthContext)(authContext).userWorkspaceId
        });
        switch(callResult.status){
            case 'invalid_arguments':
                throw new _workflowstepexecutorexception.WorkflowStepExecutorException(callResult.message, _workflowstepexecutorexception.WorkflowStepExecutorExceptionCode.INVALID_STEP_INPUT);
            case 'failed':
                return {
                    error: callResult.error
                };
            case 'succeeded':
                return {
                    result: callResult.result
                };
        }
    }
    constructor(mcpToolCallService, workflowExecutionContextService){
        this.mcpToolCallService = mcpToolCallService;
        this.workflowExecutionContextService = workflowExecutionContextService;
    }
};
McpToolWorkflowAction = _ts_decorate([
    (0, _common.Injectable)(),
    _ts_metadata("design:type", Function),
    _ts_metadata("design:paramtypes", [
        typeof _mcptoolcallservice.McpToolCallService === "undefined" ? Object : _mcptoolcallservice.McpToolCallService,
        typeof _workflowexecutioncontextservice.WorkflowExecutionContextService === "undefined" ? Object : _workflowexecutioncontextservice.WorkflowExecutionContextService
    ])
], McpToolWorkflowAction);

//# sourceMappingURL=mcp-tool.workflow-action.js.map