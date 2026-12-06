use std::collections::HashMap;

use chrono::{DateTime, Utc};
use serde_json::json;
use serde_json::Map;
use serde_json::Value;
use sqlx::FromRow;
use sqlx::PgPool;
use url::Url;
use uuid::Uuid;

use super::errors::GraphQlError;
use super::events::{publish_metadata_event, publish_metadata_events};
use super::graphql::FieldSelection;
use super::input::optional_string;
use super::service::build_options;
use super::service::command_menu_item_dto;
use super::service::compute_api_from_to_maps;
use super::service::field_dto;
use super::service::flat_field_universal;
use super::service::flat_index_universal;
use super::service::flat_object_universal;
use super::service::format_timestamp;
use super::service::index_dto;
use super::service::input_argument;
use super::service::inputs_argument;
use super::service::load_flat_maps;
use super::service::load_universal_maps;
use super::service::object_dto;
use super::service::option_operations_for_update;
use super::service::page_layout_dto;
use super::service::page_layout_tab_dto;
use super::service::page_layout_widget_dto;
use super::service::project;
use super::service::resolve_applications;
use super::service::resolve_target_field;
use super::service::resolve_target_object;
use super::service::translate_object_identifier_fields;
use super::service::transpile_create_field;
use super::service::transpile_create_object;
use super::service::valid_metadata_name_shape;
use super::service::view_field_dto;
use super::service::view_filter_dto;
use super::service::view_filter_group_dto;
use super::service::view_sort_dto;
use super::service::wants_connection;
use super::service::CreateFieldTranspilation;
use super::service::OperationContext;
use super::service::OptionOperation;
use super::service::PageLayoutRow;
use super::service::PageLayoutTabRow;
use super::service::PageLayoutWidgetRow;
use super::service::ViewFieldRow;
use super::service::ViewFilterGroupRow;
use super::service::ViewFilterRow;
use super::service::ViewSortRow;
use super::views;
use super::views::argument_text;
use super::views::view_field_group_dto;
use super::views::view_group_dto;
use crate::auth::error::AuthError;
use crate::auth::error::AuthResult;
use crate::auth::error::AUTHENTICATION_REQUIRED_FRIENDLY_MESSAGE;
use crate::auth::middleware::AuthContext;
use crate::events::gate::{MetadataBroadcastEvent, MetadataEventType};
use crate::events::record::RecordEventMask;
use crate::file::FileUrlSigner;
use crate::metadata::actions::MetadataName;
use crate::metadata::actions::UniversalFlatEntity;
use crate::metadata::builders::build_workspace_migration;
use crate::metadata::builders::expand_matrix_with_side_effects;
use crate::metadata::builders::FlatEntityOperationsMatrix;
use crate::metadata::builders::WorkspaceMigrationBuildResult;
use crate::metadata::flat::FieldMetadataType;
use crate::metadata::flat::UniversalFlatFieldMetadata;
use crate::metadata::flat::UniversalFlatIndexFieldMetadata;
use crate::metadata::flat::UniversalFlatIndexMetadata;
use crate::metadata::flat::UniversalFlatObjectMetadata;
use crate::metadata::names::compute_object_target_table;
use crate::permissions::current_user_workspace_permissions_for_auth;
use crate::state::AppState;
use crate::webhook::signature::generate_webhook_secret;
use crate::workspace_migrations::runner::run_workspace_migration;
use crate::workspace_migrations::runner::RunnerInput;
use crate::workspace_migrations::runner::DEPRECATED_TARGET_TABLE_NAME;

pub struct ResponsePayload {
    pub data: Option<Value>,
    pub errors: Vec<GraphQlError>,
}

impl ResponsePayload {
    pub fn data(data: Value) -> Self {
        Self {
            data: Some(data),
            errors: Vec::new(),
        }
    }

    pub fn errors(errors: Vec<GraphQlError>) -> Self {
        Self { data: None, errors }
    }

    pub fn to_json(&self) -> Value {
        let mut payload = Map::new();

        payload.insert("data".to_string(), self.data.clone().unwrap_or(Value::Null));

        if !self.errors.is_empty() {
            payload.insert(
                "errors".to_string(),
                Value::Array(self.errors.iter().map(GraphQlError::to_json).collect()),
            );
        }

        Value::Object(payload)
    }
}

pub async fn dispatch(ctx: &OperationContext<'_>) -> ResponsePayload {
    let operation_name = ctx.selection.name.as_str();

    let result: Result<Value, GraphQlError> = match operation_name {
        "createOneObject" if !ctx.is_query => create_one_object(ctx).await,
        "updateOneObject" if !ctx.is_query => update_one_object(ctx).await,
        "updateManyObjects" if !ctx.is_query => update_many_objects(ctx).await,
        "deleteOneObject" if !ctx.is_query => delete_one_object(ctx).await,
        "createOneField" if !ctx.is_query => create_one_field(ctx).await,
        "updateOneField" if !ctx.is_query => update_one_field(ctx).await,
        "deleteOneField" if !ctx.is_query => delete_one_field(ctx).await,
        "createOneIndex" if !ctx.is_query => create_one_index(ctx).await,
        "deleteOneIndex" if !ctx.is_query => delete_one_index(ctx).await,
        "validationRules"
        | "validationRulesReadingField"
        | "createValidationRule"
        | "updateValidationRule"
        | "deleteValidationRule" => super::validation_rules::dispatch(ctx).await,
        "createWebhook" if !ctx.is_query => create_webhook(ctx).await,
        "updateWebhook" if !ctx.is_query => update_webhook(ctx).await,
        "deleteWebhook" if !ctx.is_query => delete_webhook(ctx).await,
        "webhooks" if ctx.is_query => list_webhooks(ctx).await,
        "webhook" if ctx.is_query => get_webhook(ctx).await,
        "objects" if ctx.is_query => list_objects(ctx).await,
        "objectRecordCounts" if ctx.is_query => list_object_record_counts(ctx).await,
        "fields" if ctx.is_query => list_fields(ctx).await,
        "getViews" if ctx.is_query => get_views(ctx).await,
        "getView" if ctx.is_query => get_view(ctx).await,
        "getViewFields" if ctx.is_query => get_view_fields(ctx).await,
        "getViewField" if ctx.is_query => get_view_field(ctx).await,
        "getViewFilters" if ctx.is_query => get_view_filters(ctx).await,
        "getViewFilter" if ctx.is_query => get_view_filter(ctx).await,
        "getViewFilterGroups" if ctx.is_query => get_view_filter_groups(ctx).await,
        "getViewFilterGroup" if ctx.is_query => get_view_filter_group(ctx).await,
        "getViewSorts" if ctx.is_query => get_view_sorts(ctx).await,
        "getViewSort" if ctx.is_query => get_view_sort(ctx).await,
        "getViewGroups" if ctx.is_query => get_view_groups(ctx).await,
        "getViewGroup" if ctx.is_query => get_view_group(ctx).await,
        "getViewFieldGroups" if ctx.is_query => get_view_field_groups(ctx).await,
        "getViewFieldGroup" if ctx.is_query => get_view_field_group(ctx).await,
        "createView" if !ctx.is_query => views::create_view(ctx).await,
        "updateView" if !ctx.is_query => views::update_view(ctx).await,
        "deleteView" | "destroyView" if !ctx.is_query => views::destroy_view(ctx).await,
        "createManyViewFields" if !ctx.is_query => views::create_many_view_fields(ctx).await,
        "createViewField" if !ctx.is_query => views::create_one_view_field(ctx).await,
        "updateViewField" if !ctx.is_query => views::update_view_field(ctx).await,
        "deleteViewField" | "destroyViewField" if !ctx.is_query => {
            views::destroy_view_field(ctx).await
        }
        "createViewFilter" if !ctx.is_query => views::create_view_filter(ctx).await,
        "updateViewFilter" if !ctx.is_query => views::update_view_filter(ctx).await,
        "deleteViewFilter" | "destroyViewFilter" if !ctx.is_query => {
            views::destroy_view_filter(ctx).await
        }
        "createViewFilterGroup" if !ctx.is_query => views::create_view_filter_group(ctx).await,
        "updateViewFilterGroup" if !ctx.is_query => views::update_view_filter_group(ctx).await,
        "deleteViewFilterGroup" | "destroyViewFilterGroup" if !ctx.is_query => {
            views::destroy_view_filter_group(ctx).await
        }
        "createViewSort" if !ctx.is_query => views::create_view_sort(ctx).await,
        "createViewGroup" if !ctx.is_query => views::create_view_group(ctx).await,
        "createManyViewGroups" if !ctx.is_query => views::create_many_view_groups(ctx).await,
        "updateViewGroup" if !ctx.is_query => views::update_view_group(ctx).await,
        "updateManyViewGroups" if !ctx.is_query => views::update_many_view_groups(ctx).await,
        "deleteViewGroup" | "destroyViewGroup" if !ctx.is_query => {
            views::destroy_view_group(ctx).await
        }
        "createViewFieldGroup" if !ctx.is_query => views::create_view_field_group(ctx).await,
        "createManyViewFieldGroups" if !ctx.is_query => {
            views::create_many_view_field_groups(ctx).await
        }
        "updateViewFieldGroup" if !ctx.is_query => views::update_view_field_group(ctx).await,
        "deleteViewFieldGroup" | "destroyViewFieldGroup" if !ctx.is_query => {
            views::destroy_view_field_group(ctx).await
        }
        "updateViewSort" if !ctx.is_query => views::update_view_sort(ctx).await,
        "deleteViewSort" | "destroyViewSort" if !ctx.is_query => {
            views::destroy_view_sort(ctx).await
        }
        "commandMenuItems" if ctx.is_query => list_command_menu_items(ctx).await,
        "getPageLayouts" if ctx.is_query => get_page_layouts(ctx).await,
        "getPageLayout"
        | "getPageLayoutTabs"
        | "getPageLayoutTab"
        | "getPageLayoutWidgets"
        | "getPageLayoutWidget"
        | "updatePageLayout"
        | "updatePageLayoutTab"
        | "updatePageLayoutWidget"
        | "updatePageLayoutWithTabsAndWidgets"
        | "createPageLayout"
        | "createPageLayoutTab"
        | "createPageLayoutWidget"
        | "destroyPageLayout"
        | "destroyPageLayoutTab"
        | "destroyPageLayoutWidget" => super::page_layouts::dispatch(ctx).await,
        "commandMenuItem"
        | "createCommandMenuItem"
        | "updateCommandMenuItem"
        | "deleteCommandMenuItem"
        | "resetCommandMenuItem"
        | "navigationMenuItems"
        | "navigationMenuItem"
        | "createNavigationMenuItem"
        | "createManyNavigationMenuItems"
        | "updateNavigationMenuItem"
        | "updateManyNavigationMenuItems"
        | "deleteNavigationMenuItem"
        | "deleteManyNavigationMenuItems" => super::menus::dispatch(ctx).await,
        "getRoles"
        | "getRole"
        | "getPermissionFlags"
        | "accessGroupPropagationProgress"
        | "createOneRole"
        | "updateOneRole"
        | "deleteOneRole"
        | "updateWorkspaceMemberRole"
        | "upsertObjectPermissions"
        | "upsertFieldPermissions"
        | "upsertPermissionFlags"
        | "upsertRowLevelPermissionRules"
        | "updateWorkspaceMemberSettings" => super::roles::dispatch(ctx).await,
        "minimalMetadata"
        | "findManyApplications"
        | "frontComponents"
        | "findManyLogicFunctions"
        | "myConnectedAccounts"
        | "currentUserSessions" => super::collections::dispatch(ctx).await,
        "barChartData" | "pieChartData" | "lineChartData" if ctx.is_query => {
            super::chart_data::dispatch(ctx).await
        }
        "object" if ctx.is_query => get_object(ctx).await,
        "field" if ctx.is_query => get_field(ctx).await,
        "currentUser" if ctx.is_query => current_user(ctx).await,
        "currentWorkspace" if ctx.is_query => super::workspace::current_workspace_dto(ctx).await,
        "addQueryToEventStream" if !ctx.is_query => add_query_to_event_stream(ctx).await,
        "removeQueryFromEventStream" if !ctx.is_query => remove_query_from_event_stream(ctx).await,
        "chatThread" if ctx.is_query => crate::ai::dispatch(ctx).await,
        "createChatThread"
        | "openDirectMessage"
        | "sendChatMessage"
        | "retryChatMessage"
        | "stopAgentChatStream"
        | "runAgent"
        | "generate"
        | "stopGenerate"
            if !ctx.is_query =>
        {
            crate::ai::dispatch(ctx).await
        }
        "resendWorkspaceInvitation" if !ctx.is_query => resend_workspace_invitation_root(ctx).await,
        "deleteTwoFactorAuthenticationMethod" if !ctx.is_query => {
            delete_two_factor_authentication_method_root(ctx).await
        }
        "revokeApiKey" if !ctx.is_query => revoke_api_key_root(ctx).await,
        "generateApiKeyToken" if !ctx.is_query => generate_api_key_token_root(ctx).await,
        "initiateOTPProvisioningForAuthenticatedUser" if !ctx.is_query => {
            initiate_otp_provisioning_for_authenticated_user_root(ctx).await
        }
        "twoFactorAuthenticationBackupCodeStatus" if ctx.is_query => {
            two_factor_authentication_backup_code_status_root(ctx).await
        }
        "deleteWorkspaceInvitation" if !ctx.is_query => delete_workspace_invitation_root(ctx).await,
        "createApiKey" if !ctx.is_query => create_api_key_root(ctx).await,
        "sendInvitations" if !ctx.is_query => send_invitations_root(ctx).await,
        "verifyTwoFactorAuthenticationMethodForAuthenticatedUser" if !ctx.is_query => {
            verify_two_factor_method_root(ctx).await
        }
        "generateTwoFactorAuthenticationBackupCodes" if !ctx.is_query => {
            generate_two_factor_backup_codes_root(ctx).await
        }
        "generateTwoFactorAuthenticationRecoveryCode" if !ctx.is_query => {
            generate_two_factor_recovery_code_root(ctx).await
        }
        "findWorkspaceInvitations" if ctx.is_query => find_workspace_invitations_root(ctx).await,
        "recordPermissions" if ctx.is_query => record_permissions_root(ctx).await,
        "activateWorkspace" if !ctx.is_query => activate_workspace_root(ctx).await,
        "impersonate" if !ctx.is_query => impersonate_root(ctx).await,
        "stopImpersonation" if !ctx.is_query => stop_impersonation_root(ctx).await,
        name if super::service::upload_permission_gate_root(name) && !ctx.is_query => {
            super::service::upload_root(ctx).await
        }
        name if super::service::stub_root(name).is_some() => stub_root(ctx).await,
        _ => Err(GraphQlError::validation(format!(
            "Cannot query field \"{operation_name}\" on type."
        ))),
    };

    match result {
        Ok(node) => {
            let projected = if node.is_null() && super::service::stub_root(operation_name).is_some()
            {
                Value::Null
            } else {
                project(&node, &ctx.selection.selection)
            };

            ResponsePayload::data(json!({ ctx.selection.response_key(): projected }))
        }
        Err(error)
            if super::service::guard_denial_carries_null_data(operation_name, error.code) =>
        {
            let mut payload = ResponsePayload::errors(vec![error]);

            payload.data = Some(Value::Null);

            payload
        }
        Err(error) if super::selection::root_declares_nullable_data(operation_name) => {
            let mut payload = ResponsePayload::errors(vec![error]);

            payload.data = Some(json!({ ctx.selection.response_key(): Value::Null }));

            payload
        }
        Err(error) => ResponsePayload::errors(vec![error]),
    }
}

async fn stub_root(ctx: &OperationContext<'_>) -> Result<Value, GraphQlError> {
    let operation_name = ctx.selection.name.as_str();
    let Some(root) = super::service::stub_root(operation_name) else {
        return Err(GraphQlError::validation(format!(
            "Cannot query field \"{operation_name}\" on type."
        )));
    };

    if super::service::feature_flag_gated_stub_root(operation_name)
        && !crate::ai::flags::is_feature_enabled(
            &ctx.state.core_pool,
            ctx.workspace_id,
            super::service::IS_MCP_SERVERS_ENABLED,
        )
        .await?
    {
        return Err(super::service::feature_flag_denial(
            super::service::IS_MCP_SERVERS_ENABLED,
        ));
    }

    super::service::stub_root_outcome(root, ctx.is_query, &ctx.selection.arguments)
}

async fn add_query_to_event_stream(ctx: &OperationContext<'_>) -> Result<Value, GraphQlError> {
    let input = input_argument(ctx.selection, ctx.variables);
    let input = input
        .as_object()
        .ok_or_else(|| GraphQlError::user_input("input is required"))?;
    let event_stream_id = optional_string(input, "eventStreamId")?
        .ok_or_else(|| GraphQlError::user_input("eventStreamId is required"))?;
    let query_id = optional_string(input, "queryId")?
        .ok_or_else(|| GraphQlError::user_input("queryId is required"))?;
    let operation_signature = input
        .get("operationSignature")
        .cloned()
        .ok_or_else(|| GraphQlError::user_input("operationSignature is required"))?;
    let operation_signature = crate::events::RecordOperationSignature::parse(operation_signature)
        .map_err(GraphQlError::user_input)?;
    let auth = ctx
        .auth
        .ok_or_else(|| GraphQlError::unauthenticated("Authentication required"))?;
    let record_masks = stream_record_event_mask(ctx.state, auth).await?;
    Ok(Value::Bool(ctx.state.event_streams.add_query(
        ctx.workspace_id,
        &event_stream_id,
        auth,
        query_id,
        operation_signature,
        record_masks,
    )))
}

pub(crate) async fn stream_record_event_mask(
    state: &AppState,
    auth: &AuthContext,
) -> Result<RecordEventMask, GraphQlError> {
    let permissions = crate::permissions::records_permissions_for_auth(state, auth)
        .await
        .map_err(GraphQlError::from)?;
    Ok(permissions
        .as_ref()
        .map(RecordEventMask::from_records_permissions)
        .unwrap_or_default())
}

async fn remove_query_from_event_stream(ctx: &OperationContext<'_>) -> Result<Value, GraphQlError> {
    let input = input_argument(ctx.selection, ctx.variables);
    let input = input
        .as_object()
        .ok_or_else(|| GraphQlError::user_input("input is required"))?;
    let event_stream_id = optional_string(input, "eventStreamId")?
        .ok_or_else(|| GraphQlError::user_input("eventStreamId is required"))?;
    let query_id = optional_string(input, "queryId")?
        .ok_or_else(|| GraphQlError::user_input("queryId is required"))?;
    let auth = ctx
        .auth
        .ok_or_else(|| GraphQlError::unauthenticated("Authentication required"))?;
    Ok(Value::Bool(ctx.state.event_streams.remove_query(
        ctx.workspace_id,
        &event_stream_id,
        auth,
        &query_id,
    )))
}

async fn run_migration(
    ctx: &OperationContext<'_>,
    matrix: FlatEntityOperationsMatrix,
    application_universal_identifier: &str,
    failure_message: &str,
) -> Result<(), GraphQlError> {
    let applications = resolve_applications(ctx.state, ctx.workspace_id).await?;

    let universal_maps = load_universal_maps(ctx.state, ctx.workspace_id).await?;

    let expansion = expand_matrix_with_side_effects(matrix, &universal_maps);

    let infer_deletion = super::service::infer_deletion_for_deletes(&expansion.matrix);
    let from_to = compute_api_from_to_maps(&universal_maps, &expansion.matrix);

    let options = build_options(
        &applications,
        application_universal_identifier,
        infer_deletion,
    );

    let migration = match build_workspace_migration(options, from_to) {
        WorkspaceMigrationBuildResult::Success(migration) => migration,
        WorkspaceMigrationBuildResult::Fail(report) => {
            return Err(GraphQlError::builder_failure(failure_message, &report))
        }
    };

    let mut migration = migration;

    super::service::normalize_create_action_entities(&mut migration.actions);

    run_workspace_migration(
        ctx.state,
        RunnerInput {
            workspace_id: ctx.workspace_id,
            migration: &migration,
            should_defer_actions: false,
        },
    )
    .await
    .map_err(|error| GraphQlError::runner(&error))?;

    Ok(())
}

pub fn add_to_create(matrix: &mut FlatEntityOperationsMatrix, entity: UniversalFlatEntity) {
    matrix
        .bucket_mut(entity.metadata_name())
        .to_create
        .push(entity);
}

pub fn add_to_update(matrix: &mut FlatEntityOperationsMatrix, entity: UniversalFlatEntity) {
    matrix
        .bucket_mut(entity.metadata_name())
        .to_update
        .push(entity);
}

pub fn add_to_delete(matrix: &mut FlatEntityOperationsMatrix, entity: UniversalFlatEntity) {
    let bucket = matrix.bucket_mut(entity.metadata_name());

    let identifier = entity.universal_identifier().to_string();

    let already_present = bucket
        .to_delete
        .iter()
        .any(|existing| existing.universal_identifier() == identifier);

    if !already_present {
        bucket.to_delete.push(entity);
    }
}

fn object_entity(object: &UniversalFlatObjectMetadata) -> UniversalFlatEntity {
    UniversalFlatEntity::ObjectMetadata(Box::new(object.clone()))
}

fn field_entity(field: &UniversalFlatFieldMetadata) -> UniversalFlatEntity {
    UniversalFlatEntity::FieldMetadata(Box::new(field.clone()))
}

async fn object_before(ctx: &OperationContext<'_>, input: &Value) -> Option<Value> {
    let id = input
        .get("id")
        .or_else(|| input.get("objectMetadataId"))
        .and_then(Value::as_str)?;
    let id = Uuid::parse_str(id).ok()?;
    let flat_maps = load_flat_maps(ctx.state, ctx.workspace_id).await.ok()?;
    let existing = flat_maps.object_metadata_maps.find_by_id(&id.to_string())?;

    Some(object_dto(existing, &flat_maps))
}

async fn create_one_object(ctx: &OperationContext<'_>) -> Result<Value, GraphQlError> {
    let input = input_argument(ctx.selection, ctx.variables);

    super::service::validate_create_object_input(&input)?;

    let applications = resolve_applications(ctx.state, ctx.workspace_id).await?;

    let transpilation = transpile_create_object(&input, &applications)?;

    let mut matrix = FlatEntityOperationsMatrix::default();

    add_to_create(&mut matrix, object_entity(&transpilation.entity));

    if let Some(name_field) = &transpilation.name_field {
        add_to_create(&mut matrix, field_entity(name_field));
    }

    run_migration(
        ctx,
        matrix,
        &applications.custom_universal_identifier,
        "Multiple validation errors occurred while creating object",
    )
    .await?;

    let flat_maps = load_flat_maps(ctx.state, ctx.workspace_id).await?;

    let created = flat_maps
        .object_metadata_maps
        .find_by_universal_identifier(&transpilation.entity.universal_identifier)
        .ok_or_else(|| {
            GraphQlError::internal("Created object metadata not found in recomputed cache")
        })?;

    let dto = object_dto(created, &flat_maps);
    publish_metadata_event(
        ctx,
        "objectMetadata",
        MetadataEventType::Created,
        &created.id.to_string(),
        None,
        Some(dto.clone()),
        None,
    )
    .await;

    Ok(dto)
}

async fn update_one_object(ctx: &OperationContext<'_>) -> Result<Value, GraphQlError> {
    let input = input_argument(ctx.selection, ctx.variables);
    let before = object_before(ctx, &input).await;
    let results = update_objects(ctx, vec![input]).await?;
    let updated = results
        .into_iter()
        .next()
        .ok_or_else(|| GraphQlError::internal("Could not retrieve updated object metadata dto"))?;

    publish_metadata_event(
        ctx,
        "objectMetadata",
        MetadataEventType::Updated,
        updated["id"].as_str().unwrap_or_default(),
        before,
        Some(updated.clone()),
        None,
    )
    .await;

    Ok(updated)
}

async fn update_many_objects(ctx: &OperationContext<'_>) -> Result<Value, GraphQlError> {
    let inputs = inputs_argument(ctx.selection, ctx.variables);

    if inputs.is_empty() {
        return Ok(Value::Array(Vec::new()));
    }

    let results = update_objects(ctx, inputs).await?;

    let events = results
        .iter()
        .map(|node| {
            MetadataBroadcastEvent::new(
                MetadataEventType::Updated,
                node["id"].as_str().unwrap_or_default(),
                json!({"after": node}),
            )
        })
        .collect();
    publish_metadata_events(ctx, "objectMetadata", events, None).await;

    Ok(Value::Array(results))
}

async fn update_objects(
    ctx: &OperationContext<'_>,
    inputs: Vec<Value>,
) -> Result<Vec<Value>, GraphQlError> {
    if inputs.len() > super::service::MAX_OBJECTS_PER_BATCH_UPDATE {
        return Err(GraphQlError::user_input(format!(
            "Cannot update more than {} objects in one batch",
            super::service::MAX_OBJECTS_PER_BATCH_UPDATE
        )));
    }

    let mut ids: Vec<String> = Vec::new();

    for input in &inputs {
        let id = require_update_id(input)?;

        if ids.contains(&id) {
            return Err(GraphQlError::user_input(
                "Cannot update the same object twice in one batch",
            ));
        }

        ids.push(id);
    }

    if inputs.len() > 1 {
        for input in &inputs {
            if let Some(update) = input.get("update").and_then(Value::as_object) {
                for property in super::service::NON_BATCHABLE_UPDATE_PROPERTIES {
                    if update.contains_key(*property) {
                        return Err(GraphQlError::user_input(format!(
                            "Cannot update {property} in a batch of several objects, send it one at a time"
                        )));
                    }
                }
            }
        }
    }

    let flat_maps = load_flat_maps(ctx.state, ctx.workspace_id).await?;

    let mut matrix = FlatEntityOperationsMatrix::default();

    for (input, id) in inputs.iter().zip(ids.iter()) {
        if let Some(update) = input.get("update").and_then(Value::as_object) {
            for prop in ["nameSingular", "namePlural"] {
                require_string_shape(update, prop)?;
            }
        }

        let existing =
            resolve_target_object(id, &flat_maps.object_metadata_maps).map_err(|_| {
                GraphQlError::not_found("Object to update not found")
                    .with_extensions(json!({ "subCode": "OBJECT_METADATA_NOT_FOUND" }))
            })?;

        let payload = super::service::normalize_update_object_payload(
            input.get("update").unwrap_or(&Value::Null),
        );

        let payload = translate_object_identifier_fields(payload, &existing, &flat_maps)?;

        let merged =
            super::service::merged_object_entity(&flat_object_universal(&existing), &payload);

        add_to_update(&mut matrix, object_entity(&merged));
    }

    let applications = resolve_applications(ctx.state, ctx.workspace_id).await?;

    let message = if ids.len() > 1 {
        "Multiple validation errors occurred while updating objects"
    } else {
        "Multiple validation errors occurred while updating object"
    };

    run_migration(
        ctx,
        matrix,
        &applications.custom_universal_identifier,
        message,
    )
    .await?;

    let flat_maps = load_flat_maps(ctx.state, ctx.workspace_id).await?;

    let mut results: Vec<Value> = Vec::new();

    for id in &ids {
        let Some(updated) = flat_maps.object_metadata_maps.find_by_id(id) else {
            return Err(GraphQlError::internal(
                "Object metadata disappeared after update",
            ));
        };

        results.push(object_dto(updated, &flat_maps));
    }

    Ok(results)
}

fn require_string_shape(object: &Map<String, Value>, prop: &str) -> Result<(), GraphQlError> {
    if let Some(value) = object.get(prop).and_then(Value::as_str) {
        if !valid_metadata_name_shape(value) {
            return Err(GraphQlError::user_input(format!(
                "{prop} has failed the name validation check"
            )));
        }
    }

    Ok(())
}

fn require_update_id(input: &Value) -> Result<String, GraphQlError> {
    let object = input
        .as_object()
        .ok_or_else(|| GraphQlError::validation("Object inputs must be objects"))?;

    let id = super::input::require_string(object, "id")?;

    require_uuid_like(&id)
}

pub fn require_uuid_like(value: &str) -> Result<String, GraphQlError> {
    Uuid::parse_str(value)
        .map(|parsed| parsed.to_string())
        .map_err(|_| GraphQlError::validation("id must be a valid UUID"))
}

async fn delete_one_object(ctx: &OperationContext<'_>) -> Result<Value, GraphQlError> {
    let input = input_argument(ctx.selection, ctx.variables);

    let id = require_update_id(&input)?;

    let flat_maps = load_flat_maps(ctx.state, ctx.workspace_id).await?;

    let existing = resolve_target_object(&id, &flat_maps.object_metadata_maps).map_err(|_| {
        GraphQlError::not_found("Object to delete not found")
            .with_extensions(json!({ "subCode": "OBJECT_METADATA_NOT_FOUND" }))
    })?;

    let mut matrix = FlatEntityOperationsMatrix::default();

    add_to_delete(
        &mut matrix,
        object_entity(&flat_object_universal(&existing)),
    );

    for field in flat_maps
        .field_metadata_maps
        .by_universal_identifier
        .values()
    {
        if field.object_metadata_id == existing.id
            || field
                .relation_target_object_metadata_universal_identifier
                .as_deref()
                == Some(existing.universal_identifier.as_str())
        {
            add_to_delete(&mut matrix, field_entity(&flat_field_universal(field)));
        }
    }

    for index in flat_maps
        .index_metadata_maps
        .by_universal_identifier
        .values()
    {
        if index.object_metadata_id == existing.id {
            add_to_delete(
                &mut matrix,
                UniversalFlatEntity::IndexMetadata(Box::new(flat_index_universal(index))),
            );
        }
    }

    let applications = resolve_applications(ctx.state, ctx.workspace_id).await?;

    run_migration(
        ctx,
        matrix,
        &applications.custom_universal_identifier,
        "Multiple validation errors occurred while deleting object",
    )
    .await?;

    let dto = object_dto(&existing, &flat_maps);
    publish_metadata_event(
        ctx,
        "objectMetadata",
        MetadataEventType::Deleted,
        &existing.id.to_string(),
        Some(dto.clone()),
        None,
        None,
    )
    .await;

    Ok(dto)
}

async fn create_one_field(ctx: &OperationContext<'_>) -> Result<Value, GraphQlError> {
    let input = input_argument(ctx.selection, ctx.variables);

    let applications = resolve_applications(ctx.state, ctx.workspace_id).await?;

    super::service::validate_create_field_input(&input)?;

    let flat_maps = load_flat_maps(ctx.state, ctx.workspace_id).await?;

    let CreateFieldTranspilation {
        field,
        inverse,
        indexes,
        options,
    } = transpile_create_field(&input, &flat_maps, &applications)?;

    let mut matrix = FlatEntityOperationsMatrix::default();

    add_to_create(&mut matrix, field_entity(&field));

    if let Some(inverse) = &inverse {
        add_to_create(&mut matrix, field_entity(inverse));
    }

    for index in &indexes {
        add_to_create(
            &mut matrix,
            UniversalFlatEntity::IndexMetadata(Box::new(index.clone())),
        );
    }

    if field.is_unique && !field.is_relation_or_morph() {
        let object_universal = flat_object_universal(
            flat_maps
                .object_metadata_maps
                .find_by_universal_identifier(&field.object_metadata_universal_identifier)
                .ok_or_else(|| {
                    GraphQlError::not_found("Provided object metadata id does not exist")
                        .with_extensions(json!({ "subCode": "OBJECT_METADATA_NOT_FOUND" }))
                })?,
        );

        let backing = super::service::build_unique_backing_index(&object_universal, &field);

        add_to_create(
            &mut matrix,
            UniversalFlatEntity::IndexMetadata(Box::new(backing)),
        );
    }

    for option in &options {
        add_to_create(
            &mut matrix,
            UniversalFlatEntity::FieldMetadataOption(Box::new(option.clone())),
        );
    }

    run_migration(
        ctx,
        matrix,
        &applications.custom_universal_identifier,
        "Multiple validation errors occurred while creating field",
    )
    .await?;

    let flat_maps = load_flat_maps(ctx.state, ctx.workspace_id).await?;

    let created = flat_maps
        .field_metadata_maps
        .find_by_universal_identifier(&field.universal_identifier)
        .ok_or_else(|| GraphQlError::internal("Failed to create field metadata"))?;

    let dto = field_dto(created, &flat_maps);
    publish_metadata_event(
        ctx,
        "fieldMetadata",
        MetadataEventType::Created,
        &created.id.to_string(),
        None,
        Some(dto.clone()),
        None,
    )
    .await;

    Ok(dto)
}

async fn update_one_field(ctx: &OperationContext<'_>) -> Result<Value, GraphQlError> {
    let input = input_argument(ctx.selection, ctx.variables);

    let id = require_update_id(&input)?;

    let payload =
        super::service::normalize_update_field_payload(input.get("update").unwrap_or(&Value::Null));

    if let Some(object) = payload.as_object() {
        require_string_shape(object, "name")?;
    }

    let flat_maps = load_flat_maps(ctx.state, ctx.workspace_id).await?;

    let existing = resolve_target_field(&id, &flat_maps.field_metadata_maps).map_err(|_| {
        super::errors::field_transpilation_failure(
            "FIELD_METADATA_NOT_FOUND",
            "Field metadata to update not found",
            "update",
            "Multiple validation errors occurred while updating field",
        )
    })?;

    let merged = super::service::merged_field_entity(&flat_field_universal(&existing), &payload);

    let mut matrix = FlatEntityOperationsMatrix::default();

    add_to_update(&mut matrix, field_entity(&merged));

    if payload.get("options").is_some() {
        for operation in option_operations_for_update(&merged, &flat_maps) {
            match operation {
                OptionOperation::Create(option) => {
                    matrix
                        .bucket_mut(MetadataName::FieldMetadataOption)
                        .to_create
                        .push(UniversalFlatEntity::FieldMetadataOption(Box::new(option)));
                }
                OptionOperation::Update(option) => {
                    matrix
                        .bucket_mut(MetadataName::FieldMetadataOption)
                        .to_update
                        .push(UniversalFlatEntity::FieldMetadataOption(Box::new(option)));
                }
                OptionOperation::Delete(option) => {
                    matrix
                        .bucket_mut(MetadataName::FieldMetadataOption)
                        .to_delete
                        .push(UniversalFlatEntity::FieldMetadataOption(Box::new(option)));
                }
            }
        }
    }

    let applications = resolve_applications(ctx.state, ctx.workspace_id).await?;

    if payload.get("isUnique").and_then(Value::as_bool) == Some(true)
        && !merged.is_relation_or_morph()
    {
        let already_backed = flat_maps
            .index_metadata_maps
            .by_universal_identifier
            .values()
            .any(|index| {
                index.is_system_side_effect
                    && index.is_unique
                    && backs_exactly(index, &merged.universal_identifier)
            });

        if !already_backed {
            let Some(object) = flat_maps
                .object_metadata_maps
                .find_by_universal_identifier(&merged.object_metadata_universal_identifier)
            else {
                return Err(GraphQlError::internal("Object metadata not found"));
            };

            let backing =
                super::service::build_unique_backing_index(&flat_object_universal(object), &merged);

            add_to_create(
                &mut matrix,
                UniversalFlatEntity::IndexMetadata(Box::new(backing)),
            );
        }
    }

    if payload.get("isUnique").and_then(Value::as_bool) == Some(false) {
        let stale: Vec<crate::metadata::flat::FlatIndexMetadata> = flat_maps
            .index_metadata_maps
            .by_universal_identifier
            .values()
            .filter(|index| {
                index.is_system_side_effect
                    && index.is_unique
                    && backs_exactly(index, &merged.universal_identifier)
            })
            .cloned()
            .collect();

        for index in stale {
            add_to_delete(
                &mut matrix,
                UniversalFlatEntity::IndexMetadata(Box::new(flat_index_universal(&index))),
            );
        }
    }

    run_migration(
        ctx,
        matrix,
        &applications.custom_universal_identifier,
        "Multiple validation errors occurred while updating field",
    )
    .await?;

    let flat_maps = load_flat_maps(ctx.state, ctx.workspace_id).await?;

    let updated = flat_maps
        .field_metadata_maps
        .find_by_universal_identifier(&merged.universal_identifier)
        .ok_or_else(|| GraphQlError::internal("Field metadata disappeared after update"))?;

    let dto = field_dto(updated, &flat_maps);
    publish_metadata_event(
        ctx,
        "fieldMetadata",
        MetadataEventType::Updated,
        &updated.id.to_string(),
        Some(field_dto(&existing, &flat_maps)),
        Some(dto.clone()),
        None,
    )
    .await;

    Ok(dto)
}

fn backs_exactly(
    index: &crate::metadata::flat::FlatIndexMetadata,
    field_universal_identifier: &str,
) -> bool {
    index.universal_flat_index_field_metadatas.len() == 1
        && index.universal_flat_index_field_metadatas[0]
            .sub_field_name
            .is_none()
        && index.universal_flat_index_field_metadatas[0].field_metadata_universal_identifier
            == field_universal_identifier
}

async fn delete_one_field(ctx: &OperationContext<'_>) -> Result<Value, GraphQlError> {
    let input = input_argument(ctx.selection, ctx.variables);

    let id = require_update_id(&input)?;

    let flat_maps = load_flat_maps(ctx.state, ctx.workspace_id).await?;

    let existing = resolve_target_field(&id, &flat_maps.field_metadata_maps).map_err(|_| {
        GraphQlError::not_found("Field to delete not found")
            .with_extensions(json!({ "subCode": "FIELD_METADATA_NOT_FOUND" }))
    })?;

    let universal = flat_field_universal(&existing);

    if existing.application_universal_identifier
        == crate::metadata::names::TWENTY_STANDARD_APPLICATION_UNIVERSAL_IDENTIFIER
        || existing.is_system
    {
        return Err(GraphQlError::forbidden(format!(
            "Cannot delete standard field \"{}\"",
            existing.name
        ))
        .with_extensions(json!({ "subCode": "FIELD_MUTATION_NOT_ALLOWED" })));
    }

    if existing.is_system_side_effect {
        return Err(GraphQlError::forbidden(format!(
            "Cannot delete system-managed field \"{}\"",
            existing.name
        ))
        .with_extensions(json!({ "subCode": "FIELD_MUTATION_NOT_ALLOWED" })));
    }

    let mut matrix = FlatEntityOperationsMatrix::default();

    add_to_delete(&mut matrix, field_entity(&universal));

    if let Some(target_identifier) = &existing.relation_target_field_metadata_universal_identifier {
        if let Some(inverse) = flat_maps
            .field_metadata_maps
            .find_by_universal_identifier(target_identifier)
        {
            add_to_delete(&mut matrix, field_entity(&flat_field_universal(inverse)));
        }
    }

    let applications = resolve_applications(ctx.state, ctx.workspace_id).await?;

    run_migration(
        ctx,
        matrix,
        &applications.custom_universal_identifier,
        "Multiple validation errors occurred while deleting field",
    )
    .await?;

    let dto = field_dto(&existing, &flat_maps);
    publish_metadata_event(
        ctx,
        "fieldMetadata",
        MetadataEventType::Deleted,
        &existing.id.to_string(),
        Some(dto.clone()),
        None,
        None,
    )
    .await;

    Ok(dto)
}

async fn create_one_index(ctx: &OperationContext<'_>) -> Result<Value, GraphQlError> {
    let input = input_argument(ctx.selection, ctx.variables);

    let index_input = input
        .get("index")
        .and_then(Value::as_object)
        .ok_or_else(|| {
            GraphQlError::validation("Field \"index\" of type \"CreateIndexInput!\" is required.")
        })?;

    let object_metadata_id = super::input::require_string(index_input, "objectMetadataId")?;
    let object_metadata_id = require_uuid_like(&object_metadata_id)?;

    let flat_maps = load_flat_maps(ctx.state, ctx.workspace_id).await?;

    let Some(object) = flat_maps
        .object_metadata_maps
        .find_by_id(&object_metadata_id)
    else {
        return Err(GraphQlError::not_found(format!(
            "Object metadata {object_metadata_id} not found"
        ))
        .with_extensions(json!({ "subCode": "INDEX_OBJECT_NOT_FOUND" })));
    };

    let fields = index_input
        .get("fields")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();

    if fields.is_empty() {
        return Err(
            GraphQlError::user_input("At least one field is required to create an index")
                .with_extensions(json!({ "subCode": "INDEX_FIELDS_REQUIRED" })),
        );
    }

    let index_type_raw = index_input
        .get("indexType")
        .and_then(Value::as_str)
        .unwrap_or("BTREE");

    let index_type = crate::metadata::flat::IndexType::parse(index_type_raw).ok_or_else(|| {
        GraphQlError::validation(format!(
            "Field \"indexType\" must be a valid IndexType, got {index_type_raw}"
        ))
    })?;

    let mut dedup_keys: Vec<String> = Vec::new();

    let mut index_field_entities: Vec<UniversalFlatIndexFieldMetadata> = Vec::new();

    let applications = resolve_applications(ctx.state, ctx.workspace_id).await?;

    for (order, entry) in fields.iter().enumerate() {
        let field_object = entry
            .as_object()
            .ok_or_else(|| GraphQlError::validation("Index fields must be objects"))?;

        let field_metadata_id = super::input::require_string(field_object, "fieldMetadataId")?;
        let field_metadata_id = require_uuid_like(&field_metadata_id)?;

        let sub_field_name = optional_string(field_object, "subFieldName")?;

        let dedup_key = format!(
            "{field_metadata_id}::{}",
            sub_field_name.clone().unwrap_or_default()
        );

        if dedup_keys.contains(&dedup_key) {
            return Err(
                GraphQlError::user_input("Duplicate field+sub-field in index field list")
                    .with_extensions(json!({ "subCode": "DUPLICATE_INDEX_FIELDS" })),
            );
        }

        dedup_keys.push(dedup_key);

        let Some(field) = flat_maps.field_metadata_maps.find_by_id(&field_metadata_id) else {
            return Err(GraphQlError::user_input(format!(
                "Field {field_metadata_id} not found on object {object_metadata_id}"
            ))
            .with_extensions(json!({ "subCode": "INDEX_FIELD_NOT_FOUND_ON_OBJECT" })));
        };

        if field.object_metadata_id.to_string() != object_metadata_id {
            return Err(GraphQlError::user_input(format!(
                "Field {} not found on object {object_metadata_id}",
                field.name
            ))
            .with_extensions(json!({ "subCode": "INDEX_FIELD_NOT_FOUND_ON_OBJECT" })));
        }

        let is_composite = matches!(
            field.field_type,
            FieldMetadataType::Address
                | FieldMetadataType::Currency
                | FieldMetadataType::Emails
                | FieldMetadataType::FullName
                | FieldMetadataType::Links
                | FieldMetadataType::Phones
        );

        if is_composite && sub_field_name.is_none() {
            return Err(GraphQlError::user_input(format!(
                "Composite field {} requires a sub-field selection",
                field.name
            ))
            .with_extensions(json!({ "subCode": "INDEX_NOT_SUPPORTED_FOR_COMPOSITE_FIELD" })));
        }

        if !is_composite && sub_field_name.is_some() {
            return Err(GraphQlError::user_input(format!(
                "Field {} is not composite — subFieldName must not be set",
                field.name
            ))
            .with_extensions(json!({ "subCode": "INDEX_NOT_SUPPORTED_FOR_COMPOSITE_FIELD" })));
        }

        if index_type == crate::metadata::flat::IndexType::Gin {
            if sub_field_name.is_some() {
                return Err(GraphQlError::user_input(format!(
                    "GIN index does not support composite sub-property {}.{}",
                    field.name,
                    sub_field_name.unwrap_or_default()
                ))
                .with_extensions(json!({ "subCode": "INDEX_TYPE_NOT_SUPPORTED_FOR_FIELD_TYPE" })));
            }

            if !super::service::GIN_COMPATIBLE_FIELD_TYPES.contains(&field.field_type.as_str()) {
                return Err(GraphQlError::user_input(format!(
                    "GIN index does not support field {} of type {}",
                    field.name,
                    field.field_type.as_str()
                ))
                .with_extensions(json!({ "subCode": "INDEX_TYPE_NOT_SUPPORTED_FOR_FIELD_TYPE" })));
            }
        }

        index_field_entities.push(UniversalFlatIndexFieldMetadata {
            order: order as i32,
            sub_field_name,
            created_at: chrono::Utc::now(),
            updated_at: chrono::Utc::now(),
            index_metadata_universal_identifier: String::new(),
            field_metadata_universal_identifier: field.universal_identifier.clone(),
        });
    }

    let custom_index_count = flat_maps
        .index_metadata_maps
        .by_universal_identifier
        .values()
        .filter(|index| index.object_metadata_id == object.id && !index.is_system_side_effect)
        .count();

    if custom_index_count >= super::service::MAX_CUSTOM_INDEXES_PER_OBJECT {
        return Err(GraphQlError::conflict(format!(
            "Custom index limit of {} reached for object {object_metadata_id}",
            super::service::MAX_CUSTOM_INDEXES_PER_OBJECT
        ))
        .with_extensions(json!({ "subCode": "CUSTOM_INDEX_LIMIT_REACHED" })));
    }

    let columns: Vec<String> = index_field_entities
        .iter()
        .filter_map(|entity| {
            flat_maps
                .field_metadata_maps
                .find_by_universal_identifier(&entity.field_metadata_universal_identifier)
                .map(|field| {
                    if let Some(sub_field) = &entity.sub_field_name {
                        crate::metadata::names::compute_composite_column_name(
                            &field.name,
                            sub_field,
                        )
                    } else if field.field_type.is_relation_or_morph() {
                        crate::metadata::names::compute_relation_join_column_name(&field.name)
                    } else {
                        field.name.clone()
                    }
                })
        })
        .collect();

    let universal_identifier = Uuid::new_v4().to_string();

    for entity in &mut index_field_entities {
        entity.index_metadata_universal_identifier = universal_identifier.clone();
    }

    let now = chrono::Utc::now();

    let index = UniversalFlatIndexMetadata {
        universal_identifier: universal_identifier.clone(),
        application_universal_identifier: applications.custom_universal_identifier.clone(),
        name: super::service::index_name_for_columns(
            &flat_object_universal(object),
            &object.application_universal_identifier,
            &columns,
            false,
            None,
        ),
        object_metadata_universal_identifier: object.universal_identifier.clone(),
        is_unique: false,
        index_where_clause: None,
        index_type,
        is_system_side_effect: false,
        created_at: now,
        updated_at: now,
        universal_flat_index_field_metadatas: index_field_entities,
    };

    let mut matrix = FlatEntityOperationsMatrix::default();

    add_to_create(
        &mut matrix,
        UniversalFlatEntity::IndexMetadata(Box::new(index)),
    );

    run_migration(
        ctx,
        matrix,
        &applications.custom_universal_identifier,
        "Validation errors occurred while creating index",
    )
    .await?;

    let flat_maps = load_flat_maps(ctx.state, ctx.workspace_id).await?;

    let created = flat_maps
        .index_metadata_maps
        .find_by_universal_identifier(&universal_identifier)
        .ok_or_else(|| GraphQlError::internal("Created index metadata not found"))?;

    let dto = index_dto(created);
    publish_metadata_event(
        ctx,
        "index",
        MetadataEventType::Created,
        &created.id.to_string(),
        None,
        Some(dto.clone()),
        None,
    )
    .await;

    Ok(dto)
}

async fn delete_one_index(ctx: &OperationContext<'_>) -> Result<Value, GraphQlError> {
    let input = input_argument(ctx.selection, ctx.variables);

    let id = require_update_id(&input)?;

    let flat_maps = load_flat_maps(ctx.state, ctx.workspace_id).await?;

    let Some(index) = flat_maps.index_metadata_maps.find_by_id(&id) else {
        return Err(GraphQlError::not_found(format!("Index {id} not found"))
            .with_extensions(json!({ "subCode": "INDEX_NOT_FOUND" })));
    };

    if index.is_system_side_effect {
        return Err(GraphQlError::forbidden(format!(
            "Index {id} is a system index and cannot be deleted"
        ))
        .with_extensions(json!({ "subCode": "CANNOT_DELETE_SYSTEM_INDEX" })));
    }

    let mut matrix = FlatEntityOperationsMatrix::default();

    add_to_delete(
        &mut matrix,
        UniversalFlatEntity::IndexMetadata(Box::new(flat_index_universal(index))),
    );

    let applications = resolve_applications(ctx.state, ctx.workspace_id).await?;

    run_migration(
        ctx,
        matrix,
        &applications.custom_universal_identifier,
        "Validation errors occurred while deleting index",
    )
    .await?;

    let dto = index_dto(index);
    publish_metadata_event(
        ctx,
        "index",
        MetadataEventType::Deleted,
        &index.id.to_string(),
        Some(dto.clone()),
        None,
        None,
    )
    .await;

    Ok(dto)
}

pub const PUBLIC_WORKSPACE_DATA_FIELD: &str = "getPublicWorkspaceDataByDomain";
pub const SIGN_IN_FIELD: &str = "signIn";
pub const GET_AUTH_TOKENS_FROM_LOGIN_TOKEN_FIELD: &str = "getAuthTokensFromLoginToken";
pub const CHECK_USER_EXISTS_FIELD: &str = "checkUserExists";
pub const GET_LOGIN_TOKEN_FROM_CREDENTIALS_FIELD: &str = "getLoginTokenFromCredentials";
pub const TRACK_ANALYTICS_FIELD: &str = "trackAnalytics";
pub const CHECK_WORKSPACE_INVITE_HASH_IS_VALID_FIELD: &str = "checkWorkspaceInviteHashIsValid";
pub const FIND_WORKSPACE_FROM_INVITE_HASH_FIELD: &str = "findWorkspaceFromInviteHash";
pub const SIGN_OUT_FIELD: &str = "signOut";
pub const RENEW_TOKEN_FIELD: &str = "renewToken";
pub const SIGN_UP_FIELD: &str = "signUp";
pub const SIGN_UP_IN_WORKSPACE_FIELD: &str = "signUpInWorkspace";
pub const EMAIL_PASSWORD_RESET_LINK_FIELD: &str = "emailPasswordResetLink";
pub const VALIDATE_PASSWORD_RESET_TOKEN_FIELD: &str = "validatePasswordResetToken";
pub const UPDATE_PASSWORD_VIA_RESET_TOKEN_FIELD: &str = "updatePasswordViaResetToken";
pub const RESEND_EMAIL_VERIFICATION_TOKEN_FIELD: &str = "resendEmailVerificationToken";
pub const VERIFY_EMAIL_AND_GET_LOGIN_TOKEN_FIELD: &str = "verifyEmailAndGetLoginToken";
const MIN_INVITE_HASH_LENGTH: usize = 10;

pub const PUBLIC_AUTH_ROOT_FIELDS: &[&str] = &[
    CHECK_USER_EXISTS_FIELD,
    CHECK_WORKSPACE_INVITE_HASH_IS_VALID_FIELD,
    EMAIL_PASSWORD_RESET_LINK_FIELD,
    FIND_WORKSPACE_FROM_INVITE_HASH_FIELD,
    GET_AUTH_TOKENS_FROM_LOGIN_TOKEN_FIELD,
    "getAuthTokensFromOTP",
    "getAuthTokensFromSSOExchangeToken",
    "getAuthTokensFromTwoFactorAuthenticationRecoveryCode",
    "getAuthorizationUrlForSSO",
    "initiateOTPProvisioning",
    GET_LOGIN_TOKEN_FROM_CREDENTIALS_FIELD,
    RENEW_TOKEN_FIELD,
    RESEND_EMAIL_VERIFICATION_TOKEN_FIELD,
    SIGN_IN_FIELD,
    SIGN_OUT_FIELD,
    SIGN_UP_FIELD,
    SIGN_UP_IN_WORKSPACE_FIELD,
    UPDATE_PASSWORD_VIA_RESET_TOKEN_FIELD,
    VALIDATE_PASSWORD_RESET_TOKEN_FIELD,
    VERIFY_EMAIL_AND_GET_LOGIN_TOKEN_FIELD,
    "verifyEmailAndGetWorkspaceAgnosticToken",
];

pub fn is_public_metadata_root_field(name: &str) -> bool {
    PUBLIC_AUTH_ROOT_FIELDS.contains(&name)
        || matches!(name, PUBLIC_WORKSPACE_DATA_FIELD | TRACK_ANALYTICS_FIELD)
}

pub async fn dispatch_public(
    state: &AppState,
    selection: &FieldSelection,
    variables: &Value,
) -> ResponsePayload {
    let result = match selection.name.as_str() {
        PUBLIC_WORKSPACE_DATA_FIELD => public_workspace_data(state, selection, variables).await,
        SIGN_IN_FIELD => sign_in(state, selection, variables).await,
        GET_AUTH_TOKENS_FROM_LOGIN_TOKEN_FIELD => {
            get_auth_tokens_from_login_token(state, selection, variables).await
        }
        "getAuthTokensFromSSOExchangeToken" => {
            get_auth_tokens_from_sso_exchange_token_root(state, selection, variables).await
        }
        "getAuthTokensFromOTP" => get_auth_tokens_from_otp_root(state, selection, variables).await,
        "getAuthTokensFromTwoFactorAuthenticationRecoveryCode" => {
            get_auth_tokens_from_two_factor_authentication_recovery_code_root(
                state, selection, variables,
            )
            .await
        }
        "initiateOTPProvisioning" => {
            initiate_otp_provisioning_root(state, selection, variables).await
        }
        CHECK_USER_EXISTS_FIELD => check_user_exists(state, selection, variables).await,
        GET_LOGIN_TOKEN_FROM_CREDENTIALS_FIELD => {
            get_login_token_from_credentials(state, selection, variables).await
        }
        TRACK_ANALYTICS_FIELD => track_analytics(state, selection, variables).await,
        CHECK_WORKSPACE_INVITE_HASH_IS_VALID_FIELD => {
            check_workspace_invite_hash_is_valid(state, selection, variables).await
        }
        FIND_WORKSPACE_FROM_INVITE_HASH_FIELD => {
            find_workspace_from_invite_hash(state, selection, variables).await
        }
        SIGN_OUT_FIELD => sign_out(state, selection, variables).await,
        RENEW_TOKEN_FIELD => renew_token(state, selection, variables).await,
        SIGN_UP_FIELD => sign_up(state, selection, variables).await,
        SIGN_UP_IN_WORKSPACE_FIELD => sign_up_in_workspace(selection, variables),
        EMAIL_PASSWORD_RESET_LINK_FIELD => {
            email_password_reset_link(state, selection, variables).await
        }
        VALIDATE_PASSWORD_RESET_TOKEN_FIELD => {
            validate_password_reset_token(state, selection, variables).await
        }
        UPDATE_PASSWORD_VIA_RESET_TOKEN_FIELD => {
            update_password_via_reset_token(state, selection, variables).await
        }
        RESEND_EMAIL_VERIFICATION_TOKEN_FIELD => {
            resend_email_verification_token(state, selection, variables).await
        }
        VERIFY_EMAIL_AND_GET_LOGIN_TOKEN_FIELD => {
            verify_email_and_get_login_token(state, selection, variables).await
        }
        _ => {
            let mut payload = ResponsePayload::errors(vec![auth_graphql_error(
                &AuthError::missing_authentication_token(),
            )]);

            payload.data = Some(Value::Null);

            return payload;
        }
    };

    match result {
        Ok(node) => ResponsePayload::data(json!({
            selection.response_key(): project(&node, &selection.selection)
        })),
        Err(error) => ResponsePayload::errors(vec![error]),
    }
}

fn origin_hostname(origin: &str) -> Option<String> {
    let authority = origin
        .trim()
        .split("://")
        .nth(1)
        .unwrap_or(origin.trim())
        .split(['/', '?', '#'])
        .next()
        .unwrap_or("");
    let authority = authority.rsplit('@').next().unwrap_or(authority);
    let hostname = match authority.split_once(':') {
        Some((host, port)) if port.chars().all(|character| character.is_ascii_digit()) => host,
        _ => authority,
    };
    let hostname = hostname.trim_matches(|character| character == '[' || character == ']');
    if hostname.is_empty() {
        return None;
    }
    Some(hostname.to_lowercase())
}

pub fn workspace_labels_from_origin(origin: &str) -> (Option<String>, Option<String>) {
    let Some(hostname) = origin_hostname(origin) else {
        return (None, None);
    };
    if hostname == "localhost" || hostname.parse::<std::net::IpAddr>().is_ok() {
        return (None, None);
    }
    let Some((first_label, _)) = hostname.split_once('.') else {
        return (None, None);
    };
    if first_label.starts_with("ws-") {
        (Some(first_label.to_string()), None)
    } else {
        (None, Some(hostname))
    }
}

async fn public_workspace_data(
    state: &AppState,
    selection: &FieldSelection,
    variables: &Value,
) -> Result<Value, GraphQlError> {
    let origin = variables
        .get("origin")
        .and_then(Value::as_str)
        .or_else(|| selection.argument("origin").and_then(Value::as_str))
        .unwrap_or_default();
    let (subdomain, custom_domain) = workspace_labels_from_origin(origin);
    let row = if subdomain.is_some() || custom_domain.is_some() {
        sqlx::query_as::<_, (Uuid, String, Option<Uuid>)>(
            "SELECT id, \"displayName\", \"logoFileId\" FROM core.\"workspace\" \
             WHERE subdomain = $1 OR \"customDomain\" = $2 LIMIT 1",
        )
        .bind(&subdomain)
        .bind(&custom_domain)
        .fetch_optional(&state.core_pool)
        .await
        .map_err(|error| GraphQlError::internal(error.to_string()))?
    } else {
        sqlx::query_as::<_, (Uuid, String, Option<Uuid>)>(
            "SELECT id, \"displayName\", \"logoFileId\" FROM core.\"workspace\" \
             ORDER BY \"createdAt\" DESC LIMIT 1",
        )
        .fetch_optional(&state.core_pool)
        .await
        .map_err(|error| GraphQlError::internal(error.to_string()))?
    };
    let (workspace_id, display_name, logo_file_id) =
        row.ok_or_else(|| GraphQlError::not_found("Workspace not found"))?;
    let logo = match logo_file_id {
        Some(file_id) => {
            let signer = FileUrlSigner::new(
                state.jwt.clone(),
                state.config.server_url.clone(),
                state.config.file_token_expires_in_secs,
            );
            signer
                .signed_url(file_id, workspace_id)
                .await
                .map_err(|error| auth_graphql_error(&error))?
        }
        None => String::new(),
    };
    Ok(json!({
        "__typename": "PublicWorkspaceData",
        "id": workspace_id,
        "displayName": display_name,
        "logo": logo,
    }))
}

fn public_argument_text(
    selection: &FieldSelection,
    variables: &Value,
    name: &str,
) -> Option<String> {
    variables
        .get(name)
        .and_then(Value::as_str)
        .or_else(|| selection.argument(name).and_then(Value::as_str))
        .map(str::to_string)
}

async fn delete_two_factor_authentication_method_root(
    ctx: &OperationContext<'_>,
) -> Result<Value, GraphQlError> {
    let method_id = argument_value(ctx, "twoFactorAuthenticationMethodId");
    let Some(method_id) = method_id.as_str() else {
        return Err(GraphQlError::validation(
            "Field \"deleteTwoFactorAuthenticationMethod\" argument \
             \"twoFactorAuthenticationMethodId\" of type \"UUID!\" is required, but it was not \
             provided.",
        ));
    };
    let Ok(method_id) = Uuid::parse_str(method_id) else {
        return Err(GraphQlError::internal(format!(
            "invalid input syntax for type uuid: \"{method_id}\""
        ))
        .with_user_friendly_message("An error occurred."));
    };
    let auth = ctx.auth.ok_or_else(missing_token_refusal)?;
    let user_id = auth
        .user_id
        .ok_or_else(|| auth_graphql_error(&AuthError::unauthenticated("Token invalid.")))?;
    let workspace_id = crate::auth::api_keys::workspace_id_from(auth)
        .map_err(|error| auth_graphql_error(&error))?;

    crate::auth::two_factor::delete_method(ctx.state, user_id, workspace_id, method_id)
        .await
        .map_err(|error| auth_graphql_error(&error))?;

    Ok(json!({ "success": true }))
}

async fn revoke_api_key_root(ctx: &OperationContext<'_>) -> Result<Value, GraphQlError> {
    // Required-field shape first: the reference answers the omitted `id` with the validator's own
    // text identically for a bearer call and an anonymous one, so no credential check can precede
    // it. The credential check precedes the uuid cast, which is what the anonymous `not-a-uuid`
    // leg measures.
    let input = input_argument(ctx.selection, ctx.variables);
    if input.get("id").and_then(Value::as_str).is_none() {
        return Err(GraphQlError::validation(
            "Field \"RevokeApiKeyInput.id\" of required type \"UUID!\" was not provided.",
        ));
    }
    let auth = ctx.auth.ok_or_else(missing_token_refusal)?;
    let workspace_id = crate::auth::api_keys::workspace_id_from(auth)
        .map_err(|error| auth_graphql_error(&error))?;
    let raw_id = input
        .get("id")
        .and_then(Value::as_str)
        .expect("the required id was checked above");
    let Ok(id) = Uuid::parse_str(raw_id) else {
        return Err(GraphQlError::internal(format!(
            "invalid input syntax for type uuid: \"{raw_id}\""
        ))
        .with_user_friendly_message("An error occurred."));
    };

    match crate::auth::api_keys::revoke_api_key(ctx.state, workspace_id, id).await {
        Ok(row) => Ok(crate::auth::api_keys::api_key_json(&row)),
        // An id owning no row answers `{"data":{"revokeApiKey":null}}` with no error frame at all,
        // so the lookup's not-found collapses to the null node instead of an envelope the nullable
        // `ApiKey` root would only wrap again.
        Err(error) if error.code == "API_KEY_NOT_FOUND" => Ok(Value::Null),
        Err(error) => Err(auth_graphql_error(&error)),
    }
}

async fn generate_api_key_token_root(ctx: &OperationContext<'_>) -> Result<Value, GraphQlError> {
    let auth = ctx.auth.ok_or_else(missing_token_refusal)?;
    let workspace_id = crate::auth::api_keys::workspace_id_from(auth)
        .map_err(|error| auth_graphql_error(&error))?;
    let raw_id = argument_value(ctx, "apiKeyId");
    let Some(raw_id) = raw_id.as_str() else {
        return Err(GraphQlError::validation(
            "Field \"generateApiKeyToken\" argument \"apiKeyId\" of type \"UUID!\" is required, \
             but it was not provided.",
        ));
    };
    let Ok(api_key_id) = Uuid::parse_str(raw_id) else {
        return Err(GraphQlError::user_input("apiKeyId must be a UUID")
            .with_user_friendly_message("An error occurred."));
    };
    // Measured precedence: a key the workspace does not own is refused before the reference looks at
    // `expiresAt` (`legs-reference-arg-errors.txt`, LEG expires-at-not-a-date answers the not-found
    // frame), so an unparseable date is carried as `None` through the minting validation and only
    // refused once the key itself is good. The REST route parses first; the metadata plane does not.
    let raw_expires_at = argument_value(ctx, "expiresAt");
    let parsed_expires_at = raw_expires_at
        .as_str()
        .and_then(|raw| DateTime::parse_from_rfc3339(raw).ok())
        .map(|at| at.with_timezone(&Utc));
    let expires_at_refused = raw_expires_at
        .as_str()
        .is_some_and(|_| parsed_expires_at.is_none());

    match crate::auth::api_keys::generate_api_key_token(
        ctx.state,
        workspace_id,
        api_key_id,
        parsed_expires_at,
    )
    .await
    {
        Ok(_) if expires_at_refused => Err(GraphQlError::user_input(
            "expiresAt must be an ISO 8601 date",
        )),
        Ok(token) => Ok(json!({ "token": token })),
        // The reference carries the lookup's own sentence as an internal error with its generic
        // descriptor, not the auth layer's 404 category.
        Err(error) if error.code == "API_KEY_NOT_FOUND" => {
            Err(GraphQlError::internal(error.messages.join(", "))
                .with_user_friendly_message("API key not found."))
        }
        Err(error) => Err(auth_graphql_error(&error)),
    }
}

/// The REST route refuses provisioning while an enrollment is reserved for a redeemed recovery code,
/// on both sides of the write (`auth/two_factor.rs:1631`, `:1635`). That predicate is module-private
/// and `auth/**` belongs to another lane, so the metadata arm carries the same two existence checks:
/// an arm without it is a bypass that lets a password holder overwrite the authenticator issued with
/// the recovery code, which is the thing the reservation exists to prevent.
async fn enrollment_reserved_for_recovery(
    state: &AppState,
    user_id: Uuid,
    workspace_id: Uuid,
) -> bool {
    let Ok(user_workspace_id) =
        crate::auth::tokens::user_workspace_id(state, &user_id, &workspace_id).await
    else {
        return false;
    };

    let reserved: Option<(bool,)> = sqlx::query_as(
        "SELECT NOT EXISTS(SELECT 1 FROM core.\"twoFactorAuthenticationMethod\" \
         WHERE \"userWorkspaceId\" = $1 AND status = 'VERIFIED' AND \"deletedAt\" IS NULL) \
         AND EXISTS(SELECT 1 FROM core.\"appToken\" at \
         WHERE at.\"userId\" = $2 AND at.\"workspaceId\" = $3 \
         AND at.type = 'TWO_FACTOR_AUTHENTICATION_RECOVERY_CODE' \
         AND at.\"deletedAt\" IS NOT NULL AND at.\"revokedAt\" IS NULL \
         AND at.\"createdAt\" >= (SELECT \"createdAt\" FROM core.\"userWorkspace\" WHERE id = $1))",
    )
    .bind(user_workspace_id)
    .bind(user_id)
    .bind(workspace_id)
    .fetch_optional(&state.core_pool)
    .await
    .unwrap_or(None);

    reserved.is_some_and(|(reserved,)| reserved)
}

fn recovery_enrollment_refusal() -> GraphQlError {
    auth_graphql_error(&AuthError::new(
        403,
        "RECOVERY_ENROLLMENT_RESTRICTED",
        "Enrollment after a recovery must use the authenticator issued with the recovery code",
    ))
}

/// The REST provision route refuses an impersonation login token before it binds anything else
/// (`auth/two_factor.rs:1602`). The auth module keeps that message in a private const and `auth/**`
/// belongs to another lane, so the carrier carries the same literal.
const IMPERSONATION_LOGIN_TOKEN_MESSAGE: &str =
    "This operation cannot be performed with an impersonation login token";

async fn initiate_otp_provisioning_for_authenticated_user_root(
    ctx: &OperationContext<'_>,
) -> Result<Value, GraphQlError> {
    // Two distinct refusals, both the REST route's: no credential at all answers the reference's
    // `Missing authentication token` (`legs-reference-arg-errors-root4.txt`, LEG anonymous-valid),
    // and a credential that names no user answers `Token invalid.` (`auth/two_factor.rs:1588`). Only
    // the first is measurable against the reference, because minting a valid userless token means
    // writing a credential into it.
    let auth = ctx.auth.ok_or_else(missing_token_refusal)?;
    let user_id = auth
        .user_id
        .ok_or_else(|| auth_graphql_error(&AuthError::unauthenticated("Token invalid.")))?;
    let workspace_id = crate::auth::api_keys::workspace_id_from(auth)
        .map_err(|error| auth_graphql_error(&error))?;

    if enrollment_reserved_for_recovery(ctx.state, user_id, workspace_id).await {
        return Err(recovery_enrollment_refusal());
    }

    let email: Option<(String,)> =
        sqlx::query_as("SELECT email::text FROM core.\"user\" WHERE id = $1")
            .bind(user_id)
            .fetch_optional(&ctx.state.core_pool)
            .await
            .map_err(|error| auth_graphql_error(&AuthError::internal(error.to_string())))?;

    let (email,) =
        email.ok_or_else(|| auth_graphql_error(&AuthError::user_not_found("User not found")))?;

    let uri =
        crate::auth::two_factor::initiate_provisioning(ctx.state, user_id, &email, workspace_id)
            .await
            .map_err(|error| auth_graphql_error(&error))?;

    // The route re-checks after the write to catch a recovery issued concurrently
    // (`auth/two_factor.rs:1635`), so the arm does too and the two planes refuse the same calls.
    if enrollment_reserved_for_recovery(ctx.state, user_id, workspace_id).await {
        return Err(recovery_enrollment_refusal());
    }

    Ok(json!({
        "__typename": "InitiateTwoFactorAuthenticationProvisioning",
        "uri": uri
    }))
}

/// The port's own count predicate (`auth/two_factor.rs:933`), which this arm is the only product caller
/// of, so the metadata arm delegates rather than re-writing it: a token counts only while it is
/// undeleted, unredeemed, and issued against the user's currently VERIFIED method — and a user with no
/// VERIFIED method counts zero regardless of how many tokens exist.
async fn two_factor_authentication_backup_code_status_root(
    ctx: &OperationContext<'_>,
) -> Result<Value, GraphQlError> {
    let auth = ctx.auth.ok_or_else(missing_token_refusal)?;
    let user_id = auth
        .user_id
        .ok_or_else(|| auth_graphql_error(&AuthError::unauthenticated("Token invalid.")))?;
    let workspace_id = crate::auth::api_keys::workspace_id_from(auth)
        .map_err(|error| auth_graphql_error(&error))?;

    let remaining =
        crate::auth::two_factor::remaining_backup_code_count(ctx.state, user_id, workspace_id)
            .await
            .map_err(|error| auth_graphql_error(&error))?;

    Ok(json!({
        "__typename": "TwoFactorAuthenticationBackupCodeStatus",
        "remainingBackupCodeCount": remaining,
    }))
}

/// The metadata carrier for `deleteWorkspaceInvitation`. The REST route and this root share
/// `auth/account_tokens.rs:1581`, which already answers exactly `success`/`error` and scopes the
/// delete by `workspaceId`, so the arm only reproduces the frames the reference answers before the
/// service runs: the required-argument sentence, the credential refusal, and the database's own
/// uuid rejection.
///
/// The credential check sits before the uuid parse on purpose. Both orders agree on every frame
/// measured in `rust/parity/metadata-stub-arms-2026-12-05/legs-reference-arg-errors-root7.txt`
/// (that file probes a malformed id only while authenticated), and refusing first is the one that
/// cannot leak a column type to a caller with no token.
async fn delete_workspace_invitation_root(
    ctx: &OperationContext<'_>,
) -> Result<Value, GraphQlError> {
    let app_token_id = argument_value(ctx, "appTokenId");
    let Some(app_token_id) = app_token_id.as_str() else {
        return Err(GraphQlError::validation(
            "Field \"deleteWorkspaceInvitation\" argument \"appTokenId\" of type \"String!\" is \
             required, but it was not provided.",
        ));
    };
    let auth = ctx.auth.ok_or_else(missing_token_refusal)?;
    let Ok(app_token_id) = Uuid::parse_str(app_token_id) else {
        return Err(GraphQlError::internal(format!(
            "invalid input syntax for type uuid: \"{app_token_id}\""
        ))
        .with_user_friendly_message("An error occurred."));
    };
    let axum::Json(payload) = crate::auth::account_tokens::delete_workspace_invitation(
        axum::extract::State(ctx.state.clone()),
        auth.clone(),
        axum::Json(crate::auth::account_tokens::AppTokenIdInput { app_token_id }),
    )
    .await
    .map_err(|error| auth_graphql_error(&error))?;

    Ok(payload)
}

/// The metadata carrier for `createApiKey`. It resolves through the helper the REST route already uses
/// (`auth/routes.rs:184` → `auth/api_keys.rs:193`), so the arm contributes only the frames the reference
/// answers before that helper runs: the input shape, then the credential guard, then the role lookup.
///
/// A `roleId` that is not a uuid is refused with the service's own role-not-found message rather than a
/// cast sentence, because the reference answers the same `NOT_FOUND`/`ENTITY_NOT_FOUND` pair for a word
/// and for a uuid that owns no row (`legs-reference-arg-errors-root8.txt`, LEG role-id-not-a-uuid beside
/// LEG empty-name-random-role) — the lookup rejects both, so the port's equivalent lookup answer is the
/// faithful one.
async fn create_api_key_root(ctx: &OperationContext<'_>) -> Result<Value, GraphQlError> {
    let input_given =
        ctx.selection.argument("input").is_some() || ctx.variables.get("input").is_some();
    if !input_given {
        return Err(GraphQlError::validation(
            "Field \"createApiKey\" argument \"input\" of type \"CreateApiKeyInput!\" is required, \
             but it was not provided.",
        ));
    }
    let input = input_argument(ctx.selection, ctx.variables);
    for (field, type_ref) in [
        ("name", "String!"),
        ("expiresAt", "String!"),
        ("roleId", "UUID!"),
    ] {
        if input.get(field).is_none() {
            return Err(GraphQlError::validation(format!(
                "Field \"CreateApiKeyInput.{field}\" of required type \"{type_ref}\" was not \
                 provided."
            )));
        }
    }
    let auth = ctx.auth.ok_or_else(missing_token_refusal)?;
    let workspace_id = crate::auth::api_keys::workspace_id_from(auth)
        .map_err(|error| auth_graphql_error(&error))?;
    let role_id = match input.get("roleId").and_then(Value::as_str) {
        Some(raw) => Uuid::parse_str(raw).map_err(|_| role_lookup_error()),
        None => Err(role_lookup_error()),
    }?;

    let created = crate::auth::api_keys::create_api_key(
        ctx.state,
        workspace_id,
        crate::auth::api_keys::CreateApiKeyInput {
            name: input
                .get("name")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_string(),
            expires_at: input
                .get("expiresAt")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_string(),
            revoked_at: input
                .get("revokedAt")
                .and_then(Value::as_str)
                .map(str::to_string),
            role_id,
        },
    )
    .await
    .map_err(|error| {
        if missing_role_failure(&error) {
            return role_lookup_error();
        }

        auth_graphql_error(&error)
    })?;

    Ok(json!({
        "__typename": "ApiKey",
        "id": created.id,
        "name": created.name,
        "expiresAt": created.expires_at.to_rfc3339(),
    }))
}

fn missing_role_failure(error: &AuthError) -> bool {
    error.code == "INVALID_INPUT"
        && error
            .messages
            .iter()
            .any(|message| message == "Role not found in this workspace")
}

fn role_lookup_error() -> GraphQlError {
    // The reference's api-key plane refuses an unresolvable role with this frame for both a word in the
    // uuid slot and a uuid owning no row (legs-reference-arg-errors-root8.txt, LEG role-id-not-a-uuid and
    // LEG empty-name-random-role), which is not the sentence the auth helper raises.
    GraphQlError::not_found("Could not find flat entity in maps")
        .with_sub_code("ENTITY_NOT_FOUND")
        .with_user_friendly_message("An error occurred.")
}

fn with_invitation_typenames(mut node: Value) -> Value {
    let Some(object) = node.as_object_mut() else {
        return node;
    };

    object.insert("__typename".to_string(), json!("SendInvitations"));

    if let Some(rows) = object.get_mut("result").and_then(Value::as_array_mut) {
        for row in rows {
            if let Some(member) = row.as_object_mut() {
                member.insert("__typename".to_string(), json!("WorkspaceInvitation"));
            }
        }
    }

    node
}

async fn send_invitations_root(ctx: &OperationContext<'_>) -> Result<Value, GraphQlError> {
    let emails = argument_value(ctx, "emails");
    let Some(addresses) = emails.as_array() else {
        return Err(GraphQlError::validation(
            "Field \"sendInvitations\" argument \"emails\" of type \"[String!]!\" is required, \
             but it was not provided.",
        ));
    };
    let role_id = argument_value(ctx, "roleId")
        .as_str()
        .map(|raw| {
            Uuid::parse_str(raw).map_err(|_| {
                GraphQlError::user_input("roleId must be a UUID")
                    .with_user_friendly_message("An error occurred.")
            })
        })
        .transpose()?;
    let auth = ctx.auth.ok_or_else(missing_token_refusal)?;
    let axum::Json(payload) = crate::auth::account_tokens::send_invitations(
        axum::extract::State(ctx.state.clone()),
        auth.clone(),
        axum::Json(crate::auth::account_tokens::SendInvitationsInput {
            emails: addresses
                .iter()
                .filter_map(Value::as_str)
                .map(str::to_string)
                .collect(),
            role_id,
        }),
    )
    .await
    .map_err(|error| {
        // The reference answers the invitation plane's own role refusal, which is not the sentence the
        // auth helper produces: `NOT_FOUND`/`ROLE_NOT_FOUND` "Role not found", friendly text "Role not
        // found.". Only the missing-row case is re-framed — a role that exists but cannot be assigned
        // keeps the helper's answer, because that branch cannot be probed without inviting somebody.
        if missing_role_failure(&error) {
            return GraphQlError::not_found("Role not found")
                .with_sub_code("ROLE_NOT_FOUND")
                .with_user_friendly_message("Role not found.");
        }

        auth_graphql_error(&error)
    })?;

    Ok(with_invitation_typenames(payload))
}

async fn resend_workspace_invitation_root(
    ctx: &OperationContext<'_>,
) -> Result<Value, GraphQlError> {
    let app_token_id = argument_value(ctx, "appTokenId");
    let Some(app_token_id) = app_token_id.as_str() else {
        return Err(GraphQlError::validation(
            "Field \"resendWorkspaceInvitation\" argument \"appTokenId\" of type \"String!\" is \
             required, but it was not provided.",
        ));
    };
    let Ok(app_token_id) = Uuid::parse_str(app_token_id) else {
        return Err(GraphQlError::internal(format!(
            "invalid input syntax for type uuid: \"{app_token_id}\""
        ))
        .with_user_friendly_message("An error occurred."));
    };
    let auth = ctx.auth.ok_or_else(missing_token_refusal)?;
    let axum::Json(payload) = crate::auth::account_tokens::resend_workspace_invitation(
        axum::extract::State(ctx.state.clone()),
        auth.clone(),
        axum::Json(crate::auth::account_tokens::AppTokenIdInput { app_token_id }),
    )
    .await
    .map_err(|error| auth_graphql_error(&error))?;
    Ok(payload)
}

fn auth_friendly_message(code: &str) -> &'static str {
    match code {
        "INVALID_INVITATION" => "There is an issue with your invitation. Please try again.",
        "USER_NOT_FOUND" => "User not found.",
        "USER_WORKSPACE_NOT_FOUND" => "User workspace not found.",
        "EMAIL_NOT_VERIFIED" => "Email is not verified.",
        "WORKSPACE_NOT_FOUND" => "Workspace not found.",
        "WORKSPACE_SUSPENDED" => "This workspace is suspended. Choose a plan to reactivate it.",
        "APPLICATION_NOT_FOUND" => "Application not found.",
        "INVALID_INPUT" => "Invalid input provided.",
        "FORBIDDEN_EXCEPTION" | "IDENTITY_ASSERTION_REQUIRED" => {
            "You do not have permission to perform this action."
        }
        "INSUFFICIENT_SCOPES" => "Insufficient permissions.",
        "UNAUTHENTICATED"
        | "SESSION_SUPERSEDED"
        | "APPLICATION_REFRESH_TOKEN_INVALID_OR_EXPIRED" => {
            AUTHENTICATION_REQUIRED_FRIENDLY_MESSAGE
        }
        "OAUTH_ACCESS_DENIED" => "OAuth access was denied.",
        "SSO_AUTH_FAILED" => "Single sign-on authentication failed.",
        "USE_SSO_AUTH" => "Please use single sign-on to authenticate.",
        "INVALID_TOKEN" => "There is an issue with your token. Please try again.",
        "INVALID_OTP" => "Invalid verification code. Please try again.",
        "EMAIL_VERIFICATION_NOT_REQUIRED" => "Email verification not required.",
        "SIGNUP_DISABLED" => "Sign up is disabled.",
        "GOOGLE_API_AUTH_DISABLED" => "Google API authentication is disabled.",
        "MICROSOFT_API_AUTH_DISABLED" => "Microsoft API authentication is disabled.",
        "MISSING_ENVIRONMENT_VARIABLE" => "A required configuration is missing.",
        "TWO_FACTOR_AUTHENTICATION_PROVISION_REQUIRED" => {
            "Two-factor authentication setup is required."
        }
        "TWO_FACTOR_AUTHENTICATION_VERIFICATION_REQUIRED" => {
            "Two-factor authentication verification is required."
        }
        "USER_ALREADY_EXISTS" => "A user with this email already exists.",
        "ENTERPRISE_VALIDITY_TOKEN_NOT_VALID" => "Enterprise validity token is not valid.",
        _ => "An error occurred.",
    }
}

fn auth_graphql_error(error: &AuthError) -> GraphQlError {
    if error.code == "EMAIL_NOT_VERIFIED" {
        return GraphQlError::forbidden(error.messages.first().cloned().unwrap_or_default())
            .with_sub_code("EMAIL_NOT_VERIFIED")
            .with_user_friendly_message(auth_friendly_message("EMAIL_NOT_VERIFIED"));
    }

    if error.code == "INVALID_TOKEN" {
        return GraphQlError::forbidden(error.messages.first().cloned().unwrap_or_default())
            .with_sub_code(error.code)
            .with_user_friendly_message(auth_friendly_message(error.code));
    }

    if error.code == "EMAIL_VERIFICATION_NOT_REQUIRED" {
        return GraphQlError::user_input(error.messages.first().cloned().unwrap_or_default())
            .with_sub_code(error.code)
            .with_user_friendly_message(auth_friendly_message(error.code));
    }

    let mut mapped = GraphQlError::from_auth_error(error);
    let rendered = mapped
        .extensions
        .get("userFriendlyMessage")
        .and_then(Value::as_object)
        .and_then(|object| object.get("message"))
        .and_then(Value::as_str)
        .map(str::to_owned);

    if let Some(message) = rendered {
        mapped = mapped.with_user_friendly_message(&message);
    } else if mapped.extensions.get("userFriendlyMessage").is_none() {
        mapped = mapped.with_user_friendly_message(auth_friendly_message(error.code));
    }

    mapped
}

const SSO_EXCHANGE_REFUSAL_FRIENDLY_MESSAGE: &str = "Authentication failed, please sign in again.";

fn sso_exchange_refusal(error: &AuthError) -> GraphQlError {
    let mapped = auth_graphql_error(error);
    if mapped.extensions.get("subCode").and_then(Value::as_str) == Some("INVALID_INPUT") {
        return mapped.with_user_friendly_message(SSO_EXCHANGE_REFUSAL_FRIENDLY_MESSAGE);
    }
    mapped
}

const STEP_UP_BACKUP_CODES_FRIENDLY_MESSAGE: &str =
    "Set up two-factor authentication before generating backup codes.";
const STEP_UP_RECOVERY_CODE_FRIENDLY_MESSAGE: &str =
    "Set up two-factor authentication on your own account before generating a recovery code.";

fn step_up_refusal(error: &AuthError, friendly: &'static str) -> GraphQlError {
    let mapped = auth_graphql_error(error);
    if mapped.extensions.get("subCode").and_then(Value::as_str)
        == Some("STEP_UP_AUTHENTICATION_REQUIRED")
    {
        return mapped.with_user_friendly_message(friendly);
    }
    mapped
}

fn auth_token_node(token: String, expires_in_secs: u64) -> Value {
    json!({
        "token": token,
        "expiresAt": format_timestamp(Utc::now() + chrono::Duration::seconds(expires_in_secs as i64)),
    })
}

fn token_pair_node(
    access_token: String,
    refresh_token: String,
    access_expires_in_secs: u64,
    refresh_expires_in_secs: u64,
) -> Value {
    json!({
        "accessOrWorkspaceAgnosticToken": auth_token_node(access_token, access_expires_in_secs),
        "refreshToken": auth_token_node(refresh_token, refresh_expires_in_secs),
    })
}

async fn sign_in(
    state: &AppState,
    selection: &FieldSelection,
    variables: &Value,
) -> Result<Value, GraphQlError> {
    let email = public_argument_text(selection, variables, "email")
        .filter(|value| !value.trim().is_empty())
        .ok_or_else(|| GraphQlError::user_input("email is required"))?;
    let password = public_argument_text(selection, variables, "password")
        .filter(|value| !value.is_empty())
        .ok_or_else(|| GraphQlError::user_input("password is required"))?;
    let email = crate::auth::service::normalize_email(&email)
        .map_err(|error| auth_graphql_error(&error))?;

    let user: Option<(Uuid, Option<String>, bool)> = sqlx::query_as(
        "SELECT id, \"passwordHash\", \"isEmailVerified\" FROM core.\"user\" \
         WHERE email = $1 AND \"deletedAt\" IS NULL",
    )
    .bind(&email)
    .fetch_optional(&state.core_pool)
    .await
    .map_err(|error| GraphQlError::internal(error.to_string()))?;

    let (user_id, password_hash, is_email_verified) =
        user.ok_or_else(|| auth_graphql_error(&AuthError::user_not_found("User not found")))?;

    let workspaces: Vec<(Uuid, Option<String>, bool)> = sqlx::query_as(
        "SELECT w.id, w.\"displayName\", w.\"isPasswordAuthEnabled\" \
         FROM core.\"userWorkspace\" uw \
         JOIN core.\"user\" u ON u.id = uw.\"userId\" AND u.\"deletedAt\" IS NULL \
         JOIN core.\"workspace\" w ON w.id = uw.\"workspaceId\" AND w.\"deletedAt\" IS NULL \
         WHERE uw.\"deletedAt\" IS NULL AND u.email = $1 \
         ORDER BY w.\"createdAt\", w.id",
    )
    .bind(&email)
    .fetch_all(&state.core_pool)
    .await
    .map_err(|error| GraphQlError::internal(error.to_string()))?;

    if workspaces.is_empty() {
        validate_password_without_workspace(&password, password_hash, is_email_verified)?;
    }

    let mut available_workspaces = Vec::new();

    for (workspace_id, display_name, is_password_auth_enabled) in workspaces {
        let login_token = if is_password_auth_enabled {
            match crate::auth::service::get_login_token_from_credentials(
                state,
                crate::auth::service::CredentialsInput {
                    email: email.clone(),
                    password: password.clone(),
                    workspace_id,
                },
            )
            .await
            {
                Ok(token) => Some(token),
                Err(error) if error.code == "FORBIDDEN_EXCEPTION" => None,
                Err(error) => return Err(auth_graphql_error(&error)),
            }
        } else {
            None
        };

        available_workspaces.push(json!({
            "id": workspace_id,
            "displayName": display_name,
            "loginToken": login_token,
        }));
    }

    let access_token = crate::auth::tokens::issue_workspace_agnostic_token(
        state,
        user_id,
        crate::auth::tokens::AuthProvider::Password,
    )
    .await
    .map_err(|error| auth_graphql_error(&error))?;

    let refresh_token = crate::auth::tokens::issue_refresh_token(
        state,
        user_id,
        None,
        crate::auth::tokens::AuthProvider::Password,
        crate::auth::jwt_service::TokenType::WorkspaceAgnostic,
    )
    .await
    .map_err(|error| auth_graphql_error(&error))?;

    Ok(json!({
        "tokens": token_pair_node(
            access_token,
            refresh_token,
            state.config.workspace_agnostic_token_expires_in_secs,
            state.config.refresh_token_expires_in_secs,
        ),
        "availableWorkspaces": {
            "availableWorkspacesForSignIn": available_workspaces,
            "availableWorkspacesForSignUp": [],
        },
    }))
}

fn validate_password_without_workspace(
    password: &str,
    password_hash: Option<String>,
    is_email_verified: bool,
) -> Result<(), GraphQlError> {
    let hash = password_hash
        .filter(|hash| !hash.is_empty())
        .ok_or_else(|| GraphQlError::unauthenticated("Incorrect login method"))?;

    let matches = crate::auth::crypto::verify_password(password, &hash)
        .map_err(|error| GraphQlError::internal(error.to_string()))?;

    if !matches {
        return Err(GraphQlError::unauthenticated("Wrong password."));
    }

    if crate::auth::account_tokens::is_email_verification_required() && !is_email_verified {
        return Err(
            GraphQlError::forbidden("Email is not verified").with_sub_code("EMAIL_NOT_VERIFIED")
        );
    }

    Ok(())
}

async fn get_auth_tokens_from_login_token(
    state: &AppState,
    selection: &FieldSelection,
    variables: &Value,
) -> Result<Value, GraphQlError> {
    let login_token = public_argument_text(selection, variables, "loginToken")
        .filter(|value| !value.trim().is_empty())
        .ok_or_else(|| GraphQlError::user_input("loginToken is required"))?;
    let origin = public_argument_text(selection, variables, "origin").unwrap_or_default();
    let workspace_id = workspace_id_from_login_token(state, &login_token)
        .await
        .map_err(|error| auth_graphql_error(&error))?;
    assert_origin_serves_workspace(state, &origin, workspace_id)
        .await
        .map_err(|error| auth_graphql_error(&error))?;

    let (issued, _, _) = crate::auth::service::get_auth_tokens_from_login_token(
        state,
        crate::auth::service::LoginTokenInput {
            login_token,
            workspace_id,
        },
    )
    .await
    .map_err(|error| auth_graphql_error(&error))?;

    Ok(json!({
        "tokens": token_pair_node(
            issued.access_token,
            issued.refresh_token,
            state.config.access_token_expires_in_secs,
            state.config.refresh_token_expires_in_secs,
        ),
    }))
}

async fn get_auth_tokens_from_sso_exchange_token_root(
    state: &AppState,
    selection: &FieldSelection,
    variables: &Value,
) -> Result<Value, GraphQlError> {
    let plain_token = public_argument_text(selection, variables, "ssoExchangeToken")
        .filter(|value| !value.trim().is_empty())
        .ok_or_else(|| GraphQlError::user_input("ssoExchangeToken is required"))?;

    let consumed = crate::auth::sso::flow::consume_sso_exchange_token(state, &plain_token)
        .await
        .map_err(|error| sso_exchange_refusal(&error))?;

    let access_token = crate::auth::tokens::issue_workspace_agnostic_token(
        state,
        consumed.user_id,
        consumed.auth_provider,
    )
    .await
    .map_err(|error| auth_graphql_error(&error))?;

    let refresh_token = crate::auth::tokens::issue_refresh_token(
        state,
        consumed.user_id,
        None,
        consumed.auth_provider,
        crate::auth::jwt_service::TokenType::WorkspaceAgnostic,
    )
    .await
    .map_err(|error| auth_graphql_error(&error))?;

    Ok(json!({
        "tokens": token_pair_node(
            access_token,
            refresh_token,
            state.config.workspace_agnostic_token_expires_in_secs,
            state.config.refresh_token_expires_in_secs,
        ),
    }))
}

async fn get_auth_tokens_from_otp_root(
    state: &AppState,
    selection: &FieldSelection,
    variables: &Value,
) -> Result<Value, GraphQlError> {
    let login_token = public_argument_text(selection, variables, "loginToken")
        .filter(|value| !value.trim().is_empty())
        .ok_or_else(|| GraphQlError::user_input("loginToken is required"))?;
    let workspace_id = workspace_id_from_login_token(state, &login_token)
        .await
        .map_err(|error| auth_graphql_error(&error))?;
    let origin = public_argument_text(selection, variables, "origin").unwrap_or_default();
    assert_origin_serves_workspace(state, &origin, workspace_id)
        .await
        .map_err(|error| auth_graphql_error(&error))?;
    let otp = public_argument_text(selection, variables, "otp").unwrap_or_default();

    let exchanged =
        crate::auth::two_factor::get_auth_tokens_from_otp(state, &login_token, &otp, workspace_id)
            .await
            .map_err(|error| auth_graphql_error(&error))?;

    Ok(json!({
        "tokens": token_pair_node(
            exchanged.tokens.access_token,
            exchanged.tokens.refresh_token,
            state.config.access_token_expires_in_secs,
            state.config.refresh_token_expires_in_secs,
        ),
    }))
}

async fn get_auth_tokens_from_two_factor_authentication_recovery_code_root(
    state: &AppState,
    selection: &FieldSelection,
    variables: &Value,
) -> Result<Value, GraphQlError> {
    let login_token = public_argument_text(selection, variables, "loginToken")
        .filter(|value| !value.trim().is_empty())
        .ok_or_else(|| GraphQlError::user_input("loginToken is required"))?;
    let workspace_id = workspace_id_from_login_token(state, &login_token)
        .await
        .map_err(|error| auth_graphql_error(&error))?;
    let origin = public_argument_text(selection, variables, "origin").unwrap_or_default();
    assert_origin_serves_workspace(state, &origin, workspace_id)
        .await
        .map_err(|error| auth_graphql_error(&error))?;
    let recovery_code =
        public_argument_text(selection, variables, "recoveryCode").unwrap_or_default();

    let redeemed = crate::auth::two_factor::redeem_recovery_code(
        state,
        &login_token,
        &recovery_code,
        workspace_id,
    )
    .await
    .map_err(|error| auth_graphql_error(&error))?;

    let tokens = redeemed.tokens.map(|pair| {
        token_pair_node(
            pair.access_token,
            pair.refresh_token,
            state.config.access_token_expires_in_secs,
            state.config.refresh_token_expires_in_secs,
        )
    });

    Ok(json!({
        "tokens": tokens,
        "provisioningUri": redeemed.provisioning_uri,
        "isTwoFactorAuthenticationReset": redeemed.is_two_factor_authentication_reset,
    }))
}

async fn initiate_otp_provisioning_root(
    state: &AppState,
    selection: &FieldSelection,
    variables: &Value,
) -> Result<Value, GraphQlError> {
    let login_token = public_argument_text(selection, variables, "loginToken")
        .filter(|value| !value.trim().is_empty())
        .ok_or_else(|| GraphQlError::user_input("loginToken is required"))?;
    let workspace_id = workspace_id_from_login_token(state, &login_token)
        .await
        .map_err(|error| auth_graphql_error(&error))?;
    let payload = crate::auth::jwt_service::JwtService::decode_payload(&login_token)
        .ok_or_else(|| GraphQlError::unauthenticated("Token invalid."))?;
    if payload.get("authProvider").and_then(Value::as_str)
        == Some(crate::auth::tokens::AuthProvider::Impersonation.as_str())
    {
        return Err(auth_graphql_error(&AuthError::forbidden(
            IMPERSONATION_LOGIN_TOKEN_MESSAGE,
        )));
    }
    let origin = public_argument_text(selection, variables, "origin").unwrap_or_default();
    assert_origin_serves_workspace(state, &origin, workspace_id)
        .await
        .map_err(|error| auth_graphql_error(&error))?;

    let email = payload
        .get("sub")
        .and_then(Value::as_str)
        .ok_or_else(|| GraphQlError::unauthenticated("Token invalid."))?
        .to_string();

    let row: Option<(Uuid,)> =
        sqlx::query_as("SELECT id FROM core.\"user\" WHERE email = $1 AND \"deletedAt\" IS NULL")
            .bind(&email)
            .fetch_optional(&state.core_pool)
            .await
            .map_err(|error| auth_graphql_error(&AuthError::internal(error.to_string())))?;

    let (user_id,) =
        row.ok_or_else(|| auth_graphql_error(&AuthError::user_not_found("User not found")))?;

    if enrollment_reserved_for_recovery(state, user_id, workspace_id).await {
        return Err(recovery_enrollment_refusal());
    }

    let uri = crate::auth::two_factor::initiate_provisioning(state, user_id, &email, workspace_id)
        .await
        .map_err(|error| auth_graphql_error(&error))?;

    if enrollment_reserved_for_recovery(state, user_id, workspace_id).await {
        return Err(recovery_enrollment_refusal());
    }

    Ok(json!({
        "__typename": "InitiateTwoFactorAuthenticationProvisioning",
        "uri": uri,
    }))
}

fn missing_token_refusal() -> GraphQlError {
    auth_graphql_error(&AuthError::missing_authentication_token())
}

fn carrier_principal(
    ctx: &OperationContext<'_>,
) -> Result<(crate::auth::middleware::AuthContext, Uuid, Uuid), GraphQlError> {
    let auth = ctx.auth.ok_or_else(missing_token_refusal)?.clone();
    let user_id = auth
        .user_id
        .ok_or_else(|| GraphQlError::unauthenticated("Token invalid."))?;
    let workspace_id = crate::auth::api_keys::workspace_id_from(&auth)
        .map_err(|error| auth_graphql_error(&error))?;

    Ok((auth, user_id, workspace_id))
}

async fn record_permissions_root(ctx: &OperationContext<'_>) -> Result<Value, GraphQlError> {
    let auth = ctx.auth.ok_or_else(missing_token_refusal)?.clone();
    record_permission_target_form(ctx.selection.argument("targets"))?;
    let maps = super::service::load_flat_maps(ctx.state, ctx.workspace_id).await?;
    let schema = crate::query::entry::schema::WorkspaceSchema::build(&maps);

    crate::query::entry::graphql::record_permissions(
        ctx.state,
        ctx.workspace_id,
        &schema,
        &maps,
        &auth,
        ctx.selection,
    )
    .await
    .map_err(record_permission_refusal)
}

/// The reference rejects an inline `UUID` literal while the field is being resolved, so the refusal
/// answers http 200 as `INTERNAL_SERVER_ERROR` without the `value` extension that the pre-execution
/// variable refusal carries, and it reports only the first bad target because the scalar raises rather
/// than accumulating.
fn record_permission_target_form(targets: Option<&Value>) -> Result<(), GraphQlError> {
    let Some(targets) = targets.and_then(Value::as_array) else {
        return Ok(());
    };

    for target in targets {
        for key in ["objectMetadataId", "recordId"] {
            if let Some(raw) = target.get(key).and_then(Value::as_str) {
                if !super::selection::is_canonical_uuid(raw) {
                    return Err(GraphQlError::internal(format!("Invalid UUID: '{raw}'"))
                        .with_user_friendly_message("An error occurred."));
                }
            }
        }
    }

    Ok(())
}

fn record_permission_refusal(error: GraphQlError) -> GraphQlError {
    if error.code == super::errors::BAD_USER_INPUT {
        return error.with_user_friendly_message("An error occurred.");
    }

    error
}

async fn verify_two_factor_method_root(ctx: &OperationContext<'_>) -> Result<Value, GraphQlError> {
    let (_, user_id, workspace_id) = carrier_principal(ctx)?;
    let otp = public_argument_text(ctx.selection, ctx.variables, "otp").ok_or_else(|| {
        GraphQlError::validation(
            "Field \"verifyTwoFactorAuthenticationMethodForAuthenticatedUser\" argument \"otp\" \
             of type \"String!\" is required, but it was not provided.",
        )
    })?;

    let validated =
        crate::auth::two_factor::validate_strategy(ctx.state, user_id, &otp, workspace_id)
            .await
            .map_err(|error| auth_graphql_error(&error))?;

    let backup_codes = if validated.has_completed_enrollment {
        Some(
            crate::auth::two_factor::issue_backup_codes(
                ctx.state,
                user_id,
                workspace_id,
                validated.method_id,
            )
            .await
            .map_err(|error| auth_graphql_error(&error))?,
        )
    } else {
        None
    };

    Ok(json!({ "success": true, "backupCodes": backup_codes }))
}

async fn generate_two_factor_backup_codes_root(
    ctx: &OperationContext<'_>,
) -> Result<Value, GraphQlError> {
    let (_, user_id, workspace_id) = carrier_principal(ctx)?;
    let otp = public_argument_text(ctx.selection, ctx.variables, "otp").unwrap_or_default();

    let validated =
        crate::auth::two_factor::assert_fresh_step_up(ctx.state, user_id, workspace_id, Some(&otp))
            .await
            .map_err(|error| step_up_refusal(&error, STEP_UP_BACKUP_CODES_FRIENDLY_MESSAGE))?;

    let backup_codes = crate::auth::two_factor::issue_backup_codes(
        ctx.state,
        user_id,
        workspace_id,
        validated.method_id,
    )
    .await
    .map_err(|error| step_up_refusal(&error, STEP_UP_BACKUP_CODES_FRIENDLY_MESSAGE))?;

    Ok(json!({ "backupCodes": backup_codes }))
}

async fn generate_two_factor_recovery_code_root(
    ctx: &OperationContext<'_>,
) -> Result<Value, GraphQlError> {
    let (_, actor_user_id, workspace_id) = carrier_principal(ctx)?;
    let target_user_id = Uuid::parse_str(
        public_argument_text(ctx.selection, ctx.variables, "userId")
            .ok_or_else(|| {
                GraphQlError::validation(
                    "Field \"generateTwoFactorAuthenticationRecoveryCode\" argument \"userId\" \
                     of type \"UUID!\" is required, but it was not provided.",
                )
            })?
            .as_str(),
    )
    .map_err(|_| GraphQlError::user_input("userId must be a UUID"))?;
    let otp = public_argument_text(ctx.selection, ctx.variables, "otp");

    let (recovery_code, expires_at) = crate::auth::two_factor::generate_recovery_code_for_target(
        ctx.state,
        actor_user_id,
        workspace_id,
        target_user_id,
        otp.as_deref(),
    )
    .await
    .map_err(|error| step_up_refusal(&error, STEP_UP_RECOVERY_CODE_FRIENDLY_MESSAGE))?;

    Ok(json!({
        "recoveryCode": recovery_code,
        "expiresAt": expires_at.to_rfc3339(),
    }))
}

async fn find_workspace_invitations_root(
    ctx: &OperationContext<'_>,
) -> Result<Value, GraphQlError> {
    let auth = ctx.auth.ok_or_else(missing_token_refusal)?.clone();

    let body = crate::auth::account_tokens::find_workspace_invitations(
        axum::extract::State(ctx.state.clone()),
        auth,
    )
    .await
    .map_err(|error| auth_graphql_error(&error))?;

    Ok(body
        .0
        .get("invitations")
        .cloned()
        .unwrap_or_else(|| Value::Array(Vec::new())))
}

async fn activate_workspace_root(ctx: &OperationContext<'_>) -> Result<Value, GraphQlError> {
    if ctx.selection.argument("data").is_none() && ctx.variables.get("data").is_none() {
        return Err(GraphQlError::validation(
            "Field \"activateWorkspace\" argument \"data\" of type \"ActivateWorkspaceInput!\" is \
             required, but it was not provided.",
        ));
    }

    let auth = ctx.auth.ok_or_else(missing_token_refusal)?.clone();

    let body = crate::auth::workspace_lifecycle::activate_workspace(
        axum::extract::State(ctx.state.clone()),
        auth,
    )
    .await
    .map_err(|error| auth_graphql_error(&error))?;

    Ok(body
        .0
        .get("workspace")
        .cloned()
        .unwrap_or_else(|| Value::Object(serde_json::Map::new())))
}

async fn impersonate_root(ctx: &OperationContext<'_>) -> Result<Value, GraphQlError> {
    let auth = ctx.auth.ok_or_else(missing_token_refusal)?.clone();
    let argument = |name: &str, type_ref: &str| -> Result<Uuid, GraphQlError> {
        let raw = public_argument_text(ctx.selection, ctx.variables, name).ok_or_else(|| {
            GraphQlError::validation(format!(
                "Field \"impersonate\" argument \"{name}\" of type \"{type_ref}\" is required, \
                 but it was not provided."
            ))
        })?;

        Uuid::parse_str(&raw)
            .map_err(|_| GraphQlError::user_input(format!("{name} must be a UUID")))
    };
    let input = crate::auth::workspace_lifecycle::ImpersonateInput {
        user_id: argument("userId", "UUID!")?,
        workspace_id: argument("workspaceId", "UUID!")?,
    };

    let body = crate::auth::workspace_lifecycle::impersonate(
        axum::extract::State(ctx.state.clone()),
        auth,
        axum::extract::Json(input),
    )
    .await
    .map_err(|error| auth_graphql_error(&error))?;

    Ok(body.0)
}

async fn stop_impersonation_root(ctx: &OperationContext<'_>) -> Result<Value, GraphQlError> {
    let auth = ctx.auth.ok_or_else(missing_token_refusal)?.clone();

    if !auth.is_impersonating {
        return Err(auth_graphql_error(
            &crate::auth::error::AuthError::forbidden("Not currently impersonating"),
        ));
    }

    Ok(json!({ "canRestoreImpersonatorSession": false }))
}

async fn renew_token(
    state: &AppState,
    selection: &FieldSelection,
    variables: &Value,
) -> Result<Value, GraphQlError> {
    let app_token = public_argument_text(selection, variables, "appToken")
        .filter(|value| !value.trim().is_empty())
        .ok_or_else(|| GraphQlError::user_input("appToken is required"))?;

    let issued = crate::auth::service::renew_token(state, &app_token)
        .await
        .map_err(|error| auth_graphql_error(&error))?;

    Ok(json!({
        "tokens": token_pair_node(
            issued.access_token,
            issued.refresh_token,
            state.config.access_token_expires_in_secs,
            state.config.refresh_token_expires_in_secs,
        ),
    }))
}

fn public_argument_json<'a>(
    selection: &'a FieldSelection,
    variables: &'a Value,
    name: &str,
) -> Option<&'a Value> {
    variables
        .get(name)
        .or_else(|| selection.argument(name))
        .filter(|value| !value.is_null())
}

fn checked_argument_text(
    selection: &FieldSelection,
    variables: &Value,
    name: &str,
) -> Result<String, GraphQlError> {
    let value = public_argument_text(selection, variables, name).unwrap_or_default();

    if value.trim().is_empty() {
        return Err(
            argument_should_not_be_empty(name).with_user_friendly_message("An error occurred.")
        );
    }

    if name == "email" && crate::auth::service::normalize_email(&value).is_err() {
        return Err(GraphQlError::user_input("email must be an email")
            .with_user_friendly_message("An error occurred."));
    }

    Ok(value)
}

fn auth_input<T>(value: Value) -> Result<T, GraphQlError>
where
    T: serde::de::DeserializeOwned,
{
    serde_json::from_value(value).map_err(|error| GraphQlError::user_input(error.to_string()))
}

async fn email_password_reset_link(
    state: &AppState,
    selection: &FieldSelection,
    variables: &Value,
) -> Result<Value, GraphQlError> {
    let email = checked_argument_text(selection, variables, "email")?;
    let mut arguments = json!({ "email": email });

    if let Some(workspace_id) = public_argument_json(selection, variables, "workspaceId") {
        arguments["workspaceId"] = workspace_id.clone();
    }

    let input: crate::auth::account_tokens::EmailPasswordResetLinkInput = auth_input(arguments)?;
    let node = crate::auth::account_tokens::email_password_reset_link(
        axum::extract::State(state.clone()),
        axum::Json(input),
    )
    .await
    .map_err(|error| auth_graphql_error(&error))?
    .0;

    Ok(node)
}

async fn validate_password_reset_token(
    state: &AppState,
    selection: &FieldSelection,
    variables: &Value,
) -> Result<Value, GraphQlError> {
    let token = checked_argument_text(selection, variables, "passwordResetToken")?;
    let input: crate::auth::account_tokens::ValidatePasswordResetTokenInput =
        auth_input(json!({ "passwordResetToken": token }))?;
    let node = crate::auth::account_tokens::validate_password_reset_token(
        axum::extract::State(state.clone()),
        axum::Json(input),
    )
    .await
    .map_err(|error| auth_graphql_error(&error))?
    .0;

    Ok(node)
}

async fn update_password_via_reset_token(
    state: &AppState,
    selection: &FieldSelection,
    variables: &Value,
) -> Result<Value, GraphQlError> {
    let token = checked_argument_text(selection, variables, "passwordResetToken")?;
    let new_password = checked_argument_text(selection, variables, "newPassword")?;
    let input: crate::auth::account_tokens::UpdatePasswordViaResetTokenInput = auth_input(json!({
        "passwordResetToken": token,
        "newPassword": new_password,
    }))?;
    let node = crate::auth::account_tokens::update_password_via_reset_token(
        axum::extract::State(state.clone()),
        axum::Json(input),
    )
    .await
    .map_err(|error| auth_graphql_error(&error))?
    .0;

    Ok(node)
}

async fn resend_email_verification_token(
    state: &AppState,
    selection: &FieldSelection,
    variables: &Value,
) -> Result<Value, GraphQlError> {
    let email = checked_argument_text(selection, variables, "email")?;
    checked_argument_text(selection, variables, "origin")?;
    let input: crate::auth::account_tokens::ResendEmailVerificationTokenInput =
        auth_input(json!({ "email": email }))?;
    let node = crate::auth::account_tokens::resend_email_verification_token(
        axum::extract::State(state.clone()),
        axum::Json(input),
    )
    .await
    .map_err(|error| auth_graphql_error(&error))?
    .0;

    Ok(node)
}

async fn verify_email_and_get_login_token(
    state: &AppState,
    selection: &FieldSelection,
    variables: &Value,
) -> Result<Value, GraphQlError> {
    let email = checked_argument_text(selection, variables, "email")?;
    let email_verification_token =
        checked_argument_text(selection, variables, "emailVerificationToken")?;
    checked_argument_text(selection, variables, "origin")?;
    let input: crate::auth::account_tokens::VerifyEmailInput = auth_input(json!({
        "email": email,
        "emailVerificationToken": email_verification_token,
    }))?;
    let node = crate::auth::account_tokens::verify_email_login_token(
        axum::extract::State(state.clone()),
        axum::Json(input),
    )
    .await
    .map_err(|error| auth_graphql_error(&error))?
    .0;

    Ok(node)
}

async fn sign_up(
    state: &AppState,
    selection: &FieldSelection,
    variables: &Value,
) -> Result<Value, GraphQlError> {
    let email = checked_argument_text(selection, variables, "email")?;
    let password = checked_argument_text(selection, variables, "password")?;
    let locale = public_argument_text(selection, variables, "locale");

    let signed_up = crate::auth::service::sign_up(
        state,
        crate::auth::service::SignUpInput {
            email: email.clone(),
            password,
            locale,
            workspace_display_name: None,
            subdomain: None,
        },
    )
    .await
    .map_err(|error| auth_graphql_error(&error))?;

    let login_token = crate::auth::tokens::issue_login_token(
        state,
        &email,
        signed_up.workspace_id,
        crate::auth::tokens::AuthProvider::Password,
    )
    .await
    .map_err(|error| auth_graphql_error(&error))?;

    Ok(json!({
        "tokens": token_pair_node(
            signed_up.tokens.access_token,
            signed_up.tokens.refresh_token,
            state.config.access_token_expires_in_secs,
            state.config.refresh_token_expires_in_secs,
        ),
        "availableWorkspaces": {
            "availableWorkspacesForSignIn": [],
            "availableWorkspacesForSignUp": [{
                "id": signed_up.workspace_id,
                "loginToken": login_token,
            }],
        },
    }))
}

/// `signUpInWorkspace` signs a new account into an EXISTING workspace through an
/// invitation, and the port has that join only inside the auth plane
/// (`join_workspace_if_invited` is module-private at auth/account_tokens.rs:474), so no
/// node can be built without provisioning a workspace the caller was never invited to.
/// The reference refuses it the same way once its DTO rules have run, so this arm
/// reproduces that ladder frame for frame
/// (`rust/parity/meta-converge-2/signUpInWorkspace/reference-ladder.json`,
/// `reference-invite-legs.json`, `reference-password-rule.json`,
/// `reference-whitespace-rule.json`) and keeps the root public-listed.
fn sign_up_in_workspace(
    selection: &FieldSelection,
    variables: &Value,
) -> Result<Value, GraphQlError> {
    let email = public_argument_text(selection, variables, "email").unwrap_or_default();

    if email.is_empty() {
        return Err(
            GraphQlError::user_input("email must be an email, email should not be empty")
                .with_user_friendly_message("An error occurred."),
        );
    }

    if !crate::workflow::actions::exec::is_valid_email_address(&email) {
        return Err(GraphQlError::user_input("email must be an email")
            .with_user_friendly_message("An error occurred."));
    }

    let password = public_argument_text(selection, variables, "password").unwrap_or_default();

    if password.is_empty() {
        return Err(argument_should_not_be_empty("password")
            .with_user_friendly_message("An error occurred."));
    }

    if !crate::auth::crypto::is_valid_password(&password) {
        return Err(GraphQlError::user_input("Password too weak")
            .with_sub_code("INVALID_INPUT")
            .with_user_friendly_message("Password too weak"));
    }

    Err(GraphQlError::forbidden("New workspace setup is disabled")
        .with_sub_code("SIGNUP_DISABLED")
        .with_user_friendly_message("New workspace setup is disabled"))
}

fn invite_hash_argument(
    selection: &FieldSelection,
    variables: &Value,
) -> Result<String, GraphQlError> {
    let invite_hash =
        public_argument_text(selection, variables, "inviteHash").ok_or_else(|| {
            GraphQlError::user_input("inviteHash should not be empty")
                .with_user_friendly_message("An error occurred.")
        })?;

    if invite_hash.chars().count() < MIN_INVITE_HASH_LENGTH {
        let length_message = format!(
            "inviteHash must be longer than or equal to {MIN_INVITE_HASH_LENGTH} characters"
        );
        let message = if invite_hash.is_empty() {
            format!("{length_message}, inviteHash should not be empty")
        } else {
            length_message
        };
        return Err(
            GraphQlError::user_input(message).with_user_friendly_message("An error occurred.")
        );
    }

    Ok(invite_hash)
}

async fn check_workspace_invite_hash_is_valid(
    state: &AppState,
    selection: &FieldSelection,
    variables: &Value,
) -> Result<Value, GraphQlError> {
    let invite_hash = invite_hash_argument(selection, variables)?;
    let is_valid: bool = sqlx::query_scalar(
        "SELECT EXISTS(SELECT 1 FROM core.\"workspace\" \
         WHERE \"inviteHash\" = $1 AND \"deletedAt\" IS NULL)",
    )
    .bind(&invite_hash)
    .fetch_one(&state.core_pool)
    .await
    .map_err(|error| GraphQlError::internal(error.to_string()))?;

    Ok(json!({
        "__typename": "WorkspaceInviteHashValid",
        "isValid": is_valid,
    }))
}

async fn find_workspace_from_invite_hash(
    state: &AppState,
    selection: &FieldSelection,
    variables: &Value,
) -> Result<Value, GraphQlError> {
    let invite_hash = invite_hash_argument(selection, variables)?;
    let row: Option<(Uuid, String, Option<Uuid>, bool)> = sqlx::query_as(
        "SELECT id, \"displayName\", \"logoFileId\", \"allowImpersonation\" FROM core.\"workspace\" \
         WHERE \"inviteHash\" = $1 AND \"deletedAt\" IS NULL",
    )
    .bind(&invite_hash)
    .fetch_optional(&state.core_pool)
    .await
    .map_err(|error| GraphQlError::internal(error.to_string()))?;

    let Some((workspace_id, display_name, logo_file_id, allow_impersonation)) = row else {
        return Err(GraphQlError::user_input("Workspace does not exist")
            .with_sub_code("INVALID_INPUT")
            .with_user_friendly_message("Workspace does not exist."));
    };
    let logo = match logo_file_id {
        Some(file_id) => {
            let signer = FileUrlSigner::new(
                state.jwt.clone(),
                state.config.server_url.clone(),
                state.config.file_token_expires_in_secs,
            );
            signer
                .signed_url(file_id, workspace_id)
                .await
                .map_err(|error| auth_graphql_error(&error))?
        }
        None => String::new(),
    };

    Ok(json!({
        "__typename": "WorkspaceFromInviteHash",
        "id": workspace_id,
        "displayName": display_name,
        "logo": logo,
        "allowImpersonation": allow_impersonation,
    }))
}

async fn sign_out(
    state: &AppState,
    selection: &FieldSelection,
    variables: &Value,
) -> Result<Value, GraphQlError> {
    let refresh_token = public_argument_text(selection, variables, "refreshToken")
        .filter(|value| !value.is_empty());

    crate::auth::session::sign_out(state, None, refresh_token.as_deref())
        .await
        .map_err(|error| auth_graphql_error(&error))?;

    Ok(json!(true))
}

fn absent_user_answer() -> Value {
    json!({
        "__typename": "CheckUserExist",
        "exists": false,
        "availableWorkspacesCount": 0,
        "isEmailVerified": false,
    })
}

fn argument_should_not_be_empty(name: &str) -> GraphQlError {
    GraphQlError::user_input(format!("{name} should not be empty"))
}

fn check_user_email_argument(email: &str) -> Result<Option<String>, GraphQlError> {
    if email.trim().is_empty() {
        return Err(argument_should_not_be_empty("email"));
    }

    Ok(crate::auth::service::normalize_email(email).ok())
}

async fn check_user_exists(
    state: &AppState,
    selection: &FieldSelection,
    variables: &Value,
) -> Result<Value, GraphQlError> {
    let Some(email) = check_user_email_argument(
        &public_argument_text(selection, variables, "email").unwrap_or_default(),
    )?
    else {
        return Ok(absent_user_answer());
    };
    let user: Option<(Uuid, bool)> = sqlx::query_as(
        "SELECT id, \"isEmailVerified\" FROM core.\"user\" \
         WHERE email = $1 AND \"deletedAt\" IS NULL",
    )
    .bind(&email)
    .fetch_optional(&state.core_pool)
    .await
    .map_err(|error| GraphQlError::internal(error.to_string()))?;
    let Some((user_id, is_email_verified)) = user else {
        return Ok(absent_user_answer());
    };
    let available_workspaces_count: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM core.\"userWorkspace\" uw \
         JOIN core.workspace w ON w.id = uw.\"workspaceId\" AND w.\"deletedAt\" IS NULL \
         WHERE uw.\"userId\" = $1 AND uw.\"deletedAt\" IS NULL",
    )
    .bind(user_id)
    .fetch_one(&state.core_pool)
    .await
    .map_err(|error| GraphQlError::internal(error.to_string()))?;
    Ok(json!({
        "__typename": "CheckUserExist",
        "exists": true,
        "availableWorkspacesCount": available_workspaces_count,
        "isEmailVerified": is_email_verified,
    }))
}

async fn get_login_token_from_credentials(
    state: &AppState,
    selection: &FieldSelection,
    variables: &Value,
) -> Result<Value, GraphQlError> {
    let email = public_argument_text(selection, variables, "email")
        .filter(|value| !value.trim().is_empty())
        .ok_or_else(|| GraphQlError::user_input("email is required"))?;
    let password = public_argument_text(selection, variables, "password")
        .filter(|value| !value.is_empty())
        .ok_or_else(|| GraphQlError::user_input("password is required"))?;
    let origin = public_argument_text(selection, variables, "origin")
        .ok_or_else(|| GraphQlError::user_input("origin is required"))?;
    let email = crate::auth::service::normalize_email(&email)
        .map_err(|error| auth_graphql_error(&error))?;

    let workspace_id = super::collections::workspace_id_from_origin(&state.core_pool, &origin)
        .await
        .map_err(|_| {
            GraphQlError::unauthenticated("Workspace not found")
                .with_sub_code("WORKSPACE_NOT_FOUND")
        })?;

    let password_auth_enabled: Option<bool> = sqlx::query_scalar(
        "SELECT \"isPasswordAuthEnabled\" FROM core.workspace \
         WHERE id = $1 AND \"deletedAt\" IS NULL",
    )
    .bind(workspace_id)
    .fetch_optional(&state.core_pool)
    .await
    .map_err(|error| GraphQlError::internal(error.to_string()))?;
    let password_auth_enabled = password_auth_enabled.ok_or_else(|| {
        GraphQlError::unauthenticated("Workspace not found").with_sub_code("WORKSPACE_NOT_FOUND")
    })?;
    if !password_auth_enabled {
        return Err(GraphQlError::forbidden(
            "Email/Password auth is not enabled for this workspace",
        )
        .with_sub_code("FORBIDDEN_EXCEPTION"));
    }

    let user: Option<(Uuid, Option<String>, bool)> = sqlx::query_as(
        "SELECT id, \"passwordHash\", \"isEmailVerified\" FROM core.\"user\" \
         WHERE email = $1 AND \"deletedAt\" IS NULL",
    )
    .bind(&email)
    .fetch_optional(&state.core_pool)
    .await
    .map_err(|error| GraphQlError::internal(error.to_string()))?;
    let Some((user_id, password_hash, is_email_verified)) = user else {
        return Err(GraphQlError::unauthenticated("User not found").with_sub_code("USER_NOT_FOUND"));
    };

    let member: Option<(Uuid,)> = sqlx::query_as(
        "SELECT id FROM core.\"userWorkspace\" \
         WHERE \"userId\" = $1 AND \"workspaceId\" = $2 AND \"deletedAt\" IS NULL",
    )
    .bind(user_id)
    .bind(workspace_id)
    .fetch_optional(&state.core_pool)
    .await
    .map_err(|error| GraphQlError::internal(error.to_string()))?;
    if member.is_none() {
        return Err(
            GraphQlError::forbidden("User is not a member of the workspace.")
                .with_sub_code("FORBIDDEN_EXCEPTION"),
        );
    }

    let hash = password_hash
        .filter(|hash| !hash.is_empty())
        .ok_or_else(|| {
            GraphQlError::user_input("Incorrect login method").with_sub_code("INVALID_INPUT")
        })?;
    let matches = crate::auth::crypto::verify_password(&password, &hash)
        .map_err(|error| GraphQlError::internal(error.to_string()))?;
    if !matches {
        return Err(GraphQlError::forbidden("Wrong password.").with_sub_code("FORBIDDEN_EXCEPTION"));
    }
    if crate::auth::account_tokens::is_email_verification_required() && !is_email_verified {
        return Err(
            GraphQlError::forbidden("Email is not verified").with_sub_code("EMAIL_NOT_VERIFIED")
        );
    }

    let login_token = crate::auth::tokens::issue_login_token(
        state,
        &email,
        workspace_id,
        crate::auth::tokens::AuthProvider::Password,
    )
    .await
    .map_err(|error| auth_graphql_error(&error))?;

    Ok(json!({
        "__typename": "LoginToken",
        "loginToken": auth_token_node(login_token, state.config.login_token_expires_in_secs),
    }))
}

async fn track_analytics(
    state: &AppState,
    selection: &FieldSelection,
    variables: &Value,
) -> Result<Value, GraphQlError> {
    let analytics_type = public_argument_text(selection, variables, "type").unwrap_or_default();
    let payload = match analytics_type.as_str() {
        "PAGEVIEW" => public_argument_text(selection, variables, "name"),
        "TRACK" => public_argument_text(selection, variables, "event"),
        _ => None,
    };

    if payload.is_none_or(|text| text.is_empty()) {
        return Err(
            GraphQlError::user_input("Invalid analytics input").with_sub_code("INVALID_TYPE")
        );
    }
    let _ = state;
    Ok(json!({ "__typename": "Analytics", "success": true }))
}

async fn workspace_id_from_login_token(state: &AppState, login_token: &str) -> AuthResult<Uuid> {
    let payload = state
        .jwt
        .verify_typed(login_token, crate::auth::jwt_service::TokenType::Login)
        .await?;

    payload
        .get("workspaceId")
        .and_then(Value::as_str)
        .and_then(|raw| Uuid::parse_str(raw).ok())
        .ok_or_else(|| AuthError::unauthenticated("Token invalid."))
}

async fn assert_origin_serves_workspace(
    state: &AppState,
    origin: &str,
    workspace_id: Uuid,
) -> AuthResult<()> {
    let (subdomain, custom_domain) = workspace_labels_from_origin(origin);
    if subdomain.is_none() && custom_domain.is_none() {
        return Ok(());
    }

    let row: Option<(Option<String>, Option<String>)> = sqlx::query_as(
        "SELECT subdomain, \"customDomain\" FROM core.\"workspace\" \
         WHERE id = $1 AND \"deletedAt\" IS NULL",
    )
    .bind(workspace_id)
    .fetch_optional(&state.core_pool)
    .await?;

    let Some((workspace_subdomain, workspace_custom_domain)) = row else {
        return Err(AuthError::workspace_not_found("Workspace not found"));
    };

    let subdomain_matches =
        subdomain.is_some() && subdomain.as_deref() == workspace_subdomain.as_deref();
    let custom_domain_matches =
        custom_domain.is_some() && custom_domain.as_deref() == workspace_custom_domain.as_deref();

    if subdomain_matches || custom_domain_matches {
        return Ok(());
    }

    Err(AuthError::workspace_not_found("Workspace not found"))
}

#[derive(sqlx::FromRow)]
struct CurrentUserRow {
    id: Uuid,
    email: String,
    first_name: String,
    last_name: Option<String>,
    is_email_verified: bool,
    disabled: bool,
    can_impersonate: bool,
    can_access_full_admin_panel: bool,
    has_password: bool,
    locale: String,
    created_at: DateTime<Utc>,
    updated_at: DateTime<Utc>,
    deleted_at: Option<DateTime<Utc>>,
}

#[derive(sqlx::FromRow)]
struct WorkspaceMemberRow {
    id: Uuid,
    first_name: Option<String>,
    last_name: Option<String>,
    user_email: Option<String>,
    avatar_url: Option<String>,
    locale: Option<String>,
    color_scheme: String,
    ui_scale: String,
    open_record_in: String,
    calendar_start_day: f64,
    time_zone: String,
    date_format: String,
    time_format: String,
    number_format: String,
}

#[derive(sqlx::FromRow)]
struct MemberRoleRow {
    id: Uuid,
    label: String,
}

#[derive(sqlx::FromRow)]
struct WorkspaceMemberListRow {
    id: Uuid,
    first_name: Option<String>,
    last_name: Option<String>,
    user_email: Option<String>,
    avatar_url: Option<String>,
    locale: Option<String>,
    color_scheme: Option<String>,
    ui_scale: Option<String>,
    open_record_in: Option<String>,
    calendar_start_day: Option<f64>,
    time_zone: Option<String>,
    date_format: Option<String>,
    time_format: Option<String>,
    number_format: Option<String>,
    user_id: Uuid,
    user_workspace_id: Option<Uuid>,
}

#[derive(sqlx::FromRow)]
struct MemberRoleOwnerRow {
    user_workspace_id: Option<Uuid>,
    id: Uuid,
    label: String,
}

#[derive(sqlx::FromRow)]
struct UserWorkspaceListRow {
    id: Uuid,
    user_id: Uuid,
    locale: Option<String>,
    inbox_notification_level: Option<String>,
    is_inbox_notification_preview_enabled: Option<bool>,
    created_at: DateTime<Utc>,
    updated_at: DateTime<Utc>,
    deleted_at: Option<DateTime<Utc>>,
}

async fn workspace_member_rows(
    ctx: &OperationContext<'_>,
    deleted: bool,
) -> Result<Vec<Value>, GraphQlError> {
    let schema = nudge_core::ids::workspace_schema_name(&ctx.workspace_id);
    let deleted_clause = if deleted { "IS NOT NULL" } else { "IS NULL" };
    let rows = sqlx::query_as::<_, WorkspaceMemberListRow>(sqlx::AssertSqlSafe(format!(
        "SELECT m.id, m.\"nameFirstName\" AS first_name, m.\"nameLastName\" AS last_name, \
         m.\"userEmail\" AS user_email, m.\"avatarUrl\" AS avatar_url, m.locale, \
         m.\"colorScheme\" AS color_scheme, m.\"uiScale\" AS ui_scale, \
         m.\"openRecordIn\" AS open_record_in, m.\"calendarStartDay\" AS calendar_start_day, \
         m.\"timeZone\"::text AS time_zone, m.\"dateFormat\"::text AS date_format, \
         m.\"timeFormat\"::text AS time_format, m.\"numberFormat\"::text AS number_format, \
         m.\"userId\" AS user_id, uw.id AS user_workspace_id \
         FROM \"{schema}\".\"workspaceMember\" m \
         LEFT JOIN core.\"userWorkspace\" uw \
           ON uw.\"userId\" = m.\"userId\" AND uw.\"workspaceId\" = $1 AND uw.\"deletedAt\" IS NULL \
         WHERE m.\"deletedAt\" {deleted_clause} \
         ORDER BY m.\"createdAt\", m.id",
    )))
    .bind(ctx.workspace_id)
    .fetch_all(&ctx.state.core_pool)
    .await
    .map_err(|error| GraphQlError::internal(error.to_string()))?;

    let role_rows = sqlx::query_as::<_, MemberRoleOwnerRow>(
        "SELECT rt.\"userWorkspaceId\" AS user_workspace_id, r.id, r.label FROM core.\"roleTarget\" rt \
         JOIN core.\"role\" r ON r.id = rt.\"roleId\" \
         WHERE rt.\"isSystemSideEffect\" = false AND rt.\"workspaceId\" = $1 \
         ORDER BY rt.\"createdAt\", rt.id",
    )
    .bind(ctx.workspace_id)
    .fetch_all(&ctx.state.core_pool)
    .await
    .map_err(|error| GraphQlError::internal(error.to_string()))?;

    Ok(rows
        .iter()
        .map(|row| {
            let roles = role_rows
                .iter()
                .filter(|role| {
                    role.user_workspace_id.is_some()
                        && role.user_workspace_id == row.user_workspace_id
                })
                .map(|role| json!({"__typename": "Role", "id": role.id, "label": role.label}))
                .collect::<Vec<_>>();
            json!({
                "__typename": if deleted { "DeletedWorkspaceMember" } else { "WorkspaceMember" },
                "id": row.id,
                "name": {
                    "firstName": row.first_name.clone().unwrap_or_default(),
                    "lastName": row.last_name.clone().unwrap_or_default(),
                },
                "userEmail": row.user_email.clone().unwrap_or_default(),
                "avatarUrl": row.avatar_url.clone().unwrap_or_default(),
                "colorScheme": row.color_scheme,
                "uiScale": row.ui_scale,
                "openRecordIn": row.open_record_in,
                "locale": row.locale,
                "calendarStartDay": row.calendar_start_day,
                "timeZone": row.time_zone,
                "dateFormat": row.date_format,
                "timeFormat": row.time_format,
                "numberFormat": row.number_format,
                "roles": roles,
                "userId": row.user_id,
                "userWorkspaceId": row.user_workspace_id.map(|id| id.to_string()),
            })
        })
        .collect())
}

async fn available_workspaces_for_user(
    ctx: &OperationContext<'_>,
    user_id: Uuid,
    email: &str,
) -> Result<Value, GraphQlError> {
    let rows = sqlx::query_as::<_, (Uuid, String)>(
        "SELECT w.id, w.\"displayName\" FROM core.\"workspace\" w \
         JOIN core.\"userWorkspace\" uw \
           ON uw.\"workspaceId\" = w.id AND uw.\"userId\" = $1 \
         WHERE uw.\"deletedAt\" IS NULL AND w.\"deletedAt\" IS NULL \
         ORDER BY w.\"createdAt\"",
    )
    .bind(user_id)
    .fetch_all(&ctx.state.core_pool)
    .await
    .map_err(|error| GraphQlError::internal(error.to_string()))?;

    let mut sign_in = Vec::new();
    for (workspace_id, display_name) in rows {
        let login_token = crate::auth::tokens::issue_login_token(
            ctx.state,
            email,
            workspace_id,
            crate::auth::tokens::AuthProvider::Password,
        )
        .await
        .ok();
        sign_in.push(json!({
            "__typename": "AvailableWorkspace",
            "id": workspace_id,
            "displayName": display_name,
            "loginToken": login_token,
            "personalInviteToken": Value::Null,
            "inviteHash": Value::Null,
            "logo": "",
            "workspaceUrls": {
                "__typename": "WorkspaceUrls",
                "customUrl": Value::Null,
                "subdomainUrl": format!("{}/", ctx.state.config.server_url),
            },
            "sso": [],
        }));
    }

    Ok(json!({
        "__typename": "AvailableWorkspaces",
        "availableWorkspacesForSignIn": sign_in,
        "availableWorkspacesForSignUp": [],
    }))
}

async fn user_workspace_rows(
    ctx: &OperationContext<'_>,
    user_id: Uuid,
    all_workspaces: bool,
) -> Result<Vec<Value>, GraphQlError> {
    let filter = if all_workspaces {
        "uw.\"userId\" = $1"
    } else {
        "uw.\"userId\" = $1 AND uw.\"workspaceId\" = $2"
    };
    let query = sqlx::query_as::<_, UserWorkspaceListRow>(sqlx::AssertSqlSafe(format!(
        "SELECT uw.id, uw.\"userId\" AS user_id, uw.locale, \
         uw.\"inboxNotificationLevel\" AS inbox_notification_level, \
         uw.\"isInboxNotificationPreviewEnabled\" AS is_inbox_notification_preview_enabled, \
         uw.\"createdAt\" AS created_at, uw.\"updatedAt\" AS updated_at, \
         uw.\"deletedAt\" AS deleted_at \
         FROM core.\"userWorkspace\" uw \
         WHERE uw.\"deletedAt\" IS NULL AND {filter} \
         ORDER BY uw.\"createdAt\", uw.id",
    )))
    .bind(user_id);
    let query = if all_workspaces {
        query
    } else {
        query.bind(ctx.workspace_id)
    };
    let rows = query
        .fetch_all(&ctx.state.core_pool)
        .await
        .map_err(|error| GraphQlError::internal(error.to_string()))?;

    Ok(rows
        .iter()
        .map(|row| {
            json!({
                "__typename": "UserWorkspace",
                "id": row.id,
                "userId": row.user_id,
                "locale": row.locale,
                "inboxNotificationLevel": row.inbox_notification_level,
                "isInboxNotificationPreviewEnabled": row.is_inbox_notification_preview_enabled,
                "createdAt": format_timestamp(row.created_at),
                "updatedAt": format_timestamp(row.updated_at),
                "deletedAt": row.deleted_at.map(format_timestamp),
            })
        })
        .collect())
}

async fn current_workspace_member(
    ctx: &OperationContext<'_>,
    user_id: Uuid,
    user_workspace_id: Option<Uuid>,
) -> Result<Option<Value>, GraphQlError> {
    let schema = nudge_core::ids::workspace_schema_name(&ctx.workspace_id);
    let Some(row) = sqlx::query_as::<_, WorkspaceMemberRow>(sqlx::AssertSqlSafe(format!(
        "SELECT id, \"nameFirstName\" AS first_name, \"nameLastName\" AS last_name, \
         \"userEmail\" AS user_email, \"avatarUrl\" AS avatar_url, locale, \
         \"colorScheme\" AS color_scheme, \"uiScale\" AS ui_scale, \
         \"openRecordIn\" AS open_record_in, \"calendarStartDay\" AS calendar_start_day, \
         \"timeZone\"::text AS time_zone, \"dateFormat\"::text AS date_format, \
         \"timeFormat\"::text AS time_format, \"numberFormat\"::text AS number_format \
         FROM \"{schema}\".\"workspaceMember\" \
         WHERE \"userId\" = $1 AND \"deletedAt\" IS NULL",
    )))
    .bind(user_id)
    .fetch_optional(&ctx.state.core_pool)
    .await
    .map_err(|error| GraphQlError::internal(error.to_string()))?
    else {
        return Ok(None);
    };
    let roles = match user_workspace_id {
        Some(user_workspace_id) => sqlx::query_as::<_, MemberRoleRow>(
            "SELECT r.id, r.label FROM core.\"roleTarget\" rt \
             JOIN core.\"role\" r ON r.id = rt.\"roleId\" \
             WHERE rt.\"userWorkspaceId\" = $1 AND rt.\"isSystemSideEffect\" = false \
             ORDER BY rt.\"createdAt\", rt.id",
        )
        .bind(user_workspace_id)
        .fetch_all(&ctx.state.core_pool)
        .await
        .map_err(|error| GraphQlError::internal(error.to_string()))?,
        None => Vec::new(),
    };
    Ok(Some(json!({
        "__typename": "WorkspaceMember",
        "id": row.id,
        "name": {
            "firstName": row.first_name.unwrap_or_default(),
            "lastName": row.last_name.unwrap_or_default(),
        },
        "userEmail": row.user_email.unwrap_or_default(),
        "colorScheme": row.color_scheme,
        "uiScale": row.ui_scale,
        "openRecordIn": row.open_record_in,
        "avatarUrl": row.avatar_url.unwrap_or_default(),
        "locale": row.locale,
        "calendarStartDay": row.calendar_start_day,
        "timeZone": row.time_zone,
        "dateFormat": row.date_format,
        "timeFormat": row.time_format,
        "numberFormat": row.number_format,
        "roles": roles
            .iter()
            .map(|role| json!({"__typename": "Role", "id": role.id, "label": role.label}))
            .collect::<Vec<_>>(),
        "userId": user_id,
        "userWorkspaceId": user_workspace_id.map(|id| id.to_string()),
    })))
}

async fn current_user(ctx: &OperationContext<'_>) -> Result<Value, GraphQlError> {
    let auth = ctx
        .auth
        .ok_or_else(|| GraphQlError::unauthenticated("Authentication required"))?;
    let user_id = auth
        .user_id
        .ok_or_else(|| GraphQlError::unauthenticated("Authentication required"))?;
    let row = sqlx::query_as::<_, CurrentUserRow>(
        "SELECT id, email, \"firstName\" AS first_name, \"lastName\" AS last_name, \
         \"isEmailVerified\" AS is_email_verified, disabled, \"canImpersonate\" AS can_impersonate, \
         \"canAccessFullAdminPanel\" AS can_access_full_admin_panel, \
         (\"passwordHash\" IS NOT NULL) AS has_password, locale, \
         \"createdAt\" AS created_at, \"updatedAt\" AS updated_at, \
         \"deletedAt\" AS deleted_at \
         FROM core.\"user\" WHERE id = $1",
    )
    .bind(user_id)
    .fetch_optional(&ctx.state.core_pool)
    .await
    .map_err(|error| GraphQlError::internal(error.to_string()))?
    .ok_or_else(|| GraphQlError::not_found("User was not found"))?;
    let workspace = current_user_workspace_permissions_for_auth(ctx.state, auth)
        .await
        .map_err(GraphQlError::from)?;
    let member = current_workspace_member(ctx, user_id, auth.user_workspace_id).await?;
    let onboarding_status =
        crate::auth::onboarding::onboarding_status(ctx.state, user_id, ctx.workspace_id)
            .await
            .map_err(|error| GraphQlError::from_auth_error(&error))?;
    let variables = crate::auth::onboarding::user_variables(ctx.state, user_id, ctx.workspace_id)
        .await
        .map_err(|error| GraphQlError::from_auth_error(&error))?;
    let user_vars = allowed_user_vars(&variables);
    let previous_onboarding_status =
        crate::auth::onboarding::previous_onboarding_status(&variables);
    let is_workspace_creator = is_workspace_creator(ctx.state, user_id, ctx.workspace_id).await?;
    let mut record = json!({
        "__typename": "User",
        "id": row.id,
        "email": row.email,
        "firstName": row.first_name,
        "lastName": row.last_name,
        "isEmailVerified": row.is_email_verified,
        "onboardingStatus": onboarding_status,
        "previousOnboardingStatus": previous_onboarding_status,
        "locale": row.locale,
        "disabled": row.disabled,
        "canImpersonate": row.can_impersonate,
        "canAccessFullAdminPanel": row.can_access_full_admin_panel,
        "hasPassword": row.has_password,
        "createdAt": format_timestamp(row.created_at),
        "updatedAt": format_timestamp(row.updated_at),
        "deletedAt": row.deleted_at.map(format_timestamp),
        "supportUserHash": Value::Null,
        "isWorkspaceCreator": is_workspace_creator,
        "userVars": user_vars,
    });
    if let Some(workspace) = workspace {
        record["currentUserWorkspace"] = workspace;
    }
    if let Some(member) = member {
        record["workspaceMember"] = member;
    }
    if ctx
        .selection
        .selection
        .iter()
        .any(|field| field.name == "currentWorkspace")
    {
        record["currentWorkspace"] = super::workspace::current_workspace_dto(ctx).await?;
    }
    record["workspaceMembers"] = Value::Array(workspace_member_rows(ctx, false).await?);
    record["deletedWorkspaceMembers"] = Value::Array(workspace_member_rows(ctx, true).await?);
    record["availableWorkspaces"] = available_workspaces_for_user(ctx, user_id, &row.email).await?;
    record["userWorkspaces"] = Value::Array(user_workspace_rows(ctx, user_id, false).await?);
    record["workspaces"] = Value::Array(user_workspace_rows(ctx, user_id, true).await?);
    Ok(record)
}

const USER_VAR_ALLOW_LIST: &[&str] = &[
    "ONBOARDING_CONNECT_ACCOUNT_PENDING",
    "ONBOARDING_INVITE_TEAM_PENDING",
    "ONBOARDING_BOOK_CALL_PENDING",
    "ACCOUNTS_TO_RECONNECT_INSUFFICIENT_PERMISSIONS",
    "ACCOUNTS_TO_RECONNECT_EMAIL_ALIASES",
];

fn allowed_user_vars(variables: &std::collections::HashMap<String, Value>) -> Value {
    let allowed = variables
        .iter()
        .filter(|(key, _)| USER_VAR_ALLOW_LIST.contains(&key.as_str()))
        .map(|(key, value)| (key.clone(), value.clone()))
        .collect::<serde_json::Map<String, Value>>();
    Value::Object(allowed)
}

async fn is_workspace_creator(
    state: &crate::state::AppState,
    user_id: Uuid,
    workspace_id: Uuid,
) -> Result<bool, GraphQlError> {
    let created: Option<(bool,)> = sqlx::query_as(
        "SELECT EXISTS ( \
           SELECT 1 FROM core.\"workspace\" w \
           JOIN core.\"userWorkspace\" uw \
             ON uw.\"workspaceId\" = w.id AND uw.\"userId\" = $1 AND uw.\"deletedAt\" IS NULL \
           WHERE w.id = $2 AND w.\"deletedAt\" IS NULL AND w.\"createdAt\" = uw.\"createdAt\")",
    )
    .bind(user_id)
    .bind(workspace_id)
    .fetch_optional(&state.core_pool)
    .await
    .map_err(|error| GraphQlError::internal(error.to_string()))?;
    Ok(created.map(|(value,)| value).unwrap_or(false))
}

async fn list_objects(ctx: &OperationContext<'_>) -> Result<Value, GraphQlError> {
    list_page(
        ctx,
        "objectMetadata",
        &[
            ("id", "id", "uuid"),
            ("universalIdentifier", "universalIdentifier", "uuid"),
            ("isActive", "isActive", "boolean"),
            ("isRemote", "isRemote", "boolean"),
            ("isSearchable", "isSearchable", "boolean"),
            ("isSystem", "isSystem", "boolean"),
            ("isUICreatable", "isUICreatable", "boolean"),
            ("isUIEditable", "isUIEditable", "boolean"),
            ("isUIReadOnly", "isUIEditable", "boolean"),
        ],
    )
    .await
}

/// One entry per declared object of the workspace, whatever its table holds: the reference
/// emits `totalCount: 0` for 36 of its 38 objects and counts soft-deleted rows, so an entry is
/// not conditioned on a record existing and the count is not the API-visible one.
async fn list_object_record_counts(ctx: &OperationContext<'_>) -> Result<Value, GraphQlError> {
    let maps = load_flat_maps(ctx.state, ctx.workspace_id).await?;
    let mut objects: Vec<(String, String)> = maps
        .object_metadata_maps
        .by_universal_identifier
        .values()
        .map(|object| {
            let table = object
                .target_table_name
                .as_deref()
                .filter(|name| *name != DEPRECATED_TARGET_TABLE_NAME)
                .map(str::to_owned)
                .unwrap_or_else(|| {
                    compute_object_target_table(
                        &object.name_singular,
                        &object.application_universal_identifier,
                    )
                });
            (object.name_plural.clone(), table)
        })
        .collect();
    objects.sort();

    let schema = nudge_core::ids::workspace_schema_name(&ctx.workspace_id);
    let existing: std::collections::HashSet<String> = sqlx::query_scalar::<_, String>(
        "SELECT table_name FROM information_schema.tables WHERE table_schema = $1",
    )
    .bind(&schema)
    .fetch_all(&ctx.state.core_pool)
    .await
    .map_err(|error| GraphQlError::internal(error.to_string()))?
    .into_iter()
    .collect();

    let mut parts = Vec::new();
    let mut names = Vec::new();
    for (plural, name) in &objects {
        let index = names.len() + 1;
        names.push(plural.clone());
        // The table name comes from metadata, so it is quoted and only counted when the workspace
        // schema actually carries it; a declared object without a table still gets its zero entry.
        let source = if existing.contains(name) {
            format!(
                "SELECT count(*) FROM \"{schema}\".\"{}\"",
                name.replace('"', "\"\"")
            )
        } else {
            "SELECT 0".to_string()
        };
        parts.push(format!(
            "SELECT ${index} AS \"objectNamePlural\", ({source})::bigint AS \"totalCount\""
        ));
    }

    if parts.is_empty() {
        return Ok(Value::Array(Vec::new()));
    }

    let mut query = sqlx::query_as::<_, (String, i64)>(sqlx::AssertSqlSafe(
        parts.join(" UNION ALL ").into_boxed_str(),
    ));
    for name in &names {
        query = query.bind(name.clone());
    }
    let rows = query
        .fetch_all(&ctx.state.core_pool)
        .await
        .map_err(|error| GraphQlError::internal(error.to_string()))?;

    Ok(Value::Array(
        rows.iter()
            .map(|(plural, total)| json!({ "objectNamePlural": plural, "totalCount": total }))
            .collect(),
    ))
}

async fn list_fields(ctx: &OperationContext<'_>) -> Result<Value, GraphQlError> {
    list_page(
        ctx,
        "fieldMetadata",
        &[
            ("id", "id", "uuid"),
            ("isActive", "isActive", "boolean"),
            ("isSystem", "isSystem", "boolean"),
            ("isUIEditable", "isUIEditable", "boolean"),
            ("isUIReadOnly", "isUIEditable", "boolean"),
            ("objectMetadataId", "objectMetadataId", "uuid"),
        ],
    )
    .await
}

const VIEW_FILTER_FIELDS: &[(&str, &str, &str)] = &[
    ("id", "id", "uuid"),
    ("name", "name", "string"),
    ("objectMetadataId", "objectMetadataId", "uuid"),
    ("position", "position", "float"),
    ("isActive", "isActive", "boolean"),
    ("key", "key", "enum"),
    ("type", "type", "enum"),
    ("visibility", "visibility", "enum"),
];

const VIEW_FIELD_COLUMNS: &str = concat!(
    "id, \"fieldMetadataId\" AS field_metadata_id, \"viewId\" AS view_id, ",
    "\"isVisible\" AS is_visible, position, size, \"isActive\" AS is_active, ",
    "\"isCanonical\" AS is_canonical, ",
    "\"aggregateOperation\"::text AS aggregate_operation, ",
    "\"viewFieldGroupId\" AS view_field_group_id, ",
    "\"relationTargetFieldMetadataId\" AS relation_target_field_metadata_id, ",
    "\"universalIdentifier\" AS universal_identifier, ",
    "\"applicationId\" AS application_id, \"workspaceId\" AS workspace_id, ",
    "\"isSystemSideEffect\" AS is_system_side_effect, overrides, ",
    "\"createdAt\" AS created_at, \"updatedAt\" AS updated_at, ",
    "\"deletedAt\" AS deleted_at"
);

const VIEW_FILTER_COLUMNS: &str = concat!(
    "id, \"fieldMetadataId\" AS field_metadata_id, operand::text AS operand, value, ",
    "\"viewFilterGroupId\" AS view_filter_group_id, ",
    "COALESCE(\"positionInViewFilterGroup\", 0) AS position, ",
    "\"subFieldName\" AS sub_field_name, \"viewId\" AS view_id, ",
    "\"relationTargetFieldMetadataId\" AS relation_target_field_metadata_id"
);

const VIEW_SORT_COLUMNS: &str = concat!(
    "id, \"fieldMetadataId\" AS field_metadata_id, direction::text AS direction, ",
    "\"viewId\" AS view_id, \"subFieldName\" AS sub_field_name, ",
    "\"relationTargetFieldMetadataId\" AS relation_target_field_metadata_id, ",
    "0::double precision AS position"
);

const VIEW_GROUP_COLUMNS: &str = concat!(
    "id, \"isVisible\" AS is_visible, \"fieldValue\" AS field_value, position, ",
    "\"viewId\" AS view_id"
);

const VIEW_FIELD_GROUP_COLUMNS: &str = concat!(
    "id, name, position, \"isVisible\" AS is_visible, \"viewId\" AS view_id, ",
    "\"isActive\" AS is_active"
);

const VIEW_FILTER_GROUP_COLUMNS: &str = concat!(
    "id, \"parentViewFilterGroupId\" AS parent_view_filter_group_id, ",
    "\"logicalOperator\"::text AS logical_operator, ",
    "\"positionInViewFilterGroup\" AS position, \"viewId\" AS view_id"
);

enum ViewParam {
    Uuid(Uuid),
    Text(String),
}

async fn upstream_view_rows<R>(
    ctx: &OperationContext<'_>,
    sql: &str,
    params: &[ViewParam],
    dto: impl Fn(&R) -> Value,
) -> Result<Value, GraphQlError>
where
    R: for<'r> FromRow<'r, sqlx::postgres::PgRow> + Send + Unpin,
{
    let mut query =
        sqlx::query_as::<_, R>(sqlx::AssertSqlSafe(sql.to_owned())).bind(ctx.workspace_id);

    for param in params {
        query = match param {
            ViewParam::Uuid(value) => query.bind(*value),
            ViewParam::Text(value) => query.bind(value.clone()),
        };
    }

    let rows = query
        .fetch_all(&ctx.state.core_pool)
        .await
        .map_err(|error| GraphQlError::internal(error.to_string()))?;

    Ok(Value::Array(rows.iter().map(dto).collect()))
}

async fn upstream_view_row<R>(
    ctx: &OperationContext<'_>,
    sql: &str,
    param: ViewParam,
    dto: impl Fn(&R) -> Value,
) -> Result<Value, GraphQlError>
where
    R: for<'r> FromRow<'r, sqlx::postgres::PgRow> + Send + Unpin,
{
    let mut query =
        sqlx::query_as::<_, R>(sqlx::AssertSqlSafe(sql.to_owned())).bind(ctx.workspace_id);

    query = match param {
        ViewParam::Uuid(value) => query.bind(value),
        ViewParam::Text(value) => query.bind(value),
    };

    let row = query
        .fetch_optional(&ctx.state.core_pool)
        .await
        .map_err(|error| GraphQlError::internal(error.to_string()))?;

    Ok(row.map(|row| dto(&row)).unwrap_or(Value::Null))
}

async fn upstream_view_id(ctx: &OperationContext<'_>, name: &str) -> Result<Uuid, GraphQlError> {
    let raw = argument_text(ctx, "id")
        .ok_or_else(|| GraphQlError::user_input(format!("The id of the {name} is required")))?;

    Uuid::parse_str(raw.trim())
        .map_err(|_| GraphQlError::validation(format!("The id of the {name} must be a UUID")))
}

async fn upstream_view_children_id(
    ctx: &OperationContext<'_>,
    name: &str,
    required: bool,
) -> Result<Option<Uuid>, GraphQlError> {
    let Some(raw) = argument_text(ctx, "viewId") else {
        if required {
            return Err(GraphQlError::user_input("viewId is required"));
        }
        return Ok(None);
    };

    Uuid::parse_str(raw.trim())
        .map_err(|_| GraphQlError::validation(format!("{name} viewId must be a UUID")))
        .map(Some)
}

async fn upstream_view_children<R>(
    ctx: &OperationContext<'_>,
    table: &str,
    columns: &str,
    order: &str,
    view_id: Option<Uuid>,
    dto: impl Fn(&R) -> Value,
) -> Result<Value, GraphQlError>
where
    R: for<'r> FromRow<'r, sqlx::postgres::PgRow> + Send + Unpin,
{
    let mut sql = format!(
        "SELECT {columns} FROM core.\"{table}\" WHERE \"workspaceId\" = $1 AND \"deletedAt\" IS NULL"
    );
    let mut params: Vec<ViewParam> = Vec::new();

    if let Some(view_id) = view_id {
        views::assert_view_visible(ctx, view_id).await?;
        sql.push_str(" AND \"viewId\" = $2");
        params.push(ViewParam::Uuid(view_id));
    }

    sql.push_str(&format!(" ORDER BY {order}, id"));

    upstream_view_rows(ctx, &sql, &params, dto).await
}

async fn upstream_view_single<R>(
    ctx: &OperationContext<'_>,
    table: &str,
    columns: &str,
    id: Uuid,
    dto: impl Fn(&R) -> Value,
) -> Result<Value, GraphQlError>
where
    R: for<'r> FromRow<'r, sqlx::postgres::PgRow> + Send + Unpin,
{
    if matches!(
        table,
        "viewField"
            | "viewFilter"
            | "viewFilterGroup"
            | "viewSort"
            | "viewGroup"
            | "viewFieldGroup"
    ) {
        let parent_view_id: Option<(Uuid,)> = sqlx::query_as(sqlx::AssertSqlSafe(format!(
            "SELECT \"viewId\" FROM core.\"{table}\" WHERE \"workspaceId\" = $1 \
             AND id = $2 AND \"deletedAt\" IS NULL"
        )))
        .bind(ctx.workspace_id)
        .bind(id)
        .fetch_optional(&ctx.state.core_pool)
        .await
        .map_err(|error| GraphQlError::internal(error.to_string()))?;
        if let Some((view_id,)) = parent_view_id {
            views::assert_view_visible(ctx, view_id).await?;
        }
    }

    let row: Option<R> = sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "SELECT {columns} FROM core.\"{table}\" WHERE \"workspaceId\" = $1 AND id = $2 \
         AND \"deletedAt\" IS NULL"
    )))
    .bind(ctx.workspace_id)
    .bind(id)
    .fetch_optional(&ctx.state.core_pool)
    .await
    .map_err(|error| GraphQlError::internal(error.to_string()))?;

    Ok(row.map(|row| dto(&row)).unwrap_or(Value::Null))
}

async fn get_views(ctx: &OperationContext<'_>) -> Result<Value, GraphQlError> {
    let object_metadata_id = argument_text(ctx, "objectMetadataId");
    let view_types = views::resolve_view_types(
        argument_value(ctx, "viewTypes")
            .as_array()
            .cloned()
            .unwrap_or_default()
            .as_slice(),
    )?;
    let mut sql = format!(
        "SELECT {} FROM core.view WHERE \"workspaceId\" = $1 \
         AND \"deletedAt\" IS NULL",
        views::VIEW_NODE_COLUMNS
    );
    let mut params: Vec<ViewParam> = Vec::new();
    let mut index = 2;

    if let Some(user_workspace_id) = ctx.auth.and_then(|auth| auth.user_workspace_id) {
        sql.push_str(&format!(
            " AND (visibility::text = 'WORKSPACE' OR (visibility::text = 'UNLISTED' \
             AND \"createdByUserWorkspaceId\" = ${index}))"
        ));
        params.push(ViewParam::Uuid(user_workspace_id));
        index += 1;
    } else {
        sql.push_str(" AND visibility::text = 'WORKSPACE'");
    }

    if let Some(object_metadata_id) = object_metadata_id {
        let object_metadata_id = Uuid::parse_str(object_metadata_id.trim())
            .map_err(|_| GraphQlError::validation("objectMetadataId must be a UUID"))?;
        sql.push_str(&format!(" AND \"objectMetadataId\" = ${index}"));
        params.push(ViewParam::Uuid(object_metadata_id));
        index += 1;
    }

    if !view_types.is_empty() {
        let placeholders = (0..view_types.len())
            .map(|offset| format!("${}", index + offset))
            .collect::<Vec<String>>()
            .join(", ");
        sql.push_str(&format!(" AND type::text IN ({placeholders})"));
        for view_type in view_types {
            params.push(ViewParam::Text(view_type));
        }
    }

    sql.push_str(" ORDER BY position, id");

    let views = upstream_view_rows(ctx, &sql, &params, views::view_node_dto).await?;
    include_view_children(ctx, views).await
}

async fn get_view(ctx: &OperationContext<'_>) -> Result<Value, GraphQlError> {
    let id = upstream_view_id(ctx, "view").await?;

    let view = upstream_view_single(
        ctx,
        "view",
        views::VIEW_NODE_COLUMNS,
        id,
        views::view_node_dto,
    )
    .await?;
    if !view_is_visible_to_user(ctx, &view) {
        return Ok(Value::Null);
    }
    include_view_children(ctx, view).await
}

fn view_is_visible_to_user(ctx: &OperationContext<'_>, view: &Value) -> bool {
    match view["visibility"].as_str() {
        Some("WORKSPACE") => true,
        Some("UNLISTED") => {
            view["createdByUserWorkspaceId"].as_str()
                == ctx
                    .auth
                    .and_then(|auth| auth.user_workspace_id)
                    .map(|id| id.to_string())
                    .as_deref()
        }
        _ => false,
    }
}

fn collect_view_ids(value: &Value, view_ids: &mut Vec<Uuid>) {
    if let Some(items) = value.as_array() {
        for item in items {
            collect_view_ids(item, view_ids);
        }
        return;
    }

    if let Some(edges) = value.get("edges").and_then(Value::as_array) {
        for edge in edges {
            if let Some(node) = edge.get("node") {
                collect_view_ids(node, view_ids);
            }
        }
        return;
    }

    if let Some(node) = value.get("node") {
        collect_view_ids(node, view_ids);
        return;
    }

    if let Some(id) = value.get("id").and_then(Value::as_str) {
        if let Ok(id) = Uuid::parse_str(id) {
            view_ids.push(id);
        }
    }
}

const VIEW_CHILD_SELECTIONS: &[&str] = &[
    "viewFields",
    "viewFieldGroups",
    "viewFilters",
    "viewFilterGroups",
    "viewSorts",
    "viewGroups",
];

type ViewChildren = HashMap<Uuid, HashMap<&'static str, Vec<Value>>>;

fn requested_view_children(ctx: &OperationContext<'_>) -> Vec<&'static str> {
    let mut names: Vec<&'static str> = VIEW_CHILD_SELECTIONS
        .iter()
        .copied()
        .filter(|name| {
            ctx.selection
                .selection
                .iter()
                .any(|field| field.name == *name)
        })
        .collect();

    let groups_ask_for_fields = ctx
        .selection
        .selection
        .iter()
        .find(|field| field.name == "viewFieldGroups")
        .map(|field| {
            field
                .selection
                .iter()
                .any(|child| child.name == "viewFields")
        })
        .unwrap_or(false);

    if groups_ask_for_fields && !names.contains(&"viewFields") {
        names.push("viewFields");
    }

    names
}

async fn view_child_rows<R>(
    ctx: &OperationContext<'_>,
    table: &str,
    columns: &str,
    order: &str,
    view_ids: &[Uuid],
) -> Result<Vec<R>, GraphQlError>
where
    R: for<'r> FromRow<'r, sqlx::postgres::PgRow> + Send + Unpin,
{
    sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "SELECT {columns} FROM core.\"{table}\" WHERE \"workspaceId\" = $1 \
         AND \"viewId\" = ANY($2) AND \"deletedAt\" IS NULL ORDER BY {order}, id"
    )))
    .bind(ctx.workspace_id)
    .bind(view_ids)
    .fetch_all(&ctx.state.core_pool)
    .await
    .map_err(|error| GraphQlError::internal(error.to_string()))
}

fn push_view_children<R>(
    children: &mut ViewChildren,
    name: &'static str,
    rows: &[R],
    mut entry_for: impl FnMut(&R) -> (Uuid, Value),
) {
    for row in rows {
        let (view_id, dto) = entry_for(row);

        children
            .entry(view_id)
            .or_default()
            .entry(name)
            .or_default()
            .push(dto);
    }
}

async fn load_view_children(
    ctx: &OperationContext<'_>,
    view_ids: &[Uuid],
    names: &[&'static str],
) -> Result<ViewChildren, GraphQlError> {
    let mut children: ViewChildren = HashMap::new();

    for name in names {
        match *name {
            "viewFields" => {
                let rows = view_child_rows::<ViewFieldRow>(
                    ctx,
                    "viewField",
                    VIEW_FIELD_COLUMNS,
                    "position",
                    view_ids,
                )
                .await?;
                push_view_children(&mut children, "viewFields", &rows, |row| {
                    (row.view_id, view_field_dto(row))
                });
            }
            "viewFieldGroups" => {
                let rows = view_child_rows::<views::ViewFieldGroupRow>(
                    ctx,
                    "viewFieldGroup",
                    VIEW_FIELD_GROUP_COLUMNS,
                    "position",
                    view_ids,
                )
                .await?;
                push_view_children(&mut children, "viewFieldGroups", &rows, |row| {
                    (row.view_id, view_field_group_dto(row))
                });
            }
            "viewFilters" => {
                let rows = view_child_rows::<ViewFilterRow>(
                    ctx,
                    "viewFilter",
                    VIEW_FILTER_COLUMNS,
                    "\"positionInViewFilterGroup\"",
                    view_ids,
                )
                .await?;
                push_view_children(&mut children, "viewFilters", &rows, |row| {
                    (row.view_id, view_filter_dto(row))
                });
            }
            "viewFilterGroups" => {
                let rows = view_child_rows::<ViewFilterGroupRow>(
                    ctx,
                    "viewFilterGroup",
                    VIEW_FILTER_GROUP_COLUMNS,
                    "\"positionInViewFilterGroup\"",
                    view_ids,
                )
                .await?;
                push_view_children(&mut children, "viewFilterGroups", &rows, |row| {
                    (row.view_id, view_filter_group_dto(row))
                });
            }
            "viewSorts" => {
                let rows = view_child_rows::<ViewSortRow>(
                    ctx,
                    "viewSort",
                    VIEW_SORT_COLUMNS,
                    "id",
                    view_ids,
                )
                .await?;
                push_view_children(&mut children, "viewSorts", &rows, |row| {
                    (row.view_id, view_sort_dto(row))
                });
            }
            "viewGroups" => {
                let rows = view_child_rows::<views::ViewGroupRow>(
                    ctx,
                    "viewGroup",
                    VIEW_GROUP_COLUMNS,
                    "position",
                    view_ids,
                )
                .await?;
                push_view_children(&mut children, "viewGroups", &rows, |row| {
                    (row.view_id, view_group_dto(row))
                });
            }
            _ => {}
        }
    }

    Ok(children)
}

fn attach_group_fields(children: &mut ViewChildren) {
    let mut fields_by_group: HashMap<String, Vec<Value>> = HashMap::new();

    for entries in children.values() {
        let Some(fields) = entries.get("viewFields") else {
            continue;
        };

        for field in fields {
            let Some(group_id) = field.get("viewFieldGroupId").and_then(Value::as_str) else {
                continue;
            };

            fields_by_group
                .entry(group_id.to_string())
                .or_default()
                .push(field.clone());
        }
    }

    for entries in children.values_mut() {
        let Some(groups) = entries.get_mut("viewFieldGroups") else {
            continue;
        };

        for group in groups.iter_mut() {
            let group_id = group
                .get("id")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_string();
            let fields = fields_by_group.get(&group_id).cloned().unwrap_or_default();

            if let Some(object) = group.as_object_mut() {
                object.insert("viewFields".to_string(), Value::Array(fields));
            }
        }
    }
}

fn attach_view_children(value: &mut Value, children: &mut ViewChildren, names: &[&'static str]) {
    if let Some(items) = value.as_array_mut() {
        for item in items {
            attach_view_children(item, children, names);
        }
        return;
    }

    if let Some(edges) = value.get_mut("edges").and_then(Value::as_array_mut) {
        for edge in edges {
            if let Some(node) = edge.get_mut("node") {
                attach_view_children(node, children, names);
            }
        }
        return;
    }

    if let Some(node) = value.get_mut("node") {
        attach_view_children(node, children, names);
        return;
    }

    let Some(id) = value
        .get("id")
        .and_then(Value::as_str)
        .and_then(|id| Uuid::parse_str(id).ok())
    else {
        return;
    };

    let entries = children.entry(id).or_default();

    if let Some(object) = value.as_object_mut() {
        for name in names {
            let values = entries.remove(*name).unwrap_or_default();
            object.insert(name.to_string(), Value::Array(values));
        }
    }
}

async fn include_view_children(
    ctx: &OperationContext<'_>,
    mut payload: Value,
) -> Result<Value, GraphQlError> {
    let names = requested_view_children(ctx);
    if names.is_empty() {
        return Ok(payload);
    }

    let mut view_ids = Vec::new();
    collect_view_ids(&payload, &mut view_ids);
    view_ids.sort_unstable();
    view_ids.dedup();
    if view_ids.is_empty() {
        return Ok(payload);
    }

    let mut children = load_view_children(ctx, &view_ids, &names).await?;
    attach_group_fields(&mut children);
    attach_view_children(&mut payload, &mut children, &names);
    Ok(payload)
}

async fn get_view_fields(ctx: &OperationContext<'_>) -> Result<Value, GraphQlError> {
    let view_id = upstream_view_children_id(ctx, "view field", true).await?;

    upstream_view_children(
        ctx,
        "viewField",
        VIEW_FIELD_COLUMNS,
        "position",
        view_id,
        view_field_dto,
    )
    .await
}

async fn get_view_field(ctx: &OperationContext<'_>) -> Result<Value, GraphQlError> {
    let id = upstream_view_id(ctx, "view field").await?;

    upstream_view_single(ctx, "viewField", VIEW_FIELD_COLUMNS, id, view_field_dto).await
}

async fn get_view_filters(ctx: &OperationContext<'_>) -> Result<Value, GraphQlError> {
    let view_id = upstream_view_children_id(ctx, "view filter", false).await?;

    upstream_view_children(
        ctx,
        "viewFilter",
        VIEW_FILTER_COLUMNS,
        "\"positionInViewFilterGroup\"",
        view_id,
        view_filter_dto,
    )
    .await
}

async fn get_view_filter(ctx: &OperationContext<'_>) -> Result<Value, GraphQlError> {
    let id = upstream_view_id(ctx, "view filter").await?;

    upstream_view_single(ctx, "viewFilter", VIEW_FILTER_COLUMNS, id, view_filter_dto).await
}

async fn get_view_filter_groups(ctx: &OperationContext<'_>) -> Result<Value, GraphQlError> {
    let view_id = upstream_view_children_id(ctx, "view filter group", false).await?;

    upstream_view_children(
        ctx,
        "viewFilterGroup",
        VIEW_FILTER_GROUP_COLUMNS,
        "\"positionInViewFilterGroup\"",
        view_id,
        view_filter_group_dto,
    )
    .await
}

async fn get_view_filter_group(ctx: &OperationContext<'_>) -> Result<Value, GraphQlError> {
    let id = upstream_view_id(ctx, "view filter group").await?;

    upstream_view_single(
        ctx,
        "viewFilterGroup",
        VIEW_FILTER_GROUP_COLUMNS,
        id,
        view_filter_group_dto,
    )
    .await
}

async fn get_view_sorts(ctx: &OperationContext<'_>) -> Result<Value, GraphQlError> {
    let view_id = upstream_view_children_id(ctx, "view sort", false).await?;

    upstream_view_children(
        ctx,
        "viewSort",
        VIEW_SORT_COLUMNS,
        "id",
        view_id,
        view_sort_dto,
    )
    .await
}

async fn get_view_sort(ctx: &OperationContext<'_>) -> Result<Value, GraphQlError> {
    let id = upstream_view_id(ctx, "view sort").await?;

    upstream_view_single(ctx, "viewSort", VIEW_SORT_COLUMNS, id, view_sort_dto).await
}

async fn get_view_groups(ctx: &OperationContext<'_>) -> Result<Value, GraphQlError> {
    let view_id = upstream_view_children_id(ctx, "view group", false).await?;

    upstream_view_children(
        ctx,
        "viewGroup",
        VIEW_GROUP_COLUMNS,
        "position",
        view_id,
        view_group_dto,
    )
    .await
}

async fn get_view_group(ctx: &OperationContext<'_>) -> Result<Value, GraphQlError> {
    let id = upstream_view_id(ctx, "view group").await?;

    upstream_view_single(ctx, "viewGroup", VIEW_GROUP_COLUMNS, id, view_group_dto).await
}

async fn get_view_field_groups(ctx: &OperationContext<'_>) -> Result<Value, GraphQlError> {
    let view_id = upstream_view_children_id(ctx, "view field group", true).await?;

    upstream_view_children(
        ctx,
        "viewFieldGroup",
        VIEW_FIELD_GROUP_COLUMNS,
        "position",
        view_id,
        view_field_group_dto,
    )
    .await
}

async fn get_view_field_group(ctx: &OperationContext<'_>) -> Result<Value, GraphQlError> {
    let id = upstream_view_id(ctx, "view field group").await?;

    upstream_view_single(
        ctx,
        "viewFieldGroup",
        VIEW_FIELD_GROUP_COLUMNS,
        id,
        view_field_group_dto,
    )
    .await
}

const COMMAND_MENU_ITEM_COLUMNS: &str = concat!(
    "id, \"universalIdentifier\" AS universal_identifier, label, \"shortLabel\" AS short_label, icon, \"isPinned\" AS is_pinned, ",
    "\"availabilityType\"::text AS availability_type, ",
    "\"availabilityObjectMetadataId\" AS availability_object_metadata_id, ",
    "\"availabilityCoreObjectName\" AS availability_core_object_name, ",
    "\"engineComponentKey\" AS engine_component_key, ",
    "COALESCE(\"hotKeys\", ARRAY[]::text[]) AS hot_keys, payload, position, ",
    "\"isActive\" AS is_active, \"frontComponentId\" AS front_component_id, ",
    "\"workflowVersionId\" AS workflow_version_id, ",
    "\"coreWorkflowVersionId\" AS core_workflow_version_id, ",
    "\"navigationTargetObjectMetadataId\" AS navigation_target_object_metadata_id, ",
    "\"pageLayoutId\" AS page_layout_id, ",
    "\"conditionalAvailabilityExpression\" AS conditional_availability_expression, ",
    "\"conditionalPinnedExpression\" AS conditional_pinned_expression, ",
    "\"isSystemSideEffect\" AS is_system_side_effect",
);

const COMMAND_MENU_ITEM_FILTER_FIELDS: &[(&str, &str, &str)] = &[
    ("id", "id", "uuid"),
    ("label", "label", "string"),
    ("isActive", "isActive", "boolean"),
    ("availabilityType", "availabilityType", "enum"),
    ("engineComponentKey", "engineComponentKey", "string"),
];

async fn list_command_menu_items(ctx: &OperationContext<'_>) -> Result<Value, GraphQlError> {
    let connection = list_ordered_page_with_options(
        ctx,
        "commandMenuItem",
        COMMAND_MENU_ITEM_COLUMNS,
        COMMAND_MENU_ITEM_FILTER_FIELDS,
        MAX_COMMAND_MENU_PAGE_SIZE,
        command_menu_item_dto,
        false,
    )
    .await?;
    if wants_connection(&ctx.selection.selection) {
        return Ok(connection);
    }
    Ok(Value::Array(
        connection["edges"]
            .as_array()
            .map(|edges| {
                edges
                    .iter()
                    .filter_map(|edge| edge.get("node").cloned())
                    .collect()
            })
            .unwrap_or_default(),
    ))
}

const PAGE_LAYOUT_COLUMNS: &str = concat!(
    "id, name, type::text AS layout_type, ",
    "\"objectMetadataId\" AS object_metadata_id, ",
    "\"universalIdentifier\" AS universal_identifier, ",
    "\"applicationId\" AS application_id, ",
    "\"defaultTabToFocusOnMobileAndSidePanelId\" \
     AS default_tab_to_focus_on_mobile_and_side_panel_id, ",
    "\"isSystemSideEffect\" AS is_system_side_effect, ",
    "\"isFirstTabPinned\" AS is_first_tab_pinned, ",
    "\"createdAt\" AS created_at, \"updatedAt\" AS updated_at, ",
    "\"deletedAt\" AS deleted_at"
);

const PAGE_LAYOUT_TAB_COLUMNS: &str = concat!(
    "id, title, icon, position, \"layoutMode\"::text AS layout_mode, ",
    "\"pageLayoutId\" AS page_layout_id, ",
    "\"universalIdentifier\" AS universal_identifier, ",
    "\"applicationId\" AS application_id, ",
    "\"isActive\" AS is_active, \"isSystemSideEffect\" AS is_system_side_effect, ",
    "\"createdAt\" AS created_at, \"updatedAt\" AS updated_at"
);

const PAGE_LAYOUT_WIDGET_COLUMNS: &str = concat!(
    "id, title, type::text AS widget_type, ",
    "\"objectMetadataId\" AS object_metadata_id, ",
    "\"universalIdentifier\" AS universal_identifier, ",
    "\"applicationId\" AS application_id, ",
    "\"gridPosition\" AS grid_position, position, configuration, ",
    "\"conditionalDisplay\" AS conditional_display, ",
    "\"conditionalAvailabilityExpression\" AS conditional_availability_expression, ",
    "\"pageLayoutTabId\" AS page_layout_tab_id, ",
    "\"isActive\" AS is_active, \"isSystemSideEffect\" AS is_system_side_effect, ",
    "\"createdAt\" AS created_at, \"updatedAt\" AS updated_at, ",
    "\"deletedAt\" AS deleted_at"
);

const PAGE_LAYOUT_TYPES: &[&str] = &[
    "RECORD_PAGE",
    "RECORD_FORM",
    "RECORD_INDEX",
    "DASHBOARD",
    "STANDALONE_PAGE",
];

fn parse_page_layout_type(raw: Option<&str>) -> Result<Option<&'static str>, GraphQlError> {
    let Some(raw) = raw else {
        return Ok(None);
    };

    PAGE_LAYOUT_TYPES
        .iter()
        .find(|page_layout_type| Some(**page_layout_type) == Some(raw))
        .copied()
        .map(Some)
        .ok_or_else(|| {
            GraphQlError::user_input(format!(
                "pageLayoutType must be one of {}",
                PAGE_LAYOUT_TYPES.join(", ")
            ))
        })
}

fn parse_page_layout_object_metadata_id(requested: &Value) -> Result<Option<Uuid>, GraphQlError> {
    match requested.as_str() {
        None => Ok(None),
        Some(raw) => Uuid::parse_str(raw.trim())
            .map(Some)
            .map_err(|_| GraphQlError::validation("objectMetadataId must be a UUID")),
    }
}

async fn page_layout_nodes(
    pool: &PgPool,
    workspace_id: Uuid,
    page_layout_type: Option<&str>,
    object_metadata_id: Option<Uuid>,
) -> Result<Vec<Value>, GraphQlError> {
    let mut sql = format!(
        "SELECT {PAGE_LAYOUT_COLUMNS} FROM core.\"pageLayout\" \
         WHERE \"workspaceId\" = $1 AND \"deletedAt\" IS NULL"
    );
    let mut params: Vec<ViewParam> = Vec::new();

    if let Some(page_layout_type) = page_layout_type {
        params.push(ViewParam::Text(page_layout_type.to_string()));
        sql.push_str(&format!(" AND type::text = ${}", params.len() + 1));
    }

    if let Some(object_metadata_id) = object_metadata_id {
        params.push(ViewParam::Uuid(object_metadata_id));
        sql.push_str(&format!(
            " AND \"objectMetadataId\" = ${}",
            params.len() + 1
        ));
    }

    sql.push_str(" ORDER BY \"createdAt\", id");

    let mut layouts_query =
        sqlx::query_as::<_, PageLayoutRow>(sqlx::AssertSqlSafe(sql)).bind(workspace_id);

    for param in &params {
        layouts_query = match param {
            ViewParam::Uuid(value) => layouts_query.bind(*value),
            ViewParam::Text(value) => layouts_query.bind(value.clone()),
        };
    }

    let layouts = layouts_query
        .fetch_all(pool)
        .await
        .map_err(|error| GraphQlError::internal(error.to_string()))?;

    let mut tabs_by_layout: HashMap<Uuid, Vec<Value>> = HashMap::new();
    let mut widgets_by_tab: HashMap<Uuid, Vec<Value>> = HashMap::new();

    if !layouts.is_empty() {
        let layout_ids: Vec<Uuid> = layouts.iter().map(|layout| layout.id).collect();
        let tabs: Vec<PageLayoutTabRow> = sqlx::query_as(sqlx::AssertSqlSafe(format!(
            "SELECT {PAGE_LAYOUT_TAB_COLUMNS} FROM core.\"pageLayoutTab\" \
             WHERE \"workspaceId\" = $1 AND \"pageLayoutId\" = ANY($2) \
             AND \"deletedAt\" IS NULL ORDER BY position, id"
        )))
        .bind(workspace_id)
        .bind(&layout_ids)
        .fetch_all(pool)
        .await
        .map_err(|error| GraphQlError::internal(error.to_string()))?;

        if !tabs.is_empty() {
            let tab_ids: Vec<Uuid> = tabs.iter().map(|tab| tab.id).collect();
            let widgets: Vec<PageLayoutWidgetRow> = sqlx::query_as(sqlx::AssertSqlSafe(format!(
                "SELECT {PAGE_LAYOUT_WIDGET_COLUMNS} FROM core.\"pageLayoutWidget\" \
                 WHERE \"workspaceId\" = $1 AND \"pageLayoutTabId\" = ANY($2) \
                 AND \"deletedAt\" IS NULL ORDER BY \
                 CASE WHEN position->>'layoutMode' = 'VERTICAL_LIST' \
                 THEN COALESCE((position->>'index')::int, 0) ELSE 0 END, \
                 CASE WHEN position->>'layoutMode' = 'VERTICAL_LIST' \
                 THEN 0 ELSE COALESCE((\"gridPosition\"->>'row')::int, 0) END, \
                 CASE WHEN position->>'layoutMode' = 'VERTICAL_LIST' \
                 THEN 0 ELSE COALESCE((\"gridPosition\"->>'column')::int, 0) END, id"
            )))
            .bind(workspace_id)
            .bind(&tab_ids)
            .fetch_all(pool)
            .await
            .map_err(|error| GraphQlError::internal(error.to_string()))?;

            for widget in &widgets {
                widgets_by_tab
                    .entry(widget.page_layout_tab_id)
                    .or_default()
                    .push(page_layout_widget_dto(widget));
            }
        }

        for tab in &tabs {
            let mut node = page_layout_tab_dto(tab);
            let widgets = widgets_by_tab.remove(&tab.id).unwrap_or_default();

            if let Some(slot) = node.get_mut("widgets") {
                *slot = Value::Array(widgets);
            }

            tabs_by_layout
                .entry(tab.page_layout_id)
                .or_default()
                .push(node);
        }
    }

    let mut nodes = Vec::with_capacity(layouts.len());

    for layout in &layouts {
        let mut node = page_layout_dto(layout);
        let tabs = tabs_by_layout.remove(&layout.id).unwrap_or_default();

        if let Some(slot) = node.get_mut("tabs") {
            *slot = Value::Array(tabs);
        }

        nodes.push(node);
    }

    Ok(nodes)
}

async fn get_page_layouts(ctx: &OperationContext<'_>) -> Result<Value, GraphQlError> {
    let requested_type = argument_value(ctx, "pageLayoutType");
    let page_layout_type = parse_page_layout_type(requested_type.as_str())?;
    let object_metadata_id =
        parse_page_layout_object_metadata_id(&argument_value(ctx, "objectMetadataId"))?;

    page_layout_nodes(
        &ctx.state.core_pool,
        ctx.workspace_id,
        page_layout_type,
        object_metadata_id,
    )
    .await
    .map(Value::Array)
}

async fn list_ordered_page_with_options<R>(
    ctx: &OperationContext<'_>,
    table: &'static str,
    columns: &'static str,
    filter_fields: &'static [(&'static str, &'static str, &'static str)],
    max_page_size: i64,
    dto: impl Fn(&R) -> Value,
    filter_deleted_at: bool,
) -> Result<Value, GraphQlError>
where
    R: for<'r> FromRow<'r, sqlx::postgres::PgRow> + Send + Unpin,
{
    let filter = argument_value(ctx, "filter");
    let paging = argument_value(ctx, "paging");
    let pagination = parse_paging_with_max(&paging, max_page_size)?;
    let deleted_clause = if filter_deleted_at {
        " AND \"deletedAt\" IS NULL"
    } else {
        ""
    };
    let mut sql = format!(
        "SELECT {columns} FROM core.\"{table}\" \
         WHERE \"workspaceId\" = $1{deleted_clause}"
    );
    let mut params: Vec<FilterParam> = Vec::new();

    let is_view_child = matches!(
        table,
        "viewField"
            | "viewFilter"
            | "viewFilterGroup"
            | "viewSort"
            | "viewGroup"
            | "viewFieldGroup"
    );
    if table == "view" || is_view_child {
        let view_visibility =
            if let Some(user_workspace_id) = ctx.auth.and_then(|auth| auth.user_workspace_id) {
                let parameter_index = params.len() + 2;
                params.push(FilterParam::Uuid(user_workspace_id));
                format!(
                    "(visibility::text = 'WORKSPACE' OR (visibility::text = 'UNLISTED' \
                     AND \"createdByUserWorkspaceId\" = ${parameter_index}))"
                )
            } else {
                String::from("visibility::text = 'WORKSPACE'")
            };
        if table == "view" {
            sql.push_str(&format!(" AND {view_visibility}"));
        } else {
            sql.push_str(&format!(
                " AND \"viewId\" IN (SELECT id FROM core.view WHERE \"workspaceId\" = $1 \
                 AND \"deletedAt\" IS NULL AND {view_visibility})"
            ));
        }
    }

    if let Some(after) = pagination.after_id {
        let position = pagination.after_position.ok_or_else(|| {
            GraphQlError::user_input("Invalid cursor: position is required for ordered pages")
        })?;
        let position_index = params.len() + 2;
        let id_index = position_index + 1;
        sql.push_str(&format!(
            " AND (position, id) > (${position_index}, ${id_index})"
        ));
        params.push(FilterParam::Scalar(json!(position)));
        params.push(FilterParam::Uuid(after));
    }

    if let Some(before) = pagination.before_id {
        let position = pagination.before_position.ok_or_else(|| {
            GraphQlError::user_input("Invalid cursor: position is required for ordered pages")
        })?;
        let position_index = params.len() + 2;
        let id_index = position_index + 1;
        sql.push_str(&format!(
            " AND (position, id) < (${position_index}, ${id_index})"
        ));
        params.push(FilterParam::Scalar(json!(position)));
        params.push(FilterParam::Uuid(before));
    }

    push_filter_clauses(&filter, &mut sql, &mut params, filter_fields)?;

    let limit_index = params.len() + 2;
    let order = if pagination.backward { "DESC" } else { "ASC" };
    sql.push_str(&format!(
        " ORDER BY position {order}, id {order} LIMIT ${limit_index}"
    ));

    let mut rows_query =
        sqlx::query_as::<_, R>(sqlx::AssertSqlSafe(sql.to_owned())).bind(ctx.workspace_id);

    for param in &params {
        match param {
            FilterParam::Uuid(value) => rows_query = rows_query.bind(value),
            FilterParam::Scalar(Value::Bool(raw)) => rows_query = rows_query.bind(*raw),
            FilterParam::Scalar(value) if value.as_i64().is_some() => {
                rows_query = rows_query.bind(value.as_i64().unwrap_or_default())
            }
            FilterParam::Scalar(value) if value.as_f64().is_some() => {
                rows_query = rows_query.bind(value.as_f64().unwrap_or_default())
            }
            FilterParam::Scalar(value) if value.is_string() => {
                rows_query = rows_query.bind(value.as_str().unwrap_or_default().to_string())
            }
            FilterParam::Scalar(value) => rows_query = rows_query.bind(value.to_string()),
        }
    }

    rows_query = rows_query.bind(pagination.limit + 1);

    let mut rows = rows_query
        .fetch_all(&ctx.state.core_pool)
        .await
        .map_err(|error| GraphQlError::internal(error.to_string()))?;
    let has_more_items = rows.len() as i64 > pagination.limit;
    rows.truncate(pagination.limit as usize);

    if pagination.backward {
        rows.reverse();
    }

    let nodes: Vec<Value> = rows.iter().map(dto).collect();

    Ok(cursor_connection(
        &nodes,
        &pagination,
        has_more_items,
        &crate::metadata::names::capitalize(table),
    ))
}

const DEFAULT_METADATA_PAGE_SIZE: i64 = 10;
const MAX_METADATA_PAGE_SIZE: i64 = 1000;
const MAX_COMMAND_MENU_PAGE_SIZE: i64 = 500;

struct PageCursor {
    id: Uuid,
    position: Option<f64>,
}

#[derive(Debug)]
struct ParsedPaging {
    limit: i64,
    backward: bool,
    after_id: Option<Uuid>,
    before_id: Option<Uuid>,
    after_position: Option<f64>,
    before_position: Option<f64>,
}

fn parse_paging(paging: &Value) -> Result<ParsedPaging, GraphQlError> {
    parse_paging_with_max(paging, MAX_METADATA_PAGE_SIZE)
}

fn parse_paging_with_max(paging: &Value, max_page_size: i64) -> Result<ParsedPaging, GraphQlError> {
    let Some(object) = paging.as_object() else {
        return Err(GraphQlError::user_input("paging must be an object"));
    };

    for key in ["first", "last"] {
        if object
            .get(key)
            .is_some_and(|value| !value.is_null() && value.as_i64().is_none())
        {
            return Err(GraphQlError::user_input(format!(
                "paging.{key} must be an integer"
            )));
        }
    }

    for key in ["after", "before"] {
        if object
            .get(key)
            .is_some_and(|value| !value.is_null() && !value.is_string())
        {
            return Err(GraphQlError::user_input(format!(
                "paging.{key} must be a string"
            )));
        }
    }

    let first = object.get("first").and_then(Value::as_i64);
    let last = object.get("last").and_then(Value::as_i64);
    let after = object.get("after").and_then(Value::as_str);
    let before = object.get("before").and_then(Value::as_str);

    if first.is_some() && last.is_some() {
        return Err(GraphQlError::user_input("Cannot use both first and last"));
    }

    if first.is_some() && before.is_some() {
        return Err(GraphQlError::user_input("Cannot use first with before"));
    }

    if last.is_some() && after.is_some() {
        return Err(GraphQlError::user_input("Cannot use last with after"));
    }

    if after.is_some() && before.is_some() {
        return Err(GraphQlError::user_input("Cannot use both after and before"));
    }

    if first.is_some_and(|value| value < 0) || last.is_some_and(|value| value < 0) {
        return Err(GraphQlError::user_input("Page size cannot be negative"));
    }

    let limit = first.or(last).unwrap_or(DEFAULT_METADATA_PAGE_SIZE);

    if limit > max_page_size {
        return Err(GraphQlError::user_input(format!(
            "Requested page size of {limit} exceeds the maximum size of {max_page_size}"
        )));
    }

    let after_cursor = after.map(decode_cursor).transpose()?;
    let before_cursor = before.map(decode_cursor).transpose()?;

    Ok(ParsedPaging {
        limit,
        backward: last.is_some() || before.is_some(),
        after_id: after_cursor.as_ref().map(|cursor| cursor.id),
        before_id: before_cursor.as_ref().map(|cursor| cursor.id),
        after_position: after_cursor.and_then(|cursor| cursor.position),
        before_position: before_cursor.and_then(|cursor| cursor.position),
    })
}

async fn list_page(
    ctx: &OperationContext<'_>,
    table: &str,
    filter_fields: &[(&str, &str, &str)],
) -> Result<Value, GraphQlError> {
    let filter = argument_value(ctx, "filter");
    let paging = argument_value(ctx, "paging");

    let pagination = parse_paging(&paging)?;

    let soft_delete = matches!(table, "application" | "view");

    let mut sql = format!(
        "SELECT id FROM core.\"{table}\" WHERE \"workspaceId\" = $1{}",
        if soft_delete {
            " AND \"deletedAt\" IS NULL"
        } else {
            ""
        }
    );

    let mut params: Vec<FilterParam> = Vec::new();

    if let Some(after) = pagination.after_id {
        sql.push_str(" AND id < $2");

        params.push(FilterParam::Uuid(after));
    }

    if let Some(before) = pagination.before_id {
        let placeholder = params.len() + 2;

        sql.push_str(&format!(" AND id > ${placeholder}"));

        params.push(FilterParam::Uuid(before));
    }

    push_filter_clauses(&filter, &mut sql, &mut params, filter_fields)?;

    let limit_index = params.len() + 2;

    let order = if pagination.backward { "ASC" } else { "DESC" };

    sql.push_str(&format!(" ORDER BY id {order} LIMIT ${limit_index}"));

    let mut rows_query =
        sqlx::query_as::<_, (Uuid,)>(sqlx::AssertSqlSafe(sql.to_owned())).bind(ctx.workspace_id);

    for param in &params {
        match param {
            FilterParam::Uuid(value) => rows_query = rows_query.bind(value),
            FilterParam::Scalar(Value::Bool(raw)) => rows_query = rows_query.bind(*raw),
            FilterParam::Scalar(value) if value.as_i64().is_some() => {
                rows_query = rows_query.bind(value.as_i64().unwrap_or_default())
            }
            FilterParam::Scalar(value) if value.as_f64().is_some() => {
                rows_query = rows_query.bind(value.as_f64().unwrap_or_default())
            }
            FilterParam::Scalar(value) if value.is_string() => {
                rows_query = rows_query.bind(value.as_str().unwrap_or_default().to_string())
            }
            FilterParam::Scalar(value) => rows_query = rows_query.bind(value.to_string()),
        }
    }

    rows_query = rows_query.bind(pagination.limit + 1);

    let rows = rows_query
        .fetch_all(&ctx.state.core_pool)
        .await
        .map_err(|error| GraphQlError::internal(error.to_string()))?;

    let has_more_items = rows.len() as i64 > pagination.limit;

    let mut page: Vec<Uuid> = rows
        .into_iter()
        .take(pagination.limit as usize)
        .map(|(id,)| id)
        .collect();

    if pagination.backward {
        page.reverse();
    }

    let flat_maps = load_flat_maps(ctx.state, ctx.workspace_id).await?;

    let nodes: Vec<Value> = match table {
        "objectMetadata" => page
            .iter()
            .filter_map(|id| flat_maps.object_metadata_maps.find_by_id(&id.to_string()))
            .map(|object| object_dto(object, &flat_maps))
            .collect(),
        _ => page
            .iter()
            .filter_map(|id| flat_maps.field_metadata_maps.find_by_id(&id.to_string()))
            .map(|field| field_dto(field, &flat_maps))
            .collect(),
    };

    Ok(cursor_connection(
        &nodes,
        &pagination,
        has_more_items,
        if table == "objectMetadata" {
            "Object"
        } else {
            "Field"
        },
    ))
}

async fn get_object(ctx: &OperationContext<'_>) -> Result<Value, GraphQlError> {
    let id = argument_value(ctx, "id");

    let id = id
        .as_str()
        .ok_or_else(|| GraphQlError::validation("id must be a string"))?;

    let id = require_uuid_like(id)?;

    let flat_maps = load_flat_maps(ctx.state, ctx.workspace_id).await?;

    flat_maps
        .object_metadata_maps
        .find_by_id(&id)
        .map(|object| object_dto(object, &flat_maps))
        .ok_or_else(|| {
            GraphQlError::not_found(format!("Unable to find ObjectMetadataEntity with id: {id}"))
        })
}

async fn get_field(ctx: &OperationContext<'_>) -> Result<Value, GraphQlError> {
    let id = argument_value(ctx, "id");

    let id = id
        .as_str()
        .ok_or_else(|| GraphQlError::validation("id must be a string"))?;

    let id = require_uuid_like(id)?;

    let flat_maps = load_flat_maps(ctx.state, ctx.workspace_id).await?;

    flat_maps
        .field_metadata_maps
        .find_by_id(&id)
        .map(|field| field_dto(field, &flat_maps))
        .ok_or_else(|| {
            GraphQlError::not_found(format!("Unable to find FieldMetadataEntity with id: {id}"))
        })
}

fn argument_value(ctx: &OperationContext<'_>, name: &str) -> Value {
    ctx.selection
        .argument(name)
        .cloned()
        .or_else(|| ctx.variables.get(name).cloned())
        .or_else(|| super::selection::argument_default(&ctx.selection.name, name))
        .unwrap_or_else(|| json!({}))
}

fn decode_cursor(cursor: &str) -> Result<PageCursor, GraphQlError> {
    let decoded = base64url_decode(cursor)
        .ok_or_else(|| GraphQlError::user_input(format!("Invalid cursor: {cursor}")))?;

    let value: Value = serde_json::from_slice(&decoded)
        .map_err(|_| GraphQlError::user_input(format!("Invalid cursor: {cursor}")))?;

    let id = value
        .get("id")
        .and_then(Value::as_str)
        .ok_or_else(|| GraphQlError::user_input(format!("Invalid cursor: {cursor}")))?;

    let id = Uuid::parse_str(id)
        .map_err(|_| GraphQlError::user_input(format!("Invalid cursor: {cursor}")))?;
    let position = match value.get("position") {
        None => None,
        Some(Value::Number(number)) => Some(
            number
                .as_f64()
                .ok_or_else(|| GraphQlError::user_input(format!("Invalid cursor: {cursor}")))?,
        ),
        Some(_) => {
            return Err(GraphQlError::user_input(format!(
                "Invalid cursor: {cursor}"
            )))
        }
    };

    Ok(PageCursor { id, position })
}

fn base64url_decode(input: &str) -> Option<Vec<u8>> {
    use base64::Engine;

    base64::engine::general_purpose::URL_SAFE_NO_PAD
        .decode(input)
        .or_else(|_| base64::engine::general_purpose::URL_SAFE.decode(input))
        .ok()
}

fn base64url_encode(bytes: &[u8]) -> String {
    use base64::Engine;

    base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(bytes)
}

fn cursor_connection(
    nodes: &[Value],
    pagination: &ParsedPaging,
    has_more_items: bool,
    object_type: &str,
) -> Value {
    let edges: Vec<Value> = nodes
        .iter()
        .map(|node| {
            let id = node.get("id").and_then(Value::as_str).unwrap_or_default();
            let mut cursor = json!({ "id": id });

            if let Some(position) = node.get("position").and_then(Value::as_f64) {
                cursor["position"] = json!(position);
            }

            json!({
                "__typename": format!("{object_type}Edge"),
                "node": node,
                "cursor": base64url_encode(cursor.to_string().as_bytes())
            })
        })
        .collect();

    let has_next_page = if pagination.backward {
        pagination.before_id.is_some()
    } else {
        has_more_items
    };

    let has_previous_page = if pagination.backward {
        has_more_items
    } else {
        pagination.after_id.is_some()
    };

    json!({
        "__typename": format!("{object_type}Connection"),
        "edges": edges,
        "pageInfo": {
            "__typename": "PageInfo",
            "hasNextPage": has_next_page,
            "hasPreviousPage": has_previous_page,
            "startCursor": edges.first().and_then(|edge| edge.get("cursor")).cloned().unwrap_or(Value::Null),
            "endCursor": edges.last().and_then(|edge| edge.get("cursor")).cloned().unwrap_or(Value::Null)
        },
        "totalCount": nodes.len()
    })
}

enum FilterParam {
    Uuid(Uuid),
    Scalar(Value),
}

enum FilterCondition {
    Comparison {
        column: String,
        kind: String,
        operator: String,
        value: Value,
        inverted_boolean: bool,
    },
    Nullity {
        column: String,
        negated: bool,
    },
    In {
        column: String,
        kind: String,
        values: Vec<Value>,
        negated: bool,
    },
    AlwaysFalse,
    And(Vec<FilterCondition>),
    Or(Vec<FilterCondition>),
}

fn build_filter_conditions(
    filter: &Value,
    columns: &[(&str, &str, &str)],
) -> Result<Vec<FilterCondition>, GraphQlError> {
    let Some(object) = filter.as_object() else {
        return if filter.is_null() {
            Ok(Vec::new())
        } else {
            Err(GraphQlError::user_input("filter must be an object"))
        };
    };

    let mut conditions = Vec::new();

    for (field, value) in object {
        if field == "and" {
            let Some(items) = value.as_array() else {
                return Err(GraphQlError::user_input(
                    "Filter operator \"and\" expects an array of filters",
                ));
            };

            let mut branches = Vec::new();

            for item in items {
                branches.extend(build_filter_conditions(item, columns)?);
            }

            if !branches.is_empty() {
                conditions.push(FilterCondition::And(branches));
            }

            continue;
        }

        if field == "or" {
            let Some(items) = value.as_array() else {
                return Err(GraphQlError::user_input(
                    "Filter operator \"or\" expects an array of filters",
                ));
            };

            let mut branches = Vec::new();

            for item in items {
                let inner = build_filter_conditions(item, columns)?;

                if inner.is_empty() {
                    continue;
                }

                if inner.len() == 1 {
                    branches.push(
                        inner
                            .into_iter()
                            .next()
                            .unwrap_or(FilterCondition::AlwaysFalse),
                    );
                } else {
                    branches.push(FilterCondition::And(inner));
                }
            }

            if !branches.is_empty() {
                conditions.push(FilterCondition::Or(branches));
            }

            continue;
        }

        let Some((_, column, kind)) = columns.iter().find(|(name, _, _)| *name == field) else {
            return Err(GraphQlError::user_input(format!(
                "Unknown filter field: {field}"
            )));
        };

        let Some(comparison) = value.as_object() else {
            return Err(GraphQlError::user_input(format!(
                "Filter value for {field} must be an object"
            )));
        };

        for (operator, comparison_value) in comparison {
            let condition = match operator.as_str() {
                "eq" | "neq" | "gt" | "gte" | "lt" | "lte" | "like" | "notLike" | "iLike"
                | "notILike" => {
                    let sql_operator = match operator.as_str() {
                        "eq" => "=",
                        "neq" => "!=",
                        "gt" => ">",
                        "gte" => ">=",
                        "lt" => "<",
                        "lte" => "<=",
                        "like" => "LIKE",
                        "notLike" => "NOT LIKE",
                        "iLike" => "ILIKE",
                        _ => "NOT ILIKE",
                    };

                    if *kind == "boolean" && !comparison_value.is_boolean() {
                        return Err(GraphQlError::user_input(format!(
                            "Filter value for {field} must be a boolean"
                        )));
                    }

                    if *kind == "uuid" && !comparison_value.is_string() {
                        return Err(GraphQlError::user_input(format!(
                            "Filter value for {field} must be a uuid"
                        )));
                    }

                    FilterCondition::Comparison {
                        column: (*column).to_string(),
                        kind: (*kind).to_string(),
                        operator: sql_operator.to_string(),
                        value: comparison_value.clone(),
                        inverted_boolean: field == "isUIReadOnly",
                    }
                }
                "is" | "isNot" => {
                    if comparison_value.is_null() {
                        FilterCondition::Nullity {
                            column: (*column).to_string(),
                            negated: operator == "isNot",
                        }
                    } else {
                        FilterCondition::Comparison {
                            column: (*column).to_string(),
                            kind: (*kind).to_string(),
                            operator: if operator == "is" { "=" } else { "!=" }.to_string(),
                            value: comparison_value.clone(),
                            inverted_boolean: field == "isUIReadOnly",
                        }
                    }
                }
                "in" | "notIn" => {
                    let Some(items) = comparison_value.as_array() else {
                        return Err(GraphQlError::user_input(format!(
                            "Filter operator \"{operator}\" expects an array for {field}"
                        )));
                    };

                    if items.is_empty() && operator == "in" {
                        FilterCondition::AlwaysFalse
                    } else {
                        FilterCondition::In {
                            column: (*column).to_string(),
                            kind: (*kind).to_string(),
                            values: items.clone(),
                            negated: operator == "notIn",
                        }
                    }
                }
                other => {
                    return Err(GraphQlError::user_input(format!(
                        "Unknown filter operator: {other}"
                    )))
                }
            };

            conditions.push(condition);
        }
    }

    Ok(conditions)
}

fn push_filter_clauses(
    filter: &Value,
    sql: &mut String,
    params: &mut Vec<FilterParam>,
    columns: &[(&str, &str, &str)],
) -> Result<(), GraphQlError> {
    let conditions = build_filter_conditions(filter, columns)?;

    for condition in &conditions {
        sql.push_str(" AND ");

        emit_condition(condition, sql, params)?;
    }

    Ok(())
}

fn emit_condition(
    condition: &FilterCondition,
    sql: &mut String,
    params: &mut Vec<FilterParam>,
) -> Result<(), GraphQlError> {
    match condition {
        FilterCondition::AlwaysFalse => {
            sql.push_str("1 = 0");

            Ok(())
        }
        FilterCondition::Nullity { column, negated } => {
            let predicate = if *negated { "IS NOT NULL" } else { "IS NULL" };

            sql.push_str(&format!("\"{column}\" {predicate}"));

            Ok(())
        }
        FilterCondition::Comparison {
            column,
            kind,
            operator,
            value,
            inverted_boolean,
        } => {
            let rendered = if *inverted_boolean {
                value
                    .as_bool()
                    .map(|raw| Value::Bool(!raw))
                    .unwrap_or_else(|| value.clone())
            } else {
                value.clone()
            };

            let parameter_index = params.len() + 2;
            let column_sql = if *kind == "enum" {
                format!("\"{column}\"::text")
            } else {
                format!("\"{column}\"")
            };

            push_param(params, kind, &rendered, column)?;

            sql.push_str(&format!("{column_sql} {operator} ${parameter_index}"));

            Ok(())
        }
        FilterCondition::In {
            column,
            kind,
            values,
            negated,
        } => {
            if values.is_empty() {
                sql.push_str(if *negated { "1 = 1" } else { "1 = 0" });

                return Ok(());
            }

            let predicate = if *negated { "NOT IN" } else { "IN" };
            let column_sql = if *kind == "enum" {
                format!("\"{column}\"::text")
            } else {
                format!("\"{column}\"")
            };

            sql.push_str(&format!("{column_sql} {predicate} ("));

            for (index, item) in values.iter().enumerate() {
                if index > 0 {
                    sql.push_str(", ");
                }

                let parameter_index = params.len() + 2;

                push_param(params, kind, item, column)?;

                sql.push_str(&format!("${parameter_index}"));
            }

            sql.push(')');

            Ok(())
        }
        FilterCondition::And(branches) => emit_group("AND", branches, sql, params),
        FilterCondition::Or(branches) => emit_group("OR", branches, sql, params),
    }
}

fn emit_group(
    joiner: &str,
    branches: &[FilterCondition],
    sql: &mut String,
    params: &mut Vec<FilterParam>,
) -> Result<(), GraphQlError> {
    if branches.is_empty() {
        sql.push_str("1 = 1");

        return Ok(());
    }

    sql.push('(');

    for (index, branch) in branches.iter().enumerate() {
        if index > 0 {
            sql.push_str(&format!(" {joiner} "));
        }

        emit_condition(branch, sql, params)?;
    }

    sql.push(')');

    Ok(())
}

fn push_param(
    params: &mut Vec<FilterParam>,
    kind: &str,
    value: &Value,
    column: &str,
) -> Result<(), GraphQlError> {
    if kind == "uuid" {
        let raw = value.as_str().ok_or_else(|| {
            GraphQlError::user_input(format!("Filter value for {column} must be a uuid"))
        })?;

        let parsed = Uuid::parse_str(raw).map_err(|_| {
            GraphQlError::user_input(format!("Filter value for {column} must be a uuid"))
        })?;

        params.push(FilterParam::Uuid(parsed));

        return Ok(());
    }

    if value.is_null() {
        return Err(GraphQlError::user_input(format!(
            "Filter value for {column} must not be null"
        )));
    }

    if kind == "boolean" && !value.is_boolean() {
        return Err(GraphQlError::user_input(format!(
            "Filter value for {column} must be a boolean"
        )));
    }

    if matches!(kind, "string" | "enum") && !value.is_string() {
        return Err(GraphQlError::user_input(format!(
            "Filter value for {column} must be a string"
        )));
    }

    params.push(FilterParam::Scalar(value.clone()));

    Ok(())
}

#[derive(FromRow)]
struct WebhookRow {
    id: Uuid,
    target_url: String,
    operations: Vec<String>,
    description: Option<String>,
    secret: String,
    application_id: Uuid,
    created_at: DateTime<Utc>,
    updated_at: DateTime<Utc>,
}

fn require_webhook_uuid(value: &str) -> Result<Uuid, GraphQlError> {
    Uuid::parse_str(value).map_err(|_| GraphQlError::validation("id must be a valid UUID"))
}

pub(super) fn trim_and_collapse_whitespaces(value: &str) -> String {
    value.split_whitespace().collect::<Vec<&str>>().join(" ")
}

fn normalize_target_url(value: &str) -> String {
    match Url::parse(value) {
        Ok(url) => url.to_string(),
        Err(_) => value.to_string(),
    }
}

#[allow(clippy::type_complexity)]
async fn find_webhook_row(
    ctx: &OperationContext<'_>,
    id: Uuid,
) -> Result<Option<WebhookRow>, GraphQlError> {
    let row = sqlx::query_as::<_, WebhookRow>(
        "SELECT id, \"targetUrl\", operations, description, secret, \"applicationId\", \
         \"createdAt\", \"updatedAt\" FROM core.webhook \
         WHERE id = $1 AND \"workspaceId\" = $2 AND \"deletedAt\" IS NULL",
    )
    .bind(id)
    .bind(ctx.workspace_id)
    .fetch_optional(&ctx.state.core_pool)
    .await
    .map_err(|error| GraphQlError::internal(error.to_string()))?;

    Ok(row)
}

async fn list_webhooks(ctx: &OperationContext<'_>) -> Result<Value, GraphQlError> {
    let rows = sqlx::query_as::<_, WebhookRow>(
        "SELECT id, \"targetUrl\", operations, description, secret, \"applicationId\", \
         \"createdAt\", \"updatedAt\" FROM core.webhook \
         WHERE \"workspaceId\" = $1 AND \"deletedAt\" IS NULL \
         ORDER BY \"createdAt\" ASC, id ASC",
    )
    .bind(ctx.workspace_id)
    .fetch_all(&ctx.state.core_pool)
    .await
    .map_err(|error| GraphQlError::internal(error.to_string()))?;

    Ok(Value::Array(
        rows.iter().map(webhook_dto).collect::<Vec<Value>>(),
    ))
}

async fn get_webhook(ctx: &OperationContext<'_>) -> Result<Value, GraphQlError> {
    let id = argument_value(ctx, "id");
    let id = id
        .as_str()
        .ok_or_else(|| GraphQlError::validation("id must be a string"))?;
    let id = require_webhook_uuid(id)?;

    Ok(find_webhook_row(ctx, id)
        .await?
        .map(|row| webhook_dto(&row))
        .unwrap_or(Value::Null))
}

async fn create_webhook(ctx: &OperationContext<'_>) -> Result<Value, GraphQlError> {
    let input = input_argument(ctx.selection, ctx.variables);
    let input = input
        .as_object()
        .ok_or_else(|| GraphQlError::user_input("input is required"))?;
    let applications = resolve_applications(ctx.state, ctx.workspace_id).await?;
    let role_id = optional_string(input, "roleId")?
        .filter(|role_id| !role_id.trim().is_empty())
        .ok_or_else(|| GraphQlError::user_input("A role is required to create a webhook"))?;
    let target_url = optional_string(input, "targetUrl")?
        .map(|target_url| normalize_target_url(&trim_and_collapse_whitespaces(&target_url)))
        .filter(|target_url| !target_url.is_empty())
        .ok_or_else(|| GraphQlError::user_input("targetUrl must not be empty"))?;
    let operations = input
        .get("operations")
        .and_then(Value::as_array)
        .ok_or_else(|| GraphQlError::user_input("operations must be an array of strings"))?
        .iter()
        .map(|operation| {
            operation
                .as_str()
                .map(str::to_string)
                .ok_or_else(|| GraphQlError::user_input("operations must be an array of strings"))
        })
        .collect::<Result<Vec<String>, GraphQlError>>()?;
    let description = optional_string(input, "description")?
        .map(|description| trim_and_collapse_whitespaces(&description));
    let secret = optional_string(input, "secret")?
        .filter(|secret| !secret.is_empty())
        .unwrap_or_else(generate_webhook_secret);
    let id = match optional_string(input, "id")? {
        Some(id) => require_webhook_uuid(&id)?,
        None => Uuid::new_v4(),
    };

    let role_id = require_webhook_uuid(&role_id)?;
    let role_is_system_side_effect = load_webhook_role(ctx, role_id).await?;

    let mut transaction = ctx
        .state
        .core_pool
        .begin()
        .await
        .map_err(|error| GraphQlError::internal(error.to_string()))?;

    let row: (Uuid, DateTime<Utc>, DateTime<Utc>) = sqlx::query_as(
        "INSERT INTO core.webhook (id, \"targetUrl\", operations, description, secret, \
         \"workspaceId\", \"applicationId\", \"universalIdentifier\") \
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8) \
         RETURNING id, \"createdAt\", \"updatedAt\"",
    )
    .bind(id)
    .bind(&target_url)
    .bind(&operations)
    .bind(&description)
    .bind(&secret)
    .bind(ctx.workspace_id)
    .bind(applications.custom_id)
    .bind(id.to_string())
    .fetch_one(&mut *transaction)
    .await
    .map_err(|error| GraphQlError::internal(error.to_string()))?;

    insert_webhook_role_target(
        &mut transaction,
        ctx.workspace_id,
        applications.custom_id,
        id,
        role_id,
        role_is_system_side_effect,
    )
    .await?;

    transaction
        .commit()
        .await
        .map_err(|error| GraphQlError::internal(error.to_string()))?;

    Ok(json!({
        "id": row.0.to_string(),
        "targetUrl": target_url,
        "operations": operations,
        "description": description,
        "secret": secret,
        "applicationId": applications.custom_id.to_string(),
        "createdAt": format_timestamp(row.1),
        "updatedAt": format_timestamp(row.2),
        "deletedAt": Value::Null,
    }))
}

async fn update_webhook(ctx: &OperationContext<'_>) -> Result<Value, GraphQlError> {
    let input = input_argument(ctx.selection, ctx.variables);
    let input = input
        .as_object()
        .ok_or_else(|| GraphQlError::user_input("input is required"))?;
    let id = optional_string(input, "id")?
        .filter(|id| !id.trim().is_empty())
        .ok_or_else(|| GraphQlError::user_input("The id of the webhook to update is required"))?;
    let id = require_webhook_uuid(&id)?;
    let update = input
        .get("update")
        .and_then(Value::as_object)
        .ok_or_else(|| GraphQlError::user_input("update is required"))?;

    let current = find_webhook_row(ctx, id)
        .await?
        .ok_or_else(|| GraphQlError::not_found("Webhook not found"))?;

    let mut target_url = current.target_url.clone();
    let mut operations = current.operations.clone();
    let mut description = current.description.clone();
    let mut secret = current.secret.clone();

    if let Some(value) = optional_string(update, "targetUrl")? {
        target_url = normalize_target_url(&trim_and_collapse_whitespaces(&value));
    }
    if let Some(value) = update.get("operations") {
        operations = value
            .as_array()
            .ok_or_else(|| GraphQlError::user_input("operations must be an array of strings"))?
            .iter()
            .map(|operation| {
                operation.as_str().map(str::to_string).ok_or_else(|| {
                    GraphQlError::user_input("operations must be an array of strings")
                })
            })
            .collect::<Result<Vec<String>, GraphQlError>>()?;
    }
    if update.contains_key("description") {
        description = optional_string(update, "description")?
            .map(|description| trim_and_collapse_whitespaces(&description));
    }
    if let Some(value) = optional_string(update, "secret")? {
        if !value.is_empty() {
            secret = value;
        }
    }

    let requested_role_id = match optional_string(update, "roleId")? {
        Some(role_id) if !role_id.trim().is_empty() => Some(require_webhook_uuid(&role_id)?),
        _ => None,
    };
    let bound_role_id = find_webhook_role_id(ctx, id).await?;
    let rebinding = match requested_role_id {
        Some(role_id) if Some(role_id) != bound_role_id => {
            Some((role_id, load_webhook_role(ctx, role_id).await?))
        }
        _ => None,
    };

    let mut transaction = ctx
        .state
        .core_pool
        .begin()
        .await
        .map_err(|error| GraphQlError::internal(error.to_string()))?;

    let updated_at: (DateTime<Utc>,) = sqlx::query_as(
        "UPDATE core.webhook SET \"targetUrl\" = $3, operations = $4, description = $5, \
         secret = $6, \"updatedAt\" = now() WHERE id = $1 AND \"workspaceId\" = $2 \
         AND \"deletedAt\" IS NULL RETURNING \"updatedAt\"",
    )
    .bind(id)
    .bind(ctx.workspace_id)
    .bind(&target_url)
    .bind(&operations)
    .bind(&description)
    .bind(&secret)
    .fetch_one(&mut *transaction)
    .await
    .map_err(|error| GraphQlError::internal(error.to_string()))?;

    if let Some((role_id, is_system_side_effect)) = rebinding {
        sqlx::query(
            "DELETE FROM core.\"roleTarget\" WHERE \"webhookId\" = $1 AND \"workspaceId\" = $2 \
             AND \"isSystemSideEffect\" = false",
        )
        .bind(id)
        .bind(ctx.workspace_id)
        .execute(&mut *transaction)
        .await
        .map_err(|error| GraphQlError::internal(error.to_string()))?;

        insert_webhook_role_target(
            &mut transaction,
            ctx.workspace_id,
            current.application_id,
            id,
            role_id,
            is_system_side_effect,
        )
        .await?;
    }

    transaction
        .commit()
        .await
        .map_err(|error| GraphQlError::internal(error.to_string()))?;

    Ok(json!({
        "id": id.to_string(),
        "targetUrl": target_url,
        "operations": operations,
        "description": description,
        "secret": secret,
        "applicationId": current.application_id.to_string(),
        "createdAt": format_timestamp(current.created_at),
        "updatedAt": format_timestamp(updated_at.0),
        "deletedAt": Value::Null,
    }))
}

async fn delete_webhook(ctx: &OperationContext<'_>) -> Result<Value, GraphQlError> {
    let id = argument_value(ctx, "id");
    let id = id
        .as_str()
        .ok_or_else(|| GraphQlError::validation("id must be a string"))?;
    let id = require_webhook_uuid(id)?;
    let current = find_webhook_row(ctx, id)
        .await?
        .ok_or_else(|| GraphQlError::not_found("Webhook not found"))?;

    sqlx::query(
        "DELETE FROM core.\"roleTarget\" WHERE \"webhookId\" = $1 AND \"workspaceId\" = $2",
    )
    .bind(id)
    .bind(ctx.workspace_id)
    .execute(&ctx.state.core_pool)
    .await
    .map_err(|error| GraphQlError::internal(error.to_string()))?;

    sqlx::query("DELETE FROM core.webhook WHERE id = $1 AND \"workspaceId\" = $2")
        .bind(id)
        .bind(ctx.workspace_id)
        .execute(&ctx.state.core_pool)
        .await
        .map_err(|error| GraphQlError::internal(error.to_string()))?;

    Ok(webhook_dto(&current))
}

async fn load_webhook_role(
    ctx: &OperationContext<'_>,
    role_id: Uuid,
) -> Result<bool, GraphQlError> {
    let role: Option<(bool,)> = sqlx::query_as(
        "SELECT \"isSystemSideEffect\" FROM core.role WHERE id = $1 AND \"workspaceId\" = $2",
    )
    .bind(role_id)
    .bind(ctx.workspace_id)
    .fetch_optional(&ctx.state.core_pool)
    .await
    .map_err(|error| GraphQlError::internal(error.to_string()))?;

    match role {
        Some((is_system_side_effect,)) => Ok(is_system_side_effect),
        None => Err(GraphQlError::user_input(format!(
            "Role {role_id} not found"
        ))),
    }
}

async fn find_webhook_role_id(
    ctx: &OperationContext<'_>,
    webhook_id: Uuid,
) -> Result<Option<Uuid>, GraphQlError> {
    let bound: Option<(Uuid,)> = sqlx::query_as(
        "SELECT \"roleId\" FROM core.\"roleTarget\" WHERE \"webhookId\" = $1 \
         AND \"workspaceId\" = $2 AND \"isSystemSideEffect\" = false \
         ORDER BY \"createdAt\", id LIMIT 1",
    )
    .bind(webhook_id)
    .bind(ctx.workspace_id)
    .fetch_optional(&ctx.state.core_pool)
    .await
    .map_err(|error| GraphQlError::internal(error.to_string()))?;

    Ok(bound.map(|(role_id,)| role_id))
}

async fn insert_webhook_role_target(
    transaction: &mut sqlx::PgConnection,
    workspace_id: Uuid,
    application_id: Uuid,
    webhook_id: Uuid,
    role_id: Uuid,
    is_system_side_effect: bool,
) -> Result<(), GraphQlError> {
    let inserted = sqlx::query(
        "INSERT INTO core.\"roleTarget\" (\"workspaceId\", \"roleId\", \"webhookId\", \
         \"universalIdentifier\", \"applicationId\", \"isSystemSideEffect\") \
         VALUES ($1, $2, $3, $4, $5, $6)",
    )
    .bind(workspace_id)
    .bind(role_id)
    .bind(webhook_id)
    .bind(Uuid::new_v4())
    .bind(application_id)
    .bind(is_system_side_effect)
    .execute(&mut *transaction)
    .await
    .map_err(|error| GraphQlError::internal(error.to_string()))?;

    if inserted.rows_affected() != 1 {
        return Err(GraphQlError::internal(
            "Failed to bind the role to the webhook",
        ));
    }

    Ok(())
}

fn webhook_dto(row: &WebhookRow) -> Value {
    json!({
        "id": row.id.to_string(),
        "targetUrl": row.target_url,
        "operations": row.operations,
        "description": row.description,
        "secret": row.secret,
        "applicationId": row.application_id.to_string(),
        "createdAt": format_timestamp(row.created_at),
        "updatedAt": format_timestamp(row.updated_at),
        "deletedAt": Value::Null,
    })
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::add_to_create;
    use super::field_entity;
    use super::is_public_metadata_root_field;
    use super::object_entity;
    use super::origin_hostname;
    use super::parse_paging;
    use super::parse_paging_with_max;
    use super::project;
    use super::push_filter_clauses;
    use super::workspace_labels_from_origin;
    use super::FilterParam;
    use super::ResponsePayload;
    use super::COMMAND_MENU_ITEM_FILTER_FIELDS;
    use super::DEFAULT_METADATA_PAGE_SIZE;
    use super::MAX_COMMAND_MENU_PAGE_SIZE;
    use super::MAX_METADATA_PAGE_SIZE;
    const MAX_VIEW_PAGE_SIZE: i64 = 200;
    const MAX_VIEW_FIELD_PAGE_SIZE: i64 = 2000;
    use crate::metadata::actions::MetadataName;
    use crate::metadata::actions::UniversalAction;
    use crate::metadata::actions::UniversalFlatEntity;
    use crate::metadata::api::graphql::FieldSelection;
    use crate::metadata::api::service::build_options;
    use crate::metadata::api::service::command_menu_item_dto;
    use crate::metadata::api::service::compute_api_from_to_maps;
    use crate::metadata::api::service::infer_deletion_for_deletes;
    use crate::metadata::api::service::resolve_view_name;
    use crate::metadata::api::service::view_dto;
    use crate::metadata::api::service::view_field_dto;
    use crate::metadata::api::service::CommandMenuItemRow;
    use crate::metadata::api::service::ViewFieldRow;
    use crate::metadata::api::service::ViewRow;

    #[test]
    fn view_paging_honors_frontend_limits_and_enforces_collection_caps() {
        let views = parse_paging_with_max(&json!({ "first": 200 }), MAX_VIEW_PAGE_SIZE)
            .expect("the frontend view page is accepted");
        let fields = parse_paging_with_max(&json!({ "first": 2000 }), MAX_VIEW_FIELD_PAGE_SIZE)
            .expect("the frontend view field page is accepted");
        let objects = parse_paging(&json!({ "first": 100 })).expect("metadata paging is unchanged");

        assert_eq!(views.limit, 200);
        assert_eq!(fields.limit, 2000);
        assert_eq!(objects.limit, 100);

        for (limit, cap) in [(201, MAX_VIEW_PAGE_SIZE), (2001, MAX_VIEW_FIELD_PAGE_SIZE)] {
            let error = parse_paging_with_max(&json!({ "first": limit }), cap)
                .expect_err("pages above the collection cap are rejected");
            assert_eq!(error.code, "BAD_USER_INPUT");
            assert_eq!(
                error.message,
                format!("Requested page size of {limit} exceeds the maximum size of {cap}")
            );
        }

        let error = parse_paging(&json!({ "first": MAX_METADATA_PAGE_SIZE + 1 }))
            .expect_err("the existing metadata cap remains authoritative");
        assert_eq!(error.code, "BAD_USER_INPUT");
    }

    #[test]
    fn view_paging_rejects_invalid_combinations_consistently() {
        for paging in [
            json!({ "first": 1, "last": 1 }),
            json!({ "first": 1, "before": "cursor" }),
            json!({ "last": 1, "after": "cursor" }),
            json!({ "after": "cursor", "before": "cursor" }),
            json!({ "first": -1 }),
            json!({ "last": -1 }),
        ] {
            let existing = parse_paging(&paging).expect_err("invalid metadata paging");
            let views = parse_paging_with_max(&paging, MAX_VIEW_PAGE_SIZE)
                .expect_err("invalid view paging");
            let fields = parse_paging_with_max(&paging, MAX_VIEW_FIELD_PAGE_SIZE)
                .expect_err("invalid view field paging");

            assert_eq!(views.code, existing.code);
            assert_eq!(views.message, existing.message);
            assert_eq!(fields.code, existing.code);
            assert_eq!(fields.message, existing.message);
        }
    }

    #[test]
    fn command_menu_item_projection_matches_frontend_fields() {
        let item = command_menu_item_dto(&CommandMenuItemRow {
            id: uuid::Uuid::from_u128(1),
            universal_identifier: None,
            label: "Run workflow".to_string(),
            short_label: Some("Run".to_string()),
            icon: Some("IconPlay".to_string()),
            is_pinned: true,
            availability_type: "GLOBAL_OBJECT_CONTEXT".to_string(),
            availability_object_metadata_id: Some(uuid::Uuid::from_u128(2)),
            availability_core_object_name: Some("workflow".to_string()),
            engine_component_key: "TRIGGER_WORKFLOW_VERSION".to_string(),
            hot_keys: vec!["mod+k".to_string(), "mod+shift+k".to_string()],
            payload: Some(json!({ "recordId": "record-1" })),
            position: 2.5,
            is_active: false,
            front_component_id: Some(uuid::Uuid::from_u128(3)),
            workflow_version_id: Some(uuid::Uuid::from_u128(4)),
            core_workflow_version_id: Some(uuid::Uuid::from_u128(5)),
            navigation_target_object_metadata_id: Some(uuid::Uuid::from_u128(6)),
            page_layout_id: Some(uuid::Uuid::from_u128(7)),
            conditional_availability_expression: Some("hasPermission".to_string()),
            conditional_pinned_expression: None,
            is_system_side_effect: true,
        });

        assert_eq!(
            item,
            json!({
                "__typename": "CommandMenuItem",
                "id": uuid::Uuid::from_u128(1).to_string(),
                "universalIdentifier": Value::Null,
                "label": "Run workflow",
                "shortLabel": "Run",
                "icon": "IconPlay",
                "isPinned": true,
                "availabilityType": "GLOBAL_OBJECT_CONTEXT",
                "availabilityObjectMetadataId": uuid::Uuid::from_u128(2).to_string(),
                "availabilityCoreObjectName": "workflow",
                "engineComponentKey": "TRIGGER_WORKFLOW_VERSION",
                "hotKeys": ["mod+k", "mod+shift+k"],
                "payload": { "recordId": "record-1" },
                "position": 2.5,
                "isActive": false,
                "frontComponentId": uuid::Uuid::from_u128(3).to_string(),
                "workflowVersionId": uuid::Uuid::from_u128(4).to_string(),
                "coreWorkflowVersionId": uuid::Uuid::from_u128(5).to_string(),
                "navigationTargetObjectMetadataId": uuid::Uuid::from_u128(6).to_string(),
                "pageLayoutId": uuid::Uuid::from_u128(7).to_string(),
                "conditionalAvailabilityExpression": "hasPermission",
                "conditionalPinnedExpression": null,
                "isSystemSideEffect": true,
            })
        );
    }

    #[test]
    fn command_menu_paging_rejects_invalid_shapes_and_enforces_the_cap() {
        let accepted = parse_paging_with_max(
            &json!({ "first": MAX_COMMAND_MENU_PAGE_SIZE }),
            MAX_COMMAND_MENU_PAGE_SIZE,
        )
        .expect("the maximum command menu page is accepted");
        assert_eq!(accepted.limit, 500);

        let capped = parse_paging_with_max(
            &json!({ "first": MAX_COMMAND_MENU_PAGE_SIZE + 1 }),
            MAX_COMMAND_MENU_PAGE_SIZE,
        )
        .expect_err("pages above the command menu cap are rejected");
        assert_eq!(capped.code, "BAD_USER_INPUT");
        assert_eq!(
            capped.message,
            "Requested page size of 501 exceeds the maximum size of 500"
        );

        for paging in [
            json!(1),
            json!([]),
            json!({ "first": "1" }),
            json!({ "last": 1.5 }),
            json!({ "after": 1 }),
            json!({ "before": false }),
            json!({ "first": -1 }),
            json!({ "last": -1 }),
        ] {
            let error = parse_paging_with_max(&paging, MAX_COMMAND_MENU_PAGE_SIZE)
                .expect_err("invalid command menu paging");
            assert_eq!(error.code, "BAD_USER_INPUT");
        }
    }

    #[test]
    fn command_menu_filters_use_static_identifiers_and_bound_values() {
        let item_id = uuid::Uuid::from_u128(10);
        let label = "People' OR 1=1".to_string();
        let filter = json!({
            "and": [
                { "id": { "eq": item_id.to_string() } },
                { "label": { "eq": label } },
                { "isActive": { "eq": false } },
                { "availabilityType": { "in": ["GLOBAL", "FALLBACK"] } },
                { "engineComponentKey": { "neq": "TRIGGER_WORKFLOW_VERSION" } }
            ]
        });
        let mut sql =
            "SELECT id FROM core.\"commandMenuItem\" WHERE \"workspaceId\" = $1".to_string();
        let mut params: Vec<FilterParam> = Vec::new();

        push_filter_clauses(
            &filter,
            &mut sql,
            &mut params,
            COMMAND_MENU_ITEM_FILTER_FIELDS,
        )
        .expect("building the command menu filter");

        assert_eq!(
            sql,
            "SELECT id FROM core.\"commandMenuItem\" WHERE \"workspaceId\" = $1 \
             AND (\"id\" = $2 AND \"label\" = $3 AND \"isActive\" = $4 \
             AND \"availabilityType\"::text IN ($5, $6) AND \"engineComponentKey\" != $7)"
        );
        assert_eq!(params.len(), 6);
        assert!(matches!(&params[0], FilterParam::Uuid(value) if *value == item_id));
        assert!(matches!(
            &params[1],
            FilterParam::Scalar(value) if value.as_str() == Some(label.as_str())
        ));
        assert!(!sql.contains(&label));

        for invalid in [
            json!({ "label; DROP TABLE core.\"commandMenuItem\"": { "eq": "x" } }),
            json!({ "label": { "unknownOperator": "x" } }),
            json!({ "label": { "eq": 1 } }),
            json!({ "label": { "in": ["valid", 1] } }),
            json!([]),
        ] {
            let error = push_filter_clauses(
                &invalid,
                &mut String::new(),
                &mut Vec::new(),
                COMMAND_MENU_ITEM_FILTER_FIELDS,
            )
            .expect_err("invalid command menu filters are rejected");
            assert_eq!(error.code, "BAD_USER_INPUT");
        }
    }

    const OBJECT_METADATA_FILTER_FIELDS: &[(&str, &str, &str)] = &[
        ("id", "id", "uuid"),
        ("universalIdentifier", "universalIdentifier", "uuid"),
        ("isActive", "isActive", "boolean"),
        ("isRemote", "isRemote", "boolean"),
        ("isSearchable", "isSearchable", "boolean"),
        ("isSystem", "isSystem", "boolean"),
        ("isUICreatable", "isUICreatable", "boolean"),
        ("isUIEditable", "isUIEditable", "boolean"),
        ("isUIReadOnly", "isUIEditable", "boolean"),
    ];

    const FIELD_METADATA_FILTER_FIELDS: &[(&str, &str, &str)] = &[
        ("id", "id", "uuid"),
        ("isActive", "isActive", "boolean"),
        ("isSystem", "isSystem", "boolean"),
        ("isUIEditable", "isUIEditable", "boolean"),
        ("isUIReadOnly", "isUIEditable", "boolean"),
        ("objectMetadataId", "objectMetadataId", "uuid"),
    ];

    #[test]
    fn the_declared_cursor_paging_default_selects_the_reference_page_size() {
        for root in ["objects", "fields"] {
            let paging = crate::metadata::api::selection::argument_default(root, "paging")
                .unwrap_or_else(|| panic!("{root} declares no CursorPaging default"));
            let omitted = parse_paging(&paging)
                .unwrap_or_else(|error| panic!("{root} paging default rejected: {error:?}"));
            assert_eq!(omitted.limit, DEFAULT_METADATA_PAGE_SIZE, "{root}");
            assert!(!omitted.backward, "{root}");
            assert!(omitted.after_id.is_none(), "{root}");

            let explicit = parse_paging(&json!({ "first": 1 })).expect("an explicit page is valid");
            assert_eq!(explicit.limit, 1, "{root} keeps an authored page size");
        }
    }

    #[test]
    fn the_declared_filter_default_selects_every_row_and_a_bound_filter_narrows_it() {
        for (root, fields) in [
            ("objects", OBJECT_METADATA_FILTER_FIELDS),
            ("fields", FIELD_METADATA_FILTER_FIELDS),
        ] {
            let filter = crate::metadata::api::selection::argument_default(root, "filter")
                .unwrap_or_else(|| panic!("{root} declares no filter default"));
            let mut sql = "SELECT id FROM core.metadata".to_string();
            let mut params: Vec<FilterParam> = Vec::new();
            push_filter_clauses(&filter, &mut sql, &mut params, fields)
                .unwrap_or_else(|error| panic!("{root} filter default rejected: {error:?}"));
            assert_eq!(sql, "SELECT id FROM core.metadata", "{root}");
            assert!(params.is_empty(), "{root}");
        }

        let mut sql = "SELECT id FROM core.metadata".to_string();
        let mut params: Vec<FilterParam> = Vec::new();
        push_filter_clauses(
            &json!({ "isActive": { "eq": false } }),
            &mut sql,
            &mut params,
            OBJECT_METADATA_FILTER_FIELDS,
        )
        .expect("the reference ObjectFilter isActive key resolves");
        assert_eq!(sql, "SELECT id FROM core.metadata AND \"isActive\" = $2");
        assert!(matches!(
            &params[0],
            FilterParam::Scalar(value) if value.as_bool() == Some(false)
        ));

        let mut field_sql = "SELECT id FROM core.metadata".to_string();
        let mut field_params: Vec<FilterParam> = Vec::new();
        push_filter_clauses(
            &json!({ "objectMetadataId": { "eq": "11111111-1111-1111-1111-111111111111" } }),
            &mut field_sql,
            &mut field_params,
            FIELD_METADATA_FILTER_FIELDS,
        )
        .expect("the reference FieldFilter objectMetadataId key resolves");
        assert_eq!(
            field_sql,
            "SELECT id FROM core.metadata AND \"objectMetadataId\" = $2"
        );
        assert!(matches!(&field_params[0], FilterParam::Uuid(_)));
    }

    #[test]
    fn scalar_defaults_reach_the_values_the_reference_omits() {
        assert_eq!(
            crate::metadata::api::selection::argument_default("agentRuns", "limit"),
            Some(json!(100))
        );
        assert_eq!(
            crate::metadata::api::selection::argument_default("appKeyValue", "scope"),
            Some(json!("WORKSPACE"))
        );
        assert_eq!(
            crate::metadata::api::selection::argument_default(
                "exportApplication",
                "shouldIncludeSourceFiles"
            ),
            Some(json!(false))
        );
        assert_eq!(
            crate::metadata::api::selection::argument_default(
                "checkoutSession",
                "requirePaymentMethod"
            ),
            Some(json!(true))
        );
    }

    #[test]
    fn record_view_projection_matches_the_frontend_node_shapes() {
        let view = view_dto(&ViewRow {
            id: uuid::Uuid::nil(),
            name: "All {objectLabelPlural}".to_string(),
            key: Some("INDEX".to_string()),
            object_metadata_id: uuid::Uuid::from_u128(1),
            position: 4.0,
            view_type: "TABLE".to_string(),
            icon: "IconList".to_string(),
            visibility: "WORKSPACE".to_string(),
            object_label_singular: Some("person".to_string()),
            object_label_plural: Some("people".to_string()),
            created_by_user_workspace_id: None,
            main_group_by_field_metadata_id: Some(uuid::Uuid::from_u128(5)),
            should_hide_empty_groups: false,
        });
        let view_field = view_field_dto(&ViewFieldRow {
            id: uuid::Uuid::from_u128(2),
            field_metadata_id: uuid::Uuid::from_u128(3),
            view_id: uuid::Uuid::from_u128(4),
            is_visible: false,
            position: 2.5,
            size: 180,
            is_active: true,
            is_canonical: true,
            aggregate_operation: Some("SUM".to_string()),
            view_field_group_id: None,
            relation_target_field_metadata_id: None,
            universal_identifier: uuid::Uuid::from_u128(2),
            application_id: uuid::Uuid::from_u128(6),
            workspace_id: uuid::Uuid::from_u128(7),
            is_system_side_effect: true,
            overrides: None,
            created_at: chrono::DateTime::parse_from_rfc3339("2026-01-02T03:04:05Z")
                .unwrap()
                .with_timezone(&chrono::Utc),
            updated_at: chrono::DateTime::parse_from_rfc3339("2026-01-02T03:04:06Z")
                .unwrap()
                .with_timezone(&chrono::Utc),
            deleted_at: None,
        });
        let node_selection = |name: &str| FieldSelection {
            alias: None,
            name: name.to_string(),
            line: 1,
            column: 1,
            arguments: Vec::new(),
            selection: Vec::new(),
            spreads: Vec::new(),
            type_condition: None,
        };
        let edge_selection = |names: &[&str]| FieldSelection {
            alias: None,
            name: "edges".to_string(),
            line: 1,
            column: 1,
            arguments: Vec::new(),
            selection: vec![FieldSelection {
                alias: None,
                name: "node".to_string(),
                line: 1,
                column: 1,
                arguments: Vec::new(),
                selection: names.iter().map(|name| node_selection(name)).collect(),
                spreads: Vec::new(),
                type_condition: None,
            }],
            spreads: Vec::new(),
            type_condition: None,
        };

        let projected_view = project(
            &json!({ "edges": [{ "node": view }] }),
            &[edge_selection(&[
                "id",
                "name",
                "key",
                "objectMetadataId",
                "type",
                "icon",
                "visibility",
                "mainGroupByFieldMetadataId",
                "shouldHideEmptyGroups",
            ])],
        );
        let projected_field = project(
            &json!({ "edges": [{ "node": view_field }] }),
            &[edge_selection(&[
                "id",
                "fieldMetadataId",
                "viewId",
                "isVisible",
                "position",
                "size",
                "isActive",
            ])],
        );

        assert_eq!(
            projected_view,
            json!({ "edges": [{ "node": {
                "id": uuid::Uuid::nil().to_string(),
                "name": "All People",
                "key": "INDEX",
                "objectMetadataId": uuid::Uuid::from_u128(1).to_string(),
                "type": "TABLE",
                "icon": "IconList",
                "visibility": "WORKSPACE",
                "mainGroupByFieldMetadataId": uuid::Uuid::from_u128(5).to_string(),
                "shouldHideEmptyGroups": false,
            } }] })
        );
        assert_eq!(
            projected_field,
            json!({ "edges": [{ "node": {
                "id": uuid::Uuid::from_u128(2).to_string(),
                "fieldMetadataId": uuid::Uuid::from_u128(3).to_string(),
                "viewId": uuid::Uuid::from_u128(4).to_string(),
                "isVisible": false,
                "position": 2.5,
                "size": 180,
                "isActive": true,
            } }] })
        );
    }

    #[test]
    fn view_names_only_replace_the_labels_the_object_provides() {
        assert_eq!(
            resolve_view_name("All {objectLabelPlural}", Some("person"), Some("people")),
            "All People"
        );
        assert_eq!(
            resolve_view_name("My {objectLabelSingular}", Some("person"), None),
            "My Person"
        );
        assert_eq!(
            resolve_view_name("All {objectLabelPlural}", None, None),
            "All {objectLabelPlural}"
        );
        assert_eq!(
            resolve_view_name("Starred", Some("x"), Some("y")),
            "Starred"
        );
    }

    #[test]
    fn the_public_workspace_and_sign_in_roots_are_the_unauthenticated_ones() {
        assert!(is_public_metadata_root_field(
            "getPublicWorkspaceDataByDomain"
        ));
        assert!(is_public_metadata_root_field("signIn"));
        assert!(is_public_metadata_root_field("getAuthTokensFromLoginToken"));
        assert!(!is_public_metadata_root_field("currentUser"));
        assert!(!is_public_metadata_root_field("objects"));
    }

    #[test]
    fn the_login_token_auth_roots_are_public_listed_so_the_reference_resolver_runs_for_an_anonymous_caller(
    ) {
        for root in [
            "getAuthTokensFromOTP",
            "getAuthTokensFromTwoFactorAuthenticationRecoveryCode",
            "initiateOTPProvisioning",
        ] {
            assert!(
                is_public_metadata_root_field(root),
                "{root} runs its resolver on the reference with no bearer and answers an anonymous \
                 caller UNAUTHENTICATED \"Token invalid.\" because its guard reads the loginToken \
                 argument, so the port must public-list and arm it on dispatch_public instead of \
                 falling through to the header guard's \"Missing authentication token\""
            );
        }

        for root in [
            "getAuthTokensFromSSOExchangeToken",
            "getAuthorizationUrlForSSO",
            "signUpInWorkspace",
            "verifyEmailAndGetWorkspaceAgnosticToken",
        ] {
            assert!(
                is_public_metadata_root_field(root),
                "{root} reaches its resolver on the reference without any credential \
                 (measured frames: BAD_USER_INPUT \"Invalid SSO exchange token\", NOT_FOUND \
                 \"Identity Provider not found\", BAD_USER_INPUT \"email must be an email\", \
                 FORBIDDEN \"Invalid email verification token\"), so the port keeps it public"
            );
        }
    }

    #[test]
    fn origin_hostnames_drop_scheme_port_and_path() {
        assert_eq!(
            origin_hostname("http://127.0.0.1:3001/objects/people").as_deref(),
            Some("127.0.0.1")
        );
        assert_eq!(
            origin_hostname("https://App.Example.COM:8443/x").as_deref(),
            Some("app.example.com")
        );
        assert_eq!(
            origin_hostname("not-an-origin").as_deref(),
            Some("not-an-origin")
        );
        assert_eq!(origin_hostname("").as_deref(), None);
        assert_eq!(origin_hostname("http://").as_deref(), None);
    }

    #[test]
    fn workspace_subdomain_origins_resolve_the_workspace_subdomain() {
        assert_eq!(
            workspace_labels_from_origin("http://ws-abc.localhost:3001"),
            (Some("ws-abc".to_string()), None)
        );
    }

    #[test]
    fn bare_hosts_fall_back_to_the_default_workspace_lookup() {
        for origin in [
            "http://127.0.0.1:3001",
            "http://localhost:3001",
            "http://localhost",
        ] {
            assert_eq!(workspace_labels_from_origin(origin), (None, None));
        }
    }

    #[test]
    fn non_workspace_hosts_are_treated_as_custom_domains() {
        assert_eq!(
            workspace_labels_from_origin("https://crm.acme.com/welcome"),
            (None, Some("crm.acme.com".to_string()))
        );
        assert_eq!(
            workspace_labels_from_origin("https://acme.com"),
            (None, Some("acme.com".to_string()))
        );
    }
    use crate::metadata::api::service::normalize_create_action_entities;
    use crate::metadata::api::service::transpile_create_object;
    use crate::metadata::api::service::ResolvedApplications;
    use crate::metadata::builders::build_workspace_migration;
    use crate::metadata::builders::expand_matrix_with_side_effects;
    use crate::metadata::builders::FlatEntityOperationsMatrix;
    use crate::metadata::builders::WorkspaceMigrationBuildResult;
    use crate::metadata::flat::UniversalWorkspaceMaps;

    fn applications() -> ResolvedApplications {
        let custom_universal_identifier = uuid::Uuid::new_v4().to_string();

        ResolvedApplications {
            standard_universal_identifier: custom_universal_identifier.clone(),
            custom_universal_identifier,
            custom_id: uuid::Uuid::new_v4(),
        }
    }

    fn create_one_object_migration(applications: &ResolvedApplications) -> CreateCase {
        let input = json!({
            "object": {
                "nameSingular": "rocket",
                "namePlural": "rockets",
                "labelSingular": "Rocket",
                "labelPlural": "Rockets"
            }
        });

        let transpilation = transpile_create_object(&input, applications)
            .expect("transpiling the rocket object creation");

        let name_field_universal_identifier = transpilation
            .name_field
            .as_ref()
            .expect("the name field is part of the creation")
            .universal_identifier
            .clone();

        let object_universal_identifier = transpilation.entity.universal_identifier.clone();

        let mut matrix = FlatEntityOperationsMatrix::default();

        add_to_create(&mut matrix, object_entity(&transpilation.entity));

        add_to_create(&mut matrix, field_entity(name_field(&transpilation)));

        let universal_maps = UniversalWorkspaceMaps::default();

        let expansion = expand_matrix_with_side_effects(matrix, &universal_maps);

        let infer_deletion = infer_deletion_for_deletes(&expansion.matrix);
        let from_to = compute_api_from_to_maps(&universal_maps, &expansion.matrix);
        let options = build_options(
            applications,
            &applications.custom_universal_identifier,
            infer_deletion,
        );

        let migration = match build_workspace_migration(options, from_to) {
            WorkspaceMigrationBuildResult::Success(migration) => migration,
            WorkspaceMigrationBuildResult::Fail(report) => {
                panic!("building the rocket migration failed: {report:?}")
            }
        };

        CreateCase {
            migration,
            object_universal_identifier,
            name_field_universal_identifier,
        }
    }

    fn name_field(
        transpilation: &crate::metadata::api::service::ObjectCreateTranspilation,
    ) -> &crate::metadata::flat::UniversalFlatFieldMetadata {
        transpilation
            .name_field
            .as_ref()
            .expect("the name field is part of the creation")
    }

    struct CreateCase {
        migration: crate::metadata::actions::WorkspaceMigration,
        object_universal_identifier: String,
        name_field_universal_identifier: String,
    }

    fn object_create(
        migration: &crate::metadata::actions::WorkspaceMigration,
    ) -> &crate::metadata::actions::UniversalCreateAction {
        let mut objects: Vec<&crate::metadata::actions::UniversalCreateAction> = migration
            .actions
            .iter()
            .filter_map(|action| match action {
                UniversalAction::Create(create)
                    if create.metadata_name == MetadataName::ObjectMetadata =>
                {
                    Some(create)
                }
                _ => None,
            })
            .collect();

        assert_eq!(objects.len(), 1, "exactly one object create action");

        objects.remove(0)
    }

    #[test]
    fn the_object_create_carries_a_typed_flat_entity_for_the_runner() {
        let applications = applications();

        let case = create_one_object_migration(&applications);

        let mut migration = case.migration;

        normalize_create_action_entities(&mut migration.actions);

        let create = object_create(&migration);

        let object = match create.flat_entity.as_ref() {
            Some(UniversalFlatEntity::ObjectMetadata(object)) => object.as_ref(),
            other => panic!("object create lost its typed flat entity: {other:?}"),
        };

        assert_eq!(object.name_singular, "rocket");
        assert_eq!(object.name_plural, "rockets");
        assert_eq!(object.label_singular, "Rocket");
        assert_eq!(object.label_plural, "Rockets");
        assert_eq!(
            object.universal_identifier,
            case.object_universal_identifier
        );

        assert_eq!(
            object
                .label_identifier_field_metadata_universal_identifier
                .as_deref(),
            Some(case.name_field_universal_identifier.as_str())
        );

        let name_field = create
            .universal_flat_field_metadatas
            .iter()
            .find(|field| field.name == "name")
            .expect("the name field rides the object create");

        assert_eq!(
            name_field.universal_identifier,
            case.name_field_universal_identifier
        );

        assert!(create
            .field_id_by_universal_identifier
            .as_ref()
            .map(|ids| ids.contains_key(&name_field.universal_identifier))
            .unwrap_or(false));

        assert!(create.id.is_some());

        let standalone_name = migration.actions.iter().any(|action| match action {
            UniversalAction::Create(create) => {
                create.metadata_name == MetadataName::FieldMetadata
                    && matches!(
                        create.flat_entity.as_ref(),
                        Some(UniversalFlatEntity::FieldMetadata(field)) if field.name == "name"
                    )
            }
            _ => false,
        });

        assert!(
            !standalone_name,
            "the name field is not also emitted as a standalone field create"
        );
    }

    #[test]
    fn the_builder_downgrades_create_entities_and_normalization_restores_them() {
        let applications = applications();

        let case = create_one_object_migration(&applications);

        let mut migration = case.migration;

        let raw = object_create(&migration);

        assert!(
            matches!(raw.flat_entity, Some(UniversalFlatEntity::Other { .. })),
            "strip_create_foreign_key_aggregators leaves the create entity as Other"
        );

        normalize_create_action_entities(&mut migration.actions);

        let create = object_create(&migration);

        assert!(
            matches!(
                create.flat_entity,
                Some(UniversalFlatEntity::ObjectMetadata(_))
            ),
            "normalization re-types the create entity for the runner"
        );
    }

    #[test]
    fn the_object_create_drops_foreign_key_aggregators() {
        let applications = applications();

        let case = create_one_object_migration(&applications);

        let mut migration = case.migration;

        normalize_create_action_entities(&mut migration.actions);

        let create = object_create(&migration);

        let Some(UniversalFlatEntity::ObjectMetadata(object)) = create.flat_entity.as_ref() else {
            panic!("expected a typed object entity");
        };

        assert!(object.field_universal_identifiers.is_empty());
        assert!(object.view_universal_identifiers.is_empty());
    }

    #[test]
    fn the_create_expansion_seeds_no_view_or_navigation_entities() {
        let applications = applications();

        let input = json!({
            "object": {
                "nameSingular": "probe",
                "namePlural": "probes",
                "labelSingular": "Probe",
                "labelPlural": "Probes"
            }
        });

        let transpilation = transpile_create_object(&input, &applications).unwrap();

        let mut matrix = FlatEntityOperationsMatrix::default();

        add_to_create(&mut matrix, object_entity(&transpilation.entity));
        add_to_create(&mut matrix, field_entity(name_field(&transpilation)));

        let expansion = expand_matrix_with_side_effects(matrix, &UniversalWorkspaceMaps::default());

        let mut names: Vec<&str> = expansion
            .matrix
            .by_metadata_name
            .iter()
            .filter(|(_, bucket)| !bucket.to_create.is_empty() || !bucket.to_update.is_empty())
            .map(|(metadata_name, _)| metadata_name.as_str())
            .collect();

        names.sort_unstable();

        assert_eq!(
            names,
            vec!["fieldMetadata", "objectMetadata"],
            "wave 3 ports the object + name field only; views, favorites and \
             navigation are side-effect services outside this scope"
        );

        let case = create_one_object_migration(&applications);

        let mut migration = case.migration;

        normalize_create_action_entities(&mut migration.actions);

        let unsupported: Vec<MetadataName> = migration
            .actions
            .iter()
            .filter_map(|action| match action {
                UniversalAction::Create(create)
                    if !matches!(
                        create.metadata_name,
                        MetadataName::ObjectMetadata
                            | MetadataName::FieldMetadata
                            | MetadataName::Index
                            | MetadataName::FieldMetadataOption
                            | MetadataName::SearchFieldMetadata
                    ) =>
                {
                    Some(create.metadata_name)
                }
                _ => None,
            })
            .collect();

        assert!(unsupported.is_empty(), "no action names the runner rejects");
    }

    use super::page_layout_nodes;
    use super::parse_page_layout_type;
    use super::PAGE_LAYOUT_TYPES;
    use serde_json::Value;
    use uuid::Uuid;

    #[test]
    fn page_layout_type_parsing_accepts_only_the_reference_enums() {
        for page_layout_type in PAGE_LAYOUT_TYPES {
            assert_eq!(
                parse_page_layout_type(Some(page_layout_type))
                    .expect("the page layout type is part of the reference enum"),
                Some(*page_layout_type)
            );
        }

        let error = parse_page_layout_type(Some("SPREADSHEET"))
            .expect_err("an unknown page layout type is rejected");
        assert_eq!(error.code, "BAD_USER_INPUT");
        assert_eq!(
            error.message,
            "pageLayoutType must be one of RECORD_PAGE, RECORD_FORM, RECORD_INDEX, \
             DASHBOARD, STANDALONE_PAGE"
        );

        assert_eq!(
            parse_page_layout_type(None).expect("the reference accepts a missing page layout type"),
            None
        );
    }

    async fn seed_page_layout_workspace(pool: &sqlx::PgPool) -> (Uuid, Uuid) {
        let workspace_id = Uuid::new_v4();
        let foreign_workspace_id = Uuid::new_v4();
        let application_id = Uuid::new_v4();
        let foreign_application_id = Uuid::new_v4();
        let record_page_id = Uuid::new_v4();
        let record_form_id = Uuid::new_v4();
        let deleted_page_id = Uuid::new_v4();
        let record_page_tab_id = Uuid::new_v4();
        let record_form_tab_id = Uuid::new_v4();
        let record_page_widget_id = Uuid::new_v4();
        let record_form_widget_id = Uuid::new_v4();

        let mut transaction = pool
            .begin()
            .await
            .expect("beginning the page layout fixture");

        sqlx::query("SET CONSTRAINTS ALL DEFERRED")
            .execute(&mut *transaction)
            .await
            .expect("deferring the page layout fixture foreign keys");

        for (workspace, application, label) in [
            (workspace_id, application_id, "Page Layout Test"),
            (
                foreign_workspace_id,
                foreign_application_id,
                "Foreign Page Layouts",
            ),
        ] {
            sqlx::query(
                "INSERT INTO core.workspace \
                 (id, \"displayName\", \"inviteHash\", \"activationStatus\", subdomain, \
                  \"workspaceCustomApplicationId\", \"isPasswordAuthEnabled\", \"databaseSchema\") \
                 VALUES ($1, $2, $3, 'PENDING_CREATION', $4, $5, true, $6)",
            )
            .bind(workspace)
            .bind(label)
            .bind(Uuid::new_v4())
            .bind(format!("page-layout-{}", Uuid::new_v4().simple()))
            .bind(application)
            .bind(nudge_core::ids::workspace_schema_name(&workspace))
            .execute(&mut *transaction)
            .await
            .expect("inserting the page layout test workspace");

            sqlx::query(
                "INSERT INTO core.application \
                 (id, \"universalIdentifier\", name, \"sourceType\", state, \"sourcePath\", \
                  \"workspaceId\") \
                 VALUES ($1, $2, $3, 'LOCAL', 'INSTALLED', '', $4)",
            )
            .bind(application)
            .bind(Uuid::new_v4())
            .bind(label)
            .bind(workspace)
            .execute(&mut *transaction)
            .await
            .expect("inserting the page layout test application");
        }

        for (layout_id, name, layout_type, deleted) in [
            (record_page_id, "People record page", "RECORD_PAGE", false),
            (record_form_id, "People form", "RECORD_FORM", false),
            (deleted_page_id, "Removed record page", "RECORD_PAGE", true),
        ] {
            sqlx::query(
                "INSERT INTO core.\"pageLayout\" \
                 (id, name, \"workspaceId\", type, \"universalIdentifier\", \"applicationId\", \
                  \"isSystemSideEffect\", \"isFirstTabPinned\", \"deletedAt\") \
                 VALUES ($1, $2, $3, $4::core.\"pageLayout_type_enum\", $5, $6, false, true, \
                 CASE WHEN $7 THEN now() ELSE NULL END)",
            )
            .bind(layout_id)
            .bind(name)
            .bind(workspace_id)
            .bind(layout_type)
            .bind(Uuid::new_v4())
            .bind(application_id)
            .bind(deleted)
            .execute(&mut *transaction)
            .await
            .expect("inserting the page layout");
        }

        sqlx::query(
            "INSERT INTO core.\"pageLayout\" \
             (id, name, \"workspaceId\", type, \"universalIdentifier\", \"applicationId\", \
              \"isSystemSideEffect\", \"isFirstTabPinned\") \
             VALUES ($1, 'Foreign record page', $2, \
             'RECORD_PAGE'::core.\"pageLayout_type_enum\", $3, $4, false, true)",
        )
        .bind(Uuid::new_v4())
        .bind(foreign_workspace_id)
        .bind(Uuid::new_v4())
        .bind(foreign_application_id)
        .execute(&mut *transaction)
        .await
        .expect("inserting the foreign page layout");

        for (tab_id, layout_id, title, icon) in [
            (
                record_page_tab_id,
                record_page_id,
                "Table",
                Some("IconList"),
            ),
            (record_form_tab_id, record_form_id, "Form", None),
        ] {
            sqlx::query(
                "INSERT INTO core.\"pageLayoutTab\" \
                 (id, title, \"workspaceId\", position, \"pageLayoutId\", \
                  \"universalIdentifier\", \"applicationId\", icon, \"layoutMode\", \
                  \"isActive\", \"isSystemSideEffect\") \
                 VALUES ($1, $2, $3, 0, $4, $5, $6, $7, \
                 'GRID'::core.\"pageLayoutTab_layoutmode_enum\", true, false)",
            )
            .bind(tab_id)
            .bind(title)
            .bind(workspace_id)
            .bind(layout_id)
            .bind(Uuid::new_v4())
            .bind(application_id)
            .bind(icon)
            .execute(&mut *transaction)
            .await
            .expect("inserting the page layout tab");
        }

        for (widget_id, tab_id, title, widget_type, conditional) in [
            (
                record_page_widget_id,
                record_page_tab_id,
                "People table",
                "VIEW",
                true,
            ),
            (
                record_form_widget_id,
                record_form_tab_id,
                "Form fields",
                "FIELD",
                false,
            ),
        ] {
            sqlx::query(
                "INSERT INTO core.\"pageLayoutWidget\" \
                 (id, \"pageLayoutTabId\", \"workspaceId\", title, type, \
                  \"universalIdentifier\", \"applicationId\", \"gridPosition\", configuration, \
                  \"conditionalDisplay\", position, \"isActive\", \
                  \"conditionalAvailabilityExpression\", \"isSystemSideEffect\") \
                 VALUES ($1, $2, $3, $4, $5::core.\"pageLayoutWidget_type_enum\", $6, $7, $8, \
                 $9, $10, $11, true, $12, false)",
            )
            .bind(widget_id)
            .bind(tab_id)
            .bind(workspace_id)
            .bind(title)
            .bind(widget_type)
            .bind(Uuid::new_v4())
            .bind(application_id)
            .bind(json!({
                "row": 0,
                "column": 0,
                "rowSpan": 6,
                "columnSpan": 6
            }))
            .bind(json!({ "configurationType": widget_type }))
            .bind(if conditional {
                json!({ "and": [{ "===": [{ "var": "device" }, "DESKTOP"] }] })
            } else {
                Value::Null
            })
            .bind(json!({
                "row": 0,
                "column": 0,
                "rowSpan": 6,
                "columnSpan": 6,
                "layoutMode": "GRID"
            }))
            .bind(if conditional {
                Some("hasPermission")
            } else {
                None
            })
            .execute(&mut *transaction)
            .await
            .expect("inserting the page layout widget");
        }

        transaction
            .commit()
            .await
            .expect("committing the page layout fixture");

        (workspace_id, record_page_tab_id)
    }

    #[tokio::test]
    async fn page_layout_nodes_returns_typed_layouts_with_nested_tabs_and_widgets() {
        let Ok(database_url) = std::env::var("NUDGE_TEST_DATABASE_URL") else {
            return;
        };
        crate::workspace_migrations::ddl::test_support::migrate_core(&database_url)
            .await
            .expect("running isolated core migrations");
        let pool = sqlx::postgres::PgPoolOptions::new()
            .max_connections(2)
            .connect(&database_url)
            .await
            .expect("connecting to the page layout test database");

        let (workspace_id, record_page_tab_id) = seed_page_layout_workspace(&pool).await;

        let all_layouts = page_layout_nodes(&pool, workspace_id, None, None)
            .await
            .expect("querying all page layouts");
        assert_eq!(
            all_layouts.len(),
            2,
            "the missing type returns both live workspace layouts, soft-deleted rows excluded"
        );

        let record_pages = page_layout_nodes(&pool, workspace_id, Some("RECORD_PAGE"), None)
            .await
            .expect("querying the record page layouts");
        assert_eq!(record_pages.len(), 1, "only the live workspace page layout");
        let layout = &record_pages[0];
        assert_eq!(layout["name"], "People record page");
        assert_eq!(layout["type"], "RECORD_PAGE");
        assert_eq!(layout["isFirstTabPinned"], true);
        assert_eq!(layout["isSystemSideEffect"], false);
        assert_eq!(layout["deletedAt"], Value::Null);
        assert!(Uuid::parse_str(layout["id"].as_str().expect("layout id")).is_ok());

        let tabs = layout["tabs"].as_array().expect("the nested tabs array");
        assert_eq!(tabs.len(), 1);
        let tab = &tabs[0];
        assert_eq!(tab["title"], "Table");
        assert_eq!(tab["icon"], "IconList");
        assert_eq!(tab["layoutMode"], "GRID");
        assert_eq!(tab["pageLayoutId"], layout["id"]);
        assert_eq!(tab["isActive"], true);
        assert_eq!(tab["isSystemSideEffect"], false);
        assert_eq!(tab["id"], record_page_tab_id.to_string());

        let widgets = tab["widgets"].as_array().expect("the nested widgets array");
        assert_eq!(widgets.len(), 1);
        let widget = &widgets[0];
        assert_eq!(widget["title"], "People table");
        assert_eq!(widget["type"], "VIEW");
        assert_eq!(widget["isActive"], true);
        assert_eq!(widget["pageLayoutTabId"], tab["id"]);
        assert_eq!(
            widget["gridPosition"],
            json!({ "row": 0, "column": 0, "rowSpan": 6, "columnSpan": 6 })
        );
        assert_eq!(
            widget["position"],
            json!({
                "__typename": "PageLayoutWidgetGridPosition",
                "row": 0,
                "column": 0,
                "rowSpan": 6,
                "columnSpan": 6,
                "layoutMode": "GRID"
            })
        );
        assert_eq!(
            widget["configuration"],
            json!({ "configurationType": "VIEW" })
        );
        assert_eq!(
            widget["conditionalDisplay"],
            json!({ "and": [{ "===": [{ "var": "device" }, "DESKTOP"] }] })
        );
        assert_eq!(widget["conditionalAvailabilityExpression"], "hasPermission");

        let record_forms = page_layout_nodes(&pool, workspace_id, Some("RECORD_FORM"), None)
            .await
            .expect("querying the record form layouts");
        assert_eq!(record_forms.len(), 1, "only the live workspace form layout");
        assert_eq!(record_forms[0]["name"], "People form");
        assert_eq!(record_forms[0]["type"], "RECORD_FORM");
        assert_eq!(
            record_forms[0]["tabs"][0]["widgets"][0]["title"],
            "Form fields"
        );
        assert_eq!(
            record_forms[0]["tabs"][0]["widgets"][0]["conditionalDisplay"],
            Value::Null
        );

        for page_layout_type in ["DASHBOARD", "RECORD_INDEX", "STANDALONE_PAGE"] {
            let nodes = page_layout_nodes(&pool, workspace_id, Some(page_layout_type), None)
                .await
                .expect("querying the remaining page layout types");
            assert!(nodes.is_empty(), "{page_layout_type} has no seeded layouts");
        }

        let object_scoped = page_layout_nodes(
            &pool,
            workspace_id,
            Some("RECORD_PAGE"),
            Some(Uuid::new_v4()),
        )
        .await
        .expect("querying layouts of an unrelated object");
        assert!(object_scoped.is_empty(), "object scoping filters layouts");

        sqlx::query("DELETE FROM core.workspace WHERE id = $1")
            .bind(workspace_id)
            .execute(&pool)
            .await
            .expect("cleaning up the page layout fixture workspace");
    }

    use super::dispatch;
    use super::dispatch_public;
    use super::OperationContext;
    use crate::auth::jwt_service::TokenType;
    use crate::metadata::api::graphql::parse_request;
    use crate::metadata::api::graphql::select_operation;
    use crate::metadata::api::graphql::GraphqlRequestBody;
    use crate::metadata::api::graphql::SelectedOperation;

    fn auth_config() -> nudge_core::Config {
        nudge_core::Config {
            node_env: nudge_core::NodeEnv::Development,
            node_port: 3040,
            server_url: "http://127.0.0.1:3040".to_string(),
            pg_database_url: "postgres://localhost/default".to_string(),
            pg_pool_max_connections: 4,
            redis_url: std::env::var("TEST_METADATA_REDIS_URL")
                .or_else(|_| std::env::var("TEST_REDIS_URL"))
                .unwrap_or_else(|_| "redis://127.0.0.1:6380".to_string()),
            redis_cache_prefix: String::new(),
            app_secret: "integration-test-secret".to_string(),
            encryption_key: None,
            // A pre-provisioned parity database carries a current `core."signingKey"` row wrapped by
            // whichever APP_SECRET booted it first, and `load_or_create_current_key` refuses rather
            // than rotating. The ledger tool adopts that secret; the tests take it as a fallback key so
            // the same row decrypts here without re-wrapping it under a secret the server no longer has.
            fallback_encryption_key: std::env::var("APP_SECRET").ok(),
            access_token_expires_in_secs: 1800,
            refresh_token_expires_in_secs: 60 * 24 * 60 * 60,
            login_token_expires_in_secs: 900,
            workspace_agnostic_token_expires_in_secs: 1800,
            refresh_token_reuse_grace_period_secs: 60,
            frontend_url: "http://127.0.0.1:3023".to_string(),
            auth_cookie_same_site: "lax".to_string(),
            auth_cookie_allowed_origins: String::new(),
            session_absolute_lifetime_secs: 180 * 24 * 60 * 60,
            session_idle_timeout_secs: 30 * 24 * 60 * 60,
            is_cloudflare_geolocation_enabled: false,
            workspace_schema_ddl_locked: false,
            search_ilike_fallback_timeout_ms: 2000,
            allow_requests_to_twenty_icons: true,
            file_token_expires_in_secs: 86400,
            storage_local_path: ".local-storage".into(),
            api_rate_limiting_short_ttl_in_ms: 1000,
            api_rate_limiting_short_limit: 100,
            api_rate_limiting_long_ttl_in_ms: 60000,
            api_rate_limiting_long_limit: 100,
            application_api_rate_limiting_ttl_in_ms: 60_000,
            application_api_rate_limiting_limit: 500,
        }
    }

    fn selected_root(query: &str) -> SelectedOperation {
        let request = parse_request(GraphqlRequestBody {
            query: Some(query.to_string()),
            operation_name: None,
            variables: Some(json!({})),
            extensions: None,
        })
        .expect("parsing the auth operation");

        select_operation(&request).expect("selecting the auth operation root")
    }

    async fn dispatch_auth_root(
        state: &crate::state::AppState,
        workspace_id: Uuid,
        auth: Option<&crate::auth::middleware::AuthContext>,
        query: &str,
    ) -> ResponsePayload {
        let selected = selected_root(query);
        let variables = json!({});
        let ctx = OperationContext {
            state,
            workspace_id,
            auth,
            selection: &selected.field,
            variables: &variables,
            // The carrier arming pins cover both planes, so the kind comes from the document rather
            // than being fixed: a query root is only reached by an arm guarded on `ctx.is_query`.
            is_query: matches!(
                selected.kind,
                crate::metadata::api::graphql::OperationKind::Query
            ),
        };
        dispatch(&ctx).await
    }

    async fn dispatch_variables_root(
        fx: &crate::metadata::api::test_support::Fixture,
        query: &str,
        variables: Value,
    ) -> ResponsePayload {
        let request = parse_request(GraphqlRequestBody {
            query: Some(query.to_string()),
            operation_name: None,
            variables: Some(variables),
            extensions: None,
        })
        .expect("parsing the record-permissions operation");
        let selected = select_operation(&request).expect("selecting the record-permissions root");
        let ctx = OperationContext {
            state: &fx.state,
            workspace_id: fx.workspace_id,
            auth: Some(&fx.auth),
            selection: &selected.field,
            variables: &request.variables,
            is_query: matches!(
                selected.kind,
                crate::metadata::api::graphql::OperationKind::Query
            ),
        };

        dispatch(&ctx).await
    }

    fn served_validation_payload(query: &str) -> Value {
        let selected = selected_root(query);
        let outcome = crate::metadata::api::selection::validate(
            &selected.field,
            selected.kind,
            query,
            &json!({}),
            &selected.arg_lits,
        );

        crate::metadata::api::error_payload(&outcome.errors)
    }

    async fn seed_sign_in_workspace(pool: &sqlx::PgPool) -> (String, String, Uuid, String, Uuid) {
        let workspace_id = Uuid::new_v4();
        let subdomain = format!("ws-signin-{}", Uuid::new_v4().simple());
        let application_id = Uuid::new_v4();
        let email = format!("sign-in-{}@example.com", Uuid::new_v4().simple());
        let password = "correct-horse-battery-9".to_string();
        let password_hash =
            crate::auth::crypto::hash_password(&password).expect("hashing the fixture password");

        let mut transaction = pool
            .begin()
            .await
            .expect("beginning the sign-in fixture transaction");

        sqlx::query("SET CONSTRAINTS ALL DEFERRED")
            .execute(&mut *transaction)
            .await
            .expect("deferring the sign-in fixture foreign keys");

        sqlx::query(
            "INSERT INTO core.\"application\" \
             (id, \"universalIdentifier\", name, \"sourceType\", state, \"sourcePath\", \
              \"workspaceId\") \
             VALUES ($1, $2, $3, 'LOCAL', 'INSTALLED', '', $4)",
        )
        .bind(application_id)
        .bind(Uuid::new_v4())
        .bind("Sign In Test")
        .bind(workspace_id)
        .execute(&mut *transaction)
        .await
        .expect("inserting the sign-in fixture application");

        sqlx::query(
            "INSERT INTO core.\"workspace\" \
             (id, \"displayName\", \"inviteHash\", \"activationStatus\", subdomain, \
              \"workspaceCustomApplicationId\", \"isPasswordAuthEnabled\", \"databaseSchema\") \
             VALUES ($1, $2, $3, 'PENDING_CREATION', $4, $5, true, $6)",
        )
        .bind(workspace_id)
        .bind("Sign In Test")
        .bind(Uuid::new_v4())
        .bind(&subdomain)
        .bind(application_id)
        .bind(nudge_core::ids::workspace_schema_name(&workspace_id))
        .execute(&mut *transaction)
        .await
        .expect("inserting the sign-in fixture workspace");

        transaction
            .commit()
            .await
            .expect("committing the sign-in fixture workspace");

        let (user_id,): (Uuid,) = sqlx::query_as(
            "INSERT INTO core.\"user\" \
             (email, \"isEmailVerified\", \"passwordHash\", locale) \
             VALUES ($1, true, $2, 'en') RETURNING id",
        )
        .bind(&email)
        .bind(&password_hash)
        .fetch_one(pool)
        .await
        .expect("inserting the sign-in fixture user");

        sqlx::query(
            "INSERT INTO core.\"userWorkspace\" (\"userId\", \"workspaceId\", locale) \
             VALUES ($1, $2, 'en')",
        )
        .bind(user_id)
        .bind(workspace_id)
        .execute(pool)
        .await
        .expect("inserting the sign-in fixture membership");

        (email, password, workspace_id, subdomain, user_id)
    }

    async fn cleanup_sign_in_fixture(pool: &sqlx::PgPool, email: &str, workspace_id: Uuid) {
        sqlx::query(
            "DELETE FROM core.\"appToken\" WHERE \"userId\" IN \
             (SELECT id FROM core.\"user\" WHERE email = $1)",
        )
        .bind(email)
        .execute(pool)
        .await
        .expect("cleaning up the sign-in fixture app tokens");
        sqlx::query("DELETE FROM core.\"userWorkspace\" WHERE \"workspaceId\" = $1")
            .bind(workspace_id)
            .execute(pool)
            .await
            .expect("cleaning up the sign-in fixture membership");
        sqlx::query("DELETE FROM core.\"user\" WHERE email = $1")
            .bind(email)
            .execute(pool)
            .await
            .expect("cleaning up the sign-in fixture user");
        sqlx::query("DELETE FROM core.\"workspace\" WHERE id = $1")
            .bind(workspace_id)
            .execute(pool)
            .await
            .expect("cleaning up the sign-in fixture workspace");
        sqlx::query("DELETE FROM core.\"application\" WHERE \"workspaceId\" = $1")
            .bind(workspace_id)
            .execute(pool)
            .await
            .expect("cleaning up the sign-in fixture application");
    }

    #[tokio::test]
    async fn sign_in_and_login_token_exchange_round_trip_through_the_public_dispatch() {
        let Ok(database_url) = std::env::var("NUDGE_TEST_DATABASE_URL") else {
            return;
        };
        crate::workspace_migrations::ddl::test_support::migrate_core(&database_url)
            .await
            .expect("running isolated core migrations");

        let mut settings = auth_config();
        settings.pg_database_url = database_url;
        let state = crate::state::AppState::connect(&settings)
            .await
            .expect("connecting the sign-in test state");

        let (email, password, workspace_id, subdomain, _) =
            seed_sign_in_workspace(&state.core_pool).await;

        let sign_in_query = format!(
            r#"mutation signIn {{ signIn(email: "{email}", password: "{password}") {{ availableWorkspaces {{ availableWorkspacesForSignIn {{ id loginToken }} }} }} }}"#
        );
        let selected = selected_root(&sign_in_query);
        let payload = dispatch_public(&state, &selected.field, &json!({})).await;

        assert!(
            payload.errors.is_empty(),
            "signIn must not error for valid credentials: {:?}",
            payload.errors
        );
        let sign_in_data = payload.data.expect("signIn returns data")["signIn"].clone();
        let workspace = &sign_in_data["availableWorkspaces"]["availableWorkspacesForSignIn"][0];
        assert_eq!(workspace["id"], json!(workspace_id.to_string()));
        let login_token = workspace["loginToken"]
            .as_str()
            .expect("signIn issues a login token for the password-enabled workspace");
        assert!(!login_token.is_empty());

        let foreign_origin_query = format!(
            r#"mutation ex {{ getAuthTokensFromLoginToken(loginToken: "{login_token}", origin: "http://ws-foreign.nudge.example:3040") {{ tokens {{ accessOrWorkspaceAgnosticToken {{ token }} }} }} }}"#
        );
        let selected = selected_root(&foreign_origin_query);
        let payload = dispatch_public(&state, &selected.field, &json!({})).await;

        assert!(
            payload.data.is_none(),
            "a foreign subdomain origin must not exchange the token"
        );
        let error = payload
            .errors
            .first()
            .expect("a foreign subdomain origin returns an error");
        assert_eq!(error.code, "UNAUTHENTICATED");

        let bare_host_query = format!(
            r#"mutation ex {{ getAuthTokensFromLoginToken(loginToken: "{login_token}", origin: "http://127.0.0.1:3040") {{ tokens {{ accessOrWorkspaceAgnosticToken {{ token }} }} }} }}"#
        );
        let selected = selected_root(&bare_host_query);
        let payload = dispatch_public(&state, &selected.field, &json!({})).await;

        assert!(
            payload.errors.is_empty(),
            "a bare host origin serves the token workspace: {:?}",
            payload.errors
        );
        let exchange_data =
            payload.data.expect("the exchange returns data")["getAuthTokensFromLoginToken"].clone();
        let access_token = exchange_data["tokens"]["accessOrWorkspaceAgnosticToken"]["token"]
            .as_str()
            .expect("the exchange returns an access token");
        let claims = state
            .jwt
            .verify_typed(access_token, TokenType::Access)
            .await
            .expect("the exchanged token is a valid access token");
        assert_eq!(claims["workspaceId"], json!(workspace_id.to_string()));

        let matching_login_token = crate::auth::tokens::issue_login_token(
            &state,
            &email,
            workspace_id,
            crate::auth::tokens::AuthProvider::Password,
        )
        .await
        .expect("minting the second fixture login token");
        let matching_origin_query = format!(
            r#"mutation ex {{ getAuthTokensFromLoginToken(loginToken: "{matching_login_token}", origin: "http://{subdomain}.nudge.example:3040") {{ tokens {{ accessOrWorkspaceAgnosticToken {{ token }} }} }} }}"#
        );
        let selected = selected_root(&matching_origin_query);
        let payload = dispatch_public(&state, &selected.field, &json!({})).await;

        assert!(
            payload.errors.is_empty(),
            "the matching workspace subdomain origin serves the token: {:?}",
            payload.errors
        );

        cleanup_sign_in_fixture(&state.core_pool, &email, workspace_id).await;
    }

    #[tokio::test]
    async fn the_anonymous_otp_and_recovery_and_provisioning_roots_answer_the_reference_token_invalid_frame(
    ) {
        let Ok(database_url) = std::env::var("NUDGE_TEST_DATABASE_URL") else {
            return;
        };
        crate::workspace_migrations::ddl::test_support::migrate_core(&database_url)
            .await
            .expect("running isolated core migrations");

        let mut settings = auth_config();
        settings.pg_database_url = database_url;
        let state = crate::state::AppState::connect(&settings)
            .await
            .expect("connecting the anonymous-refusal test state");

        for (document, root) in [
            (
                r#"mutation otp { getAuthTokensFromOTP(otp: "000000", loginToken: "not-a-real-login-token", origin: "http://127.0.0.1:3001") { tokens { accessOrWorkspaceAgnosticToken { token } } } }"#,
                "getAuthTokensFromOTP",
            ),
            (
                r#"mutation recovery { getAuthTokensFromTwoFactorAuthenticationRecoveryCode(recoveryCode: "AAAAAA", loginToken: "not-a-real-login-token", origin: "http://127.0.0.1:3001") { tokens { accessOrWorkspaceAgnosticToken { token } } } }"#,
                "getAuthTokensFromTwoFactorAuthenticationRecoveryCode",
            ),
            (
                r#"mutation provisioning { initiateOTPProvisioning(loginToken: "not-a-real-login-token", origin: "http://127.0.0.1:3001") { uri } }"#,
                "initiateOTPProvisioning",
            ),
        ] {
            let selected = selected_root(document);
            let payload = dispatch_public(&state, &selected.field, &json!({})).await;
            let rendered = payload.to_json();

            assert_eq!(
                rendered["data"],
                Value::Null,
                "the armed `{root}` resolver may not answer the stub node: the reference refuses a \
                 bogus loginToken with a null data node, so the port carries the same: {rendered}"
            );
            let error = payload
                .errors
                .first()
                .expect("an armed login-token root is refused by its resolver, not empty");

            assert_eq!(
                (error.code, error.message.as_str()),
                ("UNAUTHENTICATED", "Token invalid."),
                "the reference runs the {root} resolver with no bearer and its loginToken guard \
                 answers UNAUTHENTICATED \"Token invalid.\"; the armed port root must reach that \
                 same resolver frame, not the header guard's \"Missing authentication token\": {:?}",
                error
            );
            assert_eq!(
                error.extensions["subCode"],
                json!("UNAUTHENTICATED"),
                "the refusal stays identifiable as the invalid-login-token case: {:?}",
                error.extensions
            );
            assert_eq!(
                error.extensions["userFriendlyMessage"],
                json!("You must be authenticated to perform this action."),
                "the reference's friendly text for a credential-less caller, captured verbatim: {:?}",
                error.extensions
            );
        }
    }

    #[tokio::test]
    async fn the_renew_token_root_rotates_the_pair_and_refuses_a_bogus_app_token() {
        let Ok(database_url) = std::env::var("NUDGE_TEST_DATABASE_URL") else {
            return;
        };
        crate::workspace_migrations::ddl::test_support::migrate_core(&database_url)
            .await
            .expect("running isolated core migrations");

        let mut settings = auth_config();
        settings.pg_database_url = database_url;
        let state = crate::state::AppState::connect(&settings)
            .await
            .expect("connecting the renew-token test state");

        let (email, _password, workspace_id, _subdomain, user_id) =
            seed_sign_in_workspace(&state.core_pool).await;

        let bogus = selected_root(
            r#"mutation bogus { renewToken(appToken: "not-a-real-refresh-token") { tokens { accessOrWorkspaceAgnosticToken { token expiresAt } refreshToken { token expiresAt } } } }"#,
        );
        let payload = dispatch_public(&state, &bogus.field, &json!({})).await;

        assert!(
            payload.data.is_none(),
            "a renewToken document whose appToken cannot verify must not answer the stub shape"
        );
        let error = payload
            .errors
            .first()
            .expect("a bogus appToken is refused rather than answered");

        assert_eq!(
            (error.code, error.message.as_str()),
            ("UNAUTHENTICATED", "Token invalid."),
            "the reference refuses a bogus renewToken appToken with UNAUTHENTICATED Token invalid."
        );

        let refresh_token = crate::auth::tokens::issue_refresh_token(
            &state,
            user_id,
            Some(workspace_id),
            crate::auth::tokens::AuthProvider::Password,
            TokenType::Access,
        )
        .await
        .expect("minting the fixture refresh token");

        let document = format!(
            r#"mutation renew {{ renewToken(appToken: "{refresh_token}") {{ tokens {{ accessOrWorkspaceAgnosticToken {{ token expiresAt }} refreshToken {{ token expiresAt }} }} }} }}"#
        );
        let selected = selected_root(&document);
        let payload = dispatch_public(&state, &selected.field, &json!({})).await;

        assert!(
            payload.errors.is_empty(),
            "a renewable refresh token must be rotated rather than refused: {:?}",
            payload.errors
        );
        let renewed = payload.data.expect("renewToken answers data")["renewToken"].clone();
        let access = &renewed["tokens"]["accessOrWorkspaceAgnosticToken"];
        let rotated = &renewed["tokens"]["refreshToken"];

        assert!(
            !access["token"].as_str().unwrap_or_default().is_empty()
                && !rotated["token"].as_str().unwrap_or_default().is_empty(),
            "the reference declares AuthTokens.tokens as an AuthTokenPair of non-empty AuthToken values"
        );

        for expiry in [&access["expiresAt"], &rotated["expiresAt"]] {
            assert!(
                chrono::DateTime::parse_from_rfc3339(expiry.as_str().unwrap_or_default()).is_ok(),
                "the reference declares expiresAt: DateTime! on every AuthToken of the pair"
            );
        }

        assert_ne!(
            rotated["token"].as_str().unwrap_or_default(),
            refresh_token.as_str(),
            "renewToken rotates the refresh token instead of echoing the presented one"
        );

        let claims = state
            .jwt
            .verify_typed(access["token"].as_str().unwrap(), TokenType::Access)
            .await
            .expect("the rotated access token verifies as an Access token");
        assert_eq!(
            claims["workspaceId"],
            json!(workspace_id.to_string()),
            "the rotated access token stays scoped to the workspace the refresh token carried"
        );

        cleanup_sign_in_fixture(&state.core_pool, &email, workspace_id).await;
    }

    #[tokio::test]
    async fn the_public_workspace_data_root_answers_the_reference_discriminator() {
        let Ok(database_url) = std::env::var("NUDGE_TEST_DATABASE_URL") else {
            return;
        };
        crate::workspace_migrations::ddl::test_support::migrate_core(&database_url)
            .await
            .expect("running isolated core migrations");

        let mut settings = auth_config();
        settings.pg_database_url = database_url;
        let state = crate::state::AppState::connect(&settings)
            .await
            .expect("connecting the public workspace data test state");

        let (email, _, workspace_id, subdomain, _) = seed_sign_in_workspace(&state.core_pool).await;

        let query = format!(
            r#"query {{ getPublicWorkspaceDataByDomain(origin: "http://{subdomain}.nudge.example:3040") {{ __typename id displayName logo }} }}"#
        );
        let selected = selected_root(&query);
        let payload = dispatch_public(&state, &selected.field, &json!({})).await;

        assert!(
            payload.errors.is_empty(),
            "the root is public, so an unauthenticated query must reach the resolver: {:?}",
            payload.errors
        );
        let node = payload.data.expect("public workspace data returns data")
            ["getPublicWorkspaceDataByDomain"]
            .clone();

        assert_eq!(
            node["__typename"],
            json!("PublicWorkspaceData"),
            "the reference answers the @ObjectType('PublicWorkspaceData') discriminator for this \
             root and the port answered null (rust/parity/core-workflows/stub-roots-2026-12-03.json): {}",
            node
        );
        assert_eq!(
            node["id"],
            json!(workspace_id.to_string()),
            "the origin selects the fixture workspace: {}",
            node
        );
        assert_eq!(
            node["displayName"],
            json!("Sign In Test"),
            "the node carries the workspace display name: {}",
            node
        );
        assert_eq!(
            node["logo"],
            json!(""),
            "a workspace without a logo file answers the empty string, as the reference does: {}",
            node
        );

        cleanup_sign_in_fixture(&state.core_pool, &email, workspace_id).await;
    }

    #[tokio::test]
    async fn sign_in_rejects_a_wrong_password_with_unauthenticated_semantics() {
        let Ok(database_url) = std::env::var("NUDGE_TEST_DATABASE_URL") else {
            return;
        };
        crate::workspace_migrations::ddl::test_support::migrate_core(&database_url)
            .await
            .expect("running isolated core migrations");

        let mut settings = auth_config();
        settings.pg_database_url = database_url;
        let state = crate::state::AppState::connect(&settings)
            .await
            .expect("connecting the sign-in test state");

        let (email, _password, workspace_id, _subdomain, _) =
            seed_sign_in_workspace(&state.core_pool).await;

        let wrong_password_query = format!(
            r#"mutation signIn {{ signIn(email: "{email}", password: "not-the-password") {{ availableWorkspaces {{ availableWorkspacesForSignIn {{ id loginToken }} }} }} }}"#
        );
        let selected = selected_root(&wrong_password_query);
        let payload = dispatch_public(&state, &selected.field, &json!({})).await;

        assert!(payload.data.is_none(), "a wrong password returns no data");
        let error = payload
            .errors
            .first()
            .expect("a wrong password returns an error");
        assert_eq!(error.code, "UNAUTHENTICATED");
        assert_eq!(error.message, "Wrong password.");

        let missing_user_query = format!(
            r#"mutation signIn {{ signIn(email: "missing-{}@example.com", password: "whatever-password") {{ availableWorkspaces {{ availableWorkspacesForSignIn {{ id }} }} }} }}"#,
            Uuid::new_v4().simple()
        );
        let selected = selected_root(&missing_user_query);
        let payload = dispatch_public(&state, &selected.field, &json!({})).await;

        assert!(payload.data.is_none(), "a missing user returns no data");
        let error = payload
            .errors
            .first()
            .expect("a missing user returns an error");
        assert_eq!(error.code, "UNAUTHENTICATED");
        assert_eq!(
            error.extensions["subCode"],
            json!("USER_NOT_FOUND"),
            "the user-not-found mapping carries the auth sub code"
        );

        cleanup_sign_in_fixture(&state.core_pool, &email, workspace_id).await;
    }

    #[test]
    fn the_metadata_plane_renders_the_auth_friendly_message_as_a_string() {
        let error = super::auth_graphql_error(&crate::auth::error::AuthError::unauthenticated(
            "Token invalid.",
        ));

        assert_eq!(
            error.extensions["userFriendlyMessage"],
            json!("You must be authenticated to perform this action."),
            "the metadata plane sends the rendered string while the core plane keeps the \
             translation object (rust/parity/meta-converge/auth-roots-227/friendly-shape-core-vs-metadata.json)"
        );
        assert!(
            error.extensions["userFriendlyMessage"].is_string(),
            "the friendly extension must not leak the {{id, message}} object: {:?}",
            error.extensions
        );
    }

    #[tokio::test]
    async fn the_invite_hash_roots_answer_the_lookup_rather_than_a_stub_node() {
        let Ok(database_url) = std::env::var("NUDGE_TEST_DATABASE_URL") else {
            return;
        };
        crate::workspace_migrations::ddl::test_support::migrate_core(&database_url)
            .await
            .expect("running isolated core migrations");

        let mut settings = auth_config();
        settings.pg_database_url = database_url;
        let state = crate::state::AppState::connect(&settings)
            .await
            .expect("connecting the invite hash test state");

        let (email, _, workspace_id, _, _) = seed_sign_in_workspace(&state.core_pool).await;
        let invite_hash = format!("invite-{}", Uuid::new_v4().simple());
        sqlx::query(
            "UPDATE core.\"workspace\" SET \"inviteHash\" = $1, \"allowImpersonation\" = true \
             WHERE id = $2",
        )
        .bind(&invite_hash)
        .bind(workspace_id)
        .execute(&state.core_pool)
        .await
        .expect("pointing the fixture workspace at a known invite hash");

        let unknown = selected_root(
            r#"query unknown { checkWorkspaceInviteHashIsValid(inviteHash: "no-such-hash-xyz") { isValid } }"#,
        );
        let payload = dispatch_public(&state, &unknown.field, &json!({})).await;
        assert!(
            payload.errors.is_empty(),
            "an unknown hash is a valid question, not an error: {:?}",
            payload.errors
        );
        assert_eq!(
            payload.data.expect("the root answers data")["checkWorkspaceInviteHashIsValid"]
                ["isValid"],
            json!(false),
            "the reference answers a decided boolean for a hash with no workspace"
        );

        let known = selected_root(&format!(
            r#"query known {{ checkWorkspaceInviteHashIsValid(inviteHash: "{invite_hash}") {{ isValid }} }}"#
        ));
        let payload = dispatch_public(&state, &known.field, &json!({})).await;
        assert_eq!(
            payload.data.expect("the root answers data")["checkWorkspaceInviteHashIsValid"]
                ["isValid"],
            json!(true),
            "the seeded workspace's own hash is valid, which no stub node can answer"
        );

        let found = selected_root(&format!(
            r#"query found {{ findWorkspaceFromInviteHash(inviteHash: "{invite_hash}") {{ id displayName logo allowImpersonation }} }}"#
        ));
        let payload = dispatch_public(&state, &found.field, &json!({})).await;
        assert!(
            payload.errors.is_empty(),
            "the fixture workspace resolves: {:?}",
            payload.errors
        );
        assert_eq!(
            payload.data.expect("the root answers data")["findWorkspaceFromInviteHash"],
            json!({
                "id": workspace_id.to_string(),
                "displayName": "Sign In Test",
                "logo": "",
                "allowImpersonation": true,
            }),
            "the node carries the workspace fields the reference selects, not stub nulls"
        );

        let missing = selected_root(
            r#"query missing { findWorkspaceFromInviteHash(inviteHash: "no-such-hash-xyz") { id } }"#,
        );
        let payload = dispatch_public(&state, &missing.field, &json!({})).await;
        assert!(
            payload.data.is_none(),
            "the reference nullifies the non-null root's data: {:?}",
            payload.data
        );
        let error = payload
            .errors
            .first()
            .expect("an unknown invite hash errors like the reference");
        assert_eq!(error.code, "BAD_USER_INPUT");
        assert_eq!(error.message, "Workspace does not exist");
        assert_eq!(
            error.extensions["userFriendlyMessage"],
            json!("Workspace does not exist.")
        );
        assert_eq!(error.extensions["subCode"], json!("INVALID_INPUT"));

        let short = selected_root(
            r#"query short { findWorkspaceFromInviteHash(inviteHash: "short") { id } }"#,
        );
        let payload = dispatch_public(&state, &short.field, &json!({})).await;
        let error = payload
            .errors
            .first()
            .expect("a short invite hash is rejected before the lookup");
        assert_eq!(error.code, "BAD_USER_INPUT");
        assert_eq!(
            error.message,
            "inviteHash must be longer than or equal to 10 characters"
        );
        assert_eq!(
            error.extensions["userFriendlyMessage"],
            json!("An error occurred.")
        );
        assert!(
            error.extensions.get("subCode").is_none(),
            "the class-validator rejection carries no subCode on the reference: {:?}",
            error.extensions
        );
        assert_eq!(
            measured_extension_keys(error),
            vec!["code", "userFriendlyMessage"],
            "the whole slot set, not just the missing key: the reference answers the same two \
             literals with exactly these two extensions keys, measured 2026-12-06 with a live token \
             (rust/parity/meta-converge-2/co1-envelope-2026-12-06/mc-ref-ext-frames.py): {:?}",
            error.extensions
        );

        let empty =
            selected_root(r#"query empty { findWorkspaceFromInviteHash(inviteHash: "") { id } }"#);
        let payload = dispatch_public(&state, &empty.field, &json!({})).await;
        let error = payload
            .errors
            .first()
            .expect("an empty invite hash is rejected before the lookup");
        assert_eq!(error.code, "BAD_USER_INPUT");
        assert_eq!(
            error.message,
            "inviteHash must be longer than or equal to 10 characters, inviteHash should not be empty",
            "an empty value breaks @MinLength and @IsNotEmpty together, and the reference joins both"
        );
        assert_eq!(
            error.extensions["userFriendlyMessage"],
            json!("An error occurred.")
        );

        cleanup_sign_in_fixture(&state.core_pool, &email, workspace_id).await;
    }

    #[tokio::test]
    async fn sso_exchange_root_reaches_its_arm_and_carries_the_reference_refusal_frame() {
        let Ok(database_url) = std::env::var("NUDGE_TEST_DATABASE_URL") else {
            return;
        };
        crate::workspace_migrations::ddl::test_support::migrate_core(&database_url)
            .await
            .expect("running isolated core migrations");

        let mut settings = auth_config();
        settings.pg_database_url = database_url;
        let state = crate::state::AppState::connect(&settings)
            .await
            .expect("connecting the sso-exchange test state");

        let query = r#"mutation sso { getAuthTokensFromSSOExchangeToken(ssoExchangeToken: "not-a-real-exchange-token") { tokens { accessOrWorkspaceAgnosticToken { token } } } }"#;
        let selected = selected_root(query);
        let payload = dispatch_public(&state, &selected.field, &json!({})).await;

        assert!(
            payload.data.is_none(),
            "getAuthTokensFromSSOExchangeToken must reach its arm, not the public fallthrough: {:?}",
            payload.data
        );
        let error = payload
            .errors
            .first()
            .expect("an unresolvable ssoExchangeToken must be refused by the arm");
        assert_eq!(error.code, "BAD_USER_INPUT");
        assert_eq!(error.message, "Invalid SSO exchange token");
        assert_eq!(error.extensions["subCode"], json!("INVALID_INPUT"));
        assert_eq!(
            error.extensions["userFriendlyMessage"],
            json!("Authentication failed, please sign in again."),
            "the reference carries its own friendly text with the exchange-token refusal"
        );
    }

    #[tokio::test]
    async fn sign_out_answers_the_reference_constant_rather_than_a_stub_false() {
        let Ok(database_url) = std::env::var("NUDGE_TEST_DATABASE_URL") else {
            return;
        };
        crate::workspace_migrations::ddl::test_support::migrate_core(&database_url)
            .await
            .expect("running isolated core migrations");

        let mut settings = auth_config();
        settings.pg_database_url = database_url;
        let state = crate::state::AppState::connect(&settings)
            .await
            .expect("connecting the sign-out test state");

        let selected = selected_root("mutation sign_out { signOut }");
        let payload = dispatch_public(&state, &selected.field, &json!({})).await;
        assert!(
            payload.errors.is_empty(),
            "signing out anonymously is not an error: {:?}",
            payload.errors
        );
        assert_eq!(
            payload.data.expect("the root answers data")["signOut"],
            json!(true),
            "upstream returns true from the try/finally path even with no session to revoke"
        );
    }

    #[test]
    fn the_auth_friendly_table_carries_the_upstream_descriptor_strings() {
        assert_eq!(
            super::auth_friendly_message("USER_NOT_FOUND"),
            "User not found."
        );
        assert_eq!(
            super::auth_friendly_message("FORBIDDEN_EXCEPTION"),
            "You do not have permission to perform this action."
        );
        assert_eq!(
            super::auth_friendly_message("SIGNUP_DISABLED"),
            "Sign up is disabled."
        );
        assert_eq!(
            super::auth_friendly_message("INVALID_INPUT"),
            "Invalid input provided."
        );
        assert_eq!(
            super::auth_friendly_message("CLIENT_NOT_FOUND"),
            "An error occurred."
        );
    }

    #[test]
    fn an_auth_code_without_a_friendly_message_publishes_the_rendered_string() {
        let mapped = super::auth_graphql_error(&crate::auth::error::AuthError::user_not_found(
            "User not found",
        ));

        assert_eq!(mapped.extensions["subCode"], json!("USER_NOT_FOUND"));
        assert_eq!(
            mapped.extensions["userFriendlyMessage"],
            json!("User not found."),
            "the metadata plane renders the message descriptor rather than publishing the object"
        );
        assert!(mapped.extensions["userFriendlyMessage"].is_string());
    }

    #[test]
    fn check_user_exists_answers_absent_for_a_malformed_address_and_refuses_an_empty_one() {
        let malformed = super::check_user_email_argument("not-a-email");

        assert!(
            matches!(malformed, Ok(None)),
            "the live reference answers checkUserExists(exists:false) for a malformed address, \
             so the root must not error: {malformed:?}"
        );

        let normalized = super::check_user_email_argument(" Mixed@Example.COM ")
            .ok()
            .flatten();

        assert_eq!(
            normalized,
            Some("mixed@example.com".to_string()),
            "a well-formed address reaches the query normalized the way the reference stores it"
        );

        for blank in ["", "   "] {
            let error = super::check_user_email_argument(blank)
                .expect_err("an empty email must be refused rather than answered as absent");

            assert_eq!(error.code, "BAD_USER_INPUT");
            assert_eq!(error.message, "email should not be empty");
        }

        assert_eq!(
            super::absent_user_answer()["exists"],
            json!(false),
            "the absent-user answer carries the reference's exists:false"
        );
        assert_eq!(
            super::absent_user_answer()["availableWorkspacesCount"],
            json!(0)
        );
        assert_eq!(
            super::absent_user_answer()["isEmailVerified"],
            json!(false),
            "the reference answers all three CheckUserExist fields for an unknown address"
        );
    }
    #[tokio::test]
    async fn the_auth_root_email_password_reset_link_answers_the_reference_success_constant() {
        let Ok(database_url) = std::env::var("NUDGE_TEST_DATABASE_URL") else {
            return;
        };
        crate::workspace_migrations::ddl::test_support::migrate_core(&database_url)
            .await
            .expect("running isolated core migrations");

        let mut settings = auth_config();
        settings.pg_database_url = database_url;
        let state = crate::state::AppState::connect(&settings)
            .await
            .expect("connecting the password-reset test state");

        let malformed = selected_root(
            r#"mutation { emailPasswordResetLink(email: "not-an-email") { success } }"#,
        );
        let payload = dispatch_public(&state, &malformed.field, &json!({})).await;
        assert!(
            payload.data.is_none(),
            "a malformed address must be refused by the reset root rather than answered with the \
             declared stub node: {:?}",
            payload.data
        );
        let error = payload
            .errors
            .first()
            .expect("a malformed email is refused before the link is queued");
        assert_eq!(
            (error.code, error.message.as_str()),
            ("BAD_USER_INPUT", "email must be an email"),
            "the reference refuses a malformed address with the class-validator email rule"
        );
        assert_eq!(
            error.extensions["userFriendlyMessage"],
            json!("An error occurred."),
            "the reference carries the generic descriptor on a class-validator rejection"
        );
        assert!(
            error.extensions.get("subCode").is_none(),
            "a class-validator rejection carries no subCode on the reference: {:?}",
            error.extensions
        );

        // The reset throttle is keyed by address at three sends per fifteen minutes
        // (`auth/account_tokens.rs:859`), so a fixed probe address makes this leg depend on how
        // many times the suite has run rather than on the code under test.
        let probe_email = format!("parity-reset-{}@example.com", uuid::Uuid::new_v4());
        let unknown = selected_root(&format!(
            "mutation {{ emailPasswordResetLink(email: \"{probe_email}\") {{ success }} }}"
        ));
        let payload = dispatch_public(&state, &unknown.field, &json!({})).await;
        assert!(
            payload.errors.is_empty(),
            "the reference does not reveal whether an address exists: {:?}",
            payload.errors
        );
        assert_eq!(
            payload.data.expect("the reset link root answers data")["emailPasswordResetLink"],
            json!({ "success": true }),
            "an unknown address still gets the EmailPasswordResetLink.success constant, which is \
             what stops the /auth/password-reset REST route from being the only way to ask"
        );
    }

    #[tokio::test]
    async fn the_auth_root_validate_password_reset_token_refuses_a_dead_token() {
        let Ok(database_url) = std::env::var("NUDGE_TEST_DATABASE_URL") else {
            return;
        };
        crate::workspace_migrations::ddl::test_support::migrate_core(&database_url)
            .await
            .expect("running isolated core migrations");

        let mut settings = auth_config();
        settings.pg_database_url = database_url;
        let state = crate::state::AppState::connect(&settings)
            .await
            .expect("connecting the token-validation test state");

        let dead = selected_root(
            r#"query { validatePasswordResetToken(passwordResetToken: "dead-parity-token") { id email hasPassword } }"#,
        );
        let payload = dispatch_public(&state, &dead.field, &json!({})).await;
        assert!(
            payload.data.is_none(),
            "a dead token must reach the auth lookup rather than answer the declared stub object: \
             {:?}",
            payload.data
        );
        let error = payload
            .errors
            .first()
            .expect("a dead password reset token is refused");
        assert_eq!(
            (error.code, error.message.as_str()),
            ("FORBIDDEN", "Token is invalid"),
            "the reference refuses an unknown token with FORBIDDEN Token is invalid, the same \
             string the auth handler raises"
        );
        assert_eq!(
            (
                error.extensions["subCode"].as_str(),
                error.extensions["userFriendlyMessage"].as_str(),
            ),
            (
                Some("FORBIDDEN_EXCEPTION"),
                Some("You do not have permission to perform this action.")
            ),
            "the reference stamps the dead-token refusal with the FORBIDDEN_EXCEPTION subCode and \
             the generic permission descriptor (reference-auth-envelope.txt, LEG \
             validatePasswordResetToken-dead)"
        );

        let empty =
            selected_root(r#"query { validatePasswordResetToken(passwordResetToken: "") { id } }"#);
        let payload = dispatch_public(&state, &empty.field, &json!({})).await;
        let error = payload
            .errors
            .first()
            .expect("an empty token is refused before the lookup");
        assert_eq!(
            (error.code, error.message.as_str()),
            ("BAD_USER_INPUT", "passwordResetToken should not be empty"),
            "the reference validates the DTO, so an empty token is not a lookup miss"
        );
    }

    #[tokio::test]
    async fn the_auth_root_update_password_via_reset_token_refuses_a_dead_token() {
        let Ok(database_url) = std::env::var("NUDGE_TEST_DATABASE_URL") else {
            return;
        };
        crate::workspace_migrations::ddl::test_support::migrate_core(&database_url)
            .await
            .expect("running isolated core migrations");

        let mut settings = auth_config();
        settings.pg_database_url = database_url;
        let state = crate::state::AppState::connect(&settings)
            .await
            .expect("connecting the password-update test state");

        let dead = selected_root(
            r#"mutation { updatePasswordViaResetToken(passwordResetToken: "dead-parity-token", newPassword: "ParityPassword1") { success } }"#,
        );
        let payload = dispatch_public(&state, &dead.field, &json!({})).await;
        assert!(
            payload.data.is_none(),
            "the password write must not answer the InvalidatePassword stub node for a token the \
             store has never heard of: {:?}",
            payload.data
        );
        let error = payload
            .errors
            .first()
            .expect("a dead password reset token cannot carry a password write");
        assert_eq!(
            (error.code, error.message.as_str()),
            ("FORBIDDEN", "Token is invalid"),
            "the reference refuses the write with the same FORBIDDEN Token is invalid as the \
             validation root"
        );
        assert_eq!(
            (
                error.extensions["subCode"].as_str(),
                error.extensions["userFriendlyMessage"].as_str(),
            ),
            (
                Some("FORBIDDEN_EXCEPTION"),
                Some("You do not have permission to perform this action.")
            ),
            "the write root carries the same FORBIDDEN_EXCEPTION envelope as the query root \
             (reference-auth-envelope.txt, LEG updatePasswordViaResetToken-dead)"
        );
    }

    #[tokio::test]
    async fn the_auth_root_resend_email_verification_token_refuses_before_the_mailer() {
        let Ok(database_url) = std::env::var("NUDGE_TEST_DATABASE_URL") else {
            return;
        };
        crate::workspace_migrations::ddl::test_support::migrate_core(&database_url)
            .await
            .expect("running isolated core migrations");

        let mut settings = auth_config();
        settings.pg_database_url = database_url;
        let state = crate::state::AppState::connect(&settings)
            .await
            .expect("connecting the verification-resend test state");

        let originless = selected_root(
            r#"mutation { resendEmailVerificationToken(email: "verify-probe@example.com", origin: "") { success } }"#,
        );
        let payload = dispatch_public(&state, &originless.field, &json!({})).await;
        let error = payload
            .errors
            .first()
            .expect("an empty origin is refused by the DTO the reference validates");
        assert_eq!(
            (error.code, error.message.as_str()),
            ("BAD_USER_INPUT", "origin should not be empty"),
            "origin is a required String! on the reference root, so an empty value is a \
             validation refusal rather than a redirect to nowhere"
        );

        let unknown = selected_root(
            r#"mutation { resendEmailVerificationToken(email: "verify-probe@example.com", origin: "http://127.0.0.1:3023") { success } }"#,
        );
        let payload = dispatch_public(&state, &unknown.field, &json!({})).await;
        assert!(
            payload.data.is_none(),
            "the resend root must reach the verification gate rather than answer \
             ResendEmailVerificationToken's stub node: {:?}",
            payload.data
        );
        let error = payload
            .errors
            .first()
            .expect("a resend with verification switched off is refused");
        assert_eq!(
            (error.code, error.message.as_str()),
            (
                "BAD_USER_INPUT",
                "Email verification token cannot be sent because email verification is not required"
            ),
            "the reference answers this exact BAD_USER_INPUT string when verification is off, \
             which is the state the port runs in"
        );
        assert_eq!(
            (
                error.extensions["subCode"].as_str(),
                error.extensions["userFriendlyMessage"].as_str(),
            ),
            (
                Some("EMAIL_VERIFICATION_NOT_REQUIRED"),
                Some("Email verification not required.")
            ),
            "the refusal carries its own subCode and descriptor rather than the catalogue's \
             fallback (reference-auth-envelope.txt, LEG resendEmailVerificationToken-unknown)"
        );
    }

    #[tokio::test]
    async fn the_auth_root_verify_email_and_get_login_token_refuses_a_dead_verification_token() {
        let Ok(database_url) = std::env::var("NUDGE_TEST_DATABASE_URL") else {
            return;
        };
        crate::workspace_migrations::ddl::test_support::migrate_core(&database_url)
            .await
            .expect("running isolated core migrations");

        let mut settings = auth_config();
        settings.pg_database_url = database_url;
        let state = crate::state::AppState::connect(&settings)
            .await
            .expect("connecting the email-verification test state");

        let dead = selected_root(
            r#"mutation { verifyEmailAndGetLoginToken(emailVerificationToken: "dead-parity-token", email: "verify-probe@example.com", origin: "http://127.0.0.1:3023") { loginToken { token expiresAt } workspaceUrls { subdomainUrl } } }"#,
        );
        let payload = dispatch_public(&state, &dead.field, &json!({})).await;
        assert!(
            payload.data.is_none(),
            "a dead verification token must not answer the VerifyEmailAndGetLoginToken stub node: \
             {:?}",
            payload.data
        );
        let error = payload
            .errors
            .first()
            .expect("a dead email verification token is refused");
        assert_eq!(
            (error.code, error.message.as_str()),
            ("FORBIDDEN", "Invalid email verification token"),
            "the reference refuses an unknown verification token with FORBIDDEN, and the port's \
             INVALID_TOKEN code maps onto that envelope rather than INTERNAL_SERVER_ERROR"
        );
        assert_eq!(
            (
                error.extensions["subCode"].as_str(),
                error.extensions["userFriendlyMessage"].as_str(),
            ),
            (
                Some("INVALID_TOKEN"),
                Some("There is an issue with your token. Please try again.")
            ),
            "the reference stamps INVALID_TOKEN with its own descriptor, which the port's \
             catalogue fallback of \"An error occurred.\" would not reproduce \
             (reference-auth-envelope.txt, LEG verifyEmailAndGetLoginToken-dead)"
        );
    }

    #[test]
    fn the_invitation_refusal_renders_the_reference_friendly_message() {
        let mapped = super::auth_graphql_error(&crate::auth::error::AuthError::new(
            403,
            "INVALID_INVITATION",
            "Invalid appToken",
        ));

        assert_eq!(
            (mapped.code, mapped.message.as_str()),
            ("INTERNAL_SERVER_ERROR", "Invalid appToken"),
            "the reference answers the dead-appToken leg of resendWorkspaceInvitation with \
             INTERNAL_SERVER_ERROR, so the auth layer's 403 must not be re-labelled forbidden \
             (rust/parity/resend-invitation-2fa-2026-12-04/reference-invitation-envelope.txt, \
             LEG resendWorkspaceInvitation-dead-app-token-id)"
        );
        assert_eq!(
            mapped.extensions["userFriendlyMessage"],
            json!("There is an issue with your invitation. Please try again."),
            "the invitation refusal carries its own descriptor, not the catalogue's fallback"
        );
        let frame = mapped.to_json();
        assert!(
            mapped.extensions.get("subCode").is_none(),
            "the reference's INTERNAL_SERVER_ERROR envelope for this refusal carries no subCode \
             key at all, on any of the four uuid literals tried (rust/parity/auth-transport-2/\
             resend-error-contract-2026-12-05/ref-extensions-2026-12-05.txt): {:?}",
            frame["extensions"]
        );
        assert_eq!(
            frame["extensions"]["code"],
            json!("INTERNAL_SERVER_ERROR"),
            "the category code survives the removal of the subCode slot"
        );
        let mut keys: Vec<&str> = frame["extensions"]
            .as_object()
            .expect("the refusal frame carries object extensions")
            .keys()
            .map(String::as_str)
            .collect();
        keys.sort_unstable();
        assert_eq!(
            keys,
            vec!["code", "userFriendlyMessage"],
            "the refusal envelope is exactly the two keys the reference stamps, in either order: {:?}",
            frame["extensions"]
        );

        let guard = super::auth_graphql_error(&crate::auth::error::AuthError::new(
            403,
            "FORBIDDEN_EXCEPTION",
            "You are not allowed to perform this action.",
        ));
        assert_eq!(
            guard.extensions["subCode"],
            json!("FORBIDDEN_EXCEPTION"),
            "a guard code keeps its subCode, which is what the reference stamps for the same \
             class (rust/parity/auth-transport-2/resend-error-contract-2026-12-05/port-subcode-\
             2026-12-05.txt anonymous leg) - the rule is per code, not a blanket removal"
        );
    }

    #[tokio::test]
    async fn the_auth_root_resend_workspace_invitation_reaches_the_invitation_lookup() {
        let Ok(database_url) = std::env::var("NUDGE_TEST_DATABASE_URL") else {
            return;
        };
        crate::workspace_migrations::ddl::test_support::migrate_core(&database_url)
            .await
            .expect("running isolated core migrations");

        let mut settings = auth_config();
        settings.pg_database_url = database_url;
        let state = crate::state::AppState::connect(&settings)
            .await
            .expect("connecting the invitation-resend test state");

        let (email, _, workspace_id, _, user_id) = seed_sign_in_workspace(&state.core_pool).await;
        let auth = crate::auth::middleware::AuthContext {
            token_type: crate::auth::jwt_service::TokenType::Access,
            user_id: Some(user_id),
            workspace_id: Some(workspace_id),
            user_workspace_id: None,
            workspace_member_id: None,
            api_key_id: None,
            api_key_name: None,
            agent_id: None,
            auth_provider: None,
            application: None,
            is_impersonating: false,
        };
        let variables = json!({});

        let dead = selected_root(
            r#"mutation { resendWorkspaceInvitation(appTokenId: "00000000-dead-4000-8000-000000000000") { result { id } errors } }"#,
        );
        let ctx = OperationContext {
            state: &state,
            workspace_id,
            auth: Some(&auth),
            selection: &dead.field,
            variables: &variables,
            is_query: false,
        };
        let payload = dispatch(&ctx).await;
        assert!(
            payload.data.is_none(),
            "a dead app token must be refused by the invitation lookup rather than answered with \
             the SendInvitations stub node: {:?}",
            payload.data
        );
        let error = payload
            .errors
            .first()
            .expect("an app token with no row is refused");
        assert_eq!(
            (error.code, error.message.as_str()),
            ("INTERNAL_SERVER_ERROR", "Invalid appToken"),
            "the reference refuses a dead appTokenId with this exact pair"
        );
        assert_eq!(
            error.extensions["userFriendlyMessage"],
            json!("There is an issue with your invitation. Please try again."),
            "the dispatched answer reaches the auth handler, which is the only writer of the \
             invitation descriptor on this plane"
        );
        assert!(
            error.extensions.get("subCode").is_none(),
            "the dead-appToken refusal is an INTERNAL_SERVER_ERROR, and the reference stamps no \
             subCode for that category on any of the literals tried: {:?}",
            error.extensions
        );
        let wire = error.to_json();
        let mut dead_keys: Vec<&str> = wire["extensions"]
            .as_object()
            .expect("the refusal carries object extensions")
            .keys()
            .map(String::as_str)
            .collect();
        dead_keys.sort_unstable();
        assert_eq!(
            dead_keys,
            vec!["code", "userFriendlyMessage"],
            "the dispatched envelope holds exactly the reference's two extension keys: {:?}",
            wire["extensions"]
        );

        let malformed = selected_root(
            r#"mutation { resendWorkspaceInvitation(appTokenId: "") { result { id } errors } }"#,
        );
        let ctx = OperationContext {
            state: &state,
            workspace_id,
            auth: Some(&auth),
            selection: &malformed.field,
            variables: &variables,
            is_query: false,
        };
        let payload = dispatch(&ctx).await;
        let error = payload
            .errors
            .first()
            .expect("an empty app token id is refused");
        assert_eq!(
            (error.code, error.message.as_str()),
            (
                "INTERNAL_SERVER_ERROR",
                "invalid input syntax for type uuid: \"\""
            ),
            "the reference passes the empty string to its uuid cast, so an empty appTokenId is a \
             cast refusal rather than the DTO's should-not-be-empty rule"
        );
        assert_eq!(
            error.extensions["userFriendlyMessage"],
            json!("An error occurred."),
            "the cast refusal has no descriptor of its own"
        );
        assert!(
            error.extensions.get("subCode").is_none(),
            "the cast refusal is byte-equal to the reference on all four slots, including the \
             absence of subCode: {:?}",
            error.extensions
        );

        let absent =
            selected_root(r#"mutation { resendWorkspaceInvitation { result { id } errors } }"#);
        let ctx = OperationContext {
            state: &state,
            workspace_id,
            auth: Some(&auth),
            selection: &absent.field,
            variables: &variables,
            is_query: false,
        };
        let payload = dispatch(&ctx).await;
        let error = payload
            .errors
            .first()
            .expect("the required String! argument is refused");
        assert_eq!(
            (error.code, error.message.as_str()),
            (
                "GRAPHQL_VALIDATION_FAILED",
                "Field \"resendWorkspaceInvitation\" argument \"appTokenId\" of type \"String!\" is required, but it was not provided."
            ),
            "appTokenId is required on the reference root, and the refusal is the validator's own \
             category rather than a user-input one"
        );

        cleanup_sign_in_fixture(&state.core_pool, &email, workspace_id).await;
    }

    #[tokio::test]
    async fn the_auth_root_delete_two_factor_method_removes_the_row_it_names() {
        let Ok(database_url) = std::env::var("NUDGE_TEST_DATABASE_URL") else {
            return;
        };
        crate::workspace_migrations::ddl::test_support::migrate_core(&database_url)
            .await
            .expect("running isolated core migrations");

        let mut settings = auth_config();
        settings.pg_database_url = database_url;
        let state = crate::state::AppState::connect(&settings)
            .await
            .expect("connecting the two-factor deletion test state");

        let (email, _, workspace_id, _, user_id) = seed_sign_in_workspace(&state.core_pool).await;
        let (user_workspace_id,): (Uuid,) = sqlx::query_as(
            "SELECT id FROM core.\"userWorkspace\" WHERE \"userId\" = $1 AND \"workspaceId\" = $2",
        )
        .bind(user_id)
        .bind(workspace_id)
        .fetch_one(&state.core_pool)
        .await
        .expect("the seeded membership the method hangs from");

        let method_id = Uuid::new_v4();
        sqlx::query(
            "INSERT INTO core.\"twoFactorAuthenticationMethod\" (id, \"userWorkspaceId\", secret, \
             status, strategy, \"workspaceId\") VALUES ($1, $2, $3, 'PENDING', 'TOTP', $4)",
        )
        .bind(method_id)
        .bind(user_workspace_id)
        .bind("enc:v2:nudge-test-secret")
        .bind(workspace_id)
        .execute(&state.core_pool)
        .await
        .expect("seeding the enrolled method");

        let auth = crate::auth::middleware::AuthContext {
            token_type: crate::auth::jwt_service::TokenType::Access,
            user_id: Some(user_id),
            workspace_id: Some(workspace_id),
            user_workspace_id: None,
            workspace_member_id: None,
            api_key_id: None,
            api_key_name: None,
            agent_id: None,
            auth_provider: None,
            application: None,
            is_impersonating: false,
        };
        let variables = json!({});

        let owned_document = format!(
            r#"mutation {{ deleteTwoFactorAuthenticationMethod(twoFactorAuthenticationMethodId: "{method_id}") {{ success }} }}"#
        );
        let owned = selected_root(&owned_document);
        let ctx = OperationContext {
            state: &state,
            workspace_id,
            auth: Some(&auth),
            selection: &owned.field,
            variables: &variables,
            is_query: false,
        };
        let payload = dispatch(&ctx).await;
        assert_eq!(
            payload.data,
            Some(json!({ "deleteTwoFactorAuthenticationMethod": { "success": true } })),
            "the reference answers its own method id with the success node, so the carrier must \
             reach the enrollment table rather than the stub shape (rust/parity/\
             metadata-stub-arms-2026-12-05/legs-reference-answers.txt, LEG \
             deleteTwoFactorAuthenticationMethod-owned-row)"
        );

        let (remaining,): (i64,) = sqlx::query_as(
            "SELECT count(*) FROM core.\"twoFactorAuthenticationMethod\" WHERE id = $1",
        )
        .bind(method_id)
        .fetch_one(&state.core_pool)
        .await
        .expect("counting the method row after the carrier ran");
        assert_eq!(
            remaining, 0,
            "the success node is only parity when the row it names is gone"
        );

        let bogus = selected_root(
            r#"mutation { deleteTwoFactorAuthenticationMethod(twoFactorAuthenticationMethodId: "00000000-dead-4000-8000-000000000000") { success } }"#,
        );
        let ctx = OperationContext {
            state: &state,
            workspace_id,
            auth: Some(&auth),
            selection: &bogus.field,
            variables: &variables,
            is_query: false,
        };
        let payload = dispatch(&ctx).await;
        let error = payload
            .errors
            .first()
            .expect("a method id with no row is refused by the enrollment lookup");
        assert_eq!(
            (error.code, error.message.as_str()),
            (
                "BAD_USER_INPUT",
                "Two-factor authentication method not found"
            ),
            "the live reference refuses a method id it does not own with this exact pair"
        );
        assert_eq!(
            error.extensions["subCode"],
            json!("INVALID_INPUT"),
            "the refusal keeps the auth layer's own subCode"
        );
        assert_eq!(
            error.extensions["userFriendlyMessage"],
            json!("Invalid input provided."),
            "the refusal carries the descriptor the reference sends, as a bare string"
        );

        cleanup_sign_in_fixture(&state.core_pool, &email, workspace_id).await;
    }

    #[tokio::test]
    async fn the_auth_root_revoke_api_key_revokes_the_row_it_names() {
        let Ok(database_url) = std::env::var("NUDGE_TEST_DATABASE_URL") else {
            return;
        };
        crate::workspace_migrations::ddl::test_support::migrate_core(&database_url)
            .await
            .expect("running isolated core migrations");

        let mut settings = auth_config();
        settings.pg_database_url = database_url;
        let state = crate::state::AppState::connect(&settings)
            .await
            .expect("connecting the api-key revocation test state");

        let (email, _, workspace_id, _, _) = seed_sign_in_workspace(&state.core_pool).await;
        let api_key_id = Uuid::new_v4();
        sqlx::query(
            "INSERT INTO core.\"apiKey\" (id, name, \"expiresAt\", \"revokedAt\", \"workspaceId\") \
             VALUES ($1, 'MC carrier fixture', now() + interval '1 hour', NULL, $2)",
        )
        .bind(api_key_id)
        .bind(workspace_id)
        .execute(&state.core_pool)
        .await
        .expect("seeding an unrevoked api key");

        let auth = crate::auth::middleware::AuthContext {
            token_type: crate::auth::jwt_service::TokenType::Access,
            user_id: Some(Uuid::new_v4()),
            workspace_id: Some(workspace_id),
            user_workspace_id: None,
            workspace_member_id: None,
            api_key_id: None,
            api_key_name: None,
            agent_id: None,
            auth_provider: None,
            application: None,
            is_impersonating: false,
        };
        let variables = json!({});

        let owned_document = format!(
            r#"mutation {{ revokeApiKey(input: {{ id: "{api_key_id}" }}) {{ id name revokedAt }} }}"#
        );
        let owned = selected_root(&owned_document);
        let ctx = OperationContext {
            state: &state,
            workspace_id,
            auth: Some(&auth),
            selection: &owned.field,
            variables: &variables,
            is_query: false,
        };
        let payload = dispatch(&ctx).await;
        assert!(
            payload.errors.is_empty(),
            "the reference returns the node with no error frame: {:?}",
            payload
                .errors
                .first()
                .map(|error| (error.code, error.message.as_str()))
        );
        let data = payload
            .data
            .expect("the armed root answers a data slot, not an errors-only frame");
        let node = &data["revokeApiKey"];
        assert_eq!(
            node["id"],
            json!(api_key_id.to_string()),
            "the node is the row the carrier was handed, not a stub placeholder"
        );
        assert_eq!(
            node["name"],
            json!("MC carrier fixture"),
            "the node is projected from the stored row through the caller's own selection"
        );
        assert!(
            node["revokedAt"].is_string(),
            "the reference stamps revokedAt on the node it returns; the stub shape leaves the \
             whole selection null: {node}"
        );

        let (revoked,): (bool,) =
            sqlx::query_as("SELECT \"revokedAt\" IS NOT NULL FROM core.\"apiKey\" WHERE id = $1")
                .bind(api_key_id)
                .fetch_one(&state.core_pool)
                .await
                .expect("reading the api key row after the carrier ran");
        assert!(
            revoked,
            "the row census is the independent counter for this arm: the seed left revokedAt NULL \
             and only the auth layer's UPDATE sets it, which the stub_root fallthrough never issues"
        );

        let orphan = Uuid::new_v4();
        let orphan_document = format!(
            r#"mutation {{ revokeApiKey(input: {{ id: "{orphan}" }}) {{ id revokedAt }} }}"#
        );
        let orphan_selection = selected_root(&orphan_document);
        let ctx = OperationContext {
            state: &state,
            workspace_id,
            auth: Some(&auth),
            selection: &orphan_selection.field,
            variables: &variables,
            is_query: false,
        };
        let payload = dispatch(&ctx).await;
        assert!(
            payload.errors.is_empty(),
            "an id owning no row is answered without an error frame on the reference, so the arm \
             must not turn the lookup's API_KEY_NOT_FOUND into an envelope: {:?}",
            payload
                .errors
                .first()
                .map(|error| (error.code, error.message.as_str()))
        );
        assert_eq!(
            payload.data,
            Some(json!({ "revokeApiKey": Value::Null })),
            "rust/parity/metadata-stub-arms-2026-12-05/legs-reference-arg-errors.txt, LEG \
             id-owns-no-row, is data.revokeApiKey = null"
        );

        let malformed = selected_root(
            r#"mutation { revokeApiKey(input: { id: "not-a-uuid" }) { id revokedAt } }"#,
        );
        let ctx = OperationContext {
            state: &state,
            workspace_id,
            auth: Some(&auth),
            selection: &malformed.field,
            variables: &variables,
            is_query: false,
        };
        let payload = dispatch(&ctx).await;
        let error = payload
            .errors
            .first()
            .expect("the reference leaks the postgres uuid cast through the root");
        assert_eq!(
            (error.code, error.message.as_str()),
            (
                "INTERNAL_SERVER_ERROR",
                "invalid input syntax for type uuid: \"not-a-uuid\""
            ),
            "the live reference answers this pair rather than a validation refusal for a \
             syntactically invalid UUID inside the input object"
        );
        assert_eq!(
            error.extensions["userFriendlyMessage"],
            json!("An error occurred."),
            "the internal error keeps the reference's own generic descriptor"
        );
        assert_eq!(
            payload.data,
            Some(json!({ "revokeApiKey": Value::Null })),
            "the nullable ApiKey root carries a null data slot beside the error"
        );

        let anonymous = Uuid::new_v4();
        sqlx::query(
            "INSERT INTO core.\"apiKey\" (id, name, \"expiresAt\", \"revokedAt\", \"workspaceId\") \
             VALUES ($1, 'MC untouched fixture', now() + interval '1 hour', NULL, $2)",
        )
        .bind(anonymous)
        .bind(workspace_id)
        .execute(&state.core_pool)
        .await
        .expect("seeding the row the refused call must leave alone");
        let anonymous_document = format!(
            r#"mutation {{ revokeApiKey(input: {{ id: "{anonymous}" }}) {{ id revokedAt }} }}"#
        );
        let anonymous_selection = selected_root(&anonymous_document);
        let ctx = OperationContext {
            state: &state,
            workspace_id,
            auth: None,
            selection: &anonymous_selection.field,
            variables: &variables,
            is_query: false,
        };
        let payload = dispatch(&ctx).await;
        let error = payload
            .errors
            .first()
            .expect("an unauthenticated caller is refused before the row is touched");
        assert_eq!(
            (error.code, error.message.as_str()),
            ("UNAUTHENTICATED", "Missing authentication token"),
            "the anonymous not-a-uuid leg on the reference answers the credential refusal, which \
             places the auth check ahead of the uuid cast"
        );
        let (still_valid,): (bool,) =
            sqlx::query_as("SELECT \"revokedAt\" IS NULL FROM core.\"apiKey\" WHERE id = $1")
                .bind(anonymous)
                .fetch_one(&state.core_pool)
                .await
                .expect("re-reading the second row after the anonymous call");
        assert!(
            still_valid,
            "a caller the carrier refused must leave the row it named unrevoked"
        );

        sqlx::query("DELETE FROM core.\"apiKey\" WHERE id = ANY($1)")
            .bind(vec![api_key_id, anonymous])
            .execute(&state.core_pool)
            .await
            .expect("removing the seeded api keys");
        cleanup_sign_in_fixture(&state.core_pool, &email, workspace_id).await;
    }

    #[tokio::test]
    async fn the_auth_root_generate_api_key_token_mints_a_token_that_verifies() {
        let Ok(database_url) = std::env::var("NUDGE_TEST_DATABASE_URL") else {
            return;
        };
        crate::workspace_migrations::ddl::test_support::migrate_core(&database_url)
            .await
            .expect("running isolated core migrations");

        let mut settings = auth_config();
        settings.pg_database_url = database_url;
        let state = crate::state::AppState::connect(&settings)
            .await
            .expect("connecting the api-key minting test state");

        let (email, _, workspace_id, _, _) = seed_sign_in_workspace(&state.core_pool).await;
        let live_key = Uuid::new_v4();
        let revoked_key = Uuid::new_v4();
        for (id, revoked) in [(live_key, false), (revoked_key, true)] {
            sqlx::query(if revoked {
                "INSERT INTO core.\"apiKey\" (id, name, \"expiresAt\", \"revokedAt\", \"workspaceId\") \
                 VALUES ($1, 'MC revoked fixture', now() + interval '1 day', now(), $2)"
            } else {
                "INSERT INTO core.\"apiKey\" (id, name, \"expiresAt\", \"revokedAt\", \"workspaceId\") \
                 VALUES ($1, 'MC mint fixture', now() + interval '1 day', NULL, $2)"
            })
            .bind(id)
            .bind(workspace_id)
            .execute(&state.core_pool)
            .await
            .expect("seeding the api keys the carrier is handed");
        }

        let auth = crate::auth::middleware::AuthContext {
            token_type: crate::auth::jwt_service::TokenType::Access,
            user_id: Some(Uuid::new_v4()),
            workspace_id: Some(workspace_id),
            user_workspace_id: None,
            workspace_member_id: None,
            api_key_id: None,
            api_key_name: None,
            agent_id: None,
            auth_provider: None,
            application: None,
            is_impersonating: false,
        };
        let mint_document = format!(
            r#"mutation {{ generateApiKeyToken(apiKeyId: "{live_key}", expiresAt: "2030-01-01T00:00:00.000Z") {{ token }} }}"#
        );
        let payload = dispatch_auth_root(&state, workspace_id, Some(&auth), &mint_document).await;
        assert!(
            payload.errors.is_empty(),
            "the reference mints for a key the workspace owns: {:?}",
            payload
                .errors
                .first()
                .map(|error| (error.code, error.message.as_str()))
        );
        let token = payload.data.as_ref().and_then(|data| {
            data["generateApiKeyToken"]["token"]
                .as_str()
                .map(str::to_owned)
        });
        let token = token.expect("the armed root answers the ApiKeyToken node with a token string");
        let claims = state
            .jwt
            .verify_typed(&token, crate::auth::jwt_service::TokenType::ApiKey)
            .await
            .expect(
                "the independent counter: the minted string verifies against the server's own keys",
            );
        assert_eq!(
            claims["jti"],
            json!(live_key.to_string()),
            "the token is bound to the key the caller named, which a stub placeholder cannot be"
        );
        assert_eq!(
            claims["workspaceId"],
            json!(workspace_id.to_string()),
            "the token carries the workspace the credential resolved to"
        );

        let orphan = Uuid::new_v4();
        let orphan_document = format!(
            r#"mutation {{ generateApiKeyToken(apiKeyId: "{orphan}", expiresAt: "2030-01-01T00:00:00.000Z") {{ token }} }}"#
        );
        let payload = dispatch_auth_root(&state, workspace_id, Some(&auth), &orphan_document).await;
        let error = payload
            .errors
            .first()
            .expect("a key the workspace does not own is refused");
        assert_eq!(
            (error.code, error.message.as_str()),
            (
                "INTERNAL_SERVER_ERROR",
                format!("API Key with id {orphan} not found").as_str()
            ),
            "rust/parity/metadata-stub-arms-2026-12-05/legs-reference-arg-errors.txt, LEG \
             id-owns-no-row, carries the lookup's own sentence as an internal error"
        );
        assert_eq!(
            error.extensions["userFriendlyMessage"],
            json!("API key not found."),
            "the descriptor is the reference's, not the auth layer's 404 wording"
        );
        assert_eq!(
            payload.to_json()["data"],
            Value::Null,
            "ApiKeyToken! is non-null, so the frame the transport renders carries a null data \
             node rather than a node slot: \
             rust/parity/metadata-stub-arms-2026-12-05/legs-reference-arg-errors-root3.txt, LEG \
             id-owns-no-row RAW ends with `\"data\":null`"
        );

        let malformed_document = r#"mutation { generateApiKeyToken(apiKeyId: "not-a-uuid", expiresAt: "2030-01-01T00:00:00.000Z") { token } }"#;
        let payload =
            dispatch_auth_root(&state, workspace_id, Some(&auth), malformed_document).await;
        let error = payload
            .errors
            .first()
            .expect("the reference refuses a non-uuid apiKeyId as user input");
        assert_eq!(
            (error.code, error.message.as_str()),
            ("BAD_USER_INPUT", "apiKeyId must be a UUID"),
            "the live reference answers this pair rather than leaking a database cast, which is \
             how it differs from the revokeApiKey root"
        );
        assert_eq!(
            error.extensions["userFriendlyMessage"],
            json!("An error occurred."),
            "the refusal keeps the generic descriptor the reference sends"
        );

        let compound_document = r#"mutation { generateApiKeyToken(apiKeyId: "bf29b3b6-9afb-4cf2-a1f2-ce5a509f98a6", expiresAt: "tomorrow") { token } }"#;
        let payload =
            dispatch_auth_root(&state, workspace_id, Some(&auth), compound_document).await;
        let error = payload
            .errors
            .first()
            .expect("the missing key is still refused");
        assert!(
            error.message.contains("API Key with id"),
            "the measured precedence is the key lookup first: the reference answers the not-found \
             frame for a bad `expiresAt` on a key it does not own, got {}/{}",
            error.code,
            error.message
        );

        let anonymous_document = format!(
            r#"mutation {{ generateApiKeyToken(apiKeyId: "{live_key}", expiresAt: "2030-01-01T00:00:00.000Z") {{ token }} }}"#
        );
        let payload = dispatch_auth_root(&state, workspace_id, None, &anonymous_document).await;
        let error = payload
            .errors
            .first()
            .expect("an unauthenticated caller is refused before the mint");
        assert_eq!(
            (error.code, error.message.as_str()),
            ("UNAUTHENTICATED", "Missing authentication token"),
            "the credential check precedes the uuid cast, which is what the anonymous \
             not-a-uuid leg measures"
        );

        let revoked_document = format!(
            r#"mutation {{ generateApiKeyToken(apiKeyId: "{revoked_key}", expiresAt: "2030-01-01T00:00:00.000Z") {{ token }} }}"#
        );
        let payload =
            dispatch_auth_root(&state, workspace_id, Some(&auth), &revoked_document).await;
        assert!(
            !payload.errors.is_empty(),
            "a revoked key must not mint through the carrier"
        );
        let leaked = payload
            .data
            .as_ref()
            .and_then(|data| data["generateApiKeyToken"]["token"].as_str())
            .unwrap_or_default();
        assert!(
            leaked.is_empty(),
            "the refusal carries no token string in the data slot: {leaked}"
        );

        sqlx::query("DELETE FROM core.\"apiKey\" WHERE id = ANY($1)")
            .bind(vec![live_key, revoked_key])
            .execute(&state.core_pool)
            .await
            .expect("removing the seeded api keys");
        cleanup_sign_in_fixture(&state.core_pool, &email, workspace_id).await;
    }

    #[tokio::test]
    async fn the_auth_root_initiate_otp_provisioning_for_authenticated_user_issues_a_real_secret() {
        let Ok(database_url) = std::env::var("NUDGE_TEST_DATABASE_URL") else {
            return;
        };

        async fn rows(pool: &sqlx::PgPool, workspace_id: Uuid) -> i64 {
            let (count,): (i64,) = sqlx::query_as(
                "SELECT count(*) FROM core.\"twoFactorAuthenticationMethod\" \
                 WHERE \"workspaceId\" = $1 AND \"deletedAt\" IS NULL",
            )
            .bind(workspace_id)
            .fetch_one(pool)
            .await
            .expect("counting the enrollment rows");

            count
        }

        async fn stored_method(
            pool: &sqlx::PgPool,
            workspace_id: Uuid,
        ) -> Option<(String, String)> {
            sqlx::query_as(
                "SELECT secret, status::text FROM core.\"twoFactorAuthenticationMethod\" \
                 WHERE \"workspaceId\" = $1 AND \"deletedAt\" IS NULL",
            )
            .bind(workspace_id)
            .fetch_optional(pool)
            .await
            .expect("reading the enrollment row")
        }

        async fn set_status(pool: &sqlx::PgPool, workspace_id: Uuid, status: &str) {
            sqlx::query(
                "UPDATE core.\"twoFactorAuthenticationMethod\" \
                 SET status = $2::core.\"twoFactorAuthenticationMethod_status_enum\" \
                 WHERE \"workspaceId\" = $1",
            )
            .bind(workspace_id)
            .bind(status)
            .execute(pool)
            .await
            .expect("setting the enrollment status the next leg is written against");
        }

        crate::workspace_migrations::ddl::test_support::migrate_core(&database_url)
            .await
            .expect("running isolated core migrations");

        let mut settings = auth_config();
        settings.pg_database_url = database_url;
        let state = crate::state::AppState::connect(&settings)
            .await
            .expect("connecting the provisioning test state");

        let (email, _, workspace_id, _, user_id) = seed_sign_in_workspace(&state.core_pool).await;
        let document =
            "mutation { initiateOTPProvisioningForAuthenticatedUser { uri __typename } }";

        let payload = dispatch_auth_root(&state, workspace_id, None, document).await;
        let error = payload
            .errors
            .first()
            .expect("an anonymous carrier call is refused, not stubbed");
        assert_eq!(
            (error.code, error.message.as_str()),
            ("UNAUTHENTICATED", "Missing authentication token"),
            "rust/parity/metadata-stub-arms-2026-12-05/legs-reference-arg-errors-root4.txt, LEG \
             anonymous-valid, the same pair roots 2 and 3 answer"
        );
        assert_eq!(
            rows(&state.core_pool, workspace_id).await,
            0,
            "the credential guard runs before the enrollment write, so an anonymous call leaves \
             no half-provisioned method behind"
        );

        let auth = crate::auth::middleware::AuthContext {
            token_type: crate::auth::jwt_service::TokenType::Access,
            user_id: Some(user_id),
            workspace_id: Some(workspace_id),
            user_workspace_id: None,
            workspace_member_id: None,
            api_key_id: None,
            api_key_name: None,
            agent_id: None,
            auth_provider: None,
            application: None,
            is_impersonating: false,
        };
        let payload = dispatch_auth_root(&state, workspace_id, Some(&auth), document).await;
        let node = payload
            .data
            .as_ref()
            .and_then(|data| data["initiateOTPProvisioningForAuthenticatedUser"].as_object())
            .cloned()
            .expect("the armed root answers the provisioning node");
        let uri = node
            .get("uri")
            .and_then(Value::as_str)
            .expect("the node carries the otpauth uri the reference answers")
            .to_string();
        assert_eq!(
            node.get("__typename").and_then(Value::as_str),
            Some("InitiateTwoFactorAuthenticationProvisioning"),
            "the reference's happy frame names the provisioned type beside the uri"
        );

        let (_, query) = uri.split_once('?').expect("the uri carries a query");
        let param = |name: &str| -> Option<String> {
            query
                .split('&')
                .find_map(|pair| pair.strip_prefix(&format!("{name}=")))
                .map(str::to_owned)
        };
        assert!(
            uri.starts_with("otpauth://totp/Nudge%20-%20Sign%20In%20Test:"),
            "the label is the percent-encoded issuer and account as the reference formats it: {uri}"
        );
        assert!(
            uri.contains("%40example.com"),
            "the account name goes through the same encoder that produced the reference's \
             `%40refhq.test`: {uri}"
        );
        assert_eq!(
            (
                param("period").as_deref(),
                param("digits").as_deref(),
                param("algorithm").as_deref(),
            ),
            (Some("30"), Some("6"), Some("SHA1")),
            "the parameter set the reference's uri carries: {uri}"
        );
        assert_eq!(
            param("issuer").as_deref(),
            Some("Nudge%20-%20Sign%20In%20Test"),
            "the issuer repeats in the query as it does in the reference frame"
        );
        let secret = param("secret").expect("the uri carries the provisioned secret");
        let raw = crate::auth::two_factor::decode_totp_secret(&secret)
            .expect("the secret decodes as base32, which a stub placeholder cannot");
        assert_eq!(
            raw.len(),
            10,
            "the decoded width is what `auth/two_factor.rs:34` generates for a new enrollment"
        );

        let (stored, status) = stored_method(&state.core_pool, workspace_id)
            .await
            .expect("the carrier wrote the enrollment row");
        assert_eq!(
            status, "PENDING",
            "a fresh provisioning stays pending until an OTP verifies it"
        );
        assert!(
            stored.starts_with("enc:v2:"),
            "the secret is stored as a workspace-keyed envelope: {stored}"
        );
        assert!(
            !stored.contains(&secret),
            "the plaintext secret from the uri never reaches the row"
        );
        assert_eq!(rows(&state.core_pool, workspace_id).await, 1);

        let payload = dispatch_auth_root(&state, workspace_id, Some(&auth), document).await;
        let second = payload
            .data
            .as_ref()
            .and_then(|data| data["initiateOTPProvisioningForAuthenticatedUser"]["uri"].as_str())
            .expect("a repeat call answers a uri");
        let repeated = second
            .split_once('?')
            .map(|(_, query)| query)
            .and_then(|query| {
                query
                    .split('&')
                    .find_map(|pair| pair.strip_prefix("secret="))
                    .map(str::to_owned)
            });
        assert_eq!(
            param("secret").as_deref(),
            repeated.as_deref(),
            "the pending method is reused rather than rotated, so a second call keeps the secret \
             the caller was already shown"
        );
        assert_eq!(
            rows(&state.core_pool, workspace_id).await,
            1,
            "reuse writes no second enrollment row"
        );

        set_status(&state.core_pool, workspace_id, "VERIFIED").await;
        let payload = dispatch_auth_root(&state, workspace_id, Some(&auth), document).await;
        let error = payload
            .errors
            .first()
            .expect("a verified method is not silently re-provisioned");
        assert_eq!(
            error.message,
            "A two factor authentication method has already been set. Please delete it and try \
             again.",
            "the arm delegates the already-provisioned refusal to the service the REST route calls; \
             the reference frame for this leg is unmeasured because enrolling a real second factor \
             there would write"
        );

        set_status(&state.core_pool, workspace_id, "PENDING").await;
        let (stored_before, _) = stored_method(&state.core_pool, workspace_id)
            .await
            .expect("the enrollment row is still present");
        sqlx::query(
            "INSERT INTO core.\"appToken\" \
             (\"userId\", \"workspaceId\", type, value, \"expiresAt\", \"deletedAt\") \
             VALUES ($1, $2, 'TWO_FACTOR_AUTHENTICATION_RECOVERY_CODE', 'enc:v2:fixture', \
                     now() + interval '1 day', now())",
        )
        .bind(user_id)
        .bind(workspace_id)
        .execute(&state.core_pool)
        .await
        .expect("reserving the enrollment for a redeemed recovery code");

        let payload = dispatch_auth_root(&state, workspace_id, Some(&auth), document).await;
        let error = payload
            .errors
            .first()
            .expect("a recovery-reserved enrollment refuses a fresh authenticator");
        assert_eq!(
            error.message,
            "Enrollment after a recovery must use the authenticator issued with the recovery code",
            "the guard the REST route wraps the write in (`auth/two_factor.rs:1631`, `:1635`); the \
             metadata plane refusing it is what keeps /metadata from becoming the bypass"
        );
        let (stored_after, _) = stored_method(&state.core_pool, workspace_id)
            .await
            .expect("the enrollment row survived the refusal");
        assert_eq!(
            stored_after, stored_before,
            "the refused call left the recovery-issued secret intact"
        );
        assert_eq!(rows(&state.core_pool, workspace_id).await, 1);

        sqlx::query(
            "DELETE FROM core.\"twoFactorAuthenticationMethod\" WHERE \"workspaceId\" = $1",
        )
        .bind(workspace_id)
        .execute(&state.core_pool)
        .await
        .expect("removing the seeded enrollment");
        cleanup_sign_in_fixture(&state.core_pool, &email, workspace_id).await;
    }

    /// The `loginToken` carrier for `initiateOTPProvisioning` wrapped its write in neither of the
    /// refusals the REST `provision` route does, so `/metadata` was the bypass for both: the
    /// impersonation refusal (`auth/two_factor.rs:1602`) and the recovery reservation on both sides of
    /// the write (`auth/two_factor.rs:1631`, `:1635`).
    ///
    /// Neither leg is reference-measurable: an impersonation login token and a recovery-reserved
    /// enrollment both have to be *written* on `twenty_ref`, which is read-only. So this pin is
    /// two-plane (the REST route's frame ⇄ the metadata carrier's frame) and is labelled
    /// source-derived, the same way the five bearer-guarded ceilings are.
    fn measured_extension_keys(error: &super::GraphQlError) -> Vec<String> {
        let frame = error.to_json();
        let mut keys: Vec<String> = frame["extensions"]
            .as_object()
            .expect("the envelope always serializes an extensions object")
            .keys()
            .cloned()
            .collect();
        keys.sort();
        keys
    }

    #[test]
    fn the_auth_envelope_carries_the_extension_key_set_the_reference_stamps_per_class() {
        let expired = super::auth_graphql_error(&crate::auth::error::AuthError::unauthenticated(
            "Token has expired.",
        ));
        let frame = expired.to_json();
        assert_eq!(
            measured_extension_keys(&expired),
            vec!["code", "subCode", "userFriendlyMessage"],
            "the expired-token class keeps all three slots on both planes \
             (rust/parity/meta-converge-2/co1-envelope-2026-12-06/ref-keysets-2026-12-06.md): {frame}"
        );
        assert_eq!(
            (
                frame["extensions"]["code"].as_str(),
                frame["extensions"]["subCode"].as_str(),
            ),
            (Some("UNAUTHENTICATED"), Some("UNAUTHENTICATED")),
            "this is the class where the reference does stamp a subCode equal to its code: {frame}"
        );
        assert_eq!(
            frame["extensions"]["userFriendlyMessage"],
            json!("You must be authenticated to perform this action."),
            "DIVERGENCE, pinned to the measured state rather than the reference's: the reference \
             answers the same class with an OBJECT carrying id `z+7x/s` and this exact message text \
             (same capture, the expired-token legs), because `auth_graphql_error` renders the \
             friendly message through the string catalogue after `metadata/api.rs:100-106` built an \
             object - the slot is present on both planes with a different type: {frame}"
        );

        let unknown_token = super::auth_graphql_error(&crate::auth::error::AuthError::new(
            400,
            "INVALID_INPUT",
            "Unknown token error.",
        ));
        let frame = unknown_token.to_json();
        assert_eq!(
            (
                frame["extensions"]["code"].as_str(),
                frame["extensions"]["subCode"].as_str(),
            ),
            (Some("BAD_USER_INPUT"), Some("INVALID_INPUT")),
            "the reference's subCode carries the auth layer's own name, which differs from the \
             GraphQL code here, so a blanket stamp of the graphql code would be wrong: {frame}"
        );
        assert_eq!(
            measured_extension_keys(&unknown_token),
            vec!["code", "subCode", "userFriendlyMessage"],
            "the same three slots as the UNAUTHENTICATED class, which is the shape both auth classes \
             have on the reference too: {frame}"
        );
        assert!(
            frame["extensions"]["userFriendlyMessage"].is_string(),
            "DIVERGENCE, pinned to the measured state rather than the reference's: the reference \
             answers this class with an OBJECT carrying id `t7SpQO` and message `Invalid input \
             provided.` (same capture, PROBE drop_last_char), while `handlers.rs:2198-2200` fills \
             the slot from `auth_friendly_message(error.code)` as a string: {frame}"
        );

        let refusal = super::auth_graphql_error(&crate::auth::error::AuthError::new(
            403,
            "INVALID_INVITATION",
            "Invalid appToken",
        ));
        let frame = refusal.to_json();
        assert_eq!(
            measured_extension_keys(&refusal),
            vec!["code", "userFriendlyMessage"],
            "the unmapped fallthrough keeps the code and the descriptor but no subCode slot, which \
             is what the reference's `Invalid appToken` and uuid-syntax frames both show: {frame}"
        );
        assert!(
            frame["extensions"]["userFriendlyMessage"].is_string(),
            "this class carries the friendly message as a plain string where the auth classes carry \
             an object: {frame}"
        );

        let guard = super::auth_graphql_error(&crate::auth::error::AuthError::new(
            403,
            "FORBIDDEN_EXCEPTION",
            "You do not have permission to perform this action.",
        ));
        assert_eq!(
            measured_extension_keys(&guard),
            vec!["code", "subCode", "userFriendlyMessage"],
            "a mapped guard keeps its subCode and gains the catalogue string, so within \
             `from_auth_error` the only arm that loses the subCode slot is the unmapped fallthrough \
             legged above: {:?}",
            guard.to_json()
        );
    }

    #[tokio::test]
    async fn the_seven_auth_carriers_reach_the_rest_services_instead_of_the_stub_defaults() {
        let Ok(database_url) = std::env::var("NUDGE_TEST_DATABASE_URL") else {
            return;
        };
        crate::workspace_migrations::ddl::test_support::migrate_core(&database_url)
            .await
            .expect("running isolated core migrations");

        let mut settings = auth_config();
        settings.pg_database_url = database_url;
        let state = crate::state::AppState::connect(&settings)
            .await
            .expect("connecting the carrier-arming test state");

        let (_email, _password, workspace_id, _subdomain, user_id) =
            seed_sign_in_workspace(&state.core_pool).await;

        let auth = crate::auth::middleware::AuthContext {
            token_type: crate::auth::jwt_service::TokenType::Access,
            user_id: Some(user_id),
            workspace_id: Some(workspace_id),
            user_workspace_id: Some(workspace_id),
            workspace_member_id: None,
            api_key_id: None,
            api_key_name: None,
            agent_id: None,
            auth_provider: None,
            application: None,
            is_impersonating: false,
        };

        let bogus_user = "00000000-0000-4000-8000-000000000000";

        sqlx::query("UPDATE core.\"user\" SET \"canImpersonate\" = true WHERE id = $1")
            .bind(user_id)
            .execute(&state.core_pool)
            .await
            .expect("arming the impersonator privilege");

        async fn frame(
            state: &crate::state::AppState,
            workspace_id: Uuid,
            auth: Option<&crate::auth::middleware::AuthContext>,
            query: &str,
        ) -> (Option<Value>, Option<Value>) {
            let payload = dispatch_auth_root(state, workspace_id, auth, query).await;
            let error = payload.errors.first().map(|entry| entry.to_json());

            (error, payload.data)
        }

        let (error, data) = frame(
            &state,
            workspace_id,
            Some(&auth),
            "mutation { stopImpersonation { canRestoreImpersonatorSession } }",
        )
        .await;
        assert_eq!(
            error.expect("stopImpersonation refuses a caller that is not impersonating"),
            json!({
                "message": "Not currently impersonating",
                "extensions": {
                    "code": "FORBIDDEN",
                    "subCode": "FORBIDDEN_EXCEPTION",
                    "userFriendlyMessage": "You do not have permission to perform this action."
                }
            }),
            "the stopImpersonation carrier must answer the reference's measured refusal frame"
        );
        assert_eq!(
            data,
            Some(Value::Null),
            "a non-null carrier root carries `data: null` on a resolver refusal"
        );

        let (error, data) = frame(
            &state,
            workspace_id,
            Some(&auth),
            &format!(
                "mutation {{ impersonate(userId: \"{bogus_user}\", workspaceId: \
                 \"{workspace_id}\") {{ __typename }} }}"
            ),
        )
        .await;
        let error = error.expect("impersonate refuses a target that is not in the workspace");
        assert_eq!(
            error,
            json!({
                "message": "User not found in workspace or impersonation not enabled",
                "extensions": {
                    "code": "UNAUTHENTICATED",
                    "subCode": "USER_WORKSPACE_NOT_FOUND",
                    "userFriendlyMessage": "User workspace not found."
                }
            }),
            "the impersonate carrier must answer the reference's measured refusal frame"
        );
        assert_eq!(
            data,
            Some(Value::Null),
            "impersonate refuses with `data: null`"
        );

        let (error, data) = frame(
            &state,
            workspace_id,
            Some(&auth),
            "query { findWorkspaceInvitations { id email roleId expiresAt } }",
        )
        .await;
        assert!(
            error.is_none(),
            "a member invitation list is a readable answer, not a refusal: {error:?}"
        );
        assert_eq!(
            data,
            Some(json!({ "findWorkspaceInvitations": [] })),
            "the seeded workspace has no invitations, and the carrier answers the list shape"
        );

        crate::auth::two_factor::initiate_provisioning(&state, user_id, &_email, workspace_id)
            .await
            .expect("provisioning the pending TOTP method the OTP comparison needs");

        let (error, data) = frame(
            &state,
            workspace_id,
            Some(&auth),
            "mutation { verifyTwoFactorAuthenticationMethodForAuthenticatedUser(otp: \"000000\") \
             { success backupCodes } }",
        )
        .await;
        let error = error.expect("an unverifiable OTP reaches the strategy service");
        assert_eq!(
            error["extensions"],
            json!({
                "code": "BAD_USER_INPUT",
                "subCode": "INVALID_OTP",
                "userFriendlyMessage": "Invalid verification code. Please try again."
            }),
            "the refusal is the service's own input refusal named by the reference's subCode: {error}"
        );
        assert_eq!(
            data,
            Some(Value::Null),
            "a refused non-null carrier root is `data: null`"
        );

        let (error, data) = frame(
            &state,
            workspace_id,
            Some(&auth),
            "mutation { generateTwoFactorAuthenticationBackupCodes(otp: \"000000\") { backupCodes } }",
        )
        .await;
        let error = error.expect("backup codes reach the step-up guard");
        assert_eq!(
            error["extensions"],
            json!({
                "code": "BAD_USER_INPUT",
                "subCode": "STEP_UP_AUTHENTICATION_REQUIRED",
                "userFriendlyMessage": "Set up two-factor authentication before generating backup codes."
            }),
            "the step-up guard answers with the reference's per-frame text: {error}"
        );
        assert_eq!(data, Some(Value::Null));

        let application_id: Uuid = sqlx::query_scalar(
            "SELECT \"workspaceCustomApplicationId\" FROM core.\"workspace\" WHERE id = $1",
        )
        .bind(workspace_id)
        .fetch_one(&state.core_pool)
        .await
        .expect("the sign-in fixture application");
        let caller_user_workspace_id =
            crate::auth::tokens::user_workspace_id(&state, &user_id, &workspace_id)
                .await
                .expect("the seeded membership");
        let admin_role_id: Uuid = sqlx::query_scalar(
            "INSERT INTO core.\"role\" (label, \"workspaceId\", \"universalIdentifier\", \
             \"applicationId\", \"canUpdateAllSettings\") VALUES ('ADMIN', $1, $2, $3, true) \
             ON CONFLICT (label, \"workspaceId\") DO UPDATE SET \"canUpdateAllSettings\" = true \
             RETURNING id",
        )
        .bind(workspace_id)
        .bind(Uuid::new_v4())
        .bind(application_id)
        .fetch_one(&state.core_pool)
        .await
        .expect("granting the settings role");
        sqlx::query(
            "INSERT INTO core.\"roleTarget\" (\"workspaceId\", \"roleId\", \"userWorkspaceId\", \
             \"universalIdentifier\", \"applicationId\") VALUES ($1, $2, $3, $4, $5) \
             ON CONFLICT (\"workspaceId\", \"userWorkspaceId\") WHERE \"isSystemSideEffect\" = false \
             DO UPDATE SET \"roleId\" = EXCLUDED.\"roleId\"",
        )
        .bind(workspace_id)
        .bind(admin_role_id)
        .bind(caller_user_workspace_id)
        .bind(Uuid::new_v4())
        .bind(application_id)
        .execute(&state.core_pool)
        .await
        .expect("targeting the settings role at the caller");

        let (error, data) = frame(
            &state,
            workspace_id,
            Some(&auth),
            &format!(
                "mutation {{ generateTwoFactorAuthenticationRecoveryCode(userId: \
                 \"{bogus_user}\", otp: \"000000\") {{ recoveryCode expiresAt }} }}"
            ),
        )
        .await;
        let error = error.expect("a recovery code reaches the target guard");
        assert_eq!(
            error["extensions"],
            json!({
                "code": "BAD_USER_INPUT",
                "subCode": "STEP_UP_AUTHENTICATION_REQUIRED",
                "userFriendlyMessage": "Set up two-factor authentication on your own account before \
                                        generating a recovery code."
            }),
            "the recovery guard answers with the reference's per-frame text: {error}"
        );
        assert_eq!(data, Some(Value::Null));

        let (error, data) = frame(
            &state,
            workspace_id,
            Some(&auth),
            "mutation { activateWorkspace(data: { displayName: \"Carrier Test\" }) { id } }",
        )
        .await;
        assert!(
            error.is_none(),
            "activating the principal's workspace is not a refusal: {error:?}"
        );
        assert_eq!(
            data.expect("activateWorkspace answers data")["activateWorkspace"]["id"],
            workspace_id.to_string(),
            "the carrier activates the principal's workspace, the way REST /auth/workspace/activate does"
        );

        let (error, data) = frame(
            &state,
            workspace_id,
            None,
            "mutation { stopImpersonation { canRestoreImpersonatorSession } }",
        )
        .await;
        let error = error.expect("a bearer carrier refuses an unauthenticated document");
        assert_eq!(
            error,
            json!({
                "message": "Missing authentication token",
                "extensions": {
                    "code": "UNAUTHENTICATED",
                    "subCode": "UNAUTHENTICATED",
                    "userFriendlyMessage": "You must be authenticated to perform this action."
                }
            }),
            "the unauthenticated frame is the reference's measured one"
        );
        assert!(data.is_some(), "an auth refusal names the null `data` node");
        assert_eq!(data, Some(Value::Null));

        let payload = served_validation_payload(
            "mutation { impersonate(input: { userId: \"x\" }) { __typename } }",
        );
        let error = payload["errors"]
            .as_array()
            .and_then(|errors| errors.first().cloned())
            .expect("a flat-argument carrier refuses an object argument");
        assert_eq!(
            error["message"], "Unknown argument \"input\" on field \"Mutation.impersonate\".",
            "the argument shape is validated before the guard, as the reference measured: {error}"
        );
        assert_eq!(error["extensions"]["code"], "GRAPHQL_VALIDATION_FAILED");
        assert!(
            payload.get("data").is_none(),
            "a validation failure carries no `data` key"
        );
    }

    #[tokio::test]
    async fn the_initiate_otp_provisioning_carrier_refuses_an_impersonation_token_and_a_recovery_hold(
    ) {
        let Ok(database_url) = std::env::var("NUDGE_TEST_DATABASE_URL") else {
            return;
        };
        crate::workspace_migrations::ddl::test_support::migrate_core(&database_url)
            .await
            .expect("running isolated core migrations");

        let mut settings = auth_config();
        settings.pg_database_url = database_url;
        let state = crate::state::AppState::connect(&settings)
            .await
            .expect("connecting the provisioning-carrier test state");

        let (email, _password, workspace_id, _subdomain, user_id) =
            seed_sign_in_workspace(&state.core_pool).await;

        async fn method_rows(pool: &sqlx::PgPool, workspace_id: Uuid) -> i64 {
            sqlx::query_scalar::<_, i64>(
                "SELECT count(*) FROM core.\"twoFactorAuthenticationMethod\" WHERE \"workspaceId\" = $1",
            )
            .bind(workspace_id)
            .fetch_one(pool)
            .await
            .expect("counting this workspace's enrollment rows")
        }

        async fn provision(state: &crate::state::AppState, login_token: &str) -> ResponsePayload {
            let document = format!(
                r#"mutation prov {{ initiateOTPProvisioning(loginToken: "{login_token}", origin: "http://127.0.0.1:3040") {{ uri }} }}"#
            );
            let selected = selected_root(&document);
            dispatch_public(state, &selected.field, &json!({})).await
        }

        let password_token = crate::auth::tokens::issue_login_token(
            &state,
            &email,
            workspace_id,
            crate::auth::tokens::AuthProvider::Password,
        )
        .await
        .expect("minting the fixture password login token");

        let payload = provision(&state, &password_token).await;
        assert!(
            payload.errors.is_empty(),
            "the control leg must still provision: a guard that refuses every caller is not the \
             REST route's guard: {:?}",
            payload.errors
        );
        let data = payload.data.expect("the control leg returns data");
        let uri = data["initiateOTPProvisioning"]["uri"]
            .as_str()
            .expect("the control leg answers a uri");
        assert!(
            uri.starts_with("otpauth://totp/"),
            "the control leg's enrollment carries the `otpauth://` shape the reference answers: {uri}"
        );
        assert_eq!(
            method_rows(&state.core_pool, workspace_id).await,
            1,
            "the control leg wrote exactly one enrollment row"
        );

        let impersonation_token = crate::auth::tokens::issue_login_token(
            &state,
            &email,
            workspace_id,
            crate::auth::tokens::AuthProvider::Impersonation,
        )
        .await
        .expect("minting the fixture impersonation login token");

        let payload = provision(&state, &impersonation_token).await;
        assert!(
            payload.data.is_none(),
            "an impersonation login token may not provision an authenticator: {:?}",
            payload.data
        );
        let error = payload
            .errors
            .first()
            .expect("the carrier refuses an impersonation login token, not silently succeeds");
        assert_eq!(
            (error.code, error.message.as_str()),
            (
                "FORBIDDEN",
                "This operation cannot be performed with an impersonation login token"
            ),
            "the REST route answers exactly this pair for the same token kind \
             (`auth/two_factor.rs:1602`, `auth/error.rs:75` -> `metadata/api.rs:108`): {:?}",
            error
        );
        assert_eq!(
            (
                &error.extensions["subCode"],
                &error.extensions["userFriendlyMessage"]
            ),
            (
                &json!("FORBIDDEN_EXCEPTION"),
                &json!("You do not have permission to perform this action.")
            ),
            "the refusal stays identifiable as the impersonation case (`handlers.rs:2111`): {:?}",
            error.extensions
        );
        assert_eq!(
            method_rows(&state.core_pool, workspace_id).await,
            1,
            "the refused impersonation call left the control leg's single enrollment in place"
        );

        sqlx::query(
            "DELETE FROM core.\"twoFactorAuthenticationMethod\" WHERE \"workspaceId\" = $1",
        )
        .bind(workspace_id)
        .execute(&state.core_pool)
        .await
        .expect("clearing the enrollment before the recovery-hold leg");

        let open_holds: Option<(i64,)> = sqlx::query_as(
            "SELECT count(*) FROM core.\"appToken\" WHERE \"userId\" = $1 AND \"workspaceId\" = $2 \
             AND type = 'TWO_FACTOR_AUTHENTICATION_RECOVERY_CODE' \
             AND \"deletedAt\" IS NOT NULL AND \"revokedAt\" IS NULL",
        )
        .bind(user_id)
        .bind(workspace_id)
        .fetch_optional(&state.core_pool)
        .await
        .expect("counting the fixture recovery holds");
        assert_eq!(
            open_holds.map(|(count,)| count).unwrap_or_default(),
            0,
            "the recovery leg starts from a clean slate so the row it may not create is decisive"
        );

        sqlx::query(
            "INSERT INTO core.\"appToken\" \
             (\"userId\", \"workspaceId\", type, value, \"expiresAt\", \"deletedAt\") \
             VALUES ($1, $2, 'TWO_FACTOR_AUTHENTICATION_RECOVERY_CODE', 'enc:v2:fixture', \
                     now() + interval '1 day', now())",
        )
        .bind(user_id)
        .bind(workspace_id)
        .execute(&state.core_pool)
        .await
        .expect("reserving the enrollment for a redeemed recovery code");

        let payload = provision(&state, &password_token).await;
        let error = payload
            .errors
            .first()
            .expect("a recovery-held enrollment refuses a fresh authenticator");
        assert_eq!(
            (error.code, error.message.as_str()),
            (
                "INTERNAL_SERVER_ERROR",
                "Enrollment after a recovery must use the authenticator issued with the recovery code"
            ),
            "the reservation refusal is the REST route's (`auth/two_factor.rs:1631`), and \
             `AuthError::new(403, \"RECOVERY_ENROLLMENT_RESTRICTED\", ..)` reaches the plane through \
             the fallthrough arm at `metadata/api.rs:119`: {:?}",
            error
        );
        assert!(
            error.extensions.get("subCode").is_none(),
            "the reference never answers this refusal \
             (`rust/parity/metadata-stub-arms-2026-12-05/legs-reference-arg-errors-root4.txt` item 3 \
             makes it a ceiling: reaching it requires redeeming a recovery code there), so the arm \
             may not invent a subCode it has no capture for - the refusal is carried by `code` and \
             the message above: {:?}",
            error.to_json()["extensions"]
        );
        assert_eq!(
            method_rows(&state.core_pool, workspace_id).await,
            0,
            "the guard runs before the write, so a refused call may not create the enrollment it is \
             refusing — this census is what separates the pre-write check from the identical \
             post-write one"
        );

        sqlx::query(
            "DELETE FROM core.\"appToken\" WHERE \"userId\" = $1 AND \"workspaceId\" = $2 \
             AND type = 'TWO_FACTOR_AUTHENTICATION_RECOVERY_CODE'",
        )
        .bind(user_id)
        .bind(workspace_id)
        .execute(&state.core_pool)
        .await
        .expect("removing the fixture recovery hold");
        cleanup_sign_in_fixture(&state.core_pool, &email, workspace_id).await;
    }

    #[tokio::test]
    async fn the_metadata_query_root_backup_code_status_counts_only_live_codes() {
        let Ok(database_url) = std::env::var("NUDGE_TEST_DATABASE_URL") else {
            return;
        };

        async fn verified_method(
            state: &crate::state::AppState,
            user_id: Uuid,
            workspace_id: Uuid,
            status: &str,
        ) -> Uuid {
            let user_workspace_id =
                crate::auth::tokens::user_workspace_id(state, &user_id, &workspace_id)
                    .await
                    .expect("the seeded membership");

            sqlx::query_as::<_, (Uuid,)>(
                "INSERT INTO core.\"twoFactorAuthenticationMethod\" \
                 (\"userWorkspaceId\", secret, status, strategy, \"workspaceId\") \
                 VALUES ($1, 'enc:v2:fixture', \
                         $2::core.\"twoFactorAuthenticationMethod_status_enum\", 'TOTP', $3) \
                 RETURNING id",
            )
            .bind(user_workspace_id)
            .bind(status)
            .bind(workspace_id)
            .fetch_one(&state.core_pool)
            .await
            .expect("seeding an authentication method")
            .0
        }

        async fn backup_code(
            state: &crate::state::AppState,
            user_id: Uuid,
            workspace_id: Uuid,
            method_id: Uuid,
        ) -> Uuid {
            sqlx::query_as::<_, (Uuid,)>(
                "INSERT INTO core.\"appToken\" \
                 (\"userId\", \"workspaceId\", type, value, \"expiresAt\", context) \
                 VALUES ($1, $2, 'TWO_FACTOR_AUTHENTICATION_BACKUP_CODE', 'enc:v2:fixture', \
                         now() + interval '1 day', $3) \
                 RETURNING id",
            )
            .bind(user_id)
            .bind(workspace_id)
            .bind(json!({ "twoFactorAuthenticationMethodId": method_id.to_string() }))
            .fetch_one(&state.core_pool)
            .await
            .expect("seeding a backup code")
            .0
        }

        async fn settle(state: &crate::state::AppState, code_id: Uuid, column: &str) {
            sqlx::query(sqlx::AssertSqlSafe(format!(
                "UPDATE core.\"appToken\" SET \"{column}\" = now() WHERE id = $1",
                column = column
            )))
            .bind(code_id)
            .execute(&state.core_pool)
            .await
            .expect("settling a backup code");
        }

        async fn count(
            state: &crate::state::AppState,
            auth: &crate::auth::middleware::AuthContext,
        ) -> Option<i64> {
            let document = "query { twoFactorAuthenticationBackupCodeStatus { \
                            remainingBackupCodeCount __typename } }";
            let payload = dispatch_auth_root(
                state,
                auth.workspace_id.expect("a workspace-scoped token"),
                Some(auth),
                document,
            )
            .await;

            payload
                .data
                .as_ref()?
                .get("twoFactorAuthenticationBackupCodeStatus")?
                .get("remainingBackupCodeCount")?
                .as_i64()
        }

        assert!(
            !crate::metadata::api::operation_kind::serves_root(
                "twoFactorAuthenticationBackupCodeStatus",
                crate::metadata::api::graphql::OperationKind::Mutation
            ),
            "the reference refuses the mutation plane for this root \
             (rust/parity/metadata-stub-arms-2026-12-05/legs-reference-arg-errors-root6.txt, LEG \
             mutation-plane); metadata/api.rs:580 is the gate that refuses it, and the arm's \
             `if ctx.is_query` guard keeps the answer on the query side"
        );

        crate::workspace_migrations::ddl::test_support::migrate_core(&database_url)
            .await
            .expect("running isolated core migrations");

        let mut settings = auth_config();
        settings.pg_database_url = database_url;
        let state = crate::state::AppState::connect(&settings)
            .await
            .expect("connecting the backup code test state");

        let (email, _, workspace_id, _, user_id) = seed_sign_in_workspace(&state.core_pool).await;
        let document = "query { twoFactorAuthenticationBackupCodeStatus { \
                        remainingBackupCodeCount __typename } }";

        let payload = dispatch_auth_root(&state, workspace_id, None, document).await;
        let error = payload
            .errors
            .first()
            .expect("an anonymous status call is refused, not stubbed");
        assert_eq!(
            (error.code, error.message.as_str()),
            ("UNAUTHENTICATED", "Missing authentication token"),
            "rust/parity/metadata-stub-arms-2026-12-05/legs-reference-arg-errors-root6.txt, LEG \
             query-valid auth=anonymous, which answers the same pair as the mutation carriers"
        );
        assert_eq!(
            payload.to_json()["data"],
            Value::Null,
            "the reference's refusal frame carries a null data slot rather than a stub node"
        );

        let auth = crate::auth::middleware::AuthContext {
            token_type: crate::auth::jwt_service::TokenType::Access,
            user_id: Some(user_id),
            workspace_id: Some(workspace_id),
            user_workspace_id: None,
            workspace_member_id: None,
            api_key_id: None,
            api_key_name: None,
            agent_id: None,
            auth_provider: None,
            application: None,
            is_impersonating: false,
        };

        let payload = dispatch_auth_root(&state, workspace_id, Some(&auth), document).await;
        let node = payload
            .data
            .as_ref()
            .and_then(|data| data["twoFactorAuthenticationBackupCodeStatus"].as_object())
            .cloned()
            .expect("the armed query root answers the status node");
        assert_eq!(
            node.get("__typename").and_then(Value::as_str),
            Some("TwoFactorAuthenticationBackupCodeStatus"),
            "the reference names the status type beside the count (legs-reference-answers.txt, \
             ROOT twoFactorAuthenticationBackupCodeStatus)"
        );
        assert_eq!(
            count(&state, &auth).await,
            Some(0),
            "a member with no VERIFIED method has no backup codes, the frame the reference \
             answers for the parity workspace"
        );

        let method_id = verified_method(&state, user_id, workspace_id, "VERIFIED").await;
        let mut codes = Vec::new();
        for _ in 0..3 {
            codes.push(backup_code(&state, user_id, workspace_id, method_id).await);
        }
        assert_eq!(
            count(&state, &auth).await,
            Some(3),
            "three live codes issued against the verified method count three, which no stub \
             placeholder can produce"
        );

        settle(&state, codes[0], "revokedAt").await;
        assert_eq!(
            count(&state, &auth).await,
            Some(2),
            "a redeemed code stops counting"
        );

        settle(&state, codes[1], "deletedAt").await;
        assert_eq!(
            count(&state, &auth).await,
            Some(1),
            "a deleted code stops counting too"
        );

        backup_code(&state, user_id, workspace_id, Uuid::new_v4()).await;
        assert_eq!(
            count(&state, &auth).await,
            Some(1),
            "a code issued against a method that is not the verified one is out of scope, so the \
             predicate is a join rather than a sum over the user's tokens"
        );

        sqlx::query(
            "UPDATE core.\"twoFactorAuthenticationMethod\" SET status = \
             'PENDING'::core.\"twoFactorAuthenticationMethod_status_enum\" WHERE id = $1",
        )
        .bind(method_id)
        .execute(&state.core_pool)
        .await
        .expect("demoting the verified method");
        assert_eq!(
            count(&state, &auth).await,
            Some(0),
            "with no VERIFIED method the count is zero even though an undeleted code remains, \
             which is the branch the reference's parity frame exercises"
        );

        sqlx::query("DELETE FROM core.\"appToken\" WHERE \"workspaceId\" = $1")
            .bind(workspace_id)
            .execute(&state.core_pool)
            .await
            .expect("removing the seeded backup codes");
        sqlx::query(
            "DELETE FROM core.\"twoFactorAuthenticationMethod\" WHERE \"workspaceId\" = $1",
        )
        .bind(workspace_id)
        .execute(&state.core_pool)
        .await
        .expect("removing the seeded methods");
        cleanup_sign_in_fixture(&state.core_pool, &email, workspace_id).await;
    }

    #[tokio::test]
    async fn the_metadata_mutation_root_delete_workspace_invitation_answers_the_service_outcome() {
        let Ok(database_url) = std::env::var("NUDGE_TEST_DATABASE_URL") else {
            return;
        };

        async fn seed_token(
            state: &crate::state::AppState,
            user_id: Uuid,
            workspace_id: Uuid,
            token_type: &str,
        ) -> Uuid {
            sqlx::query_as::<_, (Uuid,)>(
                "INSERT INTO core.\"appToken\" \
                 (\"userId\", \"workspaceId\", type, value, \"expiresAt\") \
                 VALUES ($1, $2, $3, 'fixture-value', now() + interval '1 day') \
                 RETURNING id",
            )
            .bind(user_id)
            .bind(workspace_id)
            .bind(token_type)
            .fetch_one(&state.core_pool)
            .await
            .expect("seeding an app token")
            .0
        }

        async fn survives(state: &crate::state::AppState, id: Uuid) -> bool {
            let (present,): (bool,) =
                sqlx::query_as("SELECT EXISTS (SELECT 1 FROM core.\"appToken\" WHERE id = $1)")
                    .bind(id)
                    .fetch_one(&state.core_pool)
                    .await
                    .expect("checking the seeded token");

            present
        }

        // `appToken.workspaceId` is a real foreign key (`20260101000100_core_baseline.sql:4860`), and
        // `workspace.workspaceCustomApplicationId` is NOT NULL, so an out-of-scope invitation needs an
        // actual workspace beside its custom application rather than a random uuid.
        async fn foreign_workspace(state: &crate::state::AppState) -> Uuid {
            let workspace_id = Uuid::new_v4();
            let application_id = Uuid::new_v4();
            let mut transaction = state
                .core_pool
                .begin()
                .await
                .expect("beginning the foreign workspace fixture");

            sqlx::query("SET CONSTRAINTS ALL DEFERRED")
                .execute(&mut *transaction)
                .await
                .expect("deferring the foreign workspace fixture keys");

            // PENDING_CREATION rather than ACTIVE: the check constraint
            // `onboarded_workspace_requires_default_role` makes an onboarded workspace carry a
            // `defaultRoleId`, which this fixture has no reason to create.
            sqlx::query(
                "INSERT INTO core.workspace \
                 (id, \"displayName\", \"inviteHash\", \"activationStatus\", subdomain, \
                  \"workspaceCustomApplicationId\", \"isPasswordAuthEnabled\", \"databaseSchema\") \
                 VALUES ($1, $2, $3, 'PENDING_CREATION', $4, $5, true, $6)",
            )
            .bind(workspace_id)
            .bind("Foreign Invitations")
            .bind(Uuid::new_v4())
            .bind(format!("foreign-{}", Uuid::new_v4().simple()))
            .bind(application_id)
            .bind(nudge_core::ids::workspace_schema_name(&workspace_id))
            .execute(&mut *transaction)
            .await
            .expect("inserting the foreign workspace");

            sqlx::query(
                "INSERT INTO core.application \
                 (id, \"universalIdentifier\", name, \"sourceType\", state, \"sourcePath\", \
                  \"workspaceId\") \
                 VALUES ($1, $2, $3, 'LOCAL', 'INSTALLED', '', $4)",
            )
            .bind(application_id)
            .bind(Uuid::new_v4())
            .bind("Foreign Invitations")
            .bind(workspace_id)
            .execute(&mut *transaction)
            .await
            .expect("inserting the foreign workspace's custom application");

            transaction
                .commit()
                .await
                .expect("committing the foreign workspace fixture");

            workspace_id
        }

        fn outcome(payload: &ResponsePayload) -> Option<&str> {
            payload
                .data
                .as_ref()
                .and_then(|data| data["deleteWorkspaceInvitation"].as_str())
        }

        assert!(
            !crate::metadata::api::operation_kind::serves_root(
                "deleteWorkspaceInvitation",
                crate::metadata::api::graphql::OperationKind::Query
            ),
            "the reference puts this root on Mutation (rust/parity/metadata-stub-arms-2026-12-05/\
             legs-reference-arg-errors-root7.txt, LEG unknown-arg quotes \
             \"Mutation.deleteWorkspaceInvitation\"), so the arm is guarded on `!ctx.is_query`"
        );

        crate::workspace_migrations::ddl::test_support::migrate_core(&database_url)
            .await
            .expect("running isolated core migrations");

        let mut settings = auth_config();
        settings.pg_database_url = database_url;
        let state = crate::state::AppState::connect(&settings)
            .await
            .expect("connecting the invitation deletion test state");

        let (email, _, workspace_id, _, user_id) = seed_sign_in_workspace(&state.core_pool).await;
        let live_id = Uuid::new_v4();
        let document =
            format!("mutation {{ deleteWorkspaceInvitation(appTokenId: \"{live_id}\") }}");

        let payload = dispatch_auth_root(&state, workspace_id, None, &document).await;
        let error = payload
            .errors
            .first()
            .expect("an anonymous delete is refused, not stubbed");
        assert_eq!(
            (error.code, error.message.as_str()),
            ("UNAUTHENTICATED", "Missing authentication token"),
            "rust/parity/metadata-stub-arms-2026-12-05/legs-reference-arg-errors-root7.txt, LEG \
             anonymous-random-id, which carries a valid-shaped id so the refusal is the credential \
             guard rather than an argument error"
        );
        assert_eq!(
            payload.to_json()["data"],
            Value::Null,
            "the reference's refusal frame nulls data rather than answering the scalar"
        );

        let missing = dispatch_auth_root(
            &state,
            workspace_id,
            None,
            "mutation { deleteWorkspaceInvitation }",
        )
        .await;
        let error = missing
            .errors
            .first()
            .expect("the required String! argument is refused");
        assert_eq!(
            (error.code, error.message.as_str()),
            (
                "GRAPHQL_VALIDATION_FAILED",
                "Field \"deleteWorkspaceInvitation\" argument \"appTokenId\" of type \"String!\" is required, but it was not provided."
            ),
            "the reference answers this sentence for both credential states, so the argument check \
             sits ahead of the auth guard (legs-reference-arg-errors-root7.txt, LEG no-arg)"
        );

        let auth = crate::auth::middleware::AuthContext {
            token_type: crate::auth::jwt_service::TokenType::Access,
            user_id: Some(user_id),
            workspace_id: Some(workspace_id),
            user_workspace_id: None,
            workspace_member_id: None,
            api_key_id: None,
            api_key_name: None,
            agent_id: None,
            auth_provider: None,
            application: None,
            is_impersonating: false,
        };

        let malformed = dispatch_auth_root(
            &state,
            workspace_id,
            Some(&auth),
            "mutation { deleteWorkspaceInvitation(appTokenId: \"not-a-uuid\") }",
        )
        .await;
        let error = malformed
            .errors
            .first()
            .expect("a word where a uuid belongs is refused");
        assert_eq!(
            (error.code, error.message.as_str()),
            (
                "INTERNAL_SERVER_ERROR",
                "invalid input syntax for type uuid: \"not-a-uuid\""
            ),
            "the reference lets the id reach its uuid cast and returns the database sentence \
             (legs-reference-arg-errors-root7.txt, LEG id-not-a-uuid) rather than an input validation \
             category"
        );
        assert_eq!(
            error.extensions["userFriendlyMessage"],
            json!("An error occurred."),
            "the cast refusal carries no descriptor of its own"
        );

        let payload = dispatch_auth_root(&state, workspace_id, Some(&auth), &document).await;
        assert_eq!(
            outcome(&payload),
            Some("error"),
            "an id that owns no row is a failed delete at HTTP 200, not an authorization error \
             (legs-reference-arg-errors-root7.txt, LEG random-id); the un-armed carrier answers the \
             empty string instead, which is `stub_root_value` filling `String!`"
        );

        let mine = seed_token(&state, user_id, workspace_id, "INVITATION_TOKEN").await;
        let document = format!("mutation {{ deleteWorkspaceInvitation(appTokenId: \"{mine}\") }}");
        let payload = dispatch_auth_root(&state, workspace_id, Some(&auth), &document).await;
        assert_eq!(
            outcome(&payload),
            Some("success"),
            "a token in the caller's own workspace is deleted, which is the write the REST route \
             performs through the same helper"
        );
        assert!(
            !survives(&state, mine).await,
            "the success answer is backed by the row actually being gone"
        );

        let other_workspace = foreign_workspace(&state).await;
        let foreign = seed_token(&state, user_id, other_workspace, "INVITATION_TOKEN").await;
        let document =
            format!("mutation {{ deleteWorkspaceInvitation(appTokenId: \"{foreign}\") }}");
        let payload = dispatch_auth_root(&state, workspace_id, Some(&auth), &document).await;
        assert_eq!(
            outcome(&payload),
            Some("error"),
            "another workspace's invitation is simply not in scope (auth/account_tokens.rs:1581 \
             deletes by id AND workspaceId), so the caller gets the same `error` as for a row that \
             does not exist"
        );
        assert!(
            survives(&state, foreign).await,
            "the foreign token survives, which is the part a stub could never get wrong by accident \
             and the reason the leg asserts the row rather than only the answer"
        );

        let not_an_invitation = seed_token(&state, user_id, workspace_id, "API_KEY").await;
        let document = format!(
            "mutation {{ deleteWorkspaceInvitation(appTokenId: \"{not_an_invitation}\") }}"
        );
        let payload = dispatch_auth_root(&state, workspace_id, Some(&auth), &document).await;
        assert_eq!(
            outcome(&payload),
            Some("error"),
            "only the invitation token types are in scope, so a same-workspace token of another \
             kind is not a delete target"
        );
        assert!(
            survives(&state, not_an_invitation).await,
            "the out-of-type token survives, which is what makes the previous leg a type filter \
             rather than a row-count accident"
        );

        sqlx::query("DELETE FROM core.workspace WHERE id = $1")
            .bind(other_workspace)
            .execute(&state.core_pool)
            .await
            .expect("removing the foreign workspace, which cascades its token");
        sqlx::query("DELETE FROM core.\"application\" WHERE \"workspaceId\" = $1")
            .bind(other_workspace)
            .execute(&state.core_pool)
            .await
            .expect("removing the foreign custom application");
        sqlx::query("DELETE FROM core.\"appToken\" WHERE \"workspaceId\" = $1")
            .bind(workspace_id)
            .execute(&state.core_pool)
            .await
            .expect("removing the seeded tokens");
        cleanup_sign_in_fixture(&state.core_pool, &email, workspace_id).await;
    }

    #[tokio::test]
    async fn the_metadata_mutation_root_create_api_key_writes_the_key_it_names() {
        let Ok(database_url) = std::env::var("NUDGE_TEST_DATABASE_URL") else {
            return;
        };

        async fn key_rows(state: &crate::state::AppState, workspace_id: Uuid) -> i64 {
            let (count,): (i64,) =
                sqlx::query_as("SELECT count(*) FROM core.\"apiKey\" WHERE \"workspaceId\" = $1")
                    .bind(workspace_id)
                    .fetch_one(&state.core_pool)
                    .await
                    .expect("counting the workspace's api keys");

            count
        }

        async fn seed_role(state: &crate::state::AppState, workspace_id: Uuid) -> Uuid {
            let (application_id,): (Uuid,) = sqlx::query_as(
                "SELECT id FROM core.\"application\" WHERE \"workspaceId\" = $1 LIMIT 1",
            )
            .bind(workspace_id)
            .fetch_one(&state.core_pool)
            .await
            .expect("the seeded workspace's custom application");
            let role_id = Uuid::new_v4();

            sqlx::query(
                "INSERT INTO core.role \
                 (id, \"universalIdentifier\", \"applicationId\", \"workspaceId\", label) \
                 VALUES ($1, $1, $2, $3, $4)",
            )
            .bind(role_id)
            .bind(application_id)
            .bind(workspace_id)
            .bind(format!("Probe role {}", role_id.simple()))
            .execute(&state.core_pool)
            .await
            .expect("seeding a role the key can be assigned to");

            role_id
        }

        assert!(
            !crate::metadata::api::operation_kind::serves_root(
                "createApiKey",
                crate::metadata::api::graphql::OperationKind::Query
            ),
            "the reference declares createApiKey on Mutation (rust/parity/metadata-stub-arms-2026-12-05/\
             legs-reference-arg-errors-root8.txt, LEG unknown-subfield names the type \"ApiKey\" on the \
             mutation root), so the arm is guarded on `!ctx.is_query`"
        );

        crate::workspace_migrations::ddl::test_support::migrate_core(&database_url)
            .await
            .expect("running isolated core migrations");

        let mut settings = auth_config();
        settings.pg_database_url = database_url;
        let state = crate::state::AppState::connect(&settings)
            .await
            .expect("connecting the api key creation test state");

        let (email, _, workspace_id, _, user_id) = seed_sign_in_workspace(&state.core_pool).await;
        let auth = crate::auth::middleware::AuthContext {
            token_type: crate::auth::jwt_service::TokenType::Access,
            user_id: Some(user_id),
            workspace_id: Some(workspace_id),
            user_workspace_id: None,
            workspace_member_id: None,
            api_key_id: None,
            api_key_name: None,
            agent_id: None,
            auth_provider: None,
            application: None,
            is_impersonating: false,
        };
        let missing_input = dispatch_auth_root(
            &state,
            workspace_id,
            Some(&auth),
            "mutation { createApiKey { id } }",
        )
        .await;
        let error = missing_input
            .errors
            .first()
            .expect("the absent CreateApiKeyInput is refused");
        assert_eq!(
            (error.code, error.message.as_str()),
            (
                "GRAPHQL_VALIDATION_FAILED",
                "Field \"createApiKey\" argument \"input\" of type \"CreateApiKeyInput!\" is required, but it was not provided."
            ),
            "rust/parity/metadata-stub-arms-2026-12-05/legs-reference-arg-errors-root8.txt, LEG no-arg, \
             which the reference answers identically for a bearer and an anonymous caller"
        );

        let empty = dispatch_auth_root(
            &state,
            workspace_id,
            Some(&auth),
            "mutation { createApiKey(input: {}) { id } }",
        )
        .await;
        let error = empty
            .errors
            .first()
            .expect("an empty input object is refused");
        assert_eq!(
            (error.code, error.message.as_str()),
            (
                "GRAPHQL_VALIDATION_FAILED",
                "Field \"CreateApiKeyInput.name\" of required type \"String!\" was not provided."
            ),
            "the reference names `name`, the first field its own inputFields order declares; the port's \
             declaration matched that order only after this capture, so an `input: {{}}` call that answers \
             `expiresAt` here means the table was re-sorted back"
        );

        for (document, field, type_ref) in [
            (
                "mutation { createApiKey(input: {name: \"probe\"}) { id } }",
                "expiresAt",
                "String!",
            ),
            (
                "mutation { createApiKey(input: {name: \"probe\", expiresAt: \
                 \"2030-01-01T00:00:00.000Z\"}) { id } }",
                "roleId",
                "UUID!",
            ),
        ] {
            let payload = dispatch_auth_root(&state, workspace_id, Some(&auth), document).await;
            let error = payload
                .errors
                .first()
                .expect("each remaining required field is refused in turn");
            assert_eq!(
                error.message,
                format!(
                    "Field \"CreateApiKeyInput.{field}\" of required type \"{type_ref}\" was not \
                     provided."
                ),
                "the reference walks the fields in its declared order (LEG only-name, LEG \
                 name-and-expires-at), which is the order the arm checks them in"
            );
        }

        let guarded = dispatch_auth_root(
            &state,
            workspace_id,
            None,
            "mutation { createApiKey(input: {name: \"\", expiresAt: \
             \"2030-01-01T00:00:00.000Z\", roleId: \"bf29b3b6-9afb-4cf2-a1f2-ce5a509f98a6\"}) { id } }",
        )
        .await;
        let error = guarded
            .errors
            .first()
            .expect("an anonymous create is refused, not stubbed");
        assert_eq!(
            (error.code, error.message.as_str()),
            ("UNAUTHENTICATED", "Missing authentication token"),
            "LEG empty-name-random-role auth=anonymous: the shape checks run ahead of the credential \
             guard, which in turn runs ahead of any lookup"
        );
        assert_eq!(
            guarded.to_json()["data"],
            Value::Null,
            "the reference's refusal frame carries a null data slot"
        );

        let before = key_rows(&state, workspace_id).await;

        let unnamed = dispatch_auth_root(
            &state,
            workspace_id,
            Some(&auth),
            "mutation { createApiKey(input: {name: \"\", expiresAt: \
             \"2030-01-01T00:00:00.000Z\", roleId: \"bf29b3b6-9afb-4cf2-a1f2-ce5a509f98a6\"}) { id } }",
        )
        .await;
        let error = unnamed
            .errors
            .first()
            .expect("a blank name is refused by the shared helper");
        assert_eq!(
            (error.code, error.message.as_str()),
            ("BAD_USER_INPUT", "Name must not be empty"),
            "the port's own precedence (`auth/api_keys.rs:198` checks the name before the role lookup), \
             which differs from the reference: the same frame answers NOT_FOUND/ENTITY_NOT_FOUND \
             \"Could not find flat entity in maps\" because the reference resolves the role first. The \
             role frame itself is now reproduced by the arm, so what survives here is the ordering, \
             which belongs to the auth lane's helper and cannot be matched in this plane without \
             duplicating its role query"
        );
        assert_eq!(
            error.extensions["subCode"],
            json!("INVALID_INPUT"),
            "the auth error's own code survives as the subCode, which is how the reference's DTO family \
             labels the same refusal"
        );

        let undated = dispatch_auth_root(
            &state,
            workspace_id,
            Some(&auth),
            "mutation { createApiKey(input: {name: \"probe\", expiresAt: \"tomorrow\", \
             roleId: \"bf29b3b6-9afb-4cf2-a1f2-ce5a509f98a6\"}) { id name expiresAt } }",
        )
        .await;
        let error = undated
            .errors
            .first()
            .expect("a word where a date belongs is refused");
        assert_eq!(
            (error.code, error.message.as_str()),
            ("BAD_USER_INPUT", "expiresAt must be an ISO 8601 date"),
            "the port refuses the word before touching the database, where the reference coerces it to a \
             NaN timestamp and answers the Postgres cast sentence as INTERNAL_SERVER_ERROR \
             (LEG expires-at-not-a-date) — a second measured precedence gap in the shared helper"
        );

        let unassigned = dispatch_auth_root(
            &state,
            workspace_id,
            Some(&auth),
            "mutation { createApiKey(input: {name: \"probe\", expiresAt: \
             \"2030-01-01T00:00:00.000Z\", roleId: \"bf29b3b6-9afb-4cf2-a1f2-ce5a509f98a6\"}) { id } }",
        )
        .await;
        let error = unassigned
            .errors
            .first()
            .expect("a role id owning no row is refused");
        assert_eq!(
            (error.code, error.message.as_str()),
            ("NOT_FOUND", "Could not find flat entity in maps"),
            "the reference answers this pair for a uuid that resolves to no role row, and the arm \
             re-frames the auth helper's own \"Role not found in this workspace\" into it rather than \
             letting a metadata-plane refusal surface as a bad-input error (LEG role-id-not-a-uuid and \
             LEG empty-name-random-role in the reference capture agree on this frame)"
        );
        assert_eq!(
            (
                error.extensions["subCode"].as_str(),
                error.extensions["userFriendlyMessage"].as_str(),
            ),
            (Some("ENTITY_NOT_FOUND"), Some("An error occurred.")),
            "the frame carries the lookup's own subCode and the generic friendly text"
        );
        let malformed_role = dispatch_auth_root(
            &state,
            workspace_id,
            Some(&auth),
            "mutation { createApiKey(input: {name: \"probe\", expiresAt: \
             \"2030-01-01T00:00:00.000Z\", roleId: \"not-a-uuid\"}) { id } }",
        )
        .await;
        assert_eq!(
            malformed_role
                .errors
                .first()
                .map(|error| (error.code, error.message.as_str())),
            Some(("NOT_FOUND", "Could not find flat entity in maps")),
            "the reference cannot tell a malformed uuid from a missing row on this root — both are the \
             same frame — so the port may not either (legs-reference-arg-errors-root8.txt, LEG \
             role-id-not-a-uuid)"
        );
        assert_eq!(
            key_rows(&state, workspace_id).await,
            before,
            "every refusal above wrote no key"
        );

        let role_id = seed_role(&state, workspace_id).await;
        let document = format!(
            "mutation {{ createApiKey(input: {{name: \"Probe key\", expiresAt: \
             \"2030-01-01T00:00:00.000Z\", roleId: \"{role_id}\"}}) {{ id name expiresAt __typename }} }}"
        );
        let payload = dispatch_auth_root(&state, workspace_id, Some(&auth), &document).await;
        let node = payload
            .data
            .as_ref()
            .and_then(|data| data["createApiKey"].as_object())
            .cloned()
            .expect("the armed mutation root answers the created key");
        assert_eq!(
            node.get("__typename").and_then(Value::as_str),
            Some("ApiKey"),
            "the projection fills `__typename` only from the node's own slot (service.rs:2298), so the \
             arm has to name the type the reference declares"
        );
        assert_eq!(
            node.get("name").and_then(Value::as_str),
            Some("Probe key"),
            "the name round-trips, which no stub placeholder can produce for `ApiKey!`"
        );
        let created_id = Uuid::parse_str(
            node.get("id")
                .and_then(Value::as_str)
                .expect("the created key carries its id"),
        )
        .expect("the answer's id parses back to a uuid, so it is the row's real primary key");
        assert_eq!(
            node.get("expiresAt").and_then(Value::as_str),
            Some("2030-01-01T00:00:00+00:00"),
            "the expiresAt the reference's DTO returns beside id and name"
        );

        let (stored_name, stored_role): (String, i64) = sqlx::query_as(
            "SELECT k.name, count(t.\"roleId\") FROM core.\"apiKey\" k \
             LEFT JOIN core.\"roleTarget\" t ON t.\"apiKeyId\" = k.id \
             WHERE k.id = $1 GROUP BY k.name",
        )
        .bind(created_id)
        .fetch_one(&state.core_pool)
        .await
        .expect("reading the key the carrier wrote");
        assert_eq!(stored_name, "Probe key");
        assert_eq!(
            stored_role, 1,
            "the key is actually attached to the role the input named, so the arm resolved the carrier \
             rather than echoing a placeholder"
        );
        assert_eq!(key_rows(&state, workspace_id).await, before + 1);

        sqlx::query("DELETE FROM core.\"roleTarget\" WHERE \"apiKeyId\" = $1")
            .bind(created_id)
            .execute(&state.core_pool)
            .await
            .expect("removing the role target");
        sqlx::query("DELETE FROM core.\"apiKey\" WHERE \"workspaceId\" = $1")
            .bind(workspace_id)
            .execute(&state.core_pool)
            .await
            .expect("removing the created key");
        sqlx::query("DELETE FROM core.role WHERE \"workspaceId\" = $1")
            .bind(workspace_id)
            .execute(&state.core_pool)
            .await
            .expect("removing the seeded role");
        cleanup_sign_in_fixture(&state.core_pool, &email, workspace_id).await;
    }

    #[tokio::test]
    async fn the_metadata_mutation_root_send_invitations_answers_the_measured_empty_frame() {
        let Ok(database_url) = std::env::var("NUDGE_TEST_DATABASE_URL") else {
            return;
        };

        async fn invitation_rows(
            state: &crate::state::AppState,
            workspace_id: Uuid,
            email: &str,
        ) -> i64 {
            let (count,): (i64,) = sqlx::query_as(
                "SELECT count(*) FROM core.\"appToken\" \
                 WHERE \"workspaceId\" = $1 AND type = 'INVITATION_TOKEN' \
                 AND lower(context->>'email') = lower($2)",
            )
            .bind(workspace_id)
            .bind(email)
            .fetch_one(&state.core_pool)
            .await
            .expect("counting the invitation rows for an address");

            count
        }

        fn node(payload: &ResponsePayload) -> Option<&Value> {
            payload.data.as_ref().map(|data| &data["sendInvitations"])
        }

        assert!(
            !crate::metadata::api::operation_kind::serves_root(
                "sendInvitations",
                crate::metadata::api::graphql::OperationKind::Query
            ),
            "the reference puts this root on Mutation (rust/parity/metadata-stub-arms-2026-12-05/\
             legs-reference-arg-errors-root9.txt, LEG unknown-arg quotes \
             \"Mutation.sendInvitations\"), so the arm is guarded on `!ctx.is_query`"
        );

        crate::workspace_migrations::ddl::test_support::migrate_core(&database_url)
            .await
            .expect("running isolated core migrations");

        let mut settings = auth_config();
        settings.pg_database_url = database_url;
        let state = crate::state::AppState::connect(&settings)
            .await
            .expect("connecting the invitation sending test state");

        let (sender_email, _, workspace_id, _, user_id) =
            seed_sign_in_workspace(&state.core_pool).await;
        let auth = crate::auth::middleware::AuthContext {
            token_type: crate::auth::jwt_service::TokenType::Access,
            user_id: Some(user_id),
            workspace_id: Some(workspace_id),
            user_workspace_id: None,
            workspace_member_id: None,
            api_key_id: None,
            api_key_name: None,
            agent_id: None,
            auth_provider: None,
            application: None,
            is_impersonating: false,
        };

        let missing = dispatch_auth_root(
            &state,
            workspace_id,
            None,
            "mutation { sendInvitations { success } }",
        )
        .await;
        let error = missing
            .errors
            .first()
            .expect("the required [String!]! argument is refused");
        assert_eq!(
            (error.code, error.message.as_str()),
            (
                "GRAPHQL_VALIDATION_FAILED",
                "Field \"sendInvitations\" argument \"emails\" of type \"[String!]!\" is required, but it was not provided."
            ),
            "the reference answers this sentence for an anonymous caller too, so the argument layer \
             sits ahead of the credential guard (legs-reference-arg-errors-root9.txt, LEG no-arg)"
        );

        let undeclared = dispatch_auth_root(
            &state,
            workspace_id,
            Some(&auth),
            "mutation { sendInvitations(emails: []) { notAField } }",
        )
        .await;
        assert!(
            undeclared.errors.is_empty(),
            "the reference refuses an undeclared subfield with GRAPHQL_VALIDATION_FAILED \
             \"Cannot query field \\\"notAField\\\" on type \\\"SendInvitations\\\".\" \
             (legs-reference-arg-errors-root9.txt, LEG empty-list-node), and this plane does not: its \
             layer-1 validator checks argument and input-object shapes but never walks the return \
             type's subfields, so an unknown selection is a located schema-layer gap rather than \
             something one carrier arm can close: {}",
            undeclared.to_json()
        );
        assert_eq!(
            undeclared.to_json()["data"]["sendInvitations"],
            json!({ "notAField": Value::Null }),
            "the projection answers the requested key with null rather than dropping it or refusing \
             it: the reference has no such node (it refuses the whole selection at \
             GRAPHQL_VALIDATION_FAILED, legs-reference-arg-errors-root9.txt, LEG empty-list-node), so \
             the divergence is the reference's refusal, not anything this carrier arm controls"
        );

        let anonymous = dispatch_auth_root(
            &state,
            workspace_id,
            None,
            "mutation { sendInvitations(emails: [\"probe@example.invalid\"]) { success } }",
        )
        .await;
        let error = anonymous
            .errors
            .first()
            .expect("an anonymous send is refused, not stubbed");
        assert_eq!(
            (error.code, error.message.as_str()),
            ("UNAUTHENTICATED", "Missing authentication token"),
            "legs-reference-arg-errors-root9.txt, LEG empty-list auth=anonymous: a well-shaped \
             anonymous call meets the credential guard, not the email rules"
        );
        assert_eq!(
            anonymous.to_json()["data"],
            Value::Null,
            "the refusal frame nulls data"
        );

        let bad_role = dispatch_auth_root(
            &state,
            workspace_id,
            Some(&auth),
            "mutation { sendInvitations(emails: [\"probe@example.invalid\"], \
             roleId: \"not-a-uuid\") { success } }",
        )
        .await;
        let error = bad_role
            .errors
            .first()
            .expect("a word where a uuid belongs is refused");
        assert_eq!(
            (error.code, error.message.as_str()),
            ("BAD_USER_INPUT", "roleId must be a UUID"),
            "the reference answers this in its DTO layer with no subCode, which is the frame the arm \
             reproduces here instead of delegating (legs-reference-arg-errors-root9.txt, LEG \
             role-id-not-a-uuid)"
        );
        assert_eq!(
            error.extensions["userFriendlyMessage"],
            json!("An error occurred."),
            "the DTO refusal carries the generic descriptor the reference's frame shows"
        );
        assert!(
            error.extensions.get("subCode").is_none(),
            "the reference's frame has no subCode, so neither may the port's"
        );

        let malformed = dispatch_auth_root(
            &state,
            workspace_id,
            Some(&auth),
            "mutation { sendInvitations(emails: [\"not-an-email\"]) { success } }",
        )
        .await;
        let error = malformed
            .errors
            .first()
            .expect("an address without a domain is refused");
        assert_eq!(
            (error.code, error.message.as_str()),
            ("BAD_USER_INPUT", "Email is not a valid email address"),
            "same category as the reference's `each value in emails must be an email`, different \
             sentence: that wording belongs to the auth plane's DTO annotations, which this plane \
             reaches through send_invitations, so matching it here would mean re-declaring the auth \
             lane's validation rule (legs-reference-arg-errors-root9.txt, LEG malformed-email)"
        );
        assert_eq!(
            error.extensions["subCode"],
            json!("INVALID_INPUT"),
            "the port's auth helper tags the refusal, the reference's DTO does not"
        );

        let duplicate = dispatch_auth_root(
            &state,
            workspace_id,
            Some(&auth),
            "mutation { sendInvitations(emails: [\"dup@example.invalid\", \
             \"dup@example.invalid\"]) { success } }",
        )
        .await;
        let error = duplicate
            .errors
            .first()
            .expect("a repeated address is refused");
        assert_eq!(
            error.code,
            "BAD_USER_INPUT",
            "the reference answers `All emails's elements must be unique` in the same category; the \
             port's sentence is `Emails must be unique in an invitation batch` \
             (legs-reference-arg-errors-root9.txt, LEG duplicate-emails)"
        );
        assert_eq!(
            duplicate.to_json()["data"],
            Value::Null,
            "a refused batch writes nothing"
        );

        let ghost_role = Uuid::new_v4();
        let role_address = format!("role-{}@example.invalid", Uuid::new_v4().simple());
        let role_document = format!(
            "mutation {{ sendInvitations(emails: [\"{role_address}\"], roleId: \"{ghost_role}\") \
             {{ success errors }} }}"
        );
        let roleless = dispatch_auth_root(&state, workspace_id, Some(&auth), &role_document).await;
        let error = roleless
            .errors
            .first()
            .expect("a role that owns no row is refused before any invitation is written");
        assert_eq!(
            (error.code, error.message.as_str()),
            ("NOT_FOUND", "Role not found"),
            "the reference's invitation plane answers this exact pair for a well-formed role uuid that \
             owns no row, and the arm re-frames the auth helper's own sentence into it — the un-armed \
             carrier answers the stub node, so this leg is what the flip bites on \
             (legs-reference-arg-errors-root9.txt, LEG valid-email-ghost-role)"
        );
        assert_eq!(
            (
                error.extensions["subCode"].as_str(),
                error.extensions["userFriendlyMessage"].as_str(),
            ),
            (Some("ROLE_NOT_FOUND"), Some("Role not found.")),
            "the reference carries its own subCode and a specific friendly text here, unlike the \
             api-key plane's generic \"An error occurred.\""
        );
        assert_eq!(
            invitation_rows(&state, workspace_id, &role_address).await,
            0,
            "the role refusal happens ahead of the insert, so nothing was invited"
        );

        let empty = dispatch_auth_root(
            &state,
            workspace_id,
            Some(&auth),
            "mutation { sendInvitations(emails: []) { __typename success errors \
             result { __typename id email roleId expiresAt } } }",
        )
        .await;
        assert!(
            empty.errors.is_empty(),
            "an empty batch is a valid batch on the reference, which answers it at HTTP 200 with a \
             full node rather than an error: {}",
            empty.to_json()
        );
        assert_eq!(
            node(&empty),
            Some(&json!({
                "__typename": "SendInvitations",
                "success": true,
                "errors": [],
                "result": [],
            })),
            "the frame the reference answers verbatim (legs-reference-arg-errors-root9.txt, LEG \
             empty-list-frame); the un-armed carrier fills an object return with __typename only"
        );

        let address = format!("probe-{}@example.invalid", Uuid::new_v4().simple());
        let document = format!(
            "mutation {{ sendInvitations(emails: [\"{address}\"]) {{ __typename success errors \
             result {{ __typename id email roleId expiresAt }} }} }}"
        );
        let invited = dispatch_auth_root(&state, workspace_id, Some(&auth), &document).await;
        assert!(
            invited.errors.is_empty(),
            "one well-formed address reaches the carrier: {}",
            invited.to_json()
        );
        let body = node(&invited).expect("the mutation answers a node").clone();
        assert_eq!(body["__typename"], json!("SendInvitations"));
        assert_eq!(body["success"], json!(true));
        assert_eq!(body["errors"], json!([]));
        assert_eq!(
            body["result"].get(0).and_then(|row| row.get("email")),
            Some(&json!(address)),
            "the address comes back from the row the carrier created"
        );
        assert_eq!(
            body["result"].get(0).and_then(|row| row.get("__typename")),
            Some(&json!("WorkspaceInvitation")),
            "the element type the reference's own validator names"
        );
        assert!(
            body["result"]
                .get(0)
                .and_then(|row| row.get("id"))
                .is_some(),
            "an invited row carries its primary key"
        );
        assert_eq!(
            invitation_rows(&state, workspace_id, &address).await,
            1,
            "the answer is backed by the appToken row the auth plane inserted"
        );

        sqlx::query(
            "DELETE FROM core.\"appToken\" WHERE \"workspaceId\" = $1 \
             AND lower(context->>'email') = lower($2)",
        )
        .bind(workspace_id)
        .bind(&address)
        .execute(&state.core_pool)
        .await
        .expect("removing the invitation the pin created");
        assert_eq!(
            invitation_rows(&state, workspace_id, &address).await,
            0,
            "the pin leaves no invitation behind in the test database"
        );

        cleanup_sign_in_fixture(&state.core_pool, &sender_email, workspace_id).await;
    }

    #[tokio::test]
    async fn the_auth_root_sign_up_reaches_the_auth_service_instead_of_the_stub_node() {
        let Ok(database_url) = std::env::var("NUDGE_TEST_DATABASE_URL") else {
            return;
        };
        crate::workspace_migrations::ddl::test_support::migrate_core(&database_url)
            .await
            .expect("running isolated core migrations");

        let mut settings = auth_config();
        settings.pg_database_url = database_url;
        let state = crate::state::AppState::connect(&settings)
            .await
            .expect("connecting the sign-up test state");

        let malformed = selected_root(
            r#"mutation { signUp(email: "not-an-email", password: "ParityPassword1") { tokens { accessOrWorkspaceAgnosticToken { token } } } }"#,
        );
        let payload = dispatch_public(&state, &malformed.field, &json!({})).await;
        let error = payload
            .errors
            .first()
            .expect("a malformed address is refused before any workspace is created");
        assert_eq!(
            (error.code, error.message.as_str()),
            ("BAD_USER_INPUT", "email must be an email"),
            "the reference validates the signUp email through the same DTO rule as the reset root"
        );

        let weak = selected_root(
            r#"mutation { signUp(email: "signup-probe-unknown@example.com", password: "123") { tokens { accessOrWorkspaceAgnosticToken { token } } } }"#,
        );
        let payload = dispatch_public(&state, &weak.field, &json!({})).await;
        assert!(
            payload.data.is_none(),
            "a short password must be refused by the auth service rather than answered with the \
             AvailableWorkspacesAndAccessTokens stub node: {:?}",
            payload.data
        );
        let error = payload
            .errors
            .first()
            .expect("a short password is refused before any row is written");
        assert_eq!(
            (error.code, error.message.as_str()),
            (
                "BAD_USER_INPUT",
                "Password must be between 8 and 50 characters"
            ),
            "this leg only fails this way once signUp dispatches into \
             crate::auth::service::sign_up, which is what lets the frontend leave /auth/signup. It \
             pins the PORT's rule, not a measured parity: the reference answers this same document \
             with FORBIDDEN / SIGNUP_DISABLED 'New workspace setup is disabled' because its \
             workspace is already provisioned (reference-auth-envelope.txt, LEG \
             signUp-short-password), and the port has that gate only in the SSO path \
             (auth/sso/flow.rs:451)"
        );
    }

    /// The `signUpInWorkspace` refusal ladder, measured on the reference as
    /// `rust/parity/meta-converge-2/signUpInWorkspace/reference-ladder.json` and
    /// `reference-password-rule.json` (anonymous, no bearer, census
    /// `core."user"`+`workspace`+`userWorkspace`+`userSession`+`appToken` identical before and
    /// after, so none of these legs writes).
    #[tokio::test]
    async fn the_sign_up_in_workspace_root_carries_the_reference_refusal_ladder() {
        let Ok(database_url) = std::env::var("NUDGE_TEST_DATABASE_URL") else {
            return;
        };
        crate::workspace_migrations::ddl::test_support::migrate_core(&database_url)
            .await
            .expect("running isolated core migrations");

        let mut settings = auth_config();
        settings.pg_database_url = database_url;
        let state = crate::state::AppState::connect(&settings)
            .await
            .expect("connecting the invited-sign-up test state");

        let probe_email = format!("parity-invite-{}@example.com", uuid::Uuid::new_v4());

        refusal_leg(
            &state,
            r#"mutation { signUpInWorkspace(email: "not-an-email", password: "x") { loginToken { token } } }"#,
            "BAD_USER_INPUT",
            "email must be an email",
            None,
            "An error occurred.",
            "the root is public-listed, so an anonymous caller with a malformed address must reach \
             the DTO rule, not the header guard's UNAUTHENTICATED 'Missing authentication token' \
             fallthrough",
        )
        .await;

        refusal_leg(
            &state,
            &format!(
                "mutation {{ signUpInWorkspace(email: \"{probe_email}\", password: \"\") \
                 {{ loginToken {{ token }} }} }}"
            ),
            "BAD_USER_INPUT",
            "password should not be empty",
            None,
            "An error occurred.",
            "the reference validates the empty password with the same class-validator message \
             (reference-ladder.json, LEG empty-password)",
        )
        .await;

        refusal_leg(
            &state,
            &format!(
                "mutation {{ signUpInWorkspace(email: \"{probe_email}\", password: \"abcdefg\") \
                 {{ loginToken {{ token }} }} }}"
            ),
            "BAD_USER_INPUT",
            "Password too weak",
            Some("INVALID_INPUT"),
            "Password too weak",
            "a seven-character address is refused at the strength rule, which the port already \
             owns as `auth::crypto::is_valid_password` (reference-password-rule.json: len 7 \
             refused, len 8 passed to the sign-up gate)",
        )
        .await;

        refusal_leg(
            &state,
            &format!(
                "mutation {{ signUpInWorkspace(email: \"{probe_email}\", password: \"abc\\ndefgh\") \
                 {{ loginToken {{ token }} }} }}"
            ),
            "BAD_USER_INPUT",
            "Password too weak",
            Some("INVALID_INPUT"),
            "Password too weak",
            "the rule is not a bare length test: a nine-character password carrying a newline is \
             refused by the reference too (reference-password-rule.json), which is the newline \
             clause of `is_valid_password`",
        )
        .await;

        let fifty_one = "p".repeat(51);
        let fifty = "p".repeat(50);

        refusal_leg(
            &state,
            r#"mutation { signUpInWorkspace(email: "", password: "abcdefgh") { loginToken { token } } }"#,
            "BAD_USER_INPUT",
            "email must be an email, email should not be empty",
            None,
            "An error occurred.",
            "class-validator reports every rule that fails, in declaration order, so an absent \
             address is named by `@IsEmail()` and `@IsNotEmpty()` together \
             (reference-invite-legs.json, LEG email-empty)",
        )
        .await;

        refusal_leg(
            &state,
            r#"mutation { signUpInWorkspace(email: "   ", password: "abcdefgh") { loginToken { token } } }"#,
            "BAD_USER_INPUT",
            "email must be an email",
            None,
            "An error occurred.",
            "only the address rule fails here: `@IsNotEmpty()` does not trim, so a whitespace \
             email must NOT be reported as empty the way `checked_argument_text` would read it \
             (reference-whitespace-rule.json, LEG email-whitespace)",
        )
        .await;

        refusal_leg(
            &state,
            r#"mutation { signUpInWorkspace(email: "a@@b.co", password: "abcdefgh") { loginToken { token } } }"#,
            "BAD_USER_INPUT",
            "email must be an email",
            None,
            "An error occurred.",
            "the second `@` makes the address invalid, which `normalize_email` allows and \
             `is_valid_email_address` refuses (reference-whitespace-rule.json, LEG \
             email-two-at-signs) - this leg is why the arm validates through the latter",
        )
        .await;

        refusal_leg(
            &state,
            &format!(
                "mutation {{ signUpInWorkspace(email: \"{probe_email}\", password: \"   \") \
                 {{ loginToken {{ token }} }} }}"
            ),
            "BAD_USER_INPUT",
            "Password too weak",
            Some("INVALID_INPUT"),
            "Password too weak",
            "a whitespace password is a length failure, not an empty one: the reference's \
             `@IsNotEmpty()` passes it and the strength rule refuses it \
             (reference-whitespace-rule.json, LEG password-whitespace)",
        )
        .await;

        refusal_leg(
            &state,
            &format!(
                "mutation {{ signUpInWorkspace(email: \"{probe_email}\", password: \"{fifty}\") \
                 {{ loginToken {{ token }} }} }}"
            ),
            "FORBIDDEN",
            "New workspace setup is disabled",
            Some("SIGNUP_DISABLED"),
            "New workspace setup is disabled",
            "the upper bound is inclusive, so fifty characters reaches the sign-up gate \
             (reference-whitespace-rule.json, LEG password-equals-50)",
        )
        .await;

        refusal_leg(
            &state,
            &format!(
                "mutation {{ signUpInWorkspace(email: \"{probe_email}\", password: \"{fifty_one}\") \
                 {{ loginToken {{ token }} }} }}"
            ),
            "BAD_USER_INPUT",
            "Password too weak",
            Some("INVALID_INPUT"),
            "Password too weak",
            "the rule has an upper bound the port's own `is_valid_password` already carries: \
             fifty-one characters is refused (reference-whitespace-rule.json, LEG password-51)",
        )
        .await;

        refusal_leg(
            &state,
            &format!(
                "mutation {{ signUpInWorkspace(email: \"{probe_email}\", password: \"abcdefgh\") \
                 {{ loginToken {{ token }} }} }}"
            ),
            "FORBIDDEN",
            "New workspace setup is disabled",
            Some("SIGNUP_DISABLED"),
            "New workspace setup is disabled",
            "past validation the port has no path that signs a new account into an EXISTING \
             invited workspace (`join_workspace_if_invited` is module-private at \
             auth/account_tokens.rs:474), so it refuses with the frame the reference measures for \
             this same document (reference-ladder.json, LEG wellformed-args) instead of \
             provisioning an uninvited workspace",
        )
        .await;

        refusal_leg(
            &state,
            r#"mutation { signUpInWorkspace(email: "A@B.CO", password: "abcdefgh") { loginToken { token } } }"#,
            "FORBIDDEN",
            "New workspace setup is disabled",
            Some("SIGNUP_DISABLED"),
            "New workspace setup is disabled",
            "an uppercase domain is a valid address, so the email rule must not reject it on its \
             way to the gate (reference-whitespace-rule.json, LEG email-uppercase-domain)",
        )
        .await;

        refusal_leg(
            &state,
            &format!(
                "mutation {{ signUpInWorkspace(email: \"{probe_email}\", password: \"abcdefgh\", \
                 workspaceId: \"{}\", workspaceInviteHash: \"parity-no-such-hash\", \
                 workspacePersonalInviteToken: \"parity-no-such-token\") \
                 {{ loginToken {{ token }} }} }}",
                uuid::Uuid::new_v4()
            ),
            "FORBIDDEN",
            "New workspace setup is disabled",
            Some("SIGNUP_DISABLED"),
            "New workspace setup is disabled",
            "the refusal is about the missing invite-join path, not about a rejected argument: the \
             reference answers the same frame whether the invitation is absent, bogus, or fully \
             populated (reference-invite-legs.json, LEGS invite-hash-bogus, workspace-id-nil, \
             both-invite-args), which is why the arm reads no invitation at all",
        )
        .await;

        assert_eq!(
            user_rows_for(&state, &[&probe_email, "a@b.co"]).await,
            0,
            "no account may exist for either address this pin sent: every leg is refused before \
             the auth service can write (reference-ladder.json, LEG wellformed-args)"
        );
        assert_eq!(
            session_rows_for(&state, &probe_email).await,
            0,
            "a refused sign-up may not leave a session behind for the probe address"
        );
    }

    /// The accounts existing for the addresses this pin sent. A process-global `core."workspace"`
    /// census is not an invariant this pin owns: on `229cd388` the block read `841 != 840` with all
    /// thirteen frame legs passing, and the shared database is written by sibling tests running at
    /// `--test-threads 4` and re-seeded by instruments outside this module. These rows are this pin's
    /// own addresses, so only this root can move them.
    async fn user_rows_for(state: &crate::state::AppState, emails: &[&str]) -> i64 {
        let mut rows = 0;
        for email in emails {
            rows += sqlx::query_scalar::<_, i64>(
                "SELECT count(*) FROM core.\"user\" WHERE lower(email) = lower($1)",
            )
            .bind(*email)
            .fetch_one(&state.core_pool)
            .await
            .expect("counting the accounts this pin addressed");
        }
        rows
    }

    async fn session_rows_for(state: &crate::state::AppState, email: &str) -> i64 {
        sqlx::query_scalar::<_, i64>(
            "SELECT count(*) FROM core.\"userSession\" s JOIN core.\"user\" u ON u.id = s.\"userId\" \
             WHERE lower(u.email) = lower($1)",
        )
        .bind(email)
        .fetch_one(&state.core_pool)
        .await
        .expect("counting the sessions this pin addressed")
    }

    async fn refusal_leg(
        state: &crate::state::AppState,
        document: &str,
        code: &str,
        message: &str,
        sub_code: Option<&str>,
        friendly: &str,
        why: &str,
    ) {
        let root = selected_root(document);
        let payload = dispatch_public(state, &root.field, &json!({})).await;
        let error = payload
            .errors
            .first()
            .unwrap_or_else(|| panic!("{document} answered no error: {:?}", payload.data));

        assert_eq!(
            (error.code, error.message.as_str()),
            (code, message),
            "{why}"
        );
        assert_eq!(
            error.extensions.get("subCode").and_then(Value::as_str),
            sub_code,
            "the reference carries subCode={} for {document}: {:?}",
            sub_code.unwrap_or("<absent>"),
            error.extensions
        );
        assert_eq!(
            error.extensions["userFriendlyMessage"],
            json!(friendly),
            "the reference's descriptor for {document}: {:?}",
            error.extensions
        );
    }

    fn record_permission_frames(targets: Value) -> Vec<(String, String, Value, bool)> {
        let error = super::record_permission_target_form(Some(&targets))
            .expect_err("the target list carries a value the reference scalar refuses");

        vec![(
            error.code.to_string(),
            error.message.clone(),
            (*error.extensions).clone(),
            error.locations.is_some(),
        )]
    }
    #[test]
    fn an_inline_record_permissions_target_refuses_in_the_resolver_phase() {
        let object = "11111111-1111-4111-8111-111111111111";
        let record = "33333333-3333-4333-8333-333333333333";

        assert_eq!(
            record_permission_frames(json!([
                { "objectMetadataId": "not-a-uuid", "recordId": object }
            ])),
            vec![(
                "INTERNAL_SERVER_ERROR".to_string(),
                "Invalid UUID: 'not-a-uuid'".to_string(),
                json!({ "userFriendlyMessage": "An error occurred." }),
                false,
            )],
            "the reference raises inside execution, so the frame has no `value` and no location"
        );
        assert_eq!(
            record_permission_frames(json!([
                { "objectMetadataId": object, "recordId": "the-record" },
                { "objectMetadataId": "the-object", "recordId": record }
            ])),
            vec![(
                "INTERNAL_SERVER_ERROR".to_string(),
                "Invalid UUID: 'the-record'".to_string(),
                json!({ "userFriendlyMessage": "An error occurred." }),
                false,
            )],
            "the scalar raises on the first bad value, so the second target is never reported"
        );

        for accepted in [
            object,
            &object.to_uppercase(),
            "00000000-0000-0000-0000-000000000000",
        ] {
            super::record_permission_target_form(Some(&json!([
                { "objectMetadataId": accepted, "recordId": record }
            ])))
            .unwrap_or_else(|error| {
                panic!("{accepted} is a spelling the reference's scalar accepts, got {error:?}")
            });
        }

        for tolerated in [
            Value::Null,
            json!({}),
            json!([]),
            json!([{ "objectMetadataId": object }]),
            json!([{ "objectMetadataId": object, "recordId": record }]),
        ] {
            super::record_permission_target_form(Some(&tolerated)).unwrap_or_else(|error| {
                panic!("{tolerated} is refused by the resolver's own guards, not here: {error:?}")
            });
        }
    }

    #[test]
    fn the_record_permissions_cap_refusal_keeps_the_reference_descriptor() {
        assert_eq!(
            super::record_permission_refusal(super::GraphQlError::user_input(
                "Too many permission targets",
            ))
            .extensions
            .clone()
            .to_string(),
            json!({ "userFriendlyMessage": "An error occurred." }).to_string(),
            "the reference adds the friendly descriptor to its BAD_USER_INPUT refusal"
        );

        let untouched = super::record_permission_refusal(super::GraphQlError::forbidden(
            "User authentication required",
        ));
        assert_eq!(untouched.code, "FORBIDDEN");
        assert_eq!(*untouched.extensions, json!({}));
    }

    #[tokio::test]
    async fn the_metadata_record_permissions_root_resolves_each_target_the_reference_groups() {
        let Some(fx) = crate::metadata::api::test_support::fixture().await else {
            return;
        };

        let object_a = "11111111-1111-4111-8111-111111111111";
        let object_b = "22222222-2222-4222-8222-222222222222";
        let record_1 = "33333333-3333-4333-8333-333333333333";
        let record_2 = "44444444-4444-4444-8444-444444444444";
        let record_3 = "55555555-5555-4555-8555-555555555555";
        let document = "query RecordPermissions($targets: [RecordTargetInput!]!) { recordPermissions(targets: $targets) { objectMetadataId recordId permissions { canRead canUpdate canDelete canSoftDelete } } }";
        let target =
            |object: &str, record: &str| json!({ "objectMetadataId": object, "recordId": record });

        let payload = dispatch_variables_root(
            &fx,
            document,
            json!({
                "targets": [
                    target(object_a, record_1),
                    target(object_b, record_2),
                    target(object_a, record_3),
                    target(object_b, record_1),
                    target(object_a, record_1)
                ]
            }),
        )
        .await;
        assert!(payload.errors.is_empty(), "{:?}", payload.errors);
        assert_eq!(
            payload.data.expect("the reference answers a list per target")["recordPermissions"],
            json!([
                { "objectMetadataId": object_a, "recordId": record_1,
                  "permissions": { "canRead": false, "canUpdate": false, "canDelete": false, "canSoftDelete": false } },
                { "objectMetadataId": object_a, "recordId": record_3,
                  "permissions": { "canRead": false, "canUpdate": false, "canDelete": false, "canSoftDelete": false } },
                { "objectMetadataId": object_b, "recordId": record_2,
                  "permissions": { "canRead": false, "canUpdate": false, "canDelete": false, "canSoftDelete": false } },
                { "objectMetadataId": object_b, "recordId": record_1,
                  "permissions": { "canRead": false, "canUpdate": false, "canDelete": false, "canSoftDelete": false } },
            ]),
            "the reference groups the entries by object in first-appearance order and answers one all-false entry per target"
        );

        let payload = dispatch_variables_root(&fx, document, json!({ "targets": [] })).await;
        assert!(payload.errors.is_empty(), "{:?}", payload.errors);
        assert_eq!(
            payload
                .data
                .expect("an empty target list answers an empty list"),
            json!({ "recordPermissions": [] })
        );

        let over_limit: Vec<Value> = (0..101)
            .map(|index| {
                target(
                    object_a,
                    &format!("{index:08x}-1111-4111-8111-111111111111"),
                )
            })
            .collect();
        let payload =
            dispatch_variables_root(&fx, document, json!({ "targets": over_limit })).await;
        assert_eq!(payload.data, Some(Value::Null));
        let error = payload.errors.first().expect("the cap refuses");
        assert_eq!(
            (error.code, error.message.as_str()),
            ("BAD_USER_INPUT", "Too many permission targets")
        );
        assert_eq!(
            *error.extensions,
            json!({ "userFriendlyMessage": "An error occurred." })
        );

        let inline = "query{ recordPermissions(targets: [{objectMetadataId: \"not-a-uuid\", recordId: \"not-a-uuid\"}]) { objectMetadataId recordId permissions { canRead canUpdate canDelete canSoftDelete } } }";
        let payload = dispatch_variables_root(&fx, inline, json!({})).await;
        assert_eq!(payload.data, Some(Value::Null));
        let error = payload.errors.first().expect("the scalar refuses");
        assert_eq!(
            (error.code, error.message.as_str()),
            ("INTERNAL_SERVER_ERROR", "Invalid UUID: 'not-a-uuid'"),
            "the served inline frame must match the reference's execution-phase refusal"
        );

        let payload = dispatch_auth_root(&fx.state, fx.workspace_id, None, inline).await;
        assert_eq!(payload.data, Some(Value::Null));
        let error = payload
            .errors
            .first()
            .expect("an anonymous call refuses the same way the reference does");
        assert_eq!(error.code, "UNAUTHENTICATED");
        assert_eq!(error.extensions["subCode"], json!("UNAUTHENTICATED"));
    }
}

#[cfg(test)]
mod object_record_count_tests {
    use super::*;
    use crate::metadata::api::test_support::fixture;
    use crate::metadata::api::test_support::run;

    const COUNTS_QUERY: &str = "query { objectRecordCounts { objectNamePlural totalCount } }";

    fn plurals(rows: &[Value]) -> std::collections::BTreeSet<String> {
        rows.iter()
            .map(|row| {
                row["objectNamePlural"]
                    .as_str()
                    .unwrap_or_default()
                    .to_string()
            })
            .collect()
    }

    #[tokio::test]
    async fn object_record_counts_answer_one_entry_per_declared_object_counting_deleted_rows() {
        let Some(fx) = fixture().await else {
            return;
        };

        let (data, codes) = run(&fx, COUNTS_QUERY, json!({})).await;
        assert!(
            codes.is_empty(),
            "objectRecordCounts has a real arm now, so the stub responder cannot answer it: {codes:?}"
        );
        let rows = data["objectRecordCounts"].as_array().expect("counts array");
        assert!(
            !rows.is_empty(),
            "the stub default was the empty list, so an empty answer means the root went back to being a stub"
        );

        let (objects, codes) = run(
            &fx,
            "query { objects(paging: {first: 200}) { edges { node { namePlural } } } }",
            json!({}),
        )
        .await;
        assert!(codes.is_empty(), "{codes:?}");
        let declared = objects["objects"]["edges"]
            .as_array()
            .expect("object edges")
            .iter()
            .map(|edge| {
                edge["node"]["namePlural"]
                    .as_str()
                    .unwrap_or_default()
                    .to_string()
            })
            .collect::<Vec<_>>();
        assert!(
            !declared.is_empty(),
            "the fixture workspace declares objects"
        );
        assert_eq!(
            plurals(rows),
            declared
                .into_iter()
                .collect::<std::collections::BTreeSet<_>>(),
            "every declared object gets an entry, including the ones holding no rows"
        );

        let schema = nudge_core::ids::workspace_schema_name(&fx.workspace_id);
        let before: i64 = sqlx::query_scalar(sqlx::AssertSqlSafe(format!(
            "SELECT count(*)::bigint FROM \"{schema}\".\"person\""
        )))
        .fetch_one(&fx.state.core_pool)
        .await
        .expect("counting the fixture people");

        let deleted_id = Uuid::new_v4();
        sqlx::query(sqlx::AssertSqlSafe(format!(
            "INSERT INTO \"{schema}\".\"person\" (id, \"deletedAt\") VALUES ($1, now())"
        )))
        .bind(deleted_id)
        .execute(&fx.state.core_pool)
        .await
        .expect("seeding a soft-deleted person");

        let (data, codes) = run(&fx, COUNTS_QUERY, json!({})).await;
        sqlx::query(sqlx::AssertSqlSafe(format!(
            "DELETE FROM \"{schema}\".\"person\" WHERE id = $1"
        )))
        .bind(deleted_id)
        .execute(&fx.state.core_pool)
        .await
        .expect("cleaning the seeded person");

        assert!(codes.is_empty(), "{codes:?}");
        let rows = data["objectRecordCounts"].as_array().expect("counts array");
        let people = rows
            .iter()
            .find(|row| row["objectNamePlural"] == json!("people"))
            .and_then(|row| row["totalCount"].as_i64())
            .expect("a people entry");
        assert_eq!(
            people,
            before + 1,
            "the reference counts the row a list query hides, so a deletedAt row belongs in the total"
        );
    }
}
