use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use serde_json::{json, Value};

use super::execute::run_command;
use super::execute::RunCommand;
use super::execute::RunDriverError;
use super::execute::StepActionRunner;
use super::execute::StepRunFuture;
use super::execute::WorkflowRunWriter;
use super::execute::WriteFuture;
use super::machine::ActionOutput;
use super::machine::RunMachine;
use super::state::build_iterator_reset_patch;
use super::state::StepInfos;
use super::status::RUN_STATUS_COMPLETED;
use super::status::RUN_STATUS_ENQUEUED;
use super::status::RUN_STATUS_FAILED;
use super::status::RUN_STATUS_RUNNING;
use super::status::RUN_STATUS_STOPPED;
use super::status::STEP_STATUS_FAILED;
use super::status::STEP_STATUS_NOT_STARTED;
use super::status::STEP_STATUS_PENDING;
use super::status::STEP_STATUS_SKIPPED;
use super::status::STEP_STATUS_STOPPED;
use super::status::STEP_STATUS_SUCCESS;
use super::status::TRIGGER_STEP_ID;
use crate::workflow::actions::error::WorkflowStepExecutorErrorCode;
use crate::workflow::actions::error::WORKFLOW_STEP_EXECUTOR_ERROR_CODES;
use crate::workflow::repository::build_workflow_run_state;

struct Scripted {
    script: Mutex<HashMap<String, Vec<Value>>>,
    cursor: Mutex<HashMap<String, usize>>,
    order: Arc<Mutex<Vec<String>>>,
}

impl Scripted {
    fn new(entries: Vec<(&str, Vec<Value>)>) -> Scripted {
        let mut script = HashMap::new();

        for (step_id, outputs) in entries {
            script.insert(step_id.to_string(), outputs);
        }

        Scripted {
            script: Mutex::new(script),
            cursor: Mutex::new(HashMap::new()),
            order: Arc::new(Mutex::new(Vec::new())),
        }
    }
}

impl StepActionRunner for Scripted {
    fn run_step<'a>(&'a self, step: &'a Value, machine: &'a RunMachine) -> StepRunFuture<'a> {
        let step_id = step
            .get("id")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_string();
        let infos = machine.step_infos();
        let entry = {
            let mut cursor = self.cursor.lock().expect("cursor lock");
            let index = cursor.entry(step_id.clone()).or_insert(0);
            let script = self.script.lock().expect("script lock");
            let outputs = script.get(&step_id).cloned().unwrap_or_default();
            let slot = if outputs.is_empty() {
                0
            } else {
                (*index).min(outputs.len() - 1)
            };

            *index += 1;
            outputs
                .get(slot)
                .cloned()
                .unwrap_or_else(|| json!({ "result": {} }))
        };
        let order = Arc::clone(&self.order);

        Box::pin(async move {
            order.lock().expect("order lock").push(step_id.clone());

            let mut output = scripted_output(&entry, &infos);

            if entry.get("iteratorReset").and_then(Value::as_bool) == Some(true) {
                let has_processed_all_items = output
                    .result
                    .as_ref()
                    .and_then(|result| result.get("hasProcessedAllItems"))
                    .and_then(Value::as_bool)
                    .unwrap_or(false);

                output.step_infos_patch = Some(build_iterator_reset_patch(
                    step,
                    &machine.steps(),
                    &infos,
                    has_processed_all_items,
                ));
            }

            output
        })
    }
}

fn scripted_output(entry: &Value, infos: &StepInfos) -> ActionOutput {
    if let Some(echo) = entry.get("echo").and_then(Value::as_str) {
        let saw = infos
            .get(echo)
            .and_then(|info| info.get("result"))
            .cloned()
            .unwrap_or(Value::Null);
        let result = match entry.get("merge") {
            Some(Value::Object(extra)) => {
                let mut merged = extra.clone();

                merged.insert(String::from("saw"), saw);
                Value::Object(merged)
            }
            _ => json!({ "saw": saw }),
        };

        return ActionOutput::success(result);
    }

    if entry.get("error").and_then(Value::as_str).is_some() {
        let error = entry
            .get("error")
            .and_then(Value::as_str)
            .expect("error text")
            .to_string();

        if entry.get("failSafely").and_then(Value::as_bool) == Some(true) {
            return ActionOutput {
                should_fail_safely: true,
                error: Some(error),
                ..ActionOutput::default()
            };
        }

        return if entry.get("userError").and_then(Value::as_bool) == Some(true) {
            ActionOutput::user_failure(error)
        } else {
            ActionOutput::system_failure(error)
        };
    }

    if entry.get("skipped").and_then(Value::as_bool) == Some(true) {
        return ActionOutput::skipped();
    }

    if let Some(wait) = entry.get("wait").filter(|wait| !wait.is_null()) {
        return ActionOutput::suspended(wait.clone());
    }

    if entry.get("stopped").and_then(Value::as_bool) == Some(true) {
        return ActionOutput::stopped(entry.get("result").cloned().unwrap_or_else(|| json!({})));
    }

    if let Some(remain) = entry.get("remainRunning").and_then(Value::as_bool) {
        return ActionOutput {
            should_remain_running: remain,
            result: entry.get("result").cloned(),
            ..ActionOutput::default()
        };
    }

    ActionOutput::success(entry.get("result").cloned().unwrap_or_else(|| json!({})))
}

