#![allow(dead_code)]

use serde_json::Value;

pub const MAX_WORKFLOW_ACTION_TYPES: usize = 23;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum WorkflowActionType {
    Code,
    LogicFunction,
    McpTool,
    SendEmail,
    SendChatMessage,
    DraftEmail,
    CreateCalendarEvent,
    CreateRecord,
    UpdateRecord,
    DeleteRecord,
    UpsertRecord,
    FindRecords,
    PickRecord,
    Form,
    Filter,
    IfElse,
    HttpRequest,
    AiAgent,
    Classify,
    Iterator,
    Empty,
    Delay,
    WaitForEvent,
}

pub const ALL_WORKFLOW_ACTION_TYPES: [WorkflowActionType; MAX_WORKFLOW_ACTION_TYPES] = [
    WorkflowActionType::Code,
    WorkflowActionType::LogicFunction,
    WorkflowActionType::McpTool,
    WorkflowActionType::SendEmail,
    WorkflowActionType::SendChatMessage,
    WorkflowActionType::DraftEmail,
    WorkflowActionType::CreateCalendarEvent,
    WorkflowActionType::CreateRecord,
    WorkflowActionType::UpdateRecord,
    WorkflowActionType::DeleteRecord,
    WorkflowActionType::UpsertRecord,
    WorkflowActionType::FindRecords,
    WorkflowActionType::PickRecord,
    WorkflowActionType::Form,
    WorkflowActionType::Filter,
    WorkflowActionType::IfElse,
    WorkflowActionType::HttpRequest,
    WorkflowActionType::AiAgent,
    WorkflowActionType::Classify,
    WorkflowActionType::Iterator,
    WorkflowActionType::Empty,
    WorkflowActionType::Delay,
    WorkflowActionType::WaitForEvent,
];

impl WorkflowActionType {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Code => "CODE",
            Self::LogicFunction => "LOGIC_FUNCTION",
            Self::McpTool => "MCP_TOOL",
            Self::SendEmail => "SEND_EMAIL",
            Self::SendChatMessage => "SEND_CHAT_MESSAGE",
            Self::DraftEmail => "DRAFT_EMAIL",
            Self::CreateCalendarEvent => "CREATE_CALENDAR_EVENT",
            Self::CreateRecord => "CREATE_RECORD",
            Self::UpdateRecord => "UPDATE_RECORD",
            Self::DeleteRecord => "DELETE_RECORD",
            Self::UpsertRecord => "UPSERT_RECORD",
            Self::FindRecords => "FIND_RECORDS",
            Self::PickRecord => "PICK_RECORD",
            Self::Form => "FORM",
            Self::Filter => "FILTER",
            Self::IfElse => "IF_ELSE",
            Self::HttpRequest => "HTTP_REQUEST",
            Self::AiAgent => "AI_AGENT",
            Self::Classify => "CLASSIFY",
            Self::Iterator => "ITERATOR",
            Self::Empty => "EMPTY",
            Self::Delay => "DELAY",
            Self::WaitForEvent => "WAIT_FOR_EVENT",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        Some(match value {
            "CODE" => Self::Code,
            "LOGIC_FUNCTION" => Self::LogicFunction,
            "MCP_TOOL" => Self::McpTool,
            "SEND_EMAIL" => Self::SendEmail,
            "SEND_CHAT_MESSAGE" => Self::SendChatMessage,
            "DRAFT_EMAIL" => Self::DraftEmail,
            "CREATE_CALENDAR_EVENT" => Self::CreateCalendarEvent,
            "CREATE_RECORD" => Self::CreateRecord,
            "UPDATE_RECORD" => Self::UpdateRecord,
            "DELETE_RECORD" => Self::DeleteRecord,
            "UPSERT_RECORD" => Self::UpsertRecord,
            "FIND_RECORDS" => Self::FindRecords,
            "PICK_RECORD" => Self::PickRecord,
            "FORM" => Self::Form,
            "FILTER" => Self::Filter,
            "IF_ELSE" => Self::IfElse,
            "HTTP_REQUEST" => Self::HttpRequest,
            "AI_AGENT" => Self::AiAgent,
            "CLASSIFY" => Self::Classify,
            "ITERATOR" => Self::Iterator,
            "EMPTY" => Self::Empty,
            "DELAY" => Self::Delay,
            "WAIT_FOR_EVENT" => Self::WaitForEvent,
            _ => return None,
        })
    }

    pub fn feature_flag_key(self) -> Option<&'static str> {
        match self {
            Self::SendChatMessage => Some("IS_AI_CHAT_INBOX_ENABLED"),
            Self::McpTool => Some("IS_MCP_SERVERS_ENABLED"),
            _ => None,
        }
    }

    pub fn permission_flag(self) -> Option<&'static str> {
        match self {
            Self::SendEmail | Self::DraftEmail => Some("SEND_EMAIL_TOOL"),
            Self::CreateCalendarEvent => Some("CREATE_CALENDAR_EVENT_TOOL"),
            _ => None,
        }
    }

    pub fn is_record_crud(self) -> bool {
        matches!(
            self,
            Self::CreateRecord
                | Self::UpdateRecord
                | Self::DeleteRecord
                | Self::UpsertRecord
                | Self::FindRecords
                | Self::PickRecord
        )
    }

    pub fn reads_records(self) -> bool {
        matches!(self, Self::FindRecords | Self::PickRecord)
    }

    pub fn suspends_the_run(self) -> bool {
        matches!(self, Self::Form | Self::WaitForEvent | Self::Delay)
    }

    pub fn needs_a_model_provider(self) -> bool {
        matches!(self, Self::AiAgent | Self::Classify)
    }
}

pub fn parse_action_type(settings: Option<&Value>) -> Option<WorkflowActionType> {
    settings?.as_str().and_then(WorkflowActionType::parse)
}

pub fn step_type_of(step: &Value) -> Option<WorkflowActionType> {
    step.get("type")
        .and_then(Value::as_str)
        .and_then(WorkflowActionType::parse)
}

pub fn raw_step_type_of(step: &Value) -> String {
    match step.get("type") {
        None => String::from("undefined"),
        Some(Value::Null) => String::from("null"),
        Some(Value::String(text)) => text.clone(),
        Some(other) => other.to_string(),
    }
}

pub fn step_id_of(step: &Value) -> &str {
    step.get("id").and_then(Value::as_str).unwrap_or_default()
}

pub fn step_settings_of(step: &Value) -> &Value {
    step.get("settings").unwrap_or(&Value::Null)
}

pub fn step_next_ids_of(step: &Value) -> Vec<String> {
    step.get("nextStepIds")
        .and_then(Value::as_array)
        .map(|ids| {
            ids.iter()
                .filter_map(Value::as_str)
                .map(String::from)
                .collect()
        })
        .unwrap_or_default()
}
