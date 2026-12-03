use std::collections::HashMap;
use std::time::Instant;

use chrono::Utc;
use rand::Rng;
use reqwest::header::{HeaderName, HeaderValue};
use reqwest::Method;
use serde_json::{json, Map, Value};
use uuid::Uuid;

use crate::email::service::send_transactional_email_with_from;
use crate::email::templates::RenderedEmail;
use crate::query::entry::workspace_cache::{cached_workspace, CachedWorkspace};
use crate::query::runner::{
    create_one_with_snapshot, find_many, group_by, run_mutation_one, Aggregate,
    FilteredMutationKind, FindManyArgs, GroupByDefinition, RunnerSchema, QUERY_MAX_RECORDS,
};
use crate::secure_http::client::SecureHttpClient;
use crate::secure_http::error::{OutboundRequestContext, OutboundRequestSource};
use crate::state::AppState;
use crate::workflow::filter::{evaluate_step_filters, StepFilter, StepFilterGroup};
use crate::workflow::runner::execute::{StepActionRunner, StepRunFuture};
use crate::workflow::runner::machine::{ActionOutput, RunMachine};
use crate::workflow::runner::state::build_iterator_reset_patch;
use crate::workflow::variable::value::js_to_string;

use super::action_type::{step_id_of, step_type_of, WorkflowActionType};
use super::email_document::email_document_to_plain_text;
use super::email_document::get_full_html_email_if_whole_body;
use super::exec::{
    build_email_step_log, build_http_request_step_log, chat_message_output, chat_message_records,
    chat_thread_id, delay_action_output, email_action_output, email_plan, empty_action_output,
    find_records_output, form_action_output, http_action_output, http_failure_error,
    http_request_plan, if_else_action_output, iterator_action_output, least_loaded_index,
    order_records_by_id, parse_comma_separated_emails, pick_record_plan, recipients_error,
    record_id_text, record_mutation_output, record_request, round_robin_index, run_context,
    send_chat_message_plan, unsupported_action, wait_for_event_action_output, EmailPlan,
    EmailToolOutput, HttpToolOutput, PickRecordLoadBalance, PickRecordPlan, RecordRequest,
    CHAT_AWAITED_TOOL_CALL_MESSAGE, CHAT_METADATA_MESSAGE, LOAD_BALANCED_STRATEGY,
    NO_RECIPIENTS_SPECIFIED, NO_VALID_RECIPIENTS_SPECIFIED, PICK_FAILED_TO_COUNT_MESSAGE,
    PICK_MISSING_LOAD_BALANCE_MESSAGE, PICK_RECORDS_NOT_FOUND_MESSAGE,
    ROUND_ROBIN_CURSOR_KEY_PREFIX, ROUND_ROBIN_CURSOR_TTL_SECONDS, ROUND_ROBIN_STRATEGY,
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
        delay_action_output(step, context, Utc::now().timestamp_millis())
            .unwrap_or_else(|error| ActionOutput::user_failure(error.message))
    }
    fn run_wait_for_event(step: &Value, context: &Value) -> ActionOutput {
        wait_for_event_action_output(step, context, Utc::now().timestamp_millis())
            .unwrap_or_else(|error| ActionOutput::user_failure(error.message))
    }

    async fn counts_by_candidate(
        &self,
        schema: &RunnerSchema,
        load_balance: &PickRecordLoadBalance,
        candidate_ids: &[String],
    ) -> Result<HashMap<String, f64>, String> {
        let object_name = load_balance
            .object_name_singular
            .clone()
            .unwrap_or_default();
        let field_name = load_balance.field_name.clone().unwrap_or_default();
        let definition = GroupByDefinition {
            field_name: field_name.clone(),
            relation_target_field_name: Some(String::from("id")),
            ..Default::default()
        };
        let mut relation_filter = Map::new();

        relation_filter.insert(field_name, json!({ "id": { "in": candidate_ids } }));

        let rows = group_by(
            &self.state.core_pool,
            schema,
            &object_name,
            Some(&Value::Object(relation_filter)),
            false,
            std::slice::from_ref(&definition),
            std::slice::from_ref(&Aggregate::total_count()),
            Some(QUERY_MAX_RECORDS),
            None,
        )
        .await
        .map_err(|_| String::from(PICK_FAILED_TO_COUNT_MESSAGE))?;

        let mut counts = HashMap::new();

        for row in rows {
            let Some(dimension) = row
                .group_key
                .as_array()
                .and_then(|keys| keys.first())
                .filter(|dimension| !dimension.is_null())
            else {
                continue;
            };
            let count = row
                .values
                .first()
                .and_then(|(_, value)| value.as_f64())
                .unwrap_or(0.0);

            counts.insert(js_to_string(dimension), count);
        }

        Ok(counts)
    }

    async fn round_robin_cursor(&self, step_id: &str) -> Result<i64, String> {
        let key = format!(
            "{ROUND_ROBIN_CURSOR_KEY_PREFIX}:{}:{step_id}",
            self.workspace_id
        );
        let mut connection = self
            .state
            .redis
            .get_multiplexed_async_connection()
            .await
            .map_err(|error| error.to_string())?;
        let next_cursor = redis::cmd("INCR")
            .arg(&key)
            .query_async::<i64>(&mut connection)
            .await
            .map_err(|error| error.to_string())?;

        redis::cmd("EXPIRE")
            .arg(&key)
            .arg(ROUND_ROBIN_CURSOR_TTL_SECONDS)
            .query_async::<i64>(&mut connection)
            .await
            .map_err(|error| error.to_string())?;

        Ok(next_cursor)
    }

    async fn run_pick_record(&self, step: &Value, context: &Value) -> ActionOutput {
        let request = match pick_record_plan(step, context) {
            Ok(PickRecordPlan::Request(request)) => request,
            Ok(PickRecordPlan::StepError(message)) => return ActionOutput::system_failure(message),
            Err(error) => return ActionOutput::user_failure(error.message),
        };
        let Ok(cached) = self.cached().await else {
            return ActionOutput::system_failure("Workspace metadata could not be loaded");
        };
        let schema = Self::schema_of(&cached, self.workspace_member_id);
        let args = FindManyArgs {
            filter: Some(json!({ "id": { "in": request.record_ids } })),
            order_by: None,
            first: Some(QUERY_MAX_RECORDS),
            last: None,
            after: None,
            before: None,
            offset: None,
            with_deleted: false,
            selected_field_names: Vec::new(),
            skip_channel_visibility: false,
            should_bypass_query_max_records: false,
        };

        let page = match find_many(
            &self.state.core_pool,
            &schema,
            &request.object_name,
            &args,
            true,
            &[],
        )
        .await
        {
            Ok(page) => page,
            Err(error) => return ActionOutput::system_failure(error.message().to_string()),
        };
        let ordered = order_records_by_id(page.records);

        if ordered.is_empty() {
            return ActionOutput::system_failure(PICK_RECORDS_NOT_FOUND_MESSAGE);
        }

        let candidate_ids = ordered.iter().map(record_id_text).collect::<Vec<String>>();

        if request.strategy.as_deref() == Some(LOAD_BALANCED_STRATEGY) {
            let Some(load_balance) = request.load_balance.as_ref() else {
                return ActionOutput::system_failure(PICK_MISSING_LOAD_BALANCE_MESSAGE);
            };

            return match self
                .counts_by_candidate(&schema, load_balance, &candidate_ids)
                .await
            {
                Ok(counts) => {
                    let index = least_loaded_index(&candidate_ids, &counts);

                    ActionOutput::success(ordered[index].clone())
                }
                Err(message) => ActionOutput::system_failure(message),
            };
        }

        let index = if request.strategy.as_deref() == Some(ROUND_ROBIN_STRATEGY) {
            match self.round_robin_cursor(step_id_of(step)).await {
                Ok(cursor) => round_robin_index(cursor, ordered.len()),
                Err(message) => return ActionOutput::system_failure(message),
            }
        } else {
            rand::thread_rng().gen_range(0..ordered.len())
        };

        ActionOutput::success(ordered[index].clone())
    }

    async fn run_send_chat_message(
        &self,
        step: &Value,
        context: &Value,
        machine: &RunMachine,
    ) -> ActionOutput {
        let request = match send_chat_message_plan(
            step,
            context,
            &machine.steps(),
            &self.run_id.hyphenated().to_string(),
        ) {
            Ok(request) => request,
            Err(error) => return ActionOutput::user_failure(error.message),
        };

        if request.tool_call.is_some() {
            return ActionOutput::system_failure(CHAT_AWAITED_TOOL_CALL_MESSAGE);
        }

        let Ok(cached) = self.cached().await else {
            return ActionOutput::system_failure(CHAT_METADATA_MESSAGE);
        };
        let schema = Self::schema_of(&cached, self.workspace_member_id);
        let (thread, message) = chat_message_records(&request);
        let pool = &self.state.core_pool;
        let thread_id = chat_thread_id(&request.thread_key);
        let args = FindManyArgs {
            filter: Some(json!({ "id": { "eq": thread_id.hyphenated().to_string() } })),
            order_by: None,
            first: Some(1),
            last: None,
            after: None,
            before: None,
            offset: None,
            with_deleted: false,
            selected_field_names: Vec::new(),
            skip_channel_visibility: true,
            should_bypass_query_max_records: false,
        };
        let holds_thread = match find_many(pool, &schema, "messageThread", &args, true, &[]).await {
            Ok(page) => !page.records.is_empty(),
            Err(error) => {
                return ActionOutput::system_failure(error.message().to_string());
            }
        };

        if !holds_thread {
            if let Err(error) =
                create_one_with_snapshot(pool, &schema, "messageThread", thread, false, false, None)
                    .await
            {
                return ActionOutput::system_failure(error.message().to_string());
            }
        }

        match create_one_with_snapshot(pool, &schema, "message", message, false, false, None).await
        {
            Ok(_) => chat_message_output(thread_id),
            Err(error) => ActionOutput::system_failure(error.message().to_string()),
        }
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
                WorkflowActionType::WaitForEvent => Self::run_wait_for_event(step, &context),
                WorkflowActionType::PickRecord => self.run_pick_record(step, &context).await,
                WorkflowActionType::SendChatMessage => {
                    self.run_send_chat_message(step, &context, machine).await
                }
                other => ActionOutput::system_failure(format!(
                    "{} {WORKFLOW_ACTION_UNAVAILABLE}",
                    unsupported_action(other)
                )),
            }
        })
    }
}

