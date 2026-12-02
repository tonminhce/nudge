use std::collections::HashMap;
use std::collections::HashSet;

use chrono::{DateTime, Utc};
use serde::Deserialize;
use serde::Serialize;
use serde_json::Value;
use sha2::Digest;
use sha2::Sha256;
use tokio::task::JoinSet;
use uuid::Uuid;

use crate::webhook::matching::WebhookSubscription;
use crate::webhook::payload::{
    metadata_event_payload, record_event_payload, remove_secret_from_webhook_record,
    serialize_payload, MetadataWebhookEventInput, RecordWebhookEventInput,
};
use crate::webhook::sender::{call_webhook, WebhookDeliveryOutcome, WebhookDeliveryRequest};

pub const WEBHOOK_JOBS_CHUNK_SIZE: usize = 20;

#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RecordEventBatchInput {
    pub name: String,
    pub workspace_id: String,
    pub object_metadata_id: String,
    pub object_metadata_name_singular: String,
    pub events: Vec<Value>,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MetadataEventBatchInput {
    pub name: String,
    pub workspace_id: String,
    pub user_id: Option<String>,
    pub api_key_id: Option<String>,
    pub events: Vec<Value>,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PreparedRecordDelivery {
    pub workspace_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub event_id: Option<String>,
    pub event_name: String,
    pub object_metadata_id: String,
    pub object_metadata_name_singular: String,
    pub event_date: DateTime<Utc>,
    pub user_id: Option<String>,
    pub workspace_member_id: Option<String>,
    pub record: Value,
    pub updated_fields: Option<Vec<String>>,
}

impl std::fmt::Debug for PreparedRecordDelivery {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("PreparedRecordDelivery")
            .field("workspace_id", &self.workspace_id)
            .field("event_id", &self.event_id)
            .field("event_name", &self.event_name)
            .field("object_metadata_id", &self.object_metadata_id)
            .field(
                "object_metadata_name_singular",
                &self.object_metadata_name_singular,
            )
            .field("event_date", &self.event_date)
            .field("has_user_id", &self.user_id.is_some())
            .field(
                "has_workspace_member_id",
                &self.workspace_member_id.is_some(),
            )
            .field("record", &"[redacted]")
            .field("updated_fields", &self.updated_fields)
            .finish()
    }
}

impl PreparedRecordDelivery {
    pub fn request_for_subscription(
        &self,
        subscription: &WebhookSubscription,
        delivery_id: &str,
    ) -> WebhookDeliveryRequest {
        let payload = record_event_payload(&RecordWebhookEventInput {
            target_url: subscription.target_url.clone(),
            event_id: self.event_id.clone(),
            event_name: self.event_name.clone(),
            object_metadata_id: self.object_metadata_id.clone(),
            object_metadata_name_singular: self.object_metadata_name_singular.clone(),
            workspace_id: self.workspace_id.clone(),
            webhook_id: subscription.id.clone(),
            event_date: self.event_date,
            user_id: self.user_id.clone(),
            workspace_member_id: self.workspace_member_id.clone(),
            record: self.record.clone(),
            updated_fields: self.updated_fields.clone(),
        });

        WebhookDeliveryRequest {
            target_url: subscription.target_url.clone(),
            webhook_id: subscription.id.clone(),
            event_name: self.event_name.clone(),
            secret: Some(subscription.secret.clone()),
            payload_json: serialize_payload(&payload),
            delivery_id: Some(delivery_id.to_string()),
        }
    }
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PreparedMetadataDelivery {
    pub workspace_id: String,
    pub event_name: String,
    pub event_date: DateTime<Utc>,
    pub user_id: Option<String>,
    pub api_key_id: Option<String>,
    pub event: Value,
}

impl std::fmt::Debug for PreparedMetadataDelivery {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("PreparedMetadataDelivery")
            .field("workspace_id", &self.workspace_id)
            .field("event_name", &self.event_name)
            .field("event_date", &self.event_date)
            .field("has_user_id", &self.user_id.is_some())
            .field("has_api_key_id", &self.api_key_id.is_some())
            .field("event", &"[redacted]")
            .finish()
    }
}

