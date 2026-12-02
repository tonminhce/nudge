use std::time::{Duration, Instant};

use futures_util::StreamExt;
use serde_json::{json, Value};
use uuid::Uuid;

use crate::auth::middleware::AuthContext;
use crate::metadata::api::errors::GraphQlError;
use crate::metadata::api::service::OperationContext;
use crate::state::AppState;

use super::{access, agent_run, chat, errors, step_loop, stream, turns};

pub const KEEPALIVE_INTERVAL_MS: u64 = 2_000;
pub const REAP_CHECK_INTERVAL_MS: u64 = 10_000;
pub const RUN_ALONE_MESSAGE: &str = "Pass runId alone, without a thread";
pub const NAMED_CONVERSATION_MESSAGE: &str = "Pass either threadId, or agentUniversalIdentifier and threadKey with an application access token";
pub const CHANNEL_CLOSED_MESSAGE: &str = "the agent-chat subscription channel closed";
pub const EVENT_KEEPALIVE: &str = "keepalive";
pub const EVENT_STREAM_CHUNK: &str = "stream-chunk";
pub const EVENT_KEYS: [&str; 2] = ["event", "threadId"];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChannelKind {
    Thread,
    Run,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Channel {
    pub kind: ChannelKind,
    pub channel_id: Uuid,
}

impl Channel {
    pub fn thread_id(&self) -> Option<Uuid> {
        (self.kind == ChannelKind::Thread).then_some(self.channel_id)
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Source {
    pub thread_id: Option<Uuid>,
    pub agent_universal_identifier: Option<Uuid>,
    pub thread_key: Option<String>,
    pub run_id: Option<Uuid>,
}

impl Source {
    pub fn is_named(&self) -> bool {
        self.agent_universal_identifier.is_some() || self.thread_key.is_some()
    }

    pub fn holds_conversation(&self) -> bool {
        self.thread_id.is_some() || self.is_named()
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ConversationTarget {
    ById {
        thread_id: Uuid,
    },
    ByKey {
        application_id: Uuid,
        agent_universal_identifier: Uuid,
        thread_key: String,
    },
}

pub fn classify_conversation(
    source: &Source,
    application_id: Option<Uuid>,
) -> Result<ConversationTarget, GraphQlError> {
    if let (Some(thread_id), false) = (source.thread_id, source.is_named()) {
        return Ok(ConversationTarget::ById { thread_id });
    }

    let well_formed_key = source
        .thread_key
        .as_deref()
        .filter(|key| !key.trim().is_empty());

    match (
        source.thread_id,
        application_id,
        source.agent_universal_identifier,
        well_formed_key,
    ) {
        (None, Some(application_id), Some(agent_universal_identifier), Some(thread_key)) => {
            Ok(ConversationTarget::ByKey {
                application_id,
                agent_universal_identifier,
                thread_key: thread_key.to_string(),
            })
        }
        _ => Err(errors::invalid_agent_input(NAMED_CONVERSATION_MESSAGE)),
    }
}

pub fn resolve_run_channel(
    application_id: Option<Uuid>,
    member_id: Option<Uuid>,
    source: &Source,
) -> Result<Channel, GraphQlError> {
    let Some(run_id) = source.run_id else {
        return Err(errors::invalid_agent_input(RUN_ALONE_MESSAGE));
    };

    if source.holds_conversation() {
        return Err(errors::invalid_agent_input(RUN_ALONE_MESSAGE));
    }

    let owner = agent_run::resolve_stream_owner(application_id, member_id)?;

    Ok(Channel {
        kind: ChannelKind::Run,
        channel_id: agent_run::run_channel_id(owner, run_id),
    })
}

pub async fn resolve_readable_channel<'a>(
    reader: &Reader<'a>,
    source: &Source,
) -> Result<Channel, GraphQlError> {
    if source.run_id.is_some() {
        return resolve_run_channel(reader.application_id, reader.member_id, source);
    }

    Ok(Channel {
        kind: ChannelKind::Thread,
        channel_id: resolve_readable_thread_id(reader, source).await?,
    })
}

async fn resolve_readable_thread_id(
    reader: &Reader<'_>,
    source: &Source,
) -> Result<Uuid, GraphQlError> {
    match classify_conversation(source, reader.application_id)? {
        ConversationTarget::ById { thread_id } => {
            if reader.member_id.is_none() {
                return Err(errors::thread_not_found());
            }
            access::assert_thread_readable(reader.state, reader.auth, thread_id).await?;

            Ok(thread_id)
        }
        ConversationTarget::ByKey {
            application_id,
            agent_universal_identifier,
            thread_key,
        } => {
            let agent = agent_run::load_agent(
                reader.pool(),
                reader.workspace_id,
                agent_universal_identifier,
            )
            .await?
            .ok_or_else(|| errors::agent_not_found(&agent_universal_identifier.to_string()))?;
            let custom_application_id =
                agent_run::workspace_custom_application_id(reader.pool(), reader.workspace_id)
                    .await?;

            if !agent_run::caller_reaches_application(
                Some(application_id),
                agent.application_id,
                custom_application_id,
            ) {
                return Err(errors::run_agent_not_allowed(format!(
                    "Agent {agent_universal_identifier} belongs to another application"
                )));
            }

            Ok(agent_run::run_thread_id(
                application_id,
                agent.id,
                &thread_key,
            ))
        }
    }
}

pub fn turn_opened_by_other_member(
    turn_member_id: Option<Uuid>,
    turn_application_id: Option<Uuid>,
    reader_member_id: Option<Uuid>,
    reader_application_id: Option<Uuid>,
) -> bool {
    let Some(turn_member_id) = turn_member_id else {
        return false;
    };
    let is_opened_by_reading_application = reader_member_id.is_none()
        && reader_application_id.is_some()
        && turn_application_id == reader_application_id;

    !is_opened_by_reading_application && Some(turn_member_id) != reader_member_id
}

pub fn must_re_read_hidden_cache(hidden: Option<bool>, chunk_type: &str) -> bool {
    hidden.is_none() || chunk_type == step_loop::CHUNK_START
}

pub async fn is_latest_turn_opened_by_other_member(
    reader: &Reader<'_>,
    thread_id: Uuid,
) -> Result<bool, GraphQlError> {
    let Some((turn_member_id, turn_application_id)) =
        turns::latest_turn_opened_by(reader.pool(), &reader.schema, thread_id).await?
    else {
        return Ok(false);
    };

    Ok(turn_opened_by_other_member(
        turn_member_id,
        turn_application_id,
        reader.member_id,
        reader.application_id,
    ))
}

pub fn masked_event(event: &Value) -> Value {
    let chunk = event.get("chunk").cloned().unwrap_or(Value::Null);
    let mut visible = event.clone();
    visible["chunk"] = step_loop::mask_stream_chunk_of_turn_acted_by_others(&chunk);

    visible
}

pub async fn filter_visible_event(
    reader: &Reader<'_>,
    thread_id: Uuid,
    event: &Value,
    hidden: &mut Option<bool>,
) -> Result<Value, GraphQlError> {
    if event.get("type").and_then(Value::as_str) != Some(EVENT_STREAM_CHUNK) {
        return Ok(event.clone());
    }

    let chunk_type = event
        .get("chunk")
        .and_then(|chunk| chunk.get("type"))
        .and_then(Value::as_str)
        .unwrap_or_default();

    if must_re_read_hidden_cache(*hidden, chunk_type) {
        *hidden = Some(is_latest_turn_opened_by_other_member(reader, thread_id).await?);
    }

    if !matches!(hidden, Some(true)) {
        return Ok(event.clone());
    }

    Ok(masked_event(event))
}

pub fn keepalive_event() -> Value {
    json!({ "type": EVENT_KEEPALIVE })
}

pub fn event_frame(thread_id: Option<Uuid>, event: &Value) -> Value {
    json!({
        "threadId": thread_id.map(|thread_id| thread_id.to_string()),
        "event": event,
    })
}

pub fn payload_event(payload: &Value) -> Option<&Value> {
    payload
        .get("onAgentChatEvent")
        .and_then(|envelope| envelope.get("event"))
}

pub struct Reader<'a> {
    pub state: &'a AppState,
    pub schema: String,
    pub workspace_id: Uuid,
    pub member_id: Option<Uuid>,
    pub application_id: Option<Uuid>,
    pub auth: &'a AuthContext,
}

impl<'a> Reader<'a> {
    pub fn pool(&self) -> &'a sqlx::PgPool {
        &self.state.core_pool
    }
}

fn reader<'a>(ctx: &'a OperationContext<'a>) -> Result<Reader<'a>, GraphQlError> {
    let auth = ctx.auth.ok_or_else(errors::permission_flag_denied)?;

    Ok(Reader {
        state: ctx.state,
        schema: nudge_core::ids::workspace_schema_name(&ctx.workspace_id),
        workspace_id: ctx.workspace_id,
        member_id: auth.workspace_member_id,
        application_id: auth
            .application
            .as_ref()
            .map(|application| application.application_id),
        auth,
    })
}

fn root_argument<'a>(ctx: &'a OperationContext<'_>, name: &str) -> Option<&'a Value> {
    ctx.selection
        .arguments
        .iter()
        .find(|(argument, _)| argument == name)
        .map(|(_, value)| value)
}

fn optional_uuid(ctx: &OperationContext<'_>, name: &str) -> Result<Option<Uuid>, GraphQlError> {
    let Some(value) = root_argument(ctx, name).filter(|value| !value.is_null()) else {
        return Ok(None);
    };
    let raw = value
        .as_str()
        .ok_or_else(|| GraphQlError::validation(format!("{name} must be a UUID string")))?;

    Uuid::parse_str(raw)
        .map(Some)
        .map_err(|_| GraphQlError::validation(format!("{name} must be a valid UUID")))
}

fn optional_text(ctx: &OperationContext<'_>, name: &str) -> Result<Option<String>, GraphQlError> {
    let Some(value) = root_argument(ctx, name).filter(|value| !value.is_null()) else {
        return Ok(None);
    };

    value
        .as_str()
        .map(|value| Some(value.to_string()))
        .ok_or_else(|| GraphQlError::validation(format!("{name} must be a string")))
}

pub fn parse_source(ctx: &OperationContext<'_>) -> Result<Source, GraphQlError> {
    Ok(Source {
        thread_id: optional_uuid(ctx, "threadId")?,
        agent_universal_identifier: optional_uuid(ctx, "agentUniversalIdentifier")?,
        thread_key: optional_text(ctx, "threadKey")?,
        run_id: optional_uuid(ctx, "runId")?,
    })
}

pub struct ChatEventStream<'a> {
    reader: Reader<'a>,
    source: Source,
    channel: Channel,
    messages: redis::aio::PubSubStream,
    hidden: Option<bool>,
    last_reap_check: Option<Instant>,
}

impl ChatEventStream<'_> {
    pub fn channel(&self) -> Channel {
        self.channel
    }

    pub fn thread_id(&self) -> Option<Uuid> {
        self.channel.thread_id()
    }

    pub fn initial_frame(&self) -> Value {
        event_frame(self.thread_id(), &keepalive_event())
    }

    pub fn reap_check_is_due(&mut self) -> bool {
        let now = Instant::now();
        let is_due = match self.last_reap_check {
            None => true,
            Some(last) => now.duration_since(last) >= Duration::from_millis(REAP_CHECK_INTERVAL_MS),
        };

        if is_due {
            self.last_reap_check = Some(now);
        }

        is_due
    }

    pub async fn next_frame(&mut self) -> Result<Value, GraphQlError> {
        self.next_frame_within(Duration::from_millis(KEEPALIVE_INTERVAL_MS))
            .await
    }

    pub async fn next_frame_within(&mut self, wait: Duration) -> Result<Value, GraphQlError> {
        loop {
            match tokio::time::timeout(wait, self.messages.next()).await {
                Ok(None) => return Err(GraphQlError::internal(CHANNEL_CLOSED_MESSAGE)),
                Ok(Some(message)) => {
                    let text = message
                        .get_payload::<String>()
                        .map_err(|error| GraphQlError::internal(error.to_string()))?;
                    let payload: Value = serde_json::from_str(&text)
                        .map_err(|error| GraphQlError::internal(error.to_string()))?;
                    let Some(event) = payload_event(&payload).cloned() else {
                        continue;
                    };
                    let Some(thread_id) = self.thread_id() else {
                        return Ok(event_frame(None, &event));
                    };
                    let visible =
                        filter_visible_event(&self.reader, thread_id, &event, &mut self.hidden)
                            .await?;

                    return Ok(event_frame(Some(thread_id), &visible));
                }
                Err(_) => self.heartbeat().await?,
            }
        }
    }

    pub async fn heartbeat(&mut self) -> Result<(), GraphQlError> {
        resolve_readable_channel(&self.reader, &self.source).await?;

        if let Some(thread_id) = self.thread_id() {
            if self.reap_check_is_due() {
                self.reap_watched_stream_if_dead(thread_id).await?;
            }
        }

        stream::publish_event(
            &self.reader.state.redis,
            self.reader.workspace_id,
            self.channel.channel_id,
            &keepalive_event(),
        )
        .await
    }

    async fn reap_watched_stream_if_dead(&self, thread_id: Uuid) -> Result<(), GraphQlError> {
        let Some(head) =
            turns::read_thread_head(self.reader.pool(), &self.reader.schema, thread_id).await?
        else {
            return Ok(());
        };
        let _ = chat::reap_dead_stream(
            self.reader.pool(),
            &self.reader.schema,
            &self.reader.state.redis,
            self.reader.workspace_id,
            thread_id,
            head.active_stream_id.as_deref(),
        )
        .await;

        Ok(())
    }
}

