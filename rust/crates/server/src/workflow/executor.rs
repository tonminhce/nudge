use std::sync::{Arc, Mutex};
use std::time::Duration;

use serde_json::Value;
use uuid::Uuid;

use crate::state::AppState;
use crate::workflow::actions::live::LiveStepRunner;
use crate::workflow::pending_wake_up;
use crate::workflow::queue::{
    AwaitedStepOutput, ClaimedWorkflowRunJob, WorkflowRunClaim, WorkflowRunQueue,
};
use crate::workflow::repository::{
    load_workflow_run, persist_workflow_run_progress, WorkflowRunProgress,
};
use crate::workflow::runner::execute::{
    cancel, execute_runnable, run_command, RunCommand, RunDriverError, RunReport,
    WorkflowRunWriter, WriteFuture,
};
use crate::workflow::runner::machine::ActionOutput;
use crate::workflow::runner::machine::RunMachine;
use crate::workflow::runner::status::{
    is_run_terminal_status, RUN_STATUS_ENQUEUED, RUN_STATUS_NOT_STARTED, RUN_STATUS_RUNNING,
    RUN_STATUS_STOPPING,
};
use crate::workflow::wake;

pub const WORKFLOW_RUN_JOB_EVENT: &str = "Workflow Run Job";
pub const WORKFLOW_RUN_POLL_INTERVAL_MS: u64 = 200;
pub const WORKFLOW_RUN_CLAIMS_PER_TICK: usize = 4;
pub const WORKFLOW_RUN_CONTINUATION_LIMIT: usize = 50;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WorkflowExecutionError {
    InvalidJob(String),
    RunNotFound(String),
    Persistence(String),
    Driver(String),
}

impl std::fmt::Display for WorkflowExecutionError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::InvalidJob(message) => {
                write!(formatter, "Workflow run job is invalid: {message}")
            }
            Self::RunNotFound(message) => write!(formatter, "Workflow run not found: {message}"),
            Self::Persistence(message) => {
                write!(formatter, "Workflow run persistence failed: {message}")
            }
            Self::Driver(message) => write!(formatter, "Workflow run execution failed: {message}"),
        }
    }
}

impl std::error::Error for WorkflowExecutionError {}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct WorkflowRunExecution {
    pub workflow_run_id: Option<Uuid>,
    pub entry_mode: &'static str,
    pub final_status: String,
    pub executed_step_ids: Vec<String>,
    pub retry_steps: Vec<(String, u64)>,
    pub continuations: usize,
    pub writes: usize,
}

impl WorkflowRunExecution {
    pub fn retry_after_ms(&self) -> Option<u64> {
        self.retry_steps.iter().map(|(_, delay)| *delay).min()
    }

    pub fn reached_terminal_status(&self) -> bool {
        is_run_terminal_status(&self.final_status)
    }
}

pub struct ProgressWriter {
    state: AppState,
    workspace_id: Uuid,
    workflow_run_id: Uuid,
    writes: Arc<Mutex<usize>>,
    retry_steps: Arc<Mutex<Vec<(String, u64)>>>,
}

impl ProgressWriter {
    pub fn new(state: AppState, workspace_id: Uuid, workflow_run_id: Uuid) -> Self {
        Self {
            state,
            workspace_id,
            workflow_run_id,
            writes: Arc::new(Mutex::new(0_usize)),
            retry_steps: Arc::new(Mutex::new(Vec::new())),
        }
    }

    fn take_counters(&self) -> (usize, Vec<(String, u64)>) {
        let writes = *self
            .writes
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let retry_steps = self
            .retry_steps
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .clone();

        (writes, retry_steps)
    }
}

impl WorkflowRunWriter for ProgressWriter {
    fn write<'a>(&'a self, machine: &'a RunMachine) -> WriteFuture<'a> {
        let pool = self.state.core_pool.clone();
        let app_state = self.state.clone();
        let workspace_id = self.workspace_id;
        let workflow_run_id = self.workflow_run_id;
        let status = machine.status.clone();
        let state = machine.state.clone();
        let step_logs = machine.step_logs.clone();
        let writes = Arc::clone(&self.writes);

        Box::pin(async move {
            let finished = is_run_terminal_status(&status);
            let progress = WorkflowRunProgress {
                status,
                state,
                step_logs,
                finished,
            };
            let result =
                persist_workflow_run_progress(&pool, workspace_id, workflow_run_id, &progress)
                    .await;

            match result {
                Ok(()) => {
                    *writes
                        .lock()
                        .unwrap_or_else(|poisoned| poisoned.into_inner()) += 1;

                    if finished {
                        if let Err(error) =
                            wake::cancel_run_waits(&app_state, workspace_id, workflow_run_id).await
                        {
                            tracing::error!(
                                workflow_run_id = %workflow_run_id,
                                error = error.as_str(),
                                WORKFLOW_RUN_JOB_EVENT,
                                "cancelling the waits of a finished workflow run failed"
                            );
                        }
                    }

                    Ok(())
                }
                Err(error) => Err(error.to_string()),
            }
        })
    }

