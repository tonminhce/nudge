#![allow(dead_code)]

use serde_json::{Map, Value};

use super::state::apply_step_info;
use super::state::branch_next_step_ids;
use super::state::build_step_infos_reset;
use super::state::find_enclosing_iterator_with_continue_on_failure;
use super::state::get_effective_parent_status;
use super::state::get_runnable_step_ids;
use super::state::get_step_configured_retry_count;
use super::state::get_step_retry_attempt;
use super::state::has_error;
use super::state::is_if_else_step;
use super::state::is_iterator_step;
use super::state::iterator_initial_loop_step_ids;
use super::state::mark_running_steps_as_failed;
use super::state::merge_step_infos;
use super::state::move_step_to_retry;
use super::state::set_all_iterators_step_infos_as_stopped;
use super::state::should_execute_step;
use super::state::should_fail_safely;
use super::state::should_skip_step_execution;
use super::state::step_infos_of;
use super::state::step_should_continue_on_failure;
use super::state::steps_of;
use super::state::workflow_has_running_steps;
use super::state::workflow_should_fail;
use super::state::workflow_should_keep_running;
use super::state::StepInfos;
use super::status::has_retry_attempts_left;
use super::status::is_run_terminal_status;
use super::status::step_retry_delay_ms;
use super::status::RUN_STATUS_COMPLETED;
use super::status::RUN_STATUS_ENQUEUED;
use super::status::RUN_STATUS_FAILED;
use super::status::RUN_STATUS_NOT_STARTED;
use super::status::RUN_STATUS_RUNNING;
use super::status::RUN_STATUS_STOPPED;
use super::status::RUN_STATUS_STOPPING;
use super::status::STEP_STATUS_FAILED;
use super::status::STEP_STATUS_FAILED_SAFELY;
use super::status::STEP_STATUS_NOT_STARTED;
use super::status::STEP_STATUS_PENDING;
use super::status::STEP_STATUS_RUNNING;
use super::status::STEP_STATUS_SKIPPED;
use super::status::STEP_STATUS_STOPPED;
use super::status::STEP_STATUS_SUCCESS;
use super::status::TRIGGER_STEP_ID;
use crate::workflow::actions::action_type::step_id_of;
use crate::workflow::actions::action_type::step_next_ids_of;
use crate::workflow::actions::error::WorkflowStepExecutorErrorCode;

pub const MAX_EXECUTED_STEPS_COUNT: usize = 20;
pub const MAX_STEP_LOG_BYTES: usize = 256_000;
pub const WORKFLOW_RUN_FAILED_ERROR: &str = "WorkflowRun failed";
pub const RUN_WORKFLOW_JOB_NAME: &str = "RunWorkflowJob";
pub const STEP_NOT_FOUND_ERROR: &str = "Step not found";

#[derive(Debug, Clone, Default, PartialEq)]
pub struct ActionOutput {
    pub result: Option<Value>,
    pub error: Option<String>,
    pub code: Option<WorkflowStepExecutorErrorCode>,
    pub is_user_error: bool,
    pub is_usage_refused: bool,
    pub should_end_workflow_run: bool,
    pub should_remain_running: bool,
    pub should_fail_safely: bool,
    pub should_skip_step_execution: bool,
    pub wait: Option<Value>,
    pub step_infos_patch: Option<StepInfos>,
    pub step_log: Option<Value>,
}

impl ActionOutput {
    pub fn success(result: Value) -> ActionOutput {
        ActionOutput {
            result: Some(result),
            ..ActionOutput::default()
        }
    }

    pub fn user_failure(error: impl Into<String>) -> ActionOutput {
        ActionOutput {
            error: Some(error.into()),
            is_user_error: true,
            ..ActionOutput::default()
        }
    }

    pub fn system_failure(error: impl Into<String>) -> ActionOutput {
        ActionOutput {
            error: Some(error.into()),
            ..ActionOutput::default()
        }
    }

