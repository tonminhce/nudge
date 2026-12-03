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

#[cfg(test)]
mod tests {
    fn read(path: &str) -> String {
        let full = format!("{}/{}", env!("CARGO_MANIFEST_DIR"), path);

        std::fs::read_to_string(&full).unwrap_or_else(|error| panic!("reading {full}: {error}"))
    }

    fn between(source: &str, start: &str, end: &str) -> String {
        let from = source
            .find(start)
            .unwrap_or_else(|| panic!("the source has no {start}"));
        let rest = &source[from..];
        let to = rest.find(end).unwrap_or(rest.len());

        rest[..to].to_string()
    }

    fn block(source: &str, marker: &str) -> String {
        let from = source
            .find(marker)
            .unwrap_or_else(|| panic!("the source has no {marker}"));
        let bytes = source.as_bytes();
        let mut depth = 0usize;
        let mut index = from + marker.len() - 1;

        while index < bytes.len() {
            match bytes[index] {
                b'{' => depth += 1,
                b'}' => {
                    depth -= 1;
                    if depth == 0 {
                        return source[from..=index].to_string();
                    }
                }
                _ => {}
            }
            index += 1;
        }

        panic!("the {marker} block never closes");
    }

    #[test]
    fn the_api_process_mounts_the_dispatcher_without_consuming() {
        let source = read("src/consumers.rs");
        let boot = between(&source, "pub fn register_producers", "pub async fn start");

        assert!(
            boot.contains("install_workflow_trigger_dispatcher(state.clone(), false)"),
            "register_producers must mount the workflow dispatcher so record events open runs"
        );
        assert!(
            !boot.contains("install_workflow_trigger_dispatcher(state.clone(), true)"),
            "the api process must not drain the workflow queues, only the worker may"
        );
    }

    #[test]
    fn the_worker_process_mounts_the_dispatcher_as_a_consumer() {
        let source = read("src/consumers.rs");
        let boot = between(&source, "pub async fn start", "pub async fn shutdown");

        assert!(
            boot.contains("install_workflow_trigger_dispatcher(state.clone(), true)"),
            "the worker boot list must mount the workflow dispatcher as a consumer"
        );
    }

    #[test]
    fn the_consumer_mount_spawns_the_run_and_wake_loops() {
        let spawned = block(&read("src/workflow/dispatcher.rs"), "if consume {");

        for name in [
            "run_stale_run_reconciler(",
            "run_workflow_job_consumer(",
            "run_workflow_wake_job_consumer(",
            "run_overdue_wake_up_sweeper(",
        ] {
            assert!(
                spawned.contains(name),
                "the consume mount must spawn {name} or a waiting step never resumes"
            );
        }
    }

    #[test]
    fn a_shipped_process_launches_the_worker_binary() {
        assert!(
            read("../../infra/Dockerfile").contains("/nudge-worker /usr/local/bin/nudge-worker"),
            "the image must carry nudge-worker, the only binary that spawns the wake loops"
        );
        assert!(
            read("../../infra/docker-compose.prod.yml").contains("entrypoint: [\"nudge-worker\"]"),
            "a shipped process must run the worker, else nothing mounts as a consumer"
        );
    }
}