#[derive(Clone, Default)]
struct Recorder {
    writes: Arc<Mutex<Vec<(String, Value, Value)>>>,
    retries: Arc<Mutex<Vec<(String, String, u64)>>>,
    hops: Arc<Mutex<Vec<(String, String)>>>,
    fail_next_writes: Arc<Mutex<usize>>,
}

impl Recorder {
    fn snapshots(&self) -> Vec<(String, Value, Value)> {
        self.writes.lock().expect("writes lock").clone()
    }

    fn retries(&self) -> Vec<(String, String, u64)> {
        self.retries.lock().expect("retries lock").clone()
    }

    fn hops(&self) -> Vec<(String, String)> {
        self.hops.lock().expect("hops lock").clone()
    }
}

impl WorkflowRunWriter for Recorder {
    fn write<'a>(&'a self, machine: &'a RunMachine) -> WriteFuture<'a> {
        let snapshot = (
            machine.status.clone(),
            machine.state.clone(),
            machine.step_logs.clone(),
        );
        let writes = Arc::clone(&self.writes);
        let budget = Arc::clone(&self.fail_next_writes);

        Box::pin(async move {
            let mut remaining = budget.lock().expect("budget lock");

            if *remaining > 0 {
                *remaining -= 1;

                return Err(String::from("connection closed"));
            }

            drop(remaining);
            writes.lock().expect("writes lock").push(snapshot);

            Ok(())
        })
    }

    fn schedule_retry<'a>(
        &'a self,
        machine: &'a RunMachine,
        step_id: &'a str,
        delay_ms: u64,
    ) -> WriteFuture<'a> {
        let entry = (machine.run_id.clone(), step_id.to_string(), delay_ms);
        let retries = Arc::clone(&self.retries);

        Box::pin(async move {
            retries.lock().expect("retries lock").push(entry);

            Ok(())
        })
    }

    fn continue_in_another_job<'a>(
        &'a self,
        machine: &'a RunMachine,
        last_executed_step_id: &'a str,
    ) -> WriteFuture<'a> {
        let entry = (machine.run_id.clone(), last_executed_step_id.to_string());
        let hops = Arc::clone(&self.hops);

        Box::pin(async move {
            hops.lock().expect("hops lock").push(entry);

            Ok(())
        })
    }
}

fn step(id: &str, kind: &str, next: &[&str], settings: Value) -> Value {
    json!({
        "id": id,
        "type": kind,
        "settings": settings,
        "nextStepIds": next
    })
}

fn empty_settings() -> Value {
    json!({ "input": {} })
}

fn run_state(steps: Vec<Value>, trigger_next: &[&str], overrides: Value) -> Value {
    let mut state = build_workflow_run_state(
        &json!({ "id": TRIGGER_STEP_ID, "type": "MANUAL", "nextStepIds": trigger_next }),
        &Value::Array(steps),
        &json!({}),
        None,
    );
    let infos = state
        .get_mut("stepInfos")
        .and_then(Value::as_object_mut)
        .expect("seeded step infos");

    if let Some(entries) = overrides.as_object() {
        for (step_id, entry) in entries {
            infos.insert(step_id.clone(), entry.clone());
        }
    }

    Value::Object(state.as_object().expect("object state").clone())
}

fn no_step_infos() -> Value {
    json!({})
}

fn info(machine: &RunMachine, step_id: &str) -> Value {
    machine
        .step_infos()
        .get(step_id)
        .cloned()
        .unwrap_or(Value::Null)
}

fn step_status(machine: &RunMachine, step_id: &str) -> String {
    info(machine, step_id)
        .get("status")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_string()
}

fn info_keys(machine: &RunMachine, step_id: &str) -> Vec<String> {
    info(machine, step_id)
        .as_object()
        .map(|entry| entry.keys().cloned().collect())
        .unwrap_or_default()
}

fn order_of(order: &Arc<Mutex<Vec<String>>>) -> Vec<String> {
    order.lock().expect("order lock").clone()
}