#[cfg(test)]
mod live_step_db_tests {
    use serde_json::{json, Value};
    use uuid::Uuid;

    use crate::query::runner::test_support::DB_TEST_LOCK;
    use crate::workflow::actions::exec::{
        chat_thread_id, PICK_INVALID_INPUT_MESSAGE, PICK_MISSING_LOAD_BALANCE_MESSAGE,
        PICK_RECORDS_NOT_FOUND_MESSAGE,
    };
    use crate::workflow::runner::execute::StepActionRunner;
    use crate::workflow::runner::machine::RunMachine;
    use crate::workflow::test_support::drop_workflow_workspace;
    use crate::workflow::test_support::insert_company;
    use crate::workflow::test_support::insert_person;
    use crate::workflow::test_support::seeded_workflow_workspace;
    use crate::workflow::test_support::WorkflowWorkspace;

    use super::LiveStepRunner;
    use super::WORKFLOW_ACTION_UNAVAILABLE;

    const FIRST: &str = "01111111-1111-4111-8111-111111111111";
    const SECOND: &str = "02222222-2222-4222-8222-222222222222";
    const THIRD: &str = "03333333-3333-4333-8333-333333333333";
    const ABSENT: &str = "04444444-4444-4444-8444-444444444444";
    const STEP: &str = "pick-1";
    const RECIPIENT: &str = "05555555-5555-4555-8555-555555555555";
    const RUN: &str = "06666666-6666-4666-8666-666666666666";

