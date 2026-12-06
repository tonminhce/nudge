"use strict";
Object.defineProperty(exports, "__esModule", {
    value: true
});
Object.defineProperty(exports, "McpToolCallService", {
    enumerable: true,
    get: function() {
        return McpToolCallService;
    }
});
const _common = require("@nestjs/common");
const _utils = require("twenty-shared/utils");
const _workspacemanyorallflatentitymapscacheservice = require("../../../../../../engine/metadata-modules/flat-entity/services/workspace-many-or-all-flat-entity-maps-cache.service");
const _findflatentitybyidinflatentitymapsutil = require("../../../../../../engine/metadata-modules/flat-entity/utils/find-flat-entity-by-id-in-flat-entity-maps.util");
const _mcpservertoolcallservice = require("../../../../../../engine/metadata-modules/mcp-server/services/mcp-server-tool-call.service");
const _removenulltoolargumentsutil = require("../utils/remove-null-tool-arguments.util");
function _ts_decorate(decorators, target, key, desc) {
    var c = arguments.length, r = c < 3 ? target : desc === null ? desc = Object.getOwnPropertyDescriptor(target, key) : desc, d;
    if (typeof Reflect === "object" && typeof Reflect.decorate === "function") r = Reflect.decorate(decorators, target, key, desc);
    else for(var i = decorators.length - 1; i >= 0; i--)if (d = decorators[i]) r = (c < 3 ? d(r) : c > 3 ? d(target, key, r) : d(target, key)) || r;
    return c > 3 && r && Object.defineProperty(target, key, r), r;
}
function _ts_metadata(k, v) {
    if (typeof Reflect === "object" && typeof Reflect.metadata === "function") return Reflect.metadata(k, v);
}
let McpToolCallService = class McpToolCallService {
    async findServerTool({ workspaceId, mcpServerId, toolName }) {
        const { flatMcpServerMaps } = await this.flatEntityMapsCacheService.getOrRecomputeManyOrAllFlatEntityMaps({
            workspaceId,
            flatMapsKeys: [
                'flatMcpServerMaps'
            ]
        });
        const mcpServer = (0, _findflatentitybyidinflatentitymapsutil.findFlatEntityByIdInFlatEntityMaps)({
            flatEntityId: mcpServerId,
            flatEntityMaps: flatMcpServerMaps
        });
        if (!(0, _utils.isDefined)(mcpServer)) {
            return {
                status: 'server_not_found',
                message: `MCP server with id ${mcpServerId} not found`
            };
        }
        if (!mcpServer.isActive) {
            return {
                status: 'server_inactive',
                message: `MCP server ${mcpServer.label} is inactive`
            };
        }
        const tool = mcpServer.tools.find((candidate)=>candidate.name === toolName);
        if (!(0, _utils.isDefined)(tool)) {
            return {
                status: 'tool_not_found',
                message: `MCP server ${mcpServer.label} no longer offers the tool ${toolName}`
            };
        }
        return {
            status: 'found',
            mcpServer,
            tool
        };
    }
    async callTool({ mcpServer, tool, toolArguments, userWorkspaceId }) {
        const filledToolArguments = (0, _removenulltoolargumentsutil.removeNullToolArguments)({
            value: toolArguments,
            schema: tool.inputSchema
        });
        if (!(0, _utils.isPlainObject)(filledToolArguments)) {
            return {
                status: 'invalid_arguments',
                message: `Tool input of ${tool.name} must resolve to an object`
            };
        }
        const { output } = await this.mcpServerToolCallService.callTool({
            mcpServer,
            toolName: tool.name,
            toolArguments: filledToolArguments,
            userWorkspaceId
        });
        if (!output.success) {
            return {
                status: 'failed',
                error: output.error ?? output.message
            };
        }
        return {
            status: 'succeeded',
            result: output.result ?? {}
        };
    }
    constructor(mcpServerToolCallService, flatEntityMapsCacheService){
        this.mcpServerToolCallService = mcpServerToolCallService;
        this.flatEntityMapsCacheService = flatEntityMapsCacheService;
    }
};
McpToolCallService = _ts_decorate([
    (0, _common.Injectable)(),
    _ts_metadata("design:type", Function),
    _ts_metadata("design:paramtypes", [
        typeof _mcpservertoolcallservice.McpServerToolCallService === "undefined" ? Object : _mcpservertoolcallservice.McpServerToolCallService,
        typeof _workspacemanyorallflatentitymapscacheservice.WorkspaceManyOrAllFlatEntityMapsCacheService === "undefined" ? Object : _workspacemanyorallflatentitymapscacheservice.WorkspaceManyOrAllFlatEntityMapsCacheService
    ])
], McpToolCallService);

//# sourceMappingURL=mcp-tool-call.service.js.map