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

use super::action_type::{raw_step_type_of, step_id_of, step_type_of, WorkflowActionType};
use super::email_document::email_document_to_plain_text;
use super::email_document::get_full_html_email_if_whole_body;
use super::error::WorkflowStepExecutorErrorCode;
use super::exec::{
    action_type_not_enabled_message, ai_agent_input, ai_agent_plan,
    build_create_calendar_event_step_log, build_email_step_log, build_http_request_step_log,
    calendar_account_not_found_message, calendar_action_output, calendar_event_input,
    calendar_event_plan, calendar_missing_channel_message, calendar_provider_error,
    calendar_scopes_error, chat_message_output, chat_message_records, chat_thread_id,
    classify_input, classify_plan, code_step_plan, delay_action_output, disabled_driver_message,
    email_action_output, email_plan, empty_action_output, find_records_output, form_action_output,
    http_action_output, http_failure_error, http_request_plan, if_else_action_output,
    iterator_action_output, least_loaded_index, logic_function_step_plan, order_records_by_id,
    parse_comma_separated_emails, pick_default_calendar_account, pick_record_plan,
    recipients_error, record_id_text, record_mutation_output, record_request, round_robin_index,
    run_context, send_chat_message_plan, step_executor_not_found_message,
    wait_for_event_action_output, AiAgentPlan, CalendarChannelAccount, CalendarEventPlan,
    CalendarToolOutput, ClassifyPlan, EmailPlan, EmailToolOutput, HttpToolOutput,
    PickRecordLoadBalance, PickRecordPlan, RecordRequest, AI_AGENT_RUN_UNAVAILABLE,
    CALENDAR_ACCOUNT_ID_NOT_UUID_MESSAGE, CALENDAR_ACCOUNT_WRITE_UNAVAILABLE,
    CALENDAR_NO_SYNCED_ACCOUNT_MESSAGE, CHAT_AWAITED_TOOL_CALL_MESSAGE, CHAT_METADATA_MESSAGE,
    CLASSIFY_MODEL_UNAVAILABLE_MESSAGE, LOAD_BALANCED_STRATEGY, NO_RECIPIENTS_SPECIFIED,
    NO_VALID_RECIPIENTS_SPECIFIED, PICK_FAILED_TO_COUNT_MESSAGE, PICK_MISSING_LOAD_BALANCE_MESSAGE,
    PICK_RECORDS_NOT_FOUND_MESSAGE, ROUND_ROBIN_CURSOR_KEY_PREFIX, ROUND_ROBIN_CURSOR_TTL_SECONDS,
    ROUND_ROBIN_STRATEGY,
};
use super::mcp_client::{
    call_tool, find_server_tool, invalid_arguments_message, mcp_tool_plan,
    remove_null_tool_arguments, server_inactive_message, server_not_found_message,
    tool_not_found_message, McpServerToolLookup, McpToolCallOutcome,
};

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

    async fn refuse_disabled_action(&self, kind: WorkflowActionType) -> Option<ActionOutput> {
        let flag = kind.feature_flag_key()?;

        match crate::ai::flags::is_feature_enabled(&self.state.core_pool, self.workspace_id, flag)
            .await
        {
            Ok(true) => None,
            Ok(false) => Some(ActionOutput::refused(
                action_type_not_enabled_message(kind),
                WorkflowStepExecutorErrorCode::InvalidStepType,
            )),
            Err(error) => Some(ActionOutput::system_failure(error.message)),
        }
    }

    async fn run_mcp_tool(&self, step: &Value, context: &Value) -> ActionOutput {
        let plan = match mcp_tool_plan(step, context) {
            Ok(plan) => plan,
            Err(error) => return ActionOutput::user_failure(error.message),
        };

        let lookup = match find_server_tool(
            &self.state.core_pool,
            self.workspace_id,
            &plan.mcp_server_id,
            &plan.tool_name,
        )
        .await
        {
            Ok(lookup) => lookup,
            Err(error) => return ActionOutput::system_failure(error),
        };

        let server_tool = match lookup {
            McpServerToolLookup::Found(server_tool) => server_tool,
            McpServerToolLookup::ServerNotFound => {
                return ActionOutput::user_failure(server_not_found_message(&plan.mcp_server_id));
            }
            McpServerToolLookup::ServerInactive(label) => {
                return ActionOutput::user_failure(server_inactive_message(&label));
            }
            McpServerToolLookup::ToolNotFound(label) => {
                return ActionOutput::user_failure(tool_not_found_message(&label, &plan.tool_name));
            }
        };

        let arguments =
            remove_null_tool_arguments(&plan.tool_input, Some(&server_tool.input_schema));

        if !arguments.is_object() {
            return ActionOutput::user_failure(invalid_arguments_message(&plan.tool_name));
        }

        let client = match SecureHttpClient::shared() {
            Ok(client) => client,
            Err(error) => return ActionOutput::system_failure(error.to_string()),
        };

        let outcome = match call_tool(
            &client,
            &server_tool.url,
            &plan.tool_name,
            &arguments,
            &OutboundRequestContext {
                workspace_id: self.workspace_id.to_string(),
                source: OutboundRequestSource::McpServer,
                user_id: self.user_id.map(|id| id.to_string()),
                user_workspace_id: None,
                workspace_member_id: self.workspace_member_id.map(|id| id.to_string()),
                workflow_run_id: Some(self.run_id.to_string()),
                workflow_step_id: Some(step_id_of(step).to_string()),
            },
        )
        .await
        {
            Ok(outcome) => outcome,
            Err(error) => return ActionOutput::system_failure(error),
        };

        match outcome {
            McpToolCallOutcome::Succeeded { result } => ActionOutput::success(result),
            McpToolCallOutcome::Failed { error } => ActionOutput::system_failure(error),
        }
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

    async fn calendar_connected_account(
        &self,
        connected_account_id: Uuid,
    ) -> Result<Option<CalendarChannelAccount>, String> {
        let row: Option<(String, Option<Vec<String>>, bool)> = sqlx::query_as(
            "SELECT provider, scopes, \"archivedAt\" IS NOT NULL AS archived \
             FROM core.\"connectedAccount\" WHERE id = $1 AND \"workspaceId\" = $2",
        )
        .bind(connected_account_id)
        .bind(self.workspace_id)
        .fetch_optional(&self.state.core_pool)
        .await
        .map_err(|error| error.to_string())?;

        Ok(
            row.map(|(provider, scopes, archived)| CalendarChannelAccount {
                connected_account_id: connected_account_id.hyphenated().to_string(),
                provider,
                scopes: scopes.unwrap_or_default(),
                archived,
            }),
        )
    }

    async fn calendar_default_accounts(&self) -> Result<Vec<CalendarChannelAccount>, String> {
        let rows: Vec<(Uuid, String, Option<Vec<String>>, bool)> = sqlx::query_as(
            "SELECT account.id, account.provider, account.scopes, \
                account.\"archivedAt\" IS NOT NULL AS archived \
             FROM core.\"calendarChannel\" channel \
             JOIN core.\"connectedAccount\" account ON account.id = channel.\"connectedAccountId\" \
             WHERE channel.\"workspaceId\" = $1 AND channel.\"isSyncEnabled\" = true \
             ORDER BY channel.\"createdAt\" ASC, account.id ASC",
        )
        .bind(self.workspace_id)
        .fetch_all(&self.state.core_pool)
        .await
        .map_err(|error| error.to_string())?;

        Ok(rows
            .into_iter()
            .map(|(id, provider, scopes, archived)| CalendarChannelAccount {
                connected_account_id: id.hyphenated().to_string(),
                provider,
                scopes: scopes.unwrap_or_default(),
                archived,
            })
            .collect())
    }

    async fn calendar_has_sync_channel(&self, connected_account_id: Uuid) -> Result<bool, String> {
        let channel_id: Option<Uuid> = sqlx::query_scalar(
            "SELECT id FROM core.\"calendarChannel\" \
             WHERE \"connectedAccountId\" = $1 AND \"workspaceId\" = $2 AND \"isSyncEnabled\" = true \
             ORDER BY \"createdAt\" ASC LIMIT 1",
        )
        .bind(connected_account_id)
        .bind(self.workspace_id)
        .fetch_optional(&self.state.core_pool)
        .await
        .map_err(|error| error.to_string())?;

        Ok(channel_id.is_some())
    }

    async fn resolve_calendar_account(
        &self,
        connected_account_id: Option<&str>,
    ) -> Result<CalendarChannelAccount, String> {
        let Some(id_text) = connected_account_id else {
            let accounts = self.calendar_default_accounts().await?;

            let account = match pick_default_calendar_account(&accounts) {
                Some(account) => account.clone(),
                None => return Err(String::from(CALENDAR_NO_SYNCED_ACCOUNT_MESSAGE)),
            };

            return match calendar_scopes_error(&account) {
                Some(message) => Err(message),
                None => Ok(account),
            };
        };
        let Ok(account_id) = Uuid::parse_str(id_text) else {
            return Err(String::from(CALENDAR_ACCOUNT_ID_NOT_UUID_MESSAGE));
        };
        let account = match self.calendar_connected_account(account_id).await? {
            Some(account) => account,
            None => {
                return Err(calendar_account_not_found_message(id_text));
            }
        };

        if let Some(message) = calendar_provider_error(&account) {
            return Err(message);
        }

        if !self.calendar_has_sync_channel(account_id).await? {
            return Err(calendar_missing_channel_message(id_text));
        }

        match calendar_scopes_error(&account) {
            Some(message) => Err(message),
            None => Ok(account),
        }
    }

    async fn run_create_calendar_event(&self, step: &Value, context: &Value) -> ActionOutput {
        let input = match calendar_event_input(step, context) {
            Ok(input) => input,
            Err(error) => return ActionOutput::user_failure(error.message),
        };
        let started = Instant::now();
        let output = match calendar_event_plan(&input) {
            CalendarEventPlan::Refused(message) => CalendarToolOutput {
                success: false,
                result: None,
                error: Some(message),
            },
            CalendarEventPlan::Ready(request) => {
                match self
                    .resolve_calendar_account(request.connected_account_id.as_deref())
                    .await
                {
                    Ok(_) => {
                        return ActionOutput::system_failure(CALENDAR_ACCOUNT_WRITE_UNAVAILABLE)
                    }
                    Err(message) => CalendarToolOutput {
                        success: false,
                        result: None,
                        error: Some(message),
                    },
                }
            }
        };
        let duration_ms = started.elapsed().as_millis() as i64;
        let mut action_output = calendar_action_output(&output);

        action_output.step_log = Some(build_create_calendar_event_step_log(
            &input,
            &output,
            duration_ms,
        ));
        action_output
    }

    fn run_classify(step: &Value, context: &Value) -> ActionOutput {
        let input = match classify_input(step, context) {
            Ok(input) => input,
            Err(error) => return ActionOutput::user_failure(error.message),
        };

        match classify_plan(&input) {
            ClassifyPlan::Refused(message) => ActionOutput::user_failure(message),
            ClassifyPlan::Ready { .. } => {
                ActionOutput::user_failure(CLASSIFY_MODEL_UNAVAILABLE_MESSAGE)
            }
        }
    }

    fn run_ai_agent(step: &Value, context: &Value) -> ActionOutput {
        let input = match ai_agent_input(step, context) {
            Ok(input) => input,
            Err(error) => return ActionOutput::user_failure(error.message),
        };

        match ai_agent_plan(&input) {
            AiAgentPlan::Refused(message) => ActionOutput::user_failure(message),
            AiAgentPlan::Ready { .. } => ActionOutput::system_failure(AI_AGENT_RUN_UNAVAILABLE),
        }
    }

    fn run_code(step: &Value, context: &Value) -> ActionOutput {
        match code_step_plan(step, context) {
            Err(error) => ActionOutput::user_failure(error.message),
            Ok(call) => ActionOutput::system_failure(disabled_driver_message(&call)),
        }
    }

    fn run_logic_function(step: &Value, context: &Value) -> ActionOutput {
        match logic_function_step_plan(step, context) {
            Err(error) => ActionOutput::user_failure(error.message),
            Ok(call) => ActionOutput::system_failure(disabled_driver_message(&call)),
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
                return ActionOutput::refused(
                    step_executor_not_found_message(&raw_step_type_of(step)),
                    WorkflowStepExecutorErrorCode::InvalidStepType,
                );
            };

            if let Some(refused) = self.refuse_disabled_action(kind).await {
                return refused;
            }

            let context = run_context(machine);

            match kind {
                WorkflowActionType::McpTool => self.run_mcp_tool(step, &context).await,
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
                WorkflowActionType::CreateCalendarEvent => {
                    self.run_create_calendar_event(step, &context).await
                }
                WorkflowActionType::Classify => Self::run_classify(step, &context),
                WorkflowActionType::AiAgent => Self::run_ai_agent(step, &context),
                WorkflowActionType::Code => Self::run_code(step, &context),
                WorkflowActionType::LogicFunction => Self::run_logic_function(step, &context),
            }
        })
    }
}

