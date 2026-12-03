use crate::metadata::api::errors::GraphQlError;
use crate::metadata::api::service::assert_permission_flag;
use crate::metadata::api::service::OperationContext;

pub const AI_PERMISSION_FLAG: &str = "AI";
pub const AI_SETTINGS_PERMISSION_FLAG: &str = "AI_SETTINGS";

pub async fn assert_read_access(ctx: &OperationContext<'_>) -> Result<(), GraphQlError> {
    assert_permission_flag(ctx, AI_PERMISSION_FLAG).await
}

pub async fn assert_write_access(ctx: &OperationContext<'_>) -> Result<(), GraphQlError> {
    assert_permission_flag(ctx, AI_PERMISSION_FLAG).await?;

    assert_permission_flag(ctx, AI_SETTINGS_PERMISSION_FLAG).await
}