impl PreparedMetadataDelivery {
    pub fn request_for_subscription(
        &self,
        subscription: &WebhookSubscription,
    ) -> WebhookDeliveryRequest {
        let payload = metadata_event_payload(&MetadataWebhookEventInput {
            target_url: subscription.target_url.clone(),
            event_name: self.event_name.clone(),
            workspace_id: self.workspace_id.clone(),
            webhook_id: subscription.id.clone(),
            event_date: self.event_date,
            user_id: self.user_id.clone(),
            api_key_id: self.api_key_id.clone(),
            event: self.event.clone(),
        });

        WebhookDeliveryRequest {
            target_url: subscription.target_url.clone(),
            webhook_id: subscription.id.clone(),
            event_name: self.event_name.clone(),
            secret: Some(subscription.secret.clone()),
            payload_json: serialize_payload(&payload),
            delivery_id: None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(untagged)]
pub enum PreparedWebhookDelivery {
    Record(PreparedRecordDelivery),
    Metadata(PreparedMetadataDelivery),
}

impl PreparedWebhookDelivery {
    pub fn workspace_id(&self) -> &str {
        match self {
            Self::Record(delivery) => &delivery.workspace_id,
            Self::Metadata(delivery) => &delivery.workspace_id,
        }
    }

    pub fn event_name(&self) -> &str {
        match self {
            Self::Record(delivery) => &delivery.event_name,
            Self::Metadata(delivery) => &delivery.event_name,
        }
    }

    pub fn request_for_subscription(
        &self,
        subscription: &WebhookSubscription,
        delivery_id: &str,
    ) -> WebhookDeliveryRequest {
        match self {
            Self::Record(delivery) => delivery.request_for_subscription(subscription, delivery_id),
            Self::Metadata(delivery) => delivery.request_for_subscription(subscription),
        }
    }
}

#[derive(Debug, Clone)]
pub struct PreparedRecordEvent {
    pub delivery_id: String,
    pub workspace_id: String,
    pub webhook_id: String,
    pub event_name: String,
    pub delivery: PreparedRecordDelivery,
}

impl PreparedRecordEvent {
    pub fn request_for_subscription(
        &self,
        subscription: &WebhookSubscription,
    ) -> WebhookDeliveryRequest {
        self.delivery
            .request_for_subscription(subscription, &self.delivery_id)
    }
}

#[derive(Debug, Clone)]
pub struct PreparedMetadataEvent {
    pub delivery_id: String,
    pub workspace_id: String,
    pub webhook_id: String,
    pub event_name: String,
    pub delivery: PreparedMetadataDelivery,
}

impl PreparedMetadataEvent {
    pub fn request_for_subscription(
        &self,
        subscription: &WebhookSubscription,
    ) -> WebhookDeliveryRequest {
        self.delivery.request_for_subscription(subscription)
    }
}

fn event_name_to_record(event: &Value) -> Value {
    let properties = event.get("properties");

    properties
        .and_then(|properties| properties.get("after"))
        .filter(|after| !after.is_null())
        .or_else(|| {
            properties
                .and_then(|properties| properties.get("before"))
                .filter(|before| !before.is_null())
        })
        .cloned()
        .unwrap_or_else(|| Value::Object(serde_json::Map::new()))
}

fn event_name_updated_fields(event: &Value) -> Option<Vec<String>> {
    event
        .get("properties")
        .and_then(|properties| properties.get("updatedFields"))
        .and_then(Value::as_array)
        .map(|fields| {
            fields
                .iter()
                .filter_map(|field| field.as_str().map(str::to_string))
                .collect()
        })
}

pub fn transform_event_to_webhook_record(
    event_name: &str,
    event: &Value,
) -> (Value, Option<Vec<String>>) {
    let name_singular = event_name.split('.').next().unwrap_or(event_name);
    let record = event_name_to_record(event);
    let updated_fields = event_name_updated_fields(event);

    (
        remove_secret_from_webhook_record(&record, name_singular == "webhook"),
        updated_fields,
    )
}

fn canonical_json(value: &Value) -> Value {
    match value {
        Value::Object(entries) => {
            let mut entries = entries
                .iter()
                .map(|(key, value)| (key.clone(), canonical_json(value)))
                .collect::<Vec<_>>();
            entries.sort_by(|left, right| left.0.cmp(&right.0));
            Value::Object(entries.into_iter().collect())
        }
        Value::Array(entries) => Value::Array(entries.iter().map(canonical_json).collect()),
        other => other.clone(),
    }
}

pub fn record_delivery_id(
    batch: &RecordEventBatchInput,
    webhook_id: &str,
    event: &Value,
) -> String {
    let material = (
        "nudge-webhook-record-delivery-v1",
        &batch.workspace_id,
        webhook_id,
        &batch.name,
        &batch.object_metadata_id,
        &batch.object_metadata_name_singular,
        canonical_json(event),
    );
    let bytes = serde_json::to_vec(&material).expect("webhook delivery ids serialize");
    hex::encode(Sha256::digest(bytes))
}

pub fn record_event_id(batch: &RecordEventBatchInput, event: &Value) -> String {
    let material = (
        "nudge-webhook-record-event-v1",
        &batch.workspace_id,
        &batch.name,
        &batch.object_metadata_id,
        &batch.object_metadata_name_singular,
        canonical_json(event),
    );
    let bytes = serde_json::to_vec(&material).expect("webhook event ids serialize");
    hex::encode(Sha256::digest(bytes))
}

pub fn metadata_delivery_id(
    batch: &MetadataEventBatchInput,
    webhook_id: &str,
    event_index: usize,
    event: &Value,
) -> String {
    let material = (
        "nudge-webhook-metadata-delivery-v1",
        &batch.workspace_id,
        webhook_id,
        &batch.name,
        event_index,
        batch.user_id.as_deref(),
        batch.api_key_id.as_deref(),
        canonical_json(event),
    );
    let bytes = serde_json::to_vec(&material).expect("webhook metadata delivery ids serialize");
    hex::encode(Sha256::digest(bytes))
}

pub fn prepare_metadata_events(
    batch: &MetadataEventBatchInput,
    webhooks: &[WebhookSubscription],
) -> Vec<PreparedMetadataEvent> {
    let mut prepared = Vec::with_capacity(webhooks.len().saturating_mul(batch.events.len()));

    for subscription in webhooks {
        let event_date = Utc::now();
        for (event_index, event) in batch.events.iter().enumerate() {
            prepared.push(PreparedMetadataEvent {
                delivery_id: metadata_delivery_id(batch, &subscription.id, event_index, event),
                workspace_id: batch.workspace_id.clone(),
                webhook_id: subscription.id.clone(),
                event_name: batch.name.clone(),
                delivery: PreparedMetadataDelivery {
                    workspace_id: batch.workspace_id.clone(),
                    event_name: batch.name.clone(),
                    event_date,
                    user_id: batch.user_id.clone(),
                    api_key_id: batch.api_key_id.clone(),
                    event: event.clone(),
                },
            });
        }
    }

    prepared
}

pub fn prepare_record_event(
    batch: &RecordEventBatchInput,
    subscription: &WebhookSubscription,
    event: &Value,
    event_date: DateTime<Utc>,
) -> PreparedRecordEvent {
    let (record, updated_fields) = transform_event_to_webhook_record(&batch.name, event);
    let delivery = PreparedRecordDelivery {
        workspace_id: batch.workspace_id.clone(),
        event_id: Some(
            event
                .get("eventId")
                .and_then(Value::as_str)
                .filter(|event_id| !event_id.is_empty())
                .map(str::to_string)
                .unwrap_or_else(|| record_event_id(batch, event)),
        ),
        event_name: batch.name.clone(),
        object_metadata_id: batch.object_metadata_id.clone(),
        object_metadata_name_singular: batch.object_metadata_name_singular.clone(),
        event_date,
        user_id: event
            .get("userId")
            .and_then(Value::as_str)
            .map(str::to_string),
        workspace_member_id: event
            .get("workspaceMemberId")
            .and_then(Value::as_str)
            .map(str::to_string),
        record,
        updated_fields,
    };

    PreparedRecordEvent {
        delivery_id: record_delivery_id(batch, &subscription.id, event),
        workspace_id: batch.workspace_id.clone(),
        webhook_id: subscription.id.clone(),
        event_name: batch.name.clone(),
        delivery,
    }
}

pub fn prepare_record_events(
    batch: &RecordEventBatchInput,
    webhooks: &[WebhookSubscription],
) -> Vec<PreparedRecordEvent> {
    let mut prepared = Vec::with_capacity(webhooks.len().saturating_mul(batch.events.len()));

    for subscription in webhooks {
        for event in &batch.events {
            prepared.push(prepare_record_event(batch, subscription, event, Utc::now()));
        }
    }

    prepared
}

pub fn record_event_action(batch: &RecordEventBatchInput) -> &str {
    batch
        .name
        .strip_prefix(&format!("{}.", batch.object_metadata_name_singular))
        .unwrap_or(batch.name.as_str())
}

pub fn readable_record_events(
    batch: &RecordEventBatchInput,
    mask: &crate::events::record::RecordEventMask,
    schema: &dyn crate::query::filter::snapshot::SnapshotFilterSchema,
) -> Vec<Value> {
    let Ok(object_metadata_id) = Uuid::parse_str(&batch.object_metadata_id) else {
        return Vec::new();
    };
    let action = record_event_action(batch);
    let hidden_names = mask
        .unreadable_fields(object_metadata_id)
        .map_or_else(Vec::new, |unreadable_fields| {
            schema.event_property_names(unreadable_fields)
        });
    let hidden = hidden_names
        .iter()
        .map(String::as_str)
        .collect::<HashSet<&str>>();
    batch
        .events
        .iter()
        .filter_map(|event| {
            let record_id = event.get("recordId").and_then(Value::as_str)?;
            let properties = event.get("properties")?;
            if !mask.may_read_record(
                object_metadata_id,
                &batch.object_metadata_name_singular,
                action,
                record_id,
                properties,
                schema,
            ) {
                return None;
            }
            let masked = crate::events::record::mask_event_properties(properties, &hidden)?;
            let mut readable = event.clone();
            readable["properties"] = masked.into_owned();
            Some(readable)
        })
        .collect()
}

pub fn prepare_record_events_for_webhooks(
    batch: &RecordEventBatchInput,
    webhooks: &[WebhookSubscription],
    masks: &HashMap<Uuid, crate::events::record::RecordEventMask>,
    schema: &dyn crate::query::filter::snapshot::SnapshotFilterSchema,
) -> Vec<PreparedRecordEvent> {
    let mut readable_by_role = HashMap::new();
    let mut prepared = Vec::new();

    for subscription in webhooks {
        let Some(role_id) = subscription.role_id else {
            tracing::warn!(
                webhook_id = subscription.id.as_str(),
                workspace_id = batch.workspace_id.as_str(),
                "webhook has no role in the workspace, skipping its events"
            );
            continue;
        };
        let events = readable_by_role
            .entry(role_id)
            .or_insert_with(|| {
                std::sync::Arc::new(
                    masks
                        .get(&role_id)
                        .map(|mask| readable_record_events(batch, mask, schema))
                        .unwrap_or_default(),
                )
            })
            .clone();
        for event in events.iter() {
            prepared.push(prepare_record_event(batch, subscription, event, Utc::now()));
        }
    }

    prepared
}

pub fn transform_event_batch_to_webhook_requests(
    batch: &RecordEventBatchInput,
    webhooks: &[WebhookSubscription],
) -> Vec<WebhookDeliveryRequest> {
    let mut requests = Vec::with_capacity(webhooks.len().saturating_mul(batch.events.len()));

    for subscription in webhooks {
        for event in &batch.events {
            let prepared = prepare_record_event(batch, subscription, event, Utc::now());
            requests.push(prepared.request_for_subscription(subscription));
        }
    }

    requests
}

pub fn transform_metadata_event_batch_to_webhook_requests(
    batch: &MetadataEventBatchInput,
    webhooks: &[WebhookSubscription],
) -> Vec<WebhookDeliveryRequest> {
    prepare_metadata_events(batch, webhooks)
        .into_iter()
        .map(|event| {
            let subscription = webhooks
                .iter()
                .find(|webhook| webhook.id == event.webhook_id)
                .expect("prepared metadata events belong to a webhook subscription");
            event.request_for_subscription(subscription)
        })
        .collect()
}

pub async fn deliver_webhook_requests(
    client: std::sync::Arc<reqwest::Client>,
    requests: Vec<WebhookDeliveryRequest>,
) -> Vec<WebhookDeliveryOutcome> {
    let mut outcomes = Vec::with_capacity(requests.len());

    for chunk in requests.chunks(WEBHOOK_JOBS_CHUNK_SIZE) {
        let mut tasks = JoinSet::new();

        for request in chunk {
            let client = std::sync::Arc::clone(&client);
            let request = request.clone();

            tasks.spawn(async move { call_webhook(&client, &request).await });
        }

        while let Some(outcome) = tasks.join_next().await {
            if let Ok(outcome) = outcome {
                outcomes.push(outcome);
            }
        }
    }

    outcomes
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{Arc, Mutex};

    use chrono::TimeZone;
    use chrono::Utc;
    use serde_json::json;
    use tokio::io::{AsyncReadExt as _, AsyncWriteExt as _};
    use tokio::net::TcpListener;

    fn subscription() -> WebhookSubscription {
        WebhookSubscription {
            id: "3fa85f64-5717-4562-b3fc-2c963f66afa6".to_string(),
            target_url: "http://127.0.0.1/hook".to_string(),
            operations: vec!["person.created".to_string()],
            secret: "secret".to_string(),
            role_id: Some(Uuid::new_v4()),
        }
    }

    fn fixed_date() -> DateTime<Utc> {
        Utc.with_ymd_and_hms(2026, 7, 2, 10, 0, 0).unwrap()
    }

    #[test]
    fn prepared_record_payloads_match_created_updated_and_deleted_contracts() {
        let subscription = subscription();
        let cases = [
            (
                "person.created",
                serde_json::json!({
                    "eventId": "11111111-1111-4111-8111-111111111111",
                    "recordId": "1",
                    "userId": "u1",
                    "workspaceMemberId": "m1",
                    "properties": { "after": { "id": "1", "name": "Ada" } }
                }),
                serde_json::json!({ "id": "1", "name": "Ada" }),
                None,
            ),
            (
                "person.updated",
                serde_json::json!({
                    "eventId": "22222222-2222-4222-8222-222222222222",
                    "recordId": "1",
                    "properties": {
                        "before": { "id": "1", "name": "Grace" },
                        "after": { "id": "1", "name": "Ada" },
                        "updatedFields": ["name"]
                    }
                }),
                serde_json::json!({ "id": "1", "name": "Ada" }),
                Some(serde_json::json!(["name"])),
            ),
            (
                "person.deleted",
                serde_json::json!({
                    "eventId": "33333333-3333-4333-8333-333333333333",
                    "recordId": "1",
                    "properties": { "before": { "id": "1", "name": "Ada" } }
                }),
                serde_json::json!({ "id": "1", "name": "Ada" }),
                None,
            ),
        ];

        for (name, event, record, updated_fields) in cases {
            let batch = RecordEventBatchInput {
                name: name.to_string(),
                workspace_id: "w1".to_string(),
                object_metadata_id: "o1".to_string(),
                object_metadata_name_singular: "person".to_string(),
                events: vec![event],
            };
            let prepared =
                prepare_record_event(&batch, &subscription, &batch.events[0], fixed_date());
            let request = prepared.request_for_subscription(&subscription);
            let mut expected = serde_json::json!({
                "targetUrl": subscription.target_url,
                "eventId": batch.events[0]["eventId"],
                "eventName": name,
                "objectMetadata": { "id": "o1", "nameSingular": "person" },
                "workspaceId": "w1",
                "webhookId": subscription.id,
                "eventDate": "2026-07-02T10:00:00.000Z",
                "record": record
            });
            if name == "person.created" {
                expected["userId"] = serde_json::json!("u1");
                expected["workspaceMemberId"] = serde_json::json!("m1");
            }
            if let Some(updated_fields) = updated_fields {
                expected["updatedFields"] = updated_fields;
            }

            assert_eq!(
                serde_json::from_str::<Value>(&request.payload_json).unwrap(),
                expected
            );
            let round_tripped: PreparedRecordDelivery =
                serde_json::from_str(&serde_json::to_string(&prepared.delivery).unwrap()).unwrap();
            assert_eq!(
                round_tripped
                    .request_for_subscription(&subscription, &prepared.delivery_id)
                    .payload_json,
                request.payload_json
            );
        }
    }

    #[test]
    fn delivery_ids_are_stable_canonical_and_scoped() {
        let subscription = subscription();
        let batch = RecordEventBatchInput {
            name: "person.updated".to_string(),
            workspace_id: "w1".to_string(),
            object_metadata_id: "o1".to_string(),
            object_metadata_name_singular: "person".to_string(),
            events: Vec::new(),
        };
        let first_event = serde_json::json!({
            "recordId": "record-1",
            "userId": "u1",
            "properties": {
                "after": { "id": "record-1", "name": "Ada" },
                "updatedFields": ["name"]
            }
        });
        let reordered_event = serde_json::json!({
            "properties": {
                "updatedFields": ["name"],
                "after": { "name": "Ada", "id": "record-1" }
            },
            "userId": "u1",
            "recordId": "record-1"
        });
        let later_date = fixed_date() + chrono::Duration::days(1);
        let first = prepare_record_event(&batch, &subscription, &first_event, fixed_date());
        let reordered = prepare_record_event(&batch, &subscription, &reordered_event, later_date);

        assert_eq!(first.delivery_id, reordered.delivery_id);
        assert_eq!(first.delivery.event_date, fixed_date());
        assert_eq!(reordered.delivery.event_date, later_date);

        let mut different_batch = batch.clone();
        different_batch.workspace_id = "w2".to_string();
        assert_ne!(
            first.delivery_id,
            prepare_record_event(&different_batch, &subscription, &first_event, fixed_date())
                .delivery_id
        );
        let mut different_subscription = subscription.clone();
        different_subscription.id = "other-webhook".to_string();
        assert_ne!(
            first.delivery_id,
            prepare_record_event(&batch, &different_subscription, &first_event, fixed_date())
                .delivery_id
        );
        let mut different_event = first_event.clone();
        different_event["recordId"] = serde_json::json!("record-2");
        assert_ne!(
            first.delivery_id,
            prepare_record_event(&batch, &subscription, &different_event, fixed_date()).delivery_id
        );
    }

    #[test]
    fn fallback_event_ids_are_stable_for_canonical_producer_idless_events() {
        let subscription = subscription();
        let batch = RecordEventBatchInput {
            name: "person.updated".to_string(),
            workspace_id: "w1".to_string(),
            object_metadata_id: "o1".to_string(),
            object_metadata_name_singular: "person".to_string(),
            events: Vec::new(),
        };
        let event = serde_json::json!({
            "recordId": "record-1",
            "properties": {
                "after": { "id": "record-1", "name": "Ada" },
                "updatedFields": ["name"]
            }
        });
        let reordered_event = serde_json::json!({
            "properties": {
                "updatedFields": ["name"],
                "after": { "name": "Ada", "id": "record-1" }
            },
            "recordId": "record-1"
        });

        assert!(event.get("eventId").is_none());
        assert_eq!(
            record_event_id(&batch, &event),
            record_event_id(&batch, &reordered_event)
        );

        let first = prepare_record_event(&batch, &subscription, &event, fixed_date());
        let replay = prepare_record_event(&batch, &subscription, &reordered_event, fixed_date());

        assert_eq!(
            first.delivery.event_id.as_deref(),
            Some(record_event_id(&batch, &event).as_str())
        );
        assert_eq!(first.delivery.event_id, replay.delivery.event_id);
        assert_eq!(first.delivery_id, replay.delivery_id);
    }

    #[test]
    fn metadata_queue_ids_are_stable_and_scoped_to_webhook_and_event_position() {
        let batch = MetadataEventBatchInput {
            name: "metadata.view.updated".to_string(),
            workspace_id: "workspace-1".to_string(),
            user_id: Some("user-1".to_string()),
            api_key_id: None,
            events: vec![serde_json::json!({
                "metadataName": "view",
                "type": "updated",
                "recordId": "view-1",
                "properties": {
                    "before": { "name": "Accounts" },
                    "after": { "name": "People" }
                }
            })],
        };
        let event = &batch.events[0];
        let first = metadata_delivery_id(&batch, "webhook-1", 0, event);
        let repeated = metadata_delivery_id(&batch, "webhook-1", 0, event);

        assert_eq!(first, repeated);
        assert!(crate::webhook::queue::valid_delivery_id(&first));
        assert_ne!(first, metadata_delivery_id(&batch, "webhook-2", 0, event));
        assert_ne!(first, metadata_delivery_id(&batch, "webhook-1", 1, event));
    }

    #[test]
    fn prepared_webhook_events_never_serialize_the_record_secret() {
        let subscription = subscription();
        let batch = RecordEventBatchInput {
            name: "webhook.updated".to_string(),
            workspace_id: "w1".to_string(),
            object_metadata_id: "o1".to_string(),
            object_metadata_name_singular: "webhook".to_string(),
            events: vec![serde_json::json!({
                "eventId": "44444444-4444-4444-8444-444444444444",
                "recordId": "record-1",
                "properties": {
                    "before": {
                        "id": "record-1",
                        "secret": "webhook-signing-secret",
                        "targetUrl": "https://receiver.test/hook"
                    }
                }
            })],
        };
        let prepared = prepare_record_event(&batch, &subscription, &batch.events[0], fixed_date());
        let serialized = serde_json::to_string(&prepared.delivery).unwrap();

        assert!(!serialized.contains("webhook-signing-secret"));
        assert_eq!(
            prepared.delivery.record,
            serde_json::json!({
                "id": "record-1",
                "targetUrl": "https://receiver.test/hook"
            })
        );
    }

    #[test]
    fn record_extraction_prefers_after_then_before() {
        let created = serde_json::json!({
            "userId": "u1",
            "properties": { "after": { "id": "1" }, "updatedFields": ["name"] }
        });
        let (record, updated) = transform_event_to_webhook_record("person.created", &created);
        assert_eq!(record, serde_json::json!({ "id": "1" }));
        assert_eq!(updated, Some(vec!["name".to_string()]));

        let deleted = serde_json::json!({
            "properties": { "before": { "id": "2" } }
        });
        let (record, updated) = transform_event_to_webhook_record("person.deleted", &deleted);
        assert_eq!(record, serde_json::json!({ "id": "2" }));
        assert_eq!(updated, None);

        let empty = serde_json::json!({ "properties": {} });
        let (record, _) = transform_event_to_webhook_record("person.updated", &empty);
        assert_eq!(record, serde_json::json!({}));
    }

    #[test]
    fn webhook_records_have_secret_removed() {
        let event = serde_json::json!({
            "properties": { "after": { "id": "1", "secret": "s", "targetUrl": "u" } }
        });
        let (record, _) = transform_event_to_webhook_record("webhook.updated", &event);

        assert_eq!(record, serde_json::json!({ "id": "1", "targetUrl": "u" }));
    }

    #[test]
    fn batch_transform_produces_one_request_per_webhook_and_event() {
        let batch = RecordEventBatchInput {
            name: "person.created".to_string(),
            workspace_id: "w1".to_string(),
            object_metadata_id: "o1".to_string(),
            object_metadata_name_singular: "person".to_string(),
            events: vec![
                serde_json::json!({ "userId": "u1", "properties": { "after": { "id": "1" } } }),
                serde_json::json!({ "properties": { "after": { "id": "2" } } }),
            ],
        };

        let requests =
            transform_event_batch_to_webhook_requests(&batch, &[subscription(), subscription()]);

        assert_eq!(requests.len(), 4);
        assert!(requests
            .iter()
            .all(|request| request.payload_json.contains("person.created")));
        assert!(requests.iter().all(|request| request.secret.is_some()));

        let without_user = serde_json::from_str::<Value>(&requests[0].payload_json).unwrap();
        assert_eq!(without_user["userId"], "u1");
        let anonymous = serde_json::from_str::<Value>(&requests[1].payload_json).unwrap();
        assert!(anonymous.get("userId").is_none());
    }

    #[tokio::test]
    async fn delivery_runs_chunks_of_twenty_against_local_listener() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let received = Arc::new(Mutex::new(0usize));
        let counter = Arc::clone(&received);

        let server = tokio::spawn(async move {
            loop {
                let Ok((mut socket, _)) = listener.accept().await else {
                    break;
                };
                let counter = Arc::clone(&counter);

                tokio::spawn(async move {
                    let mut buffer = [0u8; 4096];
                    while let Ok(read) = socket.read(&mut buffer).await {
                        if read == 0 {
                            break;
                        }

                        let chunk = &buffer[..read];
                        if chunk.windows(4).any(|window| window == b"\r\n\r\n") {
                            *counter.lock().unwrap() += 1;
                            let _ = socket
                                .write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 0\r\n\r\n")
                                .await;
                            break;
                        }
                    }
                });
            }
        });

        let requests = (0..25)
            .map(|index| WebhookDeliveryRequest {
                target_url: format!("http://{}/hook", addr),
                webhook_id: format!("webhook-{}", index),
                event_name: "person.created".to_string(),
                secret: Some("secret".to_string()),
                payload_json: format!("{{\"index\":{}}}", index),
                delivery_id: None,
            })
            .collect::<Vec<WebhookDeliveryRequest>>();

        let outcomes = deliver_webhook_requests(
            std::sync::Arc::new(crate::webhook::sender::default_webhook_client()),
            requests,
        )
        .await;

        assert_eq!(outcomes.len(), 25);
        assert!(outcomes.iter().all(|outcome| outcome.success));
        assert_eq!(*received.lock().unwrap(), 25);

        server.abort();
    }

    #[tokio::test]
    async fn metadata_delivery_does_not_retry_failed_http_calls() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let received = Arc::new(Mutex::new(0usize));
        let counter = Arc::clone(&received);

        let server = tokio::spawn(async move {
            let Ok((mut socket, _)) = listener.accept().await else {
                return;
            };
            let mut buffer = [0u8; 4096];
            while let Ok(read) = socket.read(&mut buffer).await {
                if read == 0 {
                    break;
                }

                if buffer[..read]
                    .windows(4)
                    .any(|window| window == b"\r\n\r\n")
                {
                    *counter.lock().unwrap() += 1;
                    let _ = socket
                        .write_all(b"HTTP/1.1 503 Service Unavailable\r\nContent-Length: 0\r\n\r\n")
                        .await;
                    break;
                }
            }
        });

        let request = WebhookDeliveryRequest {
            target_url: format!("http://{addr}/hook"),
            webhook_id: "webhook-1".to_string(),
            event_name: "metadata.view.updated".to_string(),
            secret: None,
            payload_json: "{\"eventName\":\"metadata.view.updated\"}".to_string(),
            delivery_id: None,
        };
        let outcomes = deliver_webhook_requests(
            std::sync::Arc::new(crate::webhook::sender::default_webhook_client()),
            vec![request],
        )
        .await;

        assert_eq!(outcomes.len(), 1);
        assert!(!outcomes[0].success);
        assert_eq!(outcomes[0].status, Some(503));
        assert_eq!(*received.lock().unwrap(), 1);

        server.abort();
    }

