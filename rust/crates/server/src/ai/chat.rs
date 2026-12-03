use std::collections::HashSet;
use std::sync::atomic::AtomicBool;
use std::sync::Arc;

use serde_json::{json, Value};
use sqlx::PgPool;
use uuid::Uuid;

use crate::auth::middleware::AuthContext;
use crate::metadata::api::errors::GraphQlError;
use crate::metadata::api::service::OperationContext;
use crate::state::AppState;

use super::{access, credits, errors, flags, llm, step_loop, stream, thread, turns};

pub const AGENT_CHAT_FILE_FOLDER: &str = "agent-chat";
pub const FILE_STATUS_UPLOADED: &str = "UPLOADED";
pub const QUEUE_DRAIN_LIMIT: usize = 8;
pub const CHAT_SYSTEM_PROMPT: &str = "You are a helpful AI assistant integrated into Nudge, a CRM.";

const ATTACHMENT_NOT_UPLOADED_PREFIX: &str = "Attachment ";
const ATTACHMENT_NOT_UPLOADED_SUFFIX: &str =
    " is not an uploaded agent-chat file in this workspace";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Audience {
    AssistantChat,
    DirectMessage,
    Conversation,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReplyDecision {
    Reply,
    Skip,
    AssistantChatReply,
    Evaluate,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChannelArg {
    Absent,
    Null,
    Id(Uuid),
}

impl ChannelArg {
    pub fn is_defined(self) -> bool {
        matches!(self, Self::Id(_))
    }

    pub fn is_provided(self) -> bool {
        !matches!(self, Self::Absent)
    }

    pub fn id(self) -> Option<Uuid> {
        match self {
            Self::Id(channel_id) => Some(channel_id),
            Self::Absent | Self::Null => None,
        }
    }
}

pub fn resolve_participation(
    mode: &str,
    audience: Audience,
    is_assistant_participant: bool,
    is_assistant_mentioned: bool,
    is_initial_assistant_participant: Option<bool>,
    is_initial_message: bool,
) -> bool {
    if audience == Audience::AssistantChat {
        return true;
    }

    if mode == turns::ASSISTANT_MODE_NEVER {
        return false;
    }

    if audience == Audience::DirectMessage {
        if mode == turns::ASSISTANT_MODE_AUTOMATIC {
            return true;
        }

        return is_initial_message && is_assistant_mentioned;
    }

    let selected = if is_initial_message {
        is_initial_assistant_participant.unwrap_or(is_assistant_participant)
    } else {
        is_assistant_participant
    };

    selected || is_assistant_mentioned
}

pub fn resolve_reply_decision(
    mode: &str,
    audience: Audience,
    is_assistant_participant: bool,
    is_assistant_mentioned: bool,
    is_reply_requested: bool,
) -> ReplyDecision {
    if audience == Audience::AssistantChat {
        return ReplyDecision::AssistantChatReply;
    }

    if !is_reply_requested || mode == turns::ASSISTANT_MODE_NEVER {
        return ReplyDecision::Skip;
    }

    if is_assistant_mentioned {
        return ReplyDecision::Reply;
    }

    if mode == turns::ASSISTANT_MODE_MENTION_ONLY {
        return ReplyDecision::Skip;
    }

    if resolve_participation(
        mode,
        audience,
        is_assistant_participant,
        is_assistant_mentioned,
        None,
        false,
    ) {
        ReplyDecision::Evaluate
    } else {
        ReplyDecision::Skip
    }
}

pub fn should_generate_reply(
    decision: ReplyDecision,
    has_pending_question: bool,
    is_inbox_enabled: bool,
    is_direct_message: bool,
) -> bool {
    if !is_inbox_enabled && !is_direct_message {
        return true;
    }

    match decision {
        ReplyDecision::Reply | ReplyDecision::AssistantChatReply => true,
        ReplyDecision::Skip => false,
        ReplyDecision::Evaluate => has_pending_question,
    }
}

pub fn audience_of(
    conversation_type: &str,
    owner_member_id: Option<Uuid>,
    channel_id: Option<Uuid>,
    is_uncommitted_thread: bool,
    candidate_member_ids: &[Uuid],
    is_shared_beyond_member: bool,
    participant_count: usize,
) -> Audience {
    if conversation_type == turns::CONVERSATION_DIRECT_MESSAGE {
        return Audience::DirectMessage;
    }

    if conversation_type != turns::CONVERSATION_STANDARD
        || channel_id.is_some()
        || owner_member_id.is_none()
    {
        return Audience::Conversation;
    }

    if is_uncommitted_thread {
        let audience: HashSet<Uuid> = std::iter::once(owner_member_id.unwrap_or_else(Uuid::nil))
            .chain(candidate_member_ids.iter().copied())
            .collect();

        return if audience.len() <= 1 {
            Audience::AssistantChat
        } else {
            Audience::Conversation
        };
    }

    if !is_shared_beyond_member && participant_count <= 1 {
        Audience::AssistantChat
    } else {
        Audience::Conversation
    }
}

pub fn is_addressed_within_pair(
    pair: (Option<Uuid>, Option<Uuid>),
    sender: Uuid,
    addressed: &[Uuid],
) -> bool {
    let members: Vec<Uuid> = pair.0.into_iter().chain(pair.1).collect();

    members.contains(&sender)
        && addressed
            .iter()
            .all(|member_id| members.contains(member_id))
}

pub fn direct_message_recipients(pair: (Option<Uuid>, Option<Uuid>), sender: Uuid) -> Vec<Uuid> {
    pair.0
        .into_iter()
        .chain(pair.1)
        .filter(|member_id| *member_id != sender)
        .collect()
}

pub fn should_validate_recipients(
    is_initially_included: bool,
    is_mentioned: bool,
    channel: ChannelArg,
    recipients: &[Uuid],
    mentions: &[Uuid],
) -> bool {
    !is_initially_included
        && !is_mentioned
        && !channel.is_defined()
        && (!recipients.is_empty() || !mentions.is_empty())
}

pub fn is_left_out_of_an_assistant_chat(
    is_initial_message: bool,
    is_initially_included: bool,
    is_assistant_mentioned: bool,
    has_requested_recipients: bool,
    audience: Audience,
) -> bool {
    is_initial_message
        && !is_initially_included
        && !is_assistant_mentioned
        && has_requested_recipients
        && audience == Audience::AssistantChat
}

pub fn keeps_addressing(is_inbox_enabled: bool, is_direct_message: bool) -> bool {
    is_inbox_enabled || is_direct_message
}

pub fn replay_recipients(
    is_inbox_enabled: bool,
    is_initial_message: bool,
    is_direct_message: bool,
    recipients: &[Uuid],
) -> Vec<Uuid> {
    if (is_inbox_enabled && is_initial_message) || is_direct_message {
        recipients.to_vec()
    } else {
        Vec::new()
    }
}

pub fn delivered_intersection(
    eligible: &[Uuid],
    requested: &[Uuid],
    delivered: Option<usize>,
) -> Vec<Uuid> {
    let delivered = delivered.unwrap_or(requested.len());

    if delivered == 0 {
        return Vec::new();
    }

    let eligible: HashSet<Uuid> = eligible.iter().copied().collect();

    access::dedup_preserving_order(requested)
        .into_iter()
        .filter(|member_id| eligible.contains(member_id))
        .take(delivered)
        .collect()
}

pub fn truncated_text(text: &str) -> String {
    text.chars()
        .take(turns::LAST_MESSAGE_TEXT_MAX_LENGTH)
        .collect()
}

fn ids(values: &[Uuid]) -> Vec<String> {
    values.iter().map(ToString::to_string).collect()
}

pub fn send_result(
    message_id: Uuid,
    queued: bool,
    stream_id: Option<&str>,
    mentions: &[Uuid],
    recipients: &[Uuid],
) -> Value {
    json!({
        "messageId": message_id.to_string(),
        "queued": queued,
        "streamId": stream_id,
        "mentionedParticipantWorkspaceMemberIds": ids(mentions),
        "recipientParticipantWorkspaceMemberIds": ids(recipients),
    })
}

pub fn retry_result(message_id: Option<Uuid>, stream_id: Option<&str>) -> Value {
    json!({
        "messageId": message_id.map(|id| id.to_string()),
        "queued": false,
        "streamId": stream_id,
        "mentionedParticipantWorkspaceMemberIds": Value::Null,
        "recipientParticipantWorkspaceMemberIds": Value::Null,
    })
}

fn argument<'a>(ctx: &'a OperationContext<'_>, name: &str) -> Option<&'a Value> {
    ctx.selection
        .arguments
        .iter()
        .find(|(argument, _)| argument == name)
        .map(|(_, value)| value)
}

fn argument_bool(ctx: &OperationContext<'_>, name: &str, default: bool) -> bool {
    argument(ctx, name)
        .and_then(Value::as_bool)
        .unwrap_or(default)
}

fn argument_uuid(ctx: &OperationContext<'_>, name: &str) -> Result<Uuid, GraphQlError> {
    let raw = argument(ctx, name)
        .and_then(Value::as_str)
        .ok_or_else(|| GraphQlError::validation(format!("{name} must be a UUID string")))?;

    Uuid::parse_str(raw)
        .map_err(|_| GraphQlError::validation(format!("{name} must be a valid UUID")))
}

fn argument_uuid_list(ctx: &OperationContext<'_>, name: &str) -> Vec<Uuid> {
    argument(ctx, name)
        .and_then(Value::as_array)
        .map(|values| {
            values
                .iter()
                .filter_map(Value::as_str)
                .filter_map(|value| Uuid::parse_str(value).ok())
                .collect()
        })
        .unwrap_or_default()
}

fn argument_json_list<'a>(ctx: &'a OperationContext<'_>, name: &str) -> Vec<&'a Value> {
    argument(ctx, name)
        .and_then(Value::as_array)
        .map(|values| values.iter().collect())
        .unwrap_or_default()
}

fn argument_text<'a>(ctx: &'a OperationContext<'_>, name: &str) -> Option<&'a str> {
    argument(ctx, name).and_then(Value::as_str)
}

fn channel_argument(ctx: &OperationContext<'_>) -> Result<ChannelArg, GraphQlError> {
    let Some(value) = argument(ctx, "channelId") else {
        return Ok(ChannelArg::Absent);
    };

    if value.is_null() {
        return Ok(ChannelArg::Null);
    }

    let raw = value
        .as_str()
        .ok_or_else(|| GraphQlError::validation("channelId must be a UUID string"))?;

    Uuid::parse_str(raw)
        .map(ChannelArg::Id)
        .map_err(|_| GraphQlError::validation("channelId must be a valid UUID"))
}

pub struct Session<'a> {
    pub state: &'a AppState,
    pub pool: &'a PgPool,
    pub redis: &'a redis::Client,
    pub schema: String,
    pub workspace_id: Uuid,
    pub member_id: Uuid,
    pub user_workspace_id: Option<Uuid>,
    pub auth: &'a AuthContext,
}

pub(crate) fn session<'a>(ctx: &'a OperationContext<'a>) -> Result<Session<'a>, GraphQlError> {
    let auth = ctx.auth.ok_or_else(errors::thread_not_found)?;
    let member_id = auth
        .workspace_member_id
        .ok_or_else(errors::thread_not_found)?;

    Ok(Session {
        state: ctx.state,
        pool: &ctx.state.core_pool,
        redis: &ctx.state.redis,
        schema: nudge_core::ids::workspace_schema_name(&ctx.workspace_id),
        workspace_id: ctx.workspace_id,
        member_id,
        user_workspace_id: auth.user_workspace_id,
        auth,
    })
}

pub fn sender_application_id(auth: &AuthContext, actor_member_id: Uuid) -> Option<Uuid> {
    let is_human_context = auth.api_key_id.is_none() && auth.application.is_none();

    if is_human_context && auth.workspace_member_id == Some(actor_member_id) {
        return None;
    }

    auth.application.as_ref().map(|app| app.application_id)
}

async fn attachment_parts(
    s: &Session<'_>,
    requested: &[&Value],
) -> Result<Vec<Value>, GraphQlError> {
    let mut parts = Vec::with_capacity(requested.len());

    for attachment in requested {
        let raw_id = attachment
            .get("id")
            .and_then(Value::as_str)
            .ok_or_else(|| errors::invalid_agent_input("Attachment id is required"))?;
        let file_id = Uuid::parse_str(raw_id)
            .map_err(|_| errors::invalid_agent_input(format!("{raw_id} is not a valid UUID")))?;
        let row: Option<(String,)> = sqlx::query_as(
            "SELECT \"mimeType\" FROM core.\"file\" \
             WHERE id = $1 AND \"workspaceId\" = $2 AND path LIKE $3 \
             AND \"mimeType\" IS NOT NULL AND \"deletedAt\" IS NULL \
             AND status::text = $4",
        )
        .bind(file_id)
        .bind(s.workspace_id)
        .bind(format!("{AGENT_CHAT_FILE_FOLDER}/%"))
        .bind(FILE_STATUS_UPLOADED)
        .fetch_optional(s.pool)
        .await
        .map_err(|error| GraphQlError::internal(error.to_string()))?;

        let Some((media_type,)) = row else {
            return Err(errors::invalid_agent_input(format!(
                "{ATTACHMENT_NOT_UPLOADED_PREFIX}{file_id}{ATTACHMENT_NOT_UPLOADED_SUFFIX}"
            )));
        };

        parts.push(json!({
            "id": file_id.to_string(),
            "filename": attachment.get("filename").cloned().unwrap_or(Value::Null),
            "mediaType": media_type,
        }));
    }

    Ok(parts)
}

fn assert_channel_supported(channel: ChannelArg) -> Result<(), GraphQlError> {
    match channel.id() {
        Some(_) => Err(errors::chat_channel_not_found()),
        None => Ok(()),
    }
}

async fn create_thread_row(
    s: &Session<'_>,
    thread_id: Uuid,
    channel: ChannelArg,
) -> Result<(), GraphQlError> {
    turns::create_thread(
        s.pool,
        &s.schema,
        thread_id,
        s.member_id,
        None,
        channel.id(),
    )
    .await?;
    turns::mark_thread_private(s.pool, &s.schema, thread_id).await?;

    if let Some(metadata_id) = access::thread_object_metadata_id(s.state, s.workspace_id).await? {
        turns::replace_owner_share(s.pool, &s.schema, metadata_id, thread_id, s.member_id).await?;
    }

    turns::mark_participant_read(s.pool, &s.schema, thread_id, s.member_id).await?;

    if channel.is_defined() {
        return Ok(());
    }

    turns::set_assistant_participation(s.pool, &s.schema, thread_id, false, true).await?;

    Ok(())
}

async fn assert_ai_flag(s: &Session<'_>) -> Result<(), GraphQlError> {
    access::assert_caller_has_ai_flag(s.state, s.auth)
        .await
        .map_err(|_| errors::thread_not_found())
}

pub async fn create_chat_thread(ctx: &OperationContext<'_>) -> Result<Value, GraphQlError> {
    let s = session(ctx)?;
    assert_ai_flag(&s).await?;
    let channel = channel_argument(ctx)?;

    assert_channel_supported(channel)?;

    let thread_id = Uuid::new_v4();
    create_thread_row(&s, thread_id, channel).await?;

    thread::thread_json(s.pool, &s.schema, thread_id)
        .await?
        .ok_or_else(errors::thread_not_found)
}

pub async fn open_direct_message(ctx: &OperationContext<'_>) -> Result<Value, GraphQlError> {
    let s = session(ctx)?;
    assert_ai_flag(&s).await?;
    let raw_peer = argument_text(ctx, "workspaceMemberId")
        .ok_or_else(|| errors::invalid_agent_input(errors::DIRECT_MESSAGE_PAIR_REQUIRED_MESSAGE))?;
    let peer = Uuid::parse_str(raw_peer)
        .map_err(|_| errors::invalid_agent_input(errors::DIRECT_MESSAGE_PAIR_REQUIRED_MESSAGE))?;
    let (first, second) = turns::direct_message_pair(s.member_id, peer);

    if first == second {
        return Err(errors::invalid_agent_input(
            errors::DIRECT_MESSAGE_PAIR_DISTINCT_MESSAGE,
        ));
    }

    let chat_flags = flags::read_flags(s.pool, s.workspace_id).await?;

    if !chat_flags.is_inbox_enabled {
        return Err(errors::thread_not_found());
    }

    for member_id in [first, second] {
        if !turns::member_is_available(s.pool, &s.schema, s.workspace_id, member_id).await? {
            return Err(errors::thread_not_found());
        }
    }

    if !chat_flags.is_direct_message_identity_enabled {
        return Err(errors::direct_message_upgrade_in_progress());
    }

    let thread_id =
        match turns::find_direct_message_thread(s.pool, &s.schema, first, second).await? {
            Some(existing) => existing,
            None => {
                let created = Uuid::new_v4();
                let inserted = turns::create_direct_message_thread(
                    s.pool,
                    &s.schema,
                    created,
                    s.member_id,
                    first,
                    second,
                )
                .await?;

                if inserted {
                    created
                } else {
                    turns::find_direct_message_thread(s.pool, &s.schema, first, second)
                        .await?
                        .ok_or_else(errors::thread_not_found)?
                }
            }
        };

    turns::restore_thread(s.pool, &s.schema, thread_id).await?;

    Ok(json!(thread_id.to_string()))
}

async fn eligible_participants(
    s: &Session<'_>,
    requested: &[Uuid],
) -> Result<Vec<Uuid>, GraphQlError> {
    let mut eligible = Vec::with_capacity(requested.len());

    for member_id in requested {
        if turns::member_is_available(s.pool, &s.schema, s.workspace_id, *member_id).await? {
            eligible.push(*member_id);
        }
    }

    Ok(eligible)
}

async fn deliver_to_inboxes(
    s: &Session<'_>,
    thread_id: Uuid,
    thread_member_id: Option<Uuid>,
    mentions: &[Uuid],
    recipients: &[Uuid],
) -> Result<(Vec<Uuid>, Vec<Uuid>), GraphQlError> {
    let participants = turns::participant_member_ids(s.pool, &s.schema, thread_id).await?;
    let mut audience: Vec<Uuid> = vec![s.member_id];

    audience.extend(thread_member_id);
    audience.extend(participants.iter().copied());
    audience.extend(recipients.iter().copied());
    audience.extend(mentions.iter().copied());

    let eligible = eligible_participants(s, &audience).await?;
    let mentioned = delivered_intersection(&eligible, mentions, Some(mentions.len()));
    let mentioned_set: HashSet<Uuid> = mentioned.iter().copied().collect();
    let remaining: Vec<Uuid> = recipients
        .iter()
        .copied()
        .filter(|member_id| !mentioned_set.contains(member_id))
        .collect();
    let recipient_ids = delivered_intersection(&eligible, &remaining, Some(remaining.len()));

    Ok((mentioned, recipient_ids))
}

pub(crate) async fn publish(
    s: &Session<'_>,
    thread_id: Uuid,
    event: &Value,
    should_keep_catchup: bool,
) {
    let _ = stream::publish(
        s.redis,
        s.workspace_id,
        thread_id,
        event,
        should_keep_catchup,
    )
    .await;
}

pub(crate) fn stream_error_event(error: &GraphQlError) -> Value {
    json!({
        "type": "stream-error",
        "code": errors::ai_code(error).unwrap_or(errors::THREAD_NOT_FOUND),
        "message": error.message,
    })
}

pub(crate) fn turn_error_json(error: &GraphQlError) -> Value {
    json!({
        "code": errors::ai_code(error).unwrap_or(errors::THREAD_NOT_FOUND),
        "message": error.message,
    })
}

pub(crate) async fn release_stream(
    s: &Session<'_>,
    thread_id: Uuid,
    stream_id: &str,
    end_running_turn: Option<&str>,
    turn_error: Option<&Value>,
) -> Result<bool, GraphQlError> {
    stream::release_stream_claim(
        s.pool,
        &s.schema,
        thread_id,
        stream_id,
        end_running_turn,
        turn_error,
    )
    .await
}

async fn history_messages(
    s: &Session<'_>,
    thread_id: Uuid,
) -> Result<Vec<llm::ChatMessage>, GraphQlError> {
    let history = turns::message_texts(s.pool, &s.schema, thread_id).await?;

    Ok(history
        .iter()
        .filter(|(role, _)| role != turns::ROLE_SYSTEM)
        .map(|(role, body)| {
            llm::ChatMessage::new(
                if role == turns::ROLE_ASSISTANT {
                    "assistant"
                } else {
                    "user"
                },
                body.clone(),
            )
        })
        .collect())
}

pub(crate) async fn run_reply_stream(
    s: &Session<'_>,
    provider: &dyn llm::LlmProvider,
    thread_id: Uuid,
    turn_id: Uuid,
    stream_id: &str,
    model_id: &str,
) -> Result<step_loop::LoopOutcome, GraphQlError> {
    let assistant_message_id = llm::assistant_message_id(stream_id);
    let head = turns::read_thread_head(s.pool, &s.schema, thread_id)
        .await?
        .ok_or_else(errors::thread_not_found)?;

    stream::start_stream_state(s.redis, thread_id, stream_id).await?;

    let request = llm::ProviderRequest {
        model_id: model_id.to_string(),
        sdk_package: llm::AI_SDK_ANTHROPIC.to_string(),
        system_prompt: CHAT_SYSTEM_PROMPT.to_string(),
        context_messages: history_messages(s, thread_id).await?,
        messages: Vec::new(),
        tools: Vec::new(),
        tool_choice: "auto",
        prompt_cache_key: Some(thread_id.to_string()),
        is_aborted: Arc::new(AtomicBool::new(false)),
    };
    let loop_ = step_loop::Loop {
        provider,
        redis: s.redis,
        pool: s.pool,
        billing: step_loop::Billing {
            workspace_id: s.workspace_id,
            user_workspace_id: s.user_workspace_id,
            model_id,
        },
        request,
        assistant_message_id,
        chat: Some(step_loop::ChatSink {
            thread_id,
            is_claimed: true,
            workspace_member_id: Some(s.member_id),
        }),
        turn: Some(step_loop::TurnSink {
            schema: s.schema.as_str(),
            turn_id,
            thread_id: Some(thread_id),
        }),
        agent_id: None,
        is_built_in_assistant: true,
        context_window_tokens: head.context_window_tokens,
        offered_pausing_tool_names: None,
        max_steps: step_loop::MAX_STEPS,
        should_stop_after_step: None,
    };
    let outcome = loop_.run().await?;

    turns::upsert_assistant_message(s.pool, &s.schema, assistant_message_id, thread_id, turn_id)
        .await?;
    turns::replace_message_parts(s.pool, &s.schema, assistant_message_id, &outcome.parts).await?;

    let awaiting = turns::awaiting_answer_message_id(s.pool, &s.schema, thread_id).await?;

    if let (true, Some(message_id)) = (outcome.is_paused, awaiting) {
        turns::set_pending_question(s.pool, &s.schema, thread_id, message_id).await?;
    }

    turns::finish_turn(
        s.pool,
        &s.schema,
        turn_id,
        outcome.turn_status(),
        outcome.turn_error().as_ref(),
        Some(model_id),
    )
    .await?;

    let usage = outcome.usage.clone();
    let conversation_size = usage.input_tokens + usage.output_tokens;

    turns::update_usage_totals(
        s.pool,
        &s.schema,
        &turns::UsageTotals {
            thread_id,
            stream_id,
            context_window_tokens: head.context_window_tokens,
            conversation_size,
            pending_question_message_id: if outcome.is_paused { awaiting } else { None },
            last_message_text: Some(&truncated_text(&outcome.text)),
            sender_workspace_member_id: Some(s.member_id),
            should_record_activity: false,
        },
    )
    .await?;

    let terminal = match outcome.stop_reason {
        Some(credits::StopReason::WorkspaceAllowance) => {
            json!({ "type": "credits-exhausted", "turnId": turn_id.to_string() })
        }
        _ => json!({
            "type": "message-persisted",
            "messageId": assistant_message_id.to_string(),
            "turnId": turn_id.to_string(),
        }),
    };

    publish(s, thread_id, &terminal, true).await;

    if let Some(error) = outcome.stream_error.as_ref() {
        release_stream(
            s,
            thread_id,
            stream_id,
            Some(turns::TURN_FAILED),
            Some(&turn_error_json(error)),
        )
        .await?;
        stream::reset_owned_stream_state(s.redis, thread_id, stream_id).await?;
        stream::clear_heartbeat(s.redis, stream_id).await;
        publish(s, thread_id, &stream_error_event(error), false).await;
    } else {
        release_stream(s, thread_id, stream_id, None, None).await?;
        stream::reset_owned_stream_state(s.redis, thread_id, stream_id).await?;
        stream::clear_heartbeat(s.redis, stream_id).await;
    }

    publish(s, thread_id, &json!({ "type": "queue-updated" }), false).await;

    Ok(outcome)
}

pub(crate) struct MemberMessage<'a> {
    pub thread_id: Uuid,
    pub message_id: Uuid,
    pub turn_id: Option<Uuid>,
    pub placement: &'a str,
    pub model_id: Option<&'a str>,
    pub parts: &'a [Value],
    pub text: &'a str,
}

