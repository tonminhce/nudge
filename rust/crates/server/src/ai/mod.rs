pub mod access;
pub mod credits;
pub mod errors;
pub mod flags;
pub mod llm;
pub mod step_loop;
pub mod stream;
pub mod thread;
pub mod turns;

use serde_json::Value;

use crate::metadata::api::errors::GraphQlError;
use crate::metadata::api::service::OperationContext;

pub async fn dispatch(ctx: &OperationContext<'_>) -> Result<Value, GraphQlError> {
    match ctx.selection.name.as_str() {
        "chatThread" if ctx.is_query => thread::chat_thread(ctx).await,
        name => Err(GraphQlError::validation(format!(
            "Cannot query field \"{name}\" on type."
        ))),
    }
}
