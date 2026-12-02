use serde_json::Value;
use sqlx::PgExecutor;
use sqlx::PgPool;
use uuid::Uuid;

use crate::queue::backoff::backoff_delay_milliseconds;
use crate::queue::error::QueueError;
use crate::queue::error::JOB_QUEUE_MAX_JOB_SIZE_BYTES;
use crate::queue::job::ClaimedJob;
use crate::queue::job::Completion;
use crate::queue::job::EnqueueOutcome;
use crate::queue::job::JobInput;
use crate::queue::job::JobRow;
use crate::queue::job::StaleRecovery;
use crate::queue::job::COMPLETED;
use crate::queue::job::DELAYED;
use crate::queue::job::FAILED;
use crate::queue::job::WAITING;
use crate::queue::registry::Queue;
use crate::queue::registry::QueueWorkerOptions;

pub const CLAIMABLE_STATUSES: [&str; 3] = [WAITING, DELAYED, "prioritized"];
pub const STALE_JOB_ERROR: &str = "Worker stopped while the job was in progress";
const MAX_REASON_BYTES: usize = 3_901;
const REASON_ELLIPSIS: char = '…';

pub fn truncate_reason(reason: &str) -> String {
    if reason.len() <= MAX_REASON_BYTES {
        return reason.to_string();
    }

    let mut end = MAX_REASON_BYTES - REASON_ELLIPSIS.len_utf8();

    while !reason.is_char_boundary(end) {
        end -= 1;
    }

    format!("{}{}", &reason[..end], REASON_ELLIPSIS)
}

pub fn payload_too_large(payload: &Value, max_bytes: usize) -> bool {
    serde_json::to_string(payload)
        .map(|serialised| serialised.len() > max_bytes)
        .unwrap_or(true)
}

pub async fn enqueue<'e, E>(executor: E, input: &JobInput<'_>) -> Result<EnqueueOutcome, QueueError>
where
    E: PgExecutor<'e>,
{
    if payload_too_large(input.payload, JOB_QUEUE_MAX_JOB_SIZE_BYTES) {
        return Err(QueueError::job_too_large(
            "This job is too large to be enqueued.",
        ));
    }

    let status = input.options.initial_status();
    let delay_milliseconds = input.options.delay_milliseconds as i64;
    let run_at = run_at_expression(16);

    let sql = format!(
        "INSERT INTO core.\"queueJob\" \
         (id, queue, name, payload, status, attempts, \"maxAttempts\", priority, \
          \"backoffType\", \"backoffDelayMilliseconds\", \"backoffJitter\", \"dedupeKey\", \
          \"isSystemJob\", \"workspaceId\", \"applicationUniversalIdentifier\", \"broadcastTo\", \
          \"groupKey\", \"runAt\", \"createdAt\", \"updatedAt\") \
         VALUES ($1, $2, $3, $4, '{status}', 0, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, \
                 $15, {run_at}, now(), now()) \
         ON CONFLICT (queue, \"dedupeKey\") \
         WHERE \"dedupeKey\" IS NOT NULL AND status IN ('waiting', 'delayed') DO NOTHING \
         RETURNING id"
    );

    let row = sqlx::query_as::<_, (Uuid,)>(sqlx::AssertSqlSafe(sql.to_owned()))
        .bind(Uuid::new_v4())
        .bind(input.queue.as_str())
        .bind(input.name)
        .bind(input.payload)
        .bind(input.options.max_attempts())
        .bind(input.options.priority)
        .bind(
            input
                .options
                .backoff
                .map(|backoff| backoff.strategy.as_str()),
        )
        .bind(
            input
                .options
                .backoff
                .map(|backoff| backoff.initial_delay_milliseconds as i64),
        )
        .bind(input.options.backoff.map(|backoff| backoff.jitter))
        .bind(input.options.dedupe_key.as_deref())
        .bind(input.options.scope.is_system())
        .bind(input.options.scope.workspace_id())
        .bind(input.options.application_universal_identifier)
        .bind(input.options.broadcast_to.clone())
        .bind(input.options.group_key.as_deref())
        .bind(delay_milliseconds)
        .fetch_optional(executor)
        .await?;

    Ok(match row {
        Some((id,)) => EnqueueOutcome::Enqueued { id },
        None => EnqueueOutcome::Duplicate,
    })
}