pub(crate) async fn write_member_message(
    s: &Session<'_>,
    message: &MemberMessage<'_>,
) -> Result<(), GraphQlError> {
    let thread_id = message.thread_id;
    let message_id = message.message_id;
    let turn_id = message.turn_id;
    let placement = message.placement;
    let model_id = message.model_id;
    let parts = message.parts;
    let text = message.text;
    if let Some(turn_id) = turn_id {
        turns::insert_turn(
            s.pool,
            &s.schema,
            turn_id,
            Some(thread_id),
            placement,
            model_id,
            turns::TurnActor::member(s.member_id),
        )
        .await?;
    }

    turns::insert_message(
        s.pool,
        &s.schema,
        &turns::NewMessage {
            message_id,
            thread_id,
            turn_id,
            role: turns::ROLE_USER,
            status: None,
            sender_workspace_member_id: Some(s.member_id),
            sender_application_id: sender_application_id(s.auth, s.member_id),
        },
    )
    .await?;
    turns::insert_parts(s.pool, &s.schema, message_id, parts).await?;
    turns::stamp_first_activity(s.pool, &s.schema, thread_id).await?;
    turns::record_message_activity(s.pool, &s.schema, thread_id, Some(s.member_id), text).await?;

    let event = if turn_id.is_some() && placement == turns::TURN_RUNNING {
        json!({ "type": "message-persisted", "messageId": message_id.to_string() })
    } else {
        json!({ "type": "message-added", "messageId": message_id.to_string() })
    };

    publish(s, thread_id, &event, false).await;

    Ok(())
}

async fn write_queued_message(
    s: &Session<'_>,
    thread_id: Uuid,
    message_id: Uuid,
    parts: &[Value],
) -> Result<(), GraphQlError> {
    turns::insert_queued_message(
        s.pool,
        &s.schema,
        &turns::QueuedMessage {
            message_id,
            thread_id,
            role: turns::ROLE_USER,
            status: turns::MESSAGE_QUEUED,
            sender_workspace_member_id: Some(s.member_id),
            sender_application_id: sender_application_id(s.auth, s.member_id),
        },
    )
    .await?;
    turns::insert_parts(s.pool, &s.schema, message_id, parts).await?;
    turns::stamp_first_activity(s.pool, &s.schema, thread_id).await?;

    publish(s, thread_id, &json!({ "type": "queue-updated" }), false).await;

    Ok(())
}