    fn uuid_of(value: &str) -> Uuid {
        Uuid::parse_str(value).expect("a uuid fixture")
    }

    fn pick_step(input: Value) -> Value {
        json!({
            "id": STEP,
            "name": "Pick a record",
            "type": "PICK_RECORD",
            "valid": true,
            "settings": { "input": input }
        })
    }

    fn chat_step(input: Value) -> Value {
        json!({
            "id": STEP,
            "name": "Send a chat message",
            "type": "SEND_CHAT_MESSAGE",
            "valid": true,
            "settings": { "input": input }
        })
    }

    fn runner_of(workspace: &WorkflowWorkspace) -> LiveStepRunner {
        LiveStepRunner::new(
            workspace.state.clone(),
            workspace.workspace_id(),
            Uuid::new_v4(),
            None,
            None,
        )
    }

    async fn run_pick(workspace: &WorkflowWorkspace, input: Value) -> Value {
        let machine = RunMachine::new("run-1", "RUNNING", json!({}));

        runner_of(workspace)
            .run_step(&pick_step(input), &machine)
            .await
            .result
            .expect("the pick step should return the record it chose")
    }

    #[tokio::test]
    async fn a_live_pick_step_returns_one_of_the_candidate_people() {
        let Some(url) = std::env::var("NUDGE_TEST_DATABASE_URL").ok() else {
            return;
        };
        let _guard = DB_TEST_LOCK.lock().await;
        let workspace = seeded_workflow_workspace(&url)
            .await
            .expect("workflow workspace");

        for id in [FIRST, SECOND, THIRD] {
            insert_person(
                workspace.pool(),
                workspace.schema_name(),
                uuid_of(id),
                "Candidate",
                None,
            )
            .await;
        }

        let mut chosen = Vec::new();

        for _ in 0..40 {
            let record = run_pick(
                &workspace,
                json!({ "objectName": "person", "recordIds": [THIRD, FIRST, SECOND] }),
            )
            .await;
            let id = record
                .get("id")
                .and_then(Value::as_str)
                .expect("the chosen record carries its id");

            assert!(
                [FIRST, SECOND, THIRD].contains(&id),
                "only a candidate can be chosen, got {id}"
            );
            assert_eq!(
                record.get("jobTitle").and_then(Value::as_str),
                Some("Candidate"),
                "the chosen record carries its fields"
            );
            chosen.push(id.to_string());
        }

        let distinct = chosen
            .iter()
            .collect::<std::collections::BTreeSet<&String>>()
            .len();

        assert!(
            distinct > 1,
            "the random strategy spreads the choice over the candidates, measured {chosen:?}"
        );

        drop_workflow_workspace(&workspace).await;
    }