    fn schedule_retry<'a>(
        &'a self,
        _machine: &'a RunMachine,
        step_id: &'a str,
        delay_ms: u64,
    ) -> WriteFuture<'a> {
        let retry_steps = Arc::clone(&self.retry_steps);

        Box::pin(async move {
            let mut retried = retry_steps
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());

            if !retried.iter().any(|(id, _)| id == step_id) {
                retried.push((step_id.to_string(), delay_ms));
            }

            Ok(())
        })
    }

    fn continue_in_another_job<'a>(
        &'a self,
        _machine: &'a RunMachine,
        _last_executed_step_id: &'a str,
    ) -> WriteFuture<'a> {
        Box::pin(async { Ok(()) })
    }

    fn arm_step_wait<'a>(
        &'a self,
        _machine: &'a RunMachine,
        step_id: &'a str,
        output: &'a ActionOutput,
    ) -> WriteFuture<'a> {
        let app_state = self.state.clone();
        let pool = self.state.core_pool.clone();
        let workspace_id = self.workspace_id;
        let workflow_run_id = self.workflow_run_id;
        let step_id = step_id.to_string();
        let wait = output.wait.clone().unwrap_or(Value::Null);

        Box::pin(async move {
            let armed = wake::arm_step_wait(
                &app_state,
                workspace_id,
                workflow_run_id,
                step_id.as_str(),
                &wait,
            )
            .await?;

            if armed.is_none() {
                return Ok(());
            }

            let run = load_workflow_run(&pool, workspace_id, workflow_run_id)
                .await
                .map_err(|error| error.to_string())?;

            if run.is_some_and(|run| is_run_terminal_status(&run.status)) {
                pending_wake_up::cancel_step_waits(
                    &pool,
                    workspace_id,
                    workflow_run_id,
                    step_id.as_str(),
                )
                .await
                .map(|_| ())?;
            }

            Ok(())
        })
    }
}

pub async fn execute_claimed_run(
    state: &AppState,
    claimed: &ClaimedWorkflowRunJob,
) -> Result<WorkflowRunExecution, WorkflowExecutionError> {
    let workspace_id = Uuid::parse_str(claimed.job.workspace_id.as_str())
        .map_err(|error| WorkflowExecutionError::InvalidJob(error.to_string()))?;
    let workflow_run_id = Uuid::parse_str(claimed.job.workflow_run_id.as_str())
        .map_err(|error| WorkflowExecutionError::InvalidJob(error.to_string()))?;
    let record = load_workflow_run(&state.core_pool, workspace_id, workflow_run_id)
        .await
        .map_err(|error| WorkflowExecutionError::Persistence(error.to_string()))?
        .ok_or_else(|| WorkflowExecutionError::RunNotFound(workflow_run_id.to_string()))?;

    if is_run_terminal_status(&record.status) {
        return Ok(WorkflowRunExecution {
            workflow_run_id: Some(workflow_run_id),
            entry_mode: "already-finished",
            final_status: record.status,
            ..WorkflowRunExecution::default()
        });
    }

    let mut machine = RunMachine::new(
        workflow_run_id.to_string(),
        record.status.clone(),
        record.state,
    );

    if record.step_logs.is_object() {
        machine.step_logs = record.step_logs;
    }

    let runner = LiveStepRunner::new(state.clone(), workspace_id, workflow_run_id, None, None);
    let writer = ProgressWriter::new(state.clone(), workspace_id, workflow_run_id);
    let awaited = claimed.job.awaited_step_output.clone();
    let entry_mode = if awaited.is_some() {
        "awaited"
    } else if machine.status == RUN_STATUS_STOPPING {
        "cancel"
    } else if matches!(
        machine.status.as_str(),
        RUN_STATUS_ENQUEUED | RUN_STATUS_NOT_STARTED
    ) {
        "start"
    } else if !machine.awaiting_retry_step_ids().is_empty() {
        "retry"
    } else {
        "resume"
    };
    let first = match entry_mode {
        "awaited" => {
            let awaited = awaited.unwrap_or_else(|| AwaitedStepOutput {
                step_id: String::new(),
                wake_up_id: String::new(),
                action_output: Value::Null,
            });
            let output = ActionOutput {
                result: Some(awaited.action_output),
                ..ActionOutput::default()
            };

            run_command(
                &mut machine,
                &runner,
                &writer,
                RunCommand::Awaited {
                    step_id: awaited.step_id,
                    output: Box::new(output),
                },
            )
            .await
        }
        "cancel" => cancel(&mut machine, &writer).await.map(|status| RunReport {
            final_status: status,
            ..RunReport::default()
        }),
        "start" => run_command(&mut machine, &runner, &writer, RunCommand::Start).await,
        "retry" => {
            let step_ids = machine.awaiting_retry_step_ids();

            run_command(
                &mut machine,
                &runner,
                &writer,
                RunCommand::Retry { step_ids },
            )
            .await
        }
        _ => execute_runnable(&mut machine, &runner, &writer).await,
    }
    .map_err(driver_error)?;

    let mut executed_step_ids = first.executed_step_ids.clone();
    let mut pending = first.continuation_step_ids.clone();
    let mut final_status = first.final_status.clone();
    let mut continuations = 0_usize;

    while let Some(step_id) = pending.pop() {
        if machine.status != RUN_STATUS_RUNNING || continuations >= WORKFLOW_RUN_CONTINUATION_LIMIT
        {
            break;
        }

        let next = run_command(
            &mut machine,
            &runner,
            &writer,
            RunCommand::Resume {
                last_executed_step_id: step_id,
            },
        )
        .await
        .map_err(driver_error)?;

        for step in next.executed_step_ids.iter() {
            if !executed_step_ids.iter().any(|seen| seen == step) {
                executed_step_ids.push(step.clone());
            }
        }

        continuations += 1;
        final_status = next.final_status;
        pending = next.continuation_step_ids;
    }

    let (writes, retry_steps) = writer.take_counters();

    Ok(WorkflowRunExecution {
        workflow_run_id: Some(workflow_run_id),
        entry_mode,
        final_status,
        executed_step_ids,
        retry_steps,
        continuations,
        writes,
    })
}

