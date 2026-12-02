use std::collections::HashMap;
use std::time::{Duration, Instant};

use reqwest::header::{HeaderName, HeaderValue};
use reqwest::Method;
use serde_json::{json, Map, Value};
use uuid::Uuid;

use crate::email::service::send_transactional_email_with_from;
use crate::email::templates::RenderedEmail;
use crate::query::entry::workspace_cache::{cached_workspace, CachedWorkspace};
use crate::query::runner::{
    create_one_with_snapshot, find_many, run_mutation_one, FilteredMutationKind, FindManyArgs,
    RunnerSchema,
};
use crate::secure_http::client::SecureHttpClient;
use crate::secure_http::error::{OutboundRequestContext, OutboundRequestSource};
use crate::state::AppState;
use crate::workflow::filter::{evaluate_step_filters, StepFilter, StepFilterGroup};
use crate::workflow::runner::execute::{StepActionRunner, StepRunFuture};
use crate::workflow::runner::machine::{ActionOutput, RunMachine};
use crate::workflow::runner::state::build_iterator_reset_patch;

use super::action_type::{step_id_of, step_type_of, WorkflowActionType};
use super::email_document::email_document_to_plain_text;
use super::email_document::get_full_html_email_if_whole_body;
use super::exec::{
    build_email_step_log, build_http_request_step_log, delay_action_output, email_action_output,
    email_plan, empty_action_output, find_records_output, form_action_output, http_action_output,
    http_failure_error, http_request_plan, if_else_action_output, iterator_action_output,
    parse_comma_separated_emails, recipients_error, record_mutation_output, record_request,
    run_context, unsupported_action, EmailPlan, EmailToolOutput, HttpToolOutput, RecordRequest,
    NO_RECIPIENTS_SPECIFIED, NO_VALID_RECIPIENTS_SPECIFIED,
};

pub const WORKFLOW_ACTION_UNAVAILABLE: &str = "action execution is not available in this build";

pub struct LiveStepRunner {
    state: AppState,
    workspace_id: Uuid,
    run_id: Uuid,
    workspace_member_id: Option<Uuid>,
    user_id: Option<Uuid>,
}

impl LiveStepRunner {
    pub fn new(
        state: AppState,
        workspace_id: Uuid,
        run_id: Uuid,
        workspace_member_id: Option<Uuid>,
        user_id: Option<Uuid>,
    ) -> Self {
        Self {
            state,
            workspace_id,
            run_id,
            workspace_member_id,
            user_id,
        }
    }

    async fn cached(&self) -> Result<std::sync::Arc<CachedWorkspace>, String> {
        cached_workspace(&self.state, self.workspace_id)
            .await
            .map_err(|error| error.message)
    }

    fn schema_of(cached: &CachedWorkspace, workspace_member_id: Option<Uuid>) -> RunnerSchema {
        RunnerSchema::from_blueprint(cached.blueprint(), None, false, workspace_member_id)
    }

    fn field_names(cached: &CachedWorkspace, object_name: &str) -> HashMap<String, String> {
        let maps = cached.maps();
        let Some(object) = maps
            .object_metadata_maps
            .by_universal_identifier
            .values()
            .find(|object| {
                object.name_singular == object_name || object.name_plural == object_name
            })
        else {
            return HashMap::new();
        };

        maps.field_metadata_maps
            .by_universal_identifier
            .values()
            .filter(|field| field.object_metadata_id == object.id)
            .map(|field| (field.id.to_string(), field.name.clone()))
            .collect()
    }

