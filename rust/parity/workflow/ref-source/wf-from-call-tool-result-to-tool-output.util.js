"use strict";
Object.defineProperty(exports, "__esModule", {
    value: true
});
Object.defineProperty(exports, "fromCallToolResultToToolOutput", {
    enumerable: true,
    get: function() {
        return fromCallToolResultToToolOutput;
    }
});
const _guards = require("@sniptt/guards");
const _utils = require("twenty-shared/utils");
const toContentItemWithoutBinaryPayload = (item)=>{
    switch(item.type){
        case 'text':
            return {
                type: 'text',
                text: item.text
            };
        case 'image':
        case 'audio':
            return {
                type: item.type,
                mimeType: item.mimeType
            };
        case 'resource':
            return {
                type: 'resource',
                uri: item.resource.uri,
                ...'text' in item.resource && {
                    text: item.resource.text
                }
            };
        case 'resource_link':
            return {
                type: 'resource_link',
                uri: item.uri,
                name: item.name
            };
    }
};
const fromCallToolResultToToolOutput = ({ toolName, result })=>{
    const content = result.content.map(toContentItemWithoutBinaryPayload);
    if (result.isError) {
        const errorText = content.flatMap((item)=>item.type === 'text' ? [
                item.text
            ] : []).join('\n');
        return {
            success: false,
            message: `MCP tool ${toolName} failed`,
            error: (0, _guards.isNonEmptyString)(errorText) ? errorText : 'The MCP server reported an error'
        };
    }
    return {
        success: true,
        message: `MCP tool ${toolName} executed`,
        result: (0, _utils.isDefined)(result.structuredContent) ? result.structuredContent : {
            content
        }
    };
};

//# sourceMappingURL=from-call-tool-result-to-tool-output.util.js.map