pub async fn open_chat_event_stream<'a>(
    reader: Reader<'a>,
    source: Source,
    channel: Channel,
) -> Result<ChatEventStream<'a>, GraphQlError> {
    let mut pubsub = reader
        .state
        .redis
        .get_async_pubsub()
        .await
        .map_err(|error| GraphQlError::internal(error.to_string()))?;
    pubsub
        .subscribe(stream::agent_chat_channel(
            reader.workspace_id,
            channel.channel_id,
        ))
        .await
        .map_err(|error| GraphQlError::internal(error.to_string()))?;
    let (_sink, messages) = pubsub.split();

    Ok(ChatEventStream {
        reader,
        source,
        channel,
        messages,
        hidden: None,
        last_reap_check: None,
    })
}

pub async fn on_agent_chat_event(ctx: &OperationContext<'_>) -> Result<Value, GraphQlError> {
    let reader = reader(ctx)?;
    let source = parse_source(ctx)?;
    access::assert_caller_has_ai_flag(reader.state, reader.auth).await?;
    let channel = resolve_readable_channel(&reader, &source).await?;
    let subscription = open_chat_event_stream(reader, source, channel).await?;

    Ok(subscription.initial_frame())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn uuid() -> Uuid {
        Uuid::new_v4()
    }

    fn stream_chunk_event(chunk: Value) -> Value {
        json!({ "type": EVENT_STREAM_CHUNK, "chunk": chunk })
    }

    #[test]
    fn a_run_channel_carries_no_thread_to_filter_or_reap() {
        let channel_id = uuid();

        assert_eq!(
            Channel {
                kind: ChannelKind::Thread,
                channel_id,
            }
            .thread_id(),
            Some(channel_id)
        );
        assert_eq!(
            Channel {
                kind: ChannelKind::Run,
                channel_id,
            }
            .thread_id(),
            None
        );
    }

    #[test]
    fn a_run_refuses_any_thread_in_the_same_call() {
        let alone = Source {
            run_id: Some(uuid()),
            ..Source::default()
        };

        assert!(
            resolve_run_channel(Some(uuid()), Some(uuid()), &alone).is_ok(),
            "runId alone is the shape an application follows its ai.generate run with"
        );
        assert!(!alone.holds_conversation());

        for name in ["threadId", "threadKey"] {
            let mut mixed = alone.clone();
            match name {
                "threadId" => mixed.thread_id = Some(uuid()),
                _ => mixed.thread_key = Some("slack-thread".to_string()),
            }
            let error = resolve_run_channel(Some(uuid()), Some(uuid()), &mixed)
                .err()
                .unwrap_or_else(|| panic!("{name} alongside runId must be refused"));

            assert_eq!(error.message, RUN_ALONE_MESSAGE, "{name}");
            assert_eq!(
                error.code,
                crate::metadata::api::errors::BAD_USER_INPUT,
                "{name}"
            );
            assert_eq!(
                error.extensions.get("subCode").and_then(Value::as_str),
                Some(errors::INVALID_AGENT_INPUT),
                "{name}"
            );
        }
    }

    #[test]
    fn a_run_channel_id_matches_the_run_agent_owner_namespace() {
        let run_id = uuid();
        let application = uuid();
        let member = uuid();

        let as_application = resolve_run_channel(
            Some(application),
            Some(member),
            &Source {
                run_id: Some(run_id),
                ..Source::default()
            },
        )
        .expect("application run channel");
        let as_member = resolve_run_channel(
            None,
            Some(member),
            &Source {
                run_id: Some(run_id),
                ..Source::default()
            },
        )
        .expect("member run channel");

        assert_eq!(as_application.kind, ChannelKind::Run);
        assert_eq!(as_member.kind, ChannelKind::Run);
        assert_eq!(
            as_application.channel_id,
            agent_run::run_channel_id(
                agent_run::RunStreamOwner::Application {
                    application_id: application,
                    workspace_member_id: Some(member),
                },
                run_id
            )
        );
        assert_ne!(
            as_application.channel_id, as_member.channel_id,
            "an application token and a member session never share a run channel"
        );

        let keyless = resolve_run_channel(
            None,
            None,
            &Source {
                run_id: Some(run_id),
                ..Source::default()
            },
        )
        .err()
        .expect("a run channel needs an owner");

        assert_eq!(
            keyless.message,
            "runId needs a workspace member session or an application access token"
        );
    }

    #[test]
    fn a_member_names_a_thread_by_id_and_an_application_by_its_key() {
        let application = uuid();
        let agent = uuid();
        let thread_id = uuid();
        let by_id = Source {
            thread_id: Some(thread_id),
            ..Source::default()
        };

        assert_eq!(
            classify_conversation(&by_id, Some(application)).ok(),
            Some(ConversationTarget::ById { thread_id })
        );

        let by_key = Source {
            agent_universal_identifier: Some(agent),
            thread_key: Some("  thread-1 ".to_string()),
            ..Source::default()
        };

        assert_eq!(
            classify_conversation(&by_key, Some(application)).ok(),
            Some(ConversationTarget::ByKey {
                application_id: application,
                agent_universal_identifier: agent,
                thread_key: "  thread-1 ".to_string(),
            }),
            "the reference trims the key only to test it, so runThreadIds keep it raw"
        );

        for (name, source, application_id) in [
            (
                "both forms at once",
                Source {
                    thread_id: Some(thread_id),
                    thread_key: Some("thread-1".to_string()),
                    ..Source::default()
                },
                Some(application),
            ),
            (
                "no application token",
                Source {
                    agent_universal_identifier: Some(agent),
                    thread_key: Some("thread-1".to_string()),
                    ..Source::default()
                },
                None,
            ),
            (
                "a blank key",
                Source {
                    agent_universal_identifier: Some(agent),
                    thread_key: Some("   ".to_string()),
                    ..Source::default()
                },
                Some(application),
            ),
            ("nothing at all", Source::default(), Some(application)),
            (
                "a key without the agent",
                Source {
                    thread_key: Some("thread-1".to_string()),
                    ..Source::default()
                },
                Some(application),
            ),
        ] {
            let error = classify_conversation(&source, application_id)
                .err()
                .unwrap_or_else(|| panic!("{name} must be refused"));

            assert_eq!(error.message, NAMED_CONVERSATION_MESSAGE, "{name}");
            assert_eq!(
                error.code,
                crate::metadata::api::errors::BAD_USER_INPUT,
                "{name}"
            );
            assert_eq!(
                error.extensions.get("subCode").and_then(Value::as_str),
                Some(errors::INVALID_AGENT_INPUT),
                "{name}"
            );
        }
    }

    #[test]
    fn an_application_reads_the_turns_it_ran_as_a_member() {
        let member = uuid();
        let other = uuid();
        let application = uuid();

        assert!(
            !turn_opened_by_other_member(None, None, Some(member), Some(application)),
            "a turn with no workspaceMemberId is never hidden"
        );
        assert!(
            !turn_opened_by_other_member(Some(member), Some(application), None, Some(application)),
            "an application sees the turns it opened itself while acting as a member"
        );
        assert!(
            turn_opened_by_other_member(Some(member), None, None, Some(application)),
            "another application's member turn stays hidden"
        );
        assert!(
            !turn_opened_by_other_member(Some(member), None, Some(member), None),
            "the opening member sees its own turn"
        );
        assert!(
            turn_opened_by_other_member(Some(other), None, Some(member), None),
            "a member cannot read another member's turn content"
        );
    }

    #[test]
    fn the_live_filter_rereads_only_when_a_turn_opens() {
        assert!(must_re_read_hidden_cache(None, step_loop::CHUNK_TEXT_DELTA));
        assert!(!must_re_read_hidden_cache(
            Some(false),
            step_loop::CHUNK_TEXT_DELTA
        ));
        assert!(
            must_re_read_hidden_cache(Some(false), step_loop::CHUNK_START),
            "each reply opens with a start chunk, so the turn being streamed is re-read by then"
        );
    }

    #[test]
    fn a_hidden_turn_keeps_the_text_and_empties_every_other_chunk() {
        let shown = [
            json!({ "type": step_loop::CHUNK_START, "messageId": "message-id" }),
            json!({ "type": "text-start", "id": "text-1" }),
            json!({ "type": step_loop::CHUNK_TEXT_DELTA, "id": "text-1", "delta": "Acme renews in May" }),
            json!({ "type": "text-end", "id": "text-1" }),
            json!({ "type": step_loop::CHUNK_FINISH }),
        ];
        let masked = shown
            .iter()
            .map(|chunk| masked_event(&stream_chunk_event(chunk.clone())))
            .collect::<Vec<Value>>();

        for (index, case) in shown.iter().enumerate() {
            assert_eq!(
                masked[index]["chunk"],
                *case,
                "maskStreamChunkOfTurnActedByOthers.util.ts keeps the reply of a turn acted by others"
            );
        }
        assert_eq!(
            masked[2]["chunk"]["delta"],
            json!("Acme renews in May"),
            "a text-delta streams because toStreamedPartType maps it to the shown text part"
        );
        assert_eq!(
            masked[0]["type"], EVENT_STREAM_CHUNK,
            "the event keeps its own type: only the chunk is masked"
        );

        for chunk in [
            json!({ "type": "start-step" }),
            json!({ "type": step_loop::CHUNK_REASONING_DELTA, "id": "reasoning-1", "delta": "Their notes" }),
            json!({ "type": "tool-input-available", "toolCallId": "call-1", "toolName": "find_people", "input": { "email": "ceo@acme.com" } }),
            json!({ "type": "tool-output-available", "toolCallId": "call-1", "output": [] }),
            json!({ "type": "source-url", "sourceId": "source-1", "url": "https://acme.com" }),
            json!({ "type": "data-record", "data": { "id": "record-id" } }),
        ] {
            let hidden = masked_event(&stream_chunk_event(chunk.clone()));

            assert_eq!(
                hidden["chunk"],
                json!({ "type": step_loop::CHUNK_MESSAGE_METADATA, "messageMetadata": {} }),
                "{} is replaced rather than dropped, so seq stays gapless for replay",
                chunk["type"]
            );
        }
    }

    #[test]
    fn a_hidden_turn_keeps_public_author_identity_and_drops_usage() {
        let kept = masked_event(&stream_chunk_event(json!({
            "type": step_loop::CHUNK_START,
            "messageId": "message-id",
            "messageMetadata": {
                "agentId": Value::Null,
                "isBuiltInAssistant": true,
                "turnId": "turn-id",
                "startedAt": "2026-11-06T10:00:00.000Z",
                "usage": { "inputCredits": 12 },
                "model": { "contextWindowTokens": 120000 },
            },
        })));

        assert_eq!(
            kept["chunk"],
            json!({
                "type": step_loop::CHUNK_START,
                "messageId": "message-id",
                "messageMetadata": {
                    "agentId": Value::Null,
                    "isBuiltInAssistant": true,
                    "turnId": "turn-id",
                },
            }),
            "PUBLIC_MESSAGE_METADATA_FIELDS is the whole allow-list"
        );

        let dropped = masked_event(&stream_chunk_event(json!({
            "type": step_loop::CHUNK_FINISH,
            "finishReason": "stop",
            "messageMetadata": { "usage": { "inputTokens": 120, "inputCredits": 12 } },
        })));

        assert_eq!(
            dropped["chunk"],
            json!({ "type": step_loop::CHUNK_FINISH, "finishReason": "stop" }),
            "the turn's usage and credits ride on its metadata, which history keeps from other members too"
        );
    }

    #[test]
    fn a_frame_keeps_the_dto_field_set_and_nulls_the_run_thread() {
        let thread_id = uuid();
        let frame = event_frame(Some(thread_id), &keepalive_event());
        let mut keys: Vec<String> = frame
            .as_object()
            .map(|object| object.keys().cloned().collect())
            .unwrap_or_default();
        keys.sort();

        assert_eq!(
            keys,
            EVENT_KEYS
                .iter()
                .map(|key| (*key).to_string())
                .collect::<Vec<String>>()
        );
        assert_eq!(frame["threadId"], json!(thread_id.to_string()));
        assert_eq!(frame["event"], json!({ "type": EVENT_KEEPALIVE }));
        assert_eq!(
            event_frame(None, &keepalive_event())["threadId"],
            Value::Null,
            "a run channel answers no threadId because the DTO field is nullable"
        );
    }

    #[test]
    fn the_unwrapped_event_is_the_envelope_the_publisher_writes() {
        let thread_id = uuid();
        let event = stream_chunk_event(json!({ "type": step_loop::CHUNK_START }));
        let payload = stream::event_payload(thread_id, &event);

        assert_eq!(payload_event(&payload), Some(&event));
        assert_eq!(payload_event(&json!({ "other": 1 })), None);
    }
}

