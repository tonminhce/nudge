pub mod access;
pub mod agent_run;
pub mod answer;
pub mod chat;
pub mod credits;
pub mod errors;
pub mod flags;
pub mod llm;
pub mod step_loop;
pub mod stream;
pub mod subscription;
pub mod thread;
pub mod turns;

use serde_json::Value;

use crate::metadata::api::errors::GraphQlError;
use crate::metadata::api::service::OperationContext;

pub async fn dispatch(ctx: &OperationContext<'_>) -> Result<Value, GraphQlError> {
    match ctx.selection.name.as_str() {
        "chatThread" if ctx.is_query => thread::chat_thread(ctx).await,
        "createChatThread" if !ctx.is_query => chat::create_chat_thread(ctx).await,
        "openDirectMessage" if !ctx.is_query => chat::open_direct_message(ctx).await,
        "sendChatMessage" if !ctx.is_query => chat::send_chat_message(ctx).await,
        "retryChatMessage" if !ctx.is_query => chat::retry_chat_message(ctx).await,
        "stopAgentChatStream" if !ctx.is_query => chat::stop_agent_chat_stream(ctx).await,
        "runAgent" if !ctx.is_query => agent_run::run_agent(ctx).await,
        "generate" if !ctx.is_query => agent_run::generate(ctx).await,
        "stopGenerate" if !ctx.is_query => agent_run::stop_generate(ctx).await,
        "answerToolCall" if !ctx.is_query => answer::answer_tool_call(ctx).await,
        "onAgentChatEvent" => subscription::on_agent_chat_event(ctx).await,
        name => Err(GraphQlError::validation(format!(
            "Cannot query field \"{name}\" on type."
        ))),
    }
}