async fn claim_and_start_reply(
    s: &Session<'_>,
    provider: &dyn llm::LlmProvider,
    thread_id: Uuid,
    message_id: Uuid,
    parts: &[Value],
    model_id: &str,
    text: &str,
) -> Result<Option<Value>, GraphQlError> {
    let stream_id = stream::new_stream_id();

    if !stream::try_claim_stream(s.pool, &s.schema, thread_id, &stream_id).await? {
        stream::clear_heartbeat(s.redis, &stream_id).await;
        return Ok(None);
    }

    let turn_id = Uuid::new_v4();
    write_member_message(
        s,
        &MemberMessage {
            thread_id,
            message_id,
            turn_id: Some(turn_id),
            placement: turns::TURN_RUNNING,
            model_id: Some(model_id),
            parts,
            text,
        },
    )
    .await?;

    let result = run_reply_stream(s, provider, thread_id, turn_id, &stream_id, model_id).await;

    match result {
        Ok(_) => Ok(Some(send_result(
            message_id,
            false,
            Some(&stream_id),
            &[],
            &[],
        ))),
        Err(error) => {
            let payload = turn_error_json(&error);
            release_stream(
                s,
                thread_id,
                &stream_id,
                Some(turns::TURN_FAILED),
                Some(&payload),
            )
            .await?;
            stream::reset_owned_stream_state(s.redis, thread_id, &stream_id).await?;
            stream::clear_heartbeat(s.redis, &stream_id).await;
            publish(s, thread_id, &stream_error_event(&error), false).await;
            Err(error)
        }
    }
}

async fn drain_queue(
    s: &Session<'_>,
    provider: &dyn llm::LlmProvider,
    thread_id: Uuid,
    model_id: &str,
) -> Result<(), GraphQlError> {
    for _ in 0..QUEUE_DRAIN_LIMIT {
        let stream_id = stream::new_stream_id();

        if !stream::try_claim_stream(s.pool, &s.schema, thread_id, &stream_id).await? {
            stream::clear_heartbeat(s.redis, &stream_id).await;
            return Ok(());
        }

        let Some(message_id) = turns::oldest_queued_message(s.pool, &s.schema, thread_id).await?
        else {
            release_stream(s, thread_id, &stream_id, None, None).await?;
            stream::clear_heartbeat(s.redis, &stream_id).await;
            return Ok(());
        };

        let turn_id = Uuid::new_v4();
        turns::insert_turn(
            s.pool,
            &s.schema,
            turn_id,
            Some(thread_id),
            turns::TURN_RUNNING,
            Some(model_id),
            turns::TurnActor::member(s.member_id),
        )
        .await?;

        if !turns::promote_queued_message(s.pool, &s.schema, message_id, thread_id, turn_id).await?
        {
            turns::delete_turn(s.pool, &s.schema, turn_id).await?;
            release_stream(s, thread_id, &stream_id, None, None).await?;
            stream::clear_heartbeat(s.redis, &stream_id).await;
            return Ok(());
        }

        publish(
            s,
            thread_id,
            &json!({ "type": "message-persisted", "messageId": message_id.to_string() }),
            false,
        )
        .await;

        let result = run_reply_stream(s, provider, thread_id, turn_id, &stream_id, model_id).await;

        if let Err(error) = result {
            let payload = turn_error_json(&error);
            release_stream(
                s,
                thread_id,
                &stream_id,
                Some(turns::TURN_FAILED),
                Some(&payload),
            )
            .await?;
            publish(s, thread_id, &stream_error_event(&error), false).await;
            return Err(error);
        }
    }

    Ok(())
}

async fn close_answered_question(
    s: &Session<'_>,
    thread_id: Uuid,
    message_id: Uuid,
) -> Result<(), GraphQlError> {
    if !turns::close_pending_question_claim(s.pool, &s.schema, thread_id, message_id, None).await? {
        return Ok(());
    }

    turns::close_pausing_parts(s.pool, &s.schema, message_id).await?;
    turns::end_waiting_turn(s.pool, &s.schema, message_id, turns::TURN_COMPLETED).await?;

    Ok(())
}

pub(crate) async fn reap_dead_stream(
    pool: &sqlx::PgPool,
    schema: &str,
    redis: &redis::Client,
    workspace_id: Uuid,
    thread_id: Uuid,
    active_stream_id: Option<&str>,
) -> Result<bool, GraphQlError> {
    let Some(active_stream_id) = active_stream_id.filter(|id| !id.is_empty()) else {
        return Ok(false);
    };

    if stream::is_alive(redis, active_stream_id).await {
        return Ok(false);
    }

    let payload = json!({
        "code": errors::STREAM_INTERRUPTED,
        "message": step_loop::AGENT_TURN_INTERRUPTED_ERROR,
    });

    stream::reset_owned_stream_state(redis, thread_id, active_stream_id).await?;

    if !stream::release_stream_claim(
        pool,
        schema,
        thread_id,
        active_stream_id,
        Some(turns::TURN_FAILED),
        Some(&payload),
    )
    .await?
    {
        return Ok(false);
    }

    stream::clear_heartbeat(redis, active_stream_id).await;
    let _ = stream::publish(
        redis,
        workspace_id,
        thread_id,
        &json!({
            "type": "stream-error",
            "code": errors::STREAM_INTERRUPTED,
            "message": step_loop::AGENT_TURN_INTERRUPTED_ERROR,
        }),
        false,
    )
    .await;

    Ok(true)
}

pub(crate) async fn preflight(
    s: &Session<'_>,
    model_id: Option<&str>,
) -> Result<String, GraphQlError> {
    let model = llm::resolve_model(model_id)?;

    credits::assert_ai_execution_allowed(s.redis, s.pool, s.workspace_id, s.user_workspace_id)
        .await?;

    Ok(model)
}

#[allow(clippy::too_many_arguments)]
pub async fn send_chat_message(ctx: &OperationContext<'_>) -> Result<Value, GraphQlError> {
    let s = session(ctx)?;
    assert_ai_flag(&s).await?;

    let thread_id = argument_uuid(ctx, "threadId")?;
    let message_id = argument_uuid(ctx, "messageId")?;
    let text = argument_text(ctx, "text").unwrap_or_default().to_string();
    let requested_model = argument_text(ctx, "modelId").map(ToString::to_string);
    let channel = channel_argument(ctx)?;
    let mentions = argument_uuid_list(ctx, "mentionedWorkspaceMemberIds");
    let requested_recipients = argument_uuid_list(ctx, "recipientWorkspaceMemberIds");
    let is_assistant_mentioned = argument_bool(ctx, "isAssistantMentioned", false);
    let is_initially_included = argument_bool(ctx, "isAssistantParticipant", true);
    let is_reply_requested = argument_bool(ctx, "shouldAssistantReply", true);
    let requested_attachments = argument_json_list(ctx, "fileAttachments");
    let provider = llm::provider_from_env();
    let chat_flags = flags::read_flags(s.pool, s.workspace_id).await?;
    let parts = turns::ui_parts(&text, &attachment_parts(&s, &requested_attachments).await?);
    let validate_recipients = should_validate_recipients(
        is_initially_included,
        is_assistant_mentioned,
        channel,
        &requested_recipients,
        &mentions,
    );
    let mut created_thread = false;

    if !turns::thread_exists(s.pool, &s.schema, thread_id).await? {
        assert_channel_supported(channel)?;

        if validate_recipients {
            let requested: Vec<Uuid> = requested_recipients
                .iter()
                .copied()
                .chain(mentions.iter().copied())
                .collect();

            if eligible_participants(&s, &requested).await?.is_empty() {
                return Err(errors::chat_recipients_cannot_reply());
            }
        }

        create_thread_row(&s, thread_id, channel).await?;
        created_thread = true;
    }

    let stored =
        turns::find_member_message(s.pool, &s.schema, message_id, thread_id, s.member_id).await?;
    let is_initial_message = !turns::has_messages(
        s.pool,
        &s.schema,
        thread_id,
        stored.is_some().then_some(message_id),
        stored.as_ref().and_then(|probe| probe.turn_id),
    )
    .await?;

    access::assert_thread_writable(s.state, s.auth, thread_id).await?;

    let head = turns::read_thread_head(s.pool, &s.schema, thread_id)
        .await?
        .ok_or_else(errors::thread_not_found)?;
    let is_direct_message = head.conversation_type == turns::CONVERSATION_DIRECT_MESSAGE;
    let mut recipients = requested_recipients.clone();

    if is_direct_message {
        if !chat_flags.is_direct_message_identity_enabled {
            return Err(errors::thread_not_found());
        }

        let pair = turns::direct_message_pair_of(s.pool, &s.schema, thread_id).await?;
        let addressed: Vec<Uuid> = mentions
            .iter()
            .copied()
            .chain(requested_recipients.iter().copied())
            .collect();

        if !is_addressed_within_pair(pair, s.member_id, &addressed) {
            return Err(errors::thread_not_found());
        }

        if !requested_attachments.is_empty() || channel.is_defined() {
            return Err(errors::invalid_agent_input(
                errors::DIRECT_MESSAGE_NO_FILES_MESSAGE,
            ));
        }

        recipients = direct_message_recipients(pair, s.member_id);
    }

    if is_initial_message && channel.is_provided() {
        assert_channel_supported(channel)?;
    }

    let mode =
        turns::assistant_mode_for_workspace(s.pool, s.workspace_id, is_direct_message).await?;
    let is_shared = match access::thread_object_metadata_id(s.state, s.workspace_id).await? {
        Some(metadata_id) => {
            turns::is_shared_beyond_member(
                s.pool,
                &s.schema,
                metadata_id,
                thread_id,
                head.workspace_member_id.unwrap_or(s.member_id),
            )
            .await?
        }
        None => false,
    };
    let participant_count = turns::participant_member_ids(s.pool, &s.schema, thread_id)
        .await?
        .len();
    let audience = audience_of(
        &head.conversation_type,
        head.workspace_member_id,
        head.channel_id,
        created_thread,
        &recipients,
        is_shared,
        participant_count,
    );

    if is_left_out_of_an_assistant_chat(
        is_initial_message,
        is_initially_included,
        is_assistant_mentioned,
        !recipients.is_empty(),
        audience,
    ) {
        return Err(errors::chat_recipients_cannot_reply());
    }

    let is_assistant_participant = resolve_participation(
        &mode,
        audience,
        head.is_assistant_participant,
        is_assistant_mentioned,
        Some(is_initially_included),
        is_initial_message,
    );
    let decision = resolve_reply_decision(
        &mode,
        audience,
        is_assistant_participant,
        is_assistant_mentioned,
        is_reply_requested,
    );
    let addressing_is_kept = keeps_addressing(chat_flags.is_inbox_enabled, is_direct_message);
    let delivery_recipients = if created_thread || is_direct_message {
        recipients.clone()
    } else {
        Vec::new()
    };
    let (mut delivered_mentions, mut delivered_recipients) = if addressing_is_kept {
        deliver_to_inboxes(
            &s,
            thread_id,
            head.workspace_member_id,
            &mentions,
            &delivery_recipients,
        )
        .await
        .unwrap_or_default()
    } else {
        (Vec::new(), Vec::new())
    };

    if is_assistant_participant != head.is_assistant_participant {
        turns::set_assistant_participation(
            s.pool,
            &s.schema,
            thread_id,
            head.is_assistant_participant,
            is_assistant_participant,
        )
        .await?;
    }

    if let Some(stored) = stored.as_ref() {
        let should_reply = should_generate_reply(
            decision,
            head.pending_question_message_id.is_some(),
            chat_flags.is_inbox_enabled,
            is_direct_message,
        );
        let replay_recipients = replay_recipients(
            chat_flags.is_inbox_enabled,
            is_initial_message,
            is_direct_message,
            &recipients,
        );
        let (replay_mentions, replay_participants) = deliver_to_inboxes(
            &s,
            thread_id,
            head.workspace_member_id,
            &mentions,
            &replay_recipients,
        )
        .await
        .unwrap_or_default();
        let stored_result = send_result(
            message_id,
            stored.status == turns::MESSAGE_QUEUED,
            head.active_stream_id.as_deref(),
            &replay_mentions,
            &replay_participants,
        );
        let turn_status = match stored.turn_id {
            Some(turn_id) => turns::turn_status(s.pool, &s.schema, turn_id).await?,
            None => None,
        };

        if turn_status.as_deref() == Some(turns::TURN_RUNNING)
            && head
                .active_stream_id
                .as_deref()
                .is_some_and(|id| !id.is_empty())
        {
            return Ok(stored_result);
        }

        if !is_initial_message
            || turn_status.as_deref() != Some(turns::TURN_FAILED)
            || !should_reply
        {
            return Ok(send_result(
                message_id,
                stored.status == turns::MESSAGE_QUEUED,
                None,
                &replay_mentions,
                &replay_participants,
            ));
        }

        let model = preflight(&s, requested_model.as_deref()).await?;
        let turn_id = stored.turn_id.unwrap_or_else(Uuid::new_v4);
        let restarted =
            restart_failed_turn(&s, provider.as_ref(), thread_id, turn_id, &model).await?;

        return Ok(send_result(
            message_id,
            stored.status == turns::MESSAGE_QUEUED,
            restarted.as_deref(),
            &replay_mentions,
            &replay_participants,
        ));
    }

    let should_reply = should_generate_reply(
        decision,
        head.pending_question_message_id.is_some(),
        chat_flags.is_inbox_enabled,
        is_direct_message,
    );
    if head.deleted_at.is_some() {
        turns::restore_thread(s.pool, &s.schema, thread_id).await?;
    }

    let reaped = reap_dead_stream(
        s.pool,
        &s.schema,
        s.redis,
        s.workspace_id,
        thread_id,
        head.active_stream_id.as_deref(),
    )
    .await?;
    let mut active_stream_id = head.active_stream_id.clone();

    if reaped {
        active_stream_id = None;
    }

    let mut result;

    if !should_reply {
        write_member_message(
            &s,
            &MemberMessage {
                thread_id,
                message_id,
                turn_id: Some(Uuid::new_v4()),
                placement: turns::TURN_COMPLETED,
                model_id: requested_model.as_deref(),
                parts: &parts,
                text: &text,
            },
        )
        .await?;

        result = send_result(
            message_id,
            false,
            None,
            &delivered_mentions,
            &delivered_recipients,
        );
    } else {
        let model = preflight(&s, requested_model.as_deref()).await?;

        if turns::awaiting_answer_message_id(s.pool, &s.schema, thread_id)
            .await?
            .is_some()
        {
            return Err(errors::thread_awaiting_answer());
        }

        if let Some(message_id) = head.pending_question_message_id {
            close_answered_question(&s, thread_id, message_id).await?;
        }

        let has_backlog = turns::has_queued_messages(s.pool, &s.schema, thread_id).await?
            || active_stream_id.as_deref().is_some_and(|id| !id.is_empty());

        if has_backlog {
            write_queued_message(&s, thread_id, message_id, &parts).await?;
            drain_queue(&s, provider.as_ref(), thread_id, &model).await?;

            result = send_result(
                message_id,
                true,
                None,
                &delivered_mentions,
                &delivered_recipients,
            );
        } else {
            match claim_and_start_reply(
                &s,
                provider.as_ref(),
                thread_id,
                message_id,
                &parts,
                &model,
                &text,
            )
            .await?
            {
                Some(started) => result = started,
                None => {
                    write_queued_message(&s, thread_id, message_id, &parts).await?;

                    result = send_result(
                        message_id,
                        true,
                        None,
                        &delivered_mentions,
                        &delivered_recipients,
                    );
                }
            }
        }
    }

    if !chat_flags.is_inbox_enabled && !is_direct_message {
        let (second_mentions, second_recipients) =
            deliver_to_inboxes(&s, thread_id, head.workspace_member_id, &mentions, &[])
                .await
                .unwrap_or_default();

        delivered_mentions = second_mentions;
        delivered_recipients = second_recipients;
        result["mentionedParticipantWorkspaceMemberIds"] = json!(ids(&delivered_mentions));
        result["recipientParticipantWorkspaceMemberIds"] = json!(ids(&delivered_recipients));
    }

    Ok(result)
}