    #[tokio::test]
    async fn a_live_pick_step_reports_candidates_that_are_not_records() {
        let Some(url) = std::env::var("NUDGE_TEST_DATABASE_URL").ok() else {
            return;
        };
        let _guard = DB_TEST_LOCK.lock().await;
        let workspace = seeded_workflow_workspace(&url)
            .await
            .expect("workflow workspace");
        let machine = RunMachine::new("run-1", "RUNNING", json!({}));
        let output = runner_of(&workspace)
            .run_step(
                &pick_step(json!({ "objectName": "person", "recordIds": [ABSENT] })),
                &machine,
            )
            .await;

        assert_eq!(
            output.error.as_deref(),
            Some(PICK_RECORDS_NOT_FOUND_MESSAGE)
        );
        assert!(output.result.is_none());
        assert!(
            !output.is_user_error,
            "the reference retries a missing candidate as a system failure"
        );

        drop_workflow_workspace(&workspace).await;
    }

    #[tokio::test]
    async fn a_live_pick_step_returns_unreadable_input_as_a_retried_step_error() {
        let Some(url) = std::env::var("NUDGE_TEST_DATABASE_URL").ok() else {
            return;
        };
        let _guard = DB_TEST_LOCK.lock().await;
        let workspace = seeded_workflow_workspace(&url)
            .await
            .expect("workflow workspace");
        let machine = RunMachine::new("run-1", "RUNNING", json!({}));
        let output = runner_of(&workspace)
            .run_step(&pick_step(json!({ "recordIds": [FIRST] })), &machine)
            .await;

        assert_eq!(
            output.error.as_deref(),
            Some(PICK_INVALID_INPUT_MESSAGE),
            "the reference returns the error object rather than throwing one"
        );
        assert!(
            !output.is_user_error,
            "a returned error object carries no user-error flag, so the reference retries it"
        );

        drop_workflow_workspace(&workspace).await;
    }

    #[tokio::test]
    async fn a_live_round_robin_pick_walks_the_candidates_in_id_order() {
        let Some(url) = std::env::var("NUDGE_TEST_DATABASE_URL").ok() else {
            return;
        };
        let _guard = DB_TEST_LOCK.lock().await;
        let workspace = seeded_workflow_workspace(&url)
            .await
            .expect("workflow workspace");

        for id in [THIRD, FIRST, SECOND] {
            insert_person(
                workspace.pool(),
                workspace.schema_name(),
                uuid_of(id),
                "Round",
                None,
            )
            .await;
        }

        let mut visited = Vec::new();

        for _ in 0..4 {
            let record = run_pick(
                &workspace,
                json!({
                    "objectName": "person",
                    "strategy": "ROUND_ROBIN",
                    "recordIds": [THIRD, SECOND, FIRST]
                }),
            )
            .await;

            visited.push(
                record
                    .get("id")
                    .and_then(Value::as_str)
                    .expect("a chosen id")
                    .to_string(),
            );
        }

        assert_eq!(
            visited,
            vec![
                String::from(FIRST),
                String::from(SECOND),
                String::from(THIRD),
                String::from(FIRST)
            ],
            "the cursor advances one candidate per run and wraps the ordered list"
        );

        drop_workflow_workspace(&workspace).await;
    }