fn driver_error(error: RunDriverError) -> WorkflowExecutionError {
    WorkflowExecutionError::Driver(error.to_string())
}

pub async fn run_workflow_job_consumer(state: AppState) {
    let queue = WorkflowRunQueue::new(state.redis.clone());
    let mut interval = tokio::time::interval(Duration::from_millis(WORKFLOW_RUN_POLL_INTERVAL_MS));

    loop {
        interval.tick().await;

        if let Err(error) = drain_workflow_run_queue(&state, &queue).await {
            tracing::warn!(
                error = error.to_string().as_str(),
                WORKFLOW_RUN_JOB_EVENT,
                "draining the workflow run queue failed, retrying next tick"
            );
        }
    }
}

pub async fn drain_workflow_run_queue(
    state: &AppState,
    queue: &WorkflowRunQueue,
) -> Result<Vec<WorkflowRunExecution>, WorkflowExecutionError> {
    let mut executions = Vec::new();

    for _ in 0..WORKFLOW_RUN_CLAIMS_PER_TICK {
        let lease_token = Uuid::new_v4().to_string();
        let claimed = match queue.claim(lease_token.as_str()).await {
            Ok(WorkflowRunClaim::Job(claimed)) => claimed,
            Ok(WorkflowRunClaim::Empty) => break,
            Ok(WorkflowRunClaim::Exhausted {
                workflow_run_id,
                attempts,
            }) => {
                tracing::warn!(
                    workflow_run_id = workflow_run_id.as_str(),
                    attempts,
                    WORKFLOW_RUN_JOB_EVENT,
                    "the workflow run job ran out of queue attempts"
                );
                continue;
            }
            Err(error) => {
                return Err(WorkflowExecutionError::Persistence(error.to_string()));
            }
        };

        match execute_claimed_run(state, &claimed).await {
            Ok(execution) => {
                let retry_after_ms = execution.retry_after_ms();
                let finished = if execution.reached_terminal_status() {
                    queue
                        .finish(&claimed, execution.final_status.as_str())
                        .await
                } else if let Some(delay_ms) = retry_after_ms {
                    queue.retry_after(&claimed, delay_ms).await
                } else {
                    queue.finish(&claimed, "waiting").await
                };

                match finished {
                    Ok(_) => executions.push(execution),
                    Err(error) => {
                        return Err(WorkflowExecutionError::Persistence(error.to_string()))
                    }
                }
            }
            Err(error) => {
                if matches!(error, WorkflowExecutionError::RunNotFound(_)) {
                    let _ = queue.finish(&claimed, "missing").await;

                    return Err(error);
                }

                let _ = queue.release(&claimed, true).await;

                return Err(error);
            }
        }
    }

    Ok(executions)
}