    async fn run_record(
        &self,
        kind: WorkflowActionType,
        step: &Value,
        context: &Value,
    ) -> ActionOutput {
        let Ok(cached) = self.cached().await else {
            return ActionOutput::system_failure("Workspace metadata could not be loaded");
        };
        let requested = match kind {
            WorkflowActionType::CreateRecord
            | WorkflowActionType::UpdateRecord
            | WorkflowActionType::UpsertRecord
            | WorkflowActionType::DeleteRecord
            | WorkflowActionType::FindRecords => object_name_of(step, context),
            _ => None,
        };
        let field_names = match requested.as_deref() {
            Some(name) => Self::field_names(&cached, name),
            None => HashMap::new(),
        };
        let request = match record_request(kind, step, context, &field_names) {
            Ok(request) => request,
            Err(error) => return ActionOutput::user_failure(error.message),
        };
        let schema = Self::schema_of(&cached, self.workspace_member_id);
        let pool = &self.state.core_pool;

        match request {
            RecordRequest::Find {
                object_name,
                filter,
                order_by,
                limit,
                offset,
            } => {
                let args = FindManyArgs {
                    filter,
                    order_by,
                    first: limit,
                    last: None,
                    after: None,
                    before: None,
                    offset,
                    with_deleted: false,
                    selected_field_names: Vec::new(),
                    skip_channel_visibility: false,
                    should_bypass_query_max_records: false,
                };

                match find_many(pool, &schema, &object_name, &args, true, &[]).await {
                    Ok(page) => find_records_output(page.records, page.total_count.unwrap_or(0)),
                    Err(error) => ActionOutput::system_failure(error.message().to_string()),
                }
            }
            RecordRequest::Create {
                object_name,
                record,
            } => match create_one_with_snapshot(
                pool,
                &schema,
                &object_name,
                record,
                false,
                false,
                None,
            )
            .await
            {
                Ok(created) => record_mutation_output(created),
                Err(error) => ActionOutput::system_failure(error.message().to_string()),
            },
            RecordRequest::Upsert {
                object_name,
                record,
            } => match create_one_with_snapshot(
                pool,
                &schema,
                &object_name,
                record,
                true,
                false,
                None,
            )
            .await
            {
                Ok(upserted) => record_mutation_output(upserted),
                Err(error) => ActionOutput::system_failure(error.message().to_string()),
            },
            RecordRequest::Update {
                object_name,
                record_id,
                record,
                fields_to_update,
            } => {
                let columns = match fields_to_update {
                    Some(columns) if !columns.is_empty() => columns,
                    _ => {
                        let mut columns = record.keys().cloned().collect::<Vec<String>>();
                        columns.push(String::from("id"));
                        columns
                    }
                };

                match run_mutation_one(
                    pool,
                    &schema,
                    &object_name,
                    FilteredMutationKind::Update,
                    Some(json!({ "id": { "eq": record_id } })),
                    Some(Value::Object(record)),
                    None,
                    false,
                    columns,
                )
                .await
                {
                    Ok(updated) => record_mutation_output(updated),
                    Err(error) => ActionOutput::system_failure(error.message().to_string()),
                }
            }
            RecordRequest::Delete {
                object_name,
                record_id,
            } => {
                match run_mutation_one(
                    pool,
                    &schema,
                    &object_name,
                    FilteredMutationKind::SoftDelete,
                    Some(json!({ "id": { "eq": record_id } })),
                    None,
                    None,
                    false,
                    vec![String::from("id")],
                )
                .await
                {
                    Ok(deleted) => record_mutation_output(deleted),
                    Err(error) => ActionOutput::system_failure(error.message().to_string()),
                }
            }
        }
    }