#[tokio::test]
async fn start_marks_the_trigger_successful_and_runs_the_entry_steps() {
    let mut machine = RunMachine::new(
        "run-1",
        RUN_STATUS_ENQUEUED,
        run_state(
            vec![step("a", "EMPTY", &[], empty_settings())],
            &["a"],
            no_step_infos(),
        ),
    );
    let recorder = Recorder::default();
    let runner = Scripted::new(vec![("a", vec![json!({ "result": { "ok": true } })])]);
    let order = Arc::clone(&runner.order);

    let report = run_command(&mut machine, &runner, &recorder, RunCommand::Start)
        .await
        .expect("start drive succeeds");

    assert_eq!(report.final_status, RUN_STATUS_COMPLETED);
    assert_eq!(report.executed_step_ids, vec![String::from("a")]);
    assert_eq!(order_of(&order), vec![String::from("a")]);
    assert_eq!(step_status(&machine, "a"), STEP_STATUS_SUCCESS);
    assert_eq!(
        info(&machine, "a").get("result"),
        Some(&json!({ "ok": true }))
    );
    assert_eq!(step_status(&machine, TRIGGER_STEP_ID), STEP_STATUS_SUCCESS);
    assert_eq!(
        info(&machine, TRIGGER_STEP_ID).get("result"),
        Some(&json!({}))
    );
    assert_eq!(machine.state.get("workflowRunError"), None);
}

#[tokio::test]
async fn the_second_step_reads_the_first_step_result() {
    let mut machine = RunMachine::new(
        "run-chain",
        RUN_STATUS_ENQUEUED,
        run_state(
            vec![
                step("a", "CREATE_RECORD", &["b"], empty_settings()),
                step("b", "UPDATE_RECORD", &[], empty_settings()),
            ],
            &["a"],
            no_step_infos(),
        ),
    );
    let recorder = Recorder::default();
    let runner = Scripted::new(vec![
        ("a", vec![json!({ "result": { "id": "rec-1" } })]),
        ("b", vec![json!({ "echo": "a" })]),
    ]);
    let order = Arc::clone(&runner.order);

    let report = run_command(&mut machine, &runner, &recorder, RunCommand::Start)
        .await
        .expect("chained drive succeeds");

    assert_eq!(order_of(&order), vec![String::from("a"), String::from("b")]);
    assert_eq!(report.final_status, RUN_STATUS_COMPLETED);
    assert_eq!(
        info(&machine, "b").get("result"),
        Some(&json!({ "saw": { "id": "rec-1" } }))
    );
    assert_eq!(
        info_keys(&machine, "b"),
        vec![String::from("status"), String::from("result")]
    );
    assert!(recorder
        .snapshots()
        .last()
        .is_some_and(|(status, _, _)| { status == RUN_STATUS_COMPLETED }));
}

#[tokio::test]
async fn a_user_failure_fails_the_run_and_leaves_children_unstarted() {
    let mut machine = RunMachine::new(
        "run-fail",
        RUN_STATUS_ENQUEUED,
        run_state(
            vec![
                step("a", "CREATE_RECORD", &["b"], empty_settings()),
                step("b", "EMPTY", &[], empty_settings()),
            ],
            &["a"],
            no_step_infos(),
        ),
    );
    let recorder = Recorder::default();
    let runner = Scripted::new(vec![(
        "a",
        vec![json!({ "error": "Name is required", "userError": true })],
    )]);
    let order = Arc::clone(&runner.order);

    let report = run_command(&mut machine, &runner, &recorder, RunCommand::Start)
        .await
        .expect("failure is recorded before the run ends");

    assert_eq!(step_status(&machine, "a"), STEP_STATUS_FAILED);
    assert_eq!(
        info(&machine, "a").get("error"),
        Some(&Value::String(String::from("Name is required")))
    );
    assert_eq!(step_status(&machine, "b"), STEP_STATUS_NOT_STARTED);
    assert_eq!(order_of(&order), vec![String::from("a")]);
    assert_eq!(report.final_status, RUN_STATUS_FAILED);
    assert_eq!(
        machine
            .state
            .get("workflowRunError")
            .and_then(Value::as_str),
        Some("WorkflowRun failed")
    );
}

#[tokio::test]
async fn an_if_else_skips_the_branch_that_did_not_match() {
    let branches = json!({
        "input": {
            "branches": [
                { "id": "branch-0", "nextStepIds": ["yes"] },
                { "id": "branch-1", "nextStepIds": ["no"] }
            ]
        }
    });
    let mut machine = RunMachine::new(
        "run-branch",
        RUN_STATUS_ENQUEUED,
        run_state(
            vec![
                step("gate", "IF_ELSE", &["after"], branches),
                step("yes", "EMPTY", &["after"], empty_settings()),
                step("no", "EMPTY", &["after"], empty_settings()),
                step("after", "EMPTY", &[], empty_settings()),
            ],
            &["gate"],
            no_step_infos(),
        ),
    );
    let recorder = Recorder::default();
    let runner = Scripted::new(vec![
        (
            "gate",
            vec![json!({ "result": { "matchingBranchId": "branch-0" } })],
        ),
        ("yes", vec![json!({ "result": {} })]),
        ("no", vec![json!({ "result": {} })]),
        ("after", vec![json!({ "result": {} })]),
    ]);
    let order = Arc::clone(&runner.order);

    let report = run_command(&mut machine, &runner, &recorder, RunCommand::Start)
        .await
        .expect("branch drive succeeds");

    assert_eq!(step_status(&machine, "yes"), STEP_STATUS_SUCCESS);
    assert_eq!(step_status(&machine, "no"), STEP_STATUS_SKIPPED);
    assert_eq!(step_status(&machine, "after"), STEP_STATUS_SUCCESS);
    assert_eq!(order_of(&order), vec!["gate", "yes", "after"]);
    assert_eq!(report.final_status, RUN_STATUS_COMPLETED);
}