    #[test]
    fn chunk_size_matches_upstream_job_chunk() {
        assert_eq!(WEBHOOK_JOBS_CHUNK_SIZE, 20);
    }

    const JOB_TITLE_FIELD_ID: Uuid = Uuid::from_u128(21);

    struct TestFilterSchema {
        filter_lookups: std::sync::atomic::AtomicUsize,
    }

    impl TestFilterSchema {
        fn new() -> Self {
            Self {
                filter_lookups: std::sync::atomic::AtomicUsize::new(0),
            }
        }

        fn lookups(&self) -> usize {
            self.filter_lookups
                .load(std::sync::atomic::Ordering::Relaxed)
        }
    }

    impl crate::query::filter::SnapshotFilterSchema for TestFilterSchema {
        fn snapshot_filter_key(
            &self,
            object_name: &str,
            key: &str,
        ) -> Option<crate::query::filter::SnapshotFilterKey> {
            self.filter_lookups
                .fetch_add(1, std::sync::atomic::Ordering::Relaxed);

            match (object_name, key) {
                ("person", "jobTitle") => Some(crate::query::filter::SnapshotFilterKey::Scalar {
                    field_type: crate::metadata::flat::FieldMetadataType::Text,
                    path: vec![String::from("jobTitle")],
                }),
                ("person", "deletedAt") => Some(crate::query::filter::SnapshotFilterKey::Scalar {
                    field_type: crate::metadata::flat::FieldMetadataType::DateTime,
                    path: vec![String::from("deletedAt")],
                }),
                _ => None,
            }
        }