pub async fn enqueue_many(
    pool: &PgPool,
    inputs: &[JobInput<'_>],
) -> Result<Vec<EnqueueOutcome>, QueueError> {
    let mut connection = pool.acquire().await?;
    let mut outcomes = Vec::with_capacity(inputs.len());

    for input in inputs {
        outcomes.push(enqueue(&mut *connection, input).await?);
    }

    Ok(outcomes)
}

pub async fn claim<'e, E>(
    executor: E,
    queue: Queue,
    worker_id: &str,
    lease_token: &str,
    limit: i64,
    names: &[&str],
) -> Result<Vec<ClaimedJob>, QueueError>
where
    E: PgExecutor<'e>,
{
    let owned: Vec<String> = names.iter().map(|name| (*name).to_string()).collect();
    let sql = "WITH picked AS ( \
                   SELECT id FROM core.\"queueJob\" \
                   WHERE queue = $1 AND status IN ('waiting', 'delayed', 'prioritized') \
                   AND \"runAt\" <= now() AND name = ANY($5) \
                   ORDER BY priority ASC, \"runAt\" ASC, \"createdAt\" ASC LIMIT $4 \
                   FOR UPDATE SKIP LOCKED \
               ), claimed AS ( \
                   UPDATE core.\"queueJob\" job SET status = 'active', \
                   \"leaseToken\" = $2, \"workerId\" = $3, \"lockedAt\" = now(), \
                   \"startedAt\" = now(), attempts = attempts + 1, \"updatedAt\" = now() \
                   FROM picked WHERE job.id = picked.id RETURNING job.* \
               ) SELECT * FROM claimed ORDER BY priority ASC, \"runAt\" ASC, \"createdAt\" ASC";

    let rows = sqlx::query_as::<_, JobRow>(sql)
        .bind(queue.as_str())
        .bind(lease_token)
        .bind(worker_id)
        .bind(limit)
        .bind(&owned)
        .fetch_all(executor)
        .await?;

    Ok(rows
        .into_iter()
        .map(|row| ClaimedJob {
            lease_token: lease_token.to_string(),
            row,
        })
        .collect())
}

pub async fn renew<'e, E>(executor: E, job: &ClaimedJob) -> Result<bool, QueueError>
where
    E: PgExecutor<'e>,
{
    let affected = sqlx::query(
        "UPDATE core.\"queueJob\" SET \"lockedAt\" = now(), \"updatedAt\" = now() \
         WHERE id = $1 AND status = 'active' AND \"leaseToken\" = $2 AND attempts = $3",
    )
    .bind(job.id())
    .bind(&job.lease_token)
    .bind(job.attempts())
    .execute(executor)
    .await?
    .rows_affected();

    Ok(affected == 1)
}

pub async fn complete<'e, E>(
    executor: E,
    job: &ClaimedJob,
    return_value: Option<&str>,
) -> Result<Completion, QueueError>
where
    E: PgExecutor<'e>,
{
    let sql = format!(
        "UPDATE core.\"queueJob\" SET status = '{COMPLETED}', \"returnValue\" = $3, \
         \"failedReason\" = NULL, \"finishedAt\" = now(), \"leaseToken\" = NULL, \
         \"updatedAt\" = now() \
         WHERE id = $1 AND status = 'active' AND \"leaseToken\" = $2 AND attempts = $4"
    );

    let affected = sqlx::query(sqlx::AssertSqlSafe(sql.to_owned()))
        .bind(job.id())
        .bind(&job.lease_token)
        .bind(return_value.map(truncate_reason))
        .bind(job.attempts())
        .execute(executor)
        .await?
        .rows_affected();

    Ok(if affected == 1 {
        Completion::Completed
    } else {
        Completion::Ignored
    })
}

