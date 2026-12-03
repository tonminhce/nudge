#![allow(dead_code)]

pub mod backoff;
pub mod consumer;
pub mod error;
pub mod job;
pub mod registry;
pub mod store;
#[cfg(test)]
mod tests;
pub mod worker;

use std::sync::Arc;
use std::sync::OnceLock;

use sqlx::PgExecutor;
use sqlx::PgPool;

use crate::queue::error::QueueError;
use crate::queue::job::EnqueueOutcome;
use crate::queue::job::JobInput;
use crate::queue::worker::QueueWorker;

static SHARED_WORKER: OnceLock<Arc<QueueWorker>> = OnceLock::new();

pub fn install(pool: PgPool) -> Arc<QueueWorker> {
    SHARED_WORKER.get_or_init(|| QueueWorker::new(pool)).clone()
}

pub fn worker() -> Option<Arc<QueueWorker>> {
    SHARED_WORKER.get().cloned()
}

pub fn pool() -> Option<PgPool> {
    worker().map(|worker| worker.pool().clone())
}

pub async fn enqueue<'e, E>(executor: E, input: &JobInput<'_>) -> Result<EnqueueOutcome, QueueError>
where
    E: PgExecutor<'e>,
{
    store::enqueue(executor, input).await
}

pub async fn enqueue_job(input: &JobInput<'_>) -> Result<EnqueueOutcome, QueueError> {
    let pool = queue_pool()?;
    let input = with_group_backoff(&pool, input).await?;

    store::enqueue(&pool, &input).await
}

pub async fn enqueue_many(jobs: &[JobInput<'_>]) -> Result<Vec<EnqueueOutcome>, QueueError> {
    let pool = queue_pool()?;
    let mut outcomes = Vec::with_capacity(jobs.len());

    for input in jobs {
        let input = with_group_backoff(&pool, input).await?;

        outcomes.push(store::enqueue(&pool, &input).await?);
    }

    Ok(outcomes)
}

pub async fn try_enqueue_job(input: &JobInput<'_>) -> bool {
    match enqueue_job(input).await {
        Ok(outcome) => match outcome {
            EnqueueOutcome::Enqueued { .. } => true,
            EnqueueOutcome::Duplicate => {
                tracing::debug!(
                    queue = input.queue.as_str(),
                    job = input.name,
                    "queue job already waiting"
                );

                true
            }
        },
        Err(error) => {
            tracing::warn!(queue = input.queue.as_str(), job = input.name, %error, "queue enqueue failed");

            false
        }
    }
}

async fn with_group_backoff<'a>(
    pool: &PgPool,
    input: &JobInput<'a>,
) -> Result<JobInput<'a>, QueueError> {
    let Some(group_key) = input.options.group_key.as_deref() else {
        return Ok(clone_input(input));
    };
    let Some(limiter) = input.queue.group_limiter() else {
        return Ok(clone_input(input));
    };

    let backoff = store::group_backoff_milliseconds(
        pool,
        input.queue,
        group_key,
        limiter.max as i64,
        limiter.duration.as_millis() as i64,
    )
    .await?;

    if backoff == 0 {
        return Ok(clone_input(input));
    }

    let mut delayed = clone_input(input);

    delayed.options.delay_milliseconds += backoff;

    Ok(delayed)
}

fn clone_input<'a>(input: &JobInput<'a>) -> JobInput<'a> {
    JobInput {
        queue: input.queue,
        name: input.name,
        payload: input.payload,
        options: input.options.clone(),
    }
}

fn queue_pool() -> Result<PgPool, QueueError> {
    pool().ok_or_else(|| QueueError::enqueue_failed("The durable job queue is not installed."))
}