    async fn run_http(&self, step: &Value, context: &Value) -> ActionOutput {
        let plan = match http_request_plan(step, context) {
            Ok(plan) => plan,
            Err(error) => return ActionOutput::user_failure(error.message),
        };
        let client = match SecureHttpClient::shared() {
            Ok(client) => client,
            Err(error) => return ActionOutput::system_failure(error.to_string()),
        };
        let method = Method::from_bytes(plan.method.as_bytes()).unwrap_or(Method::GET);
        let mut request = client.request(method, &plan.url);

        if let Some(headers) = plan.headers.as_object() {
            for (name, value) in headers {
                let Ok(header_name) = HeaderName::from_bytes(name.as_bytes()) else {
                    continue;
                };
                let text = match value {
                    Value::String(text) => text.clone(),
                    other => other.to_string(),
                };
                let Ok(header_value) = HeaderValue::from_str(&text) else {
                    continue;
                };
                request = request.typed_header(header_name, header_value);
            }
        }

        if let Some(body) = &plan.body {
            let text = match body {
                Value::String(text) => text.clone(),
                other => other.to_string(),
            };
            request = request
                .typed_header(
                    HeaderName::from_static("content-type"),
                    HeaderValue::from_static("application/json"),
                )
                .body(text);
        }

        let started = Instant::now();
        let outcome = request
            .send_with_context(&OutboundRequestContext {
                workspace_id: self.workspace_id.to_string(),
                source: OutboundRequestSource::WorkflowHttp,
                user_id: self.user_id.map(|id| id.to_string()),
                user_workspace_id: None,
                workspace_member_id: self.workspace_member_id.map(|id| id.to_string()),
                workflow_run_id: Some(self.run_id.to_string()),
                workflow_step_id: Some(step_id_of(step).to_string()),
            })
            .await;
        let duration_ms = started.elapsed().as_millis() as i64;

        let output = match outcome {
            Ok(response) => {
                let status = response.status().as_u16() as i64;
                let status_text = response
                    .status()
                    .canonical_reason()
                    .map(str::to_string)
                    .or_else(|| Some(response.status().to_string()));
                let headers = Value::Object(
                    response
                        .headers()
                        .iter()
                        .map(|(name, value)| {
                            (
                                name.as_str().to_string(),
                                Value::String(value.to_str().unwrap_or_default().to_string()),
                            )
                        })
                        .collect::<Map<String, Value>>(),
                );
                let text = response.text().await.unwrap_or_default();
                let parsed: Value = serde_json::from_str(&text).unwrap_or(Value::String(text));
                let success = (200..300).contains(&status);

                HttpToolOutput {
                    success,
                    result: Some(parsed.clone()),
                    error: (!success).then(|| http_failure_error(Some(&parsed))),
                    status: Some(status),
                    status_text,
                    headers: Some(headers),
                }
            }
            Err(error) => HttpToolOutput {
                success: false,
                result: None,
                error: Some(Value::String(error.to_string())),
                status: None,
                status_text: None,
                headers: None,
            },
        };
        let mut action_output = http_action_output(&output);

        action_output.step_log = Some(build_http_request_step_log(&plan, &output, duration_ms));
        action_output
    }

    async fn run_email(
        &self,
        kind: WorkflowActionType,
        step: &Value,
        context: &Value,
    ) -> ActionOutput {
        let plan = match email_plan(kind, step, context) {
            Ok(plan) => plan,
            Err(error) => return ActionOutput::user_failure(error.message),
        };
        let started = Instant::now();
        let to = parse_comma_separated_emails(plan.to.as_deref());
        let cc = parse_comma_separated_emails(plan.cc.as_deref());
        let bcc = parse_comma_separated_emails(plan.bcc.as_deref());
        let output =
            match email_recipients_error(&plan, &to).or_else(|| recipients_error(&to, &cc, &bcc)) {
                Some(error) => EmailToolOutput {
                    success: false,
                    result: None,
                    error: Some(error),
                },
                None => {
                    let document = serde_json::from_str::<Value>(&plan.body).unwrap_or(Value::Null);
                    let plain_text = email_document_to_plain_text(&document);
                    let rendered = RenderedEmail {
                        html: get_full_html_email_if_whole_body(&document)
                            .unwrap_or_else(|| plain_text.clone()),
                        text: plain_text,
                    };

                    match send_transactional_email_with_from(
                        plan.from_handle.as_deref(),
                        to.join(", ").as_str(),
                        &plan.subject,
                        &rendered,
                    )
                    .await
                    {
                        Ok(()) => EmailToolOutput {
                            success: true,
                            result: Some(json!({
                                "recipients": to,
                                "ccRecipients": cc,
                                "bccRecipients": bcc,
                                "subject": plan.subject.clone(),
                                "sanitizedHtmlBody": rendered.html,
                                "plainTextBody": rendered.text,
                                "attachmentCount": plan.files.len(),
                            })),
                            error: None,
                        },
                        Err(error) => EmailToolOutput {
                            success: false,
                            result: None,
                            error: Some(error.to_string()),
                        },
                    }
                }
            };
        let duration_ms = started.elapsed().as_millis() as i64;
        let mut action_output = email_action_output(&output);

        action_output.step_log = Some(build_email_step_log(&plan, &output, duration_ms));
        action_output
    }

