mod ai;
mod api_rate_limit;
mod auth;
mod db;
mod email;
mod events;
mod file;
mod metadata;
mod permissions;
pub mod query;
mod queue;
mod routes;
mod secure_http;
mod standard_application;
mod standard_objects;
mod state;
#[cfg(test)]
mod test_support;
mod throttler;
mod validation;
mod webhook;
mod workflow;
mod workspace_migrations;

use anyhow::Context;
use nudge_core::Config;

use crate::state::AppState;

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let config = Config::from_env().context("reading the server configuration")?;
    init_tracing();

    let state = AppState::connect(&config)
        .await
        .context("connecting to postgres and redis")?;

    db::migrate::run(&state)
        .await
        .context("running the core schema migrations")?;

    let email_config = crate::email::init_from_env().context("configuring the email driver")?;

    let queue_worker = crate::queue::install(state.core_pool.clone());

    if crate::email::worker::install(state.redis.clone(), &email_config) {
        tracing::info!("email delivery worker installed");
    }

    if crate::email::worker::register_durable(&queue_worker, &email_config).await {
        tracing::info!("the durable email handler is registered");
    }

    if crate::webhook::install_webhook_dispatcher(
        state.core_pool.clone(),
        state.redis.clone(),
        state.metadata_cache.clone(),
        state.permission_cache.clone(),
    ) {
        tracing::info!("webhook dispatcher installed");
    }

    if crate::webhook::service::register_durable(&queue_worker).await {
        tracing::info!("the durable webhook batch handlers are registered");
    }

    let queue_loop = queue_worker.start();

    if crate::workflow::install_workflow_trigger_dispatcher(state.clone()) {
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

    let app = routes::router(state);
    let address = format!("0.0.0.0:{}", config.node_port);
    let listener = tokio::net::TcpListener::bind(&address)
        .await
        .with_context(|| format!("binding {address}"))?;

    tracing::info!(port = config.node_port, "nudge server listening");

    axum::serve(
        listener,
        app.into_make_service_with_connect_info::<std::net::SocketAddr>(),
    )
    .with_graceful_shutdown(shutdown_signal())
    .await
    .context("the http server stopped with an error")?;

    queue_worker.stop();
    if tokio::time::timeout(
        crate::queue::worker::QUEUE_SHUTDOWN_DRAIN_TIMEOUT,
        queue_loop,
    )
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

    Ok(())
}

fn init_tracing() {
    let filter = tracing_subscriber::EnvFilter::try_from_default_env()
        .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info"));

    tracing_subscriber::fmt().with_env_filter(filter).init();
}

async fn shutdown_signal() {
    let interrupt = async {
        if let Err(error) = tokio::signal::ctrl_c().await {
            tracing::error!(%error, "failed to install the Ctrl+C handler");
        }
    };

    #[cfg(unix)]
    let terminate = async {
        match tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate()) {
            Ok(mut stream) => {
                stream.recv().await;
            }
            Err(error) => {
                tracing::error!(%error, "failed to install the SIGTERM handler");
                std::future::pending::<()>().await;
            }
        }
    };

    #[cfg(not(unix))]
    let terminate = std::future::pending::<()>();

    tokio::select! {
        _ = interrupt => {}
        _ = terminate => {}
    }

    tracing::info!("shutdown signal received");
}
