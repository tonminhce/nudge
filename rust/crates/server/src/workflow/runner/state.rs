use serde_json::{Map, Value};

use super::status::is_terminal_step_status;
use super::status::RUN_STATUS_RUNNING;
use super::status::STEP_STATUS_FAILED;
use super::status::STEP_STATUS_FAILED_SAFELY;
use super::status::STEP_STATUS_NOT_STARTED;
use super::status::STEP_STATUS_PENDING;
use super::status::STEP_STATUS_RUNNING;
use super::status::STEP_STATUS_SKIPPED;
use super::status::STEP_STATUS_STOPPED;
use super::status::STEP_STATUS_SUCCESS;
use crate::workflow::actions::action_type::step_id_of;
use crate::workflow::actions::action_type::step_next_ids_of;
use crate::workflow::actions::action_type::step_settings_of;
use crate::workflow::actions::action_type::step_type_of;
use crate::workflow::actions::action_type::WorkflowActionType;

pub type StepInfos = Map<String, Value>;

pub fn steps_of(state: &Value) -> Vec<Value> {
    state
        .get("flow")
        .and_then(|flow| flow.get("steps"))
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default()
}

pub fn step_infos_of(state: &Value) -> StepInfos {
    state
        .get("stepInfos")
        .and_then(Value::as_object)
        .cloned()
        .unwrap_or_default()
}

pub fn status_of(infos: &StepInfos, step_id: &str) -> Option<&'static str> {
    let raw = infos.get(step_id)?.get("status")?.as_str()?;

    match raw {
        STEP_STATUS_NOT_STARTED => Some(STEP_STATUS_NOT_STARTED),
        STEP_STATUS_RUNNING => Some(STEP_STATUS_RUNNING),
        STEP_STATUS_SUCCESS => Some(STEP_STATUS_SUCCESS),
        STEP_STATUS_STOPPED => Some(STEP_STATUS_STOPPED),
        STEP_STATUS_FAILED => Some(STEP_STATUS_FAILED),
        STEP_STATUS_FAILED_SAFELY => Some(STEP_STATUS_FAILED_SAFELY),
        STEP_STATUS_PENDING => Some(STEP_STATUS_PENDING),
        STEP_STATUS_SKIPPED => Some(STEP_STATUS_SKIPPED),
        _ => None,
    }
}

pub fn has_error(infos: &StepInfos, step_id: &str) -> bool {
    infos
        .get(step_id)
        .and_then(|info| info.get("error"))
        .is_some_and(|error| !error.is_null())
}

pub fn step_has_been_started(infos: &StepInfos, step_id: &str) -> bool {
    status_of(infos, step_id).is_some_and(|status| status != STEP_STATUS_NOT_STARTED)
}

pub fn has_status(infos: &StepInfos, step_id: &str, status: &str) -> bool {
    status_of(infos, step_id) == Some(status)
}

pub fn settings_path<'a>(step: &'a Value, path: &str) -> Option<&'a Value> {
    let mut current = step_settings_of(step);

    for segment in path.split('.') {
        current = current.get(segment)?;
    }

    Some(current)
}

pub fn setting_bool(step: &Value, path: &str) -> bool {
    settings_path(step, path).and_then(Value::as_bool) == Some(true)
}

pub fn is_if_else_step(step: &Value) -> bool {
    step_type_is(step, WorkflowActionType::IfElse)
}

pub fn is_iterator_step(step: &Value) -> bool {
    step_type_is(step, WorkflowActionType::Iterator)
}

pub fn step_type_is(step: &Value, expected: WorkflowActionType) -> bool {
    step_type_of(step) == Some(expected)
}

pub fn branch_next_step_ids(step: &Value) -> Vec<Vec<String>> {
    step_settings_of(step)
        .get("input")
        .and_then(|input| input.get("branches"))
        .and_then(Value::as_array)
        .map(|branches| {
            branches
                .iter()
                .map(|branch| {
                    branch
                        .get("nextStepIds")
                        .and_then(Value::as_array)
                        .map(|ids| {
                            ids.iter()
                                .filter_map(Value::as_str)
                                .map(str::to_string)
                                .collect::<Vec<String>>()
                        })
                        .unwrap_or_default()
                })
                .collect()
        })
        .unwrap_or_default()
}

