use std::sync::{Arc, OnceLock};
use std::time::Duration;

use redis::aio::MultiplexedConnection;
use redis::Client;
use serde::Serialize;
use sqlx::PgPool;
use tokio::time::sleep;
use uuid::Uuid;

use crate::metadata::cache::WorkspaceFlatMapsCache;
use crate::permissions::PermissionCache;
use crate::queue::backoff::Backoff;
use crate::queue::backoff::BackoffStrategy;
use crate::queue::job::ClaimedJob;
use crate::queue::job::JobInput;
use crate::queue::job::JobOptions;
use crate::queue::registry::Queue;
use crate::queue::worker::JobOutcome;
use crate::queue::worker::QueueWorker;
use crate::webhook::dispatch::{
    prepare_metadata_events, prepare_record_events_for_webhooks,
    transform_event_batch_to_webhook_requests, transform_metadata_event_batch_to_webhook_requests,
    MetadataEventBatchInput, RecordEventBatchInput,
};
use crate::webhook::matching::{
    find_webhooks_matching_event_name, find_webhooks_matching_metadata_event_name,
    WebhookSubscription,
};
use crate::webhook::queue::{
    unix_millis, webhook_attempt_has_retry, webhook_retry_delay_ms, ClaimedWebhookJob,
    QueuedWebhookJob, RedisWebhookQueue, WebhookEnqueueCounts, WebhookQueueError,
    WEBHOOK_MAX_ATTEMPTS, WEBHOOK_QUEUE_LEASE_MS, WEBHOOK_QUEUE_POLL_INTERVAL_MS,
    WEBHOOK_RETRY_INITIAL_DELAY_MS,
};
use crate::webhook::rate_limit::{
    admit_webhook_event, admit_webhook_event_count, build_webhook_response_event_properties,
    slice_admitted_events, SpeedBucketOutcome, WEBHOOK_CALL_RATE_LIMITING_LIMIT,
    WEBHOOK_CALL_RATE_LIMITING_TTL_IN_MS,
};
use crate::webhook::sender::{
    call_webhook, default_webhook_client, WebhookDeliveryOutcome, WebhookDeliveryRequest,
};

pub const WEBHOOK_RESPONSE_EVENT: &str = "Webhook Response";
pub const WEBHOOK_DELIVERY_WORKER_COUNT: usize = 4;
pub const WEBHOOK_WORKER_RECONNECT_DELAY: Duration = Duration::from_secs(1);
pub const DURABLE_RECORD_BATCH_JOB: &str = "webhook-record-event-batch";
pub const DURABLE_METADATA_BATCH_JOB: &str = "webhook-metadata-event-batch";
pub const DURABLE_BATCH_RETRY_LIMIT: u32 = WEBHOOK_MAX_ATTEMPTS - 1;
pub const DURABLE_BATCH_BACKOFF: Backoff = Backoff {
    strategy: BackoffStrategy::Exponential,
    initial_delay_milliseconds: WEBHOOK_RETRY_INITIAL_DELAY_MS,
    jitter: 0.0,
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WebhookDispatchError {
    InvalidWorkspaceId(String),
    Database(String),
    Queue(String),
}

impl std::fmt::Display for WebhookDispatchError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::InvalidWorkspaceId(value) => {
                write!(
                    formatter,
                    "INVALID_WORKSPACE_ID: {value} is not a workspace id"
                )
            }
            Self::Database(message) => {
                write!(formatter, "WEBHOOK_SUBSCRIPTION_LOAD_FAILED: {message}")
            }
            Self::Queue(message) => write!(formatter, "WEBHOOK_ENQUEUE_FAILED: {message}"),
        }
    }
}

impl WebhookDispatchError {
    fn log_kind(&self) -> &'static str {
        match self {
            Self::InvalidWorkspaceId(_) => "invalid_workspace_id",
            Self::Database(_) => "database",
            Self::Queue(_) => "queue",
        }
    }
}

impl std::error::Error for WebhookDispatchError {}

pub fn throttled_webhook_calls_message(
    workspace_id: &str,
    dropped_call_count: u64,
    refill_per_window: u64,
    window_ms: u64,
) -> String {
    format!(
        "Dropped {dropped_call_count} webhook calls for workspace {workspace_id}, which exceeded {refill_per_window} webhook calls per {}s",
        window_ms / 1_000
    )
}

pub async fn load_workspace_webhooks(
    pool: &PgPool,
    workspace_id: &str,
) -> Result<Vec<WebhookSubscription>, WebhookDispatchError> {
    let workspace_uuid = Uuid::parse_str(workspace_id)
        .map_err(|_| WebhookDispatchError::InvalidWorkspaceId(workspace_id.to_string()))?;

    let rows = sqlx::query_as::<_, (Uuid, String, Vec<String>, String, Option<Uuid>)>(
        "SELECT w.id, w.\"targetUrl\", w.operations, w.secret, rt.\"roleId\" \
         FROM core.webhook w \
         LEFT JOIN LATERAL ( \
             SELECT \"roleId\" FROM core.\"roleTarget\" \
             WHERE \"webhookId\" = w.id AND \"isSystemSideEffect\" = false \
             ORDER BY \"createdAt\", id LIMIT 1 \
         ) rt ON true \
         WHERE w.\"workspaceId\" = $1 AND w.\"deletedAt\" IS NULL",
    )
    .bind(workspace_uuid)
    .fetch_all(pool)
    .await
    .map_err(|error| WebhookDispatchError::Database(error.to_string()))?;

    Ok(rows
        .into_iter()
        .map(
            |(id, target_url, operations, secret, role_id)| WebhookSubscription {
                id: id.to_string(),
                target_url,
                operations,
                secret,
                role_id,
            },
        )
        .collect())
}

pub fn record_requests_for_webhooks(
    batch: &RecordEventBatchInput,
    webhooks: &[WebhookSubscription],
) -> Vec<WebhookDeliveryRequest> {
    let matched: Vec<WebhookSubscription> =
        find_webhooks_matching_event_name(webhooks, &batch.name)
            .into_iter()
            .cloned()
            .collect();

    transform_event_batch_to_webhook_requests(batch, &matched)
}

pub fn metadata_requests_for_webhooks(
    batch: &MetadataEventBatchInput,
    webhooks: &[WebhookSubscription],
) -> Vec<WebhookDeliveryRequest> {
    let matched: Vec<WebhookSubscription> =
        find_webhooks_matching_metadata_event_name(webhooks, &batch.name)
            .into_iter()
            .cloned()
            .collect();

    transform_metadata_event_batch_to_webhook_requests(batch, &matched)
}

fn current_subscription<'a>(
    webhooks: &'a [WebhookSubscription],
    job: &QueuedWebhookJob,
) -> Option<&'a WebhookSubscription> {
    match &job.delivery {
        crate::webhook::dispatch::PreparedWebhookDelivery::Record(_) => {
            find_webhooks_matching_event_name(webhooks, &job.event_name)
        }
        crate::webhook::dispatch::PreparedWebhookDelivery::Metadata(_) => {
            find_webhooks_matching_metadata_event_name(webhooks, &job.event_name)
        }
    }
    .into_iter()
    .find(|webhook| webhook.id == job.webhook_id)
}

fn log_webhook_response(workspace_id: &str, outcome: &WebhookDeliveryOutcome) {
    let properties = build_webhook_response_event_properties(
        &outcome.url,
        &outcome.webhook_id,
        &outcome.event_name,
        outcome.success,
        outcome.status,
        outcome.event_log_error(),
    );

    if outcome.success {
        tracing::info!(
            workspace_id,
            event = WEBHOOK_RESPONSE_EVENT,
            properties = %properties,
            "webhook responded"
        );
    } else {
        tracing::warn!(
            workspace_id,
            event = WEBHOOK_RESPONSE_EVENT,
            properties = %properties,
            "webhook call failed"
        );
    }
}

pub struct WebhookDispatcher {
    pool: PgPool,
    redis: Client,
    queue: RedisWebhookQueue,
    http: Arc<reqwest::Client>,
    metadata_cache: Arc<WorkspaceFlatMapsCache>,
    permission_cache: Arc<PermissionCache>,
}

impl WebhookDispatcher {
    pub fn new(pool: PgPool, redis: Client) -> Self {
        Self::with_http_client(pool, redis, Arc::new(default_webhook_client()))
    }

    pub fn with_http_client(pool: PgPool, redis: Client, http: Arc<reqwest::Client>) -> Self {
        Self::with_caches(
            pool,
            redis,
            http,
            Arc::new(WorkspaceFlatMapsCache::new()),
            Arc::new(PermissionCache::new()),
        )
    }

    pub fn with_caches(
        pool: PgPool,
        redis: Client,
        http: Arc<reqwest::Client>,
        metadata_cache: Arc<WorkspaceFlatMapsCache>,
        permission_cache: Arc<PermissionCache>,
    ) -> Self {
        Self {
            pool,
            queue: RedisWebhookQueue::new(redis.clone()),
            redis,
            http,
            metadata_cache,
            permission_cache,
        }
    }