    pub fn refused(error: impl Into<String>, code: WorkflowStepExecutorErrorCode) -> ActionOutput {
        ActionOutput {
            error: Some(error.into()),
            code: Some(code),
            is_user_error: code.is_user_facing(),
            ..ActionOutput::default()
        }
    }

    pub fn with_code(mut self, code: WorkflowStepExecutorErrorCode) -> ActionOutput {
        self.code = Some(code);
        self.is_user_error = code.is_user_facing();

        self
    }

    pub fn skipped() -> ActionOutput {
        ActionOutput {
            should_skip_step_execution: true,
            ..ActionOutput::default()
        }
    }

    pub fn failed_safely() -> ActionOutput {
        ActionOutput {
            should_fail_safely: true,
            ..ActionOutput::default()
        }
    }

    pub fn suspended(wait: Value) -> ActionOutput {
        ActionOutput {
            wait: Some(wait),
            ..ActionOutput::default()
        }
    }

    pub fn stopped(result: Value) -> ActionOutput {
        ActionOutput {
            result: Some(result),
            should_end_workflow_run: true,
            ..ActionOutput::default()
        }
    }

    pub fn step_info_patch(&self) -> Value {
        let mut patch = Map::new();

        if let Some(wait) = &self.wait {
            patch.insert(
                String::from("status"),
                Value::String(STEP_STATUS_PENDING.into()),
            );
            patch.insert(String::from("wait"), wait.clone());

            return Value::Object(patch);
        }

        if self.should_end_workflow_run {
            patch.insert(
                String::from("status"),
                Value::String(STEP_STATUS_STOPPED.into()),
            );
            insert_optional_result(&mut patch, &self.result);

            return Value::Object(patch);
        }

        if self.should_remain_running {
            patch.insert(
                String::from("status"),
                Value::String(STEP_STATUS_RUNNING.into()),
            );
            insert_optional_result(&mut patch, &self.result);

            return Value::Object(patch);
        }

        if self.should_fail_safely {
            patch.insert(
                String::from("status"),
                Value::String(STEP_STATUS_FAILED_SAFELY.into()),
            );
            insert_optional_error(&mut patch, &self.error);

            return Value::Object(patch);
        }

        if let Some(result) = &self.result {
            patch.insert(
                String::from("status"),
                Value::String(STEP_STATUS_SUCCESS.into()),
            );
            patch.insert(String::from("result"), result.clone());

            return Value::Object(patch);
        }

        if self.should_skip_step_execution {
            patch.insert(
                String::from("status"),
                Value::String(STEP_STATUS_SKIPPED.into()),
            );

            return Value::Object(patch);
        }

        patch.insert(
            String::from("status"),
            Value::String(STEP_STATUS_FAILED.into()),
        );
        insert_optional_error(&mut patch, &self.error);

        Value::Object(patch)
    }

    pub fn from_step_info(info: &Value) -> ActionOutput {
        let status = info.get("status").and_then(Value::as_str).unwrap_or("");
        let result = info.get("result").filter(|value| !value.is_null()).cloned();
        let error = info
            .get("error")
            .and_then(Value::as_str)
            .map(str::to_string);

        match status {
            STEP_STATUS_SKIPPED => ActionOutput::skipped(),
            STEP_STATUS_FAILED_SAFELY => ActionOutput {
                should_fail_safely: true,
                result,
                error,
                ..ActionOutput::default()
            },
            STEP_STATUS_STOPPED => ActionOutput {
                result,
                should_end_workflow_run: true,
                ..ActionOutput::default()
            },
            STEP_STATUS_RUNNING => ActionOutput {
                result,
                should_remain_running: true,
                ..ActionOutput::default()
            },
            STEP_STATUS_PENDING => ActionOutput {
                result,
                error,
                wait: info.get("wait").filter(|value| !value.is_null()).cloned(),
                ..ActionOutput::default()
            },
            _ => ActionOutput {
                result,
                error,
                ..ActionOutput::default()
            },
        }
    }

    pub fn should_process_next_steps(&self) -> bool {
        self.result.is_some()
            || self.should_end_workflow_run
            || self.should_skip_step_execution
            || self.should_fail_safely
    }