    #[tokio::test]
    async fn a_live_load_balanced_pick_chooses_the_company_with_the_fewest_people() {
        let Some(url) = std::env::var("NUDGE_TEST_DATABASE_URL").ok() else {
            return;
        };
        let _guard = DB_TEST_LOCK.lock().await;
        let workspace = seeded_workflow_workspace(&url)
            .await
            .expect("workflow workspace");

        for id in [FIRST, SECOND, THIRD] {
            insert_company(
                workspace.pool(),
                workspace.schema_name(),
                uuid_of(id),
                "Company",
            )
            .await;
        }

        insert_person(
            workspace.pool(),
            workspace.schema_name(),
            uuid_of("05555555-5555-4555-8555-555555555555"),
            "One",
            Some(uuid_of(FIRST)),
        )
        .await;
        insert_person(
            workspace.pool(),
            workspace.schema_name(),
            uuid_of("09999999-9999-4999-8999-999999999999"),
            "Two",
            Some(uuid_of(FIRST)),
        )
        .await;
        insert_person(
            workspace.pool(),
            workspace.schema_name(),
            uuid_of("06666666-6666-4666-8666-666666666666"),
            "Three",
            Some(uuid_of(SECOND)),
        )
        .await;
        insert_person(
            workspace.pool(),
            workspace.schema_name(),
            uuid_of("07777777-7777-4777-8777-777777777777"),
            "Four",
            Some(uuid_of(THIRD)),
        )
        .await;

        let record = run_pick(
            &workspace,
            json!({
                "objectName": "company",
                "strategy": "LOAD_BALANCED",
                "recordIds": [THIRD, FIRST, SECOND],
                "loadBalance": { "objectNameSingular": "person", "fieldName": "company" }
            }),
        )
        .await;

        assert_eq!(
            record.get("id").and_then(Value::as_str),
            Some(SECOND),
            "the first ordered company at the lowest count wins the tie with the third"
        );

        drop_workflow_workspace(&workspace).await;
    }

    #[tokio::test]
    async fn a_live_load_balanced_pick_keeps_the_first_candidate_on_a_tie() {
        let Some(url) = std::env::var("NUDGE_TEST_DATABASE_URL").ok() else {
            return;
        };
        let _guard = DB_TEST_LOCK.lock().await;
        let workspace = seeded_workflow_workspace(&url)
            .await
            .expect("workflow workspace");

        for id in [SECOND, THIRD] {
            insert_company(
                workspace.pool(),
                workspace.schema_name(),
                uuid_of(id),
                "Company",
            )
            .await;
        }

        insert_person(
            workspace.pool(),
            workspace.schema_name(),
            uuid_of("08888888-8888-4888-8888-888888888888"),
            "One",
            Some(uuid_of(THIRD)),
        )
        .await;

        let record = run_pick(
            &workspace,
            json!({
                "objectName": "company",
                "strategy": "LOAD_BALANCED",
                "recordIds": [THIRD, SECOND],
                "loadBalance": { "objectNameSingular": "person", "fieldName": "company" }
            }),
        )
        .await;

        assert_eq!(
            record.get("id").and_then(Value::as_str),
            Some(SECOND),
            "a company with no people ties at zero and the ordered list decides"
        );

        drop_workflow_workspace(&workspace).await;
    }

    #[tokio::test]
    async fn a_live_load_balanced_pick_without_configuration_fails_as_a_step_error() {
        let Some(url) = std::env::var("NUDGE_TEST_DATABASE_URL").ok() else {
            return;
        };
        let _guard = DB_TEST_LOCK.lock().await;
        let workspace = seeded_workflow_workspace(&url)
            .await
            .expect("workflow workspace");
        insert_person(
            workspace.pool(),
            workspace.schema_name(),
            uuid_of(FIRST),
            "Candidate",
            None,
        )
        .await;
        let machine = RunMachine::new("run-1", "RUNNING", json!({}));
        let output = runner_of(&workspace)
            .run_step(
                &pick_step(json!({
                    "objectName": "person",
                    "strategy": "LOAD_BALANCED",
                    "recordIds": [FIRST]
                })),
                &machine,
            )
            .await;

        assert_eq!(
            output.error.as_deref(),
            Some(PICK_MISSING_LOAD_BALANCE_MESSAGE)
        );
        assert!(
            !output.is_user_error,
            "the reference retries a missing load balance configuration"
        );

        drop_workflow_workspace(&workspace).await;
    }