        fn event_property_names(&self, field_metadata_ids: &HashSet<Uuid>) -> Vec<String> {
            field_metadata_ids
                .contains(&JOB_TITLE_FIELD_ID)
                .then(|| String::from("jobTitle"))
                .into_iter()
                .collect()
        }

        fn row_level_predicate_field(
            &self,
            _object_metadata_id: Uuid,
            field_metadata_id: Uuid,
        ) -> Option<crate::query::filter::SnapshotCompositeSubField> {
            (field_metadata_id == JOB_TITLE_FIELD_ID).then(|| {
                crate::query::filter::SnapshotCompositeSubField {
                    name: String::from("jobTitle"),
                    field_type: crate::metadata::flat::FieldMetadataType::Text,
                }
            })
        }
    }

    fn role_subscription(role_id: Option<Uuid>) -> WebhookSubscription {
        WebhookSubscription {
            id: Uuid::new_v4().to_string(),
            target_url: "http://127.0.0.1/hook".to_string(),
            operations: vec!["person.created".to_string()],
            secret: "secret".to_string(),
            role_id,
        }
    }

    fn created_batch(object_metadata_id: Uuid, events: Vec<Value>) -> RecordEventBatchInput {
        RecordEventBatchInput {
            name: "person.created".to_string(),
            workspace_id: Uuid::new_v4().to_string(),
            object_metadata_id: object_metadata_id.to_string(),
            object_metadata_name_singular: "person".to_string(),
            events,
        }
    }