pub fn is_if_else_branch_target(if_else_step: &Value, step_id: &str) -> bool {
    branch_next_step_ids(if_else_step)
        .into_iter()
        .any(|ids| ids.iter().any(|id| id == step_id))
}

pub fn matching_branch_id(infos: &StepInfos, if_else_step_id: &str) -> Option<String> {
    infos
        .get(if_else_step_id)?
        .get("result")?
        .get("matchingBranchId")?
        .as_str()
        .map(str::to_string)
}

pub fn get_effective_parent_status(
    parent_step: &Value,
    child_step_id: &str,
    infos: &StepInfos,
) -> Option<&'static str> {
    let parent_id = step_id_of(parent_step);
    let parent_status = status_of(infos, parent_id);

    if !is_if_else_step(parent_step) {
        return parent_status;
    }

    if !is_if_else_branch_target(parent_step, child_step_id) {
        return parent_status;
    }

    let Some(branch_id) = matching_branch_id(infos, parent_id) else {
        return parent_status;
    };

    let in_matching_branch = step_settings_of(parent_step)
        .get("input")
        .and_then(|input| input.get("branches"))
        .and_then(Value::as_array)
        .map(|branches| {
            branches.iter().any(|branch| {
                branch.get("id").and_then(Value::as_str) == Some(branch_id.as_str())
                    && branch
                        .get("nextStepIds")
                        .and_then(Value::as_array)
                        .is_some_and(|ids| {
                            ids.iter()
                                .filter_map(Value::as_str)
                                .any(|id| id == child_step_id)
                        })
            })
        })
        .unwrap_or(false);

    if in_matching_branch {
        parent_status
    } else {
        Some(STEP_STATUS_SKIPPED)
    }
}

pub fn iterator_initial_loop_step_ids(step: &Value) -> Vec<String> {
    let Some(raw) = settings_path(step, "input.initialLoopStepIds") else {
        return Vec::new();
    };

    if let Some(text) = raw.as_str() {
        return match serde_json::from_str::<Value>(text) {
            Ok(Value::Array(ids)) => ids
                .iter()
                .filter_map(Value::as_str)
                .map(str::to_string)
                .collect(),
            Ok(Value::String(inner)) => vec![inner],
            _ => Vec::new(),
        };
    }

    raw.as_array()
        .map(|ids| {
            ids.iter()
                .filter_map(Value::as_str)
                .map(str::to_string)
                .collect()
        })
        .unwrap_or_default()
}

pub fn find_parent_steps(step: &Value, steps: &[Value]) -> Vec<Value> {
    let step_id = step_id_of(step);

    steps
        .iter()
        .filter(|candidate| {
            if !candidate.is_object() {
                return false;
            }

            if is_iterator_step(candidate)
                && iterator_initial_loop_step_ids(candidate)
                    .iter()
                    .any(|id| id == step_id)
            {
                return false;
            }

            if step_next_ids_of(candidate).iter().any(|id| id == step_id) {
                return true;
            }

            is_if_else_step(candidate) && is_if_else_branch_target(candidate, step_id)
        })
        .cloned()
        .collect()
}

pub fn find_child_step_ids(step: &Value) -> Vec<String> {
    let ids = if is_if_else_step(step) {
        branch_next_step_ids(step).into_iter().flatten().collect()
    } else {
        step_next_ids_of(step)
    };

    dedupe(ids)
}

pub fn step_should_continue_on_failure(step: &Value) -> bool {
    !is_if_else_step(step) && setting_bool(step, "errorHandlingOptions.continueOnFailure.value")
}

pub fn step_failed_and_continued(step: &Value, infos: &StepInfos) -> bool {
    let step_id = step_id_of(step);

    has_status(infos, step_id, STEP_STATUS_FAILED_SAFELY)
        && has_error(infos, step_id)
        && step_should_continue_on_failure(step)
}