    #[tokio::test]
    async fn a_live_pick_step_resolves_its_candidates_from_a_step_result() {
        let Some(url) = std::env::var("NUDGE_TEST_DATABASE_URL").ok() else {
            return;
        };
        let _guard = DB_TEST_LOCK.lock().await;
        let workspace = seeded_workflow_workspace(&url)
            .await
            .expect("workflow workspace");

        for id in [FIRST, SECOND] {
            insert_person(
                workspace.pool(),
                workspace.schema_name(),
                uuid_of(id),
                "Resolved",
                None,
            )
            .await;
        }

        let machine = RunMachine::new(
            "run-1",
            "RUNNING",
            json!({
                "stepInfos": {
                    "find-1": {
                        "status": "SUCCESS",
                        "result": { "objectName": "person", "ids": [SECOND] }
                    }
                }
            }),
        );
        let output = runner_of(&workspace)
            .run_step(
                &pick_step(json!({
                    "objectName": "{{find-1.objectName}}",
                    "recordIds": "{{find-1.ids}}"
                })),
                &machine,
            )
            .await;

        assert_eq!(
            output
                .result
                .as_ref()
                .and_then(|record| record.get("id"))
                .and_then(Value::as_str),
            Some(SECOND),
            "the object name and the candidate list both come from the run context"
        );

        drop_workflow_workspace(&workspace).await;
    }

    #[tokio::test]
    async fn a_live_wait_step_arms_its_event_and_hands_back_no_result() {
        let Some(url) = std::env::var("NUDGE_TEST_DATABASE_URL").ok() else {
            return;
        };
        let _guard = DB_TEST_LOCK.lock().await;
        let workspace = seeded_workflow_workspace(&url)
            .await
            .expect("workflow workspace");
        let machine = RunMachine::new("run-1", "RUNNING", json!({}));
        let output = runner_of(&workspace)
            .run_step(
                &json!({
                    "id": STEP,
                    "name": "Wait for a change",
                    "type": "WAIT_FOR_EVENT",
                    "valid": true,
                    "settings": { "input": { "eventName": "person.created" } }
                }),
                &machine,
            )
            .await;

        assert_eq!(
            output.wait,
            Some(json!({ "type": "EVENT", "eventName": "person.created" }))
        );
        assert!(output.result.is_none());
        assert_eq!(output.error, None);
        assert!(
            !output.is_user_error,
            "an armed wait is not a failure of any class"
        );

        drop_workflow_workspace(&workspace).await;
    }

    #[tokio::test]
    async fn a_live_step_of_a_type_held_for_a_user_decision_reports_the_build_gap() {
        let Some(url) = std::env::var("NUDGE_TEST_DATABASE_URL").ok() else {
            return;
        };
        let _guard = DB_TEST_LOCK.lock().await;
        let workspace = seeded_workflow_workspace(&url)
            .await
            .expect("workflow workspace");
        let machine = RunMachine::new("run-1", "RUNNING", json!({}));
        let output = runner_of(&workspace)
            .run_step(
                &json!({
                    "id": STEP,
                    "name": "Run some code",
                    "type": "CODE",
                    "valid": true,
                    "settings": { "input": { "sourceCode": "export const main = async () => 1;" } }
                }),
                &machine,
            )
            .await;

        assert_eq!(
            output.error.as_deref(),
            Some(format!("CODE {WORKFLOW_ACTION_UNAVAILABLE}").as_str())
        );
        assert_eq!(output.result, None);
        assert!(output.wait.is_none());
        assert!(
            !output.is_user_error,
            "the reference retries an unavailable action rather than failing the run"
        );

        drop_workflow_workspace(&workspace).await;
    }

