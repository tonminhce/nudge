"use strict";
Object.defineProperty(exports, "__esModule", {
    value: true
});
Object.defineProperty(exports, "McpToolStepTestService", {
    enumerable: true,
    get: function() {
        return McpToolStepTestService;
    }
});
const _common = require("@nestjs/common");
const _cancallerreachapplicationutil = require("../../../../../../engine/core-modules/application/utils/can-caller-reach-application.util");
const _ai = require("twenty-shared/ai");
const _workflowversionstepexception = require("../../../../common/exceptions/workflow-version-step.exception");
const _mcptoolcallservice = require("./mcp-tool-call.service");
function _ts_decorate(decorators, target, key, desc) {
    var c = arguments.length, r = c < 3 ? target : desc === null ? desc = Object.getOwnPropertyDescriptor(target, key) : desc, d;
    if (typeof Reflect === "object" && typeof Reflect.decorate === "function") r = Reflect.decorate(decorators, target, key, desc);
    else for(var i = decorators.length - 1; i >= 0; i--)if (d = decorators[i]) r = (c < 3 ? d(r) : c > 3 ? d(target, key, r) : d(target, key)) || r;
    return c > 3 && r && Object.defineProperty(target, key, r), r;
}
function _ts_metadata(k, v) {
    if (typeof Reflect === "object" && typeof Reflect.metadata === "function") return Reflect.metadata(k, v);
}
const LOOKUP_FAILURES = {
    server_not_found: {
        code: _workflowversionstepexception.WorkflowVersionStepExceptionCode.NOT_FOUND,
        userFriendlyMessage: /*i18n*/ {
            id: "RA2ec2",
            message: "This MCP server is not available to this workflow."
        }
    },
    server_inactive: {
        code: _workflowversionstepexception.WorkflowVersionStepExceptionCode.INVALID_REQUEST,
        userFriendlyMessage: /*i18n*/ {
            id: "zNa23j",
            message: "This MCP server is inactive. Activate it before testing its tools."
        }
    },
    tool_not_found: {
        code: _workflowversionstepexception.WorkflowVersionStepExceptionCode.NOT_FOUND,
        userFriendlyMessage: /*i18n*/ {
            id: "Sypv2k",
            message: "This tool is no longer offered by its MCP server."
        }
    }
};
let McpToolStepTestService = class McpToolStepTestService {
    async testTool({ mcpServerId, toolName, toolArguments, isDestructiveToolConfirmed = false, workspace: { id: workspaceId, workspaceCustomApplicationId }, workflowApplication, userWorkspaceId }) {
        const lookup = await this.mcpToolCallService.findServerTool({
            workspaceId,
            mcpServerId,
            toolName
        });
        if (lookup.status !== 'found') {
            const { code, userFriendlyMessage } = LOOKUP_FAILURES[lookup.status];
            throw new _workflowversionstepexception.WorkflowVersionStepException(lookup.message, code, {
                userFriendlyMessage
            });
        }
        if (!(0, _cancallerreachapplicationutil.canCallerReachApplication)({
            callingApplication: workflowApplication,
            applicationId: lookup.mcpServer.applicationId,
            operation: 'trigger',
            workspaceCustomApplicationId
        })) {
            throw new _workflowversionstepexception.WorkflowVersionStepException(`MCP server "${lookup.mcpServer.label}" belongs to another application than "${workflowApplication.name}", so this workflow cannot use it`, _workflowversionstepexception.WorkflowVersionStepExceptionCode.INVALID_REQUEST, {
                userFriendlyMessage: /*i18n*/ {
                    id: "KiQGlB",
                    message: "This MCP server belongs to another application, so this workflow cannot use it."
                }
            });
        }
        if ((0, _ai.isDestructiveMcpServerTool)(lookup.tool) && !isDestructiveToolConfirmed) {
            throw new _workflowversionstepexception.WorkflowVersionStepException(`Tool ${toolName} may change data and the test was not confirmed`, _workflowversionstepexception.WorkflowVersionStepExceptionCode.INVALID_REQUEST, {
                userFriendlyMessage: /*i18n*/ {
                    id: "3BMm2X",
                    message: "This tool may change data. Confirm the test before running it."
                }
            });
        }
        const callResult = await this.mcpToolCallService.callTool({
            mcpServer: lookup.mcpServer,
            tool: lookup.tool,
            toolArguments: toolArguments ?? {},
            userWorkspaceId
        });
        switch(callResult.status){
            case 'invalid_arguments':
                throw new _workflowversionstepexception.WorkflowVersionStepException(callResult.message, _workflowversionstepexception.WorkflowVersionStepExceptionCode.INVALID_REQUEST);
            case 'failed':
                return {
                    success: false,
                    error: callResult.error
                };
            case 'succeeded':
                return {
                    success: true,
                    result: callResult.result
                };
        }
    }
    constructor(mcpToolCallService){
        this.mcpToolCallService = mcpToolCallService;
    }
};
McpToolStepTestService = _ts_decorate([
    (0, _common.Injectable)(),
    _ts_metadata("design:type", Function),
    _ts_metadata("design:paramtypes", [
        typeof _mcptoolcallservice.McpToolCallService === "undefined" ? Object : _mcptoolcallservice.McpToolCallService
    ])
], McpToolStepTestService);

//# sourceMappingURL=mcp-tool-step-test.service.js.map