pub async fn fail<'e, E>(
    executor: E,
    job: &ClaimedJob,
    reason: &str,
    random: f64,
) -> Result<Completion, QueueError>
where
    E: PgExecutor<'e>,
{
    let reason = truncate_reason(reason);

    if !job.row.has_retry_available() {
        let affected = sqlx::query(
            "UPDATE core.\"queueJob\" SET status = 'failed', \"failedReason\" = $3, \
             \"finishedAt\" = now(), \"leaseToken\" = NULL, \"updatedAt\" = now() \
             WHERE id = $1 AND status = 'active' AND \"leaseToken\" = $2 AND attempts = $4",
        )
        .bind(job.id())
        .bind(&job.lease_token)
        .bind(&reason)
        .bind(job.attempts())
        .execute(executor)
        .await?
        .rows_affected();

        return Ok(if affected == 1 {
            Completion::Failed
        } else {
            Completion::Ignored
        });
    }

    let delay_milliseconds = job
        .row
        .backoff()
        .map(|backoff| backoff_delay_milliseconds(backoff, job.attempts() as u32, random))
        .unwrap_or(0);
    let status = if delay_milliseconds > 0 {
        DELAYED
    } else {
        WAITING
    };
    let run_at = run_at_expression(4);
    let sql = format!(
        "UPDATE core.\"queueJob\" SET status = '{status}', \"failedReason\" = $3, \
         \"runAt\" = {run_at}, \"leaseToken\" = NULL, \"workerId\" = NULL, \
         \"lockedAt\" = NULL, \"updatedAt\" = now() \
         WHERE id = $1 AND status = 'active' AND \"leaseToken\" = $2 AND attempts = $5"
    );

    let affected = sqlx::query(sqlx::AssertSqlSafe(sql.to_owned()))
        .bind(job.id())
        .bind(&job.lease_token)
        .bind(&reason)
        .bind(delay_milliseconds as i64)
        .bind(job.attempts())
        .execute(executor)
        .await?
        .rows_affected();

    Ok(if affected == 1 {
        Completion::Retried { delay_milliseconds }
    } else {
        Completion::Ignored
    })
}

pub async fn defer<'e, E>(
    executor: E,
    job: &ClaimedJob,
    delay_milliseconds: u64,
) -> Result<Completion, QueueError>
where
    E: PgExecutor<'e>,
{
    let status = if delay_milliseconds > 0 {
        DELAYED
    } else {
        WAITING
    };
    let run_at = run_at_expression(3);
    let sql = format!(
        "UPDATE core.\"queueJob\" SET status = '{status}', attempts = attempts - 1, \
         \"runAt\" = {run_at}, \"leaseToken\" = NULL, \"workerId\" = NULL, \
         \"lockedAt\" = NULL, \"updatedAt\" = now() \
         WHERE id = $1 AND status = 'active' AND \"leaseToken\" = $2 AND attempts = $4"
    );

    let affected = sqlx::query(sqlx::AssertSqlSafe(sql.to_owned()))
        .bind(job.id())
        .bind(&job.lease_token)
        .bind(delay_milliseconds as i64)
        .bind(job.attempts())
        .execute(executor)
        .await?
        .rows_affected();

    Ok(if affected == 1 {
        Completion::Retried { delay_milliseconds }
    } else {
        Completion::Ignored
    })
}

pub async fn update_progress<'e, E>(
    executor: E,
    job: &ClaimedJob,
    progress: f64,
) -> Result<bool, QueueError>
where
    E: PgExecutor<'e>,
{
    let affected = sqlx::query(
        "UPDATE core.\"queueJob\" SET progress = $3, \"updatedAt\" = now() \
         WHERE id = $1 AND status = 'active' AND \"leaseToken\" = $2",
    )
    .bind(job.id())
    .bind(&job.lease_token)
    .bind(progress)
    .execute(executor)
    .await?
    .rows_affected();

    Ok(affected == 1)
}