#[cfg(test)]
mod live_step_db_tests {
    use serde_json::{json, Value};
    use uuid::Uuid;

    use crate::query::runner::test_support::DB_TEST_LOCK;
    use crate::workflow::actions::error::WorkflowStepExecutorErrorCode;
    use crate::workflow::actions::exec::{
        ai_agent_no_prompt_message, calendar_account_not_found_message,
        calendar_missing_channel_message, calendar_missing_scopes_message,
        calendar_provider_unsupported_message, chat_thread_id, classify_duplicate_option_message,
        classify_duplicate_question_message, classify_missing_instructions_message,
        classify_no_options_message, classify_question_type_message, classify_score_levels_message,
        AI_AGENT_GENERATE_CONVERSATION_MESSAGE, AI_AGENT_INLINE_CONFIG_MESSAGE,
        AI_AGENT_RECIPIENT_MESSAGE, AI_AGENT_RUN_UNAVAILABLE, AI_AGENT_SCOPE_REPEATED_MESSAGE,
        CALENDAR_ACCOUNT_WRITE_UNAVAILABLE, CALENDAR_NO_SYNCED_ACCOUNT_MESSAGE,
        CALENDAR_TITLE_REQUIRED_MESSAGE, CLASSIFY_MODEL_UNAVAILABLE_MESSAGE,
        CLASSIFY_NO_QUESTION_MESSAGE, CODE_WITHOUT_SOURCE_MESSAGE, GOOGLE_CALENDAR_EVENTS_SCOPE,
        LOGIC_FUNCTION_EXECUTION_DISABLED_MESSAGE, LOGIC_FUNCTION_TRANSPILE_DISABLED_MESSAGE,
        MICROSOFT_CALENDARS_READ_WRITE_SCOPE, PICK_INVALID_INPUT_MESSAGE,
        PICK_MISSING_LOAD_BALANCE_MESSAGE, PICK_RECORDS_NOT_FOUND_MESSAGE,
    };
    use crate::workflow::runner::execute::StepActionRunner;
    use crate::workflow::runner::machine::RunMachine;
    use crate::workflow::test_support::drop_workflow_workspace;
    use crate::workflow::test_support::insert_company;
    use crate::workflow::test_support::insert_person;
    use crate::workflow::test_support::seeded_workflow_workspace;
    use crate::workflow::test_support::WorkflowWorkspace;