async fn restart_failed_turn(
    s: &Session<'_>,
    provider: &dyn llm::LlmProvider,
    thread_id: Uuid,
    turn_id: Uuid,
    model_id: &str,
) -> Result<Option<String>, GraphQlError> {
    let stream_id = stream::new_stream_id();

    if !stream::try_claim_stream(s.pool, &s.schema, thread_id, &stream_id).await? {
        stream::clear_heartbeat(s.redis, &stream_id).await;
        return Ok(None);
    }

    stream::mark_claimed(s.redis, &stream_id).await?;

    let claimed_turn = turns::turn_status(s.pool, &s.schema, turn_id).await?;

    if claimed_turn.as_deref() != Some(turns::TURN_FAILED) {
        release_stream(s, thread_id, &stream_id, None, None).await?;
        stream::clear_heartbeat(s.redis, &stream_id).await;
        return Err(errors::no_failed_turn_to_retry());
    }

    if !turns::mark_turn_running(s.pool, &s.schema, turn_id, &stream_id).await? {
        release_stream(s, thread_id, &stream_id, None, None).await?;
        stream::clear_heartbeat(s.redis, &stream_id).await;
        return Err(errors::no_failed_turn_to_retry());
    }

    turns::delete_assistant_messages_for_turn(s.pool, &s.schema, thread_id, turn_id).await?;

    stream::mark_running(s.redis, &stream_id).await?;
    run_reply_stream(s, provider, thread_id, turn_id, &stream_id, model_id).await?;

    Ok(Some(stream_id))
}

pub async fn retry_chat_message(ctx: &OperationContext<'_>) -> Result<Value, GraphQlError> {
    let s = session(ctx)?;
    assert_ai_flag(&s).await?;
    let thread_id = argument_uuid(ctx, "threadId")?;
    let requested_model = argument_text(ctx, "modelId").map(ToString::to_string);
    let provider = llm::provider_from_env();
    let model = preflight(&s, requested_model.as_deref()).await?;

    access::assert_thread_writable(s.state, s.auth, thread_id).await?;

    let head = turns::read_thread_head(s.pool, &s.schema, thread_id)
        .await?
        .ok_or_else(errors::thread_not_found)?;

    if head
        .active_stream_id
        .as_deref()
        .is_some_and(|id| !id.is_empty())
    {
        return Err(errors::no_failed_turn_to_retry());
    }

    let Some((turn_id, status)) = turns::latest_turn(s.pool, &s.schema, thread_id).await? else {
        return Err(errors::no_failed_turn_to_retry());
    };

    if status != turns::TURN_FAILED {
        return Err(errors::no_failed_turn_to_retry());
    }

    let message_id = turns::turn_user_message_id(s.pool, &s.schema, turn_id).await?;
    let restarted = restart_failed_turn(&s, provider.as_ref(), thread_id, turn_id, &model).await?;

    match restarted {
        Some(stream_id) => Ok(retry_result(message_id, Some(&stream_id))),
        None => Err(errors::no_failed_turn_to_retry()),
    }
}

