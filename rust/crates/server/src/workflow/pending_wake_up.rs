use chrono::{DateTime, SecondsFormat, Utc};
use serde_json::{Map, Value};
use sqlx::PgPool;
use uuid::Uuid;

use crate::workflow::actions::exec::WAIT_CALLBACK_TYPE;
use crate::workflow::runner::machine::RunMachine;
use crate::workflow::runner::status::{RUN_STATUS_RUNNING, STEP_STATUS_PENDING, STEP_STATUS_RUNNING};

pub const OWNER_TYPE_WORKFLOW_STEP: &str = "WORKFLOW_STEP";
pub const PENDING_WAKE_UP_RETRY_BASE_DELAY_MS: u64 = 2_000;
pub const PENDING_WAKE_UP_RETRY_MAX_DELAY_MS: u64 = 60_000;
pub const RESUME_PENDING_WAKE_UP_JOB_NAME: &str = "ResumePendingWakeUpJob";
pub const RECORD_READ_MAX_ATTEMPTS: u32 = 8;
pub const OVERDUE_GRACE_INTERVAL: &str = "5 minutes";
pub const OVERDUE_WAKE_UPS_BATCH_SIZE: i64 = 1_000;
pub const WAKE_CONDITION_TIME: &str = "TIME";
pub const WAKE_CONDITION_EVENT: &str = "EVENT";
pub const WAKE_CONDITION_ANSWER: &str = "ANSWER";
pub const WAKE_OUTCOME_TIME_ELAPSED: &str = "TIME_ELAPSED";
pub const WAKE_OUTCOME_EVENT_RECEIVED: &str = "EVENT_RECEIVED";
pub const WAKE_OUTCOME_EXPIRED: &str = "EXPIRED";
pub const WAKE_OUTCOME_ANSWERED: &str = "ANSWERED";

const PENDING_WAKE_UP_COLUMNS: &str = "id, \"ownerType\", \"ownerId\", \"ownerKey\", condition, \
    \"eventName\", \"resumeAt\", payload";

type PendingWakeUpRowTuple = (
    Uuid,
    String,
    Uuid,
    String,
    Value,
    Option<String>,
    Option<DateTime<Utc>>,
    Option<Value>,
);

#[derive(Debug, Clone, PartialEq)]
pub struct PendingWakeUpRow {
    pub id: Uuid,
    pub owner_type: String,
    pub owner_id: Uuid,
    pub owner_key: String,
    pub condition: Value,
    pub event_name: Option<String>,
    pub resume_at: Option<DateTime<Utc>>,
    pub payload: Option<Value>,
}