    pub fn is_error(&self) -> bool {
        self.error.is_some() && !self.should_fail_safely
    }
}

fn insert_optional_result(patch: &mut Map<String, Value>, result: &Option<Value>) {
    if let Some(result) = result {
        patch.insert(String::from("result"), result.clone());
    }
}

fn insert_optional_error(patch: &mut Map<String, Value>, error: &Option<String>) {
    if let Some(error) = error {
        patch.insert(String::from("error"), Value::String(error.clone()));
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NextStepDirective {
    Execute(Vec<String>),
    Cascade {
        skip: Vec<String>,
        fail_safely: Vec<String>,
        execute: Vec<String>,
    },
    None,
}

#[derive(Debug, Clone, PartialEq)]
pub enum StepDirective {
    Run { step: Value },
    Skip,
    FailSafely,
    Stall,
    Missing,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StepOutcome {
    Recorded { next: NextStepDirective },
    RetryScheduled { delay_ms: u64 },
    ContinueInAnotherJob { last_executed_step_id: String },
    StepNotFound,
    Nothing,
}

#[derive(Debug, Clone, PartialEq)]
pub struct RunMachine {
    pub run_id: String,
    pub status: String,
    pub state: Value,
    pub step_logs: Value,
    pub executed_steps_count: usize,
}

impl RunMachine {
    pub fn new(run_id: impl Into<String>, status: impl Into<String>, state: Value) -> RunMachine {
        RunMachine {
            run_id: run_id.into(),
            status: status.into(),
            state,
            step_logs: Value::Object(Map::new()),
            executed_steps_count: 0,
        }
    }

    pub fn steps(&self) -> Vec<Value> {
        steps_of(&self.state)
    }

    pub fn step_infos(&self) -> StepInfos {
        step_infos_of(&self.state)
    }

    pub fn step_by_id(&self, step_id: &str) -> Option<Value> {
        self.steps()
            .into_iter()
            .find(|step| step_id_of(step) == step_id)
    }

    pub fn runnable_step_ids(&self) -> Vec<String> {
        get_runnable_step_ids(&self.steps(), &self.step_infos())
    }

    pub fn status(&self) -> &str {
        &self.status
    }

    pub fn start(&mut self) -> bool {
        if self.status != RUN_STATUS_ENQUEUED && self.status != RUN_STATUS_NOT_STARTED {
            return false;
        }

        let mut infos = self.step_infos();
        let mut trigger = infos
            .get(TRIGGER_STEP_ID)
            .and_then(Value::as_object)
            .cloned()
            .unwrap_or_default();

        trigger
            .entry(String::from("result"))
            .or_insert_with(|| Value::Object(Map::new()));
        trigger.insert(
            String::from("status"),
            Value::String(STEP_STATUS_SUCCESS.into()),
        );
        infos.insert(TRIGGER_STEP_ID.to_string(), Value::Object(trigger));

        self.write_step_infos(infos);
        self.status = RUN_STATUS_RUNNING.to_string();

        true
    }

    pub fn resolve_step(&self, step_id: &str) -> StepDirective {
        let Some(step) = self.step_by_id(step_id) else {
            return StepDirective::Missing;
        };

        let infos = self.step_infos();
        let steps = self.steps();

        if should_execute_step(&step, &steps, &infos, &self.status) {
            return StepDirective::Run { step };
        }

        if should_fail_safely(&step, &steps, &infos) {
            return StepDirective::FailSafely;
        }

        if should_skip_step_execution(&step, &steps, &infos) {
            return StepDirective::Skip;
        }

        StepDirective::Stall
    }

    pub fn apply_output(&mut self, step_id: &str, output: &ActionOutput) -> StepOutcome {
        let Some(step) = self.step_by_id(step_id) else {
            self.end_run(RUN_STATUS_FAILED, Some(STEP_NOT_FOUND_ERROR));

            return StepOutcome::StepNotFound;
        };

        let infos = self.step_infos();
        let configured = get_step_configured_retry_count(&step);
        let attempt = get_step_retry_attempt(&infos, step_id);
        let mut output = output.clone();

        if output.error.is_some()
            && !output.is_user_error
            && output.wait.is_none()
            && has_retry_attempts_left(configured, attempt)
        {
            let delay_ms = step_retry_delay_ms(attempt).unwrap_or(0);
            let error = output.error.clone().unwrap_or_default();
            let mut infos = self.step_infos();

            move_step_to_retry(&mut infos, step_id, &error);
            self.write_step_infos(infos);

            return StepOutcome::RetryScheduled { delay_ms };
        }

        if output.error.is_some()
            && !output.is_usage_refused
            && (find_enclosing_iterator_with_continue_on_failure(step_id, &self.steps()).is_some()
                || step_should_continue_on_failure(&step))
        {
            output.should_fail_safely = true;
        }

        let should_process_next = output.should_process_next_steps();
        let mut infos = self.step_infos();

        if let Some(patch) = &output.step_infos_patch {
            merge_step_infos(&mut infos, patch);
        }

        apply_step_info(&mut infos, step_id, &output.step_info_patch());
        self.write_step_infos(infos);

        if let Some(log) = &output.step_log {
            self.set_step_log(step_id, log);
        }

        if !should_process_next {
            return StepOutcome::Nothing;
        }

        self.executed_steps_count += 1;

        if self.executed_steps_count > MAX_EXECUTED_STEPS_COUNT {
            return StepOutcome::ContinueInAnotherJob {
                last_executed_step_id: step_id.to_string(),
            };
        }

        StepOutcome::Recorded {
            next: self.next_step_directive(&step, &output),
        }
    }

    pub fn hand_output(&mut self, step_id: &str, output: &ActionOutput) -> StepOutcome {
        let Some(step) = self.step_by_id(step_id) else {
            self.end_run(RUN_STATUS_FAILED, Some(STEP_NOT_FOUND_ERROR));

            return StepOutcome::StepNotFound;
        };

        let mut infos = self.step_infos();

        if let Some(patch) = &output.step_infos_patch {
            merge_step_infos(&mut infos, patch);
        }

        apply_step_info(&mut infos, step_id, &output.step_info_patch());
        self.write_step_infos(infos);

        if let Some(log) = &output.step_log {
            self.set_step_log(step_id, log);
        }

        if !output.should_process_next_steps() {
            return StepOutcome::Nothing;
        }

        StepOutcome::Recorded {
            next: self.next_step_directive(&step, output),
        }
    }

    pub fn next_step_directive(&self, step: &Value, output: &ActionOutput) -> NextStepDirective {
        let initial = iterator_initial_loop_step_ids(step);

        if is_iterator_step(step) {
            if output.should_skip_step_execution {
                return NextStepDirective::Cascade {
                    skip: initial.clone(),
                    fail_safely: Vec::new(),
                    execute: step_next_ids_of(step),
                };
            }

            if output.should_fail_safely {
                return NextStepDirective::Cascade {
                    skip: Vec::new(),
                    fail_safely: initial.clone(),
                    execute: step_next_ids_of(step),
                };
            }

            if output.result.is_none()
                || output
                    .result
                    .as_ref()
                    .and_then(|result| result.get("hasProcessedAllItems"))
                    .and_then(Value::as_bool)
                    != Some(true)
            {
                return NextStepDirective::Execute(initial.clone());
            }
        }

        if is_if_else_step(step) {
            let mut ids = Vec::<String>::new();

            for branch_ids in branch_next_step_ids(step) {
                for id in branch_ids {
                    if !ids.contains(&id) {
                        ids.push(id);
                    }
                }
            }

            return NextStepDirective::Execute(ids);
        }

        NextStepDirective::Execute(step_next_ids_of(step))
    }

    pub fn skip_and_fail_safely(&mut self, skip: &[String], fail_safely: &[String]) -> Vec<String> {
        let mut patch = StepInfos::new();

        for step_id in skip {
            patch.insert(
                step_id.clone(),
                Map::from_iter([(
                    String::from("status"),
                    Value::String(STEP_STATUS_SKIPPED.to_string()),
                )])
                .into(),
            );
        }

        for step_id in fail_safely {
            patch.insert(
                step_id.clone(),
                Map::from_iter([(
                    String::from("status"),
                    Value::String(STEP_STATUS_FAILED_SAFELY.to_string()),
                )])
                .into(),
            );
        }

        let mut infos = self.step_infos();

        merge_step_infos(&mut infos, &patch);
        self.write_step_infos(infos);

        let mut execute = Vec::<String>::new();
        let mut cascaded_skip = Vec::<String>::new();
        let mut cascaded_fail_safely = Vec::<String>::new();

        for step_id in skip.iter().chain(fail_safely.iter()) {
            let output = if skip.contains(step_id) {
                ActionOutput::skipped()
            } else {
                ActionOutput::failed_safely()
            };

            let Some(step) = self.step_by_id(step_id) else {
                continue;
            };

            match self.next_step_directive(&step, &output) {
                NextStepDirective::Execute(ids) => extend_unique(&mut execute, ids),
                NextStepDirective::Cascade {
                    skip: nested_skip,
                    fail_safely: nested_fail,
                    execute: nested_execute,
                } => {
                    cascaded_skip.extend(nested_skip);
                    cascaded_fail_safely.extend(nested_fail);
                    extend_unique(&mut execute, nested_execute);
                }
                NextStepDirective::None => {}
            }
        }

        if !cascaded_skip.is_empty() || !cascaded_fail_safely.is_empty() {
            let cascaded = self.skip_and_fail_safely(&cascaded_skip, &cascaded_fail_safely);

            extend_unique(&mut execute, cascaded);
        }

        execute
    }

    pub fn compute_run_status(&mut self) -> String {
        let infos = self.step_infos();
        let steps = self.steps();

        if self.status == RUN_STATUS_STOPPING {
            if !workflow_has_running_steps(&infos, &steps) {
                self.end_run(RUN_STATUS_STOPPED, None);
            }

            return self.status.clone();
        }

        if workflow_should_fail(&infos, &steps) {
            self.end_run(RUN_STATUS_FAILED, Some(WORKFLOW_RUN_FAILED_ERROR));

            return self.status.clone();
        }

        if workflow_should_keep_running(&infos, &steps) {
            return self.status.clone();
        }

        self.end_run(RUN_STATUS_COMPLETED, None);

        self.status.clone()
    }

    pub fn mark_stopping(&mut self) -> bool {
        if self.status != RUN_STATUS_RUNNING {
            return false;
        }

        let infos = self.step_infos();
        let patch = set_all_iterators_step_infos_as_stopped(&self.steps(), &infos);
        let mut infos = infos;

        merge_step_infos(&mut infos, &patch);
        self.write_step_infos(infos);
        self.status = RUN_STATUS_STOPPING.to_string();

        true
    }

    pub fn end_run(&mut self, status: &str, error: Option<&str>) {
        let infos = mark_running_steps_as_failed(&self.step_infos());
        let mut state = self.state.as_object().cloned().unwrap_or_default();

        match error {
            Some(message) => {
                state.insert(
                    String::from("workflowRunError"),
                    Value::String(message.to_string()),
                );
            }
            None => {
                state.remove("workflowRunError");
            }
        }

        state.insert(String::from("stepInfos"), Value::Object(infos));
        self.state = Value::Object(state);
        self.status = status.to_string();
    }

    pub fn reset_loop_steps(&mut self, step_ids: &[String]) {
        let infos = self.step_infos();
        let reset = build_step_infos_reset(step_ids, &infos);
        let mut infos = infos;

        for (step_id, patch) in &reset {
            apply_step_info(&mut infos, step_id, patch);
        }

        self.write_step_infos(infos);
    }

    pub fn set_step_log(&mut self, step_id: &str, log: &Value) -> bool {
        let Some(entry) = log.as_object() else {
            return false;
        };
        let size_bytes = compute_size_bytes(log);

        if size_bytes > MAX_STEP_LOG_BYTES {
            return false;
        }

        let mut entry = entry.clone();

        entry.insert(String::from("sizeBytes"), Value::from(size_bytes as u64));

        let mut logs = match &self.step_logs {
            Value::Object(existing) => existing.clone(),
            _ => Map::new(),
        };

        logs.insert(step_id.to_string(), Value::Object(entry));
        self.step_logs = Value::Object(logs);

        true
    }

    pub fn is_finished(&self) -> bool {
        is_run_terminal_status(&self.status)
    }

    pub fn mark_step_running(&mut self, step_id: &str) {
        let mut infos = self.step_infos();
        let patch = Map::from_iter([(
            String::from("status"),
            Value::String(STEP_STATUS_RUNNING.into()),
        )]);

        merge_step_infos(
            &mut infos,
            &Map::from_iter([(step_id.to_string(), Value::Object(patch))]),
        );
        self.write_step_infos(infos);
    }

    pub fn awaiting_retry_step_ids(&self) -> Vec<String> {
        let infos = self.step_infos();

        self.steps()
            .iter()
            .filter(|step| {
                let step_id = step_id_of(step);
                let pending = infos
                    .get(step_id)
                    .and_then(|info| info.get("status"))
                    .and_then(Value::as_str)
                    == Some(STEP_STATUS_PENDING);

                pending && has_error(&infos, step_id) && get_step_configured_retry_count(step) > 0
            })
            .map(|step| step_id_of(step).to_string())
            .collect()
    }

    pub fn effective_parent_status(
        &self,
        parent: &Value,
        child_step_id: &str,
    ) -> Option<&'static str> {
        get_effective_parent_status(parent, child_step_id, &self.step_infos())
    }

    pub fn claim_pending_step(&mut self, step_id: &str) -> bool {
        if self.status != RUN_STATUS_RUNNING {
            return false;
        }

        let infos = self.step_infos();

        let claimable = infos
            .get(step_id)
            .and_then(|info| info.as_object())
            .map(|info| {
                info.get("status").and_then(Value::as_str) == Some(STEP_STATUS_PENDING)
                    && info.get("error").is_none_or(Value::is_null)
            })
            .unwrap_or(false);

        if !claimable {
            return false;
        }

        let mut infos = infos;
        let mut next = infos
            .get(step_id)
            .and_then(Value::as_object)
            .cloned()
            .unwrap_or_default();

        next.remove("wait");
        next.insert(
            String::from("status"),
            Value::String(STEP_STATUS_RUNNING.into()),
        );
        infos.insert(step_id.to_string(), Value::Object(next));
        self.write_step_infos(infos);

        true
    }

    pub fn reset_step_infos_for_retry(&mut self, step_ids: &[String]) {
        let infos = self.step_infos();
        let mut patch = StepInfos::new();

        for step_id in step_ids {
            let mut next = infos
                .get(step_id)
                .and_then(Value::as_object)
                .cloned()
                .unwrap_or_default();

            next.insert(
                String::from("status"),
                Value::String(STEP_STATUS_NOT_STARTED.into()),
            );
            patch.insert(step_id.clone(), Value::Object(next));
        }

        if patch.is_empty() {
            return;
        }

        let mut infos = infos;

        merge_step_infos(&mut infos, &patch);
        self.write_step_infos(infos);
    }

    fn write_step_infos(&mut self, infos: StepInfos) {
        let mut state = self.state.as_object().cloned().unwrap_or_default();

        state.insert(String::from("stepInfos"), Value::Object(infos));
        self.state = Value::Object(state);
    }
}

pub fn compute_size_bytes(value: &Value) -> usize {
    serde_json::to_string(value)
        .map(|text| text.into_bytes().len())
        .unwrap_or(0)
}

fn extend_unique(target: &mut Vec<String>, ids: Vec<String>) {
    for id in ids {
        if !target.contains(&id) {
            target.push(id);
        }
    }
}