    fn created_event(record_id: &str, job_title: &str) -> Value {
        json!({
            "eventId": Uuid::new_v4().to_string(),
            "recordId": record_id,
            "properties": {
                "after": { "id": record_id, "name": "Ada", "jobTitle": job_title },
                "updatedFields": ["name", "jobTitle"],
            }
        })
    }

    fn mask_of(
        object_metadata_id: Uuid,
        object: crate::permissions::ObjectRecordsPermissions,
    ) -> crate::events::record::RecordEventMask {
        let mut permissions = crate::permissions::RoleRecordsPermissions::default();
        permissions
            .objects
            .insert(object_metadata_id.to_string(), object);

        crate::events::record::RecordEventMask::from_records_permissions(&permissions)
    }

    fn engineer_only_mask(object_metadata_id: Uuid) -> crate::events::record::RecordEventMask {
        mask_of(
            object_metadata_id,
            crate::permissions::ObjectRecordsPermissions {
                object_metadata_id: object_metadata_id.to_string(),
                row_level_records_permissions: Some(vec![
                    crate::permissions::RowLevelRecordsPermissions {
                        rule_id: String::from("engineers"),
                        can_read_records: true,
                        predicates: vec![json!({
                            "fieldMetadataId": JOB_TITLE_FIELD_ID.to_string(),
                            "operand": "IS",
                            "value": "Engineer",
                        })],
                        ..Default::default()
                    },
                ]),
                ..Default::default()
            },
        )
    }

