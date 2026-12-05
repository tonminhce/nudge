"use strict";
Object.defineProperty(exports, "__esModule", {
    value: true
});
Object.defineProperty(exports, "isUserFacingWorkflowExecutorError", {
    enumerable: true,
    get: function() {
        return isUserFacingWorkflowExecutorError;
    }
});
const _isusagerefusederrorutil = require("../../../../engine/core-modules/billing/utils/is-usage-refused-error.util");
const _aiexception = require("../../../../engine/metadata-modules/ai/ai.exception");
const _logicfunctionexception = require("../../../../engine/metadata-modules/logic-function/logic-function.exception");
const _workflowstepexecutorexception = require("../exceptions/workflow-step-executor.exception");
const USER_FACING_STEP_EXECUTOR_EXCEPTION_CODES = [
    _workflowstepexecutorexception.WorkflowStepExecutorExceptionCode.INVALID_STEP_TYPE,
    _workflowstepexecutorexception.WorkflowStepExecutorExceptionCode.INVALID_STEP_INPUT,
    _workflowstepexecutorexception.WorkflowStepExecutorExceptionCode.STEP_NOT_FOUND,
    _workflowstepexecutorexception.WorkflowStepExecutorExceptionCode.FORBIDDEN
];
// Author misconfigurations: no retry produces a model, and reporting them as system errors buries real ones.
// API_KEY_NOT_CONFIGURED is what an instance with no provider raises via getDefaultModelForTier, and
// INVALID_AGENT_INPUT what a malformed agent or inbox input raises, such as a call that cannot be proposed.
const USER_FACING_AI_EXCEPTION_CODES = [
    _aiexception.AiExceptionCode.API_KEY_NOT_CONFIGURED,
    _aiexception.AiExceptionCode.INVALID_AGENT_INPUT,
    _aiexception.AiExceptionCode.EVALUATION_MODEL_NOT_FOUND,
    _aiexception.AiExceptionCode.EVALUATION_QUESTION_UNSUPPORTED,
    _aiexception.AiExceptionCode.INVALID_EVALUATION_REQUEST,
    _aiexception.AiExceptionCode.MODEL_NOT_ALLOWED_BY_DATA_POLICY
];
const isUserFacingWorkflowExecutorError = (error)=>{
    if (error instanceof _workflowstepexecutorexception.WorkflowStepExecutorException) {
        return USER_FACING_STEP_EXECUTOR_EXCEPTION_CODES.includes(error.code);
    }
    if ((0, _isusagerefusederrorutil.isUsageRefusedError)(error)) {
        return true;
    }
    if (error instanceof _aiexception.AiException) {
        return USER_FACING_AI_EXCEPTION_CODES.includes(error.code);
    }
    if (error instanceof _logicfunctionexception.LogicFunctionException) {
        return error.code === _logicfunctionexception.LogicFunctionExceptionCode.LOGIC_FUNCTION_FORBIDDEN || error.code === _logicfunctionexception.LogicFunctionExceptionCode.LOGIC_FUNCTION_WORKSPACE_SUSPENDED;
    }
    return false;
};

//# sourceMappingURL=is-user-facing-workflow-executor-error.util.js.map