    fn run_filter(&self, step: &Value, context: &Value) -> ActionOutput {
        let input = crate::workflow::actions::exec::resolve_step_input(step, context);
        let filters = read_typed::<StepFilter>(input.get("stepFilters"));
        let groups = read_typed::<StepFilterGroup>(input.get("stepFilterGroups"));

        match evaluate_step_filters(&filters, &groups, context) {
            Ok(matches) => super::exec::filter_action_output(matches),
            Err(error) => ActionOutput::user_failure(error.message),
        }
    }

    fn run_if_else(&self, step: &Value, context: &Value) -> ActionOutput {
        let input = crate::workflow::actions::exec::resolve_step_input(step, context);
        let filters = read_typed::<StepFilter>(input.get("stepFilters"));
        let groups = read_typed::<StepFilterGroup>(input.get("stepFilterGroups"));
        let branches = input
            .get("branches")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();

        for branch in branches {
            let Some(branch_id) = branch.get("id").and_then(Value::as_str) else {
                continue;
            };
            let group_id = branch.get("filterGroupId").and_then(Value::as_str);
            let scoped = branch_groups(group_id, &groups);
            let scoped_filters = branch_filters(group_id, &filters, &scoped);

            let matched = match evaluate_step_filters(&scoped_filters, &scoped, context) {
                Ok(result) => result,
                Err(error) => return ActionOutput::user_failure(error.message),
            };

            if matched {
                return if_else_action_output(Some(branch_id.to_string()));
            }
        }

        if_else_action_output(None)
    }

    fn run_iterator(&self, step: &Value, context: &Value, machine: &RunMachine) -> ActionOutput {
        let input = crate::workflow::actions::exec::resolve_step_input(step, context);
        let items = match input.get("items") {
            Some(Value::Array(items)) => items.clone(),
            Some(Value::String(raw)) => serde_json::from_str::<Value>(raw)
                .ok()
                .and_then(|value| value.as_array().cloned())
                .unwrap_or_default(),
            _ => Vec::new(),
        };
        let infos = machine.step_infos();
        let step_id = step_id_of(step);
        let previous = infos
            .get(step_id)
            .and_then(|info| info.get("result"))
            .and_then(|result| result.get("currentItemIndex"))
            .and_then(Value::as_i64)
            .unwrap_or(-1);
        let next_index = previous + 1;

        if next_index >= items.len() as i64 {
            let mut output = iterator_action_output(next_index, Value::Null, true);
            output.step_infos_patch = Some(build_iterator_reset_patch(
                step,
                &machine.steps(),
                &infos,
                true,
            ));

            return output;
        }

        let item = items[next_index as usize].clone();
        let mut output =
            iterator_action_output(next_index, item, next_index + 1 >= items.len() as i64);
        output.step_infos_patch = Some(build_iterator_reset_patch(
            step,
            &machine.steps(),
            &infos,
            next_index + 1 >= items.len() as i64,
        ));
        output
    }

    fn run_delay(step: &Value, context: &Value) -> ActionOutput {
        let input = crate::workflow::actions::exec::resolve_step_input(step, context);

        if let Some(raw) = input.get("scheduledDateTime").and_then(Value::as_str) {
            if let Ok(parsed) = chrono::DateTime::parse_from_rfc3339(raw) {
                return delay_action_output(parsed.timestamp_millis());
            }
        }

        let duration = input.get("duration");
        let seconds = |key: &str| {
            duration
                .and_then(|value| value.get(key))
                .and_then(Value::as_i64)
                .unwrap_or(0)
        };
        let total_ms = (seconds("days") * 86_400
            + seconds("hours") * 3_600
            + seconds("minutes") * 60
            + seconds("seconds"))
            * 1_000;

        delay_action_output(
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or(Duration::from_secs(0))
                .as_millis() as i64
                + total_ms,
        )
    }
}

fn object_name_of(step: &Value, context: &Value) -> Option<String> {
    let input = crate::workflow::actions::exec::resolve_step_input(step, context);

    input
        .get("objectName")
        .and_then(Value::as_str)
        .map(str::to_string)
}