    #[test]
    fn a_webhook_role_only_receives_the_records_its_row_level_rules_allow() {
        let object_metadata_id = Uuid::new_v4();
        let role_id = Uuid::new_v4();
        let batch = created_batch(
            object_metadata_id,
            vec![
                created_event("person-1", "Engineer"),
                created_event("person-2", "Designer"),
            ],
        );
        let masks = HashMap::from([(role_id, engineer_only_mask(object_metadata_id))]);
        let schema = TestFilterSchema::new();

        let prepared = prepare_record_events_for_webhooks(
            &batch,
            &[role_subscription(Some(role_id))],
            &masks,
            &schema,
        );

        assert_eq!(prepared.len(), 1);
        assert_eq!(prepared[0].delivery.record["id"], json!("person-1"));
        assert_eq!(
            prepared[0].delivery.workspace_id,
            batch.workspace_id.clone()
        );
    }

    #[test]
    fn a_webhook_role_payload_drops_the_fields_it_cannot_read() {
        let object_metadata_id = Uuid::new_v4();
        let role_id = Uuid::new_v4();
        let subscription = role_subscription(Some(role_id));
        let mask = mask_of(
            object_metadata_id,
            crate::permissions::ObjectRecordsPermissions {
                object_metadata_id: object_metadata_id.to_string(),
                can_read_all_records: true,
                unreadable_fields: vec![JOB_TITLE_FIELD_ID.to_string()],
                ..Default::default()
            },
        );
        let batch = created_batch(
            object_metadata_id,
            vec![created_event("person-1", "Engineer")],
        );
        let masks = HashMap::from([(role_id, mask)]);
        let schema = TestFilterSchema::new();

        let prepared = prepare_record_events_for_webhooks(
            &batch,
            std::slice::from_ref(&subscription),
            &masks,
            &schema,
        );

        assert_eq!(prepared.len(), 1);
        assert_eq!(prepared[0].delivery.record["name"], json!("Ada"));
        assert!(prepared[0].delivery.record.get("jobTitle").is_none());
        assert_eq!(
            prepared[0].delivery.updated_fields,
            Some(vec!["name".to_string()])
        );
        let payload: Value = serde_json::from_str(
            &prepared[0]
                .request_for_subscription(&subscription)
                .payload_json,
        )
        .expect("prepared webhook payload");
        assert!(payload["record"].get("jobTitle").is_none());
        assert_eq!(payload["updatedFields"], json!(["name"]));
    }