    pub async fn dispatch_record_events(
        &self,
        batch: &RecordEventBatchInput,
    ) -> Result<WebhookEnqueueCounts, WebhookDispatchError> {
        let webhooks = load_workspace_webhooks(&self.pool, &batch.workspace_id).await?;
        let matched = find_webhooks_matching_event_name(&webhooks, &batch.name)
            .into_iter()
            .cloned()
            .collect::<Vec<_>>();
        let role_ids = matched
            .iter()
            .filter_map(|webhook| webhook.role_id)
            .collect::<Vec<_>>();
        if role_ids.is_empty() {
            return Ok(WebhookEnqueueCounts::default());
        }
        let workspace_id = Uuid::parse_str(&batch.workspace_id)
            .map_err(|_| WebhookDispatchError::InvalidWorkspaceId(batch.workspace_id.clone()))?;
        let (schema, permissions) = crate::permissions::webhook_record_read_access(
            &self.pool,
            workspace_id,
            &role_ids,
            &self.metadata_cache,
            &self.permission_cache,
        )
        .await
        .map_err(|error| WebhookDispatchError::Database(error.message))?;
        let masks = permissions
            .into_iter()
            .filter_map(|(role_id, permissions)| {
                permissions.map(|permissions| {
                    (
                        role_id,
                        crate::events::record::RecordEventMask::from_records_permissions(
                            &permissions,
                        ),
                    )
                })
            })
            .collect::<std::collections::HashMap<_, _>>();
        let prepared = prepare_record_events_for_webhooks(batch, &matched, &masks, &schema);
        let admitted = self
            .admit_record_events(&batch.workspace_id, prepared)
            .await;

        self.queue
            .enqueue_many_admitted(&admitted)
            .await
            .map_err(|error| WebhookDispatchError::Queue(error.log_kind().to_string()))
    }

    async fn admit_record_events(
        &self,
        workspace_id: &str,
        events: Vec<crate::webhook::dispatch::PreparedRecordEvent>,
    ) -> Vec<crate::webhook::dispatch::PreparedRecordEvent> {
        if events.is_empty() {
            return events;
        }

        let admitted_count = self.admitted_event_count(workspace_id, events.len()).await;
        slice_admitted_events(events, admitted_count)
    }

    async fn run_worker(self: Arc<Self>) {
        loop {
            let mut connection = match self.queue.connection().await {
                Ok(connection) => connection,
                Err(error) => {
                    tracing::warn!(
                        error_kind = error.log_kind(),
                        "webhook delivery queue connection failed"
                    );
                    sleep(WEBHOOK_WORKER_RECONNECT_DELAY).await;
                    continue;
                }
            };

            loop {
                let lease_token = Uuid::new_v4().to_string();
                let claimed = match self
                    .queue
                    .claim_with_connection(
                        &mut connection,
                        unix_millis(),
                        WEBHOOK_QUEUE_LEASE_MS,
                        lease_token,
                    )
                    .await
                {
                    Ok(claimed) => claimed,
                    Err(error) => {
                        tracing::warn!(
                            error_kind = error.log_kind(),
                            "webhook delivery queue claim failed"
                        );
                        break;
                    }
                };
                let Some(claimed) = claimed else {
                    sleep(Duration::from_millis(WEBHOOK_QUEUE_POLL_INTERVAL_MS)).await;
                    continue;
                };

                if let Err(error) = self.process_claimed(&mut connection, &claimed).await {
                    tracing::warn!(
                        workspace_id = claimed.job.workspace_id.as_str(),
                        delivery_id = claimed.job.id.as_str(),
                        error_kind = error.log_kind(),
                        "webhook delivery queue update failed"
                    );
                    break;
                }
            }

            sleep(WEBHOOK_WORKER_RECONNECT_DELAY).await;
        }
    }

    async fn process_claimed(
        &self,
        connection: &mut MultiplexedConnection,
        claimed: &ClaimedWebhookJob,
    ) -> Result<(), WebhookQueueError> {
        if claimed.job.attempts >= WEBHOOK_MAX_ATTEMPTS {
            return self
                .queue
                .finish_with_connection(connection, claimed, "retry_exhausted")
                .await
                .map(|_| ());
        }

        let webhooks = match load_workspace_webhooks(&self.pool, &claimed.job.workspace_id).await {
            Ok(webhooks) => webhooks,
            Err(error) => {
                tracing::warn!(
                    workspace_id = claimed.job.workspace_id.as_str(),
                    delivery_id = claimed.job.id.as_str(),
                    error_kind = error.log_kind(),
                    "webhook subscription reload failed"
                );
                if matches!(error, WebhookDispatchError::InvalidWorkspaceId(_)) {
                    return self
                        .queue
                        .finish_with_connection(connection, claimed, "discarded")
                        .await
                        .map(|_| ());
                }
                return self.retry_claimed(connection, claimed).await;
            }
        };
        let Some(subscription) = current_subscription(&webhooks, &claimed.job) else {
            return self
                .queue
                .finish_with_connection(connection, claimed, "discarded")
                .await
                .map(|_| ());
        };

        if !claimed.job.rate_limit_admitted {
            let admission =
                match admit_webhook_event(connection, &claimed.job.workspace_id, 1).await {
                    Ok(admission) => admission,
                    Err(_) => {
                        tracing::error!(
                            workspace_id = claimed.job.workspace_id.as_str(),
                            error_kind = "redis",
                            "webhook speed bucket unavailable; allowing the delivery"
                        );
                        SpeedBucketOutcome {
                            admitted_count: 1,
                            exhausted_bucket_position: 0,
                            retry_after_ms: 0,
                        }
                    }
                };
            if admission.admitted_count == 0 {
                let delay = admission.retry_after_ms.max(WEBHOOK_QUEUE_POLL_INTERVAL_MS);
                self.queue
                    .release_with_connection(connection, claimed, unix_millis(), delay, false)
                    .await?;
                return Ok(());
            }
        }

        let request = claimed
            .job
            .delivery
            .request_for_subscription(subscription, &claimed.job.id);
        let outcome = call_webhook(&self.http, &request).await;
        log_webhook_response(&claimed.job.workspace_id, &outcome);

        if outcome.success {
            return self
                .queue
                .finish_with_connection(connection, claimed, "delivered")
                .await
                .map(|_| ());
        }
        if outcome.ssrf_blocked {
            return self
                .queue
                .finish_with_connection(connection, claimed, "ssrf_blocked")
                .await
                .map(|_| ());
        }
        self.queue
            .finish_with_connection(connection, claimed, "rejected")
            .await
            .map(|_| ())
    }

    async fn retry_claimed(
        &self,
        connection: &mut MultiplexedConnection,
        claimed: &ClaimedWebhookJob,
    ) -> Result<(), WebhookQueueError> {
        if !webhook_attempt_has_retry(claimed.job.attempts) {
            return self
                .queue
                .finish_with_connection(connection, claimed, "retry_exhausted")
                .await
                .map(|_| ());
        }

        let failed_attempts = claimed.job.attempts.saturating_add(1);
        self.queue
            .release_with_connection(
                connection,
                claimed,
                unix_millis(),
                webhook_retry_delay_ms(failed_attempts),
                true,
            )
            .await
            .map(|_| ())
    }

    pub async fn dispatch_metadata_events(
        &self,
        batch: &MetadataEventBatchInput,
    ) -> Result<WebhookEnqueueCounts, WebhookDispatchError> {
        let webhooks = load_workspace_webhooks(&self.pool, &batch.workspace_id).await?;
        let matched = find_webhooks_matching_metadata_event_name(&webhooks, &batch.name)
            .into_iter()
            .cloned()
            .collect::<Vec<_>>();
        let prepared = prepare_metadata_events(batch, &matched);
        let admitted = self.admit_events(&batch.workspace_id, prepared).await;

        self.queue
            .enqueue_metadata_many(&admitted)
            .await
            .map_err(|error| WebhookDispatchError::Queue(error.log_kind().to_string()))
    }

    async fn admit_events<T>(&self, workspace_id: &str, events: Vec<T>) -> Vec<T> {
        if events.is_empty() {
            return events;
        }

        let admitted_count = self.admitted_event_count(workspace_id, events.len()).await;
        slice_admitted_events(events, admitted_count)
    }

    async fn admitted_event_count(&self, workspace_id: &str, requested: usize) -> u64 {
        let requested = requested as u64;
        match self.consume_tokens(workspace_id, requested).await {
            Ok(admitted_count) => {
                if admitted_count < requested {
                    tracing::warn!(
                        "{}",
                        throttled_webhook_calls_message(
                            workspace_id,
                            requested - admitted_count,
                            WEBHOOK_CALL_RATE_LIMITING_LIMIT,
                            WEBHOOK_CALL_RATE_LIMITING_TTL_IN_MS,
                        )
                    );
                }
                admitted_count
            }
            Err(error) => {
                tracing::error!(
                    workspace_id,
                    %error,
                    "the webhook speed bucket is unavailable; dropping the batch"
                );
                0
            }
        }
    }

