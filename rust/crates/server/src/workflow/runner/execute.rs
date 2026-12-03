#![allow(dead_code)]

use std::future::Future;
use std::pin::Pin;

use serde_json::Value;

use super::machine::ActionOutput;
use super::machine::NextStepDirective;
use super::machine::RunMachine;
use super::machine::StepDirective;
use super::machine::StepOutcome;
use super::machine::STEP_NOT_FOUND_ERROR;
use super::state::workflow_should_keep_running;
use super::status::RUN_STATUS_COMPLETED;
use super::status::RUN_STATUS_FAILED;
use super::status::RUN_STATUS_RUNNING;
use crate::workflow::actions::action_type::step_next_ids_of;

pub const NO_TRIGGER_ERROR: &str = "Workflow version has no trigger or steps";
pub const NO_RUNNER_ERROR: &str = "Step has no action runner";

pub type StepRunFuture<'a> = Pin<Box<dyn Future<Output = ActionOutput> + Send + 'a>>;
pub type WriteFuture<'a> = Pin<Box<dyn Future<Output = Result<(), String>> + Send + 'a>>;

pub trait StepActionRunner: Send + Sync {
    fn run_step<'a>(&'a self, step: &'a Value, machine: &'a RunMachine) -> StepRunFuture<'a>;
}

pub trait WorkflowRunWriter: Send + Sync {
    fn write<'a>(&'a self, machine: &'a RunMachine) -> WriteFuture<'a>;
    fn schedule_retry<'a>(
        &'a self,
        machine: &'a RunMachine,
        step_id: &'a str,
        delay_ms: u64,
    ) -> WriteFuture<'a>;
    fn continue_in_another_job<'a>(
        &'a self,
        machine: &'a RunMachine,
        last_executed_step_id: &'a str,
    ) -> WriteFuture<'a>;
    fn arm_step_wait<'a>(
        &'a self,
        _machine: &'a RunMachine,
        _step_id: &'a str,
        _output: &'a ActionOutput,
    ) -> WriteFuture<'a> {
        Box::pin(async { Ok(()) })
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum RunCommand {
    Start,
    Retry {
        step_ids: Vec<String>,
    },
    Resume {
        last_executed_step_id: String,
    },
    Awaited {
        step_id: String,
        output: Box<ActionOutput>,
    },
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RunReport {
    pub executed_step_ids: Vec<String>,
    pub retried_step_ids: Vec<String>,
    pub continuation_step_ids: Vec<String>,
    pub final_status: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RunDriverError {
    InvalidRunDefinition(String),
    StepNotFound(String),
    NoRunner(String),
    Write(String),
}

impl std::fmt::Display for RunDriverError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::InvalidRunDefinition(message) => {
                write!(formatter, "Workflow run definition is invalid: {message}")
            }
            Self::StepNotFound(step_id) => {
                write!(formatter, "Last executed step not found: {step_id}")
            }
            Self::NoRunner(step_id) => write!(formatter, "{NO_RUNNER_ERROR}: {step_id}"),
            Self::Write(message) => write!(formatter, "Workflow run write failed: {message}"),
        }
    }
}

impl std::error::Error for RunDriverError {}

pub async fn run_command<R: StepActionRunner, W: WorkflowRunWriter>(
    machine: &mut RunMachine,
    runner: &R,
    writer: &W,
    command: RunCommand,
) -> Result<RunReport, RunDriverError> {
    let mut report = RunReport {
        final_status: machine.status.clone(),
        ..RunReport::default()
    };

    let result = match command {
        RunCommand::Start => start(machine, runner, writer, &mut report).await,
        RunCommand::Retry { step_ids } => {
            retry(machine, runner, writer, &step_ids, &mut report).await
        }
        RunCommand::Resume {
            last_executed_step_id,
        } => resume(machine, runner, writer, &last_executed_step_id, &mut report).await,
        RunCommand::Awaited { step_id, output } => {
            awaited(machine, runner, writer, &step_id, &output, &mut report).await
        }
    };

    match result {
        Ok(()) => {
            report.final_status = machine.status.clone();

            Ok(report)
        }
        Err(error) => {
            let message = error.to_string();

            machine.end_run(RUN_STATUS_FAILED, Some(&message));
            writer.write(machine).await.map_err(RunDriverError::Write)?;
            report.final_status = machine.status.clone();

            Err(error)
        }
    }
}

