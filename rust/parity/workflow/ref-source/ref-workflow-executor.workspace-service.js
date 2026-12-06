"use strict";
Object.defineProperty(exports, "__esModule", {
    value: true
});
Object.defineProperty(exports, "WorkflowExecutorWorkspaceService", {
    enumerable: true,
    get: function() {
        return WorkflowExecutorWorkspaceService;
    }
});
const _workflowcoresyncservice = require("../../../../engine/core-modules/workflow/services/workflow-core-sync.service");
const _common = require("@nestjs/common");
const _utils = require("twenty-shared/utils");
const _workflow = require("twenty-shared/workflow");
const _workflowstepexecutorexception = require("../exceptions/workflow-step-executor.exception");
const _usagelimitquotaservice = require("../../../../engine/core-modules/usage-limit/services/usage-limit-quota.service");
const _usagequotaadmissionservice = require("../../../../engine/core-modules/usage-limit/services/usage-quota-admission.service");
const _isusagerefusederrorutil = require("../../../../engine/core-modules/billing/utils/is-usage-refused-error.util");
const _exceptionhandlerservice = require("../../../../engine/core-modules/exception-handler/exception-handler.service");
const _featureflagservice = require("../../../../engine/core-modules/feature-flag/services/feature-flag.service");
const _messagequeuedecorator = require("../../../../engine/core-modules/message-queue/decorators/message-queue.decorator");
const _messagequeueconstants = require("../../../../engine/core-modules/message-queue/message-queue.constants");
const _messagequeueservice = require("../../../../engine/core-modules/message-queue/services/message-queue.service");
const _metricsservice = require("../../../../engine/core-modules/metrics/metrics.service");
const _metricskeystype = require("../../../../engine/core-modules/metrics/types/metrics-keys.type");
const _usageoperationtypeenum = require("../../../../engine/core-modules/usage/enums/usage-operation-type.enum");
const _usageresourcetypeenum = require("../../../../engine/core-modules/usage/enums/usage-resource-type.enum");
const _usageunitenum = require("../../../../engine/core-modules/usage/enums/usage-unit.enum");
const _globalexceptionhandlerutil = require("../../../../engine/utils/global-exception-handler.util");
const _workflowrunworkspaceentity = require("../../common/standard-objects/workflow-run.workspace-entity");
const _workflowhasrunningstepsutil = require("../../common/utils/workflow-has-running-steps.util");
const _workflowactionfactory = require("../factories/workflow-action.factory");
const _getstepretrydelaymsutil = require("../utils/get-step-retry-delay-ms.util");
const _isuserfacingworkflowexecutorerrorutil = require("../utils/is-user-facing-workflow-executor-error.util");
const _stephasretryattemptsleftutil = require("../utils/step-has-retry-attempts-left.util");
const _shouldexecutesteputil = require("../utils/should-execute-step.util");
const _shouldfailsafelyutil = require("../utils/should-fail-safely.util");
const _shouldskipstepexecutionutil = require("../utils/should-skip-step-execution.util");
const _stepshouldcontinueonfailureutil = require("../utils/step-should-continue-on-failure.util");
const _workflowshouldfailutil = require("../utils/workflow-should-fail.util");
const _workflowshouldkeeprunningutil = require("../utils/workflow-should-keep-running.util");
const _isworkflowifelseactionguard = require("../workflow-actions/if-else/guards/is-workflow-if-else-action.guard");
const _getnextstepidsforifelseutil = require("../workflow-actions/if-else/utils/get-next-step-ids-for-if-else.util");
const _isworkflowiteratoractionguard = require("../workflow-actions/iterator/guards/is-workflow-iterator-action.guard");
const _findenclosingiteratorwithcontinueonfailureutil = require("../workflow-actions/iterator/utils/find-enclosing-iterator-with-continue-on-failure.util");
const _getnextstepidsforiteratorutil = require("../workflow-actions/iterator/utils/get-next-step-ids-for-iterator.util");
const _applicationworkflowsteppermissionservice = require("../services/application-workflow-step-permission.service");
const _runworkflowjobname = require("../../workflow-runner/constants/run-workflow-job-name");
const _buildrunworkflowjoboptionsutil = require("../../workflow-runner/utils/build-run-workflow-job-options.util");
const _workflowrunjobscopeworkspaceservice = require("../../workflow-runner/workflow-run/workflow-run-job-scope.workspace-service");
const _workflowrunworkspaceservice = require("../../workflow-runner/workflow-run/workflow-run.workspace-service");
const _workflowstepwaitworkspaceservice = require("../../workflow-wait/services/workflow-step-wait.workspace-service");
function _ts_decorate(decorators, target, key, desc) {
    var c = arguments.length, r = c < 3 ? target : desc === null ? desc = Object.getOwnPropertyDescriptor(target, key) : desc, d;
    if (typeof Reflect === "object" && typeof Reflect.decorate === "function") r = Reflect.decorate(decorators, target, key, desc);
    else for(var i = decorators.length - 1; i >= 0; i--)if (d = decorators[i]) r = (c < 3 ? d(r) : c > 3 ? d(target, key, r) : d(target, key)) || r;
    return c > 3 && r && Object.defineProperty(target, key, r), r;
}
function _ts_metadata(k, v) {
    if (typeof Reflect === "object" && typeof Reflect.metadata === "function") return Reflect.metadata(k, v);
}
function _ts_param(paramIndex, decorator) {
    return function(target, key) {
        decorator(target, key, paramIndex);
    };
}
const MAX_EXECUTED_STEPS_COUNT = 20;
let WorkflowExecutorWorkspaceService = class WorkflowExecutorWorkspaceService {
    async executeFromSteps({ stepIds, workflowRunId, workspaceId, shouldComputeWorkflowRunStatus = true, executedStepsCount = 0, awaitedActionOutput }) {
        await Promise.all(stepIds.map(async (stepIdToExecute)=>{
            return this.executeFromStep({
                stepId: stepIdToExecute,
                workflowRunId,
                workspaceId,
                executedStepsCount,
                awaitedActionOutput
            });
        }));
        if (shouldComputeWorkflowRunStatus) {
            await this.computeWorkflowRunStatus({
                workflowRunId,
                workspaceId
            });
        }
    }
    async executeFromStep({ stepId, workflowRunId, workspaceId, executedStepsCount, awaitedActionOutput }) {
        const workflowRun = await this.workflowRunWorkspaceService.getWorkflowRunOrFail({
            workflowRunId,
            workspaceId
        });
        const stepInfos = workflowRun.state.stepInfos;
        const steps = workflowRun.state.flow.steps;
        const stepToExecute = steps.find((step)=>step.id === stepId);
        if (!stepToExecute) {
            await this.workflowRunWorkspaceService.endWorkflowRun({
                workflowRunId,
                workspaceId,
                status: _workflowrunworkspaceentity.WorkflowRunStatus.FAILED,
                error: 'Step not found',
                isSystemError: true
            });
            return;
        }
        const workflow = (0, _utils.isDefined)(workflowRun.coreWorkflowId) ? await this.workflowCoreSyncService.findCoreWorkflowById(workspaceId, workflowRun.coreWorkflowId) : null;
        if (!(0, _utils.isDefined)(workflow)) {
            throw new Error(`Workflow run ${workflowRun.id} has no core workflow identity for billing`);
        }
        const billingSpenders = {
            workflowId: workflow.id,
            applicationId: workflow.applicationId
        };
        let actionOutput;
        // A step handed its output was claimed as started, which shouldExecuteStep refuses.
        if ((0, _utils.isDefined)(awaitedActionOutput) || (0, _shouldexecutesteputil.shouldExecuteStep)({
            step: stepToExecute,
            steps,
            stepInfos,
            workflowRunStatus: workflowRun.status
        })) {
            actionOutput = awaitedActionOutput ?? await this.executeStep({
                step: stepToExecute,
                steps,
                stepInfos,
                workflowRunId,
                workspaceId,
                billingSpenders,
                runApplicationId: workflow.applicationId
            });
            if ((0, _utils.isDefined)(actionOutput.error) && !actionOutput.isUserError) {
                const canRetryStep = (0, _stephasretryattemptsleftutil.stepHasRetryAttemptsLeft)({
                    step: stepToExecute,
                    stepInfo: stepInfos[stepId]
                });
                if (canRetryStep) {
                    await this.scheduleStepRetry({
                        stepId,
                        error: actionOutput.error,
                        retryDelayMs: (0, _getstepretrydelaymsutil.getStepRetryDelayMs)({
                            stepInfo: stepInfos[stepId]
                        }),
                        workflowRunId,
                        workspaceId,
                        coreWorkflowId: workflow.id
                    });
                    return;
                }
            }
            if ((0, _utils.isDefined)(actionOutput.error) && !actionOutput.isUsageRefused) {
                const enclosingIterator = (0, _findenclosingiteratorwithcontinueonfailureutil.findEnclosingIteratorWithContinueOnFailure)({
                    failedStepId: stepId,
                    steps
                });
                if ((0, _utils.isDefined)(enclosingIterator) || (0, _stepshouldcontinueonfailureutil.stepShouldContinueOnFailure)(stepToExecute)) {
                    actionOutput.shouldFailSafely = true;
                }
            }
        } else if ((0, _shouldfailsafelyutil.shouldFailSafely)({
            step: stepToExecute,
            steps,
            stepInfos
        })) {
            actionOutput = {
                shouldFailSafely: true
            };
        } else if ((0, _shouldskipstepexecutionutil.shouldSkipStepExecution)({
            step: stepToExecute,
            steps,
            stepInfos
        })) {
            actionOutput = {
                shouldSkipStepExecution: true
            };
        } else {
            return;
        }
        const isError = (0, _utils.isDefined)(actionOutput.error) && !actionOutput.shouldFailSafely;
        // A step handed its output was charged when it first ran and paused.
        if (!isError && !actionOutput.shouldFailSafely && !actionOutput.shouldSkipStepExecution && !(0, _utils.isDefined)(awaitedActionOutput)) {
            await this.chargeWorkflowNodeRun(workspaceId, billingSpenders);
        }
        const { shouldProcessNextSteps } = await this.processStepExecutionResult({
            actionOutput,
            stepId,
            workflowRunId,
            workspaceId
        });
        if (!shouldProcessNextSteps) {
            return;
        }
        const shouldRunAnotherJob = executedStepsCount && executedStepsCount > MAX_EXECUTED_STEPS_COUNT;
        if (shouldRunAnotherJob) {
            await this.continueExecutionFromStepInAnotherJob({
                lastExecutedStepId: stepId,
                workflowRunId,
                workspaceId,
                coreWorkflowId: workflow.id
            });
            return;
        }
        const { nextStepIdsToExecute, nextStepIdsToSkip, nextStepIdsToFailSafely } = await this.getNextStepIdsToExecute({
            executedStep: stepToExecute,
            executedStepOutput: actionOutput
        });
        if ((0, _utils.isDefined)(nextStepIdsToSkip) || (0, _utils.isDefined)(nextStepIdsToFailSafely)) {
            await this.skipAndFailSafelyStepsThenContinue({
                stepIdsToSkip: nextStepIdsToSkip ?? [],
                stepIdsToFailSafely: nextStepIdsToFailSafely ?? [],
                steps,
                workflowRunId,
                workspaceId,
                executedStepsCount: (executedStepsCount ?? 0) + 1
            });
        }
        if ((0, _utils.isDefined)(nextStepIdsToExecute) && nextStepIdsToExecute.length > 0) {
            await this.executeFromSteps({
                stepIds: nextStepIdsToExecute,
                workflowRunId,
                workspaceId,
                shouldComputeWorkflowRunStatus: false,
                executedStepsCount: (executedStepsCount ?? 0) + 1
            });
        }
    }
    async getNextStepIdsToExecute({ executedStep, executedStepOutput }) {
        if ((0, _isworkflowiteratoractionguard.isWorkflowIteratorAction)(executedStep)) {
            const result = (0, _getnextstepidsforiteratorutil.getNextStepIdsForIterator)({
                executedStep,
                executedStepOutput
            });
            if (result) {
                return result;
            }
        }
        if ((0, _isworkflowifelseactionguard.isWorkflowIfElseAction)(executedStep)) {
            return (0, _getnextstepidsforifelseutil.getNextStepIdsForIfElse)({
                executedStep
            });
        }
        return {
            nextStepIdsToExecute: executedStep.nextStepIds
        };
    }
    async computeWorkflowRunStatus({ workflowRunId, workspaceId }) {
        const workflowRun = await this.workflowRunWorkspaceService.getWorkflowRunOrFail({
            workflowRunId,
            workspaceId
        });
        const stepInfos = workflowRun.state.stepInfos;
        const steps = workflowRun.state.flow.steps;
        if (workflowRun.status === _workflowrunworkspaceentity.WorkflowRunStatus.STOPPING) {
            if (!(0, _workflowhasrunningstepsutil.workflowHasRunningSteps)({
                stepInfos,
                steps
            })) {
                await this.workflowRunWorkspaceService.endWorkflowRun({
                    workflowRunId,
                    workspaceId,
                    status: _workflowrunworkspaceentity.WorkflowRunStatus.STOPPED
                });
            }
            return;
        }
        if ((0, _workflowshouldfailutil.workflowShouldFail)({
            stepInfos,
            steps
        })) {
            await this.workflowRunWorkspaceService.endWorkflowRun({
                workflowRunId,
                workspaceId,
                status: _workflowrunworkspaceentity.WorkflowRunStatus.FAILED,
                error: 'WorkflowRun failed'
            });
            return;
        }
        if ((0, _workflowshouldkeeprunningutil.workflowShouldKeepRunning)({
            stepInfos,
            steps
        })) {
            return;
        }
        await this.workflowRunWorkspaceService.endWorkflowRun({
            workflowRunId,
            workspaceId,
            status: _workflowrunworkspaceentity.WorkflowRunStatus.COMPLETED
        });
    }
    async assertActionTypeEnabled({ type, workspaceId }) {
        const featureFlag = _workflow.WORKFLOW_ACTION_FEATURE_FLAGS[type];
        if ((0, _utils.isDefined)(featureFlag) && !await this.featureFlagService.isFeatureEnabled(featureFlag, workspaceId)) {
            throw new _workflowstepexecutorexception.WorkflowStepExecutorException(`WorkflowActionType '${type}' is not enabled`, _workflowstepexecutorexception.WorkflowStepExecutorExceptionCode.INVALID_STEP_TYPE);
        }
    }
    async getNodeRunRefusal({ workspaceId, billingSpenders }) {
        try {
            await this.usageQuotaAdmissionService.assertUsageAllowed({
                workspaceId,
                resourceType: _usageresourcetypeenum.UsageResourceType.WORKFLOW,
                operationType: _usageoperationtypeenum.UsageOperationType.WORKFLOW_EXECUTION,
                spenders: billingSpenders
            });
            return undefined;
        } catch (error) {
            if (!(0, _isusagerefusederrorutil.isUsageRefusedError)(error)) {
                throw error;
            }
            return {
                error: error.message,
                isUserError: true,
                isUsageRefused: true
            };
        }
    }
    async chargeWorkflowNodeRun(workspaceId, billingSpenders) {
        await this.usageLimitQuotaService.charge({
            workspaceId,
            events: [
                {
                    resourceType: _usageresourcetypeenum.UsageResourceType.WORKFLOW,
                    operationType: _usageoperationtypeenum.UsageOperationType.WORKFLOW_EXECUTION,
                    creditsUsedMicro: 100,
                    quantity: 1,
                    unit: _usageunitenum.UsageUnit.INVOCATION,
                    resourceId: billingSpenders.workflowId,
                    spenders: billingSpenders
                }
            ]
        });
    }
    async processStepExecutionResult({ actionOutput, stepId, workflowRunId, workspaceId }) {
        const wait = actionOutput.wait;
        const isSuccess = (0, _utils.isDefined)(actionOutput.result);
        const isStopped = actionOutput.shouldEndWorkflowRun ?? false;
        const isNotFinished = actionOutput.shouldRemainRunning ?? false;
        const isSkipped = actionOutput.shouldSkipStepExecution ?? false;
        const isFailedSafely = actionOutput.shouldFailSafely ?? false;
        let stepInfo;
        if ((0, _utils.isDefined)(wait)) {
            stepInfo = {
                status: _workflow.StepStatus.PENDING,
                wait
            };
        } else if (isStopped) {
            stepInfo = {
                status: _workflow.StepStatus.STOPPED,
                result: actionOutput?.result
            };
        } else if (isNotFinished) {
            stepInfo = {
                status: _workflow.StepStatus.RUNNING,
                result: actionOutput?.result
            };
        } else if (isFailedSafely) {
            stepInfo = {
                status: _workflow.StepStatus.FAILED_SAFELY,
                error: actionOutput?.error
            };
        } else if (isSuccess) {
            stepInfo = {
                status: _workflow.StepStatus.SUCCESS,
                result: actionOutput?.result
            };
        } else if (isSkipped) {
            stepInfo = {
                status: _workflow.StepStatus.SKIPPED
            };
        } else {
            stepInfo = {
                status: _workflow.StepStatus.FAILED,
                error: actionOutput?.error
            };
        }
        // armed before the step reads as pending, so an event in between is put off rather than lost
        if ((0, _utils.isDefined)(wait)) {
            await this.workflowStepWaitWorkspaceService.arm({
                workspaceId,
                workflowRunId,
                stepId,
                wait
            });
        }
        await this.workflowRunWorkspaceService.updateWorkflowRunStepInfo({
            stepId,
            stepInfo,
            workflowRunId,
            workspaceId
        });
        if ((0, _utils.isDefined)(wait)) {
            await this.cancelWaitIfRunEnded({
                stepId,
                workflowRunId,
                workspaceId
            });
        }
        return {
            shouldProcessNextSteps: isSuccess || isStopped || isSkipped || isFailedSafely
        };
    }
    // a run that ended while its step was arming cancelled its waits before this one existed
    async cancelWaitIfRunEnded({ stepId, workflowRunId, workspaceId }) {
        const { status } = await this.workflowRunWorkspaceService.getWorkflowRunOrFail({
            workflowRunId,
            workspaceId
        });
        if (status === _workflowrunworkspaceentity.WorkflowRunStatus.COMPLETED || status === _workflowrunworkspaceentity.WorkflowRunStatus.FAILED || status === _workflowrunworkspaceentity.WorkflowRunStatus.STOPPED) {
            await this.workflowStepWaitWorkspaceService.cancelStepWait({
                workspaceId,
                workflowRunId,
                stepId
            });
        }
    }
    async executeStep({ step, steps, stepInfos, workflowRunId, workspaceId, billingSpenders, runApplicationId }) {
        const stepId = step.id;
        const workflowAction = this.workflowActionFactory.get(step.type);
        await this.workflowRunWorkspaceService.updateWorkflowRunStepInfo({
            stepId,
            stepInfo: {
                ...stepInfos[stepId],
                status: _workflow.StepStatus.RUNNING
            },
            workflowRunId,
            workspaceId
        });
        try {
            await this.assertActionTypeEnabled({
                type: step.type,
                workspaceId
            });
            await this.applicationWorkflowStepPermissionService.assertRunApplicationMayUseStepOrThrow({
                workspaceId,
                runApplicationId,
                stepType: step.type
            });
            const nodeRunRefusal = await this.getNodeRunRefusal({
                workspaceId,
                billingSpenders
            });
            if ((0, _utils.isDefined)(nodeRunRefusal)) {
                return nodeRunRefusal;
            }
            return await workflowAction.execute({
                currentStepId: stepId,
                steps,
                context: (0, _workflow.getWorkflowRunContext)(stepInfos),
                runInfo: {
                    workflowRunId,
                    workspaceId
                }
            });
        } catch (error) {
            const isUserError = (0, _isuserfacingworkflowexecutorerrorutil.isUserFacingWorkflowExecutorError)(error);
            if (!isUserError && (0, _globalexceptionhandlerutil.shouldCaptureException)(error)) {
                this.exceptionHandlerService.captureExceptions([
                    error
                ], {
                    workspace: {
                        id: workspaceId
                    }
                });
                await this.metricsService.incrementCounterForEvent({
                    key: _metricskeystype.MetricsKeys.WorkflowRunSystemError,
                    eventId: workflowRunId,
                    debugLog: `[Workflow Run System Error] Workflow run ${workflowRunId} in workspace ${workspaceId} ended with system error`
                });
            }
            return {
                error: error.message ?? 'Execution result error, no data or error',
                isUserError
            };
        }
    }
    async skipAndFailSafelyStepsThenContinue({ stepIdsToSkip, stepIdsToFailSafely, steps, workflowRunId, workspaceId, executedStepsCount }) {
        const stepInfos = {};
        for (const stepId of stepIdsToSkip){
            stepInfos[stepId] = {
                status: _workflow.StepStatus.SKIPPED
            };
        }
        for (const stepId of stepIdsToFailSafely){
            stepInfos[stepId] = {
                status: _workflow.StepStatus.FAILED_SAFELY
            };
        }
        await this.workflowRunWorkspaceService.updateWorkflowRunStepInfos({
            stepInfos,
            workflowRunId,
            workspaceId
        });
        const nextStepIdsToExecute = new Set();
        const cascadedStepIdsToSkip = [];
        const cascadedStepIdsToFailSafely = [];
        for (const stepId of stepIdsToSkip){
            const step = steps.find((candidate)=>candidate.id === stepId);
            if (!step) {
                continue;
            }
            const result = await this.getNextStepIdsToExecute({
                executedStep: step,
                executedStepOutput: {
                    shouldSkipStepExecution: true
                }
            });
            for (const id of result.nextStepIdsToExecute ?? []){
                nextStepIdsToExecute.add(id);
            }
            cascadedStepIdsToSkip.push(...result.nextStepIdsToSkip ?? []);
            cascadedStepIdsToFailSafely.push(...result.nextStepIdsToFailSafely ?? []);
        }
        for (const stepId of stepIdsToFailSafely){
            const step = steps.find((candidate)=>candidate.id === stepId);
            if (!step) {
                continue;
            }
            const result = await this.getNextStepIdsToExecute({
                executedStep: step,
                executedStepOutput: {
                    shouldFailSafely: true
                }
            });
            for (const id of result.nextStepIdsToExecute ?? []){
                nextStepIdsToExecute.add(id);
            }
            cascadedStepIdsToSkip.push(...result.nextStepIdsToSkip ?? []);
            cascadedStepIdsToFailSafely.push(...result.nextStepIdsToFailSafely ?? []);
        }
        if (cascadedStepIdsToSkip.length > 0 || cascadedStepIdsToFailSafely.length > 0) {
            await this.skipAndFailSafelyStepsThenContinue({
                stepIdsToSkip: cascadedStepIdsToSkip,
                stepIdsToFailSafely: cascadedStepIdsToFailSafely,
                steps,
                workflowRunId,
                workspaceId,
                executedStepsCount
            });
        }
        if (nextStepIdsToExecute.size > 0) {
            await this.executeFromSteps({
                stepIds: Array.from(nextStepIdsToExecute),
                workflowRunId,
                workspaceId,
                shouldComputeWorkflowRunStatus: false,
                executedStepsCount
            });
        }
    }
    async scheduleStepRetry({ stepId, error, retryDelayMs, workflowRunId, workspaceId, coreWorkflowId }) {
        await this.workflowRunWorkspaceService.moveStepToRetry({
            stepId,
            error,
            workflowRunId,
            workspaceId
        });
        try {
            await this.messageQueueService.add(_runworkflowjobname.RUN_WORKFLOW_JOB_NAME, {
                workspaceId,
                workflowRunId,
                stepIdsToRetry: [
                    stepId
                ]
            }, {
                ...(0, _buildrunworkflowjoboptionsutil.buildRunWorkflowJobOptions)({
                    workflowRunId,
                    scope: await this.workflowRunJobScopeWorkspaceService.resolveForCoreWorkflow({
                        workspaceId,
                        coreWorkflowId
                    })
                }),
                delay: retryDelayMs
            });
        } catch (enqueueError) {
            await this.workflowRunWorkspaceService.updateWorkflowRunStepInfos({
                stepInfos: {
                    [stepId]: {
                        status: _workflow.StepStatus.FAILED,
                        error
                    }
                },
                workflowRunId,
                workspaceId
            });
            throw enqueueError;
        }
    }
    async continueExecutionFromStepInAnotherJob({ lastExecutedStepId, workflowRunId, workspaceId, coreWorkflowId }) {
        await this.messageQueueService.add(_runworkflowjobname.RUN_WORKFLOW_JOB_NAME, {
            workspaceId,
            workflowRunId,
            lastExecutedStepId
        }, (0, _buildrunworkflowjoboptionsutil.buildRunWorkflowJobOptions)({
            workflowRunId,
            scope: await this.workflowRunJobScopeWorkspaceService.resolveForCoreWorkflow({
                workspaceId,
                coreWorkflowId
            })
        }));
    }
    constructor(workflowCoreSyncService, workflowActionFactory, workflowRunWorkspaceService, usageQuotaAdmissionService, usageLimitQuotaService, featureFlagService, exceptionHandlerService, metricsService, workflowStepWaitWorkspaceService, messageQueueService, applicationWorkflowStepPermissionService, workflowRunJobScopeWorkspaceService){
        this.workflowCoreSyncService = workflowCoreSyncService;
        this.workflowActionFactory = workflowActionFactory;
        this.workflowRunWorkspaceService = workflowRunWorkspaceService;
        this.usageQuotaAdmissionService = usageQuotaAdmissionService;
        this.usageLimitQuotaService = usageLimitQuotaService;
        this.featureFlagService = featureFlagService;
        this.exceptionHandlerService = exceptionHandlerService;
        this.metricsService = metricsService;
        this.workflowStepWaitWorkspaceService = workflowStepWaitWorkspaceService;
        this.messageQueueService = messageQueueService;
        this.applicationWorkflowStepPermissionService = applicationWorkflowStepPermissionService;
        this.workflowRunJobScopeWorkspaceService = workflowRunJobScopeWorkspaceService;
    }
};
WorkflowExecutorWorkspaceService = _ts_decorate([
    (0, _common.Injectable)(),
    _ts_param(9, (0, _messagequeuedecorator.InjectMessageQueue)(_messagequeueconstants.MessageQueue.workflowQueue)),
    _ts_metadata("design:type", Function),
    _ts_metadata("design:paramtypes", [
        typeof _workflowcoresyncservice.WorkflowCoreSyncService === "undefined" ? Object : _workflowcoresyncservice.WorkflowCoreSyncService,
        typeof _workflowactionfactory.WorkflowActionFactory === "undefined" ? Object : _workflowactionfactory.WorkflowActionFactory,
        typeof _workflowrunworkspaceservice.WorkflowRunWorkspaceService === "undefined" ? Object : _workflowrunworkspaceservice.WorkflowRunWorkspaceService,
        typeof _usagequotaadmissionservice.UsageQuotaAdmissionService === "undefined" ? Object : _usagequotaadmissionservice.UsageQuotaAdmissionService,
        typeof _usagelimitquotaservice.UsageLimitQuotaService === "undefined" ? Object : _usagelimitquotaservice.UsageLimitQuotaService,
        typeof _featureflagservice.FeatureFlagService === "undefined" ? Object : _featureflagservice.FeatureFlagService,
        typeof _exceptionhandlerservice.ExceptionHandlerService === "undefined" ? Object : _exceptionhandlerservice.ExceptionHandlerService,
        typeof _metricsservice.MetricsService === "undefined" ? Object : _metricsservice.MetricsService,
        typeof _workflowstepwaitworkspaceservice.WorkflowStepWaitWorkspaceService === "undefined" ? Object : _workflowstepwaitworkspaceservice.WorkflowStepWaitWorkspaceService,
        typeof _messagequeueservice.MessageQueueService === "undefined" ? Object : _messagequeueservice.MessageQueueService,
        typeof _applicationworkflowsteppermissionservice.ApplicationWorkflowStepPermissionService === "undefined" ? Object : _applicationworkflowsteppermissionservice.ApplicationWorkflowStepPermissionService,
        typeof _workflowrunjobscopeworkspaceservice.WorkflowRunJobScopeWorkspaceService === "undefined" ? Object : _workflowrunjobscopeworkspaceservice.WorkflowRunJobScopeWorkspaceService
    ])
], WorkflowExecutorWorkspaceService);

//# sourceMappingURL=workflow-executor.workspace-service.js.map