pub async fn recover_stale<'e, E>(
    executor: E,
    queue: Queue,
    options: QueueWorkerOptions,
) -> Result<StaleRecovery, QueueError>
where
    E: PgExecutor<'e>,
{
    let lock_ttl_milliseconds = options.lock_duration.as_millis() as i64;
    let max_stalled_count = options.max_stalled_count as i32;

    let rows = sqlx::query_scalar::<_, String>(
        "UPDATE core.\"queueJob\" SET \
             status = CASE WHEN \"stalledCount\" >= $4 OR attempts >= \"maxAttempts\" \
                           THEN 'failed' ELSE 'waiting' END, \
             \"failedReason\" = $2, \
             \"runAt\" = CASE WHEN \"stalledCount\" >= $4 OR attempts >= \"maxAttempts\" \
                              THEN \"runAt\" ELSE now() END, \
             \"finishedAt\" = CASE WHEN \"stalledCount\" >= $4 OR attempts >= \"maxAttempts\" \
                                   THEN now() ELSE NULL END, \
             \"leaseToken\" = NULL, \"workerId\" = NULL, \"lockedAt\" = NULL, \
             \"stalledCount\" = \"stalledCount\" + 1, \"updatedAt\" = now() \
         WHERE queue = $1 AND status = 'active' \
         AND \"lockedAt\" < now() - ($3::bigint * interval '1 millisecond') \
         RETURNING status",
    )
    .bind(queue.as_str())
    .bind(STALE_JOB_ERROR)
    .bind(lock_ttl_milliseconds)
    .bind(max_stalled_count)
    .fetch_all(executor)
    .await?;

    let failed = rows
        .iter()
        .filter(|status| status.as_str() == FAILED)
        .count() as u64;
    let requeued = rows.len() as u64 - failed;

    Ok(StaleRecovery { requeued, failed })
}

pub async fn fetch<'e, E>(executor: E, job_id: Uuid) -> Result<Option<JobRow>, QueueError>
where
    E: PgExecutor<'e>,
{
    let row = sqlx::query_as::<_, JobRow>("SELECT * FROM core.\"queueJob\" WHERE id = $1")
        .bind(job_id)
        .fetch_optional(executor)
        .await?;

    Ok(row)
}

pub async fn find_by_dedupe_key<'e, E>(
    executor: E,
    queue: Queue,
    dedupe_key: &str,
) -> Result<Option<JobRow>, QueueError>
where
    E: PgExecutor<'e>,
{
    let row = sqlx::query_as::<_, JobRow>(
        "SELECT * FROM core.\"queueJob\" WHERE queue = $1 AND \"dedupeKey\" = $2 \
         ORDER BY \"createdAt\" DESC LIMIT 1",
    )
    .bind(queue.as_str())
    .bind(dedupe_key)
    .fetch_optional(executor)
    .await?;

    Ok(row)
}

pub async fn count_by_status<'e, E>(
    executor: E,
    queue: Queue,
) -> Result<Vec<(String, i64)>, QueueError>
where
    E: PgExecutor<'e>,
{
    let rows = sqlx::query_as::<_, (String, i64)>(
        "SELECT status, count(*)::bigint FROM core.\"queueJob\" WHERE queue = $1 \
         GROUP BY status ORDER BY status",
    )
    .bind(queue.as_str())
    .fetch_all(executor)
    .await?;

    Ok(rows)
}

pub async fn open_count<'e, E>(executor: E, queue: Queue) -> Result<i64, QueueError>
where
    E: PgExecutor<'e>,
{
    let row = sqlx::query_as::<_, (i64,)>(
        "SELECT count(*)::bigint FROM core.\"queueJob\" \
         WHERE queue = $1 AND status IN ('waiting', 'delayed', 'prioritized', 'active')",
    )
    .bind(queue.as_str())
    .fetch_one(executor)
    .await?;

    Ok(row.0)
}

pub async fn prune<'e, E>(
    executor: E,
    queue: Queue,
    completed_max_age_milliseconds: i64,
    failed_max_age_milliseconds: i64,
    max_count: i64,
) -> Result<u64, QueueError>
where
    E: PgExecutor<'e>,
{
    let row = sqlx::query_as::<_, (i64,)>(
        "WITH aged AS ( \
             DELETE FROM core.\"queueJob\" \
             WHERE queue = $1 AND \"finishedAt\" IS NOT NULL AND ( \
                 (status = 'completed' \
                  AND \"finishedAt\" < now() - ($2::bigint * interval '1 millisecond')) \
                 OR (status = 'failed' \
                     AND \"finishedAt\" < now() - ($3::bigint * interval '1 millisecond'))) \
             RETURNING id \
         ), ranked AS ( \
             SELECT id, row_number() OVER \
                 (PARTITION BY status ORDER BY \"finishedAt\" DESC, \"createdAt\" DESC) AS rank \
             FROM core.\"queueJob\" \
             WHERE queue = $1 AND status IN ('completed', 'failed') \
             AND id NOT IN (SELECT id FROM aged) \
         ), overflow AS ( \
             DELETE FROM core.\"queueJob\" \
             WHERE id IN (SELECT id FROM ranked WHERE rank > $4) RETURNING id \
         ) \
         SELECT (SELECT count(*)::bigint FROM aged) + (SELECT count(*)::bigint FROM overflow)",
    )
    .bind(queue.as_str())
    .bind(completed_max_age_milliseconds)
    .bind(failed_max_age_milliseconds)
    .bind(max_count)
    .fetch_one(executor)
    .await?;

    Ok(row.0 as u64)
}