pub async fn stop_agent_chat_stream(ctx: &OperationContext<'_>) -> Result<Value, GraphQlError> {
    let s = session(ctx)?;
    assert_ai_flag(&s).await?;
    let thread_id = argument_uuid(ctx, "threadId")?;

    access::assert_thread_writable(s.state, s.auth, thread_id).await?;

    let head = turns::read_thread_head(s.pool, &s.schema, thread_id)
        .await?
        .ok_or_else(errors::thread_not_found)?;
    let Some(active_stream_id) = head.active_stream_id.filter(|id| !id.is_empty()) else {
        return Ok(json!(true));
    };

    stream::cancel_stream(s.redis, thread_id, &active_stream_id).await?;

    if release_stream(
        &s,
        thread_id,
        &active_stream_id,
        Some(turns::TURN_CANCELLED),
        None,
    )
    .await?
    {
        stream::clear_heartbeat(s.redis, &active_stream_id).await;
    }

    Ok(json!(true))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::auth::jwt_service::TokenType;

    const AUTOMATIC: &str = turns::ASSISTANT_MODE_AUTOMATIC;
    const MENTION_ONLY: &str = turns::ASSISTANT_MODE_MENTION_ONLY;
    const NEVER: &str = turns::ASSISTANT_MODE_NEVER;

    fn member() -> Uuid {
        Uuid::new_v4()
    }

    fn auth_context(api_key_id: Option<Uuid>, application_id: Option<Uuid>) -> AuthContext {
        AuthContext {
            token_type: TokenType::Access,
            user_id: Some(Uuid::new_v4()),
            workspace_id: Some(Uuid::new_v4()),
            user_workspace_id: Some(Uuid::new_v4()),
            workspace_member_id: Some(Uuid::new_v4()),
            api_key_id,
            api_key_name: None,
            agent_id: None,
            auth_provider: None,
            application: application_id.map(|application_id| {
                crate::auth::middleware::ApplicationIdentity {
                    application_id,
                    application_authorization_id: None,
                    universal_identifier: None,
                    name: None,
                }
            }),
            is_impersonating: false,
        }
    }

    #[test]
    fn an_assistant_chat_joins_before_the_workspace_mode_is_consulted() {
        assert!(
            resolve_participation(NEVER, Audience::AssistantChat, false, false, Some(false), true),
            "resolve-agent-chat-assistant-participation.util.ts:19-21 returns true for the audience \
             ahead of the mode check at :23"
        );
    }

    #[test]
    fn a_never_workspace_leaves_the_assistant_out_of_every_other_audience() {
        assert!(
            !resolve_participation(NEVER, Audience::Conversation, true, true, Some(true), true,),
            "resolve-agent-chat-assistant-participation.util.ts:23-25"
        );
        assert!(
            !resolve_participation(NEVER, Audience::DirectMessage, true, true, Some(true), true),
            "resolve-agent-chat-assistant-participation.util.ts:23-25 outranks the direct-message rule"
        );
    }

    #[test]
    fn an_automatic_workspace_joins_a_direct_message_without_a_mention() {
        assert!(
            resolve_participation(
                AUTOMATIC,
                Audience::DirectMessage,
                false,
                false,
                None,
                false
            ),
            "resolve-agent-chat-assistant-participation.util.ts:27-32"
        );
    }

    #[test]
    fn a_mention_only_direct_message_joins_only_an_initial_mention() {
        assert!(
            resolve_participation(
                MENTION_ONLY,
                Audience::DirectMessage,
                false,
                true,
                None,
                true
            ),
            "resolve-agent-chat-assistant-participation.util.ts:34-36"
        );
        assert!(
            !resolve_participation(
                MENTION_ONLY,
                Audience::DirectMessage,
                false,
                false,
                Some(true),
                true,
            ),
            "resolve-agent-chat-assistant-participation.util.ts:34-36 requires the mention"
        );
        assert!(
            !resolve_participation(MENTION_ONLY, Audience::DirectMessage, true, true, Some(true), false),
            "resolve-agent-chat-assistant-participation.util.ts:34-36 is limited to the initial message"
        );
    }

    #[test]
    fn the_initial_participation_argument_only_answers_for_the_first_message() {
        assert!(
            !resolve_participation(
                AUTOMATIC,
                Audience::Conversation,
                true,
                false,
                Some(false),
                true,
            ),
            "resolve-agent-chat-assistant-participation.util.ts:38-40 prefers the argument when \
             the message is the first"
        );
        assert!(
            resolve_participation(AUTOMATIC, Audience::Conversation, true, false, Some(false), false),
            "resolve-agent-chat-assistant-participation.util.ts:38-40 falls back to the stored flag \
             once the thread has messages"
        );
    }

    #[test]
    fn a_mention_pulls_the_assistant_into_an_unselected_conversation() {
        assert!(
            resolve_participation(AUTOMATIC, Audience::Conversation, false, true, None, false),
            "resolve-agent-chat-assistant-participation.util.ts:42"
        );
    }

    #[test]
    fn an_assistant_chat_reply_ignores_a_declined_reply_and_a_never_mode() {
        assert_eq!(
            resolve_reply_decision(NEVER, Audience::AssistantChat, false, false, false),
            ReplyDecision::AssistantChatReply,
            "resolve-agent-chat-reply-decision.util.ts:19-21 returns before both :23 and :27"
        );
    }

    #[test]
    fn a_declined_reply_skips_a_participating_assistant() {
        assert_eq!(
            resolve_reply_decision(AUTOMATIC, Audience::Conversation, true, false, false),
            ReplyDecision::Skip,
            "resolve-agent-chat-reply-decision.util.ts:23-25"
        );
    }

    #[test]
    fn a_never_workspace_skips_a_mentioned_assistant() {
        assert_eq!(
            resolve_reply_decision(NEVER, Audience::Conversation, true, true, true),
            ReplyDecision::Skip,
            "resolve-agent-chat-reply-decision.util.ts:27-29 outranks the mention at :31"
        );
    }

    #[test]
    fn a_mention_answers_before_the_participation_is_consulted() {
        assert_eq!(
            resolve_reply_decision(AUTOMATIC, Audience::DirectMessage, false, true, true),
            ReplyDecision::Reply,
            "resolve-agent-chat-reply-decision.util.ts:31-33"
        );
    }

    #[test]
    fn a_mention_only_workspace_skips_an_unmentioned_message() {
        assert_eq!(
            resolve_reply_decision(MENTION_ONLY, Audience::Conversation, true, false, true),
            ReplyDecision::Skip,
            "resolve-agent-chat-reply-decision.util.ts:35-37"
        );
    }

    #[test]
    fn a_participating_unmentioned_message_is_left_for_the_evaluator() {
        assert_eq!(
            resolve_reply_decision(AUTOMATIC, Audience::Conversation, true, false, true),
            ReplyDecision::Evaluate,
            "resolve-agent-chat-reply-decision.util.ts:39-48"
        );
        assert_eq!(
            resolve_reply_decision(AUTOMATIC, Audience::Conversation, false, false, true),
            ReplyDecision::Skip,
            "resolve-agent-chat-reply-decision.util.ts:46-48 when the participation resolves false"
        );
    }

    #[test]
    fn a_workspace_without_the_inbox_flag_generates_whatever_the_decision() {
        assert!(
            should_generate_reply(ReplyDecision::Skip, false, false, false),
            "agent-chat-reply-policy.service.ts:37-39 returns true before the decision is read"
        );
    }

    #[test]
    fn an_evaluate_decision_answers_a_pending_question_and_waits_otherwise() {
        assert!(
            should_generate_reply(ReplyDecision::Evaluate, true, true, false),
            "agent-chat-reply-policy.service.ts:77-79"
        );
        assert!(
            !should_generate_reply(ReplyDecision::Evaluate, false, true, false),
            "agent-chat-reply-policy.service.ts:81-83 answers false when no evaluation provider is \
             configured, which is the branch the port always takes"
        );
    }

    #[test]
    fn a_direct_message_follows_the_decision_without_the_inbox_flag() {
        assert!(
            should_generate_reply(ReplyDecision::Reply, false, false, true),
            "agent-chat-reply-policy.service.ts:66-71"
        );
        assert!(
            !should_generate_reply(ReplyDecision::Skip, false, false, true),
            "agent-chat-reply-policy.service.ts:73-75"
        );
    }

    #[test]
    fn the_audience_is_the_direct_message_then_the_channel_then_the_shared_audience() {
        let owner = member();
        let other = member();
        let channel = member();

        assert_eq!(
            audience_of(
                turns::CONVERSATION_DIRECT_MESSAGE,
                Some(owner),
                None,
                false,
                &[],
                false,
                1
            ),
            Audience::DirectMessage,
            "agent-chat-assistant-policy.service.ts:193-197"
        );
        assert_eq!(
            audience_of("GROUP_CHAT", Some(owner), None, false, &[], false, 1),
            Audience::Conversation,
            "agent-chat-assistant-policy.service.ts:199-206 redirects a non-standard conversation type"
        );
        assert_eq!(
            audience_of(
                turns::CONVERSATION_STANDARD,
                Some(owner),
                Some(channel),
                true,
                &[],
                true,
                5,
            ),
            Audience::Conversation,
            "agent-chat-assistant-policy.service.ts:199-206 files a channel thread as a conversation"
        );
        assert_eq!(
            audience_of(
                turns::CONVERSATION_STANDARD,
                None,
                None,
                false,
                &[],
                false,
                1
            ),
            Audience::Conversation,
            "agent-chat-assistant-policy.service.ts:203 requires an owner"
        );
        assert_eq!(
            audience_of(
                turns::CONVERSATION_STANDARD,
                Some(owner),
                None,
                true,
                &[owner],
                true,
                9,
            ),
            Audience::AssistantChat,
            "agent-chat-assistant-policy.service.ts:208-217 counts the set of owner plus candidates, \
             and the reference ignores sharing and participants until the thread is committed"
        );
        assert_eq!(
            audience_of(
                turns::CONVERSATION_STANDARD,
                Some(owner),
                None,
                true,
                &[other],
                false,
                1,
            ),
            Audience::Conversation,
            "agent-chat-assistant-policy.service.ts:214 grows the set past one"
        );
        assert_eq!(
            audience_of(
                turns::CONVERSATION_STANDARD,
                Some(owner),
                None,
                false,
                &[],
                false,
                1,
            ),
            Audience::AssistantChat,
            "agent-chat-assistant-policy.service.ts:250-252"
        );
        assert_eq!(
            audience_of(
                turns::CONVERSATION_STANDARD,
                Some(owner),
                None,
                false,
                &[],
                true,
                1,
            ),
            Audience::Conversation,
            "agent-chat-assistant-policy.service.ts:250 when the record is shared beyond its member"
        );
        assert_eq!(
            audience_of(
                turns::CONVERSATION_STANDARD,
                Some(owner),
                None,
                false,
                &[],
                false,
                2,
            ),
            Audience::Conversation,
            "agent-chat-assistant-policy.service.ts:250 counts the participants"
        );
    }

    #[test]
    fn a_direct_message_needs_the_sender_in_the_pair_and_only_pair_recipients() {
        let sender = member();
        let peer = member();
        let stranger = member();

        assert!(
            is_addressed_within_pair((Some(sender), Some(peer)), sender, &[]),
            "is-agent-chat-direct-message-addressed-within-pair.util.ts:20-25 accepts the sender as \
             a pair member with nobody addressed"
        );
        assert!(
            is_addressed_within_pair((Some(peer), Some(sender)), sender, &[peer]),
            "the pair order does not matter, only membership"
        );
        assert!(
            !is_addressed_within_pair((Some(peer), Some(stranger)), sender, &[stranger]),
            "the util requires the sender in the pair even when every recipient is one"
        );
        assert!(
            !is_addressed_within_pair((Some(sender), Some(peer)), sender, &[stranger]),
            "an addressed member outside the pair fails the every-clause"
        );
        assert!(
            !is_addressed_within_pair((Some(sender), None), sender, &[peer]),
            "an unset pair side cannot carry an addressed member"
        );
    }

    #[test]
    fn a_uuid_argument_loses_its_case_like_the_reference_lowercasing() {
        let id = Uuid::new_v4();
        let upper = id.to_string().to_uppercase();
        let parsed = Uuid::parse_str(&upper).expect("an upper-case uuid parses");

        assert_eq!(
            parsed.to_string(),
            id.to_string(),
            "the util compares addressed ids after toLowerCase(), which the port gets from parsing \
             the uuid before comparing"
        );
    }

    #[test]
    fn a_direct_message_reply_goes_to_the_other_side_of_the_pair_only() {
        let sender = member();
        let peer = member();
        let ids = direct_message_recipients((Some(sender), Some(peer)), sender);

        assert_eq!(
            ids,
            vec![peer],
            "agent-chat-member-message-sender.service.ts:158-163 filters the actor out"
        );
        assert_eq!(
            direct_message_recipients((None, Some(peer)), sender),
            vec![peer],
            "an unset side of the pair is dropped"
        );
    }

    #[test]
    fn a_null_channel_is_provided_but_not_defined() {
        let absent = ChannelArg::Absent;
        let null = ChannelArg::Null;
        let defined = ChannelArg::Id(member());

        assert!(
            !absent.is_defined() && !absent.is_provided(),
            "an omitted channelId is undefined for both checks"
        );
        assert!(
            !null.is_defined() && null.is_provided(),
            "agent-chat-member-message-sender.service.ts:93 treats null as no channel while :167 \
             treats it as an instruction to file the chat in no channel"
        );
        assert!(
            defined.is_defined() && defined.is_provided() && defined.id().is_some(),
            "a UUID channelId is defined for both checks"
        );
    }

    #[test]
    fn recipients_are_validated_only_when_the_assistant_is_left_out_and_no_channel_is_given() {
        let recipient = member();

        assert!(
            should_validate_recipients(false, false, ChannelArg::Null, &[recipient], &[]),
            "agent-chat-member-message-sender.service.ts:90-95 reads isDefined(channelId), so null \
             keeps the validation on"
        );
        assert!(
            !should_validate_recipients(false, false, ChannelArg::Id(recipient), &[recipient], &[]),
            "agent-chat-member-message-sender.service.ts:93 skips it once a channel carries the message"
        );
        assert!(
            !should_validate_recipients(true, false, ChannelArg::Absent, &[recipient], &[]),
            "agent-chat-member-message-sender.service.ts:91 skips it when the assistant is included"
        );
        assert!(
            !should_validate_recipients(false, true, ChannelArg::Absent, &[recipient], &[]),
            "agent-chat-member-message-sender.service.ts:92 skips it when the assistant is mentioned"
        );
        assert!(
            !should_validate_recipients(false, false, ChannelArg::Absent, &[], &[]),
            "agent-chat-member-message-sender.service.ts:94-95 needs a requested member"
        );
    }

    #[test]
    fn an_assistant_chat_with_only_unfit_recipients_cannot_be_created() {
        assert!(
            is_left_out_of_an_assistant_chat(true, false, false, true, Audience::AssistantChat),
            "agent-chat-assistant-policy.service.ts:77-89"
        );
        assert!(
            !is_left_out_of_an_assistant_chat(false, false, false, true, Audience::AssistantChat),
            "agent-chat-assistant-policy.service.ts:78 limits the check to the first message"
        );
        assert!(
            !is_left_out_of_an_assistant_chat(true, true, false, true, Audience::AssistantChat),
            "agent-chat-assistant-policy.service.ts:79 lets an opted-in assistant through"
        );
        assert!(
            !is_left_out_of_an_assistant_chat(true, false, true, true, Audience::AssistantChat),
            "agent-chat-assistant-policy.service.ts:80 lets a mention through"
        );
        assert!(
            !is_left_out_of_an_assistant_chat(true, false, false, true, Audience::Conversation),
            "agent-chat-assistant-policy.service.ts:81 only guards a one-to-one assistant chat"
        );
    }

    #[test]
    fn addressing_survives_only_for_an_inbox_or_a_direct_message() {
        assert!(
            keeps_addressing(true, false),
            "the inbox delivers mentions to participants"
        );
        assert!(
            keeps_addressing(false, true),
            "a direct message always addresses its pair"
        );
        assert!(
            !keeps_addressing(false, false),
            "without the inbox flag the participant rows are not written, so nothing is delivered"
        );
    }

    #[test]
    fn a_replayed_message_only_recarries_the_first_message_or_pair_recipients() {
        let recipient = member();

        assert_eq!(
            replay_recipients(true, true, false, &[recipient]),
            vec![recipient],
            "the first message of an inbox workspace carries its requested recipients"
        );
        assert_eq!(
            replay_recipients(true, false, false, &[recipient]),
            Vec::<Uuid>::new(),
            "a later message does not re-add the initial recipients"
        );
        assert_eq!(
            replay_recipients(false, true, true, &[recipient]),
            vec![recipient],
            "a direct message re-derives the pair on every replay"
        );
    }

    #[test]
    fn delivered_ids_keep_the_requested_order_and_stop_at_the_delivered_count() {
        let first = member();
        let second = member();
        let third = member();

        assert_eq!(
            delivered_intersection(&[second, third], &[third, second, third], None),
            vec![third, second],
            "the request order is kept and a repeat is dropped once"
        );
        assert_eq!(
            delivered_intersection(&[first, second], &[first, second, third], Some(1)),
            vec![first],
            "a partial delivery reports only the members that received it"
        );
        assert_eq!(
            delivered_intersection(&[first], &[first], Some(0)),
            Vec::<Uuid>::new(),
            "no delivery reports nobody"
        );
        assert_eq!(
            delivered_intersection(&[second], &[first], None),
            Vec::<Uuid>::new(),
            "a member outside the eligible set is never reported as delivered"
        );
    }

    #[test]
    fn the_thread_preview_keeps_the_reference_length() {
        assert_eq!(turns::LAST_MESSAGE_TEXT_MAX_LENGTH, 280);
        assert_eq!(
            truncated_text(&"x".repeat(400)).chars().count(),
            280,
            "agent-chat-thread-last-message-text-max-length.constant.ts:1 caps the preview"
        );
        assert_eq!(
            truncated_text("short"),
            "short",
            "a short preview is untouched"
        );
        assert_eq!(truncated_text(""), "", "an empty message previews as empty");
    }

    #[test]
    fn the_send_result_carries_the_reference_field_set() {
        let message_id = member();
        let recipient = member();
        let result = send_result(message_id, true, Some("stream-1"), &[recipient], &[]);
        let object = result
            .as_object()
            .expect("sendChatMessage answers with an object");

        for key in [
            "messageId",
            "queued",
            "streamId",
            "mentionedParticipantWorkspaceMemberIds",
            "recipientParticipantWorkspaceMemberIds",
        ] {
            assert!(
                object.contains_key(key),
                "send-chat-message-result.dto.ts declares {key}"
            );
        }

        assert_eq!(
            object.len(),
            5,
            "the port adds no field beyond the reference DTO"
        );
        assert_eq!(object["messageId"], json!(message_id.to_string()));
        assert_eq!(object["queued"], json!(true));
        assert_eq!(object["streamId"], json!("stream-1"));
        assert_eq!(
            object["mentionedParticipantWorkspaceMemberIds"],
            json!([recipient.to_string()])
        );
        assert_eq!(object["recipientParticipantWorkspaceMemberIds"], json!([]));
    }

    #[test]
    fn an_unqueued_send_reports_the_live_stream_and_no_queue_flag() {
        let message_id = member();
        let result = send_result(message_id, false, None, &[], &[]);

        assert_eq!(result["queued"], json!(false));
        assert_eq!(
            result["streamId"],
            Value::Null,
            "a send that started a reply reports no stream id"
        );
    }

    #[test]
    fn the_retry_result_nulls_the_addressing_lists() {
        let message_id = member();
        let result = retry_result(Some(message_id), Some("stream-2"));
        let missing = retry_result(None, None);

        assert_eq!(result["messageId"], json!(message_id.to_string()));
        assert_eq!(
            result["queued"],
            json!(false),
            "retryChatMessage never re-queues"
        );
        assert_eq!(result["streamId"], json!("stream-2"));
        assert_eq!(
            result["mentionedParticipantWorkspaceMemberIds"],
            Value::Null,
            "the retry does not restate addressing"
        );
        assert_eq!(missing["messageId"], Value::Null);
    }

    #[test]
    fn a_human_owner_is_not_reported_as_an_application_sender() {
        let auth = auth_context(None, None);
        let actor = auth
            .workspace_member_id
            .expect("the fixture auth carries a member");

        assert_eq!(
            sender_application_id(&auth, actor),
            None,
            "a human context writing its own message leaves the application attribution empty"
        );

        let application_id = member();
        let app_auth = auth_context(None, Some(application_id));
        let stranger = member();

        assert_eq!(
            sender_application_id(&app_auth, stranger),
            Some(application_id),
            "an application context is attributed to the calling application"
        );

        let key_auth = auth_context(Some(member()), None);

        assert_eq!(
            sender_application_id(&key_auth, stranger),
            None,
            "an api key without an application row has nothing to attribute"
        );
    }

    #[test]
    fn the_system_prompt_is_the_ported_assistant_identity() {
        assert_eq!(
            CHAT_SYSTEM_PROMPT, "You are a helpful AI assistant integrated into Nudge, a CRM.",
            "the prompt the port sends ahead of the conversation history"
        );
        assert_eq!(
            AGENT_CHAT_FILE_FOLDER, "agent-chat",
            "the folder an attachment must be uploaded under to be accepted"
        );
        assert_eq!(QUEUE_DRAIN_LIMIT, 8, "the backlog a single send may drain");
    }

    #[test]
    fn a_thread_id_argument_must_be_a_uuid_and_an_absent_one_is_a_validation_error() {
        assert_eq!(
            errors::thread_not_found().code,
            crate::metadata::api::errors::NOT_FOUND,
            "every grant and lookup failure launders to THREAD_NOT_FOUND as the reference does"
        );
        assert_eq!(
            errors::no_failed_turn_to_retry().code,
            crate::metadata::api::errors::CONFLICT,
            "retryChatMessage reports an absent failed turn as a conflict"
        );
    }
}