    use super::LiveStepRunner;

    const FIRST: &str = "01111111-1111-4111-8111-111111111111";
    const SECOND: &str = "02222222-2222-4222-8222-222222222222";
    const THIRD: &str = "03333333-3333-4333-8333-333333333333";
    const ABSENT: &str = "04444444-4444-4444-8444-444444444444";
    const STEP: &str = "pick-1";
    const RECIPIENT: &str = "05555555-5555-4555-8555-555555555555";
    const RUN: &str = "06666666-6666-4666-8666-666666666666";
    const AGENT: &str = "07777777-7777-4777-8777-777777777777";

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

    fn mcp_tool_step(mcp_server_id: &str, tool_name: &str, tool_input: Value) -> Value {
        json!({
            "id": STEP,
            "name": "Call an mcp tool",
            "type": "MCP_TOOL",
            "valid": true,
            "settings": {
                "input": {
                    "mcpServerId": mcp_server_id,
                    "toolName": tool_name,
                    "toolInput": tool_input,
                }
            }
        })
    }

    async fn enable_feature_flag(workspace: &WorkflowWorkspace, key: &str) {
        sqlx::query(
            "INSERT INTO core.\"featureFlag\" (key, \"workspaceId\", value) VALUES ($1, $2, true)",
        )
        .bind(key)
        .bind(workspace.workspace_id())
        .execute(workspace.pool())
        .await
        .expect("enabling a workspace feature flag");
    }

    async fn enable_mcp_servers(workspace: &WorkflowWorkspace) {
        enable_feature_flag(workspace, "IS_MCP_SERVERS_ENABLED").await;
    }

    async fn enable_ai_chat_inbox(workspace: &WorkflowWorkspace) {
        enable_feature_flag(workspace, "IS_AI_CHAT_INBOX_ENABLED").await;
    }

    async fn insert_mcp_server(
        workspace: &WorkflowWorkspace,
        label: &str,
        url: &str,
        is_active: bool,
        tools: Value,
    ) -> Uuid {
        let id: Uuid = sqlx::query_scalar(
            "INSERT INTO core.\"mcpServer\" \
             (\"workspaceId\", \"universalIdentifier\", \"applicationId\", name, label, url, \"isActive\", tools) \
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8) RETURNING id",
        )
        .bind(workspace.workspace_id())
        .bind(Uuid::new_v4())
        .bind(workspace.application_id)
        .bind(format!("{label} server"))
        .bind(label)
        .bind(url)
        .bind(is_active)
        .bind(tools)
        .fetch_one(workspace.pool())
        .await
        .expect("inserting an mcp server");

        id
    }