#[tokio::test]
async fn a_filter_that_ends_the_run_stops_the_step_and_skips_its_children() {
    let mut machine = RunMachine::new(
        "run-filter",
        RUN_STATUS_ENQUEUED,
        run_state(
            vec![
                step("gate", "FILTER", &["body"], empty_settings()),
                step("body", "EMPTY", &[], empty_settings()),
            ],
            &["gate"],
            no_step_infos(),
        ),
    );
    let recorder = Recorder::default();
    let runner = Scripted::new(vec![
        (
            "gate",
            vec![json!({ "stopped": true, "result": { "status": "NO_MATCH" } })],
        ),
        ("body", vec![json!({ "result": {} })]),
    ]);
    let order = Arc::clone(&runner.order);

    let report = run_command(&mut machine, &runner, &recorder, RunCommand::Start)
        .await
        .expect("filter drive succeeds");

    assert_eq!(step_status(&machine, "gate"), STEP_STATUS_STOPPED);
    assert_eq!(step_status(&machine, "body"), STEP_STATUS_SKIPPED);
    assert_eq!(order_of(&order), vec![String::from("gate")]);
    assert_eq!(report.final_status, RUN_STATUS_COMPLETED);
}

#[tokio::test]
async fn an_iterator_loops_over_its_body_then_leaves_the_loop() {
    let iterator_settings = json!({
        "input": {
            "items": "[1,2]",
            "initialLoopStepIds": ["body"],
            "loopStepIds": ["body"],
            "endOffsetStepId": Value::Null
        }
    });
    let mut machine = RunMachine::new(
        "run-loop",
        RUN_STATUS_ENQUEUED,
        run_state(
            vec![
                step("loop", "ITERATOR", &["tail"], iterator_settings),
                step("body", "EMPTY", &["loop"], empty_settings()),
                step("tail", "EMPTY", &[], empty_settings()),
            ],
            &["loop"],
            no_step_infos(),
        ),
    );
    let recorder = Recorder::default();
    let runner = Scripted::new(vec![
        (
            "loop",
            vec![
                json!({
                    "result": { "currentItemIndex": 0, "currentItem": 1, "hasProcessedAllItems": false },
                    "remainRunning": true
                }),
                json!({
                    "result": { "currentItemIndex": 1, "currentItem": 2, "hasProcessedAllItems": false },
                    "remainRunning": true,
                    "iteratorReset": true
                }),
                json!({
                    "result": { "currentItemIndex": 2, "currentItem": null, "hasProcessedAllItems": true },
                    "iteratorReset": true
                }),
            ],
        ),
        (
            "body",
            vec![json!({ "result": {} }), json!({ "result": {} })],
        ),
        ("tail", vec![json!({ "result": {} })]),
    ]);
    let order = Arc::clone(&runner.order);

    let report = run_command(&mut machine, &runner, &recorder, RunCommand::Start)
        .await
        .expect("loop drive succeeds");

    assert_eq!(
        order_of(&order),
        vec![
            String::from("loop"),
            String::from("body"),
            String::from("loop"),
            String::from("body"),
            String::from("loop"),
            String::from("tail")
        ]
    );
    assert_eq!(step_status(&machine, "loop"), STEP_STATUS_SUCCESS);
    assert_eq!(
        info(&machine, "loop")
            .get("result")
            .and_then(|result| result.get("currentItemIndex"))
            .and_then(Value::as_i64),
        Some(2)
    );
    assert_eq!(
        info(&machine, "body")
            .get("history")
            .and_then(Value::as_array)
            .map(Vec::len),
        Some(1)
    );
    assert_eq!(info(&machine, "body").get("result"), Some(&json!({})));
    assert_eq!(report.final_status, RUN_STATUS_COMPLETED);
}

#[tokio::test]
async fn a_system_failure_with_retries_pending_waits_for_the_next_job() {
    let retry_settings = json!({
        "input": {},
        "errorHandlingOptions": { "retryOnFailure": { "value": 2 } }
    });
    let mut machine = RunMachine::new(
        "run-retry",
        RUN_STATUS_ENQUEUED,
        run_state(
            vec![
                step("a", "HTTP_REQUEST", &["b"], retry_settings),
                step("b", "EMPTY", &[], empty_settings()),
            ],
            &["a"],
            no_step_infos(),
        ),
    );
    let recorder = Recorder::default();
    let runner = Scripted::new(vec![("a", vec![json!({ "error": "upstream 503" })])]);
    let order = Arc::clone(&runner.order);

    let report = run_command(&mut machine, &runner, &recorder, RunCommand::Start)
        .await
        .expect("retry scheduling is not an error");

    assert_eq!(
        recorder.retries(),
        vec![(String::from("run-retry"), String::from("a"), 1_000)]
    );
    assert_eq!(step_status(&machine, "a"), STEP_STATUS_PENDING);
    assert_eq!(
        info(&machine, "a").get("error"),
        Some(&Value::String(String::from("upstream 503")))
    );
    assert_eq!(
        info(&machine, "a").get("history"),
        Some(
            &json!([{ "status": STEP_STATUS_FAILED, "error": "upstream 503", "retryAttempt": 1 }])
        )
    );
    assert_eq!(order_of(&order), vec![String::from("a")]);
    assert_eq!(report.retried_step_ids, vec![String::from("a")]);
    assert_eq!(report.final_status, RUN_STATUS_RUNNING);
}

