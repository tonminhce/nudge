use std::collections::HashMap;

use serde_json::{Map, Value};

use crate::events::acl::load_permission_flag_acl;
use crate::events::gate::MetadataBroadcastContext;
use crate::events::gate::MetadataBroadcastEvent;
use crate::events::gate::MetadataEventType;
use crate::events::registry::MetadataEventBatch;

use super::service::OperationContext;

pub async fn publish_metadata_event(
    ctx: &OperationContext<'_>,
    metadata_name: &str,
    event_type: MetadataEventType,
    record_id: &str,
    before: Option<Value>,
    after: Option<Value>,
    parent_views: Option<&HashMap<String, Value>>,
) {
    let mut properties = Map::new();

    if let Some(before) = before {
        properties.insert(String::from("before"), before);
    }
    if let Some(after) = after {
        properties.insert(String::from("after"), after);
    }

    let event = MetadataBroadcastEvent::new(event_type, record_id, Value::Object(properties));
    let batch = MetadataEventBatch::new(ctx.workspace_id, metadata_name, vec![event])
        .with_context(MetadataBroadcastContext::workspace_wide().with_parent_views(parent_views));
    let acl = load_permission_flag_acl(&ctx.state.core_pool, ctx.workspace_id, &["VIEWS"])
        .await
        .unwrap_or_default();

    ctx.state.event_streams.publish_metadata(&batch, &acl);
}