async fn start<R: StepActionRunner, W: WorkflowRunWriter>(
    machine: &mut RunMachine,
    runner: &R,
    writer: &W,
    report: &mut RunReport,
) -> Result<(), RunDriverError> {
    let trigger = machine
        .state
        .get("flow")
        .and_then(|flow| flow.get("trigger"))
        .cloned();

    if trigger.is_none() || machine.steps().is_empty() {
        return Err(RunDriverError::InvalidRunDefinition(String::from(
            NO_TRIGGER_ERROR,
        )));
    }

    if !machine.start() {
        return Ok(());
    }

    writer.write(machine).await.map_err(RunDriverError::Write)?;

    let step_ids = trigger
        .map(|trigger| step_next_ids_of(&trigger))
        .unwrap_or_default();

    drive(machine, runner, writer, step_ids, report).await?;
    finish(machine, writer, report).await
}

async fn retry<R: StepActionRunner, W: WorkflowRunWriter>(
    machine: &mut RunMachine,
    runner: &R,
    writer: &W,
    step_ids: &[String],
    report: &mut RunReport,
) -> Result<(), RunDriverError> {
    if machine.status != RUN_STATUS_RUNNING {
        return Ok(());
    }

    let reset = machine
        .awaiting_retry_step_ids()
        .into_iter()
        .filter(|step_id| step_ids.contains(step_id))
        .collect::<Vec<String>>();

    if !reset.is_empty() {
        machine.reset_step_infos_for_retry(&reset);
        writer.write(machine).await.map_err(RunDriverError::Write)?;
    }

    drive(machine, runner, writer, step_ids.to_vec(), report).await?;
    finish(machine, writer, report).await
}

async fn resume<R: StepActionRunner, W: WorkflowRunWriter>(
    machine: &mut RunMachine,
    runner: &R,
    writer: &W,
    last_executed_step_id: &str,
    report: &mut RunReport,
) -> Result<(), RunDriverError> {
    if machine.status != RUN_STATUS_RUNNING {
        return Ok(());
    }

    let Some(step) = machine.step_by_id(last_executed_step_id) else {
        return Err(RunDriverError::StepNotFound(
            last_executed_step_id.to_string(),
        ));
    };

    let infos = machine.step_infos();
    let stored = infos
        .get(last_executed_step_id)
        .cloned()
        .unwrap_or(Value::Null);
    let output = ActionOutput::from_step_info(&stored);
    let directive = machine.next_step_directive(&step, &output);
    let mut step_ids = Vec::<String>::new();
    let mut has_pending = false;

    match &directive {
        NextStepDirective::Execute(ids) => {
            has_pending = !ids.is_empty();
            step_ids.extend(ids.iter().cloned());
        }
        NextStepDirective::Cascade {
            skip,
            fail_safely,
            execute,
        } => {
            has_pending = !skip.is_empty() || !fail_safely.is_empty() || !execute.is_empty();

            if has_pending {
                let cascaded = machine.skip_and_fail_safely(skip, fail_safely);

                step_ids.extend(cascaded);
                step_ids.extend(execute.iter().cloned());
                writer.write(machine).await.map_err(RunDriverError::Write)?;
            }
        }
        NextStepDirective::None => {}
    }

    if !has_pending {
        if workflow_should_keep_running(&infos, &machine.steps()) {
            return Ok(());
        }

        machine.end_run(RUN_STATUS_COMPLETED, None);
        writer.write(machine).await.map_err(RunDriverError::Write)?;

        return Ok(());
    }

    drive(machine, runner, writer, step_ids, report).await?;
    finish(machine, writer, report).await
}

async fn awaited<R: StepActionRunner, W: WorkflowRunWriter>(
    machine: &mut RunMachine,
    runner: &R,
    writer: &W,
    step_id: &str,
    output: &ActionOutput,
    report: &mut RunReport,
) -> Result<(), RunDriverError> {
    if !machine.claim_pending_step(step_id) {
        return Ok(());
    }

    writer.write(machine).await.map_err(RunDriverError::Write)?;

    let outcome = machine.hand_output(step_id, output);

    report.executed_step_ids.push(step_id.to_string());
    handle_outcome(machine, runner, writer, step_id, outcome, report).await?;
    finish(machine, writer, report).await
}

pub async fn execute_runnable<R: StepActionRunner, W: WorkflowRunWriter>(
    machine: &mut RunMachine,
    runner: &R,
    writer: &W,
) -> Result<RunReport, RunDriverError> {
    let mut report = RunReport {
        final_status: machine.status.clone(),
        ..RunReport::default()
    };
    let step_ids = machine.runnable_step_ids();

    drive(machine, runner, writer, step_ids, &mut report).await?;
    finish(machine, writer, &mut report).await?;
    report.final_status = machine.status.clone();

    Ok(report)
}