#[tokio::test]
async fn the_retry_entry_replays_only_steps_awaiting_retry() {
    let retry_settings = json!({
        "input": {},
        "errorHandlingOptions": { "retryOnFailure": { "value": 2 } }
    });
    let mut machine = RunMachine::new(
        "run-retry-2",
        RUN_STATUS_RUNNING,
        run_state(
            vec![
                step("a", "HTTP_REQUEST", &["b"], retry_settings),
                step("b", "EMPTY", &[], empty_settings()),
            ],
            &["a"],
            json!({
                "a": { "status": STEP_STATUS_PENDING, "error": "upstream 503", "history": [{ "status": STEP_STATUS_FAILED, "error": "upstream 503", "retryAttempt": 1 }] },
                "trigger": { "status": STEP_STATUS_SUCCESS, "result": {} }
            }),
        ),
    );
    let recorder = Recorder::default();
    let runner = Scripted::new(vec![
        ("a", vec![json!({ "result": { "status": 200 } })]),
        ("b", vec![json!({ "result": {} })]),
    ]);
    let order = Arc::clone(&runner.order);

    let report = run_command(
        &mut machine,
        &runner,
        &recorder,
        RunCommand::Retry {
            step_ids: vec![String::from("a"), String::from("b")],
        },
    )
    .await
    .expect("retry command drives the run");

    assert_eq!(order_of(&order), vec![String::from("a"), String::from("b")]);
    assert_eq!(step_status(&machine, "a"), STEP_STATUS_SUCCESS);
    assert_eq!(step_status(&machine, "b"), STEP_STATUS_SUCCESS);
    assert_eq!(
        info(&machine, "a").get("history"),
        Some(
            &json!([{ "status": STEP_STATUS_FAILED, "error": "upstream 503", "retryAttempt": 1 }])
        )
    );
    assert_eq!(report.final_status, RUN_STATUS_COMPLETED);
}

#[tokio::test]
async fn resume_from_the_last_step_continues_the_chain() {
    let mut machine = RunMachine::new(
        "run-resume",
        RUN_STATUS_RUNNING,
        run_state(
            vec![
                step("a", "CREATE_RECORD", &["b"], empty_settings()),
                step("b", "EMPTY", &[], empty_settings()),
            ],
            &["a"],
            json!({
                "a": { "status": STEP_STATUS_SUCCESS, "result": { "id": "rec-9" } },
                "trigger": { "status": STEP_STATUS_SUCCESS, "result": {} }
            }),
        ),
    );
    let recorder = Recorder::default();
    let runner = Scripted::new(vec![("b", vec![json!({ "echo": "a" })])]);
    let order = Arc::clone(&runner.order);

    let report = run_command(
        &mut machine,
        &runner,
        &recorder,
        RunCommand::Resume {
            last_executed_step_id: String::from("a"),
        },
    )
    .await
    .expect("resume drives the pending step");

    assert_eq!(order_of(&order), vec![String::from("b")]);
    assert_eq!(
        info(&machine, "b").get("result"),
        Some(&json!({ "saw": { "id": "rec-9" } }))
    );
    assert_eq!(report.final_status, RUN_STATUS_COMPLETED);
}

#[tokio::test]
async fn resume_without_a_known_step_reports_the_reference_error() {
    let mut machine = RunMachine::new(
        "run-resume-missing",
        RUN_STATUS_RUNNING,
        run_state(
            vec![step("a", "EMPTY", &[], empty_settings())],
            &["a"],
            no_step_infos(),
        ),
    );
    let recorder = Recorder::default();
    let runner = Scripted::new(vec![]);

    let error = run_command(
        &mut machine,
        &runner,
        &recorder,
        RunCommand::Resume {
            last_executed_step_id: String::from("ghost"),
        },
    )
    .await
    .expect_err("an unknown last step is a system error");

    assert_eq!(error, RunDriverError::StepNotFound(String::from("ghost")));
    assert_eq!(machine.status, RUN_STATUS_FAILED);
    assert_eq!(
        machine
            .state
            .get("workflowRunError")
            .and_then(Value::as_str),
        Some("Last executed step not found: ghost")
    );
    assert!(recorder
        .snapshots()
        .last()
        .is_some_and(|(status, _, _)| status == RUN_STATUS_FAILED));
}

