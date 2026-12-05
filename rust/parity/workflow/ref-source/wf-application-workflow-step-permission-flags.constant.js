"use strict";
Object.defineProperty(exports, "__esModule", {
    value: true
});
Object.defineProperty(exports, "APPLICATION_WORKFLOW_STEP_PERMISSION_FLAGS", {
    enumerable: true,
    get: function() {
        return APPLICATION_WORKFLOW_STEP_PERMISSION_FLAGS;
    }
});
const _constants = require("twenty-shared/constants");
const _workflow = require("twenty-shared/workflow");
const APPLICATION_WORKFLOW_STEP_PERMISSION_FLAGS = {
    [_workflow.WorkflowActionType.SEND_EMAIL]: _constants.PermissionFlagType.SEND_EMAIL_TOOL,
    [_workflow.WorkflowActionType.DRAFT_EMAIL]: _constants.PermissionFlagType.SEND_EMAIL_TOOL,
    [_workflow.WorkflowActionType.CREATE_CALENDAR_EVENT]: _constants.PermissionFlagType.CREATE_CALENDAR_EVENT_TOOL
};

//# sourceMappingURL=application-workflow-step-permission-flags.constant.js.map