fn email_recipients_error(plan: &EmailPlan, to: &[String]) -> Option<String> {
    match plan.to.as_deref() {
        None => Some(NO_RECIPIENTS_SPECIFIED.to_string()),
        Some(raw) if raw.trim().is_empty() => Some(NO_RECIPIENTS_SPECIFIED.to_string()),
        Some(_) if to.is_empty() => Some(NO_VALID_RECIPIENTS_SPECIFIED.to_string()),
        Some(_) => None,
    }
}

fn read_typed<T: serde::de::DeserializeOwned>(value: Option<&Value>) -> Vec<T> {
    value
        .and_then(|value| serde_json::from_value::<Vec<T>>(value.clone()).ok())
        .unwrap_or_default()
}

fn branch_groups(group_id: Option<&str>, groups: &[StepFilterGroup]) -> Vec<StepFilterGroup> {
    let Some(group_id) = group_id else {
        return groups.to_vec();
    };
    let mut included = vec![group_id.to_string()];
    let mut scoped = Vec::new();

    loop {
        let mut added = false;

        for group in groups {
            if group.parent_step_filter_group_id.as_deref() == Some(group_id)
                && !included.contains(&group.id)
            {
                included.push(group.id.clone());
                scoped.push(StepFilterGroup {
                    id: group.id.clone(),
                    parent_step_filter_group_id: group.parent_step_filter_group_id.clone(),
                    logical_operator: group.logical_operator.clone(),
                    position_in_step_filter_group: group.position_in_step_filter_group,
                });
                added = true;
            }
        }

        if !added {
            break;
        }
    }

    let mut roots = groups
        .iter()
        .filter(|group| group.id == group_id)
        .map(|group| StepFilterGroup {
            id: group.id.clone(),
            parent_step_filter_group_id: None,
            logical_operator: group.logical_operator.clone(),
            position_in_step_filter_group: group.position_in_step_filter_group,
        })
        .collect::<Vec<StepFilterGroup>>();

    roots.extend(scoped);
    roots
}

fn branch_filters(
    group_id: Option<&str>,
    filters: &[StepFilter],
    scoped_groups: &[StepFilterGroup],
) -> Vec<StepFilter> {
    let Some(group_id) = group_id else {
        return filters.to_vec();
    };
    let ids = std::iter::once(group_id.to_string())
        .chain(scoped_groups.iter().map(|group| group.id.clone()))
        .collect::<Vec<String>>();

    filters
        .iter()
        .filter(|filter| ids.contains(&filter.step_filter_group_id))
        .cloned()
        .collect()
}

impl StepActionRunner for LiveStepRunner {
    fn run_step<'a>(&'a self, step: &'a Value, machine: &'a RunMachine) -> StepRunFuture<'a> {
        Box::pin(async move {
            let Some(kind) = step_type_of(step) else {
                return ActionOutput::user_failure("Step has no action type");
            };

            let context = run_context(machine);

            match kind {
                WorkflowActionType::CreateRecord
                | WorkflowActionType::UpdateRecord
                | WorkflowActionType::UpsertRecord
                | WorkflowActionType::DeleteRecord
                | WorkflowActionType::FindRecords => self.run_record(kind, step, &context).await,
                WorkflowActionType::HttpRequest => self.run_http(step, &context).await,
                WorkflowActionType::SendEmail | WorkflowActionType::DraftEmail => {
                    self.run_email(kind, step, &context).await
                }
                WorkflowActionType::Filter => self.run_filter(step, &context),
                WorkflowActionType::IfElse => self.run_if_else(step, &context),
                WorkflowActionType::Iterator => self.run_iterator(step, &context, machine),
                WorkflowActionType::Delay => Self::run_delay(step, &context),
                WorkflowActionType::Form => form_action_output(),
                WorkflowActionType::Empty => empty_action_output(),
                other => ActionOutput::system_failure(format!(
                    "{} {WORKFLOW_ACTION_UNAVAILABLE}",
                    unsupported_action(other)
                )),
            }
        })
    }
}