#[tokio::test]
async fn an_awaited_step_is_claimed_once_and_hands_its_output_down() {
    let mut machine = RunMachine::new(
        "run-await",
        RUN_STATUS_RUNNING,
        run_state(
            vec![
                step("form", "FORM", &["after"], empty_settings()),
                step("after", "EMPTY", &[], empty_settings()),
            ],
            &["form"],
            json!({
                "form": { "status": STEP_STATUS_PENDING, "wait": { "type": "CALLBACK" } },
                "trigger": { "status": STEP_STATUS_SUCCESS, "result": {} }
            }),
        ),
    );
    let recorder = Recorder::default();
    let runner = Scripted::new(vec![("after", vec![json!({ "result": {} })])]);
    let order = Arc::clone(&runner.order);
    let output = ActionOutput::success(json!({ "answers": { "name": "Ada" } }));

    let report = run_command(
        &mut machine,
        &runner,
        &recorder,
        RunCommand::Awaited {
            step_id: String::from("form"),
            output: Box::new(output.clone()),
        },
    )
    .await
    .expect("the awaited output resumes the run");

    assert_eq!(step_status(&machine, "form"), STEP_STATUS_SUCCESS);
    assert!(info(&machine, "form").get("wait").is_none());
    assert_eq!(
        info(&machine, "form").get("result"),
        Some(&json!({ "answers": { "name": "Ada" } }))
    );
    assert_eq!(order_of(&order), vec![String::from("after")]);
    assert_eq!(report.final_status, RUN_STATUS_COMPLETED);

    let recorder_two = Recorder::default();

    let second = run_command(
        &mut machine,
        &runner,
        &recorder_two,
        RunCommand::Awaited {
            step_id: String::from("form"),
            output: Box::new(output),
        },
    )
    .await
    .expect("a second delivery no-ops");

    assert!(second.executed_step_ids.is_empty());
    assert!(recorder_two.snapshots().is_empty());
}

#[tokio::test]
async fn an_awaited_step_that_already_failed_is_not_claimed() {
    let mut machine = RunMachine::new(
        "run-await-error",
        RUN_STATUS_RUNNING,
        run_state(
            vec![step("form", "FORM", &[], empty_settings())],
            &["form"],
            json!({ "form": { "status": STEP_STATUS_PENDING, "error": "already resolved" } }),
        ),
    );
    let recorder = Recorder::default();
    let runner = Scripted::new(vec![]);

    let report = run_command(
        &mut machine,
        &runner,
        &recorder,
        RunCommand::Awaited {
            step_id: String::from("form"),
            output: Box::new(ActionOutput::success(json!({ "answers": {} }))),
        },
    )
    .await
    .expect("an unclaimable step is ignored");

    assert_eq!(report.executed_step_ids, Vec::<String>::new());
    assert_eq!(step_status(&machine, "form"), STEP_STATUS_PENDING);
    assert!(recorder.snapshots().is_empty());
}

#[tokio::test]
async fn a_run_capped_at_twenty_steps_hops_to_another_job() {
    let ids: Vec<String> = (0..25).map(|index| format!("step-{index}")).collect();
    let mut steps = Vec::new();

    for index in 0..ids.len() {
        let id = ids[index].as_str();
        let next = ids
            .get(index + 1)
            .map(|next| next.as_str())
            .unwrap_or_default();
        let next_ids = if index + 1 < ids.len() {
            vec![next]
        } else {
            Vec::<&str>::new()
        };

        steps.push(step(id, "EMPTY", &next_ids, empty_settings()));
    }

    let mut machine = RunMachine::new(
        "run-cap",
        RUN_STATUS_ENQUEUED,
        run_state(steps, &[ids[0].as_str()], no_step_infos()),
    );
    let recorder = Recorder::default();
    let mut entries = Vec::new();

    for (index, id) in ids.iter().enumerate() {
        entries.push((id.clone(), vec![json!({ "result": { "index": index } })]));
    }

    let runner = Scripted::new(
        entries
            .iter()
            .map(|(step_id, outputs)| (step_id.as_str(), outputs.clone()))
            .collect(),
    );

    let report = run_command(&mut machine, &runner, &recorder, RunCommand::Start)
        .await
        .expect("the capped run hands off cleanly");

    assert_eq!(report.continuation_step_ids, vec![String::from("step-20")]);
    assert_eq!(recorder.hops().len(), 1);
    assert_eq!(recorder.hops()[0].1, "step-20");
    assert_eq!(report.final_status, RUN_STATUS_RUNNING);
    assert_eq!(machine.executed_steps_count, 21);
}