    async fn consume_tokens(
        &self,
        workspace_id: &str,
        requested: u64,
    ) -> Result<u64, redis::RedisError> {
        let mut connection = self.redis.get_multiplexed_async_connection().await?;

        admit_webhook_event_count(&mut connection, workspace_id, requested).await
    }
}

static WEBHOOK_DISPATCHER: OnceLock<Arc<WebhookDispatcher>> = OnceLock::new();

pub fn install(
    pool: PgPool,
    redis: Client,
    metadata_cache: Arc<WorkspaceFlatMapsCache>,
    permission_cache: Arc<PermissionCache>,
    consume: bool,
) -> bool {
    if tokio::runtime::Handle::try_current().is_err() {
        return false;
    }

    let dispatcher = Arc::new(WebhookDispatcher::with_caches(
        pool,
        redis,
        Arc::new(default_webhook_client()),
        metadata_cache,
        permission_cache,
    ));
    if WEBHOOK_DISPATCHER.set(Arc::clone(&dispatcher)).is_err() {
        return false;
    }

    if consume {
        for _ in 0..WEBHOOK_DELIVERY_WORKER_COUNT {
            let worker = Arc::clone(&dispatcher);
            tokio::spawn(async move { worker.run_worker().await });
        }
    }

    true
}

pub fn dispatcher() -> Option<&'static WebhookDispatcher> {
    WEBHOOK_DISPATCHER.get().map(Arc::as_ref)
}

pub fn is_installed() -> bool {
    WEBHOOK_DISPATCHER.get().is_some()
}

pub fn spawn_record_event_batch(
    workspace_id: &str,
    object_metadata_id: &str,
    object_metadata_name_singular: &str,
    action: &str,
    events: Vec<serde_json::Value>,
) -> bool {
    spawn_record_event_delivery(RecordEventBatchInput {
        name: format!("{object_metadata_name_singular}.{action}"),
        workspace_id: workspace_id.to_string(),
        object_metadata_id: object_metadata_id.to_string(),
        object_metadata_name_singular: object_metadata_name_singular.to_string(),
        events,
    })
}

pub fn spawn_record_event_delivery(batch: RecordEventBatchInput) -> bool {
    if !is_installed() {
        return false;
    }

    if tokio::runtime::Handle::try_current().is_err() {
        return false;
    }

    tokio::spawn(async move {
        if enqueue_record_event_batch(&batch).await {
            return;
        }
        let Some(dispatcher) = dispatcher() else {
            tracing::error!(
                workspace_id = batch.workspace_id.as_str(),
                "no webhook dispatcher is installed, dropping the batch"
            );

            return;
        };
        if let Err(error) = dispatcher.dispatch_record_events(&batch).await {
            tracing::error!(
                workspace_id = batch.workspace_id.as_str(),
                error_kind = error.log_kind(),
                "enqueueing the webhook batch failed, dropping the batch"
            );
        }
    });

    true
}

pub fn spawn_metadata_event_delivery(batch: MetadataEventBatchInput) -> bool {
    if !is_installed() {
        return false;
    }

    if tokio::runtime::Handle::try_current().is_err() {
        return false;
    }

    tokio::spawn(async move {
        if enqueue_metadata_event_batch(&batch).await {
            return;
        }
        let Some(dispatcher) = dispatcher() else {
            tracing::error!(
                workspace_id = batch.workspace_id.as_str(),
                "no webhook dispatcher is installed, dropping the metadata batch"
            );

            return;
        };
        if let Err(error) = dispatcher.dispatch_metadata_events(&batch).await {
            tracing::error!(
                workspace_id = batch.workspace_id.as_str(),
                error_kind = error.log_kind(),
                "enqueueing the metadata webhook batch failed, dropping the batch"
            );
        }
    });

    true
}

pub async fn enqueue_record_event_batch(batch: &RecordEventBatchInput) -> bool {
    enqueue_batch_job(DURABLE_RECORD_BATCH_JOB, batch).await
}

pub async fn enqueue_metadata_event_batch(batch: &MetadataEventBatchInput) -> bool {
    enqueue_batch_job(DURABLE_METADATA_BATCH_JOB, batch).await
}

async fn enqueue_batch_job(job_name: &str, batch: &impl Serialize) -> bool {
    let Ok(payload) = serde_json::to_value(batch) else {
        tracing::error!(job = job_name, "serialising the webhook batch job failed");

        return false;
    };
    let input = JobInput::new(Queue::Webhook, job_name, &payload).with_options(
        JobOptions::default().with_retry(DURABLE_BATCH_RETRY_LIMIT, Some(DURABLE_BATCH_BACKOFF)),
    );

    crate::queue::try_enqueue_job(&input).await
}