    #[tokio::test]
    async fn a_live_send_chat_step_writes_the_thread_once_and_returns_its_id() {
        let Some(url) = std::env::var("NUDGE_TEST_DATABASE_URL").ok() else {
            return;
        };
        let _guard = DB_TEST_LOCK.lock().await;
        let workspace = seeded_workflow_workspace(&url)
            .await
            .expect("workflow workspace");
        let runner = LiveStepRunner::new(
            workspace.state.clone(),
            workspace.workspace_id(),
            uuid_of(RUN),
            None,
            None,
        );
        let machine = RunMachine::new(RUN, "RUNNING", json!({}));
        let step = chat_step(json!({
            "workspaceMemberId": RECIPIENT,
            "title": "A run needs you",
            "text": "Person 42 is hot again."
        }));
        let first = runner.run_step(&step, &machine).await;

        assert_eq!(first.error, None, "the message reaches the inbox");
        assert!(!first.is_user_error);
        let thread_id = first
            .result
            .as_ref()
            .and_then(|result| result.get("threadId"))
            .and_then(Value::as_str)
            .expect("the success body carries a thread id");
        assert_eq!(
            first
                .result
                .as_ref()
                .expect("a delivered message is a success body")
                .as_object()
                .expect("the success body is an object")
                .keys()
                .cloned()
                .collect::<Vec<String>>(),
            vec![String::from("threadId")],
            "threadId is the only key the reference hands back"
        );
        assert_eq!(
            thread_id,
            chat_thread_id(&uuid_of(RUN).hyphenated().to_string())
                .hyphenated()
                .to_string(),
            "the default conversation scope is the run, so the thread key is the run id"
        );
        let schema = workspace.schema_name();
        let threads: i64 = sqlx::query_scalar(sqlx::AssertSqlSafe(format!(
            "SELECT count(*) FROM \"{schema}\".\"messageThread\" WHERE id = $1"
        )))
        .bind(chat_thread_id(&uuid_of(RUN).hyphenated().to_string()))
        .fetch_one(workspace.pool())
        .await
        .expect("counting the thread rows");
        let messages: Vec<(String, Option<String>)> = sqlx::query_as(sqlx::AssertSqlSafe(format!(
            "SELECT \"text\", \"subject\" FROM \"{schema}\".\"message\" WHERE \"messageThreadId\" = $1"
        )))
        .bind(chat_thread_id(&uuid_of(RUN).hyphenated().to_string()))
        .fetch_all(workspace.pool())
        .await
        .expect("reading the delivered messages");

        assert_eq!(threads, 1, "the step keys one thread per run");
        assert_eq!(
            messages
                .iter()
                .map(|(_, subject)| subject.clone().unwrap_or_default())
                .collect::<Vec<String>>(),
            vec![String::from("A run needs you")],
            "the delivery writes one message carrying the step title as its subject"
        );
        assert_eq!(
            messages
                .iter()
                .map(|(text, _)| text.clone())
                .collect::<Vec<String>>(),
            vec![String::from("Person 42 is hot again.")],
            "the message carries the resolved text"
        );

        let other_step = json!({
            "id": "chat-2",
            "name": "Send a chat message",
            "type": "SEND_CHAT_MESSAGE",
            "valid": true,
            "settings": {
                "input": {
                    "workspaceMemberId": RECIPIENT,
                    "title": "Still the same run",
                    "text": "Second call for the same run."
                }
            }
        });
        let third = runner.run_step(&other_step, &machine).await;

        assert_eq!(third.error, None, "the second step also delivers");
        assert_eq!(
            third
                .result
                .as_ref()
                .and_then(|result| result.get("threadId")),
            first
                .result
                .as_ref()
                .and_then(|result| result.get("threadId")),
            "both steps of the run share the run-scoped thread"
        );

        let joined: Vec<(String,)> = sqlx::query_as(sqlx::AssertSqlSafe(format!(
            "SELECT text FROM \"{schema}\".\"message\" WHERE \"messageThreadId\" = $1 ORDER BY text"
        )))
        .bind(chat_thread_id(&uuid_of(RUN).hyphenated().to_string()))
        .fetch_all(workspace.pool())
        .await
        .expect("reading the thread messages");

        assert_eq!(
            joined
                .iter()
                .map(|(text,)| text.clone())
                .collect::<Vec<String>>(),
            vec![
                String::from("Person 42 is hot again."),
                String::from("Second call for the same run.")
            ],
            "every step execution adds its own message to the run thread"
        );

        drop_workflow_workspace(&workspace).await;
    }
}