    #[test]
    fn a_webhook_without_a_bound_role_or_without_resolved_permissions_receives_nothing() {
        let object_metadata_id = Uuid::new_v4();
        let batch = created_batch(
            object_metadata_id,
            vec![created_event("person-1", "Engineer")],
        );
        let schema = TestFilterSchema::new();
        let unbound = prepare_record_events_for_webhooks(
            &batch,
            &[role_subscription(None)],
            &HashMap::new(),
            &schema,
        );
        assert!(unbound.is_empty());

        let unresolved_role = Uuid::new_v4();
        let without_permissions = prepare_record_events_for_webhooks(
            &batch,
            &[role_subscription(Some(unresolved_role))],
            &HashMap::new(),
            &schema,
        );
        assert!(without_permissions.is_empty());
        assert_eq!(schema.lookups(), 0);
    }

    #[test]
    fn two_webhooks_sharing_a_role_filter_the_batch_once() {
        let object_metadata_id = Uuid::new_v4();
        let role_id = Uuid::new_v4();
        let batch = created_batch(
            object_metadata_id,
            vec![
                created_event("person-1", "Engineer"),
                created_event("person-2", "Designer"),
                created_event("person-3", "Engineer"),
            ],
        );
        let masks = HashMap::from([(role_id, engineer_only_mask(object_metadata_id))]);
        let schema = TestFilterSchema::new();
        let first = role_subscription(Some(role_id));
        let second = role_subscription(Some(role_id));

        let single = prepare_record_events_for_webhooks(
            &batch,
            std::slice::from_ref(&first),
            &masks,
            &schema,
        );
        let lookups_for_one_webhook = schema.lookups();
        assert!(lookups_for_one_webhook > 0);

        let shared = prepare_record_events_for_webhooks(
            &batch,
            &[first.clone(), second.clone()],
            &masks,
            &schema,
        );

        assert_eq!(shared.len(), single.len() * 2);
        assert_eq!(
            schema.lookups(),
            lookups_for_one_webhook * 2,
            "the second webhook of a shared role must reuse the filtered batch"
        );
        let first_ids = shared
            .iter()
            .filter(|event| event.webhook_id == first.id)
            .map(|event| event.delivery.record["id"].clone())
            .collect::<Vec<_>>();
        let second_ids = shared
            .iter()
            .filter(|event| event.webhook_id == second.id)
            .map(|event| event.delivery.record["id"].clone())
            .collect::<Vec<_>>();
        assert_eq!(first_ids, vec![json!("person-1"), json!("person-3")]);
        assert_eq!(second_ids, first_ids);
    }
}