#[tokio::test]
async fn cancelling_a_waiting_run_stops_it_without_touching_the_pending_step() {
    let mut machine = RunMachine::new(
        "run-stop",
        RUN_STATUS_RUNNING,
        run_state(
            vec![
                step("form", "FORM", &["after"], empty_settings()),
                step("after", "EMPTY", &[], empty_settings()),
            ],
            &["form"],
            json!({
                "form": { "status": STEP_STATUS_PENDING, "wait": { "type": "CALLBACK" } },
                "trigger": { "status": STEP_STATUS_SUCCESS, "result": {} }
            }),
        ),
    );
    let recorder = Recorder::default();

    let status = super::execute::cancel(&mut machine, &recorder)
        .await
        .expect("cancel persists the stop");

    assert_eq!(status, RUN_STATUS_STOPPED);
    assert_eq!(machine.status, RUN_STATUS_STOPPED);
    assert_eq!(step_status(&machine, "form"), STEP_STATUS_PENDING);
    assert_eq!(
        info(&machine, "form").get("wait"),
        Some(&json!({ "type": "CALLBACK" }))
    );
    assert_eq!(step_status(&machine, "after"), STEP_STATUS_NOT_STARTED);
    assert!(machine.state.get("workflowRunError").is_none());

    let runner = Scripted::new(vec![("after", vec![json!({ "result": {} })])]);
    let order = Arc::clone(&runner.order);

    let report = run_command(
        &mut machine,
        &runner,
        &recorder,
        RunCommand::Awaited {
            step_id: String::from("form"),
            output: Box::new(ActionOutput::success(json!({ "answers": {} }))),
        },
    )
    .await
    .expect("a delivery after the stop no-ops");

    assert!(report.executed_step_ids.is_empty());
    assert!(order_of(&order).is_empty());
}

#[tokio::test]
async fn a_step_log_is_stored_with_its_size_and_an_oversized_one_is_dropped() {
    let mut machine = RunMachine::new(
        "run-logs",
        RUN_STATUS_RUNNING,
        run_state(
            vec![step("a", "HTTP_REQUEST", &[], empty_settings())],
            &["a"],
            no_step_infos(),
        ),
    );
    let small = json!({
        "type": "HTTP_REQUEST",
        "entries": [{ "timestamp": "2026-01-01T00:00:00.000Z", "level": "info", "message": "sent" }]
    });
    let size = serde_json::to_string(&small)
        .expect("serializable log")
        .into_bytes()
        .len();

    assert!(machine.set_step_log("a", &small));
    assert_eq!(
        machine
            .step_logs
            .get("a")
            .and_then(|entry| entry.get("sizeBytes")),
        Some(&Value::from(size as u64))
    );

    let big = json!({ "type": "HTTP_REQUEST", "entries": vec!["x"; 300_000] });

    assert!(!machine.set_step_log("big", &big));
    assert!(machine.step_logs.get("big").is_none());
    assert_eq!(
        machine.step_logs.as_object().map(|logs| logs.len()),
        Some(1)
    );
}

#[tokio::test]
async fn a_write_failure_ends_the_run_as_failed_and_propagates() {
    let mut machine = RunMachine::new(
        "run-write-fail",
        RUN_STATUS_ENQUEUED,
        run_state(
            vec![step("a", "EMPTY", &[], empty_settings())],
            &["a"],
            no_step_infos(),
        ),
    );
    let recorder = Recorder {
        fail_next_writes: Arc::new(Mutex::new(1)),
        ..Recorder::default()
    };
    let runner = Scripted::new(vec![("a", vec![json!({ "result": {} })])]);

    let error = run_command(&mut machine, &runner, &recorder, RunCommand::Start)
        .await
        .expect_err("the write failure surfaces to the consumer");

    assert_eq!(
        error,
        RunDriverError::Write(String::from("connection closed"))
    );
    assert_eq!(machine.status, RUN_STATUS_FAILED);
}

#[tokio::test]
async fn a_step_missing_from_the_definition_fails_the_run_with_the_reference_error() {
    let mut machine = RunMachine::new(
        "run-missing-step",
        RUN_STATUS_ENQUEUED,
        run_state(
            vec![step("a", "EMPTY", &[], empty_settings())],
            &["missing"],
            no_step_infos(),
        ),
    );
    let recorder = Recorder::default();
    let runner = Scripted::new(vec![]);

    let report = run_command(&mut machine, &runner, &recorder, RunCommand::Start)
        .await
        .expect("a missing entry step ends the run inside the drive");

    assert_eq!(report.final_status, RUN_STATUS_FAILED);
    assert_eq!(machine.status, RUN_STATUS_FAILED);
    assert_eq!(
        machine
            .state
            .get("workflowRunError")
            .and_then(Value::as_str),
        Some("Step not found")
    );
}