#[cfg(test)]
mod db_tests {
    use super::*;
    use crate::metadata::api::graphql::parse_request;
    use crate::metadata::api::graphql::select_operation;
    use crate::metadata::api::graphql::GraphqlRequestBody;
    use crate::metadata::api::graphql::OperationKind;
    use crate::query::runner::test_support::drop_workspace;
    use crate::query::runner::test_support::seeded_workspace;
    use crate::query::runner::test_support::SeededWorkspace;
    use crate::query::runner::test_support::DB_TEST_LOCK;
    use sqlx::Row;

    const DTO_KEYS: [&str; 14] = [
        "__typename",
        "contextWindowTokens",
        "conversationSize",
        "createdAt",
        "deletedAt",
        "id",
        "isAssistantParticipant",
        "title",
        "totalCacheReadTokens",
        "totalInputCredits",
        "totalInputTokens",
        "totalOutputCredits",
        "totalOutputTokens",
        "updatedAt",
    ];

    const SEND_KEYS: [&str; 5] = [
        "messageId",
        "mentionedParticipantWorkspaceMemberIds",
        "queued",
        "recipientParticipantWorkspaceMemberIds",
        "streamId",
    ];

    fn sorted_keys(value: &Value) -> Vec<String> {
        value
            .as_object()
            .map(|object| {
                let mut keys: Vec<String> = object.keys().cloned().collect();
                keys.sort();
                keys
            })
            .unwrap_or_default()
    }

    fn holds_exactly(value: &Value, expected: &[&str]) -> bool {
        let mut want: Vec<String> = expected.iter().map(|key| key.to_string()).collect();
        want.sort();
        sorted_keys(value) == want
    }

    fn pin_mock_provider() {
        std::env::set_var(llm::ENV_MODEL_IDS, "openai/gpt-4o-mini");
        std::env::set_var(llm::ENV_DEFAULT_MODEL_ID, "openai/gpt-4o-mini");
        std::env::remove_var(llm::ENV_BASE_URL);
        std::env::remove_var(llm::ENV_API_KEY);
    }

    async fn answer(
        seeded: &SeededWorkspace,
        auth: &AuthContext,
        query: &str,
    ) -> Result<Value, GraphQlError> {
        let request = parse_request(GraphqlRequestBody {
            query: Some(query.to_string()),
            operation_name: None,
            variables: Some(json!({})),
            extensions: None,
        })
        .expect("parses the ai mutation");
        let selected = select_operation(&request).expect("selects the ai operation");
        let ctx = OperationContext {
            state: &seeded.state,
            workspace_id: seeded.workspace_id,
            auth: Some(auth),
            selection: &selected.field,
            variables: &request.variables,
            is_query: selected.kind == OperationKind::Query,
        };

        crate::ai::dispatch(&ctx).await
    }

    async fn enable_chat(seeded: &SeededWorkspace, key: &str) {
        sqlx::query(
            "INSERT INTO core.\"featureFlag\" (key, \"workspaceId\", value) \
             VALUES ($1, $2, true) ON CONFLICT DO NOTHING",
        )
        .bind(key)
        .bind(seeded.workspace_id)
        .execute(&seeded.state.core_pool)
        .await
        .expect("enables the chat feature flag");
    }

    async fn available_member(seeded: &SeededWorkspace, tag: &str) -> Uuid {
        let pool = &seeded.state.core_pool;
        let user_id = Uuid::new_v4();
        sqlx::query("INSERT INTO core.user (id, email) VALUES ($1, $2)")
            .bind(user_id)
            .bind(format!("ai-{}-{}@example.test", tag, user_id.simple()))
            .execute(pool)
            .await
            .expect("inserts the peer user");
        sqlx::query(
            "INSERT INTO core.\"userWorkspace\" (\"userId\", \"workspaceId\") VALUES ($1, $2)",
        )
        .bind(user_id)
        .bind(seeded.workspace_id)
        .execute(pool)
        .await
        .expect("links the peer to the workspace");
        let member_id = Uuid::new_v4();
        access::db_tests::seed_member_row(seeded, member_id, user_id).await;
        member_id
    }

    struct ThreadRow {
        is_private: bool,
        is_assistant_participant: bool,
        conversation_type: String,
        active_stream_id: Option<String>,
        last_message_text: Option<String>,
        owner_member_id: Option<Uuid>,
        input_credits: f64,
        output_credits: f64,
        conversation_size: f64,
    }

    async fn thread_row(seeded: &SeededWorkspace, thread_id: Uuid) -> ThreadRow {
        let row = sqlx::query(sqlx::AssertSqlSafe(format!(
            "SELECT \"_isPrivate\", \"isAssistantParticipant\", \
             \"conversationType\"::text AS conversation_type, \"activeStreamId\", \
             \"lastMessageText\", \"workspaceMemberId\", \
             \"totalInputCredits\"::float8 AS total_input_credits, \
             \"totalOutputCredits\"::float8 AS total_output_credits, \
             \"conversationSize\"::float8 AS conversation_size \
             FROM \"{}\".\"{}\" WHERE id = $1",
            seeded.schema_name,
            turns::THREAD_TABLE
        )))
        .bind(thread_id)
        .fetch_one(&seeded.state.core_pool)
        .await
        .expect("reads the thread row");

        ThreadRow {
            is_private: row
                .try_get::<bool, _>("_isPrivate")
                .expect("thread privacy"),
            is_assistant_participant: row
                .try_get::<bool, _>("isAssistantParticipant")
                .expect("assistant participation"),
            conversation_type: row
                .try_get::<String, _>("conversation_type")
                .expect("conversation type"),
            active_stream_id: row
                .try_get::<Option<String>, _>("activeStreamId")
                .expect("active stream id"),
            last_message_text: row
                .try_get::<Option<String>, _>("lastMessageText")
                .expect("last message text"),
            owner_member_id: row
                .try_get::<Option<Uuid>, _>("workspaceMemberId")
                .expect("owner member id"),
            input_credits: row
                .try_get::<f64, _>("total_input_credits")
                .expect("input credits"),
            output_credits: row
                .try_get::<f64, _>("total_output_credits")
                .expect("output credits"),
            conversation_size: row
                .try_get::<f64, _>("conversation_size")
                .expect("conversation size"),
        }
    }

    struct MessageRow {
        role: String,
        status: String,
        turn_id: Option<Uuid>,
        sender_member_id: Option<Uuid>,
    }

    async fn message_rows(seeded: &SeededWorkspace, thread_id: Uuid) -> Vec<MessageRow> {
        let rows = sqlx::query(sqlx::AssertSqlSafe(format!(
            "SELECT role, status, \"turnId\", \"senderWorkspaceMemberId\" \
             FROM \"{}\".\"{}\" WHERE \"threadId\" = $1 ORDER BY \"createdAt\" ASC, role ASC",
            seeded.schema_name,
            turns::MESSAGE_TABLE
        )))
        .bind(thread_id)
        .fetch_all(&seeded.state.core_pool)
        .await
        .expect("reads the message rows");

        rows.into_iter()
            .map(|row| MessageRow {
                role: row.try_get::<String, _>("role").expect("message role"),
                status: row.try_get::<String, _>("status").expect("message status"),
                turn_id: row
                    .try_get::<Option<Uuid>, _>("turnId")
                    .expect("message turn id"),
                sender_member_id: row
                    .try_get::<Option<Uuid>, _>("senderWorkspaceMemberId")
                    .expect("message sender"),
            })
            .collect()
    }

    async fn turn_rows(seeded: &SeededWorkspace, thread_id: Uuid) -> Vec<(String, bool)> {
        let rows = sqlx::query(sqlx::AssertSqlSafe(format!(
            "SELECT status, (\"endedAt\" IS NOT NULL) AS is_ended FROM \"{}\".\"{}\" \
             WHERE \"threadId\" = $1 ORDER BY \"createdAt\" ASC",
            seeded.schema_name,
            turns::TURN_TABLE
        )))
        .bind(thread_id)
        .fetch_all(&seeded.state.core_pool)
        .await
        .expect("reads the turn rows");

        rows.into_iter()
            .map(|row| {
                (
                    row.try_get::<String, _>("status").expect("turn status"),
                    row.try_get::<bool, _>("is_ended")
                        .expect("turn ended marker"),
                )
            })
            .collect()
    }

    async fn part_rows(
        seeded: &SeededWorkspace,
        message_id: Uuid,
    ) -> Vec<(String, Option<String>)> {
        let rows = sqlx::query(sqlx::AssertSqlSafe(format!(
            "SELECT type, \"textContent\" FROM \"{}\".\"{}\" WHERE \"messageId\" = $1 \
             ORDER BY \"orderIndex\" ASC",
            seeded.schema_name,
            turns::PART_TABLE
        )))
        .bind(message_id)
        .fetch_all(&seeded.state.core_pool)
        .await
        .expect("reads the part rows");

        rows.into_iter()
            .map(|row| {
                (
                    row.try_get::<String, _>("type").expect("part type"),
                    row.try_get::<Option<String>, _>("textContent")
                        .expect("part text"),
                )
            })
            .collect()
    }

    async fn share_rows(seeded: &SeededWorkspace, thread_id: Uuid) -> Vec<(String, String, Uuid)> {
        let rows = sqlx::query(sqlx::AssertSqlSafe(format!(
            "SELECT \"principalType\"::text AS principal_type, \
             \"accessLevel\"::text AS access_level, \"rowCause\"::text AS row_cause, \"principalId\" \
             FROM \"{}\".\"{}\" WHERE \"recordId\" = $1",
            seeded.schema_name,
            turns::RECORD_SHARE_TABLE
        )))
        .bind(thread_id)
        .fetch_all(&seeded.state.core_pool)
        .await
        .expect("reads the share rows");

        rows.into_iter()
            .map(|row| {
                (
                    row.try_get::<String, _>("principal_type")
                        .expect("share principal type"),
                    row.try_get::<String, _>("access_level")
                        .expect("share access level"),
                    row.try_get::<Uuid, _>("principalId")
                        .expect("share principal id"),
                )
            })
            .collect()
    }

    async fn participant_rows(seeded: &SeededWorkspace, thread_id: Uuid) -> Vec<(Uuid, bool)> {
        let rows = sqlx::query(sqlx::AssertSqlSafe(format!(
            "SELECT \"workspaceMemberId\", (\"lastReadAt\" IS NOT NULL) AS has_read_stamp \
             FROM \"{}\".\"{}\" WHERE \"threadId\" = $1",
            seeded.schema_name,
            turns::PARTICIPANT_TABLE
        )))
        .bind(thread_id)
        .fetch_all(&seeded.state.core_pool)
        .await
        .expect("reads the participant rows");

        rows.into_iter()
            .map(|row| {
                (
                    row.try_get::<Uuid, _>("workspaceMemberId")
                        .expect("participant member id"),
                    row.try_get::<bool, _>("has_read_stamp")
                        .expect("participant read stamp"),
                )
            })
            .collect()
    }

    async fn pair_of(seeded: &SeededWorkspace, thread_id: Uuid) -> (Option<Uuid>, Option<Uuid>) {
        let row = sqlx::query(sqlx::AssertSqlSafe(format!(
            "SELECT \"directMessageFirstWorkspaceMemberId\" AS first_member, \
             \"directMessageSecondWorkspaceMemberId\" AS second_member \
             FROM \"{}\".\"{}\" WHERE id = $1",
            seeded.schema_name,
            turns::THREAD_TABLE
        )))
        .bind(thread_id)
        .fetch_one(&seeded.state.core_pool)
        .await
        .expect("reads the direct message pair");

        (
            row.try_get::<Option<Uuid>, _>("first_member")
                .expect("first pair member"),
            row.try_get::<Option<Uuid>, _>("second_member")
                .expect("second pair member"),
        )
    }

    async fn created_thread(seeded: &SeededWorkspace, auth: &AuthContext) -> Uuid {
        let query = format!(
            "mutation {{ createChatThread {{ {} }} }}",
            DTO_KEYS.join(" ")
        );
        let value = answer(seeded, auth, query.as_str())
            .await
            .expect("createChatThread opens the thread the later roots act on");

        Uuid::parse_str(value["id"].as_str().unwrap_or_default()).expect("thread uuid")
    }

    struct Ready {
        auth: AuthContext,
        member_id: Uuid,
    }

    async fn ready_caller(seeded: &SeededWorkspace) -> Ready {
        let (role_id, application_id) = access::db_tests::fixture_role(seeded).await;
        let object_id = access::db_tests::thread_object_id(seeded).await;
        let caller = access::db_tests::seed_caller(seeded, role_id, application_id).await;
        access::db_tests::grant_ai_flag(seeded, role_id, application_id).await;
        access::db_tests::grant_object_operations(
            seeded,
            role_id,
            application_id,
            object_id,
            true,
            true,
        )
        .await;
        access::db_tests::refresh_permissions(seeded);

        Ready {
            auth: access::db_tests::auth(seeded, &caller),
            member_id: caller.workspace_member_id,
        }
    }