pub async fn register_durable(worker: &Arc<QueueWorker>) -> bool {
    let Some(dispatcher) = dispatcher() else {
        return false;
    };

    worker
        .register(
            Queue::Webhook,
            DURABLE_RECORD_BATCH_JOB,
            move |job: ClaimedJob, _pool: PgPool| async move {
                let batch = serde_json::from_value::<RecordEventBatchInput>(job.row.payload)
                    .map_err(|_| "the queued webhook record batch is not readable".to_string())?;

                dispatcher
                    .dispatch_record_events(&batch)
                    .await
                    .map_err(|error| error.to_string())?;

                Ok(JobOutcome::Finished { return_value: None })
            },
        )
        .await;

    worker
        .register(
            Queue::Webhook,
            DURABLE_METADATA_BATCH_JOB,
            move |job: ClaimedJob, _pool: PgPool| async move {
                let batch = serde_json::from_value::<MetadataEventBatchInput>(job.row.payload)
                    .map_err(|_| "the queued webhook metadata batch is not readable".to_string())?;

                dispatcher
                    .dispatch_metadata_events(&batch)
                    .await
                    .map_err(|error| error.to_string())?;

                Ok(JobOutcome::Finished { return_value: None })
            },
        )
        .await;

    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::webhook::dispatch::prepare_record_events;
    use serde_json::json;
    use sqlx::postgres::PgPoolOptions;
    use tokio::io::{AsyncReadExt as _, AsyncWriteExt as _};
    use tokio::net::TcpListener;

    fn subscription(id: &str, operations: &[&str]) -> WebhookSubscription {
        WebhookSubscription {
            id: id.to_string(),
            target_url: format!("https://{id}.target.test/hooks"),
            operations: operations
                .iter()
                .map(|operation| operation.to_string())
                .collect(),
            secret: format!("secret-{id}"),
            role_id: Some(uuid::Uuid::new_v4()),
        }
    }

    fn record_batch(events: Vec<serde_json::Value>) -> RecordEventBatchInput {
        RecordEventBatchInput {
            name: "person.updated".to_string(),
            workspace_id: "11111111-1111-1111-1111-111111111111".to_string(),
            object_metadata_id: "22222222-2222-2222-2222-222222222222".to_string(),
            object_metadata_name_singular: "person".to_string(),
            events,
        }
    }

    fn test_redis() -> Option<Client> {
        let url = crate::test_support::test_redis_url()?;
        Some(Client::open(url).expect("opening the isolated test Redis client"))
    }

    fn isolated_queue_client(database: u8) -> Option<Client> {
        let url = crate::test_support::test_redis_url()?;
        let scheme_end = url.find("://")? + 3;
        let authority_end = url[scheme_end..]
            .find('/')
            .map_or(url.len(), |index| scheme_end + index);
        Some(
            Client::open(format!("{}/{}", &url[..authority_end], database))
                .expect("opening the isolated webhook queue client"),
        )
    }

    async fn deferred_due_score(
        connection: &mut MultiplexedConnection,
        job_id: &str,
    ) -> Option<f64> {
        let score: Option<String> = redis::cmd("ZSCORE")
            .arg(format!(
                "{}:due",
                crate::webhook::queue::WEBHOOK_QUEUE_PREFIX
            ))
            .arg(job_id)
            .query_async(connection)
            .await
            .expect("reading the deferred webhook due score");
        score.and_then(|value| value.parse::<f64>().ok())
    }

    async fn spend_webhook_budget(connection: &mut MultiplexedConnection, workspace_id: &Uuid) {
        let spent = admit_webhook_event(
            connection,
            &workspace_id.to_string(),
            WEBHOOK_CALL_RATE_LIMITING_LIMIT,
        )
        .await
        .expect("spending the fixture workspace budget");
        assert_eq!(spent.admitted_count, WEBHOOK_CALL_RATE_LIMITING_LIMIT);
    }

    async fn insert_webhook_fixture(pool: &PgPool, target_url: &str) -> (Uuid, Uuid) {
        let workspace_id = Uuid::new_v4();
        let application_id = Uuid::new_v4();
        let webhook_id = Uuid::new_v4();
        let schema_name = nudge_core::ids::workspace_schema_name(&workspace_id);
        let mut transaction = pool.begin().await.expect("beginning webhook fixture");

        sqlx::query("SET CONSTRAINTS ALL DEFERRED")
            .execute(&mut *transaction)
            .await
            .expect("deferring fixture foreign keys");
        sqlx::query(
            "INSERT INTO core.workspace \
             (id, \"displayName\", \"inviteHash\", \"activationStatus\", subdomain, \
              \"workspaceCustomApplicationId\", \"isPasswordAuthEnabled\", \"databaseSchema\") \
             VALUES ($1, 'Webhook Process Test', $2, 'PENDING_CREATION', $3, $4, true, $5)",
        )
        .bind(workspace_id)
        .bind(Uuid::new_v4())
        .bind(format!("webhook-{}", Uuid::new_v4().simple()))
        .bind(application_id)
        .bind(&schema_name)
        .execute(&mut *transaction)
        .await
        .expect("inserting webhook test workspace");
        sqlx::query(
            "INSERT INTO core.application \
             (id, \"universalIdentifier\", name, \"sourceType\", state, \"sourcePath\", \"workspaceId\") \
             VALUES ($1, $2, 'Webhook Process Test', 'LOCAL', 'INSTALLED', '', $3)",
        )
        .bind(application_id)
        .bind(Uuid::new_v4())
        .bind(workspace_id)
        .execute(&mut *transaction)
        .await
        .expect("inserting webhook test application");
        sqlx::query(
            "INSERT INTO core.webhook \
             (id, \"targetUrl\", operations, secret, \"workspaceId\", \"applicationId\", \"universalIdentifier\") \
             VALUES ($1, $2, $3, $4, $5, $6, $7)",
        )
        .bind(webhook_id)
        .bind(target_url)
        .bind(vec!["person.updated"])
        .bind("process-claimed-regression-secret")
        .bind(workspace_id)
        .bind(application_id)
        .bind(webhook_id)
        .execute(&mut *transaction)
        .await
        .expect("inserting webhook test subscription");
        transaction
            .commit()
            .await
            .expect("committing webhook fixture");

        (workspace_id, webhook_id)
    }

    fn prepared_record_event(
        workspace_id: Uuid,
        webhook_id: Uuid,
    ) -> crate::webhook::dispatch::PreparedRecordEvent {
        let subscription = WebhookSubscription {
            id: webhook_id.to_string(),
            target_url: String::new(),
            operations: vec!["person.updated".to_string()],
            secret: String::new(),
            role_id: Some(uuid::Uuid::new_v4()),
        };
        let mut batch = record_batch(vec![json!({
            "eventId": Uuid::new_v4().to_string(),
            "recordId": "record-1",
            "properties": { "after": { "id": "record-1", "name": "Ada" } }
        })]);
        batch.workspace_id = workspace_id.to_string();

        prepare_record_events(&batch, &[subscription])
            .pop()
            .expect("preparing webhook test delivery")
    }

    async fn finish_receipt(
        connection: &mut MultiplexedConnection,
        job_id: &str,
    ) -> Option<String> {
        redis::cmd("GET")
            .arg(format!(
                "{}:receipt:{job_id}",
                crate::webhook::queue::WEBHOOK_QUEUE_PREFIX
            ))
            .query_async(connection)
            .await
            .expect("reading webhook test receipt")
    }

    #[tokio::test]
    async fn process_claimed_finishes_receiver_http_failure_without_retry() {
        let Some(redis) = test_redis() else {
            return;
        };
        let Ok(database_url) = std::env::var("NUDGE_TEST_DATABASE_URL") else {
            return;
        };
        crate::workspace_migrations::ddl::test_support::migrate_core(&database_url)
            .await
            .expect("running isolated core migrations");
        let pool = PgPoolOptions::new()
            .max_connections(4)
            .connect(&database_url)
            .await
            .expect("connecting to isolated webhook test database");
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        let received = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let request_count = Arc::clone(&received);
        let receiver = tokio::spawn(async move {
            let (mut socket, _) = listener.accept().await.unwrap();
            let mut request = Vec::new();
            let mut buffer = [0_u8; 4096];
            while let Ok(read) = socket.read(&mut buffer).await {
                if read == 0 {
                    break;
                }
                request.extend_from_slice(&buffer[..read]);
                if request.windows(4).any(|window| window == b"\r\n\r\n") {
                    request_count.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                    socket
                        .write_all(
                            b"HTTP/1.1 500 Internal Server Error\r\nContent-Length: 0\r\n\r\n",
                        )
                        .await
                        .unwrap();
                    break;
                }
            }
        });
        let (workspace_id, webhook_id) =
            insert_webhook_fixture(&pool, &format!("http://{address}/hook")).await;
        let event = prepared_record_event(workspace_id, webhook_id);
        let dispatcher = WebhookDispatcher::new(pool, redis.clone());
        let mut connection = dispatcher.queue.connection().await.unwrap();
        drain_webhook_queue(&dispatcher, &mut connection, "receiver-http-failure").await;
        dispatcher
            .queue
            .enqueue_many_with_connection(
                &mut connection,
                std::slice::from_ref(&event),
                unix_millis(),
            )
            .await
            .unwrap();
        let claimed = dispatcher
            .queue
            .claim_with_connection(
                &mut connection,
                unix_millis(),
                WEBHOOK_QUEUE_LEASE_MS,
                "receiver-http-failure".to_string(),
            )
            .await
            .unwrap()
            .expect("claiming receiver test delivery");

        dispatcher
            .process_claimed(&mut connection, &claimed)
            .await
            .expect("finishing failed receiver delivery");
        receiver.await.unwrap();

        assert_eq!(received.load(std::sync::atomic::Ordering::SeqCst), 1);
        assert_eq!(
            finish_receipt(&mut connection, &claimed.job.id)
                .await
                .as_deref(),
            Some("rejected")
        );
        assert!(dispatcher
            .queue
            .claim_with_connection(
                &mut connection,
                unix_millis().saturating_add(crate::webhook::queue::WEBHOOK_RETRY_MAX_DELAY_MS),
                WEBHOOK_QUEUE_LEASE_MS,
                "receiver-http-retry-check".to_string(),
            )
            .await
            .unwrap()
            .is_none());
    }

    #[tokio::test]
    async fn process_claimed_retries_subscription_reload_failures_only_to_the_queue_limit() {
        let Some(redis) = test_redis() else {
            return;
        };
        let pool = PgPoolOptions::new()
            .acquire_timeout(Duration::from_secs(2))
            .connect_lazy("postgresql://nudge-test@127.0.0.1:55432/nudge_test?connect_timeout=1")
            .expect("constructing an unavailable database pool");
        let workspace_id = Uuid::new_v4();
        let webhook_id = Uuid::new_v4();
        let event = prepared_record_event(workspace_id, webhook_id);
        let dispatcher = WebhookDispatcher::new(pool, redis);
        let mut connection = dispatcher.queue.connection().await.unwrap();
        dispatcher
            .queue
            .enqueue_many_with_connection(&mut connection, std::slice::from_ref(&event), 0)
            .await
            .unwrap();

        for attempt in 0..WEBHOOK_MAX_ATTEMPTS {
            let claimed = dispatcher
                .queue
                .claim_with_connection(
                    &mut connection,
                    0,
                    WEBHOOK_QUEUE_LEASE_MS,
                    format!("subscription-reload-{attempt}"),
                )
                .await
                .unwrap()
                .expect("claiming processing-failure delivery");
            assert_eq!(claimed.job.attempts, attempt);
            dispatcher
                .process_claimed(&mut connection, &claimed)
                .await
                .expect("processing reload failure");

            if attempt + 1 < WEBHOOK_MAX_ATTEMPTS {
                let attempts: u32 = redis::cmd("HGET")
                    .arg(format!(
                        "{}:attempts",
                        crate::webhook::queue::WEBHOOK_QUEUE_PREFIX
                    ))
                    .arg(&claimed.job.id)
                    .query_async(&mut connection)
                    .await
                    .expect("reading bounded retry attempt count");
                assert_eq!(attempts, attempt + 1);
                redis::cmd("ZADD")
                    .arg(format!(
                        "{}:due",
                        crate::webhook::queue::WEBHOOK_QUEUE_PREFIX
                    ))
                    .arg(0)
                    .arg(&claimed.job.id)
                    .query_async::<()>(&mut connection)
                    .await
                    .expect("advancing isolated retry due time");
            } else {
                assert_eq!(
                    finish_receipt(&mut connection, &claimed.job.id)
                        .await
                        .as_deref(),
                    Some("retry_exhausted")
                );
            }
        }
    }

    #[test]
    fn only_subscribed_operations_produce_requests() {
        let webhooks = vec![
            subscription("wildcard", &["*.*"]),
            subscription("other", &["company.created"]),
        ];
        let requests = record_requests_for_webhooks(
            &record_batch(vec![json!({ "properties": { "after": { "id": "1" } } })]),
            &webhooks,
        );

        assert_eq!(requests.len(), 1);
        assert_eq!(requests[0].webhook_id, "wildcard");
        assert_eq!(requests[0].event_name, "person.updated");
        assert_eq!(requests[0].secret.as_deref(), Some("secret-wildcard"));
        assert!(!requests[0].payload_json.contains("secret-wildcard"));
        assert!(requests[0].payload_json.contains("\"objectMetadata\""));
    }

    #[test]
    fn record_operations_filter_targets_for_created_updated_and_deleted() {
        let webhooks = vec![
            subscription("created", &["person.created"]),
            subscription("updated", &["person.updated"]),
            subscription("deleted", &["person.deleted"]),
            subscription("person-any", &["person.*"]),
            subscription("all", &["*.*"]),
            subscription("other", &["company.*"]),
        ];

        for (action, expected) in [
            ("created", vec!["created", "person-any", "all"]),
            ("updated", vec!["updated", "person-any", "all"]),
            ("deleted", vec!["deleted", "person-any", "all"]),
        ] {
            let mut batch = record_batch(vec![json!({ "properties": { "after": { "id": "1" } } })]);
            batch.name = format!("person.{action}");
            let matched = record_requests_for_webhooks(&batch, &webhooks)
                .into_iter()
                .map(|request| request.webhook_id)
                .collect::<Vec<_>>();

            assert_eq!(matched, expected);
        }
    }

    #[test]
    fn delivery_revalidation_rejects_missing_or_unsubscribed_webhooks() {
        let batch = record_batch(vec![json!({ "properties": { "after": { "id": "1" } } })]);
        let prepared = prepare_record_events(&batch, &[subscription("target", &["person.*"])])
            .pop()
            .unwrap();
        let job = QueuedWebhookJob {
            id: prepared.delivery_id,
            workspace_id: prepared.workspace_id,
            webhook_id: prepared.webhook_id,
            event_name: prepared.event_name,
            delivery: crate::webhook::dispatch::PreparedWebhookDelivery::Record(prepared.delivery),
            rate_limit_admitted: true,
            attempts: 0,
            state: crate::webhook::queue::QueuedWebhookState::Pending,
            lease_token: None,
            lease_until: None,
        };

        assert!(current_subscription(&[], &job).is_none());
        assert!(current_subscription(&[subscription("other", &["person.*"])], &job).is_none());
        assert!(
            current_subscription(&[subscription("target", &["person.created"])], &job).is_none()
        );

        let mut current = subscription("target", &["person.*"]);
        current.target_url = "https://new-target.test/hook".to_string();
        current.secret = "new-secret".to_string();
        let webhooks = [current];
        let selected = current_subscription(&webhooks, &job).unwrap();
        let request = job.delivery.request_for_subscription(selected, &job.id);

        assert_eq!(request.target_url, "https://new-target.test/hook");
        assert_eq!(request.secret.as_deref(), Some("new-secret"));
        assert!(!request.payload_json.contains("new-secret"));
    }

    #[test]
    fn one_request_is_built_per_matched_webhook_and_event() {
        let webhooks = vec![
            subscription("first", &["person.*"]),
            subscription("second", &["*.updated"]),
        ];
        let batch = record_batch(vec![
            json!({ "properties": { "after": { "id": "1" } } }),
            json!({ "properties": { "before": { "id": "2" }, "after": null } }),
        ]);
        let requests = record_requests_for_webhooks(&batch, &webhooks);

        assert_eq!(requests.len(), 4);
        assert_eq!(
            requests
                .iter()
                .map(|request| request.webhook_id.as_str())
                .collect::<Vec<&str>>()
                .join(","),
            "first,first,second,second"
        );
    }

    #[test]
    fn empty_event_batches_produce_no_requests() {
        let webhooks = vec![subscription("wildcard", &["*.*"])];

        assert!(record_requests_for_webhooks(&record_batch(Vec::new()), &webhooks).is_empty());

        let metadata_batch = MetadataEventBatchInput {
            name: "metadata.view.updated".to_string(),
            workspace_id: "11111111-1111-1111-1111-111111111111".to_string(),
            user_id: Some("33333333-3333-3333-3333-333333333333".to_string()),
            api_key_id: None,
            events: Vec::new(),
        };

        assert!(metadata_requests_for_webhooks(&metadata_batch, &webhooks).is_empty());
    }

    #[test]
    fn metadata_batches_match_the_metadata_operations() {
        let webhooks = vec![
            subscription("metadata-any", &["metadata.*.*"]),
            subscription("metadata-view", &["metadata.view.updated"]),
            subscription("record-only", &["*.*"]),
            subscription("unrelated", &["metadata.workflow.created"]),
        ];
        let batch = MetadataEventBatchInput {
            name: "metadata.view.updated".to_string(),
            workspace_id: "11111111-1111-1111-1111-111111111111".to_string(),
            user_id: None,
            api_key_id: Some("44444444-4444-4444-4444-444444444444".to_string()),
            events: vec![json!({ "type": "updated", "properties": { "after": {} } })],
        };
        let requests = metadata_requests_for_webhooks(&batch, &webhooks);
        let matched: Vec<&str> = requests
            .iter()
            .map(|request| request.webhook_id.as_str())
            .collect();

        assert_eq!(
            matched,
            vec!["metadata-any", "metadata-view", "record-only"]
        );
        assert!(requests[0]
            .payload_json
            .contains("\"apiKeyId\":\"44444444-4444-4444-4444-444444444444\""));
    }

    #[test]
    fn throttled_calls_reuse_the_upstream_warning() {
        assert_eq!(
            throttled_webhook_calls_message(
                "workspace-1",
                3,
                WEBHOOK_CALL_RATE_LIMITING_LIMIT,
                WEBHOOK_CALL_RATE_LIMITING_TTL_IN_MS,
            ),
            "Dropped 3 webhook calls for workspace workspace-1, which exceeded 60 webhook calls per 60s"
        );
    }

    #[tokio::test]
    async fn unknown_workspace_ids_are_rejected_before_touching_the_pool() {
        let pool = PgPool::connect_lazy("postgresql://nudge-test@127.0.0.1:55432/nudge_test")
            .expect("a lazy pool never connects");
        let error = load_workspace_webhooks(&pool, "not-a-uuid")
            .await
            .expect_err("the workspace id must be a uuid");

        assert_eq!(
            error,
            WebhookDispatchError::InvalidWorkspaceId("not-a-uuid".to_string())
        );
        assert_eq!(
            error.to_string(),
            "INVALID_WORKSPACE_ID: not-a-uuid is not a workspace id"
        );
    }

    #[tokio::test]
    async fn an_unavailable_bucket_drops_the_webhook_batch() {
        let pool = PgPool::connect_lazy("postgresql://nudge-test@127.0.0.1:55432/nudge_test")
            .expect("a lazy pool never connects");
        let redis = Client::open("redis://127.0.0.1:56379/0").expect("the test url is parseable");
        let dispatcher = WebhookDispatcher::new(pool, redis);
        let events: Vec<crate::webhook::dispatch::PreparedRecordEvent> = (0..3)
            .map(|index| {
                let webhook_id = Uuid::new_v4();
                let mut batch = record_batch(vec![json!({
                    "eventId": Uuid::new_v4().to_string(),
                    "properties": { "after": { "id": index.to_string() } }
                })]);
                batch.workspace_id = format!("22222222-2222-2222-2222-{index:012}");
                prepare_record_events(
                    &batch,
                    &[WebhookSubscription {
                        id: webhook_id.to_string(),
                        target_url: String::new(),
                        operations: vec!["person.updated".to_string()],
                        secret: String::new(),
                        role_id: None,
                    }],
                )
                .pop()
                .expect("preparing the unavailable bucket event")
            })
            .collect();
        let admitted = dispatcher
            .admit_events("11111111-1111-1111-1111-111111111111", events)
            .await;

        assert!(admitted.is_empty());
    }

    async fn drain_webhook_queue(
        dispatcher: &WebhookDispatcher,
        connection: &mut MultiplexedConnection,
        lease_token: &str,
    ) {
        while let Some(claimed) = dispatcher
            .queue
            .claim_with_connection(
                connection,
                unix_millis(),
                WEBHOOK_QUEUE_LEASE_MS,
                format!("{lease_token}-drain"),
            )
            .await
            .expect("draining the webhook queue")
        {
            dispatcher
                .queue
                .finish_with_connection(connection, &claimed, "discarded")
                .await
                .expect("discarding the stale webhook job");
        }
    }

    #[tokio::test]
    async fn a_record_webhook_burst_is_metered_and_dropped_at_enqueue() {
        let Some(redis) = test_redis() else {
            return;
        };
        let pool = PgPool::connect_lazy("postgresql://nudge-test@127.0.0.1:55432/nudge_test")
            .expect("a lazy pool never connects");
        let workspace_id = Uuid::new_v4().to_string();
        let dispatcher = WebhookDispatcher::new(pool, redis);
        let mut connection = dispatcher
            .queue
            .connection()
            .await
            .expect("queue connection");
        drain_webhook_queue(&dispatcher, &mut connection, "burst").await;

        let burst = |workspace: &str| -> Vec<crate::webhook::dispatch::PreparedRecordEvent> {
            let webhook_id = Uuid::new_v4();
            (0..WEBHOOK_CALL_RATE_LIMITING_LIMIT + 10)
                .map(|index| {
                    let mut batch = record_batch(vec![json!({
                        "eventId": Uuid::new_v4().to_string(),
                        "properties": { "after": { "id": index.to_string() } }
                    })]);
                    batch.workspace_id = workspace.to_string();
                    prepare_record_events(
                        &batch,
                        &[WebhookSubscription {
                            id: webhook_id.to_string(),
                            target_url: String::new(),
                            operations: vec!["person.updated".to_string()],
                            secret: String::new(),
                            role_id: None,
                        }],
                    )
                    .pop()
                    .expect("preparing the burst event")
                })
                .collect::<Vec<_>>()
        };

        let admitted = dispatcher
            .admit_events(&workspace_id, burst(&workspace_id))
            .await;
        assert_eq!(admitted.len() as u64, WEBHOOK_CALL_RATE_LIMITING_LIMIT);

        let counts = dispatcher
            .queue
            .enqueue_many_with_connection(&mut connection, &admitted, unix_millis())
            .await
            .expect("enqueueing the admitted burst");
        assert_eq!(counts.enqueued, WEBHOOK_CALL_RATE_LIMITING_LIMIT as usize);

        let queued = dispatcher
            .queue
            .claim_with_connection(
                &mut connection,
                unix_millis(),
                WEBHOOK_QUEUE_LEASE_MS,
                "burst-first".to_string(),
            )
            .await
            .expect("claiming the burst queue")
            .expect("the admitted burst is queued");
        assert_eq!(queued.job.workspace_id, workspace_id);
        assert!(dispatcher
            .queue
            .finish_with_connection(&mut connection, &queued, "discarded")
            .await
            .expect("finishing the workspace assertion claim"));

        let refused = dispatcher
            .admit_events(&workspace_id, burst(&workspace_id))
            .await;
        assert!(refused.is_empty());
        drain_webhook_queue(&dispatcher, &mut connection, "burst").await;
    }

    #[tokio::test]
    async fn an_exhausted_bucket_still_delivers_the_admitted_events_through_the_worker() {
        let Some(redis) = test_redis() else {
            return;
        };
        let Ok(database_url) = std::env::var("NUDGE_TEST_DATABASE_URL") else {
            return;
        };
        crate::workspace_migrations::ddl::test_support::migrate_core(&database_url)
            .await
            .expect("running isolated core migrations");
        let pool = PgPoolOptions::new()
            .max_connections(4)
            .connect(&database_url)
            .await
            .expect("connecting to isolated webhook test database");
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        let received = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let request_count = Arc::clone(&received);
        let receiver = tokio::spawn(async move {
            while request_count.load(std::sync::atomic::Ordering::SeqCst)
                < WEBHOOK_CALL_RATE_LIMITING_LIMIT as usize
            {
                let Ok(accepted) =
                    tokio::time::timeout(Duration::from_secs(30), listener.accept()).await
                else {
                    break;
                };
                let Ok((mut socket, _)) = accepted else {
                    break;
                };
                let mut request = Vec::new();
                let mut buffer = [0_u8; 4096];
                while let Ok(read) = socket.read(&mut buffer).await {
                    if read == 0 {
                        break;
                    }
                    request.extend_from_slice(&buffer[..read]);
                    if request.windows(4).any(|window| window == b"\r\n\r\n") {
                        request_count.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                        socket
                            .write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 0\r\n\r\n")
                            .await
                            .unwrap();
                        break;
                    }
                }
            }
        });
        let seeded = crate::query::runner::test_support::seeded_workspace(&database_url)
            .await
            .expect("seeding the exhausted bucket workspace");
        let workspace_id = seeded.workspace_id;
        let application_id: Uuid = sqlx::query_scalar(
            "SELECT \"workspaceCustomApplicationId\" FROM core.workspace WHERE id = $1",
        )
        .bind(workspace_id)
        .fetch_one(&pool)
        .await
        .expect("loading the seeded workspace application");
        let webhook_id = Uuid::new_v4();
        sqlx::query(
            "INSERT INTO core.webhook \
             (id, \"targetUrl\", operations, secret, \"workspaceId\", \"applicationId\", \"universalIdentifier\") \
             VALUES ($1, $2, $3, $4, $5, $6, $7)",
        )
        .bind(webhook_id)
        .bind(format!("http://{address}/hook"))
        .bind(vec!["company.*"])
        .bind("exhausted-bucket-secret")
        .bind(workspace_id)
        .bind(application_id)
        .bind(webhook_id)
        .execute(&pool)
        .await
        .expect("inserting the exhausted bucket webhook");
        let role_id = Uuid::new_v4();
        sqlx::query(
            "INSERT INTO core.role \
             (id, \"universalIdentifier\", label, \"applicationId\", \"workspaceId\", \"canReadAllObjectRecords\") \
             VALUES ($1, $2, 'Exhausted Bucket Role', $3, $4, true)",
        )
        .bind(role_id)
        .bind(Uuid::new_v4())
        .bind(application_id)
        .bind(workspace_id)
        .execute(&pool)
        .await
        .expect("inserting the exhausted bucket webhook role");
        sqlx::query(
            "INSERT INTO core.\"roleTarget\" \
             (\"workspaceId\", \"roleId\", \"webhookId\", \"universalIdentifier\", \"applicationId\") \
             VALUES ($1, $2, $3, $4, $5)",
        )
        .bind(workspace_id)
        .bind(role_id)
        .bind(webhook_id)
        .bind(Uuid::new_v4())
        .bind(application_id)
        .execute(&pool)
        .await
        .expect("binding the exhausted bucket webhook role");
        let company_metadata_id: Uuid = sqlx::query_scalar(
            "SELECT id FROM core.\"objectMetadata\" \
             WHERE \"workspaceId\" = $1 AND \"nameSingular\" = 'company'",
        )
        .bind(workspace_id)
        .fetch_one(&pool)
        .await
        .expect("loading the seeded company metadata");
        let dispatcher = WebhookDispatcher::new(pool.clone(), redis);
        let mut connection = dispatcher.queue.connection().await.unwrap();
        drain_webhook_queue(&dispatcher, &mut connection, "exhausted-bucket").await;
        let mut batch = record_batch(
            (0..WEBHOOK_CALL_RATE_LIMITING_LIMIT + 10)
                .map(|index| {
                    json!({
                        "eventId": Uuid::new_v4().to_string(),
                        "recordId": index.to_string(),
                        "properties": { "after": { "id": index.to_string() } }
                    })
                })
                .collect::<Vec<_>>(),
        );
        batch.name = "company.created".to_string();
        batch.object_metadata_id = company_metadata_id.to_string();
        batch.object_metadata_name_singular = "company".to_string();
        batch.workspace_id = workspace_id.to_string();
        let counts = dispatcher
            .dispatch_record_events(&batch)
            .await
            .expect("dispatching the burst");
        assert_eq!(counts.enqueued, WEBHOOK_CALL_RATE_LIMITING_LIMIT as usize);

        let mut delivered_jobs = Vec::new();
        while let Some(claimed) = dispatcher
            .queue
            .claim_with_connection(
                &mut connection,
                unix_millis(),
                WEBHOOK_QUEUE_LEASE_MS,
                "exhausted-bucket-worker".to_string(),
            )
            .await
            .expect("claiming the exhausted bucket queue")
        {
            dispatcher
                .process_claimed(&mut connection, &claimed)
                .await
                .expect("delivering the claimed webhook");
            delivered_jobs.push(claimed.job.id);
        }

        receiver.await.unwrap();
        assert_eq!(
            delivered_jobs.len() as u64,
            WEBHOOK_CALL_RATE_LIMITING_LIMIT
        );
        for job_id in &delivered_jobs {
            assert_eq!(
                finish_receipt(&mut connection, job_id).await.as_deref(),
                Some("delivered")
            );
        }
        assert_eq!(
            received.load(std::sync::atomic::Ordering::SeqCst),
            WEBHOOK_CALL_RATE_LIMITING_LIMIT as usize
        );
        pool.close().await;
    }

    #[test]
    fn delivery_outcomes_carry_the_upstream_response_fields() {
        let outcome = WebhookDeliveryOutcome {
            url: "https://target.test/hooks".to_string(),
            webhook_id: "webhook-1".to_string(),
            event_name: "person.updated".to_string(),
            status: Some(500),
            success: false,
            error: None,
            ssrf_blocked: false,
        };
        let properties = build_webhook_response_event_properties(
            &outcome.url,
            &outcome.webhook_id,
            &outcome.event_name,
            outcome.success,
            outcome.status,
            outcome.event_log_error(),
        );

        assert_eq!(
            serde_json::to_string(&properties).expect("the properties serialize"),
            "{\"success\":false,\"url\":\"https://target.test/hooks\",\"webhookId\":\"webhook-1\",\"eventName\":\"person.updated\",\"status\":500}"
        );
    }

    #[test]
    fn a_transport_failure_reports_no_error_field_like_upstream() {
        let outcome = WebhookDeliveryOutcome {
            url: "https://target.test/hooks".to_string(),
            webhook_id: "webhook-1".to_string(),
            event_name: "person.updated".to_string(),
            status: None,
            success: false,
            error: Some("error sending request for url (https://target.test/hooks)".to_string()),
            ssrf_blocked: false,
        };
        let properties = build_webhook_response_event_properties(
            &outcome.url,
            &outcome.webhook_id,
            &outcome.event_name,
            outcome.success,
            outcome.status,
            outcome.event_log_error(),
        );

        assert_eq!(
            serde_json::to_string(&properties).expect("the properties serialize"),
            "{\"success\":false,\"url\":\"https://target.test/hooks\",\"webhookId\":\"webhook-1\",\"eventName\":\"person.updated\"}"
        );
    }

    #[test]
    fn an_ssrf_blocked_delivery_reports_the_upstream_error_sentence() {
        let outcome = WebhookDeliveryOutcome::build(
            &WebhookDeliveryRequest {
                target_url: "http://169.254.169.254/latest/meta-data".to_string(),
                webhook_id: "webhook-1".to_string(),
                event_name: "person.updated".to_string(),
                secret: None,
                payload_json: "{}".to_string(),
                delivery_id: None,
            },
            None,
            Some(
                "requested host resolves to an internal IP address which is not allowed"
                    .to_string(),
            ),
        );
        let properties = build_webhook_response_event_properties(
            &outcome.url,
            &outcome.webhook_id,
            &outcome.event_name,
            outcome.success,
            outcome.status,
            outcome.event_log_error(),
        );

        assert!(outcome.ssrf_blocked);
        assert!(!outcome.success);
        assert_eq!(
            serde_json::to_string(&properties).expect("the properties serialize"),
            "{\"success\":false,\"url\":\"http://169.254.169.254\",\"webhookId\":\"webhook-1\",\"eventName\":\"person.updated\",\"error\":\"Webhook URL resolves to a private/internal IP address\"}"
        );
    }

    const HIDDEN_FIELD_ID: Uuid = Uuid::from_u128(31);

    struct HiddenFieldSchema;

    impl crate::query::filter::SnapshotFilterSchema for HiddenFieldSchema {
        fn snapshot_filter_key(
            &self,
            _object_name: &str,
            _key: &str,
        ) -> Option<crate::query::filter::SnapshotFilterKey> {
            None
        }

        fn event_property_names(
            &self,
            field_metadata_ids: &std::collections::HashSet<Uuid>,
        ) -> Vec<String> {
            field_metadata_ids
                .contains(&HIDDEN_FIELD_ID)
                .then(|| String::from("jobTitle"))
                .into_iter()
                .collect()
        }

        fn row_level_predicate_field(
            &self,
            _object_metadata_id: Uuid,
            _field_metadata_id: Uuid,
        ) -> Option<crate::query::filter::SnapshotCompositeSubField> {
            None
        }
    }

    fn hidden_field_mask(object_metadata_id: Uuid) -> crate::events::record::RecordEventMask {
        let mut permissions = crate::permissions::RoleRecordsPermissions::default();
        permissions.objects.insert(
            object_metadata_id.to_string(),
            crate::permissions::ObjectRecordsPermissions {
                object_metadata_id: object_metadata_id.to_string(),
                can_read_all_records: true,
                unreadable_fields: vec![HIDDEN_FIELD_ID.to_string()],
                ..Default::default()
            },
        );

        crate::events::record::RecordEventMask::from_records_permissions(&permissions)
    }

    #[tokio::test]
    async fn queued_webhook_deliveries_spend_rate_limit_budget_only_on_readable_events() {
        let Some(client) = isolated_queue_client(7) else {
            return;
        };
        let workspace_id = Uuid::new_v4();
        let role_id = Uuid::new_v4();
        let object_metadata_id = Uuid::new_v4();
        let subscription = WebhookSubscription {
            id: Uuid::new_v4().to_string(),
            target_url: format!("https://{}.target.test/hooks", Uuid::new_v4().simple()),
            operations: vec!["person.updated".to_string()],
            secret: "budget-secret".to_string(),
            role_id: Some(role_id),
        };
        let batch = RecordEventBatchInput {
            name: "person.updated".to_string(),
            workspace_id: workspace_id.to_string(),
            object_metadata_id: object_metadata_id.to_string(),
            object_metadata_name_singular: "person".to_string(),
            events: vec![
                json!({
                    "eventId": Uuid::new_v4().to_string(),
                    "recordId": "person-1",
                    "properties": {
                        "before": { "id": "person-1", "jobTitle": "Engineer" },
                        "after": { "id": "person-1", "jobTitle": "Lead" },
                        "updatedFields": ["jobTitle"],
                    }
                }),
                json!({
                    "eventId": Uuid::new_v4().to_string(),
                    "recordId": "person-2",
                    "properties": {
                        "before": { "id": "person-2", "name": "Ada" },
                        "after": { "id": "person-2", "name": "Grace" },
                        "updatedFields": ["name"],
                    }
                }),
                json!({
                    "eventId": Uuid::new_v4().to_string(),
                    "recordId": "person-3",
                    "properties": {
                        "before": { "id": "person-3", "name": "Alan" },
                        "after": { "id": "person-3", "name": "Edsger" },
                        "updatedFields": ["name"],
                    }
                }),
            ],
        };
        let masks =
            std::collections::HashMap::from([(role_id, hidden_field_mask(object_metadata_id))]);
        let prepared = prepare_record_events_for_webhooks(
            &batch,
            std::slice::from_ref(&subscription),
            &masks,
            &HiddenFieldSchema,
        );

        assert_eq!(
            prepared.len(),
            2,
            "the fully hidden event must not be queued"
        );

        let queue = RedisWebhookQueue::new(client);
        let mut connection = queue.connection().await.expect("redis connection");
        let counts = queue
            .enqueue_many_with_connection(&mut connection, &prepared, unix_millis())
            .await
            .expect("enqueueing the filtered webhook events");

        assert_eq!(counts.enqueued, 2);

        for job in &prepared {
            let outcome = admit_webhook_event(&mut connection, &job.workspace_id, 1)
                .await
                .expect("admitting a queued delivery");
            assert_eq!(outcome.admitted_count, 1);
        }

        let spent = prepared.len() as u64;
        let leftover = admit_webhook_event(
            &mut connection,
            &workspace_id.to_string(),
            WEBHOOK_CALL_RATE_LIMITING_LIMIT - spent,
        )
        .await
        .expect("admitting the remaining budget");
        assert_eq!(
            leftover.admitted_count,
            WEBHOOK_CALL_RATE_LIMITING_LIMIT - spent
        );

        let exhausted = admit_webhook_event(&mut connection, &workspace_id.to_string(), 1)
            .await
            .expect("admitting past the budget");
        assert_eq!(exhausted.admitted_count, 0);
    }

    #[tokio::test]
    async fn load_workspace_webhooks_resolves_the_role_bound_through_the_role_target() {
        let Ok(database_url) = std::env::var("NUDGE_TEST_DATABASE_URL") else {
            return;
        };
        let _guard = crate::query::runner::test_support::DB_TEST_LOCK
            .lock()
            .await;
        crate::workspace_migrations::ddl::test_support::migrate_core(&database_url)
            .await
            .expect("running isolated core migrations");
        let pool = PgPoolOptions::new()
            .max_connections(4)
            .connect(&database_url)
            .await
            .expect("connecting to the isolated webhook test database");
        let (workspace_id, webhook_id) =
            insert_webhook_fixture(&pool, "https://role-binding.target.test/hooks").await;
        let application_id: Uuid =
            sqlx::query_scalar("SELECT \"applicationId\" FROM core.webhook WHERE id = $1")
                .bind(webhook_id)
                .fetch_one(&pool)
                .await
                .expect("loading the fixture webhook application");
        let role_id = Uuid::new_v4();

        sqlx::query(
            "INSERT INTO core.role \
             (id, \"universalIdentifier\", label, \"applicationId\", \"workspaceId\", \"isSystemSideEffect\") \
             VALUES ($1, $2, 'Role Binding Test', $3, $4, false)",
        )
        .bind(role_id)
        .bind(Uuid::new_v4())
        .bind(application_id)
        .bind(workspace_id)
        .execute(&pool)
        .await
        .expect("inserting the fixture role");

        let unbound = load_workspace_webhooks(&pool, &workspace_id.to_string())
            .await
            .expect("loading webhooks without a role binding");
        assert_eq!(unbound.len(), 1);
        assert_eq!(unbound[0].role_id, None);

        sqlx::query(
            "INSERT INTO core.\"roleTarget\" \
             (\"workspaceId\", \"roleId\", \"webhookId\", \"universalIdentifier\", \"applicationId\", \"isSystemSideEffect\") \
             VALUES ($1, $2, $3, $4, $5, true)",
        )
        .bind(workspace_id)
        .bind(role_id)
        .bind(webhook_id)
        .bind(Uuid::new_v4())
        .bind(application_id)
        .execute(&pool)
        .await
        .expect("inserting a system side effect role target");

        let side_effect = load_workspace_webhooks(&pool, &workspace_id.to_string())
            .await
            .expect("loading webhooks bound through a system side effect target");
        assert_eq!(side_effect[0].role_id, None);

        sqlx::query("DELETE FROM core.\"roleTarget\" WHERE \"webhookId\" = $1")
            .bind(webhook_id)
            .execute(&pool)
            .await
            .expect("clearing the system side effect role target");

        sqlx::query(
            "INSERT INTO core.\"roleTarget\" \
             (\"workspaceId\", \"roleId\", \"webhookId\", \"universalIdentifier\", \"applicationId\", \"isSystemSideEffect\") \
             VALUES ($1, $2, $3, $4, $5, false)",
        )
        .bind(workspace_id)
        .bind(role_id)
        .bind(webhook_id)
        .bind(Uuid::new_v4())
        .bind(application_id)
        .execute(&pool)
        .await
        .expect("inserting the webhook role target");

        let bound = load_workspace_webhooks(&pool, &workspace_id.to_string())
            .await
            .expect("loading webhooks with a role binding");
        assert_eq!(bound[0].role_id, Some(role_id));
    }

    #[tokio::test]
    async fn process_claimed_defers_a_record_job_once_the_workspace_budget_is_spent() {
        let Some(redis) = isolated_queue_client(8) else {
            return;
        };
        let mut isolated = redis
            .get_multiplexed_async_connection()
            .await
            .expect("connecting to the isolated webhook queue");
        let _: () = redis::cmd("FLUSHDB")
            .query_async(&mut isolated)
            .await
            .expect("clearing the isolated webhook queue");
        let Ok(database_url) = std::env::var("NUDGE_TEST_DATABASE_URL") else {
            return;
        };
        let _guard = crate::query::runner::test_support::DB_TEST_LOCK
            .lock()
            .await;
        crate::workspace_migrations::ddl::test_support::migrate_core(&database_url)
            .await
            .expect("running isolated core migrations");
        let pool = PgPoolOptions::new()
            .max_connections(4)
            .connect(&database_url)
            .await
            .expect("connecting to the isolated webhook test database");
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        let received = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let request_count = Arc::clone(&received);
        let receiver = tokio::spawn(async move {
            let incoming = listener;
            while let Ok((mut socket, _)) = incoming.accept().await {
                let counter = Arc::clone(&request_count);
                tokio::spawn(async move {
                    let mut buffer = [0_u8; 4096];
                    while let Ok(read) = socket.read(&mut buffer).await {
                        if read == 0 {
                            break;
                        }
                        if buffer[..read]
                            .windows(4)
                            .any(|window| window == b"\r\n\r\n")
                        {
                            counter.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                            socket
                                .write_all(b"HTTP/1.1 204 No Content\r\nContent-Length: 0\r\n\r\n")
                                .await
                                .unwrap();
                            break;
                        }
                    }
                });
            }
        });
        let (workspace_id, webhook_id) =
            insert_webhook_fixture(&pool, &format!("http://{address}/hook")).await;
        let dispatcher = WebhookDispatcher::new(pool, redis);
        let mut connection = dispatcher.queue.connection().await.unwrap();
        spend_webhook_budget(&mut connection, &workspace_id).await;
        let event = prepared_record_event(workspace_id, webhook_id);
        dispatcher
            .queue
            .enqueue_many_with_connection(
                &mut connection,
                std::slice::from_ref(&event),
                unix_millis(),
            )
            .await
            .unwrap();
        let claimed = dispatcher
            .queue
            .claim_with_connection(
                &mut connection,
                unix_millis(),
                WEBHOOK_QUEUE_LEASE_MS,
                "budget-spent".to_string(),
            )
            .await
            .unwrap()
            .expect("claiming the throttled record delivery");
        assert_eq!(claimed.job.id, event.delivery_id);
        assert!(!claimed.job.rate_limit_admitted);

        dispatcher
            .process_claimed(&mut connection, &claimed)
            .await
            .expect("deferring the throttled delivery");

        assert_eq!(received.load(std::sync::atomic::Ordering::SeqCst), 0);
        assert!(finish_receipt(&mut connection, &claimed.job.id)
            .await
            .is_none());
        let due = deferred_due_score(&mut connection, &claimed.job.id)
            .await
            .expect("the throttled job stays queued");
        assert!(due > unix_millis() as f64);
        receiver.abort();
    }

    #[tokio::test]
    async fn process_claimed_never_spends_a_second_token_on_an_admitted_job() {
        let Some(redis) = isolated_queue_client(9) else {
            return;
        };
        let Ok(database_url) = std::env::var("NUDGE_TEST_DATABASE_URL") else {
            return;
        };
        let _guard = crate::query::runner::test_support::DB_TEST_LOCK
            .lock()
            .await;
        crate::workspace_migrations::ddl::test_support::migrate_core(&database_url)
            .await
            .expect("running isolated core migrations");
        let pool = PgPoolOptions::new()
            .max_connections(4)
            .connect(&database_url)
            .await
            .expect("connecting to the isolated webhook test database");
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        let received = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let request_count = Arc::clone(&received);
        let receiver = tokio::spawn(async move {
            let incoming = listener;
            while let Ok((mut socket, _)) = incoming.accept().await {
                let counter = Arc::clone(&request_count);
                tokio::spawn(async move {
                    let mut buffer = [0_u8; 4096];
                    while let Ok(read) = socket.read(&mut buffer).await {
                        if read == 0 {
                            break;
                        }
                        if buffer[..read]
                            .windows(4)
                            .any(|window| window == b"\r\n\r\n")
                        {
                            counter.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                            socket
                                .write_all(b"HTTP/1.1 204 No Content\r\nContent-Length: 0\r\n\r\n")
                                .await
                                .unwrap();
                            break;
                        }
                    }
                });
            }
        });
        let (workspace_id, webhook_id) =
            insert_webhook_fixture(&pool, &format!("http://{address}/hook")).await;
        sqlx::query("UPDATE core.webhook SET operations = $2 WHERE id = $1")
            .bind(webhook_id)
            .bind(vec![
                "person.updated".to_string(),
                "metadata.view.updated".to_string(),
            ])
            .execute(&pool)
            .await
            .expect("subscribing the fixture webhook to the metadata event");
        let subscription = WebhookSubscription {
            id: webhook_id.to_string(),
            target_url: format!("http://{address}/hook"),
            operations: vec!["metadata.view.updated".to_string()],
            secret: "already-admitted-secret".to_string(),
            role_id: Some(Uuid::new_v4()),
        };
        let batch = MetadataEventBatchInput {
            name: "metadata.view.updated".to_string(),
            workspace_id: workspace_id.to_string(),
            user_id: None,
            api_key_id: None,
            events: vec![json!({
                "metadataName": "view",
                "type": "updated",
                "recordId": "view-1",
                "properties": {
                    "before": { "name": "Accounts" },
                    "after": { "name": "People" }
                }
            })],
        };
        let prepared = prepare_metadata_events(&batch, std::slice::from_ref(&subscription));
        assert_eq!(prepared.len(), 1);
        let dispatcher = WebhookDispatcher::new(pool, redis);
        let mut connection = dispatcher.queue.connection().await.unwrap();
        let counts = dispatcher
            .queue
            .enqueue_metadata_many_with_connection(&mut connection, &prepared, unix_millis())
            .await
            .expect("enqueueing the admitted metadata delivery");
        assert_eq!(counts.enqueued, 1);
        spend_webhook_budget(&mut connection, &workspace_id).await;
        let claimed = dispatcher
            .queue
            .claim_with_connection(
                &mut connection,
                unix_millis(),
                WEBHOOK_QUEUE_LEASE_MS,
                "already-admitted".to_string(),
            )
            .await
            .unwrap()
            .expect("claiming the admitted metadata delivery");
        assert_eq!(claimed.job.id, prepared[0].delivery_id);
        assert!(claimed.job.rate_limit_admitted);

        dispatcher
            .process_claimed(&mut connection, &claimed)
            .await
            .expect("delivering the admitted job");

        assert_eq!(received.load(std::sync::atomic::Ordering::SeqCst), 1);
        assert_eq!(
            finish_receipt(&mut connection, &claimed.job.id)
                .await
                .as_deref(),
            Some("delivered")
        );
        receiver.abort();
    }
}
