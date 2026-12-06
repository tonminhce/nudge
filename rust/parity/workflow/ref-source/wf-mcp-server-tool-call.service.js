"use strict";
Object.defineProperty(exports, "__esModule", {
    value: true
});
Object.defineProperty(exports, "McpServerToolCallService", {
    enumerable: true,
    get: function() {
        return McpServerToolCallService;
    }
});
const _common = require("@nestjs/common");
const _types = require("@modelcontextprotocol/sdk/types.js");
const _mcpserverexception = require("../mcp-server.exception");
const _mcpserverclientservice = require("./mcp-server-client.service");
const _mcpservertoolsyncservice = require("./mcp-server-tool-sync.service");
const _fromcalltoolresulttotooloutpututil = require("../utils/from-call-tool-result-to-tool-output.util");
const _ismcpunknowntoolerrorutil = require("../utils/is-mcp-unknown-tool-error.util");
const _ismcpunknowntoolmessageutil = require("../utils/is-mcp-unknown-tool-message.util");
function _ts_decorate(decorators, target, key, desc) {
    var c = arguments.length, r = c < 3 ? target : desc === null ? desc = Object.getOwnPropertyDescriptor(target, key) : desc, d;
    if (typeof Reflect === "object" && typeof Reflect.decorate === "function") r = Reflect.decorate(decorators, target, key, desc);
    else for(var i = decorators.length - 1; i >= 0; i--)if (d = decorators[i]) r = (c < 3 ? d(r) : c > 3 ? d(target, key, r) : d(target, key)) || r;
    return c > 3 && r && Object.defineProperty(target, key, r), r;
}
function _ts_metadata(k, v) {
    if (typeof Reflect === "object" && typeof Reflect.metadata === "function") return Reflect.metadata(k, v);
}
let McpServerToolCallService = class McpServerToolCallService {
    async callTool(toolCall) {
        const outcome = await this.callRemoteTool(toolCall);
        if (outcome.isToolUnknownToServer) {
            await this.mcpServerToolSyncService.syncTools({
                ...toolCall.mcpServer,
                userWorkspaceId: toolCall.userWorkspaceId
            });
        }
        return outcome;
    }
    async callRemoteTool({ mcpServer, toolName, toolDisplayName = toolName, toolArguments, userWorkspaceId }) {
        try {
            const output = (0, _fromcalltoolresulttotooloutpututil.fromCallToolResultToToolOutput)({
                toolName: toolDisplayName,
                result: await this.mcpServerClientService.callTool({
                    target: {
                        ...mcpServer,
                        userWorkspaceId
                    },
                    toolName,
                    toolArguments
                })
            });
            return {
                output,
                isToolUnknownToServer: !output.success && (0, _ismcpunknowntoolmessageutil.isMcpUnknownToolMessage)(output.error ?? '')
            };
        } catch (error) {
            if (error instanceof _types.McpError) {
                return {
                    output: {
                        success: false,
                        message: `MCP tool ${toolDisplayName} failed`,
                        error: error.message
                    },
                    isToolUnknownToServer: (0, _ismcpunknowntoolerrorutil.isMcpUnknownToolError)(error)
                };
            }
            if (error instanceof _mcpserverexception.McpServerException && error.code === _mcpserverexception.McpServerExceptionCode.MCP_SERVER_NOT_CONNECTED) {
                return {
                    output: {
                        success: false,
                        message: `MCP tool ${toolDisplayName} failed`,
                        error: `Connect an account for the ${mcpServer.label} MCP server before using its tools.`
                    },
                    isToolUnknownToServer: false
                };
            }
            throw error;
        }
    }
    constructor(mcpServerClientService, mcpServerToolSyncService){
        this.mcpServerClientService = mcpServerClientService;
        this.mcpServerToolSyncService = mcpServerToolSyncService;
    }
};
McpServerToolCallService = _ts_decorate([
    (0, _common.Injectable)(),
    _ts_metadata("design:type", Function),
    _ts_metadata("design:paramtypes", [
        typeof _mcpserverclientservice.McpServerClientService === "undefined" ? Object : _mcpserverclientservice.McpServerClientService,
        typeof _mcpservertoolsyncservice.McpServerToolSyncService === "undefined" ? Object : _mcpservertoolsyncservice.McpServerToolSyncService
    ])
], McpServerToolCallService);

//# sourceMappingURL=mcp-server-tool-call.service.js.map