    #[tokio::test]
    async fn create_chat_thread_answers_the_dto_and_writes_the_owner_share() {
        let Some(url) = std::env::var("NUDGE_TEST_DATABASE_URL").ok() else {
            return;
        };
        let _guard = DB_TEST_LOCK.lock().await;
        let seeded = seeded_workspace(&url).await.expect("seeded chat workspace");
        let caller = ready_caller(&seeded).await;
        let query = format!(
            "mutation {{ createChatThread {{ {} }} }}",
            DTO_KEYS.join(" ")
        );

        let value = answer(&seeded, &caller.auth, query.as_str())
            .await
            .expect("createChatThread answers with the thread dto");

        assert!(
            holds_exactly(&value, &DTO_KEYS),
            "the AgentChatThread dto key set drifted: {:?}",
            sorted_keys(&value)
        );
        assert_eq!(value["__typename"], "AgentChatThread");
        assert!(value["title"].is_null());
        assert!(value["deletedAt"].is_null());
        assert!(value["contextWindowTokens"].is_null());
        assert_eq!(value["isAssistantParticipant"], json!(true));
        assert_eq!(value["conversationSize"].as_i64(), Some(0));
        assert_eq!(value["totalInputCredits"].as_f64(), Some(0.0));
        let thread_id = Uuid::parse_str(value["id"].as_str().unwrap_or_default())
            .expect("the dto id is the created thread uuid");
        let row = thread_row(&seeded, thread_id).await;

        assert!(
            row.is_private,
            "createChatThread marks the row private as a PRIVATE_BY_DEFAULT object"
        );
        assert!(
            row.is_assistant_participant,
            "a channel-less thread keeps Ada as a participant"
        );
        assert_eq!(row.conversation_type, turns::CONVERSATION_STANDARD);
        assert_eq!(row.owner_member_id, Some(caller.member_id));
        assert_eq!(
            share_rows(&seeded, thread_id).await,
            vec![(
                "WORKSPACE_MEMBER".to_string(),
                "FULL".to_string(),
                caller.member_id
            )],
            "the owner is reached through the OWNER/FULL record share, not a participation check"
        );
        assert_eq!(
            participant_rows(&seeded, thread_id).await,
            vec![(caller.member_id, true)],
            "the creating member is stamped as a read participant"
        );

        drop_workspace(&seeded).await;
    }

    #[tokio::test]
    async fn a_caller_without_the_ai_flag_is_laundered_before_any_row_lands() {
        let Some(url) = std::env::var("NUDGE_TEST_DATABASE_URL").ok() else {
            return;
        };
        let _guard = DB_TEST_LOCK.lock().await;
        let seeded = seeded_workspace(&url)
            .await
            .expect("seeded unflagged workspace");
        let (role_id, application_id) = access::db_tests::fixture_role(&seeded).await;
        let object_id = access::db_tests::thread_object_id(&seeded).await;
        let caller = access::db_tests::seed_caller(&seeded, role_id, application_id).await;
        access::db_tests::grant_object_operations(
            &seeded,
            role_id,
            application_id,
            object_id,
            true,
            true,
        )
        .await;
        access::db_tests::refresh_permissions(&seeded);
        let before = thread_count(&seeded).await;
        let auth = access::db_tests::auth(&seeded, &caller);
        let create = format!(
            "mutation {{ createChatThread {{ {} }} }}",
            DTO_KEYS.join(" ")
        );

        let denied = answer(&seeded, &auth, create.as_str())
            .await
            .expect_err("the ai flag gate refuses an unflagged caller");
        assert_eq!(denied.code, crate::metadata::api::errors::NOT_FOUND);
        assert_eq!(errors::ai_code(&denied), Some(errors::THREAD_NOT_FOUND));
        assert_eq!(denied.message, errors::THREAD_NOT_FOUND_MESSAGE);
        assert_eq!(
            errors::extension_keys(&denied).join(","),
            "code,subCode,userFriendlyMessage"
        );
        assert_eq!(
            thread_count(&seeded).await,
            before,
            "the flag gate runs ahead of the thread insert"
        );

        let thread_id = Uuid::new_v4();
        let message_id = Uuid::new_v4();
        let send = send_query(thread_id, message_id, "Hi Ada");
        let denied_send = answer(&seeded, &auth, send.as_str())
            .await
            .expect_err("sendChatMessage is gated by the same flag");
        assert_eq!(
            errors::ai_code(&denied_send),
            Some(errors::THREAD_NOT_FOUND),
            "sendChatMessage launders the flag denial like the reference resolver"
        );
        assert_eq!(
            thread_count(&seeded).await,
            before,
            "a flagged-out send must not create the thread it was asked to start"
        );

        drop_workspace(&seeded).await;
    }

    async fn thread_count(seeded: &SeededWorkspace) -> i64 {
        sqlx::query_scalar(sqlx::AssertSqlSafe(format!(
            "SELECT count(*) FROM \"{}\".\"{}\"",
            seeded.schema_name,
            turns::THREAD_TABLE
        )))
        .fetch_one(&seeded.state.core_pool)
        .await
        .expect("counts thread rows")
    }

    fn send_query(thread_id: Uuid, message_id: Uuid, text: &str) -> String {
        format!(
            "mutation {{ sendChatMessage(threadId: \"{thread_id}\", messageId: \"{message_id}\", \
             text: \"{text}\") {{ {} }} }}",
            SEND_KEYS.join(" ")
        )
    }

    #[tokio::test]
    async fn a_defined_channel_id_answers_chat_channel_not_found_without_creating_a_thread() {
        let Some(url) = std::env::var("NUDGE_TEST_DATABASE_URL").ok() else {
            return;
        };
        let _guard = DB_TEST_LOCK.lock().await;
        let seeded = seeded_workspace(&url)
            .await
            .expect("seeded channel workspace");
        let caller = ready_caller(&seeded).await;
        let before = thread_count(&seeded).await;
        let channel_id = Uuid::new_v4();
        let query = format!(
            "mutation {{ createChatThread(channelId: \"{channel_id}\") {{ {} }} }}",
            DTO_KEYS.join(" ")
        );

        let error = answer(&seeded, &caller.auth, query.as_str())
            .await
            .expect_err("a defined channel is refused while no channel store exists");
        assert_eq!(error.code, crate::metadata::api::errors::NOT_FOUND);
        assert_eq!(
            errors::ai_code(&error),
            Some(errors::CHAT_CHANNEL_NOT_FOUND)
        );
        assert_eq!(error.message, errors::CHAT_CHANNEL_NOT_FOUND_MESSAGE);
        assert_eq!(
            error
                .extensions
                .get("userFriendlyMessage")
                .and_then(Value::as_str),
            Some("Channel not found.")
        );
        assert_eq!(
            thread_count(&seeded).await,
            before,
            "the channel check precedes the thread insert"
        );

        let thread_id = Uuid::new_v4();
        let message_id = Uuid::new_v4();
        let send = format!(
            "mutation {{ sendChatMessage(threadId: \"{thread_id}\", messageId: \"{message_id}\", \
             text: \"Hi\", channelId: \"{channel_id}\") {{ {} }} }}",
            SEND_KEYS.join(" ")
        );
        let send_error = answer(&seeded, &caller.auth, send.as_str())
            .await
            .expect_err("sendChatMessage cannot start a channel thread either");
        assert_eq!(
            errors::ai_code(&send_error),
            Some(errors::CHAT_CHANNEL_NOT_FOUND)
        );
        assert_eq!(
            thread_count(&seeded).await,
            before,
            "the rejected send leaves no thread behind"
        );

        drop_workspace(&seeded).await;
    }

    #[tokio::test]
    async fn a_send_with_a_reply_completes_the_turn_and_prices_it_against_the_thread() {
        let Some(url) = std::env::var("NUDGE_TEST_DATABASE_URL").ok() else {
            return;
        };
        let _guard = DB_TEST_LOCK.lock().await;
        pin_mock_provider();
        let seeded = seeded_workspace(&url)
            .await
            .expect("seeded reply workspace");
        let caller = ready_caller(&seeded).await;
        let thread_id = Uuid::new_v4();
        let message_id = Uuid::new_v4();
        let query = send_query(thread_id, message_id, "Hi Ada");

        let value = answer(&seeded, &caller.auth, query.as_str())
            .await
            .expect("sendChatMessage answers with the send result");
        assert!(
            holds_exactly(&value, &SEND_KEYS),
            "the sendChatMessage result key set drifted: {:?}",
            sorted_keys(&value)
        );
        assert_eq!(value["messageId"], message_id.to_string());
        assert_eq!(value["queued"], json!(false));
        assert_eq!(value["mentionedParticipantWorkspaceMemberIds"], json!([]));
        assert_eq!(value["recipientParticipantWorkspaceMemberIds"], json!([]));
        let stream_id = value["streamId"].as_str().unwrap_or_default().to_string();
        assert!(
            !stream_id.is_empty(),
            "a started reply reports the stream that owns it"
        );

        let row = thread_row(&seeded, thread_id).await;
        assert!(
            row.active_stream_id.is_none(),
            "the drained reply releases the thread claim"
        );
        assert_eq!(
            row.last_message_text.as_deref(),
            Some("Hi Ada"),
            "the thread preview keeps the member text"
        );
        assert!(
            row.input_credits > 0.0,
            "the input leg of the mock usage is deducted through credits.rs"
        );
        assert!(
            row.output_credits > 0.0,
            "the output leg of the mock usage is deducted through credits.rs"
        );
        assert_eq!(
            row.conversation_size, 15.0,
            "conversationSize holds the summed usage the provider reported"
        );

        let messages = message_rows(&seeded, thread_id).await;
        let mut roles: Vec<&str> = messages
            .iter()
            .map(|message| message.role.as_str())
            .collect();
        roles.sort_unstable();
        assert_eq!(
            roles,
            vec![turns::ROLE_ASSISTANT, turns::ROLE_USER],
            "a drained reply persists both sides of the exchange"
        );
        let sent = messages
            .iter()
            .find(|message| message.role == turns::ROLE_USER)
            .expect("the member message row");
        assert_eq!(sent.status, turns::MESSAGE_SENT);
        assert_eq!(sent.sender_member_id, Some(caller.member_id));
        let turn_id = sent.turn_id.expect("the member message owns the turn");
        let answered = messages
            .iter()
            .find(|message| message.role == turns::ROLE_ASSISTANT)
            .expect("the assistant message row");
        assert_eq!(answered.turn_id, Some(turn_id));
        assert_eq!(
            turn_rows(&seeded, thread_id).await,
            vec![(turns::TURN_COMPLETED.to_string(), true)],
            "a text-only run settles the turn as completed and closed"
        );

        let assistant_id = llm::assistant_message_id(stream_id.as_str());
        let parts = part_rows(&seeded, assistant_id).await;
        assert_eq!(
            parts,
            vec![("text".to_string(), Some("mock reply".to_string()))],
            "the streamed text lands as one ordered text part on the assistant message"
        );

        drop_workspace(&seeded).await;
    }

    #[tokio::test]
    async fn a_send_that_cannot_claim_the_thread_stays_queued() {
        let Some(url) = std::env::var("NUDGE_TEST_DATABASE_URL").ok() else {
            return;
        };
        let _guard = DB_TEST_LOCK.lock().await;
        pin_mock_provider();
        let seeded = seeded_workspace(&url)
            .await
            .expect("seeded queue workspace");
        let caller = ready_caller(&seeded).await;
        let thread_id = created_thread(&seeded, &caller.auth).await;
        let held = "held-by-another-worker";

        assert!(
            stream::try_claim_stream(
                &seeded.state.core_pool,
                &seeded.schema_name,
                thread_id,
                held
            )
            .await
            .expect("claims the thread"),
            "the held claim must land on an unclaimed thread"
        );
        stream::mark_running(&seeded.state.redis, held)
            .await
            .expect("heartbeat for the held claim");

        let message_id = Uuid::new_v4();
        let query = send_query(thread_id, message_id, "queued text");
        let value = answer(&seeded, &caller.auth, query.as_str())
            .await
            .expect("a send against a busy thread still answers");

        assert_eq!(value["queued"], json!(true));
        assert_eq!(
            value["streamId"],
            Value::Null,
            "a queued message reports no stream of its own"
        );
        assert_eq!(value["messageId"], message_id.to_string());

        let messages = message_rows(&seeded, thread_id).await;
        assert_eq!(
            messages.len(),
            1,
            "the queued send writes exactly its own message row"
        );
        assert_eq!(messages[0].status, turns::MESSAGE_QUEUED);
        assert_eq!(
            messages[0].turn_id, None,
            "a queued message waits without opening a turn"
        );
        assert!(
            turn_rows(&seeded, thread_id).await.is_empty(),
            "the inline drain yields to the worker holding the claim"
        );
        let row = thread_row(&seeded, thread_id).await;
        assert_eq!(
            row.active_stream_id.as_deref(),
            Some(held),
            "the queued send leaves the foreign claim untouched"
        );

        stream::clear_heartbeat(&seeded.state.redis, held).await;
        drop_workspace(&seeded).await;
    }

    #[tokio::test]
    async fn stop_answers_true_when_nothing_holds_the_thread() {
        let Some(url) = std::env::var("NUDGE_TEST_DATABASE_URL").ok() else {
            return;
        };
        let _guard = DB_TEST_LOCK.lock().await;
        let seeded = seeded_workspace(&url).await.expect("seeded stop workspace");
        let caller = ready_caller(&seeded).await;
        let thread_id = created_thread(&seeded, &caller.auth).await;
        let query = format!("mutation {{ stopAgentChatStream(threadId: \"{thread_id}\") }}");

        let value = answer(&seeded, &caller.auth, query.as_str())
            .await
            .expect("stop on an idle thread answers like the reference");

        assert_eq!(value, json!(true));
        assert_eq!(
            turn_rows(&seeded, thread_id).await,
            Vec::<(String, bool)>::new(),
            "an idle stop writes no turn"
        );

        drop_workspace(&seeded).await;
    }