pub fn get_step_configured_retry_count(step: &Value) -> u32 {
    let value = match settings_path(step, "errorHandlingOptions.retryOnFailure.value") {
        Some(Value::Number(number)) => number.as_f64(),
        Some(Value::String(text)) => text.trim().parse::<f64>().ok(),
        Some(Value::Bool(true)) => Some(1.0),
        _ => None,
    };

    match value {
        Some(number) if number.fract() == 0.0 && number >= 0.0 => number as u32,
        _ => 0,
    }
}

pub fn get_step_retry_attempt(infos: &StepInfos, step_id: &str) -> u32 {
    let Some(history) = infos
        .get(step_id)
        .and_then(|info| info.get("history"))
        .and_then(Value::as_array)
    else {
        return 0;
    };

    history
        .last()
        .and_then(|entry| entry.get("retryAttempt"))
        .and_then(Value::as_u64)
        .map(|attempt| attempt as u32)
        .unwrap_or(0)
}

pub fn should_execute_child_step(
    parent_steps: &[Value],
    child_step_id: &str,
    infos: &StepInfos,
) -> bool {
    if parent_steps.is_empty() {
        return true;
    }

    let outcomes = parent_steps
        .iter()
        .map(|parent| {
            (
                get_effective_parent_status(parent, child_step_id, infos),
                step_failed_and_continued(parent, infos),
            )
        })
        .collect::<Vec<(Option<&'static str>, bool)>>();

    let has_successful_or_continued = outcomes
        .iter()
        .any(|(status, continued)| *status == Some(STEP_STATUS_SUCCESS) || *continued);
    let all_completed = outcomes.iter().all(|(status, continued)| {
        *status == Some(STEP_STATUS_SUCCESS)
            || *status == Some(STEP_STATUS_STOPPED)
            || *status == Some(STEP_STATUS_SKIPPED)
            || *continued
    });

    has_successful_or_continued && all_completed
}

pub fn get_all_step_ids_in_loop(
    iterator_step_id: &str,
    initial_loop_step_ids: &[String],
    steps: &[Value],
) -> Vec<String> {
    let mut visited = Vec::<String>::new();
    let mut loop_ids = Vec::<String>::new();

    traverse_loop_steps(
        iterator_step_id,
        initial_loop_step_ids,
        steps,
        &mut visited,
        &mut loop_ids,
    );

    loop_ids
}

fn traverse_loop_steps(
    iterator_step_id: &str,
    step_ids: &[String],
    steps: &[Value],
    visited: &mut Vec<String>,
    all_step_ids_in_loop: &mut Vec<String>,
) {
    for step_id in step_ids {
        if visited.iter().any(|seen| seen == step_id) || step_id == iterator_step_id {
            continue;
        }

        visited.push(step_id.clone());

        let Some(step) = steps
            .iter()
            .find(|candidate| step_id_of(candidate) == step_id)
        else {
            continue;
        };

        all_step_ids_in_loop.push(step_id.clone());

        if is_iterator_step(step) {
            let nested = iterator_initial_loop_step_ids(step);

            if !nested.is_empty() {
                for nested_id in get_all_step_ids_in_loop(step_id, &nested, steps) {
                    if !all_step_ids_in_loop.contains(&nested_id) {
                        all_step_ids_in_loop.push(nested_id);
                    }
                }
            }
        }

        if is_if_else_step(step) {
            for branch_ids in branch_next_step_ids(step) {
                if !branch_ids.is_empty() {
                    traverse_loop_steps(
                        iterator_step_id,
                        &branch_ids,
                        steps,
                        visited,
                        all_step_ids_in_loop,
                    );
                }
            }
        }

        let next_ids = step_next_ids_of(step);

        if next_ids.is_empty() || next_ids.iter().any(|id| id == iterator_step_id) {
            continue;
        }

        traverse_loop_steps(
            iterator_step_id,
            &next_ids,
            steps,
            visited,
            all_step_ids_in_loop,
        );
    }
}

pub fn should_execute_iterator_step(step: &Value, steps: &[Value], infos: &StepInfos) -> bool {
    let all_parent_steps = find_parent_steps(step, steps);
    let step_id = step_id_of(step);
    let initial = iterator_initial_loop_step_ids(step);
    let loop_ids = get_all_step_ids_in_loop(step_id, &initial, steps);
    let external_parents = outside_loop(&all_parent_steps, &loop_ids);
    let started = step_has_been_started(infos, step_id);
    let steps_to_check: Vec<Value> = if started {
        all_parent_steps
    } else {
        external_parents
    };

    if started && setting_bool(step, "input.shouldContinueOnIterationFailure") {
        let has_failure_from_own_loop = loop_ids.iter().any(|loop_id| {
            has_status(infos, loop_id, STEP_STATUS_FAILED_SAFELY) && has_error(infos, loop_id)
        });

        if has_failure_from_own_loop {
            return steps_to_check.iter().all(|parent| {
                get_effective_parent_status(parent, step_id, infos)
                    .is_some_and(is_terminal_step_status)
            });
        }
    }

    should_execute_child_step(&steps_to_check, step_id, infos)
}

pub fn should_skip_iterator_step_execution(
    step: &Value,
    steps: &[Value],
    infos: &StepInfos,
) -> bool {
    let all_parent_steps = find_parent_steps(step, steps);
    let step_id = step_id_of(step);
    let initial = iterator_initial_loop_step_ids(step);
    let loop_ids = if settings_path(step, "input.initialLoopStepIds").is_some() {
        get_all_step_ids_in_loop(step_id, &initial, steps)
    } else {
        Vec::new()
    };
    let parent_steps = outside_loop(&all_parent_steps, &loop_ids);

    if step_has_been_started(infos, step_id) || parent_steps.is_empty() {
        return false;
    }

    parent_steps.iter().all(|parent| {
        matches!(
            get_effective_parent_status(parent, step_id, infos),
            Some(STEP_STATUS_SKIPPED) | Some(STEP_STATUS_STOPPED) | Some(STEP_STATUS_FAILED_SAFELY)
        )
    })
}

pub fn should_fail_safely_iterator_step(step: &Value, steps: &[Value], infos: &StepInfos) -> bool {
    let all_parent_steps = find_parent_steps(step, steps);
    let step_id = step_id_of(step);
    let initial = iterator_initial_loop_step_ids(step);
    let loop_ids = if settings_path(step, "input.initialLoopStepIds").is_some() {
        get_all_step_ids_in_loop(step_id, &initial, steps)
    } else {
        Vec::new()
    };
    let external_parents = outside_loop(&all_parent_steps, &loop_ids);

    if !step_has_been_started(infos, step_id) {
        if external_parents.is_empty() {
            return false;
        }

        let statuses = external_parents
            .iter()
            .map(|parent| get_effective_parent_status(parent, step_id, infos))
            .collect::<Vec<Option<&'static str>>>();
        let all_terminal = statuses
            .iter()
            .all(|status| status.is_some_and(is_terminal_step_status));
        let has_failed_safely = statuses
            .iter()
            .any(|status| *status == Some(STEP_STATUS_FAILED_SAFELY));

        return all_terminal && has_failed_safely;
    }

    if has_status(infos, step_id, STEP_STATUS_FAILED_SAFELY) {
        return false;
    }

    let statuses = all_parent_steps
        .iter()
        .map(|parent| get_effective_parent_status(parent, step_id, infos))
        .collect::<Vec<Option<&'static str>>>();

    if !statuses
        .iter()
        .all(|status| status.is_some_and(is_terminal_step_status))
    {
        return false;
    }

    if !statuses
        .iter()
        .any(|status| *status == Some(STEP_STATUS_FAILED_SAFELY))
    {
        return false;
    }

    if setting_bool(step, "input.shouldContinueOnIterationFailure") {
        let has_failure_from_own_loop = loop_ids.iter().any(|loop_id| {
            has_status(infos, loop_id, STEP_STATUS_FAILED_SAFELY) && has_error(infos, loop_id)
        });

        if has_failure_from_own_loop {
            return false;
        }
    }

    true
}

pub fn should_execute_step(
    step: &Value,
    steps: &[Value],
    infos: &StepInfos,
    workflow_run_status: &str,
) -> bool {
    if workflow_run_status != RUN_STATUS_RUNNING {
        return false;
    }

    let step_id = step_id_of(step);

    if is_iterator_step(step) {
        return should_execute_iterator_step(step, steps, infos);
    }

    if step_has_been_started(infos, step_id) {
        return false;
    }

    let parent_steps = find_parent_steps(step, steps);

    should_execute_child_step(&parent_steps, step_id, infos)
}

pub fn should_skip_step_execution(step: &Value, steps: &[Value], infos: &StepInfos) -> bool {
    if is_iterator_step(step) {
        return should_skip_iterator_step_execution(step, steps, infos);
    }

    let parent_steps = find_parent_steps(step, steps);

    if parent_steps.is_empty() {
        return false;
    }

    let step_id = step_id_of(step);

    parent_steps.iter().all(|parent| {
        if step_failed_and_continued(parent, infos) {
            return false;
        }

        matches!(
            get_effective_parent_status(parent, step_id, infos),
            Some(STEP_STATUS_SKIPPED) | Some(STEP_STATUS_STOPPED) | Some(STEP_STATUS_FAILED_SAFELY)
        )
    })
}

pub fn should_fail_safely(step: &Value, steps: &[Value], infos: &StepInfos) -> bool {
    if is_iterator_step(step) {
        return should_fail_safely_iterator_step(step, steps, infos);
    }

    let parent_steps = find_parent_steps(step, steps);

    if parent_steps.is_empty() {
        return false;
    }

    let step_id = step_id_of(step);
    let outcomes = parent_steps
        .iter()
        .map(|parent| {
            (
                get_effective_parent_status(parent, step_id, infos),
                step_failed_and_continued(parent, infos),
            )
        })
        .collect::<Vec<(Option<&'static str>, bool)>>();
    let all_terminal = outcomes
        .iter()
        .all(|(status, _)| status.is_some_and(is_terminal_step_status));
    let has_failed_safely_parent = outcomes
        .iter()
        .any(|(status, continued)| *status == Some(STEP_STATUS_FAILED_SAFELY) && !*continued);

    all_terminal && has_failed_safely_parent
}

pub fn workflow_should_fail(infos: &StepInfos, steps: &[Value]) -> bool {
    steps
        .iter()
        .any(|step| has_status(infos, step_id_of(step), STEP_STATUS_FAILED))
}

pub fn workflow_has_running_steps(infos: &StepInfos, steps: &[Value]) -> bool {
    steps
        .iter()
        .any(|step| has_status(infos, step_id_of(step), STEP_STATUS_RUNNING))
}

pub fn workflow_should_keep_running(infos: &StepInfos, steps: &[Value]) -> bool {
    let running_or_pending = steps.iter().any(|step| {
        matches!(
            status_of(infos, step_id_of(step)),
            Some(STEP_STATUS_PENDING) | Some(STEP_STATUS_RUNNING)
        )
    });

    if running_or_pending {
        return true;
    }

    steps.iter().any(|step| {
        let step_id = step_id_of(step);
        let Some(status) = status_of(infos, step_id) else {
            return false;
        };

        if !is_terminal_step_status(status) {
            return false;
        }

        find_child_step_ids(step).into_iter().any(|child_id| {
            if !has_status(infos, &child_id, STEP_STATUS_NOT_STARTED) {
                return false;
            }

            let Some(child_step) = steps
                .iter()
                .find(|candidate| step_id_of(candidate) == child_id.as_str())
            else {
                return false;
            };

            should_execute_step(child_step, steps, infos, RUN_STATUS_RUNNING)
                || should_skip_step_execution(child_step, steps, infos)
                || should_fail_safely(child_step, steps, infos)
        })
    })
}

pub fn get_runnable_step_ids(steps: &[Value], infos: &StepInfos) -> Vec<String> {
    let mut loop_interior = Vec::<String>::new();

    for step in steps {
        if !is_iterator_step(step) {
            continue;
        }

        let initial = iterator_initial_loop_step_ids(step);

        for loop_id in get_all_step_ids_in_loop(step_id_of(step), &initial, steps) {
            if !loop_interior.contains(&loop_id) {
                loop_interior.push(loop_id);
            }
        }
    }

    steps
        .iter()
        .filter(|step| !loop_interior.iter().any(|id| id == step_id_of(step)))
        .filter(|step| should_execute_step(step, steps, infos, RUN_STATUS_RUNNING))
        .map(|step| step_id_of(step).to_string())
        .collect()
}

pub fn find_enclosing_iterator_with_continue_on_failure(
    failed_step_id: &str,
    steps: &[Value],
) -> Option<Value> {
    let mut candidates = steps
        .iter()
        .filter(|step| is_iterator_step(step))
        .filter(|step| {
            let initial = iterator_initial_loop_step_ids(step);

            !initial.is_empty()
        })
        .map(|step| {
            let loop_ids = get_all_step_ids_in_loop(
                step_id_of(step),
                &iterator_initial_loop_step_ids(step),
                steps,
            );

            (step.clone(), loop_ids)
        })
        .filter(|(_, loop_ids)| loop_ids.iter().any(|id| id == failed_step_id))
        .collect::<Vec<(Value, Vec<String>)>>();

    candidates.sort_by_key(|(_, loop_ids)| loop_ids.len());

    candidates
        .into_iter()
        .find(|(step, _)| setting_bool(step, "input.shouldContinueOnIterationFailure"))
        .map(|(step, _)| step)
}

pub fn build_step_infos_reset(step_ids: &[String], infos: &StepInfos) -> StepInfos {
    let mut reset = Map::new();

    for step_id in step_ids {
        let Some(step_info) = infos.get(step_id).and_then(Value::as_object) else {
            continue;
        };

        let mut history = step_info
            .get("history")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();

        history.push(json_history_entry(step_info));

        let mut next = Map::new();

        next.insert(
            String::from("status"),
            Value::String(STEP_STATUS_NOT_STARTED.into()),
        );
        next.insert(String::from("result"), Value::Null);
        next.insert(String::from("error"), Value::Null);
        next.insert(String::from("history"), Value::Array(history));

        reset.insert(step_id.clone(), Value::Object(next));
    }

    reset
}

pub fn build_iterator_reset_patch(
    iterator_step: &Value,
    steps: &[Value],
    infos: &StepInfos,
    has_processed_all_items: bool,
) -> StepInfos {
    let iterator_step_id = step_id_of(iterator_step);
    let mut patch = StepInfos::new();

    if !has_processed_all_items {
        let initial = iterator_initial_loop_step_ids(iterator_step);
        let loop_ids = get_all_step_ids_in_loop(iterator_step_id, &initial, steps);

        patch = build_step_infos_reset(&loop_ids, infos);
    }

    let Some(existing) = infos.get(iterator_step_id).and_then(Value::as_object) else {
        return patch;
    };

    let mut next = existing.clone();
    let mut history = next
        .get("history")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();

    history.push(json_history_entry(existing));

    next.insert(String::from("result"), Value::Null);
    next.insert(String::from("error"), Value::Null);
    next.insert(String::from("history"), Value::Array(history));
    patch.insert(iterator_step_id.to_string(), Value::Object(next));

    patch
}

fn json_history_entry(step_info: &Map<String, Value>) -> Value {
    let mut entry = Map::new();

    if let Some(result) = step_info.get("result") {
        entry.insert(String::from("result"), result.clone());
    }

    if let Some(error) = step_info.get("error") {
        entry.insert(String::from("error"), error.clone());
    }

    if let Some(status) = step_info.get("status") {
        entry.insert(String::from("status"), status.clone());
    }

    Value::Object(entry)
}

pub fn apply_step_info(infos: &mut StepInfos, step_id: &str, patch: &Value) {
    let mut merged = infos
        .get(step_id)
        .and_then(Value::as_object)
        .cloned()
        .unwrap_or_default();
    let Some(patch) = patch.as_object() else {
        return;
    };

    for key in ["result", "error", "wait"] {
        merged.remove(key);

        if let Some(value) = patch.get(key) {
            merged.insert(key.to_string(), value.clone());
        }
    }

    for (key, value) in patch {
        if matches!(key.as_str(), "result" | "error" | "wait" | "status") {
            continue;
        }

        merged.insert(key.clone(), value.clone());
    }

    if let Some(status) = patch.get("status") {
        merged.insert(String::from("status"), status.clone());
    }

    infos.insert(step_id.to_string(), Value::Object(merged));
}

pub fn merge_step_infos(infos: &mut StepInfos, patch: &StepInfos) {
    for (step_id, value) in patch {
        let Some(patch_info) = value.as_object() else {
            infos.insert(step_id.clone(), value.clone());
            continue;
        };

        let mut merged = infos
            .get(step_id.as_str())
            .and_then(Value::as_object)
            .cloned()
            .unwrap_or_default();

        for (key, patch_value) in patch_info {
            if patch_value.is_null() {
                merged.remove(key);
                continue;
            }

            merged.insert(key.clone(), patch_value.clone());
        }

        infos.insert(step_id.clone(), Value::Object(merged));
    }
}

pub fn move_step_to_retry(infos: &mut StepInfos, step_id: &str, error: &str) {
    let mut current = infos
        .get(step_id)
        .and_then(Value::as_object)
        .cloned()
        .unwrap_or_default();
    let attempt = get_step_retry_attempt(infos, step_id);
    let mut history = current
        .get("history")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    let mut entry = Map::new();

    entry.insert(
        String::from("status"),
        Value::String(STEP_STATUS_FAILED.into()),
    );
    entry.insert(String::from("error"), Value::String(error.to_string()));
    entry.insert(
        String::from("retryAttempt"),
        Value::from(u64::from(attempt) + 1),
    );
    history.push(Value::Object(entry));

    current.insert(
        String::from("status"),
        Value::String(STEP_STATUS_PENDING.into()),
    );
    current.insert(String::from("error"), Value::String(error.to_string()));
    current.insert(String::from("history"), Value::Array(history));

    infos.insert(step_id.to_string(), Value::Object(current));
}

pub fn mark_running_steps_as_failed(infos: &StepInfos) -> StepInfos {
    let mut updated = infos.clone();

    for value in updated.values_mut() {
        let Some(info) = value.as_object() else {
            continue;
        };

        if info.get("status").and_then(Value::as_str) != Some(STEP_STATUS_RUNNING) {
            continue;
        }

        let mut next = info.clone();

        next.insert(
            String::from("status"),
            Value::String(STEP_STATUS_FAILED.into()),
        );

        *value = Value::Object(next);
    }

    updated
}

pub fn stop_all_iterator_step_infos(step_ids: &[String], infos: &StepInfos) -> StepInfos {
    let mut stopped = Map::new();

    for step_id in step_ids {
        if has_status(infos, step_id, STEP_STATUS_RUNNING) {
            stopped.insert(
                step_id.clone(),
                Map::from_iter([(
                    String::from("status"),
                    Value::String(STEP_STATUS_STOPPED.to_string()),
                )])
                .into(),
            );
        }
    }

    stopped
}

pub fn set_all_iterators_step_infos_as_stopped(steps: &[Value], infos: &StepInfos) -> StepInfos {
    let running_iterators = steps
        .iter()
        .filter(|step| is_iterator_step(step))
        .map(|step| step_id_of(step).to_string())
        .filter(|id| has_status(infos, id, STEP_STATUS_RUNNING))
        .collect::<Vec<String>>();

    stop_all_iterator_step_infos(&running_iterators, infos)
}

fn outside_loop(parents: &[Value], loop_ids: &[String]) -> Vec<Value> {
    parents
        .iter()
        .filter(|parent| !loop_ids.iter().any(|id| id == step_id_of(parent)))
        .cloned()
        .collect()
}

fn dedupe(ids: Vec<String>) -> Vec<String> {
    let mut unique = Vec::<String>::new();

    for id in ids {
        if !unique.contains(&id) {
            unique.push(id);
        }
    }

    unique
}