impl PendingWakeUpRow {
    pub fn parsed_condition(&self) -> Option<WakeCondition> {
        WakeCondition::from_json(&self.condition)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum WakeCondition {
    Time { resume_at: String },
    Event {
        event_name: String,
        record_id: Option<String>,
        updated_fields: Option<Vec<String>>,
        expires_at: Option<String>,
    },
    Answer {
        thread_id: String,
        tool_call_id: Option<String>,
    },
}

impl WakeCondition {
    pub fn to_json(&self) -> Value {
        let mut condition = Map::new();

        match self {
            Self::Time { resume_at } => {
                condition.insert(
                    String::from("type"),
                    Value::String(String::from(WAKE_CONDITION_TIME)),
                );
                condition.insert(
                    String::from("resumeAt"),
                    Value::String(resume_at.clone()),
                );
            }
            Self::Event {
                event_name,
                record_id,
                updated_fields,
                expires_at,
            } => {
                condition.insert(
                    String::from("type"),
                    Value::String(String::from(WAKE_CONDITION_EVENT)),
                );
                condition.insert(
                    String::from("eventName"),
                    Value::String(event_name.clone()),
                );

                if let Some(record_id) = record_id {
                    condition.insert(
                        String::from("recordId"),
                        Value::String(record_id.clone()),
                    );
                }

                if let Some(updated_fields) = updated_fields {
                    condition.insert(
                        String::from("updatedFields"),
                        Value::Array(
                            updated_fields
                                .iter()
                                .map(|field| Value::String(field.clone()))
                                .collect(),
                        ),
                    );
                }

                if let Some(expires_at) = expires_at {
                    condition.insert(
                        String::from("expiresAt"),
                        Value::String(expires_at.clone()),
                    );
                }
            }
            Self::Answer {
                thread_id,
                tool_call_id,
            } => {
                condition.insert(
                    String::from("type"),
                    Value::String(String::from(WAKE_CONDITION_ANSWER)),
                );
                condition.insert(
                    String::from("threadId"),
                    Value::String(thread_id.clone()),
                );

                if let Some(tool_call_id) = tool_call_id {
                    condition.insert(
                        String::from("toolCallId"),
                        Value::String(tool_call_id.clone()),
                    );
                }
            }
        }

        Value::Object(condition)
    }

    pub fn from_json(value: &Value) -> Option<WakeCondition> {
        match value.get("type").and_then(Value::as_str)? {
            WAKE_CONDITION_TIME => Some(Self::Time {
                resume_at: value.get("resumeAt").and_then(Value::as_str)?.to_string(),
            }),
            WAKE_CONDITION_EVENT => Some(Self::Event {
                event_name: value.get("eventName").and_then(Value::as_str)?.to_string(),
                record_id: value
                    .get("recordId")
                    .and_then(Value::as_str)
                    .map(String::from),
                updated_fields: string_array(value.get("updatedFields")),
                expires_at: value
                    .get("expiresAt")
                    .and_then(Value::as_str)
                    .map(String::from),
            }),
            WAKE_CONDITION_ANSWER => Some(Self::Answer {
                thread_id: value.get("threadId").and_then(Value::as_str)?.to_string(),
                tool_call_id: value
                    .get("toolCallId")
                    .and_then(Value::as_str)
                    .map(String::from),
            }),
            _ => None,
        }
    }

    pub fn from_wait(wait: &Value) -> Option<WakeCondition> {
        match wait.get("type").and_then(Value::as_str) {
            Some(WAIT_CALLBACK_TYPE) => None,
            _ => Self::from_json(wait),
        }
    }

    pub fn resume_at_ms(&self) -> Option<i64> {
        match self {
            Self::Time { resume_at } => parse_js_date_ms(resume_at),
            Self::Event { expires_at, .. } => {
                expires_at.as_deref().and_then(parse_js_date_ms)
            }
            Self::Answer { .. } => None,
        }
    }

    pub fn event_name(&self) -> Option<&str> {
        match self {
            Self::Event { event_name, .. } => Some(event_name.as_str()),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct WakeEvent {
    pub event_name: String,
    pub record_id: String,
    pub record: Value,
    pub before: Option<Value>,
    pub updated_fields: Option<Vec<String>>,
}

impl WakeEvent {
    pub fn to_json(&self) -> Value {
        let mut event = Map::new();

        event.insert(
            String::from("eventName"),
            Value::String(self.event_name.clone()),
        );
        event.insert(
            String::from("recordId"),
            Value::String(self.record_id.clone()),
        );
        event.insert(String::from("record"), self.record.clone());

        if let Some(before) = &self.before {
            event.insert(String::from("before"), before.clone());
        }

        if let Some(updated_fields) = &self.updated_fields {
            event.insert(
                String::from("updatedFields"),
                Value::Array(
                    updated_fields
                        .iter()
                        .map(|field| Value::String(field.clone()))
                        .collect(),
                ),
            );
        }

        Value::Object(event)
    }

    pub fn from_json(value: &Value) -> Option<WakeEvent> {
        Some(WakeEvent {
            event_name: value.get("eventName").and_then(Value::as_str)?.to_string(),
            record_id: value.get("recordId").and_then(Value::as_str)?.to_string(),
            record: value.get("record").cloned().unwrap_or(Value::Null),
            before: value.get("before").filter(|v| !v.is_null()).cloned(),
            updated_fields: string_array(value.get("updatedFields")),
        })
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum WakeAnswer {
    Result(Value),
    Error(String),
}

impl WakeAnswer {
    pub fn to_json(&self) -> Value {
        match self {
            Self::Result(result) => Value::Object(Map::from_iter([(
                String::from("result"),
                result.clone(),
            )])),
            Self::Error(error) => Value::Object(Map::from_iter([(
                String::from("error"),
                Value::String(error.clone()),
            )])),
        }
    }

    pub fn from_json(value: &Value) -> Option<WakeAnswer> {
        if let Some(error) = value.get("error").and_then(Value::as_str) {
            return Some(Self::Error(error.to_string()));
        }

        value
            .get("result")
            .cloned()
            .filter(|result| result.is_object())
            .map(Self::Result)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum WakeOutcome {
    TimeElapsed,
    EventReceived(WakeEvent),
    Expired,
    Answered(WakeAnswer),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OwnerWaitingState {
    Waiting,
    NotReady,
    Gone,
}

#[derive(Debug, Clone, PartialEq)]
pub struct OverdueWakeUp {
    pub id: Uuid,
    pub workspace_id: Uuid,
    pub owner_type: String,
    pub owner_id: Uuid,
}

pub fn compute_pending_wake_up_retry_delay_ms(attempt: u32) -> u64 {
    let shift = attempt.min(20);
    let delay = PENDING_WAKE_UP_RETRY_BASE_DELAY_MS.saturating_mul(1_u64 << shift);

    delay.min(PENDING_WAKE_UP_RETRY_MAX_DELAY_MS)
}

pub fn pending_wake_up_delay_ms(resume_at_ms: Option<i64>, now_ms: i64) -> u64 {
    resume_at_ms
        .map(|resume_at| resume_at.saturating_sub(now_ms).max(0) as u64)
        .unwrap_or(0)
}

pub fn string_array(value: Option<&Value>) -> Option<Vec<String>> {
    Some(
        value?
            .as_array()?
            .iter()
            .filter_map(Value::as_str)
            .map(String::from)
            .collect(),
    )
}

pub fn parse_js_date_ms(raw: &str) -> Option<i64> {
    match DateTime::parse_from_rfc3339(raw) {
        Ok(parsed) => Some(parsed.timestamp_millis()),
        Err(_) => chrono::NaiveDate::parse_from_str(raw, "%Y-%m-%d")
            .ok()
            .map(|date| date.and_time(chrono::NaiveTime::MIN).and_utc().timestamp_millis()),
    }
}

pub fn iso_from_millis(epoch_ms: i64) -> String {
    match DateTime::<Utc>::from_timestamp_millis(epoch_ms) {
        Some(value) => value.to_rfc3339_opts(SecondsFormat::Millis, true),
        None => String::from("Invalid Date"),
    }
}

pub fn event_property<'a>(event: &'a Value, key: &str) -> Option<&'a Value> {
    event
        .get("properties")
        .and_then(|properties| properties.get(key))
        .filter(|value| !value.is_null())
}

pub fn build_pending_wake_up_event(event_name: &str, event: &Value) -> WakeEvent {
    let after = event_property(event, "after");
    let before = event_property(event, "before");
    let updated_fields = event_property(event, "updatedFields").and_then(Value::as_array).map(
        |fields| {
            fields
                .iter()
                .filter_map(Value::as_str)
                .map(String::from)
                .collect::<Vec<String>>()
        },
    );

    WakeEvent {
        event_name: event_name.to_string(),
        record_id: event
            .get("recordId")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_string(),
        record: after
            .or(before)
            .cloned()
            .unwrap_or_else(|| Value::Object(Map::new())),
        before: match (after, before) {
            (Some(_), Some(before)) => Some(before.clone()),
            _ => None,
        },
        updated_fields,
    }
}

pub fn restrict_event_to_readable_record(
    event: &WakeEvent,
    readable_record: &Value,
) -> WakeEvent {
    let readable_field_names = readable_record
        .as_object()
        .map(|record| record.keys().cloned().collect::<Vec<String>>())
        .unwrap_or_default();
    let is_readable_field = |field_name: &str| readable_field_names.iter().any(|name| name == field_name);

    WakeEvent {
        event_name: event.event_name.clone(),
        record_id: event.record_id.clone(),
        record: readable_record.clone(),
        before: event.before.as_ref().map(|before| {
            Value::Object(
                before
                    .as_object()
                    .into_iter()
                    .flat_map(|object| object.iter())
                    .filter(|(field, _)| is_readable_field(field.as_str()))
                    .map(|(field, value)| (field.clone(), value.clone()))
                    .collect(),
            )
        }),
        updated_fields: event.updated_fields.as_ref().map(|fields| {
            fields
                .iter()
                .filter(|field| is_readable_field(field.as_str()))
                .cloned()
                .collect::<Vec<String>>()
        }),
    }
}

pub fn does_event_match(condition: &WakeCondition, event: &Value) -> bool {    let WakeCondition::Event {
        record_id,
        updated_fields,
        ..
    } = condition
    else {
        return false;
    };

    if let Some(record_id) = record_id {
        if !record_id.is_empty()
            && event
                .get("recordId")
                .and_then(Value::as_str)
                .is_none_or(|candidate| candidate != record_id.as_str())
        {
            return false;
        }
    }

    let Some(condition_fields) = updated_fields else {
        return true;
    };

    if condition_fields.is_empty() {
        return true;
    }

    let event_fields = event_property(event, "updatedFields")
        .and_then(Value::as_array)
        .map(|fields| {
            fields
                .iter()
                .filter_map(Value::as_str)
                .collect::<Vec<&str>>()
        })
        .unwrap_or_default();

    condition_fields
        .iter()
        .any(|field| event_fields.contains(&field.as_str()))
}

pub fn build_pending_wake_up_outcome(
    condition: &WakeCondition,
    event: Option<WakeEvent>,
    answer: Option<WakeAnswer>,
) -> WakeOutcome {
    if let Some(answer) = answer {
        return WakeOutcome::Answered(answer);
    }

    if let Some(event) = event {
        return WakeOutcome::EventReceived(event);
    }

    match condition {
        WakeCondition::Time { .. } => WakeOutcome::TimeElapsed,
        _ => WakeOutcome::Expired,
    }
}

pub fn build_default_wait_result(outcome: &WakeOutcome) -> Value {
    match outcome {
        WakeOutcome::TimeElapsed => Value::Object(Map::from_iter([(
            String::from("success"),
            Value::Bool(true),
        )])),
        WakeOutcome::EventReceived(event) => {
            let mut result = Map::new();

            result.insert(String::from("hasTimedOut"), Value::Bool(false));

            if let Value::Object(event) = event.to_json() {
                result.extend(event);
            }

            Value::Object(result)
        }
        WakeOutcome::Expired => Value::Object(Map::from_iter([(
            String::from("hasTimedOut"),
            Value::Bool(true),
        )])),
        WakeOutcome::Answered(answer) => answer.to_json(),
    }
}

pub fn owner_state_of(machine: &RunMachine, step_id: &str) -> OwnerWaitingState {
    if machine.status != RUN_STATUS_RUNNING {
        return OwnerWaitingState::Gone;
    }

    let step = machine
        .step_infos()
        .get(step_id)
        .and_then(Value::as_object)
        .cloned();

    let Some(step) = step else {
        return OwnerWaitingState::Gone;
    };

    match step.get("status").and_then(Value::as_str) {
        Some(STEP_STATUS_RUNNING) => OwnerWaitingState::NotReady,
        Some(STEP_STATUS_PENDING) if step.get("error").is_none_or(Value::is_null) => {
            OwnerWaitingState::Waiting
        }
        _ => OwnerWaitingState::Gone,
    }
}

pub fn wake_up_step_payload(step: &Value) -> Value {
    Value::Object(Map::from_iter([
        (
            String::from("id"),
            step.get("id").cloned().unwrap_or(Value::Null),
        ),
        (
            String::from("name"),
            step.get("name").cloned().unwrap_or(Value::Null),
        ),
        (
            String::from("type"),
            step.get("type").cloned().unwrap_or(Value::Null),
        ),
    ]))
}

fn map_row(row: PendingWakeUpRowTuple) -> PendingWakeUpRow {    let (id, owner_type, owner_id, owner_key, condition, event_name, resume_at, payload) = row;

    PendingWakeUpRow {
        id,
        owner_type,
        owner_id,
        owner_key,
        condition,
        event_name,
        resume_at,
        payload,
    }
}

pub async fn arm_wake_up(
    pool: &PgPool,
    workspace_id: Uuid,
    owner_id: Uuid,
    owner_key: &str,
    condition: &WakeCondition,
    payload: Option<&Value>,
) -> Result<PendingWakeUpRow, String> {
    let wake_up_id = Uuid::new_v4();
    let resume_at = condition
        .resume_at_ms()
        .and_then(|millis| DateTime::<Utc>::from_timestamp_millis(millis));
    let event_name = condition
        .event_name()
        .map(|event_name| event_name.to_string());
    let condition_json = condition.to_json();

    let row = sqlx::query_as::<_, PendingWakeUpRowTuple>(
        "INSERT INTO core.\"pendingWakeUp\" \
            (\"workspaceId\", id, \"ownerType\", \"ownerId\", \"ownerKey\", condition, \
             \"eventName\", \"resumeAt\", payload) \
         VALUES ($1, $2, $3, $4, $5, $6::jsonb, $7, $8, $9::jsonb) \
         ON CONFLICT (\"ownerType\", \"ownerId\", \"ownerKey\") DO UPDATE SET \
            id = EXCLUDED.id, condition = EXCLUDED.condition, \"eventName\" = EXCLUDED.\"eventName\", \
            \"resumeAt\" = EXCLUDED.\"resumeAt\", payload = EXCLUDED.payload \
         RETURNING id, \"ownerType\", \"ownerId\", \"ownerKey\", condition, \"eventName\", \
                   \"resumeAt\", payload",
    )
    .bind(workspace_id)
    .bind(wake_up_id)
    .bind(OWNER_TYPE_WORKFLOW_STEP)
    .bind(owner_id)
    .bind(owner_key)
    .bind(condition_json.to_string())
    .bind(event_name)
    .bind(resume_at)
    .bind(payload.map(|value| value.to_string()))
    .fetch_one(pool)
    .await
    .map_err(|error| error.to_string())?;

    Ok(map_row(row))
}

pub async fn rearm_wake_up(
    pool: &PgPool,
    workspace_id: Uuid,
    wake_up_id: Uuid,
    resume_at: &DateTime<Utc>,
) -> Result<Option<Uuid>, String> {
    let next_id = Uuid::new_v4();
    let condition = WakeCondition::Time {
        resume_at: resume_at.to_rfc3339_opts(SecondsFormat::Millis, true),
    };

    let row = sqlx::query_as::<_, (Uuid,)>(
        "UPDATE core.\"pendingWakeUp\" SET id = $1, condition = $2::jsonb, \"resumeAt\" = $3, \
            \"eventName\" = NULL \
         WHERE id = $4 AND \"workspaceId\" = $5 RETURNING id",
    )
    .bind(next_id)
    .bind(condition.to_json().to_string())
    .bind(resume_at)
    .bind(wake_up_id)
    .bind(workspace_id)
    .fetch_optional(pool)
    .await
    .map_err(|error| error.to_string())?;

    Ok(row.map(|(id,)| id))
}

pub async fn find_wake_up(
    pool: &PgPool,
    workspace_id: Uuid,
    wake_up_id: Uuid,
) -> Result<Option<PendingWakeUpRow>, String> {
    let sql = format!(
        "SELECT {PENDING_WAKE_UP_COLUMNS} FROM core.\"pendingWakeUp\" \
         WHERE id = $1 AND \"workspaceId\" = $2"
    );
    let row = sqlx::query_as::<_, PendingWakeUpRowTuple>(sqlx::AssertSqlSafe(sql))
        .bind(wake_up_id)
        .bind(workspace_id)
        .fetch_optional(pool)
        .await
        .map_err(|error| error.to_string())?;

    Ok(row.map(map_row))
}

pub async fn claim_wake_up(
    pool: &PgPool,
    workspace_id: Uuid,
    wake_up_id: Uuid,
) -> Result<Option<PendingWakeUpRow>, String> {
    let sql = format!(
        "DELETE FROM core.\"pendingWakeUp\" WHERE id = $1 AND \"workspaceId\" = $2 \
         RETURNING {PENDING_WAKE_UP_COLUMNS}"
    );
    let row = sqlx::query_as::<_, PendingWakeUpRowTuple>(sqlx::AssertSqlSafe(sql))
        .bind(wake_up_id)
        .bind(workspace_id)
        .fetch_optional(pool)
        .await
        .map_err(|error| error.to_string())?;

    Ok(row.map(map_row))
}

pub async fn cancel_step_waits(
    pool: &PgPool,
    workspace_id: Uuid,
    owner_id: Uuid,
    owner_key: &str,
) -> Result<Vec<PendingWakeUpRow>, String> {
    let sql = format!(
        "DELETE FROM core.\"pendingWakeUp\" WHERE \"ownerType\" = $1 AND \"ownerId\" = $2 \
         AND \"ownerKey\" = $3 RETURNING {PENDING_WAKE_UP_COLUMNS}"
    );
    let rows = sqlx::query_as::<_, PendingWakeUpRowTuple>(sqlx::AssertSqlSafe(sql))
        .bind(OWNER_TYPE_WORKFLOW_STEP)
        .bind(owner_id)
        .bind(owner_key)
        .fetch_all(pool)
        .await
        .map_err(|error| error.to_string())?;

    Ok(rows.into_iter().map(map_row).collect())
}

pub async fn cancel_run_waits(
    pool: &PgPool,
    workspace_id: Uuid,
    owner_id: Uuid,
) -> Result<usize, String> {
    let result = sqlx::query(
        "DELETE FROM core.\"pendingWakeUp\" WHERE \"ownerType\" = $1 AND \"ownerId\" = $2",
    )
    .bind(OWNER_TYPE_WORKFLOW_STEP)
    .bind(owner_id)
    .execute(pool)
    .await
    .map_err(|error| error.to_string())?;

    Ok(result.rows_affected() as usize)
}

pub async fn find_event_wake_ups(
    pool: &PgPool,
    workspace_id: Uuid,
    event_name: &str,
) -> Result<Vec<PendingWakeUpRow>, String> {
    let sql = format!(
        "SELECT {PENDING_WAKE_UP_COLUMNS} FROM core.\"pendingWakeUp\" \
         WHERE \"workspaceId\" = $1 AND \"eventName\" = $2"
    );
    let rows = sqlx::query_as::<_, PendingWakeUpRowTuple>(sqlx::AssertSqlSafe(sql))
        .bind(workspace_id)
        .bind(event_name)
        .fetch_all(pool)
        .await
        .map_err(|error| error.to_string())?;

    Ok(rows.into_iter().map(map_row).collect())
}

pub async fn find_answer_wake_up(
    pool: &PgPool,
    workspace_id: Uuid,
    thread_id: &str,
    tool_call_id: &str,
) -> Result<Option<PendingWakeUpRow>, String> {
    let condition = Value::Object(Map::from_iter([
        (
            String::from("type"),
            Value::String(String::from(WAKE_CONDITION_ANSWER)),
        ),
        (
            String::from("threadId"),
            Value::String(thread_id.to_string()),
        ),
    ]));
    let sql = format!(
        "SELECT {PENDING_WAKE_UP_COLUMNS} FROM core.\"pendingWakeUp\" \
         WHERE \"workspaceId\" = $1 AND condition @> $2::jsonb \
         AND COALESCE(condition ->> 'toolCallId', $3) = $3 LIMIT 1"
    );
    let row = sqlx::query_as::<_, PendingWakeUpRowTuple>(sqlx::AssertSqlSafe(sql))
        .bind(workspace_id)
        .bind(condition.to_string())
        .bind(tool_call_id)
        .fetch_optional(pool)
        .await
        .map_err(|error| error.to_string())?;

    Ok(row.map(map_row))
}

pub async fn update_wake_up_payload(
    pool: &PgPool,
    workspace_id: Uuid,
    wake_up_id: Uuid,
    payload: &Value,
) -> Result<bool, String> {
    let row = sqlx::query_as::<_, (Uuid,)>(
        "UPDATE core.\"pendingWakeUp\" SET payload = $1::jsonb \
         WHERE id = $2 AND \"workspaceId\" = $3 RETURNING id",
    )
    .bind(payload.to_string())
    .bind(wake_up_id)
    .bind(workspace_id)
    .fetch_optional(pool)
    .await
    .map_err(|error| error.to_string())?;

    Ok(row.is_some())
}

pub async fn find_overdue_wake_ups(
    pool: &PgPool,
    grace_interval: &str,
    limit: i64,
) -> Result<Vec<OverdueWakeUp>, String> {
    let rows = sqlx::query_as::<_, (Uuid, Uuid, String, Uuid)>(
        "SELECT id, \"workspaceId\", \"ownerType\", \"ownerId\" FROM core.\"pendingWakeUp\" \
         WHERE \"resumeAt\" < now() - $1::interval ORDER BY \"resumeAt\" ASC LIMIT $2",
    )
    .bind(grace_interval)
    .bind(limit)
    .fetch_all(pool)
    .await
    .map_err(|error| error.to_string())?;

    Ok(rows
        .into_iter()
        .map(|(id, workspace_id, owner_type, owner_id)| OverdueWakeUp {
            id,
            workspace_id,
            owner_type,
            owner_id,
        })
        .collect())
}

pub fn wake_up_is_overdue(row: &PendingWakeUpRow, now_ms: i64) -> bool {
    row.resume_at
        .map(|resume_at| resume_at.timestamp_millis() <= now_ms)
        .unwrap_or(false)
}

#[cfg(test)]
mod tests {
    use super::*;

    use crate::workflow::runner::status::STEP_STATUS_SUCCESS as STEP_STATUS_SUCCESS_NAME;
    use serde_json::json;

    fn machine_with_step(run_status: &str, step: Option<Value>) -> RunMachine {
        let state = match step {
            Some(step) => json!({ "stepInfos": { "step-1": step } }),
            None => json!({ "stepInfos": {} }),
        };

        RunMachine::new("11111111-1111-4111-8111-111111111111", run_status, state)
    }

    fn step_info(status: &str) -> Value {
        json!({ "status": status })
    }

    #[test]
    fn a_time_condition_serialises_type_then_resume_at() {
        let condition = WakeCondition::Time {
            resume_at: String::from("2026-12-03T10:00:00.000Z"),
        };
        let json = condition.to_json();

        assert_eq!(
            serde_json::to_string(&json).expect("serialising the condition"),
            String::from(r#"{"type":"TIME","resumeAt":"2026-12-03T10:00:00.000Z"}"#)
        );
        assert_eq!(WakeCondition::from_json(&json), Some(condition));
    }

    #[test]
    fn an_event_condition_omits_the_keys_the_step_did_not_declare() {
        let condition = WakeCondition::Event {
            event_name: String::from("person.updated"),
            record_id: None,
            updated_fields: Some(vec![String::from("city")]),
            expires_at: Some(String::from("2026-12-04T10:00:00.000Z")),
        };
        let json = condition.to_json();

        assert_eq!(
            json.as_object()
                .expect("an object condition")
                .keys()
                .cloned()
                .collect::<Vec<String>>(),
            vec![
                String::from("type"),
                String::from("eventName"),
                String::from("updatedFields"),
                String::from("expiresAt"),
            ]
        );
        assert_eq!(WakeCondition::from_json(&json), Some(condition));
    }

    #[test]
    fn an_answer_condition_keeps_its_optional_tool_call() {
        let without_call = WakeCondition::Answer {
            thread_id: String::from("thread-1"),
            tool_call_id: None,
        };
        let with_call = WakeCondition::Answer {
            thread_id: String::from("thread-1"),
            tool_call_id: Some(String::from("call-1")),
        };

        assert_eq!(
            with_call.to_json(),
            json!({ "type": "ANSWER", "threadId": "thread-1", "toolCallId": "call-1" })
        );
        assert_eq!(
            WakeCondition::from_json(&without_call.to_json()),
            Some(without_call)
        );
    }

    #[test]
    fn a_callback_wait_is_not_a_storable_condition() {
        assert_eq!(
            WakeCondition::from_wait(&json!({ "type": "CALLBACK" })),
            None
        );
        assert_eq!(
            WakeCondition::from_wait(&json!({ "type": "TIME", "resumeAt": "later" })).map(|c| matches!(c, WakeCondition::Time { .. })),
            Some(true)
        );
    }

    #[test]
    fn only_time_and_expiring_event_conditions_schedule_a_resume() {
        assert_eq!(
            WakeCondition::Time {
                resume_at: String::from("2026-12-03T10:00:00.000Z")
            }
            .resume_at_ms(),
            DateTime::parse_from_rfc3339("2026-12-03T10:00:00.000Z")
                .expect("a date")
                .timestamp_millis()
        );
        assert_eq!(
            WakeCondition::Event {
                event_name: String::from("person.updated"),
                record_id: None,
                updated_fields: None,
                expires_at: None,
            }
            .resume_at_ms(),
            None
        );
        assert_eq!(
            WakeCondition::Answer {
                thread_id: String::from("thread-1"),
                tool_call_id: None,
            }
            .resume_at_ms(),
            None
        );
    }

    #[test]
    fn the_retry_delay_doubles_from_two_seconds_and_caps_at_one_minute() {
        assert_eq!(compute_pending_wake_up_retry_delay_ms(0), 2_000);
        assert_eq!(compute_pending_wake_up_retry_delay_ms(1), 4_000);
        assert_eq!(compute_pending_wake_up_retry_delay_ms(2), 8_000);
        assert_eq!(compute_pending_wake_up_retry_delay_ms(4), 32_000);
        assert_eq!(compute_pending_wake_up_retry_delay_ms(5), 60_000);
        assert_eq!(
            compute_pending_wake_up_retry_delay_ms(60),
            PENDING_WAKE_UP_RETRY_MAX_DELAY_MS
        );
    }

    #[test]
    fn a_resume_time_in_the_past_schedules_no_delay() {
        assert_eq!(pending_wake_up_delay_ms(Some(1_000), 5_000), 0);
        assert_eq!(pending_wake_up_delay_ms(Some(9_000), 5_000), 4_000);
        assert_eq!(pending_wake_up_delay_ms(None, 5_000), 0);
    }

    #[test]
    fn a_field_filter_only_matches_events_reporting_changed_fields() {
        let condition = WakeCondition::Event {
            event_name: String::from("person.updated"),
            record_id: Some(String::from("record-1")),
            updated_fields: Some(vec![String::from("city")]),
            expires_at: None,
        };

        assert!(!does_event_match(
            &WakeCondition::Time {
                resume_at: String::from("later")
            },
            &json!({ "recordId": "record-1" })
        ));
        assert!(!does_event_match(
            &condition,
            &json!({ "recordId": "other", "properties": { "updatedFields": ["city"] } })
        ));
        assert!(!does_event_match(
            &condition,
            &json!({ "recordId": "record-1", "properties": { "updatedFields": ["name"] } })
        ));
        assert!(!does_event_match(
            &condition,
            &json!({ "recordId": "record-1", "properties": {} })
        ));
        assert!(does_event_match(
            &condition,
            &json!({ "recordId": "record-1", "properties": { "updatedFields": ["city", "name"] } })
        ));

        let unfiltered = WakeCondition::Event {
            event_name: String::from("person.updated"),
            record_id: None,
            updated_fields: None,
            expires_at: None,
        };

        assert!(does_event_match(&unfiltered, &json!({ "recordId": "record-1" })));
    }

    #[test]
    fn an_event_reports_the_record_after_the_change_and_keeps_the_before_only_for_updates() {
        let update = build_pending_wake_up_event(
            "person.updated",
            &json!({
                "recordId": "record-1",
                "properties": {
                    "after": { "id": "record-1", "city": "Madrid" },
                    "before": { "id": "record-1", "city": "Berlin" },
                    "updatedFields": ["city"]
                }
            }),
        );

        assert_eq!(
            update.to_json(),
            json!({
                "eventName": "person.updated",
                "recordId": "record-1",
                "record": { "id": "record-1", "city": "Madrid" },
                "before": { "id": "record-1", "city": "Berlin" },
                "updatedFields": ["city"]
            })
        );

        let create = build_pending_wake_up_event(
            "person.created",
            &json!({ "recordId": "record-2", "properties": { "after": { "id": "record-2" } } }),
        );

        assert_eq!(
            create.to_json(),
            json!({
                "eventName": "person.created",
                "recordId": "record-2",
                "record": { "id": "record-2" }
            }),
            "a create reports no previous record and no changed fields"
        );

        let destroy = build_pending_wake_up_event(
            "person.destroyed",
            &json!({ "recordId": "record-3", "properties": { "before": { "id": "record-3" } } }),
        );

        assert_eq!(
            destroy.record,
            json!({ "id": "record-3" }),
            "a deleted record reports the record before it was deleted"
        );

        let bare = build_pending_wake_up_event("person.created", &json!({ "recordId": "r" }));

        assert_eq!(bare.record, json!({}));
        assert_eq!(bare.updated_fields, None);
    }

    #[test]
    fn the_outcome_prefers_an_answer_then_an_event_then_the_condition() {
        let event = WakeEvent {
            event_name: String::from("person.updated"),
            record_id: String::from("record-1"),
            record: json!({ "id": "record-1" }),
            before: None,
            updated_fields: None,
        };
        let time = WakeCondition::Time {
            resume_at: String::from("later"),
        };
        let waiting_event = WakeCondition::Event {
            event_name: String::from("person.updated"),
            record_id: None,
            updated_fields: None,
            expires_at: None,
        };

        assert_eq!(
            build_pending_wake_up_outcome(&time, Some(event.clone()), None),
            WakeOutcome::EventReceived(event.clone())
        );
        assert_eq!(
            build_pending_wake_up_outcome(
                &waiting_event,
                Some(event.clone()),
                Some(WakeAnswer::Error(String::from("gone")))
            ),
            WakeOutcome::Answered(WakeAnswer::Error(String::from("gone")))
        );
        assert_eq!(
            build_pending_wake_up_outcome(&time, None, None),
            WakeOutcome::TimeElapsed
        );
        assert_eq!(
            build_pending_wake_up_outcome(&waiting_event, None, None),
            WakeOutcome::Expired,
            "an event condition whose time came expired rather than elapsed"
        );
    }

    #[test]
    fn the_default_step_result_reports_the_timeout_and_the_event_record() {
        assert_eq!(
            build_default_wait_result(&WakeOutcome::TimeElapsed),
            json!({ "success": true })
        );
        assert_eq!(
            build_default_wait_result(&WakeOutcome::Expired),
            json!({ "hasTimedOut": true })
        );
        assert_eq!(
            build_default_wait_result(&WakeOutcome::Answered(WakeAnswer::Result(json!({
                "outcome": "APPROVED"
            })))),
            json!({ "result": { "outcome": "APPROVED" } })
        );

        let received = WakeOutcome::EventReceived(WakeEvent {
            event_name: String::from("person.updated"),
            record_id: String::from("record-1"),
            record: json!({ "id": "record-1", "city": "Madrid" }),
            before: None,
            updated_fields: Some(vec![String::from("city")]),
        });
        let result = build_default_wait_result(&received);

        assert_eq!(
            result
                .as_object()
                .expect("an object result")
                .keys()
                .cloned()
                .collect::<Vec<String>>(),
            vec![
                String::from("hasTimedOut"),
                String::from("eventName"),
                String::from("recordId"),
                String::from("record"),
                String::from("updatedFields"),
            ]
        );
        assert_eq!(result["hasTimedOut"], json!(false));
        assert_eq!(result["record"]["city"], json!("Madrid"));
    }

    #[test]
    fn a_pending_step_without_an_error_is_the_only_state_that_takes_an_outcome() {
        assert_eq!(
            owner_state_of(
                &machine_with_step(RUN_STATUS_RUNNING, Some(step_info(STEP_STATUS_PENDING))),
                "step-1"
            ),
            OwnerWaitingState::Waiting
        );
        assert_eq!(
            owner_state_of(
                &machine_with_step(RUN_STATUS_RUNNING, Some(step_info(STEP_STATUS_RUNNING))),
                "step-1"
            ),
            OwnerWaitingState::NotReady,
            "the executor has not marked the step pending yet, so the outcome is held"
        );
        assert_eq!(
            owner_state_of(
                &machine_with_step(
                    RUN_STATUS_RUNNING,
                    Some(json!({ "status": STEP_STATUS_PENDING, "error": "boom" })),
                ),
                "step-1"
            ),
            OwnerWaitingState::Gone,
            "a pending step with an error waits on a retry, not on what it handed its work to"
        );
        assert_eq!(
            owner_state_of(
                &machine_with_step(RUN_STATUS_COMPLETED, Some(step_info(STEP_STATUS_PENDING))),
                "step-1"
            ),
            OwnerWaitingState::Gone
        );
        assert_eq!(
            owner_state_of(
                &machine_with_step(RUN_STATUS_RUNNING, Some(json!({ "status": STEP_STATUS_SUCCESS_NAME }))),
                "step-1"
            ),
            OwnerWaitingState::Gone
        );
        assert_eq!(
            owner_state_of(&machine_with_step(RUN_STATUS_RUNNING, None), "step-1"),
            OwnerWaitingState::Gone
        );
    }

    #[test]
    fn a_blank_record_filter_matches_any_record() {
        let condition = WakeCondition::Event {
            event_name: String::from("person.updated"),
            record_id: Some(String::new()),
            updated_fields: None,
            expires_at: None,
        };

        assert!(does_event_match(&condition, &json!({ "recordId": "anything" })));
    }

    #[test]
    fn an_unparseable_resume_date_is_not_scheduled() {
        assert_eq!(
            WakeCondition::Time {
                resume_at: String::from("tomorrow")
            }
            .resume_at_ms(),
            None
        );
        assert_eq!(
            WakeCondition::Time {
                resume_at: String::from("2026-13-45")
            }
            .resume_at_ms(),
            None
        );
    }

    #[test]
    fn a_date_only_resume_time_reads_as_utc_midnight() {
        assert_eq!(
            parse_js_date_ms("2026-12-03"),
            Some(
                chrono::NaiveDate::parse_from_str("2026-12-03", "%Y-%m-%d")
                    .expect("a date")
                    .and_time(chrono::NaiveTime::MIN)
                    .and_utc()
                    .timestamp_millis()
            )
        );
        assert_eq!(iso_from_millis(0), String::from("1970-01-01T00:00:00.000Z"));
    }
}