pub async fn reset_failed<'e, E>(executor: E, queue: Queue) -> Result<u64, QueueError>
where
    E: PgExecutor<'e>,
{
    let affected = sqlx::query(
        "UPDATE core.\"queueJob\" SET status = 'waiting', attempts = 0, \
         \"stalledCount\" = 0, \"failedReason\" = NULL, \"finishedAt\" = NULL, \
         \"leaseToken\" = NULL, \"workerId\" = NULL, \"lockedAt\" = NULL, \
         \"runAt\" = now(), \"updatedAt\" = now() \
         WHERE queue = $1 AND status = 'failed'",
    )
    .bind(queue.as_str())
    .execute(executor)
    .await?
    .rows_affected();

    Ok(affected)
}

pub async fn remove<'e, E>(executor: E, job_id: Uuid) -> Result<bool, QueueError>
where
    E: PgExecutor<'e>,
{
    let affected = sqlx::query("DELETE FROM core.\"queueJob\" WHERE id = $1")
        .bind(job_id)
        .execute(executor)
        .await?
        .rows_affected();

    Ok(affected == 1)
}

pub async fn count_active<'e, E>(executor: E, queue: Queue) -> Result<i64, QueueError>
where
    E: PgExecutor<'e>,
{
    let row = sqlx::query_as::<_, (i64,)>(
        "SELECT count(*)::bigint FROM core.\"queueJob\" WHERE queue = $1 AND status = 'active'",
    )
    .bind(queue.as_str())
    .fetch_one(executor)
    .await?;

    Ok(row.0)
}

pub async fn count_started_in_window<'e, E>(
    executor: E,
    queue: Queue,
    window_milliseconds: i64,
) -> Result<i64, QueueError>
where
    E: PgExecutor<'e>,
{
    let row = sqlx::query_as::<_, (i64,)>(
        "SELECT count(*)::bigint FROM core.\"queueJob\" \
         WHERE queue = $1 AND \"startedAt\" > now() - ($2::bigint * interval '1 millisecond')",
    )
    .bind(queue.as_str())
    .bind(window_milliseconds)
    .fetch_one(executor)
    .await?;

    Ok(row.0)
}

pub async fn group_backoff_milliseconds<'e, E>(
    executor: E,
    queue: Queue,
    group_key: &str,
    max: i64,
    window_milliseconds: i64,
) -> Result<u64, QueueError>
where
    E: PgExecutor<'e>,
{
    let row = sqlx::query_as::<_, (i64,)>(
        "SELECT CASE WHEN count(*)::bigint >= $3 THEN GREATEST(0, \
                    floor(extract(epoch FROM (min(\"createdAt\") \
                        + ($4::bigint * interval '1 millisecond') - now())))::bigint \
                ) ELSE 0::bigint END \
         FROM core.\"queueJob\" \
         WHERE queue = $1 AND \"groupKey\" = $2 AND status <> 'failed' \
         AND \"createdAt\" > now() - ($4::bigint * interval '1 millisecond')",
    )
    .bind(queue.as_str())
    .bind(group_key)
    .bind(max)
    .bind(window_milliseconds)
    .fetch_one(executor)
    .await?;

    Ok(row.0.max(0) as u64)
}

fn run_at_expression(placeholder: usize) -> String {
    format!("now() + (${placeholder}::bigint * interval '1 millisecond')")
}
