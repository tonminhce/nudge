"use strict";
Object.defineProperty(exports, "__esModule", {
    value: true
});
Object.defineProperty(exports, "McpServerClientService", {
    enumerable: true,
    get: function() {
        return McpServerClientService;
    }
});
const _common = require("@nestjs/common");
const _index = require("@modelcontextprotocol/sdk/client/index.js");
const _streamableHttp = require("@modelcontextprotocol/sdk/client/streamableHttp.js");
const _types = require("@modelcontextprotocol/sdk/types.js");
const _utils = require("twenty-shared/utils");
const _probeprotectedresourceutil = require("../../../core-modules/application/connection-provider/oauth-discovery/utils/probe-protected-resource.util");
const _securehttpclientservice = require("../../../core-modules/secure-http-client/secure-http-client.service");
const _mcpserverexception = require("../mcp-server.exception");
const _mcpserverconnectedaccountservice = require("./mcp-server-connected-account.service");
const _buildmcpserversigninrequiredexceptionutil = require("../utils/build-mcp-server-sign-in-required-exception.util");
function _ts_decorate(decorators, target, key, desc) {
    var c = arguments.length, r = c < 3 ? target : desc === null ? desc = Object.getOwnPropertyDescriptor(target, key) : desc, d;
    if (typeof Reflect === "object" && typeof Reflect.decorate === "function") r = Reflect.decorate(decorators, target, key, desc);
    else for(var i = decorators.length - 1; i >= 0; i--)if (d = decorators[i]) r = (c < 3 ? d(r) : c > 3 ? d(target, key, r) : d(target, key)) || r;
    return c > 3 && r && Object.defineProperty(target, key, r), r;
}
function _ts_metadata(k, v) {
    if (typeof Reflect === "object" && typeof Reflect.metadata === "function") return Reflect.metadata(k, v);
}
const MCP_CLIENT_INFO = {
    name: 'twenty',
    version: '1.0.0'
};
const LIST_TOOLS_TIMEOUT_MS = 20_000;
const CALL_TOOL_TIMEOUT_MS = 60_000;
const LIST_TOOLS_MAX_PAGES = 10;
const SIGN_IN_PROBE_TIMEOUT_MS = 5_000;
const isUnauthorizedError = (error)=>error instanceof _streamableHttp.StreamableHTTPError && error.code === 401;
let McpServerClientService = class McpServerClientService {
    // One deadline spans the handshake and every page: the sync runs inside a mutation.
    async listTools({ target, timeoutMs = LIST_TOOLS_TIMEOUT_MS }) {
        return this.withConnectedClient({
            target,
            timeoutMs,
            run: ({ client, signal })=>this.listToolPages({
                    client,
                    signal
                })
        });
    }
    async callTool({ target, toolName, toolArguments }) {
        return this.withConnectedClient({
            target,
            timeoutMs: CALL_TOOL_TIMEOUT_MS,
            run: ({ client, signal })=>client.request({
                    method: 'tools/call',
                    params: {
                        name: toolName,
                        arguments: toolArguments
                    }
                }, _types.CallToolResultSchema, {
                    signal
                })
        });
    }
    async withConnectedClient({ target, timeoutMs, run }) {
        const { workspaceId } = target;
        const connectedAccount = await this.mcpServerConnectedAccountService.findConnectedAccountOrThrowIfSignInRequired(target);
        const accessToken = (0, _utils.isDefined)(connectedAccount) ? await this.mcpServerConnectedAccountService.resolveAccessTokenOrMarkAuthFailed({
            connectedAccount,
            workspaceId
        }) : undefined;
        try {
            return await this.connectAndRun({
                target,
                timeoutMs,
                run,
                accessToken
            });
        } catch (error) {
            if (!isUnauthorizedError(error)) {
                throw error;
            }
            if (!(0, _utils.isDefined)(connectedAccount) || !(0, _utils.isDefined)(accessToken)) {
                throw (0, _buildmcpserversigninrequiredexceptionutil.buildMcpServerSignInRequiredException)();
            }
        }
        const refreshedAccessToken = await this.mcpServerConnectedAccountService.refreshRejectedAccessTokenOrMarkAuthFailed({
            connectedAccount,
            workspaceId,
            rejectedAccessToken: accessToken
        });
        try {
            return await this.connectAndRun({
                target,
                timeoutMs,
                run,
                accessToken: refreshedAccessToken
            });
        } catch (error) {
            if (!isUnauthorizedError(error)) {
                throw error;
            }
            await this.mcpServerConnectedAccountService.markConnectedAccountAuthFailed({
                connectedAccountId: connectedAccount.id,
                workspaceId,
                reason: 'The MCP server rejected the access token'
            });
            throw (0, _buildmcpserversigninrequiredexceptionutil.buildMcpServerSignInRequiredException)();
        }
    }
    async connectAndRun({ target, timeoutMs, run, accessToken }) {
        const signal = AbortSignal.timeout(timeoutMs);
        const client = new _index.Client(MCP_CLIENT_INFO);
        const transport = new _streamableHttp.StreamableHTTPClientTransport(new URL(target.url), {
            fetch: this.buildFetch({
                workspaceId: target.workspaceId,
                timeoutMs
            }),
            requestInit: (0, _utils.isDefined)(accessToken) ? {
                headers: {
                    Authorization: `Bearer ${accessToken}`
                }
            } : undefined
        });
        try {
            await client.connect(transport, {
                signal
            });
            return await run({
                client,
                signal
            });
        } finally{
            await client.close().catch(()=>undefined);
        }
    }
    async listToolPages({ client, signal, cursor, pageIndex = 0 }) {
        if (pageIndex >= LIST_TOOLS_MAX_PAGES) {
            throw new _mcpserverexception.McpServerException(`MCP server returned more than ${LIST_TOOLS_MAX_PAGES} pages of tools`, _mcpserverexception.McpServerExceptionCode.MCP_SERVER_TOOL_LIST_TOO_LARGE);
        }
        const page = await client.listTools({
            cursor
        }, {
            signal
        });
        if (!(0, _utils.isDefined)(page.nextCursor)) {
            return page.tools;
        }
        const nextPages = await this.listToolPages({
            client,
            signal,
            cursor: page.nextCursor,
            pageIndex: pageIndex + 1
        });
        return [
            ...page.tools,
            ...nextPages
        ];
    }
    // A server that cannot be reached cannot ask for sign-in; the tool sync records why it is unreachable.
    async requiresSignIn({ url, workspaceId }) {
        try {
            const { isSignInRequired } = await (0, _probeprotectedresourceutil.probeProtectedResource)({
                resourceUrl: url,
                fetchFunction: this.buildFetch({
                    workspaceId,
                    timeoutMs: SIGN_IN_PROBE_TIMEOUT_MS
                })
            });
            return isSignInRequired;
        } catch (error) {
            this.logger.warn(`Sign-in probe of MCP server ${url} in workspace ${workspaceId} failed: ${error instanceof Error ? error.message : String(error)}`);
            return false;
        }
    }
    buildFetch({ workspaceId, timeoutMs }) {
        return this.secureHttpClientService.createFetchLike({
            context: {
                workspaceId,
                source: 'mcp-server'
            },
            timeoutMs
        });
    }
    async canCallerConnect(target) {
        return !(0, _utils.isDefined)(target.connectionProviderId) || (0, _utils.isDefined)(await this.mcpServerConnectedAccountService.findUsableConnectedAccount(target));
    }
    constructor(secureHttpClientService, mcpServerConnectedAccountService){
        this.secureHttpClientService = secureHttpClientService;
        this.mcpServerConnectedAccountService = mcpServerConnectedAccountService;
        this.logger = new _common.Logger(McpServerClientService.name);
    }
};
McpServerClientService = _ts_decorate([
    (0, _common.Injectable)(),
    _ts_metadata("design:type", Function),
    _ts_metadata("design:paramtypes", [
        typeof _securehttpclientservice.SecureHttpClientService === "undefined" ? Object : _securehttpclientservice.SecureHttpClientService,
        typeof _mcpserverconnectedaccountservice.McpServerConnectedAccountService === "undefined" ? Object : _mcpserverconnectedaccountservice.McpServerConnectedAccountService
    ])
], McpServerClientService);

//# sourceMappingURL=mcp-server-client.service.js.map