pub mod access;
pub mod entity;
pub mod errors;
pub mod inputs;
pub mod overrides;
pub mod service;
#[cfg(test)]
mod tests;
pub mod validators;

use serde_json::Value;

use crate::metadata::api::errors::GraphQlError;
use crate::metadata::api::service::OperationContext;

pub async fn dispatch(ctx: &OperationContext<'_>) -> Result<Value, GraphQlError> {
    let name = ctx.selection.name.as_str();

    match name {
        "skills" if ctx.is_query => service::skills(ctx).await,
        "skill" if ctx.is_query => service::skill(ctx).await,
        "createSkill" if !ctx.is_query => service::create(ctx).await,
        "updateSkill" if !ctx.is_query => service::update(ctx).await,
        "deleteSkill" if !ctx.is_query => service::remove(ctx).await,
        "activateSkill" if !ctx.is_query => service::set_active(ctx, true).await,
        "deactivateSkill" if !ctx.is_query => service::set_active(ctx, false).await,
        _ => Err(GraphQlError::validation(format!(
            "Cannot query field \"{name}\" on type."
        ))),
    }
}