    #[tokio::test]
    async fn stop_ends_a_held_claim_as_a_cancelled_turn() {
        let Some(url) = std::env::var("NUDGE_TEST_DATABASE_URL").ok() else {
            return;
        };
        let _guard = DB_TEST_LOCK.lock().await;
        let seeded = seeded_workspace(&url)
            .await
            .expect("seeded cancel workspace");
        let caller = ready_caller(&seeded).await;
        let thread_id = created_thread(&seeded, &caller.auth).await;
        let stream_id = "stream-to-cancel";
        let turn_id = Uuid::new_v4();

        turns::insert_turn(
            &seeded.state.core_pool,
            &seeded.schema_name,
            turn_id,
            Some(thread_id),
            turns::TURN_RUNNING,
            Some("openai/gpt-4o-mini"),
            turns::TurnActor::default(),
        )
        .await
        .expect("opens a running turn");
        assert!(
            stream::try_claim_stream(
                &seeded.state.core_pool,
                &seeded.schema_name,
                thread_id,
                stream_id
            )
            .await
            .expect("claims the thread"),
            "the cancel target needs a live claim"
        );

        let query = format!("mutation {{ stopAgentChatStream(threadId: \"{thread_id}\") }}");
        let value = answer(&seeded, &caller.auth, query.as_str())
            .await
            .expect("stopAgentChatStream answers true");

        assert_eq!(value, json!(true));
        let row = thread_row(&seeded, thread_id).await;
        assert_eq!(
            row.active_stream_id, None,
            "the stop releases the thread claim it was asked to abort"
        );
        assert_eq!(
            turn_rows(&seeded, thread_id).await,
            vec![(turns::TURN_CANCELLED.to_string(), true)],
            "the running turn is closed as cancelled with its end marker"
        );
        assert_eq!(
            sqlx::query(sqlx::AssertSqlSafe(format!(
                "SELECT error FROM \"{}\".\"{}\" WHERE id = $1",
                seeded.schema_name,
                turns::TURN_TABLE
            )))
            .bind(turn_id)
            .fetch_one(&seeded.state.core_pool)
            .await
            .expect("reads the cancelled turn")
            .try_get::<Option<Value>, _>("error")
            .expect("turn error column"),
            None,
            "a user cancel keeps the turn error empty, unlike an interrupted stream"
        );

        drop_workspace(&seeded).await;
    }

    #[tokio::test]
    async fn retry_reports_a_conflict_when_the_latest_turn_is_not_failed() {
        let Some(url) = std::env::var("NUDGE_TEST_DATABASE_URL").ok() else {
            return;
        };
        let _guard = DB_TEST_LOCK.lock().await;
        pin_mock_provider();
        let seeded = seeded_workspace(&url)
            .await
            .expect("seeded retry workspace");
        let caller = ready_caller(&seeded).await;
        let thread_id = created_thread(&seeded, &caller.auth).await;
        let message_id = Uuid::new_v4();
        let send = send_query(thread_id, message_id, "first");
        answer(&seeded, &caller.auth, send.as_str())
            .await
            .expect("the reply path completes a turn");
        let query = format!(
            "mutation {{ retryChatMessage(threadId: \"{thread_id}\") {{ messageId queued streamId }} }}"
        );

        let error = answer(&seeded, &caller.auth, query.as_str())
            .await
            .expect_err("a completed turn is not retryable");
        assert_eq!(error.code, crate::metadata::api::errors::CONFLICT);
        assert_eq!(
            errors::ai_code(&error),
            Some(errors::NO_FAILED_TURN_TO_RETRY),
            "the completed-turn leg is what refused the retry"
        );
        assert_eq!(error.message, errors::NO_FAILED_TURN_TO_RETRY_MESSAGE);
        assert_eq!(
            error
                .extensions
                .get("userFriendlyMessage")
                .and_then(Value::as_str),
            Some("There is no failed message to retry.")
        );

        drop_workspace(&seeded).await;
    }

    #[tokio::test]
    async fn retry_reports_a_conflict_while_a_stream_still_holds_the_thread() {
        let Some(url) = std::env::var("NUDGE_TEST_DATABASE_URL").ok() else {
            return;
        };
        let _guard = DB_TEST_LOCK.lock().await;
        pin_mock_provider();
        let seeded = seeded_workspace(&url)
            .await
            .expect("seeded busy retry workspace");
        let caller = ready_caller(&seeded).await;
        let thread_id = created_thread(&seeded, &caller.auth).await;
        let turn_id = Uuid::new_v4();
        let held = "held-while-retrying";

        turns::insert_turn(
            &seeded.state.core_pool,
            &seeded.schema_name,
            turn_id,
            Some(thread_id),
            turns::TURN_FAILED,
            Some("openai/gpt-4o-mini"),
            turns::TurnActor::default(),
        )
        .await
        .expect("opens a failed turn");
        assert!(
            stream::try_claim_stream(
                &seeded.state.core_pool,
                &seeded.schema_name,
                thread_id,
                held
            )
            .await
            .expect("claims the thread"),
            "the busy leg needs a live claim"
        );

        let query = format!(
            "mutation {{ retryChatMessage(threadId: \"{thread_id}\") {{ messageId queued streamId }} }}"
        );
        let error = answer(&seeded, &caller.auth, query.as_str())
            .await
            .expect_err("an alive stream blocks the retry ahead of the turn lookup");
        assert_eq!(
            errors::ai_code(&error),
            Some(errors::NO_FAILED_TURN_TO_RETRY)
        );
        assert_eq!(
            thread_row(&seeded, thread_id)
                .await
                .active_stream_id
                .as_deref(),
            Some(held),
            "the refused retry leaves the running claim owned by its worker"
        );
        assert_eq!(
            turn_rows(&seeded, thread_id).await,
            vec![(turns::TURN_FAILED.to_string(), true)],
            "the refused retry leaves the failed turn untouched"
        );

        drop_workspace(&seeded).await;
    }

    #[tokio::test]
    async fn open_direct_message_needs_both_chat_feature_flags() {
        let Some(url) = std::env::var("NUDGE_TEST_DATABASE_URL").ok() else {
            return;
        };
        let _guard = DB_TEST_LOCK.lock().await;
        let seeded = seeded_workspace(&url).await.expect("seeded flag workspace");
        let caller = ready_caller(&seeded).await;
        let peer = available_member(&seeded, "peer").await;
        let before = thread_count(&seeded).await;
        let query = format!("mutation {{ openDirectMessage(workspaceMemberId: \"{peer}\") }}");

        let self_pair = format!(
            "mutation {{ openDirectMessage(workspaceMemberId: \"{}\") }}",
            caller.member_id
        );
        let same_member = answer(&seeded, &caller.auth, self_pair.as_str())
            .await
            .expect_err("a direct message needs two members");
        assert_eq!(
            same_member.code,
            crate::metadata::api::errors::BAD_USER_INPUT
        );
        assert_eq!(
            errors::ai_code(&same_member),
            Some(errors::INVALID_AGENT_INPUT)
        );
        assert_eq!(
            same_member.message,
            errors::DIRECT_MESSAGE_PAIR_DISTINCT_MESSAGE
        );
        assert_eq!(thread_count(&seeded).await, before);

        let without_inbox = answer(&seeded, &caller.auth, query.as_str())
            .await
            .expect_err("a workspace without the chat inbox flag cannot open a direct message");
        assert!(
            errors::is_thread_not_found(&without_inbox),
            "the inbox flag leg launders to THREAD_NOT_FOUND"
        );
        assert_eq!(thread_count(&seeded).await, before);

        enable_chat(&seeded, flags::IS_AI_CHAT_INBOX_ENABLED).await;
        let mid_upgrade = answer(&seeded, &caller.auth, query.as_str())
            .await
            .expect_err("the identity flag is still migrating for this workspace");
        assert_eq!(mid_upgrade.code, crate::metadata::api::errors::CONFLICT);
        assert_eq!(
            errors::ai_code(&mid_upgrade),
            Some(errors::CHAT_UPGRADE_IN_PROGRESS)
        );
        assert_eq!(
            mid_upgrade.message,
            errors::CHAT_UPGRADE_IN_PROGRESS_DIRECT_MESSAGE_MESSAGE
        );
        assert_eq!(thread_count(&seeded).await, before);

        drop_workspace(&seeded).await;
    }

    #[tokio::test]
    async fn open_direct_message_creates_once_and_reuses_the_pair_row() {
        let Some(url) = std::env::var("NUDGE_TEST_DATABASE_URL").ok() else {
            return;
        };
        let _guard = DB_TEST_LOCK.lock().await;
        let seeded = seeded_workspace(&url)
            .await
            .expect("seeded direct message workspace");
        let caller = ready_caller(&seeded).await;
        let peer = available_member(&seeded, "pair").await;
        enable_chat(&seeded, flags::IS_AI_CHAT_INBOX_ENABLED).await;
        enable_chat(
            &seeded,
            flags::IS_AGENT_CHAT_DIRECT_MESSAGE_IDENTITY_ENABLED,
        )
        .await;
        let query = format!("mutation {{ openDirectMessage(workspaceMemberId: \"{peer}\") }}");
        let before = thread_count(&seeded).await;

        let first = answer(&seeded, &caller.auth, query.as_str())
            .await
            .expect("an enabled workspace opens the direct message");
        let thread_id = Uuid::parse_str(first.as_str().unwrap_or_default())
            .expect("openDirectMessage answers the bare thread uuid");
        let row = thread_row(&seeded, thread_id).await;
        assert_eq!(row.conversation_type, turns::CONVERSATION_DIRECT_MESSAGE);
        assert!(
            row.is_private,
            "a direct message thread is private at the row level"
        );
        assert!(
            !row.is_assistant_participant,
            "Ada is not a participant of a member-to-member direct message"
        );
        assert_eq!(row.owner_member_id, Some(caller.member_id));
        assert_eq!(
            pair_of(&seeded, thread_id).await,
            (
                Some(turns::direct_message_pair(caller.member_id, peer).0),
                Some(turns::direct_message_pair(caller.member_id, peer).1)
            ),
            "the pair columns are written in the reference's sorted order"
        );
        assert_eq!(thread_count(&seeded).await, before + 1);

        let second = answer(&seeded, &caller.auth, query.as_str())
            .await
            .expect("a repeat open answers the existing thread");
        assert_eq!(
            second.as_str(),
            Some(thread_id.to_string().as_str()),
            "the pair row is reused instead of opening a second thread"
        );
        assert_eq!(thread_count(&seeded).await, before + 1);

        drop_workspace(&seeded).await;
    }

    #[tokio::test]
    async fn a_read_write_share_on_a_foreign_thread_answers_a_send() {
        let Some(url) = std::env::var("NUDGE_TEST_DATABASE_URL").ok() else {
            return;
        };
        let _guard = DB_TEST_LOCK.lock().await;
        pin_mock_provider();
        let seeded = seeded_workspace(&url)
            .await
            .expect("seeded share workspace");
        let (role_id, application_id) = access::db_tests::fixture_role(&seeded).await;
        let object_id = access::db_tests::thread_object_id(&seeded).await;
        let caller = access::db_tests::seed_caller(&seeded, role_id, application_id).await;
        let auth = access::db_tests::auth(&seeded, &caller);
        access::db_tests::grant_ai_flag(&seeded, role_id, application_id).await;
        access::db_tests::grant_object_operations(
            &seeded,
            role_id,
            application_id,
            object_id,
            false,
            false,
        )
        .await;
        access::db_tests::refresh_permissions(&seeded);
        let owner = access::db_tests::fresh_member(&seeded).await;
        let thread_id = Uuid::new_v4();
        access::db_tests::insert_thread(&seeded, thread_id, Some(owner), true).await;
        access::db_tests::insert_share(
            &seeded,
            thread_id,
            object_id,
            caller.workspace_member_id,
            "READ_WRITE",
            "MANUAL",
        )
        .await;

        let message_id = Uuid::new_v4();
        let query = send_query(thread_id, message_id, "shared thread");
        let value = answer(&seeded, &auth, query.as_str())
            .await
            .expect("a READ_WRITE share answers a send the role leg cannot see");
        assert_eq!(value["messageId"], message_id.to_string());
        let messages = message_rows(&seeded, thread_id).await;
        let sent = messages
            .iter()
            .find(|message| message.role == turns::ROLE_USER)
            .expect("the shared-thread send persisted its member message");
        assert_eq!(
            sent.sender_member_id,
            Some(caller.workspace_member_id),
            "the shared thread keeps the caller as the author of the sent message"
        );
        assert_eq!(sent.status, turns::MESSAGE_SENT);
        let row = thread_row(&seeded, thread_id).await;
        assert_eq!(
            row.owner_member_id,
            Some(owner),
            "writing through a share never re-homes the thread owner"
        );

        sqlx::query(sqlx::AssertSqlSafe(format!(
            "UPDATE \"{}\".\"{}\" SET \"accessLevel\" = 'READ'",
            seeded.schema_name,
            turns::RECORD_SHARE_TABLE
        )))
        .execute(&seeded.state.core_pool)
        .await
        .expect("downgrades the share to read only");
        let second_message = Uuid::new_v4();
        let denied = answer(
            &seeded,
            &auth,
            send_query(thread_id, second_message, "after downgrade").as_str(),
        )
        .await
        .expect_err("a READ share does not answer an update");
        assert!(
            errors::is_thread_not_found(&denied),
            "the share leg downgrade launders to THREAD_NOT_FOUND as the reference does"
        );
        assert_eq!(
            message_rows(&seeded, thread_id).await.len(),
            messages.len(),
            "the refused write leaves no message row behind"
        );

        drop_workspace(&seeded).await;
    }
}
