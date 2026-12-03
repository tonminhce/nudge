use std::sync::Arc;

use tokio::task::JoinHandle;

use crate::email::config::EmailSendConfig;
use crate::queue::worker::QueueWorker;
use crate::queue::worker::QUEUE_SHUTDOWN_DRAIN_TIMEOUT;
use crate::state::AppState;

pub struct RunningConsumers {
    worker: Arc<QueueWorker>,
    queue_loop: JoinHandle<()>,
    pub queues: Vec<String>,
}

pub fn register_producers(state: &AppState, email_config: &EmailSendConfig) {
    crate::queue::install(state.core_pool.clone());

    crate::email::worker::install(state.redis.clone(), email_config, false);

    crate::webhook::install_webhook_dispatcher(
        state.core_pool.clone(),
        state.redis.clone(),
        state.metadata_cache.clone(),
        state.permission_cache.clone(),
        false,
    );

    crate::workflow::install_workflow_trigger_dispatcher(state.clone(), false);

    crate::events::outbox::install_relay(state.clone());
}

pub async fn start(state: &AppState, email_config: &EmailSendConfig) -> RunningConsumers {
    let queue_worker = crate::queue::install(state.core_pool.clone());

    queue_worker
        .set_observer(Arc::new(
            crate::events::queue_job::QueueJobEventObserver::new(state.event_streams.clone()),
        ))
        .await;

    if crate::email::worker::install(state.redis.clone(), email_config, true) {
        tracing::info!("email delivery worker installed");
    }

    if crate::email::worker::register_durable(&queue_worker, email_config).await {
        tracing::info!("the durable email handler is registered");
    }

    if crate::webhook::install_webhook_dispatcher(
        state.core_pool.clone(),
        state.redis.clone(),
        state.metadata_cache.clone(),
        state.permission_cache.clone(),
        true,
    ) {
        tracing::info!("webhook dispatcher installed");
    }

    if crate::webhook::service::register_durable(&queue_worker).await {
        tracing::info!("the durable webhook batch handlers are registered");
    }

    let queue_loop = queue_worker.start();
    let queues = queue_worker
        .registered_queues()
        .await
        .into_iter()
        .map(|queue| queue.as_str().to_string())
        .collect();

    if crate::workflow::install_workflow_trigger_dispatcher(state.clone(), true) {
        tracing::info!("workflow trigger dispatcher installed");
    }

    if crate::standard_objects::backfill_is_enabled() {
        let backfill_state = state.clone();
        tokio::spawn(async move {
            let workspaces =
                crate::standard_objects::backfill_missing_index_views(&backfill_state).await;
            tracing::info!(workspaces, "standard index view backfill finished");
        });
    }

    tokio::spawn(crate::auth::session::cleanup_loop(state.clone()));
    tokio::spawn(crate::file::upload::cleanup_loop(state.clone()));
    crate::workspace_migrations::worker::spawn_deferred_worker(state.clone());

    RunningConsumers {
        worker: queue_worker,
        queue_loop,
        queues,
    }
}

pub async fn shutdown(running: RunningConsumers) {
    running.worker.stop();

    if tokio::time::timeout(QUEUE_SHUTDOWN_DRAIN_TIMEOUT, running.queue_loop)
        .await
        .is_err()
    {
        tracing::warn!("the durable queue worker did not drain before the timeout");
    } else {
        tracing::info!("the durable queue worker drained");
    }

    if crate::email::worker::shutdown().await {
        tracing::info!("the email delivery worker drained");
    }

    crate::events::outbox::shutdown_relay().await;
}