    async fn run_pick(workspace: &WorkflowWorkspace, input: Value) -> Value {
        let machine = RunMachine::new("run-1", "RUNNING", json!({}));

        let output = runner_of(workspace)
            .run_step(&pick_step(input), &machine)
            .await;
        assert!(
            output.error.is_none(),
            "the pick step reported a failure: {:?}",
            output.error
        );
        output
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
    async fn a_live_mcp_tool_step_refuses_when_the_workspace_flag_is_off() {
        let Some(url) = std::env::var("NUDGE_TEST_DATABASE_URL").ok() else {
            return;
        };
        let _guard = DB_TEST_LOCK.lock().await;
        let workspace = seeded_workflow_workspace(&url)
            .await
            .expect("workflow workspace");
        let machine = RunMachine::new("run-1", "RUNNING", json!({}));
        let output = runner_of(&workspace)
            .run_step(&mcp_tool_step(FIRST, "search", json!({})), &machine)
            .await;

        assert_eq!(
            output.error.as_deref(),
            Some("WorkflowActionType 'MCP_TOOL' is not enabled"),
            "the reference raises WorkflowActionType 'MCP_TOOL' is not enabled as INVALID_STEP_TYPE"
        );
        assert_eq!(output.result, None);
        assert!(output.wait.is_none());
        assert!(
            output.is_user_error,
            "the reference refuses a disabled action type as a user error, so the run stops instead of retrying"
        );
        assert_eq!(
            output.code,
            Some(WorkflowStepExecutorErrorCode::InvalidStepType),
            "the enabled guard throws INVALID_STEP_TYPE, so the refusal carries the code the reference names"
        );

        drop_workflow_workspace(&workspace).await;
    }

    #[tokio::test]
    async fn a_live_send_chat_step_refuses_when_the_workspace_flag_is_off() {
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
        let output = runner
            .run_step(
                &chat_step(json!({
                    "workspaceMemberId": RECIPIENT,
                    "title": "A run needs you",
                    "text": "Person 42 is hot again."
                })),
                &machine,
            )
            .await;

        assert_eq!(
            output.error.as_deref(),
            Some("WorkflowActionType 'SEND_CHAT_MESSAGE' is not enabled"),
            "the reference gates every flagged action type, so the chat step is refused by its own name"
        );
        assert_eq!(output.result, None);
        assert!(output.is_user_error);
        assert_eq!(
            output.code,
            Some(WorkflowStepExecutorErrorCode::InvalidStepType),
            "the chat refusal lands on the same INVALID_STEP_TYPE code the reference raises for a gated type"
        );

        let schema = workspace.schema_name();
        let threads: i64 = sqlx::query_scalar(sqlx::AssertSqlSafe(format!(
            "SELECT count(*) FROM \"{schema}\".\"messageThread\""
        )))
        .fetch_one(workspace.pool())
        .await
        .expect("counting the thread rows");

        assert_eq!(
            threads, 0,
            "the refusal lands before the step body, so no conversation is opened"
        );

        drop_workflow_workspace(&workspace).await;
    }

    #[tokio::test]
    async fn a_live_mcp_tool_step_refuses_before_the_step_body_runs() {
        let Some(url) = std::env::var("NUDGE_TEST_DATABASE_URL").ok() else {
            return;
        };
        let _guard = DB_TEST_LOCK.lock().await;
        let workspace = seeded_workflow_workspace(&url)
            .await
            .expect("workflow workspace");
        let server_id = insert_mcp_server(
            &workspace,
            "Search Server",
            "http://127.0.0.1:9/mcp",
            true,
            json!([{ "name": "search" }]),
        )
        .await;
        let machine = RunMachine::new("run-1", "RUNNING", json!({}));
        let output = runner_of(&workspace)
            .run_step(
                &mcp_tool_step(&server_id.to_string(), "search", json!({})),
                &machine,
            )
            .await;

        assert_eq!(
            output.error.as_deref(),
            Some("WorkflowActionType 'MCP_TOOL' is not enabled"),
            "the reference checks the action type before it resolves the server, so a ready server is never contacted"
        );
        assert_eq!(output.result, None);
        assert!(output.is_user_error);
        assert_eq!(
            output.code,
            Some(WorkflowStepExecutorErrorCode::InvalidStepType),
            "the gate lands on the code before the server lookup, which is why the refusal carries it"
        );

        drop_workflow_workspace(&workspace).await;
    }

    #[tokio::test]
    async fn a_live_mcp_tool_step_refuses_an_unknown_mcp_server() {
        let Some(url) = std::env::var("NUDGE_TEST_DATABASE_URL").ok() else {
            return;
        };
        let _guard = DB_TEST_LOCK.lock().await;
        let workspace = seeded_workflow_workspace(&url)
            .await
            .expect("workflow workspace");
        enable_mcp_servers(&workspace).await;
        let machine = RunMachine::new("run-1", "RUNNING", json!({}));
        let output = runner_of(&workspace)
            .run_step(&mcp_tool_step(FIRST, "search", json!({})), &machine)
            .await;

        assert_eq!(
            output.error.as_deref(),
            Some(format!("MCP server with id {FIRST} not found").as_str())
        );
        assert_eq!(output.result, None);
        assert!(output.is_user_error);

        drop_workflow_workspace(&workspace).await;
    }

    #[tokio::test]
    async fn a_live_mcp_tool_step_refuses_an_inactive_mcp_server() {
        let Some(url) = std::env::var("NUDGE_TEST_DATABASE_URL").ok() else {
            return;
        };
        let _guard = DB_TEST_LOCK.lock().await;
        let workspace = seeded_workflow_workspace(&url)
            .await
            .expect("workflow workspace");
        enable_mcp_servers(&workspace).await;
        let server_id = insert_mcp_server(
            &workspace,
            "Retired Server",
            "http://127.0.0.1:9/mcp",
            false,
            json!([{ "name": "search" }]),
        )
        .await;
        let machine = RunMachine::new("run-1", "RUNNING", json!({}));
        let output = runner_of(&workspace)
            .run_step(
                &mcp_tool_step(&server_id.to_string(), "search", json!({})),
                &machine,
            )
            .await;

        assert_eq!(
            output.error.as_deref(),
            Some("MCP server Retired Server is inactive")
        );
        assert_eq!(output.result, None);
        assert!(output.is_user_error);

        drop_workflow_workspace(&workspace).await;
    }

    #[tokio::test]
    async fn a_live_mcp_tool_step_refuses_a_tool_the_server_no_longer_offers() {
        let Some(url) = std::env::var("NUDGE_TEST_DATABASE_URL").ok() else {
            return;
        };
        let _guard = DB_TEST_LOCK.lock().await;
        let workspace = seeded_workflow_workspace(&url)
            .await
            .expect("workflow workspace");
        enable_mcp_servers(&workspace).await;
        let server_id = insert_mcp_server(
            &workspace,
            "Search Server",
            "http://127.0.0.1:9/mcp",
            true,
            json!([{ "name": "lookup" }]),
        )
        .await;
        let machine = RunMachine::new("run-1", "RUNNING", json!({}));
        let output = runner_of(&workspace)
            .run_step(
                &mcp_tool_step(&server_id.to_string(), "search", json!({})),
                &machine,
            )
            .await;

        assert_eq!(
            output.error.as_deref(),
            Some("MCP server Search Server no longer offers the tool search")
        );
        assert_eq!(output.result, None);
        assert!(output.is_user_error);

        drop_workflow_workspace(&workspace).await;
    }

    #[tokio::test]
    async fn a_live_mcp_tool_step_refuses_a_tool_input_that_is_not_an_object() {
        let Some(url) = std::env::var("NUDGE_TEST_DATABASE_URL").ok() else {
            return;
        };
        let _guard = DB_TEST_LOCK.lock().await;
        let workspace = seeded_workflow_workspace(&url)
            .await
            .expect("workflow workspace");
        enable_mcp_servers(&workspace).await;
        let server_id = insert_mcp_server(
            &workspace,
            "Search Server",
            "http://127.0.0.1:9/mcp",
            true,
            json!([{ "name": "search" }]),
        )
        .await;
        let machine = RunMachine::new("run-1", "RUNNING", json!({}));
        let output = runner_of(&workspace)
            .run_step(
                &mcp_tool_step(&server_id.to_string(), "search", json!("not an object")),
                &machine,
            )
            .await;

        assert_eq!(
            output.error.as_deref(),
            Some("Tool input of search must resolve to an object")
        );
        assert_eq!(output.result, None);
        assert!(output.is_user_error);

        drop_workflow_workspace(&workspace).await;
    }

    #[tokio::test]
    async fn a_live_mcp_tool_step_fails_as_a_system_error_when_the_server_cannot_be_reached() {
        let Some(url) = std::env::var("NUDGE_TEST_DATABASE_URL").ok() else {
            return;
        };
        let _guard = DB_TEST_LOCK.lock().await;
        let workspace = seeded_workflow_workspace(&url)
            .await
            .expect("workflow workspace");
        enable_mcp_servers(&workspace).await;
        let server_id = insert_mcp_server(
            &workspace,
            "Search Server",
            "http://127.0.0.1:9/mcp",
            true,
            json!([{ "name": "search" }]),
        )
        .await;
        let machine = RunMachine::new("run-1", "RUNNING", json!({}));
        let output = runner_of(&workspace)
            .run_step(
                &mcp_tool_step(&server_id.to_string(), "search", json!({})),
                &machine,
            )
            .await;

        assert!(
            output.error.is_some(),
            "the step must report the unreachable MCP server"
        );
        assert!(
            !output.is_user_error,
            "the reference retries a call that failed outside the tool, so the step is a system error"
        );
        assert_eq!(output.result, None);

        drop_workflow_workspace(&workspace).await;
    }

    #[tokio::test]
    async fn a_live_code_step_refuses_at_the_disabled_builder() {
        let Some(url) = std::env::var("NUDGE_TEST_DATABASE_URL").ok() else {
            return;
        };
        let _guard = DB_TEST_LOCK.lock().await;
        let workspace = seeded_workflow_workspace(&url)
            .await
            .expect("workflow workspace");
        let machine = RunMachine::new("run-1", "RUNNING", json!({}));
        let built = runner_of(&workspace)
            .run_step(
                &json!({
                    "id": STEP,
                    "name": "Run some code",
                    "type": "CODE",
                    "valid": true,
                    "settings": {
                        "input": {
                            "code": "export const main = async () => 1;",
                            "logicFunctionInput": { "record": "{{trigger.object.id}}" }
                        }
                    }
                }),
                &machine,
            )
            .await;

        assert_eq!(
            built.error.as_deref(),
            Some(LOGIC_FUNCTION_TRANSPILE_DISABLED_MESSAGE),
            "the instance has no builder, so the step names transpilation"
        );
        assert_eq!(built.result, None);
        assert!(built.wait.is_none());
        assert!(
            built.step_log.is_none(),
            "nothing was built, so the step has no output to log"
        );
        assert!(
            !built.is_user_error,
            "a disabled builder is the instance rather than the author, so the run is retried"
        );

        let legacy = runner_of(&workspace)
            .run_step(
                &json!({
                    "id": STEP,
                    "name": "Run a stored function",
                    "type": "CODE",
                    "valid": true,
                    "settings": { "input": { "logicFunctionId": FIRST } }
                }),
                &machine,
            )
            .await;

        assert_eq!(
            legacy.error.as_deref(),
            Some(LOGIC_FUNCTION_EXECUTION_DISABLED_MESSAGE),
            "a run from before the inline-code sources is refused at execution"
        );
        assert!(!legacy.is_user_error);

        let empty = runner_of(&workspace)
            .run_step(
                &json!({
                    "id": STEP,
                    "name": "Run some code",
                    "type": "CODE",
                    "valid": true,
                    "settings": { "input": {} }
                }),
                &machine,
            )
            .await;

        assert_eq!(empty.error.as_deref(), Some(CODE_WITHOUT_SOURCE_MESSAGE));
        assert!(
            empty.is_user_error,
            "a step with nothing to run is the author's mistake, so the run is not retried"
        );

        drop_workflow_workspace(&workspace).await;
    }

    #[tokio::test]
    async fn a_live_logic_function_step_refuses_at_the_disabled_driver() {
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
                    "name": "Run the helper",
                    "type": "LOGIC_FUNCTION",
                    "valid": true,
                    "settings": {
                        "input": {
                            "logicFunctionId": FIRST,
                            "logicFunctionInput": { "record": "{{trigger.object.id}}" }
                        }
                    }
                }),
                &machine,
            )
            .await;

        assert_eq!(
            output.error.as_deref(),
            Some(LOGIC_FUNCTION_EXECUTION_DISABLED_MESSAGE),
            "the step reaches the driver and the driver is disabled"
        );
        assert_eq!(output.result, None);
        assert!(output.wait.is_none());
        assert!(
            output.step_log.is_none(),
            "an execution that never started leaves nothing to log"
        );
        assert!(
            !output.is_user_error,
            "a disabled driver is the instance, so the reference retries the step"
        );

        let missing = runner_of(&workspace)
            .run_step(
                &json!({
                    "id": STEP,
                    "name": "Run the helper",
                    "type": "LOGIC_FUNCTION",
                    "valid": true,
                    "settings": { "input": {} }
                }),
                &machine,
            )
            .await;

        assert_eq!(
            missing.error.as_deref(),
            Some("Logic function with id undefined not found")
        );
        assert!(
            missing.is_user_error,
            "the step names a function the workspace does not have"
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
        enable_ai_chat_inbox(&workspace).await;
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

    fn calendar_step(input: Value) -> Value {
        json!({
            "id": "calendar-1",
            "name": "Create a calendar event",
            "type": "CREATE_CALENDAR_EVENT",
            "valid": true,
            "settings": { "input": input }
        })
    }

    fn calendar_event(account: Option<Uuid>) -> Value {
        calendar_step(json!({
            "connectedAccountId": account.map(|id| id.hyphenated().to_string()).unwrap_or_default(),
            "title": "Deal kick-off",
            "startsAt": "2026-07-01T09:00:00Z",
            "endsAt": "2026-07-01T10:00:00Z",
            "isFullDay": false,
            "sendInvitations": false,
            "addConferencing": false
        }))
    }

    async fn insert_calendar_user(workspace: &WorkflowWorkspace) -> (Uuid, Uuid) {
        let user_id = Uuid::new_v4();
        let user_workspace_id = Uuid::new_v4();

        sqlx::query("INSERT INTO core.\"user\" (id, email) VALUES ($1, $2)")
            .bind(user_id)
            .bind(format!("calendar-{user_id}@nudge.test"))
            .execute(workspace.pool())
            .await
            .expect("the account needs an owning user");

        sqlx::query(
            "INSERT INTO core.\"userWorkspace\" (id, \"userId\", \"workspaceId\") VALUES ($1, $2, $3)",
        )
        .bind(user_workspace_id)
        .bind(user_id)
        .bind(workspace.workspace_id())
        .execute(workspace.pool())
        .await
        .expect("the account needs a user workspace of this workspace");

        (user_id, user_workspace_id)
    }

    async fn insert_connected_account(
        workspace: &WorkflowWorkspace,
        user_workspace_id: Uuid,
        account_id: Uuid,
        provider: &str,
        scopes: &[&str],
        archived: bool,
    ) {
        let archived_at: Option<chrono::DateTime<chrono::Utc>> = archived.then(chrono::Utc::now);

        sqlx::query(
            "INSERT INTO core.\"connectedAccount\" \
             (id, handle, provider, scopes, \"userWorkspaceId\", \"workspaceId\", \"archivedAt\") \
             VALUES ($1, $2, $3, $4, $5, $6, $7)",
        )
        .bind(account_id)
        .bind(format!("{provider}-{account_id}@nudge.test"))
        .bind(provider)
        .bind(
            scopes
                .iter()
                .map(|scope| scope.to_string())
                .collect::<Vec<String>>(),
        )
        .bind(user_workspace_id)
        .bind(workspace.workspace_id())
        .bind(archived_at)
        .execute(workspace.pool())
        .await
        .expect("the connected account row");
    }

    async fn insert_calendar_channel(
        workspace: &WorkflowWorkspace,
        account_id: Uuid,
        sync_enabled: bool,
        created_at: &str,
    ) {
        sqlx::query(
            "INSERT INTO core.\"calendarChannel\" \
             (id, handle, \"syncStage\", visibility, \"isSyncEnabled\", \
              \"connectedAccountId\", \"workspaceId\", \"createdAt\") \
             VALUES ($1, $2, 'CALENDAR_EVENT_LIST_FETCH_PENDING', 'METADATA', $3, $4, $5, $6::timestamptz)",
        )
        .bind(Uuid::new_v4())
        .bind(format!("calendar-{account_id}"))
        .bind(sync_enabled)
        .bind(account_id)
        .bind(workspace.workspace_id())
        .bind(created_at)
        .execute(workspace.pool())
        .await
        .expect("the calendar channel row");
    }

    async fn run_calendar(workspace: &WorkflowWorkspace, step: &Value) -> Value {
        let runner = runner_of(workspace);
        let machine = RunMachine::new("run-1", "RUNNING", json!({}));
        let output = runner.run_step(step, &machine).await;

        assert_eq!(
            output.result, None,
            "the reference only fills the result once the provider has written the event"
        );

        json!({
            "error": output.error,
            "isUserError": output.is_user_error,
            "details": output.step_log.and_then(|log| log.get("details").cloned()),
        })
    }

    fn refusal_of(report: &Value) -> String {
        report["error"]
            .as_str()
            .expect("the step reports why it stopped")
            .to_string()
    }

    #[tokio::test]
    async fn a_live_create_calendar_step_refuses_before_the_event_is_written() {
        let Some(url) = std::env::var("NUDGE_TEST_DATABASE_URL").ok() else {
            return;
        };
        let _guard = DB_TEST_LOCK.lock().await;
        let workspace = seeded_workflow_workspace(&url)
            .await
            .expect("workflow workspace");
        let machine = RunMachine::new("run-1", "RUNNING", json!({}));
        let runner = runner_of(&workspace);

        let blank_title = runner
            .run_step(
                &calendar_step(json!({
                    "connectedAccountId": "",
                    "title": "   ",
                    "startsAt": "2026-07-01T09:00:00Z",
                    "endsAt": "2026-07-01T10:00:00Z",
                    "isFullDay": false,
                    "sendInvitations": false,
                    "addConferencing": false
                })),
                &machine,
            )
            .await;

        assert_eq!(
            blank_title.error.as_deref(),
            Some(CALENDAR_TITLE_REQUIRED_MESSAGE),
            "a step of this type runs the composer rather than reporting the build gap"
        );
        assert!(!blank_title.is_user_error);
        assert_eq!(
            blank_title
                .step_log
                .as_ref()
                .and_then(|log| log.get("details"))
                .and_then(|details| details.get("status")),
            Some(&json!("ERROR")),
            "the refusal is written to the run as an errored step log"
        );
        assert_eq!(
            blank_title
                .step_log
                .as_ref()
                .and_then(|log| log.get("details"))
                .and_then(|details| details.get("error")),
            Some(&json!(CALENDAR_TITLE_REQUIRED_MESSAGE))
        );

        let no_accounts = run_calendar(&workspace, &calendar_event(None)).await;

        assert_eq!(
            refusal_of(&no_accounts),
            CALENDAR_NO_SYNCED_ACCOUNT_MESSAGE,
            "a workspace with no synced calendar channel has no default account"
        );
        assert!(!no_accounts["isUserError"].as_bool().expect("a flag"));

        let unknown = uuid_of(ABSENT);
        let missing_account = run_calendar(&workspace, &calendar_event(Some(unknown))).await;

        assert_eq!(
            refusal_of(&missing_account),
            calendar_account_not_found_message(&unknown.hyphenated().to_string()),
            "an id the workspace does not own is reported with the id that was asked for"
        );

        let (user_id, user_workspace_id) = insert_calendar_user(&workspace).await;
        let app_account = Uuid::new_v4();
        let unsynced_google = Uuid::new_v4();
        let microsoft_without_channel = Uuid::new_v4();
        let archived_google = Uuid::new_v4();
        let usable_google = Uuid::new_v4();

        insert_connected_account(
            &workspace,
            user_workspace_id,
            app_account,
            "app",
            &[],
            false,
        )
        .await;
        insert_connected_account(
            &workspace,
            user_workspace_id,
            unsynced_google,
            "google",
            &[],
            false,
        )
        .await;
        insert_calendar_channel(&workspace, unsynced_google, true, "2026-01-02T00:00:00Z").await;
        insert_connected_account(
            &workspace,
            user_workspace_id,
            microsoft_without_channel,
            "microsoft",
            &[MICROSOFT_CALENDARS_READ_WRITE_SCOPE],
            false,
        )
        .await;
        insert_calendar_channel(
            &workspace,
            microsoft_without_channel,
            false,
            "2026-01-03T00:00:00Z",
        )
        .await;
        insert_connected_account(
            &workspace,
            user_workspace_id,
            archived_google,
            "google",
            &[GOOGLE_CALENDAR_EVENTS_SCOPE],
            true,
        )
        .await;
        insert_calendar_channel(&workspace, archived_google, true, "2026-01-01T00:00:00Z").await;

        let wrong_provider = run_calendar(&workspace, &calendar_event(Some(app_account))).await;

        assert_eq!(
            refusal_of(&wrong_provider),
            calendar_provider_unsupported_message("app"),
            "an app account cannot host a calendar event"
        );

        let without_scopes = run_calendar(&workspace, &calendar_event(Some(unsynced_google))).await;

        assert_eq!(
            refusal_of(&without_scopes),
            calendar_missing_scopes_message("google", &[GOOGLE_CALENDAR_EVENTS_SCOPE]),
            "a google account that never granted the events scope cannot be written to"
        );

        let without_channel =
            run_calendar(&workspace, &calendar_event(Some(microsoft_without_channel))).await;

        assert_eq!(
            refusal_of(&without_channel),
            calendar_missing_channel_message(&microsoft_without_channel.hyphenated().to_string()),
            "sync disabled on the only channel means nothing would reconcile the event"
        );

        let archived_default = run_calendar(&workspace, &calendar_event(None)).await;

        assert_eq!(
            refusal_of(&archived_default),
            calendar_missing_scopes_message("google", &[GOOGLE_CALENDAR_EVENTS_SCOPE]),
            "the oldest eligible channel wins, so the archived account is passed over"
        );

        let archived_explicit =
            run_calendar(&workspace, &calendar_event(Some(archived_google))).await;

        assert_eq!(
            refusal_of(&archived_explicit),
            CALENDAR_ACCOUNT_WRITE_UNAVAILABLE,
            "an explicitly named account is used even when it is archived"
        );
        assert!(
            archived_explicit["details"].is_null(),
            "the build gap stops before any tool output exists, so nothing is logged"
        );

        insert_connected_account(
            &workspace,
            user_workspace_id,
            usable_google,
            "google",
            &[GOOGLE_CALENDAR_EVENTS_SCOPE, "email"],
            false,
        )
        .await;
        insert_calendar_channel(&workspace, usable_google, true, "2025-12-20T00:00:00Z").await;

        let default_now_resolves = run_calendar(&workspace, &calendar_event(None)).await;

        assert_eq!(
            refusal_of(&default_now_resolves),
            CALENDAR_ACCOUNT_WRITE_UNAVAILABLE,
            "the default is the oldest eligible channel, not the first one inserted"
        );

        sqlx::query("DELETE FROM core.\"user\" WHERE id = $1")
            .bind(user_id)
            .execute(workspace.pool())
            .await
            .expect("the calendar fixtures leave the workspace");

        drop_workflow_workspace(&workspace).await;
    }

    fn classify_step(input: Value) -> Value {
        json!({
            "id": "classify-1",
            "name": "Classify a message",
            "type": "CLASSIFY",
            "valid": true,
            "settings": { "input": input }
        })
    }

    fn classify_question(name: &str, kind: &str, instructions: &str, criteria: Value) -> Value {
        json!({
            "id": Uuid::new_v4().to_string(),
            "name": name,
            "type": kind,
            "instructions": instructions,
            "criteria": criteria
        })
    }

    async fn run_classify(workspace: &WorkflowWorkspace, step: &Value) -> Value {
        let machine = RunMachine::new("run-1", "RUNNING", json!({}));
        let output = runner_of(workspace).run_step(step, &machine).await;

        assert!(
            output.step_log.is_none(),
            "the classify action writes no step log, unlike the tool-backed steps"
        );
        assert_eq!(
            output.result, None,
            "no answers exist until a model returns them"
        );

        json!({
            "error": output.error,
            "isUserError": output.is_user_error,
        })
    }

    #[tokio::test]
    async fn a_live_classify_step_refuses_before_any_model_answers() {
        let Some(url) = std::env::var("NUDGE_TEST_DATABASE_URL").ok() else {
            return;
        };
        let _guard = DB_TEST_LOCK.lock().await;
        let workspace = seeded_workflow_workspace(&url)
            .await
            .expect("workflow workspace");

        let questions = |rows: Value| {
            classify_step(json!({ "state": "An inbound support email.", "questions": rows }))
        };

        let empty = run_classify(&workspace, &questions(json!([]))).await;

        assert_eq!(refusal_of(&empty), CLASSIFY_NO_QUESTION_MESSAGE);
        assert_eq!(
            empty["isUserError"],
            json!(true),
            "a mis-authored question list is the author's error, so the step is not retried"
        );

        assert_eq!(
            refusal_of(
                &run_classify(
                    &workspace,
                    &questions(json!([
                        classify_question("tone", "boolean", "Is it angry?", json!([])),
                        classify_question("tone", "boolean", "Which tone?", json!([]))
                    ]))
                )
                .await
            ),
            classify_duplicate_question_message("tone"),
            "answers are keyed by name, so a repeat would overwrite the first answer"
        );

        assert_eq!(
            refusal_of(
                &run_classify(
                    &workspace,
                    &questions(json!([classify_question(
                        "tone",
                        "choice",
                        "How was it?",
                        json!([
                            { "id": Uuid::new_v4().to_string(), "name": "polite" },
                            { "id": Uuid::new_v4().to_string(), "name": "polite", "description": "twice" }
                        ])
                    )]))
                )
                .await
            ),
            classify_duplicate_option_message("tone", "polite"),
            "options key an object, so a repeat silently drops one"
        );

        assert_eq!(
            refusal_of(
                &run_classify(
                    &workspace,
                    &questions(json!([classify_question(
                        "tone",
                        "choice",
                        "",
                        json!([{ "id": Uuid::new_v4().to_string(), "name": "polite" }])
                    )]))
                )
                .await
            ),
            classify_missing_instructions_message("tone"),
            "the model is asked nothing when the instructions are blank"
        );

        assert_eq!(
            refusal_of(
                &run_classify(
                    &workspace,
                    &questions(json!([classify_question(
                        "tone",
                        "choice",
                        "How was it?",
                        json!([])
                    )]))
                )
                .await
            ),
            classify_no_options_message("tone"),
            "a choice question with no options cannot be answered"
        );

        assert_eq!(
            refusal_of(
                &run_classify(
                    &workspace,
                    &questions(json!([classify_question(
                        "quality",
                        "score",
                        "Score the thread",
                        json!([{ "id": Uuid::new_v4().to_string(), "name": "poor", "description": "" }])
                    )]))
                )
                .await
            ),
            classify_score_levels_message("quality"),
            "a score rubric floors at two levels"
        );

        assert_eq!(
            refusal_of(
                &run_classify(
                    &workspace,
                    &questions(json!([classify_question(
                        "quality",
                        "sentiment",
                        "How did it read?",
                        json!([])
                    )]))
                )
                .await
            ),
            classify_question_type_message("quality", Some("sentiment")),
            "a type outside the evaluation question types has no builder"
        );

        let answered = run_classify(
            &workspace,
            &questions(json!([classify_question(
                "tone",
                "boolean",
                "Is the customer angry?",
                json!([])
            )])),
        )
        .await;

        assert_eq!(
            refusal_of(&answered),
            CLASSIFY_MODEL_UNAVAILABLE_MESSAGE,
            "a well-formed evaluation stops at the model this build has no key for"
        );
        assert_eq!(
            answered["isUserError"],
            json!(true),
            "an unavailable evaluation model is reported to the author, not retried"
        );

        let guard = run_classify(
            &workspace,
            &classify_step(json!({
                "state": "An inbound support email.",
                "questions": [classify_question("tone", "boolean", "Is it angry?", json!([]))]
            })),
        )
        .await;

        assert_eq!(
            guard["isUserError"],
            json!(true),
            "the classify leg never reports a system error for an author mistake"
        );

        drop_workflow_workspace(&workspace).await;
    }

    #[tokio::test]
    async fn a_live_classify_step_reads_questions_a_previous_step_rendered() {
        let Some(url) = std::env::var("NUDGE_TEST_DATABASE_URL").ok() else {
            return;
        };
        let _guard = DB_TEST_LOCK.lock().await;
        let workspace = seeded_workflow_workspace(&url)
            .await
            .expect("workflow workspace");
        let machine = RunMachine::new(
            "run-1",
            "RUNNING",
            json!({
                "stepInfos": {
                    "boot-1": {
                        "status": "SUCCESS",
                        "result": {
                            "state": "A rendered support thread",
                            "rows": [
                                {
                                    "id": Uuid::new_v4().to_string(),
                                    "name": "tone",
                                    "type": "score",
                                    "instructions": "Rate the thread",
                                    "criteria": [
                                        { "id": Uuid::new_v4().to_string(), "name": "calm" },
                                        { "id": Uuid::new_v4().to_string(), "name": "sharp" }
                                    ]
                                }
                            ]
                        }
                    }
                }
            }),
        );
        let output = runner_of(&workspace)
            .run_step(
                &classify_step(json!({
                    "state": "{{boot-1.state}}",
                    "questions": "{{boot-1.rows}}"
                })),
                &machine,
            )
            .await;

        assert_eq!(
            output.error.as_deref(),
            Some(CLASSIFY_MODEL_UNAVAILABLE_MESSAGE),
            "the rendered rows are the question list the composer sees"
        );
        assert!(output.is_user_error);
        assert_eq!(output.result, None);
        assert!(output.step_log.is_none());

        drop_workflow_workspace(&workspace).await;
    }

    fn agent_step(input: Value) -> Value {
        json!({
            "id": "agent-1",
            "name": "Summarise the thread",
            "type": "AI_AGENT",
            "valid": true,
            "settings": { "input": input }
        })
    }

    async fn run_agent(workspace: &WorkflowWorkspace, step: &Value) -> Value {
        let machine = RunMachine::new("run-1", "RUNNING", json!({}));
        let output = runner_of(workspace).run_step(step, &machine).await;

        assert!(
            output.step_log.is_none(),
            "no agent run starts, so the step has nothing to report"
        );
        assert_eq!(
            output.result, None,
            "an agent step answers through a callback, not a return value"
        );

        json!({
            "error": output.error,
            "isUserError": output.is_user_error,
        })
    }

    #[tokio::test]
    async fn a_live_agent_step_refuses_before_an_agent_starts() {
        let Some(url) = std::env::var("NUDGE_TEST_DATABASE_URL").ok() else {
            return;
        };
        let _guard = DB_TEST_LOCK.lock().await;
        let workspace = seeded_workflow_workspace(&url)
            .await
            .expect("workflow workspace");

        let silent = run_agent(&workspace, &agent_step(json!({}))).await;

        assert_eq!(
            refusal_of(&silent),
            ai_agent_no_prompt_message("Summarise the thread"),
            "a step without an agent has nothing to answer until the author writes a prompt"
        );
        assert_eq!(
            silent["isUserError"],
            json!(true),
            "an empty step is the author's mistake, so the run is not retried"
        );

        assert_eq!(
            refusal_of(
                &run_agent(
                    &workspace,
                    &agent_step(json!({
                        "prompt": "Summarise",
                        "humanInputInstructions": "Ask the owner first"
                    }))
                )
                .await
            ),
            AI_AGENT_GENERATE_CONVERSATION_MESSAGE,
            "the conversation setting is refused before the prompt it hides is read"
        );

        assert_eq!(
            refusal_of(
                &run_agent(
                    &workspace,
                    &agent_step(json!({
                        "prompt": "Summarise",
                        "scope": {
                            "objectPermissions": [
                                { "objectUniversalIdentifier": "Person", "canRead": true },
                                { "objectUniversalIdentifier": "Person", "canUpdate": true }
                            ]
                        }
                    }))
                )
                .await
            ),
            AI_AGENT_SCOPE_REPEATED_MESSAGE,
            "two entries for one object leave the permission that applies ambiguous"
        );

        assert_eq!(
            refusal_of(
                &run_agent(
                    &workspace,
                    &agent_step(json!({
                        "agentId": AGENT,
                        "prompt": "Summarise",
                        "instructions": "Be brief"
                    }))
                )
                .await
            ),
            AI_AGENT_INLINE_CONFIG_MESSAGE,
            "an agent step takes its instructions from the agent it names"
        );

        assert_eq!(
            refusal_of(
                &run_agent(
                    &workspace,
                    &agent_step(json!({
                        "agentId": AGENT,
                        "prompt": "Summarise",
                        "instructions": "Be brief",
                        "workspaceMemberId": "the-ops-room"
                    }))
                )
                .await
            ),
            AI_AGENT_RECIPIENT_MESSAGE,
            "the recipient is read before the step configuration it would expose"
        );

        let blank = run_agent(
            &workspace,
            &agent_step(json!({
                "agentId": AGENT,
                "prompt": "Summarise",
                "instructions": "   ",
                "modelId": "",
                "workspaceMemberId": ""
            })),
        )
        .await;

        assert_eq!(
            refusal_of(&blank),
            AI_AGENT_RUN_UNAVAILABLE,
            "blank strings are what the builder stores for an unset field, so they name no agent"
        );

        let started = run_agent(
            &workspace,
            &agent_step(json!({ "agentId": AGENT, "prompt": "Summarise" })),
        )
        .await;

        assert_eq!(
            started["error"],
            json!(AI_AGENT_RUN_UNAVAILABLE),
            "a well-formed agent step stops at the runner this build has no agent for"
        );
        assert_eq!(
            started["isUserError"],
            json!(false),
            "a missing agent runner is not the author's mistake, so the run may retry"
        );

        drop_workflow_workspace(&workspace).await;
    }

    #[tokio::test]
    async fn a_live_agent_step_reads_a_recipient_a_previous_step_rendered() {
        let Some(url) = std::env::var("NUDGE_TEST_DATABASE_URL").ok() else {
            return;
        };
        let _guard = DB_TEST_LOCK.lock().await;
        let workspace = seeded_workflow_workspace(&url)
            .await
            .expect("workflow workspace");
        let machine = RunMachine::new(
            "run-1",
            "RUNNING",
            json!({
                "stepInfos": {
                    "boot-1": {
                        "status": "SUCCESS",
                        "result": {
                            "member": RECIPIENT,
                            "brief": "Summarise this thread",
                            "room": "the-ops-room"
                        }
                    }
                }
            }),
        );
        let runner = runner_of(&workspace);

        let member = runner
            .run_step(
                &agent_step(json!({
                    "agentId": AGENT,
                    "prompt": "{{boot-1.brief}}",
                    "workspaceMemberId": "{{boot-1.member}}"
                })),
                &machine,
            )
            .await;
        let stranger = runner
            .run_step(
                &agent_step(json!({
                    "agentId": AGENT,
                    "prompt": "{{boot-1.brief}}",
                    "workspaceMemberId": "{{boot-1.room}}"
                })),
                &machine,
            )
            .await;

        assert_eq!(
            member.error.as_deref(),
            Some(AI_AGENT_RUN_UNAVAILABLE),
            "a rendered member id is a recipient the step can be addressed to"
        );
        assert_eq!(
            stranger.error.as_deref(),
            Some(AI_AGENT_RECIPIENT_MESSAGE),
            "the rendered value is checked as a member id, not the template the author typed"
        );
        assert!(stranger.is_user_error);
        assert_eq!(stranger.result, None);
        assert!(stranger.step_log.is_none());

        drop_workflow_workspace(&workspace).await;
    }

    #[tokio::test]
    async fn a_live_step_of_an_unknown_type_reports_the_reference_frame() {
        let Some(url) = std::env::var("NUDGE_TEST_DATABASE_URL").ok() else {
            return;
        };
        let _guard = DB_TEST_LOCK.lock().await;
        let workspace = seeded_workflow_workspace(&url)
            .await
            .expect("workflow workspace");
        let machine = RunMachine::new("run-1", "RUNNING", json!({}));
        let step = json!({
            "id": STEP,
            "name": "Run a step the executor does not know",
            "type": "NOT_A_STEP_TYPE",
            "valid": true,
            "settings": { "input": {} },
        });
        let output = runner_of(&workspace).run_step(&step, &machine).await;

        assert_eq!(
            output.error.as_deref(),
            Some("Workflow step executor not found for step type 'NOT_A_STEP_TYPE'"),
            "the reference factory throws this message for a type outside its switch"
        );
        assert_eq!(
            output.code,
            Some(WorkflowStepExecutorErrorCode::InvalidStepType),
            "the refusal is the INVALID_STEP_TYPE exception, not a generic step failure"
        );
        assert!(
            output.is_user_error,
            "INVALID_STEP_TYPE is on the user-facing list, so the reference refuses without retrying"
        );
        assert_eq!(output.result, None);

        let patch = output.step_info_patch();
        let mut keys = patch
            .as_object()
            .expect("the step info patch is an object")
            .keys()
            .collect::<Vec<&String>>();
        keys.sort();

        assert_eq!(
            keys,
            vec![&String::from("error"), &String::from("status")],
            "the reference persists status and error only and keeps the code in the thrown exception"
        );

        drop_workflow_workspace(&workspace).await;
    }

    #[tokio::test]
    async fn a_live_step_without_an_action_type_keeps_the_reference_wording() {
        let Some(url) = std::env::var("NUDGE_TEST_DATABASE_URL").ok() else {
            return;
        };
        let _guard = DB_TEST_LOCK.lock().await;
        let workspace = seeded_workflow_workspace(&url)
            .await
            .expect("workflow workspace");
        let runner = runner_of(&workspace);
        let machine = RunMachine::new("run-1", "RUNNING", json!({}));
        let missing = runner
            .run_step(
                &json!({ "id": STEP, "name": "A step with no type", "valid": true }),
                &machine,
            )
            .await;
        let null_type = runner
            .run_step(
                &json!({
                    "id": STEP,
                    "name": "A step with a null type",
                    "type": Value::Null,
                    "valid": true,
                }),
                &machine,
            )
            .await;

        assert_eq!(
            missing.error.as_deref(),
            Some("Workflow step executor not found for step type 'undefined'"),
            "the reference interpolates an absent stepType, so the nameless step reads undefined"
        );
        assert_eq!(
            null_type.error.as_deref(),
            Some("Workflow step executor not found for step type 'null'"),
            "an explicit null type renders as null rather than falling back to the parser"
        );

        drop_workflow_workspace(&workspace).await;
    }
}