#[tokio::test]
async fn a_step_that_waits_stays_pending_until_its_trigger_arrives() {
    let mut machine = RunMachine::new(
        "run-wait",
        RUN_STATUS_ENQUEUED,
        run_state(
            vec![
                step("gate", "WAIT_FOR_EVENT", &["after"], empty_settings()),
                step("after", "EMPTY", &[], empty_settings()),
            ],
            &["gate"],
            no_step_infos(),
        ),
    );
    let recorder = Recorder::default();
    let runner = Scripted::new(vec![
        (
            "gate",
            vec![json!({ "wait": { "type": "EVENT", "eventName": "deal.won" } })],
        ),
        ("after", vec![json!({ "result": {} })]),
    ]);
    let order = Arc::clone(&runner.order);

    let report = run_command(&mut machine, &runner, &recorder, RunCommand::Start)
        .await
        .expect("the wait does not fail the run");

    assert_eq!(step_status(&machine, "gate"), STEP_STATUS_PENDING);
    assert_eq!(
        info(&machine, "gate").get("wait"),
        Some(&json!({ "type": "EVENT", "eventName": "deal.won" }))
    );
    assert_eq!(order_of(&order), vec![String::from("gate")]);
    assert_eq!(report.final_status, RUN_STATUS_RUNNING);
}

#[tokio::test]
async fn a_step_that_fails_safely_continues_and_keeps_the_run_completed() {
    let mut machine = RunMachine::new(
        "run-continue",
        RUN_STATUS_ENQUEUED,
        run_state(
            vec![
                step(
                    "a",
                    "SEND_EMAIL",
                    &["b"],
                    json!({ "input": {}, "errorHandlingOptions": { "continueOnFailure": { "value": true } } }),
                ),
                step("b", "EMPTY", &[], empty_settings()),
            ],
            &["a"],
            no_step_infos(),
        ),
    );
    let recorder = Recorder::default();
    let runner = Scripted::new(vec![
        ("a", vec![json!({ "error": "smtp refused" })]),
        ("b", vec![json!({ "result": {} })]),
    ]);
    let order = Arc::clone(&runner.order);

    let report = run_command(&mut machine, &runner, &recorder, RunCommand::Start)
        .await
        .expect("continue-on-failure drives the next step");

    assert_eq!(step_status(&machine, "a"), "FAILED_SAFELY");
    assert_eq!(
        info(&machine, "a").get("error"),
        Some(&Value::String(String::from("smtp refused")))
    );
    assert_eq!(order_of(&order), vec![String::from("a"), String::from("b")]);
    assert_eq!(report.final_status, RUN_STATUS_COMPLETED);
}

#[test]
fn the_carried_code_decides_the_user_class_exactly_like_the_reference_util() {
    let user_facing = WORKFLOW_STEP_EXECUTOR_ERROR_CODES
        .iter()
        .filter(|code| code.is_user_facing())
        .map(|code| code.as_str())
        .collect::<Vec<&str>>();

    assert_eq!(
        user_facing,
        vec![
            "INVALID_STEP_TYPE",
            "INVALID_STEP_INPUT",
            "STEP_NOT_FOUND",
            "FORBIDDEN",
        ],
        "is-user-facing-workflow-executor-error.util.js lists these four and no others"
    );
    assert_eq!(
        WORKFLOW_STEP_EXECUTOR_ERROR_CODES.len(),
        6,
        "the enumeration the util switches over is the one the exception class ships"
    );

    let refused = ActionOutput::refused(
        "WorkflowActionType 'MCP_TOOL' is not enabled",
        WorkflowStepExecutorErrorCode::InvalidStepType,
    );

    assert!(
        refused.is_user_error,
        "a refused step type is an author mistake, so the reference marks it user-facing"
    );

    let internal = ActionOutput::refused(
        "the mcp client timed out",
        WorkflowStepExecutorErrorCode::InternalError,
    );

    assert!(
        !internal.is_user_error,
        "INTERNAL_ERROR is absent from the util's list, so the reference retries it"
    );

    let scoped = ActionOutput::refused(
        "the scoped workspace is gone",
        WorkflowStepExecutorErrorCode::ScopedWorkspaceNotFound,
    );

    assert!(
        !scoped.is_user_error,
        "SCOPED_WORKSPACE_NOT_FOUND is absent from the util's list too"
    );
}

#[test]
fn a_refused_frame_persists_only_the_keys_the_reference_writes() {
    let refused = ActionOutput::refused(
        "Workflow step executor not found for step type 'NOT_A_STEP_TYPE'",
        WorkflowStepExecutorErrorCode::InvalidStepType,
    );
    let patch = refused.step_info_patch();
    let object = patch.as_object().expect("a step info patch is an object");
    let mut keys = object.keys().collect::<Vec<&String>>();

    keys.sort();

    assert_eq!(
        keys,
        vec![&String::from("error"), &String::from("status")],
        "the reference's processStepExecutionResult writes status and error for a failed step and keeps the code in the thrown exception"
    );
    assert_eq!(
        object.get("status"),
        Some(&Value::String(String::from("FAILED")))
    );
    assert_eq!(
        refused.code,
        Some(WorkflowStepExecutorErrorCode::InvalidStepType),
        "the code rides on the output so the caller can classify it"
    );

    let rebuilt = ActionOutput::from_step_info(&patch);

    assert_eq!(
        rebuilt.code, None,
        "no code is stored, so nothing reads one back"
    );
    assert_eq!(rebuilt.error, refused.error);
    assert!(!rebuilt.is_user_error);
}