pub async fn cancel<W: WorkflowRunWriter>(
    machine: &mut RunMachine,
    writer: &W,
) -> Result<String, RunDriverError> {
    if !machine.mark_stopping() {
        return Ok(machine.status.clone());
    }

    writer.write(machine).await.map_err(RunDriverError::Write)?;
    let status = machine.compute_run_status();
    writer.write(machine).await.map_err(RunDriverError::Write)?;

    Ok(status)
}

fn drive<'a, R: StepActionRunner, W: WorkflowRunWriter>(
    machine: &'a mut RunMachine,
    runner: &'a R,
    writer: &'a W,
    step_ids: Vec<String>,
    report: &'a mut RunReport,
) -> Pin<Box<dyn Future<Output = Result<(), RunDriverError>> + Send + 'a>> {
    Box::pin(async move {
        for step_id in step_ids {
            let (outcome, step_id) = match machine.resolve_step(&step_id) {
                StepDirective::Run { step } => {
                    machine.mark_step_running(&step_id);
                    writer.write(machine).await.map_err(RunDriverError::Write)?;

                    let output = runner.run_step(&step, machine).await;
                    let outcome = machine.apply_output(&step_id, &output);

                    if output.wait.is_some() {
                        writer
                            .arm_step_wait(machine, &step_id, &output)
                            .await
                            .map_err(RunDriverError::Write)?;
                    }

                    if !report.executed_step_ids.contains(&step_id) {
                        report.executed_step_ids.push(step_id.clone());
                    }

                    (outcome, step_id)
                }
                StepDirective::Skip => {
                    let outcome = machine.apply_output(&step_id, &ActionOutput::skipped());

                    (outcome, step_id)
                }
                StepDirective::FailSafely => {
                    let outcome = machine.apply_output(&step_id, &ActionOutput::failed_safely());

                    (outcome, step_id)
                }
                StepDirective::Stall => continue,
                StepDirective::Missing => {
                    machine.end_run(RUN_STATUS_FAILED, Some(STEP_NOT_FOUND_ERROR));
                    writer.write(machine).await.map_err(RunDriverError::Write)?;

                    continue;
                }
            };

            handle_outcome(machine, runner, writer, &step_id, outcome, report).await?;
        }

        Ok(())
    })
}

fn handle_outcome<'a, R: StepActionRunner, W: WorkflowRunWriter>(
    machine: &'a mut RunMachine,
    runner: &'a R,
    writer: &'a W,
    step_id: &'a str,
    outcome: StepOutcome,
    report: &'a mut RunReport,
) -> Pin<Box<dyn Future<Output = Result<(), RunDriverError>> + Send + 'a>> {
    Box::pin(async move {
        match outcome {
            StepOutcome::StepNotFound => {
                writer.write(machine).await.map_err(RunDriverError::Write)?;

                Err(RunDriverError::StepNotFound(step_id.to_string()))
            }
            StepOutcome::Nothing => writer.write(machine).await.map_err(RunDriverError::Write),
            StepOutcome::RetryScheduled { delay_ms } => {
                writer.write(machine).await.map_err(RunDriverError::Write)?;
                report.retried_step_ids.push(step_id.to_string());
                writer
                    .schedule_retry(machine, step_id, delay_ms)
                    .await
                    .map_err(RunDriverError::Write)
            }
            StepOutcome::ContinueInAnotherJob {
                last_executed_step_id,
            } => {
                writer.write(machine).await.map_err(RunDriverError::Write)?;
                report
                    .continuation_step_ids
                    .push(last_executed_step_id.clone());

                writer
                    .continue_in_another_job(machine, &last_executed_step_id)
                    .await
                    .map_err(RunDriverError::Write)
            }
            StepOutcome::Recorded { next } => {
                writer.write(machine).await.map_err(RunDriverError::Write)?;

                match next {
                    NextStepDirective::Execute(ids) if !ids.is_empty() => {
                        drive(machine, runner, writer, ids, report).await
                    }
                    NextStepDirective::Cascade {
                        skip,
                        fail_safely,
                        execute,
                    } => {
                        let mut ids = machine.skip_and_fail_safely(&skip, &fail_safely);

                        ids.extend(execute);

                        if ids.is_empty() {
                            return Ok(());
                        }

                        writer.write(machine).await.map_err(RunDriverError::Write)?;
                        drive(machine, runner, writer, ids, report).await
                    }
                    _ => Ok(()),
                }
            }
        }
    })
}

async fn finish<W: WorkflowRunWriter>(
    machine: &mut RunMachine,
    writer: &W,
    report: &mut RunReport,
) -> Result<(), RunDriverError> {
    if machine.is_finished() {
        return Ok(());
    }

    let status = machine.compute_run_status();

    writer.write(machine).await.map_err(RunDriverError::Write)?;
    report.final_status = status;

    Ok(())
}