#[cfg(test)]
mod live_tests {
    use std::time::Duration;

    use serde_json::{json, Value};
    use sqlx::Row;
    use uuid::Uuid;

    use super::{
        classify_conversation, event_frame, keepalive_event, open_chat_event_stream,
        resolve_readable_channel, Channel, ChannelKind, ConversationTarget, Reader, Source,
    };
    use crate::ai::access::db_tests::{
        auth, fixture_role, fresh_member, grant_ai_flag, grant_object_operations, insert_share,
        insert_thread, refresh_permissions, seed_caller, thread_object_id,
    };
    use crate::ai::{access, agent_run, errors, step_loop, stream, turns};
    use crate::auth::middleware::{ApplicationIdentity, AuthContext};
    use crate::query::runner::test_support::SeededWorkspace;
    use crate::query::runner::test_support::{drop_workspace, seeded_workspace, DB_TEST_LOCK};
    use crate::state::AppState;

    fn reader<'a>(
        state: &'a AppState,
        schema: String,
        workspace_id: Uuid,
        auth: &'a AuthContext,
    ) -> Reader<'a> {
        Reader {
            state,
            schema,
            workspace_id,
            member_id: auth.workspace_member_id,
            application_id: auth
                .application
                .as_ref()
                .map(|application| application.application_id),
            auth,
        }
    }

    fn seeded_reader<'a>(seeded: &'a SeededWorkspace, auth: &'a AuthContext) -> Reader<'a> {
        reader(
            &seeded.state,
            seeded.schema_name.clone(),
            seeded.workspace_id,
            auth,
        )
    }

    fn as_application(auth: &mut AuthContext, application_id: Uuid, keep_member: bool) {
        if !keep_member {
            auth.workspace_member_id = None;
        }
        auth.application = Some(ApplicationIdentity {
            application_id,
            application_authorization_id: None,
            universal_identifier: Some("lane-application".to_string()),
            name: Some("Lane Application".to_string()),
        });
    }

    async fn insert_agent(seeded: &SeededWorkspace, application_id: Uuid) -> (Uuid, Uuid) {
        let agent_id = Uuid::new_v4();
        let universal_identifier = Uuid::new_v4();
        sqlx::query(
            "INSERT INTO core.agent (id, name, label, prompt, \"workspaceId\", \"applicationId\", \
             \"universalIdentifier\", \"isActive\") \
             VALUES ($1, $5, 'Lane Agent', '', $2, $3, $4, true)",
        )
        .bind(agent_id)
        .bind(seeded.workspace_id)
        .bind(application_id)
        .bind(universal_identifier)
        .bind(format!("lane-agent-{}", universal_identifier.simple()))
        .execute(&seeded.state.core_pool)
        .await
        .expect("inserting a lane agent");

        (agent_id, universal_identifier)
    }

    async fn insert_lane_application(seeded: &SeededWorkspace) -> Uuid {
        let application_id = Uuid::new_v4();
        sqlx::query(
            "INSERT INTO core.\"application\" \
             (id, \"universalIdentifier\", name, \"sourceType\", state, \"sourcePath\", \"workspaceId\") \
             VALUES ($1, $2, $3, 'LOCAL', 'INSTALLED', '', $4)",
        )
        .bind(application_id)
        .bind(Uuid::new_v4())
        .bind(format!("lane-application-{}", application_id.simple()))
        .bind(seeded.workspace_id)
        .execute(&seeded.state.core_pool)
        .await
        .expect("inserting a lane application");
        application_id
    }

    async fn share_thread(seeded: &SeededWorkspace, thread_id: Uuid, member_id: Uuid) {
        let object_id = thread_object_id(seeded).await;
        insert_share(seeded, thread_id, object_id, member_id, "READ", "MANUAL").await;
        refresh_permissions(seeded);
    }

    async fn claim_thread(seeded: &SeededWorkspace, thread_id: Uuid, stream_id: &str) {
        sqlx::query(sqlx::AssertSqlSafe(format!(
            "UPDATE \"{}\".\"agentChatThread\" SET \"activeStreamId\" = $2 WHERE id = $1",
            seeded.schema_name
        )))
        .bind(thread_id)
        .bind(stream_id)
        .execute(&seeded.state.core_pool)
        .await
        .expect("claiming the thread for a stream");
    }

    async fn active_stream_id(seeded: &SeededWorkspace, thread_id: Uuid) -> Option<String> {
        sqlx::query_scalar(sqlx::AssertSqlSafe(format!(
            "SELECT \"activeStreamId\" FROM \"{}\".\"agentChatThread\" WHERE id = $1",
            seeded.schema_name
        )))
        .bind(thread_id)
        .fetch_one(&seeded.state.core_pool)
        .await
        .expect("reading the thread's active stream")
    }

    async fn open_turn(seeded: &SeededWorkspace, turn_id: Uuid, thread_id: Uuid, member_id: Uuid) {
        turns::insert_turn(
            &seeded.state.core_pool,
            &seeded.schema_name,
            turn_id,
            Some(thread_id),
            turns::TURN_RUNNING,
            None,
            turns::TurnActor::member(member_id),
        )
        .await
        .expect("opening a running turn");
    }

    async fn delete_turn(seeded: &SeededWorkspace, turn_id: Uuid) {
        sqlx::query(sqlx::AssertSqlSafe(format!(
            "DELETE FROM \"{}\".\"agentTurn\" WHERE id = $1",
            seeded.schema_name
        )))
        .bind(turn_id)
        .execute(&seeded.state.core_pool)
        .await
        .expect("deleting a turn row");
    }

    async fn turn_row(seeded: &SeededWorkspace, turn_id: Uuid) -> (String, Value) {
        let row = sqlx::query(sqlx::AssertSqlSafe(format!(
            "SELECT status, \"error\" FROM \"{}\".\"agentTurn\" WHERE id = $1",
            seeded.schema_name
        )))
        .bind(turn_id)
        .fetch_one(&seeded.state.core_pool)
        .await
        .expect("reading the turn row");

        (
            row.try_get::<String, _>("status").expect("turn status"),
            row.try_get::<Option<Value>, _>("error")
                .expect("turn error")
                .unwrap_or(Value::Null),
        )
    }

    #[tokio::test]
    async fn a_thread_channel_is_the_thread_and_only_a_shared_member_reaches_it() {
        let Some(url) = std::env::var("NUDGE_TEST_DATABASE_URL").ok() else {
            return;
        };
        let _guard = DB_TEST_LOCK.lock().await;
        let seeded = seeded_workspace(&url)
            .await
            .expect("seeded subscription workspace");
        let (role_id, application_id) = fixture_role(&seeded).await;
        let object_id = thread_object_id(&seeded).await;
        let owner = seed_caller(&seeded, role_id, application_id).await;
        let viewer = seed_caller(&seeded, role_id, application_id).await;
        grant_ai_flag(&seeded, role_id, application_id).await;
        grant_object_operations(&seeded, role_id, application_id, object_id, true, true).await;
        refresh_permissions(&seeded);
        let thread_id = Uuid::new_v4();
        let shared_thread = Uuid::new_v4();
        insert_thread(&seeded, thread_id, Some(owner.workspace_member_id), false).await;
        insert_thread(
            &seeded,
            shared_thread,
            Some(owner.workspace_member_id),
            true,
        )
        .await;
        let source = Source {
            thread_id: Some(thread_id),
            ..Source::default()
        };
        let owner_auth = auth(&seeded, &owner);
        let channel = resolve_readable_channel(&seeded_reader(&seeded, &owner_auth), &source)
            .await
            .expect("the owner reads its own thread");

        assert_eq!(
            channel,
            Channel {
                kind: ChannelKind::Thread,
                channel_id: thread_id,
            },
            "a thread channel is named by the thread id itself, not a derived uuid"
        );

        let private = Source {
            thread_id: Some(shared_thread),
            ..Source::default()
        };
        let viewer_auth = auth(&seeded, &viewer);
        let refused = resolve_readable_channel(&seeded_reader(&seeded, &viewer_auth), &private)
            .await
            .expect_err("a private thread stays from a member without a share row");

        assert_eq!(refused.code, crate::metadata::api::errors::NOT_FOUND);
        assert_eq!(
            errors::ai_code(&refused),
            Some(errors::THREAD_NOT_FOUND),
            "assertOperationAllowedForCallerOrThrow refuses through the record-permission share leg, laundered to the thread-not-found contract"
        );
        assert_eq!(refused.message, errors::THREAD_NOT_FOUND_MESSAGE);
        assert_eq!(
            errors::extension_keys(&refused).join(","),
            "code,subCode,userFriendlyMessage"
        );

        share_thread(&seeded, shared_thread, viewer.workspace_member_id).await;
        let shared = resolve_readable_channel(&seeded_reader(&seeded, &viewer_auth), &private)
            .await
            .expect("a read share opens the private thread");

        assert_eq!(shared.kind, ChannelKind::Thread);
        assert_eq!(shared.channel_id, shared_thread);
        drop_workspace(&seeded).await;
    }

    #[tokio::test]
    async fn an_application_token_never_reads_a_thread_by_id() {
        let Some(url) = std::env::var("NUDGE_TEST_DATABASE_URL").ok() else {
            return;
        };
        let _guard = DB_TEST_LOCK.lock().await;
        let seeded = seeded_workspace(&url)
            .await
            .expect("seeded subscription workspace");
        let (role_id, application_id) = fixture_role(&seeded).await;
        let caller = seed_caller(&seeded, role_id, application_id).await;
        grant_ai_flag(&seeded, role_id, application_id).await;
        refresh_permissions(&seeded);
        let mut app_auth = auth(&seeded, &caller);
        as_application(&mut app_auth, application_id, false);
        let thread_id = Uuid::new_v4();
        let refused = resolve_readable_channel(
            &seeded_reader(&seeded, &app_auth),
            &Source {
                thread_id: Some(thread_id),
                ..Source::default()
            },
        )
        .await
        .expect_err("an application caller has no workspace member identity");

        assert_eq!(refused.message, errors::THREAD_NOT_FOUND_MESSAGE);
        assert_eq!(
            errors::ai_code(&refused),
            Some(errors::THREAD_NOT_FOUND),
            "throwAgentChatThreadNotFound fires on the missing member before any grant or row lookup"
        );
        let rows: i64 = sqlx::query_scalar(sqlx::AssertSqlSafe(format!(
            "SELECT count(*) FROM \"{}\".\"agentChatThread\" WHERE id = $1",
            seeded.schema_name
        )))
        .bind(thread_id)
        .fetch_one(&seeded.state.core_pool)
        .await
        .expect("counting thread rows");

        assert_eq!(
            rows, 0,
            "the refusal happens with no thread row at all, so it cannot leak whether an id exists"
        );
        drop_workspace(&seeded).await;
    }

    #[tokio::test]
    async fn a_named_conversation_resolves_to_the_run_thread_of_the_calling_application() {
        let Some(url) = std::env::var("NUDGE_TEST_DATABASE_URL").ok() else {
            return;
        };
        let _guard = DB_TEST_LOCK.lock().await;
        let seeded = seeded_workspace(&url)
            .await
            .expect("seeded subscription workspace");
        let (role_id, custom_application_id) = fixture_role(&seeded).await;
        let caller = seed_caller(&seeded, role_id, custom_application_id).await;
        let lane_application_id = insert_lane_application(&seeded).await;
        let mut app_auth = auth(&seeded, &caller);
        as_application(&mut app_auth, lane_application_id, false);
        let reader = seeded_reader(&seeded, &app_auth);
        let (agent_id, agent_uid) = insert_agent(&seeded, lane_application_id).await;
        let thread_key = "  slack-thread-1 ".to_string();
        let source = Source {
            agent_universal_identifier: Some(agent_uid),
            thread_key: Some(thread_key.clone()),
            ..Source::default()
        };

        let without_flag = access::assert_caller_has_ai_flag(&seeded.state, &app_auth)
            .await
            .expect_err("the resolver needs the AI permission flag");

        assert_eq!(
            errors::ai_code(&without_flag),
            Some(errors::PERMISSION_DENIED),
            "the flag guard runs before the conversation is resolved, so no agent row is read without it"
        );
        grant_ai_flag(&seeded, role_id, custom_application_id).await;
        refresh_permissions(&seeded);

        let channel = resolve_readable_channel(&reader, &source)
            .await
            .expect("the agent belongs to the calling application");
        let expected = match classify_conversation(&source, Some(lane_application_id)).expect(
            "a named conversation with an application token is keyed by the caller's application",
        ) {
            ConversationTarget::ByKey {
                application_id,
                thread_key,
                ..
            } => agent_run::run_thread_id(application_id, agent_id, &thread_key),
            ConversationTarget::ById { .. } => {
                panic!(
                    "an agentUniversalIdentifier plus threadKey is the named form, not a thread id"
                )
            }
        };

        assert_eq!(channel.kind, ChannelKind::Thread);
        assert_eq!(
            channel.channel_id, expected,
            "resolveConversationThreadIdOrThrow answers the same deterministic thread uuid runAgent writes the conversation to"
        );
        assert_ne!(
            channel.channel_id,
            agent_run::run_thread_id(lane_application_id, agent_id, thread_key.trim()),
            "the reference trims the key only to test it, so a padded key names another conversation"
        );

        let (_, foreign_uid) = insert_agent(&seeded, custom_application_id).await;
        let refused = resolve_readable_channel(
            &reader,
            &Source {
                agent_universal_identifier: Some(foreign_uid),
                thread_key: Some("slack-thread-1".to_string()),
                ..Source::default()
            },
        )
        .await
        .expect_err("an agent of another application stays out of reach");

        assert_eq!(
            refused.message,
            format!("Agent {foreign_uid} belongs to another application")
        );
        assert_eq!(
            errors::ai_code(&refused),
            Some(errors::RUN_AGENT_NOT_ALLOWED),
            "findCallerAgentOrThrow scopes the lookup to the caller's application plus the workspace custom one"
        );

        let unknown = Uuid::new_v4();
        let missing = resolve_readable_channel(
            &reader,
            &Source {
                agent_universal_identifier: Some(unknown),
                thread_key: Some("slack-thread-1".to_string()),
                ..Source::default()
            },
        )
        .await
        .expect_err("an unknown agent universal identifier");

        assert_eq!(missing.message, format!("Agent {unknown} not found"));
        assert_eq!(errors::ai_code(&missing), Some(errors::AGENT_NOT_FOUND));
        drop_workspace(&seeded).await;
    }

    #[tokio::test]
    async fn a_live_thread_frame_masks_a_reply_another_member_opened() {
        let Some(url) = std::env::var("NUDGE_TEST_DATABASE_URL").ok() else {
            return;
        };
        let _guard = DB_TEST_LOCK.lock().await;
        let seeded = seeded_workspace(&url)
            .await
            .expect("seeded subscription workspace");
        let (role_id, application_id) = fixture_role(&seeded).await;
        let object_id = thread_object_id(&seeded).await;
        let owner = seed_caller(&seeded, role_id, application_id).await;
        grant_ai_flag(&seeded, role_id, application_id).await;
        grant_object_operations(&seeded, role_id, application_id, object_id, true, true).await;
        refresh_permissions(&seeded);
        let thread_id = Uuid::new_v4();
        insert_thread(&seeded, thread_id, Some(owner.workspace_member_id), false).await;
        let owner_auth = auth(&seeded, &owner);
        let source = Source {
            thread_id: Some(thread_id),
            ..Source::default()
        };
        let channel = resolve_readable_channel(&seeded_reader(&seeded, &owner_auth), &source)
            .await
            .expect("the owner reads its own thread");
        let mut subscription =
            open_chat_event_stream(seeded_reader(&seeded, &owner_auth), source.clone(), channel)
                .await
                .expect("subscribed to the thread channel");

        assert_eq!(
            subscription.initial_frame(),
            event_frame(Some(thread_id), &keepalive_event()),
            "wrapAsyncIteratorWithLifecycle answers the keepalive payload before any streamed event"
        );

        let other = fresh_member(&seeded).await;
        let other_turn = Uuid::new_v4();
        open_turn(&seeded, other_turn, thread_id, other).await;
        stream::publish_event(
            &seeded.state.redis,
            seeded.workspace_id,
            thread_id,
            &json!({
                "type": super::EVENT_STREAM_CHUNK,
                "chunk": {
                    "type": "tool-output-available",
                    "toolCallId": "call-1",
                    "output": [{ "email": "ceo@acme.com" }],
                },
            }),
        )
        .await
        .expect("publishing a chunk of the other member's turn");
        let hidden = subscription
            .next_frame_within(Duration::from_millis(5_000))
            .await
            .expect("a frame on the thread channel");

        assert_eq!(hidden["threadId"], json!(thread_id.to_string()));
        assert_eq!(
            hidden["event"]["chunk"],
            json!({ "type": step_loop::CHUNK_MESSAGE_METADATA, "messageMetadata": {} }),
            "createAgentChatLiveEventFilter hides a chunk type outside AGENT_MESSAGE_PART_TYPES_SHOWN_TO_OTHERS"
        );

        delete_turn(&seeded, other_turn).await;
        let own_turn = Uuid::new_v4();
        open_turn(&seeded, own_turn, thread_id, owner.workspace_member_id).await;
        stream::publish_event(
            &seeded.state.redis,
            seeded.workspace_id,
            thread_id,
            &json!({
                "type": super::EVENT_STREAM_CHUNK,
                "chunk": {
                    "type": step_loop::CHUNK_START,
                    "messageId": "message-id",
                    "messageMetadata": {
                        "agentId": "agent-id",
                        "turnId": "turn-id",
                        "usage": { "inputCredits": 12 },
                    },
                },
            }),
        )
        .await
        .expect("publishing the start of the reader's own turn");
        let shown = subscription
            .next_frame_within(Duration::from_millis(5_000))
            .await
            .expect("a start chunk makes the filter re-read the streaming turn");

        assert_eq!(
            shown["event"]["chunk"],
            json!({
                "type": step_loop::CHUNK_START,
                "messageId": "message-id",
                "messageMetadata": {
                    "agentId": "agent-id",
                    "turnId": "turn-id",
                    "usage": { "inputCredits": 12 },
                },
            }),
            "the start chunk makes the filter re-read which member opened the streamed turn, and the reader's own turn passes through untouched"
        );
        drop_workspace(&seeded).await;
    }

    #[tokio::test]
    async fn a_heartbeat_reauthorizes_and_reaps_a_dead_stream() {
        let Some(url) = std::env::var("NUDGE_TEST_DATABASE_URL").ok() else {
            return;
        };
        let _guard = DB_TEST_LOCK.lock().await;
        let seeded = seeded_workspace(&url)
            .await
            .expect("seeded subscription workspace");
        let (role_id, application_id) = fixture_role(&seeded).await;
        let object_id = thread_object_id(&seeded).await;
        let owner = seed_caller(&seeded, role_id, application_id).await;
        let viewer = seed_caller(&seeded, role_id, application_id).await;
        grant_ai_flag(&seeded, role_id, application_id).await;
        grant_object_operations(&seeded, role_id, application_id, object_id, true, true).await;
        refresh_permissions(&seeded);
        let thread_id = Uuid::new_v4();
        let turn_id = Uuid::new_v4();
        let stream_id = stream::new_stream_id();
        insert_thread(&seeded, thread_id, Some(owner.workspace_member_id), true).await;
        claim_thread(&seeded, thread_id, &stream_id).await;
        open_turn(&seeded, turn_id, thread_id, owner.workspace_member_id).await;
        share_thread(&seeded, thread_id, viewer.workspace_member_id).await;
        let viewer_auth = auth(&seeded, &viewer);
        let source = Source {
            thread_id: Some(thread_id),
            ..Source::default()
        };
        let channel = resolve_readable_channel(&seeded_reader(&seeded, &viewer_auth), &source)
            .await
            .expect("the viewer reaches the shared thread");
        let mut subscription = open_chat_event_stream(
            seeded_reader(&seeded, &viewer_auth),
            source.clone(),
            channel,
        )
        .await
        .expect("subscribed to the shared thread channel");

        subscription
            .heartbeat()
            .await
            .expect("the viewer is still authorized");
        assert!(
            !subscription.reap_check_is_due(),
            "AGENT_CHAT_STREAM_REAP_CHECK_INTERVAL_MS paces the reap, not every heartbeat"
        );
        assert_eq!(
            active_stream_id(&seeded, thread_id).await,
            None,
            "reapDeadStream released the claim of a stream with no heartbeat key in redis"
        );

        let (status, error) = turn_row(&seeded, turn_id).await;

        assert_eq!(status, turns::TURN_FAILED);
        assert_eq!(
            error,
            json!({
                "code": errors::STREAM_INTERRUPTED,
                "message": step_loop::AGENT_TURN_INTERRUPTED_ERROR,
            }),
            "the waiting turn is failed with the interrupted contract the watcher is told about"
        );

        let mut types = Vec::new();
        for _ in 0..2 {
            match subscription
                .next_frame_within(Duration::from_millis(2_000))
                .await
            {
                Ok(frame) => types.push(frame["event"]["type"].as_str().unwrap_or("?").to_string()),
                Err(_) => break,
            }
        }

        assert!(
            types.contains(&"stream-error".to_string()),
            "the reap publishes the stream-error onto the watched channel, frames seen: {types:?}"
        );

        sqlx::query(sqlx::AssertSqlSafe(format!(
            "DELETE FROM \"{}\".\"recordShare\" WHERE \"recordId\" = $1 AND \"principalId\" = $2",
            seeded.schema_name
        )))
        .bind(thread_id)
        .bind(viewer.workspace_member_id)
        .execute(&seeded.state.core_pool)
        .await
        .expect("revoking the share");
        refresh_permissions(&seeded);
        let revoked = subscription.heartbeat().await.expect_err(
            "createSubscriptionAuthorization re-runs the readability check on every heartbeat",
        );

        assert_eq!(errors::ai_code(&revoked), Some(errors::THREAD_NOT_FOUND));
        assert_eq!(revoked.message, errors::THREAD_NOT_FOUND_MESSAGE);
        assert_eq!(
            revoked.code,
            crate::metadata::api::errors::NOT_FOUND,
            "heartbeatErrorBehavior close means the subscriber sees no further frames"
        );
        drop_workspace(&seeded).await;
    }

    #[tokio::test]
    async fn a_run_channel_yields_unmasked_frames_with_no_thread() {
        let Some(url) = std::env::var("NUDGE_TEST_DATABASE_URL").ok() else {
            return;
        };
        let _guard = DB_TEST_LOCK.lock().await;
        let seeded = seeded_workspace(&url)
            .await
            .expect("seeded subscription workspace");
        let (role_id, application_id) = fixture_role(&seeded).await;
        let caller = seed_caller(&seeded, role_id, application_id).await;
        grant_ai_flag(&seeded, role_id, application_id).await;
        refresh_permissions(&seeded);
        let mut app_auth = auth(&seeded, &caller);
        as_application(&mut app_auth, application_id, true);
        let run_id = Uuid::new_v4();
        let source = Source {
            run_id: Some(run_id),
            ..Source::default()
        };
        let channel = resolve_readable_channel(&seeded_reader(&seeded, &app_auth), &source)
            .await
            .expect("an application follows the run it started");

        assert_eq!(channel.kind, ChannelKind::Run);
        assert_eq!(
            channel.channel_id,
            agent_run::run_channel_id(
                agent_run::RunStreamOwner::Application {
                    application_id,
                    workspace_member_id: Some(caller.workspace_member_id),
                },
                run_id
            ),
            "a signed application token keeps the member it acts as inside the run channel name"
        );

        let mut subscription =
            open_chat_event_stream(seeded_reader(&seeded, &app_auth), source, channel)
                .await
                .expect("subscribed to the run channel");

        assert_eq!(
            subscription.initial_frame(),
            event_frame(None, &keepalive_event()),
            "the DTO answers a nullable threadId and a run channel has no thread"
        );

        stream::publish_event(
            &seeded.state.redis,
            seeded.workspace_id,
            channel.channel_id,
            &json!({
                "type": super::EVENT_STREAM_CHUNK,
                "chunk": {
                    "type": "tool-output-available",
                    "toolCallId": "call-1",
                    "output": [{ "email": "ceo@acme.com" }],
                },
            }),
        )
        .await
        .expect("publishing on the run channel");
        let frame = subscription
            .next_frame_within(Duration::from_millis(5_000))
            .await
            .expect("a frame on the run channel");

        assert_eq!(frame["threadId"], Value::Null);
        assert_eq!(
            frame["event"]["chunk"]["output"],
            json!([{ "email": "ceo@acme.com" }]),
            "a run channel carries only that run's turn, so the visibility filter never runs on it"
        );

        subscription.heartbeat().await.expect(
            "an application keeps its own run channel authorized without any thread lookup",
        );
        assert_eq!(
            subscription.channel(),
            channel,
            "the heartbeat re-resolves the run channel from the caller, so it never falls back to a thread channel"
        );
        drop_workspace(&seeded).await;
    }
}
