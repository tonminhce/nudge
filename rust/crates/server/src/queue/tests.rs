use chrono::Utc;
use serde_json::json;
use serde_json::Value;
use sqlx::PgPool;
use std::sync::atomic::AtomicUsize;
use std::sync::atomic::Ordering;
use std::sync::Arc;
use tokio::sync::Mutex;
use tokio::sync::Semaphore;
use tokio::task::JoinSet;
use uuid::Uuid;

use crate::events::payload::QueueJobState;
use crate::queue::backoff::Backoff;
use crate::queue::error::QueueError;
use crate::queue::error::JOB_QUEUE_MAX_JOB_SIZE_BYTES;
use crate::queue::job::ClaimedJob;
use crate::queue::job::Completion;
use crate::queue::job::EnqueueOutcome;
use crate::queue::job::JobInput;
use crate::queue::job::JobOptions;
use crate::queue::job::JobRow;
use crate::queue::job::ACTIVE;
use crate::queue::job::COMPLETED;
use crate::queue::job::DELAYED;
use crate::queue::job::FAILED;
use crate::queue::job::WAITING;
use crate::queue::registry::Queue;
use crate::queue::store;
use crate::queue::worker::JobOutcome;
use crate::queue::worker::QueueWorker;

static QUEUE_TEST_LOCK: Mutex<()> = Mutex::const_new(());

async fn database() -> Option<PgPool> {
    let url = std::env::var("NUDGE_TEST_DATABASE_URL").ok()?;

    crate::workspace_migrations::ddl::test_support::migrate_core(&url)
        .await
        .expect("running the core migrations for the queue tests");

    Some(
        PgPool::connect(&url)
            .await
            .expect("connecting for the queue tests"),
    )
}

async fn clear(pool: &PgPool, job_name: &str) {
    sqlx::query("DELETE FROM core.\"queueJob\" WHERE name = $1")
        .bind(job_name)
        .execute(pool)
        .await
        .expect("clearing the fixture job rows");
}

async fn rows_named(pool: &PgPool, job_name: &str) -> Vec<JobRow> {
    sqlx::query_as::<_, JobRow>(
        "SELECT * FROM core.\"queueJob\" WHERE name = $1 ORDER BY \"createdAt\" ASC",
    )
    .bind(job_name)
    .fetch_all(pool)
    .await
    .expect("reading the fixture job rows")
}

fn payload(seed: &str) -> Value {
    json!({ "seed": seed, "to": ["user@target.test"] })
}

async fn enqueue(
    pool: &PgPool,
    queue: Queue,
    job_name: &str,
    options: JobOptions,
) -> EnqueueOutcome {
    let data = payload(job_name);
    let input = JobInput::new(queue, job_name, &data).with_options(options);

    store::enqueue(pool, &input)
        .await
        .unwrap_or_else(|error| panic!("enqueueing {job_name}: {error}"))
}

async fn claim_named(pool: &PgPool, queue: Queue, job_name: &str, worker_id: &str) -> ClaimedJob {
    let mut connection = pool.acquire().await.expect("a pool connection");
    let lease = Uuid::new_v4().simple().to_string();
    let claimed = store::claim(&mut *connection, queue, worker_id, &lease, 16, &[job_name])
        .await
        .expect("claiming a job");

    claimed
        .into_iter()
        .find(|job| job.row.name == job_name)
        .unwrap_or_else(|| panic!("{worker_id} did not see the {job_name} row"))
}

async fn job_row(pool: &PgPool, job_id: Uuid) -> JobRow {
    store::fetch(pool, job_id)
        .await
        .expect("reading the job row")
        .expect("the job row exists")
}

#[tokio::test]
async fn two_workers_claiming_the_same_job_produce_exactly_one_winner() {
    let Some(pool) = database().await else {
        return;
    };
    let _guard = QUEUE_TEST_LOCK.lock().await;
    let queue = Queue::Email;
    let job_name = "queue-test-claim-race";

    clear(&pool, job_name).await;

    let EnqueueOutcome::Enqueued { id } =
        enqueue(&pool, queue, job_name, JobOptions::default()).await
    else {
        panic!("the first enqueue must create a job row");
    };

    let first = {
        let pool = pool.clone();

        tokio::spawn(async move {
            let mut connection = pool.acquire().await.expect("a pool connection");

            store::claim(
                &mut *connection,
                queue,
                "worker-one",
                "lease-one",
                16,
                &[job_name],
            )
            .await
            .expect("worker one claims")
        })
    };
    let second = {
        let pool = pool.clone();

        tokio::spawn(async move {
            let mut connection = pool.acquire().await.expect("a pool connection");

            store::claim(
                &mut *connection,
                queue,
                "worker-two",
                "lease-two",
                16,
                &[job_name],
            )
            .await
            .expect("worker two claims")
        })
    };

    let (first_jobs, second_jobs) =
        tokio::time::timeout(std::time::Duration::from_secs(30), async {
            (
                first.await.expect("worker one finished"),
                second.await.expect("worker two finished"),
            )
        })
        .await
        .expect("both claims settle");

    let winners = first_jobs
        .iter()
        .chain(second_jobs.iter())
        .filter(|job| job.id() == id)
        .collect::<Vec<_>>();

    assert_eq!(
        winners.len(),
        1,
        "FOR UPDATE SKIP LOCKED lets exactly one worker win the job"
    );
    assert_eq!(
        first_jobs.len() + second_jobs.len(),
        1,
        "no other row was handed out by either claim"
    );

    let winner = winners.first().expect("one winner");

    assert!(
        matches!(winner.lease_token.as_str(), "lease-one" | "lease-two"),
        "the winner keeps the lease token it sent"
    );

    let row = job_row(&pool, id).await;

    assert_eq!(row.status, ACTIVE, "the winner moved the row to active");
    assert_eq!(row.attempts, 1, "the winning claim consumed one attempt");
    assert!(row.locked_at.is_some());
    assert!(row.started_at.is_some());

    clear(&pool, job_name).await;
}

#[tokio::test]
async fn a_second_claim_of_a_live_lease_finds_nothing() {
    let Some(pool) = database().await else {
        return;
    };
    let _guard = QUEUE_TEST_LOCK.lock().await;
    let queue = Queue::Webhook;
    let job_name = "queue-test-live-lease";

    clear(&pool, job_name).await;

    let EnqueueOutcome::Enqueued { id } =
        enqueue(&pool, queue, job_name, JobOptions::default()).await
    else {
        panic!("the fixture enqueue must create a job row");
    };

    let claimed = claim_named(&pool, queue, job_name, "worker-one").await;
    let mut connection = pool.acquire().await.expect("a pool connection");
    let contended = store::claim(
        &mut *connection,
        queue,
        "worker-two",
        "lease-two",
        16,
        &[job_name],
    )
    .await
    .expect("the second claim runs");

    assert!(
        contended.iter().all(|job| job.id() != id),
        "the claim guard on status = 'active' hides a job under a live lease"
    );

    let row = job_row(&pool, id).await;

    assert_eq!(row.worker_id.as_deref(), Some("worker-one"));
    assert_eq!(
        row.lease_token.as_deref(),
        Some(claimed.lease_token.as_str())
    );
    assert_eq!(row.attempts, 1);

    clear(&pool, job_name).await;
}

#[tokio::test]
async fn an_exhausted_job_is_terminal_failed_with_its_attempts_persisted() {
    let Some(pool) = database().await else {
        return;
    };
    let _guard = QUEUE_TEST_LOCK.lock().await;
    let queue = Queue::Webhook;
    let job_name = "queue-test-attempt-ceiling";
    let options = JobOptions::default().with_retry(3, Some(Backoff::fixed(0)));

    clear(&pool, job_name).await;

    let EnqueueOutcome::Enqueued { id } = enqueue(&pool, queue, job_name, options).await else {
        panic!("the fixture enqueue must create a job row");
    };

    let mut observed = Vec::new();

    for attempt in 1..=4 {
        let job = claim_named(&pool, queue, job_name, "worker").await;

        assert_eq!(job.attempts(), attempt, "the claim stamps the attempt");

        let completion = store::fail(&pool, &job, &format!("receiver rejected {attempt}"), 1.0)
            .await
            .expect("failing the attempt");
        let row = job_row(&pool, id).await;

        observed.push((row.status.clone(), row.attempts));

        match (attempt, completion) {
            (1..=3, Completion::Retried { delay_milliseconds }) => {
                assert_eq!(
                    delay_milliseconds, 0,
                    "a zero backoff re-queues the job immediately"
                );
                assert_eq!(row.status, WAITING, "a retry returns the job to waiting");
                assert!(row.lease_token.is_none());
            }
            (4, Completion::Failed) => {
                assert_eq!(row.status, FAILED, "the attempt ceiling closes the job");
            }
            (attempt, other) => panic!("attempt {attempt} settled as {other:?}"),
        }
    }

    assert_eq!(
        observed,
        vec![
            (WAITING.to_string(), 1),
            (WAITING.to_string(), 2),
            (WAITING.to_string(), 3),
            (FAILED.to_string(), 4),
        ],
        "the retry window is exactly one plus the upstream retryLimit of 3"
    );

    let row = job_row(&pool, id).await;

    assert_eq!(row.attempts, 4);
    assert_eq!(row.max_attempts, 4);
    assert!(!row.has_retry_available());
    assert_eq!(row.failed_reason.as_deref(), Some("receiver rejected 4"));
    assert!(row.finished_at.is_some());
    assert!(
        row.lease_token.is_none(),
        "a terminal job releases its lease"
    );
    assert_eq!(row.state(), Some(QueueJobState::Failed));

    let mut connection = pool.acquire().await.expect("a pool connection");
    let reclaimed = store::claim(&mut *connection, queue, "worker", "lease", 16, &[job_name])
        .await
        .expect("claiming after the ceiling");

    assert!(
        reclaimed.iter().all(|job| job.id() != id),
        "a failed row is outside the claimable statuses"
    );

    clear(&pool, job_name).await;
}

#[tokio::test]
async fn the_persisted_retry_delay_follows_the_upstream_backoff_curve() {
    let Some(pool) = database().await else {
        return;
    };
    let _guard = QUEUE_TEST_LOCK.lock().await;
    let queue = Queue::Email;
    let job_name = "queue-test-backoff-curve";
    let options = JobOptions::default().with_retry(3, Some(Backoff::exponential(5_000, 0.0)));

    clear(&pool, job_name).await;

    let EnqueueOutcome::Enqueued { id } = enqueue(&pool, queue, job_name, options).await else {
        panic!("the fixture enqueue must create a job row");
    };

    let curve = [5_000_i64, 10_000, 20_000];

    for (index, expected_delay) in curve.iter().enumerate() {
        let job = claim_named(&pool, queue, job_name, "worker").await;
        let completion = store::fail(&pool, &job, "smtp refused", 1.0)
            .await
            .expect("failing the attempt");
        let row = job_row(&pool, id).await;
        let Completion::Retried { delay_milliseconds } = completion else {
            panic!(
                "attempt {} must retry, settled as {completion:?}",
                index + 1
            );
        };

        assert_eq!(
            delay_milliseconds,
            *expected_delay as u64,
            "attempt {} uses the upstream exponential curve",
            index + 1
        );
        assert_eq!(
            row.status, DELAYED,
            "a non-zero backoff parks the job in delayed"
        );

        let lead = (row.run_at - Utc::now()).num_milliseconds();

        assert!(
            (expected_delay - 400..=expected_delay + 400).contains(&lead),
            "attempt {} scheduled runAt {lead}ms ahead, expected {expected_delay}ms",
            index + 1
        );

        let mut connection = pool.acquire().await.expect("a pool connection");
        let early = store::claim(&mut *connection, queue, "worker", "lease", 16, &[job_name])
            .await
            .expect("claiming before the delay");

        assert!(
            early.iter().all(|job| job.id() != id),
            "the delay guard on runAt <= now() keeps the parked job unclaimable"
        );

        sqlx::query("UPDATE core.\"queueJob\" SET \"runAt\" = now() WHERE id = $1")
            .bind(id)
            .execute(&pool)
            .await
            .expect("moving the delay window");
    }

    let job = claim_named(&pool, queue, job_name, "worker").await;

    assert_eq!(job.attempts(), 4);

    let completion = store::fail(&pool, &job, "smtp refused", 1.0)
        .await
        .expect("the fourth failure settles");
    let row = job_row(&pool, id).await;

    assert_eq!(completion, Completion::Failed);
    assert_eq!(row.status, FAILED);
    assert_eq!(row.attempts, 4);

    clear(&pool, job_name).await;
}

#[tokio::test]
async fn a_stale_claim_is_requeued_without_losing_the_job() {
    let Some(pool) = database().await else {
        return;
    };
    let _guard = QUEUE_TEST_LOCK.lock().await;
    let queue = Queue::Email;
    let job_name = "queue-test-stale-requeue";

    clear(&pool, job_name).await;

    let EnqueueOutcome::Enqueued { id } = enqueue(
        &pool,
        queue,
        job_name,
        JobOptions::default().with_retry(1, Some(Backoff::fixed(0))),
    )
    .await
    else {
        panic!("the fixture enqueue must create a job row");
    };

    claim_named(&pool, queue, job_name, "dead-worker").await;

    sqlx::query(
        "UPDATE core.\"queueJob\" SET \"lockedAt\" = now() - interval '40 seconds' WHERE id = $1",
    )
    .bind(id)
    .execute(&pool)
    .await
    .expect("backdating the abandoned lease");

    let recovery = store::recover_stale(&pool, queue, queue.worker_options())
        .await
        .expect("recovering stale jobs");

    assert_eq!(
        recovery.requeued, 1,
        "a lease older than lockDuration with retry budget returns to waiting"
    );
    assert_eq!(recovery.failed, 0);

    let row = job_row(&pool, id).await;

    assert_eq!(row.status, WAITING);
    assert_eq!(
        row.attempts, 1,
        "the abandoned attempt stays counted so a repeatedly stalled job cannot run forever"
    );
    assert_eq!(row.stalled_count, 1);
    assert!(row.lease_token.is_none());
    assert!(row.worker_id.is_none());
    assert_eq!(row.failed_reason.as_deref(), Some(store::STALE_JOB_ERROR));

    let reclaimed = claim_named(&pool, queue, job_name, "live-worker").await;
    let completion = store::complete(&pool, &reclaimed, Some("delivered"))
        .await
        .expect("completing the recovered job");
    let row = job_row(&pool, id).await;

    assert_eq!(completion, Completion::Completed);
    assert_eq!(row.status, COMPLETED);
    assert_eq!(
        row.attempts, 2,
        "the recovered job is claimed as a second attempt"
    );
    assert_eq!(row.return_value.as_deref(), Some("delivered"));
    assert_eq!(row.state(), Some(QueueJobState::Completed));

    clear(&pool, job_name).await;
}

#[tokio::test]
async fn a_stalled_job_past_the_stall_ceiling_fails() {
    let Some(pool) = database().await else {
        return;
    };
    let _guard = QUEUE_TEST_LOCK.lock().await;
    let queue = Queue::Email;
    let job_name = "queue-test-stall-ceiling";

    clear(&pool, job_name).await;

    let EnqueueOutcome::Enqueued { id } = enqueue(
        &pool,
        queue,
        job_name,
        JobOptions::default().with_retry(3, Some(Backoff::fixed(0))),
    )
    .await
    else {
        panic!("the fixture enqueue must create a job row");
    };

    claim_named(&pool, queue, job_name, "dead-worker").await;

    sqlx::query(
        "UPDATE core.\"queueJob\" SET \"lockedAt\" = now() - interval '40 seconds', \
         \"stalledCount\" = 1 WHERE id = $1",
    )
    .bind(id)
    .execute(&pool)
    .await
    .expect("marking the job as previously stalled");

    let recovery = store::recover_stale(&pool, queue, queue.worker_options())
        .await
        .expect("recovering stale jobs");

    assert_eq!(
        recovery.failed, 1,
        "maxStalledCount of 1 for email-queue closes a second stall"
    );
    assert_eq!(recovery.requeued, 0);

    let row = job_row(&pool, id).await;

    assert_eq!(row.status, FAILED);
    assert_eq!(row.stalled_count, 2);
    assert_eq!(
        row.attempts, 1,
        "the stall ceiling fails the job at its current attempt"
    );
    assert_eq!(row.failed_reason.as_deref(), Some(store::STALE_JOB_ERROR));
    assert!(row.finished_at.is_some());

    clear(&pool, job_name).await;
}

#[tokio::test]
async fn a_crash_after_claim_before_complete_leaves_the_job_recoverable() {
    let Some(pool) = database().await else {
        return;
    };
    let _guard = QUEUE_TEST_LOCK.lock().await;
    let queue = Queue::ContactCreation;
    let job_name = "queue-test-crash-after-claim";

    clear(&pool, job_name).await;

    let EnqueueOutcome::Enqueued { id } = enqueue(
        &pool,
        queue,
        job_name,
        JobOptions::default().with_retry(3, Some(Backoff::fixed(0))),
    )
    .await
    else {
        panic!("the fixture enqueue must create a job row");
    };

    let dead = claim_named(&pool, queue, job_name, "crashed-worker").await;

    let row = job_row(&pool, id).await;

    assert_eq!(
        row.status, ACTIVE,
        "the row survives the crash still holding the dead lease"
    );
    assert!(row.is_open());
    assert!(
        store::open_count(&pool, queue)
            .await
            .expect("counting open jobs")
            >= 1,
        "an active job is still open work, not lost work"
    );

    sqlx::query(
        "UPDATE core.\"queueJob\" SET \"lockedAt\" = now() - interval '40 seconds' WHERE id = $1",
    )
    .bind(id)
    .execute(&pool)
    .await
    .expect("waiting out the lock duration");

    let recovery = store::recover_stale(&pool, queue, queue.worker_options())
        .await
        .expect("the recovery sweep runs");

    assert_eq!(recovery.requeued, 1);

    let late = store::complete(&pool, &dead, Some("zombie"))
        .await
        .expect("the dead worker's late write runs");

    assert_eq!(
        late,
        Completion::Ignored,
        "the lease fence rejects the dead worker's late completion"
    );

    let revived = claim_named(&pool, queue, job_name, "new-worker").await;
    let completion = store::complete(&pool, &revived, Some("finally"))
        .await
        .expect("the new worker completes");
    let row = job_row(&pool, id).await;

    assert_eq!(completion, Completion::Completed);
    assert_eq!(row.status, COMPLETED);
    assert_eq!(row.attempts, 2, "the retry ran as a fresh attempt");
    assert_eq!(row.return_value.as_deref(), Some("finally"));
    assert_eq!(row.worker_id.as_deref(), Some("new-worker"));

    clear(&pool, job_name).await;
}

#[tokio::test]
async fn a_transactional_enqueue_disappears_with_its_transaction() {
    let Some(pool) = database().await else {
        return;
    };
    let _guard = QUEUE_TEST_LOCK.lock().await;
    let queue = Queue::Email;
    let job_name = "queue-test-transactional-rollback";

    clear(&pool, job_name).await;

    let data = payload(job_name);
    let input = JobInput::new(queue, job_name, &data);

    let rolled_back = {
        let mut transaction = pool.begin().await.expect("beginning the transaction");
        let outcome = store::enqueue(&mut *transaction, &input)
            .await
            .expect("enqueueing inside the transaction");
        let EnqueueOutcome::Enqueued { id } = outcome else {
            panic!("the transactional enqueue must return the new id");
        };

        let inside = store::fetch(&mut *transaction, id)
            .await
            .expect("reading inside the transaction")
            .expect("the row is visible to its own transaction");

        assert_eq!(inside.status, WAITING);

        transaction.rollback().await.expect("rolling back");

        id
    };

    assert!(
        store::fetch(&pool, rolled_back)
            .await
            .expect("reading after the rollback")
            .is_none(),
        "the enqueue is durable only if the caller's transaction commits"
    );

    let committed = {
        let mut transaction = pool
            .begin()
            .await
            .expect("beginning the second transaction");
        let outcome = store::enqueue(&mut *transaction, &input)
            .await
            .expect("enqueueing again inside a transaction");
        let EnqueueOutcome::Enqueued { id } = outcome else {
            panic!("the committed enqueue must return the new id");
        };

        transaction.commit().await.expect("committing");

        id
    };

    let row = job_row(&pool, committed).await;

    assert_eq!(row.status, WAITING);
    assert_eq!(row.queue, queue.as_str());
    assert_eq!(row.name, job_name);
    assert_eq!(row.payload, data);
    assert_eq!(row.priority, crate::queue::registry::DEFAULT_JOB_PRIORITY);
    assert_eq!(row.max_attempts, 1);

    clear(&pool, job_name).await;
}

#[tokio::test]
async fn a_dedupe_key_collides_only_while_the_job_is_open() {
    let Some(pool) = database().await else {
        return;
    };
    let _guard = QUEUE_TEST_LOCK.lock().await;
    let queue = Queue::EventLog;
    let job_name = "queue-test-dedupe";
    let key = format!("dedupe-{job_name}");
    let options = JobOptions::default().with_dedupe_key(key.clone());

    clear(&pool, job_name).await;

    let EnqueueOutcome::Enqueued { id } = enqueue(&pool, queue, job_name, options.clone()).await
    else {
        panic!("the first enqueue must create a job row");
    };
    let duplicate = enqueue(&pool, queue, job_name, options.clone()).await;

    assert_eq!(
        duplicate,
        EnqueueOutcome::Duplicate,
        "UQ_queueJob_queue_dedupeKey_active blocks a second open job"
    );
    assert_eq!(
        rows_named(&pool, job_name).await.len(),
        1,
        "the conflict is resolved without writing a second row"
    );

    let found = store::find_by_dedupe_key(&pool, queue, &key)
        .await
        .expect("looking the dedupe key up")
        .expect("the key resolves");

    assert_eq!(found.id, id);

    let job = claim_named(&pool, queue, job_name, "worker").await;

    assert_eq!(
        store::complete(&pool, &job, None)
            .await
            .expect("completing the job"),
        Completion::Completed
    );

    let after = enqueue(&pool, queue, job_name, options).await;

    assert!(
        after.is_enqueued(),
        "the partial unique index only covers waiting and delayed rows"
    );

    clear(&pool, job_name).await;
}

#[tokio::test]
async fn an_oversized_payload_is_rejected_before_any_row_is_written() {
    let Some(pool) = database().await else {
        return;
    };
    let _guard = QUEUE_TEST_LOCK.lock().await;
    let queue = Queue::Workflow;
    let job_name = "queue-test-oversized-payload";

    clear(&pool, job_name).await;

    let oversized = json!({ "blob": "x".repeat(JOB_QUEUE_MAX_JOB_SIZE_BYTES) });
    let input = JobInput::new(queue, job_name, &oversized);
    let error = store::enqueue(&pool, &input)
        .await
        .expect_err("the size guard must reject the payload");

    assert_eq!(error.code(), "JOB_TOO_LARGE");
    assert_eq!(error.status, 413);
    assert!(
        rows_named(&pool, job_name).await.is_empty(),
        "the size guard runs before the insert"
    );

    let fitting = json!({ "blob": "x".repeat(1_024) });
    let input = JobInput::new(queue, job_name, &fitting);
    let outcome = store::enqueue(&pool, &input)
        .await
        .expect("a payload under the limit is accepted");

    assert!(outcome.is_enqueued());

    clear(&pool, job_name).await;

    let error = QueueError::memory_limit_reached("The job queue is full.");

    assert_eq!(error.status, 429);
    assert_eq!(error.code(), "JOB_QUEUE_MEMORY_LIMIT_REACHED");
}

#[tokio::test]
async fn per_queue_concurrency_holds_the_second_job_until_the_first_finishes() {
    let Some(pool) = database().await else {
        return;
    };
    let _guard = QUEUE_TEST_LOCK.lock().await;
    let queue = Queue::Email;
    let job_name = "queue-test-concurrency";

    clear(&pool, job_name).await;

    let data = payload(job_name);

    for _ in 0..3 {
        let input = JobInput::new(queue, job_name, &data);

        store::enqueue(&pool, &input)
            .await
            .expect("enqueueing a concurrency fixture job");
    }

    let gate = Arc::new(Semaphore::new(0));
    let running = Arc::new(AtomicUsize::new(0));
    let peak = Arc::new(AtomicUsize::new(0));
    let handler_gate = Arc::clone(&gate);
    let handler_running = Arc::clone(&running);
    let handler_peak = Arc::clone(&peak);

    let worker = QueueWorker::new(pool.clone());

    worker
        .register(queue, job_name, move |_job, _pool| {
            let gate = Arc::clone(&handler_gate);
            let running = Arc::clone(&handler_running);
            let peak = Arc::clone(&handler_peak);

            async move {
                let live = running.fetch_add(1, Ordering::AcqRel) + 1;

                peak.fetch_max(live, Ordering::AcqRel);
                let _released = gate.acquire().await.expect("the test releases the gate");
                running.fetch_sub(1, Ordering::AcqRel);

                Ok(JobOutcome::Deferred {
                    delay_milliseconds: 0,
                })
            }
        })
        .await;

    let mut tasks = JoinSet::new();
    let dispatched = worker.poll_queue(&mut tasks, queue).await;

    assert_eq!(dispatched, 1, "email-queue concurrency is 1");

    tokio::time::sleep(std::time::Duration::from_millis(200)).await;

    assert_eq!(
        running.load(Ordering::Acquire),
        1,
        "the single handler slot is busy"
    );

    let second_round = worker.poll_queue(&mut tasks, queue).await;

    assert_eq!(
        second_round, 0,
        "the per-queue semaphore has no free permit while the first job runs"
    );
    assert_eq!(
        rows_named(&pool, job_name)
            .await
            .iter()
            .filter(|job| job.status == WAITING)
            .count(),
        2,
        "the jobs beyond the concurrency limit stay waiting"
    );

    gate.add_permits(4);

    while tasks.join_next().await.is_some() {}

    assert_eq!(peak.load(Ordering::Acquire), 1, "never two jobs at once");
    assert_eq!(running.load(Ordering::Acquire), 0);

    let swept = worker.run_once().await;

    assert_eq!(
        swept, 1,
        "a deferred job returns to waiting and is dispatched again"
    );

    clear(&pool, job_name).await;
}

#[tokio::test]
async fn a_job_without_a_registered_handler_fails_its_attempt() {
    let Some(pool) = database().await else {
        return;
    };
    let _guard = QUEUE_TEST_LOCK.lock().await;
    let queue = Queue::Cron;
    let job_name = "queue-test-no-handler";

    clear(&pool, job_name).await;

    let EnqueueOutcome::Enqueued { id } =
        enqueue(&pool, queue, job_name, JobOptions::default()).await
    else {
        panic!("the fixture enqueue must create a job row");
    };

    let worker = QueueWorker::new(pool.clone());

    worker
        .register(queue, "SomeOtherJob", |_job, _pool| async move {
            Ok(JobOutcome::Finished { return_value: None })
        })
        .await;

    assert!(worker.has_handler(queue, "SomeOtherJob").await);
    assert!(!worker.has_handler(queue, job_name).await);

    let job = claim_named(&pool, queue, job_name, "worker").await;
    let completion = worker
        .handle_job(job)
        .await
        .expect("the worker settles the job");

    assert_eq!(completion, Completion::Failed);

    let row = job_row(&pool, id).await;

    assert_eq!(row.status, FAILED);
    assert_eq!(
        row.failed_reason.as_deref(),
        Some(format!("No worker registered for the {job_name} job").as_str()),
        "the default attempt ceiling of 1 closes the job immediately"
    );

    clear(&pool, job_name).await;
}

#[tokio::test]
async fn completed_and_failed_rows_leave_the_open_counts_and_prune_bounds_them() {
    let Some(pool) = database().await else {
        return;
    };
    let _guard = QUEUE_TEST_LOCK.lock().await;
    let queue = Queue::Billing;
    let job_name = "queue-test-retention";

    clear(&pool, job_name).await;

    let EnqueueOutcome::Enqueued { id: aged } =
        enqueue(&pool, queue, job_name, JobOptions::default()).await
    else {
        panic!("the first fixture enqueue must create a job row");
    };
    let EnqueueOutcome::Enqueued { id: recent } =
        enqueue(&pool, queue, job_name, JobOptions::default()).await
    else {
        panic!("the second fixture enqueue must create a job row");
    };
    let EnqueueOutcome::Enqueued { id: exhausted } = enqueue(
        &pool,
        queue,
        job_name,
        JobOptions::default().with_retry(1, Some(Backoff::fixed(0))),
    )
    .await
    else {
        panic!("the third fixture enqueue must create a job row");
    };

    for (job_id, return_value) in [(aged, "first"), (recent, "second")] {
        let mut connection = pool.acquire().await.expect("a pool connection");
        let job = store::claim(
            &mut *connection,
            queue,
            "worker",
            &format!("lease-{job_id}"),
            1,
            &[job_name],
        )
        .await
        .expect("claiming the completed fixture")
        .into_iter()
        .find(|job| job.id() == job_id)
        .expect("the oldest open row is the one claimed");

        assert_eq!(
            store::complete(&pool, &job, Some(return_value))
                .await
                .expect("completing"),
            Completion::Completed,
            "the lease held by {job_id} is still valid"
        );
    }

    let job = claim_named(&pool, queue, job_name, "worker").await;

    assert_eq!(job.id(), exhausted, "only the retry job is open now");

    assert_eq!(
        store::fail(&pool, &job, "receiver refused", 1.0)
            .await
            .expect("the first failure retries"),
        Completion::Retried {
            delay_milliseconds: 0
        }
    );

    let job = claim_named(&pool, queue, job_name, "worker").await;

    assert_eq!(
        store::fail(&pool, &job, "receiver refused", 1.0)
            .await
            .expect("the second failure settles"),
        Completion::Failed,
        "retryLimit 1 gives an attempt ceiling of 2"
    );

    assert_eq!(
        store::open_count(&pool, queue).await.expect("open count"),
        0,
        "completed and failed rows are outside the open statuses"
    );

    let counts = store::count_by_status(&pool, queue)
        .await
        .expect("status counts");

    assert_eq!(
        counts
            .iter()
            .find(|(status, _)| status == COMPLETED)
            .map(|(_, count)| *count),
        Some(2),
        "both completed rows are retained until they age out"
    );
    assert_eq!(
        counts
            .iter()
            .find(|(status, _)| status == FAILED)
            .map(|(_, count)| *count),
        Some(1)
    );

    let requeued = store::reset_failed(&pool, queue)
        .await
        .expect("replaying the failed queue");

    assert_eq!(requeued, 1);

    let replayed = job_row(&pool, exhausted).await;

    assert_eq!(replayed.status, WAITING);
    assert_eq!(replayed.attempts, 0);
    assert_eq!(replayed.stalled_count, 0);
    assert!(replayed.failed_reason.is_none());
    assert!(replayed.finished_at.is_none());

    let job = claim_named(&pool, queue, job_name, "worker").await;

    assert_eq!(
        store::fail(&pool, &job, "receiver refused again", 1.0)
            .await
            .expect("the replay fails again"),
        Completion::Retried {
            delay_milliseconds: 0
        },
        "the replay starts a fresh retry window"
    );

    let job = claim_named(&pool, queue, job_name, "worker").await;

    assert_eq!(
        store::fail(&pool, &job, "receiver refused twice", 1.0)
            .await
            .expect("the replayed attempt settles"),
        Completion::Failed,
        "the replayed job still stops at the attempt ceiling of 2"
    );

    let EnqueueOutcome::Enqueued { .. } =
        enqueue(&pool, queue, job_name, JobOptions::default()).await
    else {
        panic!("the open fixture enqueue must create a job row");
    };

    sqlx::query(
        "UPDATE core.\"queueJob\" SET \"finishedAt\" = now() - interval '25 hours' WHERE id = $1",
    )
    .bind(aged)
    .execute(&pool)
    .await
    .expect("ageing the completed row");

    let pruned = store::prune(&pool, queue, 14_400_000, 604_800_000, 1)
        .await
        .expect("pruning the retention window");

    assert_eq!(
        pruned, 1,
        "the completed row past the four hour age is removed, the count window keeps one"
    );
    assert!(store::fetch(&pool, aged)
        .await
        .expect("reading the pruned row")
        .is_none());
    assert!(
        store::fetch(&pool, recent)
            .await
            .expect("reading the kept row")
            .is_some(),
        "the newest completed row survives the age pass"
    );

    let overflow = store::prune(&pool, queue, 14_400_000, 604_800_000, 0)
        .await
        .expect("pruning with a zero count window");

    assert_eq!(
        overflow, 2,
        "the per-status count bound removes the newest rows"
    );
    assert!(store::fetch(&pool, recent)
        .await
        .expect("reading")
        .is_none());
    assert_eq!(
        rows_named(&pool, job_name).await.len(),
        1,
        "the open retry job is never pruned"
    );

    clear(&pool, job_name).await;
}

#[tokio::test]
async fn priority_and_group_ordering_drive_the_claim_sequence() {
    let Some(pool) = database().await else {
        return;
    };
    let _guard = QUEUE_TEST_LOCK.lock().await;
    let queue = Queue::Messaging;
    let job_name = "queue-test-priority";
    let group = format!("group-{job_name}");

    clear(&pool, job_name).await;

    let data = payload(job_name);

    for (index, priority) in [5_i32, 1, 9].into_iter().enumerate() {
        let options = JobOptions::default()
            .with_priority(priority)
            .with_group_key(format!("{group}-{index}"));
        let input = JobInput::new(queue, job_name, &data).with_options(options);

        store::enqueue(&pool, &input)
            .await
            .expect("enqueueing a prioritised job");
    }

    let mut connection = pool.acquire().await.expect("a pool connection");
    let claimed = store::claim(&mut *connection, queue, "worker", "lease", 16, &[job_name])
        .await
        .expect("claiming the queue");
    let priorities = claimed
        .iter()
        .filter(|job| job.row.name == job_name)
        .map(|job| job.row.priority)
        .collect::<Vec<_>>();

    assert_eq!(
        priorities,
        vec![1, 5, 9],
        "priority 1 is the most urgent, matching the upstream BullMQ ordering"
    );

    let at_limit =
        store::group_backoff_milliseconds(&pool, queue, &format!("{group}-0"), 1, 60_000)
            .await
            .expect("measuring a group at its limit");

    assert!(
        at_limit > 0,
        "a group that reached its per-window budget is pushed to the end of the window"
    );

    let below_limit =
        store::group_backoff_milliseconds(&pool, queue, "unseen-group-key", 2, 60_000)
            .await
            .expect("measuring an empty group");

    assert_eq!(below_limit, 0, "an empty group starts immediately");

    clear(&pool, job_name).await;
}

#[tokio::test]
async fn progress_updates_and_lease_renewal_are_fenced_to_the_claim() {
    let Some(pool) = database().await else {
        return;
    };
    let _guard = QUEUE_TEST_LOCK.lock().await;
    let queue = Queue::DeleteCascade;
    let job_name = "queue-test-lease-fence";

    clear(&pool, job_name).await;

    let EnqueueOutcome::Enqueued { id } =
        enqueue(&pool, queue, job_name, JobOptions::default()).await
    else {
        panic!("the fixture enqueue must create a job row");
    };

    let job = claim_named(&pool, queue, job_name, "worker").await;

    assert!(
        store::update_progress(&pool, &job, 0.42)
            .await
            .expect("reporting progress"),
        "the live lease accepts a progress write"
    );
    assert!(
        store::renew(&pool, &job).await.expect("renewing the lease"),
        "the live lease renews"
    );

    let row = job_row(&pool, id).await;

    assert_eq!(row.progress, Some(0.42));
    assert_eq!(row.state(), Some(QueueJobState::Active));
    assert_eq!(
        row.to_job_event().expect("an active row has a state").state,
        QueueJobState::Active
    );

    sqlx::query("UPDATE core.\"queueJob\" SET \"leaseToken\" = 'other-worker' WHERE id = $1")
        .bind(id)
        .execute(&pool)
        .await
        .expect("handing the lease to another worker");

    assert!(
        !store::update_progress(&pool, &job, 0.9)
            .await
            .expect("the stale progress write runs"),
        "the lease fence rejects a progress write from the old holder"
    );
    assert!(
        !store::renew(&pool, &job)
            .await
            .expect("the stale renewal runs"),
        "the lease fence rejects a renewal from the old holder"
    );
    assert_eq!(
        store::complete(&pool, &job, None)
            .await
            .expect("the stale complete runs"),
        Completion::Ignored,
        "the lease fence rejects a completion from the old holder"
    );

    let row = job_row(&pool, id).await;

    assert_eq!(row.progress, Some(0.42), "the stale writes changed nothing");
    assert_eq!(row.status, ACTIVE);

    clear(&pool, job_name).await;
}

#[tokio::test]
async fn a_reason_longer_than_the_column_budget_is_truncated() {
    let Some(pool) = database().await else {
        return;
    };
    let _guard = QUEUE_TEST_LOCK.lock().await;
    let queue = Queue::Ai;
    let job_name = "queue-test-reason-budget";

    clear(&pool, job_name).await;

    let EnqueueOutcome::Enqueued { id } =
        enqueue(&pool, queue, job_name, JobOptions::default()).await
    else {
        panic!("the fixture enqueue must create a job row");
    };

    let long_reason = "é".repeat(5_000);
    let job = claim_named(&pool, queue, job_name, "worker").await;
    let completion = store::fail(&pool, &job, &long_reason, 1.0)
        .await
        .expect("failing with a long reason");
    let row = job_row(&pool, id).await;
    let reason = row.failed_reason.expect("the reason is stored");

    assert_eq!(
        completion,
        Completion::Failed,
        "the default attempt ceiling closes the job"
    );
    assert_eq!(row.status, FAILED);
    assert!(
        reason.chars().count() < long_reason.chars().count(),
        "the reason is truncated to the storage budget"
    );
    assert!(reason.ends_with('…'));
    assert!(reason.len() <= 3_901);

    let truncated = store::truncate_reason(&long_reason);

    assert!(truncated.len() <= 3_901, "the truncation is byte safe");
    assert!(std::str::from_utf8(truncated.as_bytes()).is_ok());

    clear(&pool, job_name).await;
}

#[tokio::test]
async fn the_worker_runs_registered_queues_and_drains_on_shutdown() {
    let Some(pool) = database().await else {
        return;
    };
    let _guard = QUEUE_TEST_LOCK.lock().await;
    let queue = Queue::TaskAssigned;
    let job_name = "queue-test-worker-loop";

    clear(&pool, job_name).await;

    let seen = Arc::new(AtomicUsize::new(0));
    let handler_seen = Arc::clone(&seen);
    let completed = Arc::new(std::sync::Mutex::new(Vec::<Uuid>::new()));
    let handler_completed = Arc::clone(&completed);

    let worker = QueueWorker::installed(
        pool.clone(),
        std::time::Duration::from_millis(50),
        std::time::Duration::from_secs(3_600),
    );

    worker
        .register(queue, job_name, move |job: ClaimedJob, _pool: PgPool| {
            let seen = Arc::clone(&handler_seen);
            let completed = Arc::clone(&handler_completed);

            async move {
                seen.fetch_add(1, Ordering::AcqRel);
                completed.lock().expect("the ledger").push(job.id());

                Ok(JobOutcome::Finished {
                    return_value: Some("handled".to_string()),
                })
            }
        })
        .await;

    let EnqueueOutcome::Enqueued { id } =
        enqueue(&pool, queue, job_name, JobOptions::default()).await
    else {
        panic!("the fixture enqueue must create a job row");
    };

    assert_eq!(
        worker.registered_queues().await,
        vec![queue],
        "the worker only consumes queues it has handlers for"
    );

    let running = worker.start();

    let processed = tokio::time::timeout(std::time::Duration::from_secs(30), async {
        loop {
            if seen.load(Ordering::Acquire) >= 1 {
                break completed.lock().expect("the ledger").len();
            }

            tokio::time::sleep(std::time::Duration::from_millis(50)).await;
        }
    })
    .await
    .expect("the worker loop runs the job");

    assert_eq!(processed, 1);

    worker.stop();

    tokio::time::timeout(std::time::Duration::from_secs(30), running)
        .await
        .expect("the worker loop exits")
        .expect("the worker loop task");

    let row = job_row(&pool, id).await;

    assert_eq!(row.status, COMPLETED);
    assert_eq!(row.return_value.as_deref(), Some("handled"));
    assert_eq!(row.worker_id.as_deref(), Some(worker.worker_id()));

    clear(&pool, job_name).await;
}

#[tokio::test]
async fn a_consumer_only_claims_the_job_names_it_registered() {
    let Some(pool) = database().await else {
        return;
    };
    let _guard = QUEUE_TEST_LOCK.lock().await;
    let queue = Queue::Email;
    let alpha_name = "queue-test-scope-alpha";
    let beta_name = "queue-test-scope-beta";

    clear(&pool, alpha_name).await;
    clear(&pool, beta_name).await;

    for name in [alpha_name, beta_name] {
        for _ in 0..2 {
            assert!(
                enqueue(&pool, queue, name, JobOptions::default())
                    .await
                    .is_enqueued(),
                "the {name} fixture row must be written"
            );
        }
    }

    let alpha_ran = Arc::new(std::sync::Mutex::new(Vec::<String>::new()));
    let beta_ran = Arc::new(std::sync::Mutex::new(Vec::<String>::new()));
    let alpha_ledger = Arc::clone(&alpha_ran);
    let beta_ledger = Arc::clone(&beta_ran);

    let alpha = QueueWorker::installed(
        pool.clone(),
        std::time::Duration::from_millis(25),
        std::time::Duration::from_secs(3_600),
    );
    let beta = QueueWorker::installed(
        pool.clone(),
        std::time::Duration::from_millis(25),
        std::time::Duration::from_secs(3_600),
    );

    alpha
        .register(queue, alpha_name, move |job: ClaimedJob, _pool: PgPool| {
            let ledger = Arc::clone(&alpha_ledger);

            async move {
                ledger.lock().expect("the ledger").push(job.row.name);

                Ok(JobOutcome::Finished { return_value: None })
            }
        })
        .await;

    beta.register(queue, beta_name, move |job: ClaimedJob, _pool: PgPool| {
        let ledger = Arc::clone(&beta_ledger);

        async move {
            ledger.lock().expect("the ledger").push(job.row.name);

            Ok(JobOutcome::Finished { return_value: None })
        }
    })
    .await;

    assert_eq!(
        alpha
            .registered_job_names(queue)
            .await
            .iter()
            .map(String::as_str)
            .collect::<Vec<_>>(),
        vec![alpha_name],
        "a consumer advertises only the job names it can run"
    );

    for _ in 0..2 {
        assert_eq!(alpha.run_once().await, 1, "alpha takes one job per round");
        assert_eq!(beta.run_once().await, 1, "beta takes one job per round");
    }

    assert_eq!(
        *alpha_ran.lock().expect("the ledger"),
        vec![alpha_name.to_string(), alpha_name.to_string()],
        "alpha never ran a job name it did not register"
    );
    assert_eq!(
        *beta_ran.lock().expect("the ledger"),
        vec![beta_name.to_string(), beta_name.to_string()],
        "beta never ran a job name it did not register"
    );

    let alpha_rows = rows_named(&pool, alpha_name).await;
    let beta_rows = rows_named(&pool, beta_name).await;

    for row in alpha_rows.iter().chain(beta_rows.iter()) {
        assert_eq!(row.status, COMPLETED, "the {} row settled", row.name);
        assert!(
            row.failed_reason.is_none(),
            "a foreign consumer cannot steal a row it has no handler for and fail it"
        );
    }

    assert!(alpha_rows
        .iter()
        .all(|row| row.worker_id.as_deref() == Some(alpha.worker_id())));
    assert!(beta_rows
        .iter()
        .all(|row| row.worker_id.as_deref() == Some(beta.worker_id())));

    clear(&pool, alpha_name).await;
    clear(&pool, beta_name).await;
}

#[tokio::test]
async fn a_restarted_worker_finishes_work_left_by_the_previous_process() {
    let Some(pool) = database().await else {
        return;
    };
    let _guard = QUEUE_TEST_LOCK.lock().await;
    let url = std::env::var("NUDGE_TEST_DATABASE_URL")
        .expect("the queue tests read the harness database");
    let queue = Queue::Workspace;
    let job_name = "queue-test-restart-handoff";

    clear(&pool, job_name).await;

    let EnqueueOutcome::Enqueued { id } = enqueue(
        &pool,
        queue,
        job_name,
        JobOptions::default().with_retry(1, Some(Backoff::fixed(0))),
    )
    .await
    else {
        panic!("the fixture enqueue must create a job row");
    };

    let started = Arc::new(AtomicUsize::new(0));
    let finished = Arc::new(AtomicUsize::new(0));
    let handler_started = Arc::clone(&started);
    let handler_finished = Arc::clone(&finished);
    let gate = Arc::new(Semaphore::new(0));
    let handler_gate = Arc::clone(&gate);

    let first = QueueWorker::installed(
        pool.clone(),
        std::time::Duration::from_millis(25),
        std::time::Duration::from_secs(3_600),
    );

    first
        .register(queue, job_name, move |_job: ClaimedJob, _pool: PgPool| {
            let gate = Arc::clone(&handler_gate);
            let started = Arc::clone(&handler_started);
            let finished = Arc::clone(&handler_finished);

            async move {
                started.fetch_add(1, Ordering::AcqRel);
                let _permit = gate
                    .acquire()
                    .await
                    .expect("the test never releases the gate");
                finished.fetch_add(1, Ordering::AcqRel);

                Ok(JobOutcome::Finished { return_value: None })
            }
        })
        .await;

    let first_loop = first.start();

    tokio::time::timeout(std::time::Duration::from_secs(30), async {
        while job_row(&pool, id).await.status != ACTIVE {
            tokio::time::sleep(std::time::Duration::from_millis(20)).await;
        }
    })
    .await
    .expect("the first worker takes the job into an active lease");

    assert_eq!(started.load(Ordering::Acquire), 1);

    first_loop.abort();
    drop(first);

    let abandoned = job_row(&pool, id).await;

    assert_eq!(
        abandoned.status, ACTIVE,
        "the row outlives the process that claimed it"
    );
    assert_eq!(abandoned.attempts, 1);
    assert_eq!(
        finished.load(Ordering::Acquire),
        0,
        "the abandoned handler never reported a delivery"
    );

    let restarted = PgPool::connect(&url)
        .await
        .expect("the restarted process opens its own pool");
    let seen = Arc::new(std::sync::Mutex::new(Vec::<Uuid>::new()));
    let handler_seen = Arc::clone(&seen);
    let second = QueueWorker::new(restarted.clone());

    second
        .register(queue, job_name, move |job: ClaimedJob, _pool: PgPool| {
            let seen = Arc::clone(&handler_seen);

            async move {
                seen.lock().expect("the ledger").push(job.id());

                Ok(JobOutcome::Finished {
                    return_value: Some("restarted".to_string()),
                })
            }
        })
        .await;

    sqlx::query(
        "UPDATE core.\"queueJob\" SET \"lockedAt\" = now() - interval '40 seconds' WHERE id = $1",
    )
    .bind(id)
    .execute(&restarted)
    .await
    .expect("aging the abandoned lease past the lock window");

    let recovery = store::recover_stale(&restarted, queue, queue.worker_options())
        .await
        .expect("the restarted worker sweeps");

    assert_eq!(
        recovery.requeued, 1,
        "the restarted process recovers the abandoned row from the table alone"
    );
    assert_eq!(recovery.failed, 0);

    assert_eq!(second.run_once().await, 1);
    assert_eq!(*seen.lock().expect("the ledger"), vec![id]);

    let row = job_row(&pool, id).await;

    assert_eq!(row.status, COMPLETED);
    assert_eq!(row.attempts, 2, "the handoff runs as one further attempt");
    assert_eq!(row.worker_id.as_deref(), Some(second.worker_id()));
    assert_eq!(row.return_value.as_deref(), Some("restarted"));
    assert_eq!(
        started.load(Ordering::Acquire),
        1,
        "the dead handler ran exactly once across both processes"
    );
    assert_eq!(
        store::count_active(&pool, queue)
            .await
            .expect("counting active rows"),
        0,
        "no row is left held by the process that died"
    );

    clear(&pool, job_name).await;
    restarted.close().await;
}

#[tokio::test]
async fn two_replicas_drain_a_shared_queue_without_repeating_a_job() {
    let Some(pool) = database().await else {
        return;
    };
    let _guard = QUEUE_TEST_LOCK.lock().await;
    let queue = Queue::ContactCreation;
    let job_name = "queue-test-two-replicas";
    let job_count = 8usize;

    clear(&pool, job_name).await;

    let mut ids = Vec::new();

    for index in 0..job_count {
        let data = json!({ "seed": format!("{job_name}-{index}"), "to": ["user@target.test"] });
        let input = JobInput::new(queue, job_name, &data);
        let EnqueueOutcome::Enqueued { id } = store::enqueue(&pool, &input)
            .await
            .expect("enqueueing a replica fixture job")
        else {
            panic!("each fixture job writes its own row");
        };

        ids.push(id);
    }

    let ledger = Arc::new(std::sync::Mutex::new(Vec::<(String, Uuid)>::new()));
    let mut workers = Vec::new();
    let mut loops = Vec::new();

    for _ in 0..2 {
        let handler_ledger = Arc::clone(&ledger);
        let worker = QueueWorker::installed(
            pool.clone(),
            std::time::Duration::from_millis(25),
            std::time::Duration::from_secs(3_600),
        );

        worker
            .register(queue, job_name, move |job: ClaimedJob, _pool: PgPool| {
                let ledger = Arc::clone(&handler_ledger);

                async move {
                    ledger
                        .lock()
                        .expect("the ledger")
                        .push((job.row.worker_id.clone().unwrap_or_default(), job.id()));

                    Ok(JobOutcome::Finished { return_value: None })
                }
            })
            .await;

        let running = worker.start();

        workers.push(worker);
        loops.push(running);
    }

    let settled = tokio::time::timeout(std::time::Duration::from_secs(120), async {
        loop {
            let rows = rows_named(&pool, job_name).await;

            if rows.len() == job_count && rows.iter().all(|row| !row.is_open()) {
                break rows;
            }

            tokio::time::sleep(std::time::Duration::from_millis(50)).await;
        }
    })
    .await
    .expect("both replicas drain the shared queue");

    for worker in workers.iter() {
        worker.stop();
    }

    for running in loops {
        tokio::time::timeout(std::time::Duration::from_secs(30), running)
            .await
            .expect("a replica loop exits")
            .expect("a replica loop task");
    }

    let entries = ledger.lock().expect("the ledger").clone();

    assert_eq!(
        entries.len(),
        job_count,
        "the row census ran every job once"
    );

    let unique = entries
        .iter()
        .map(|(_, id)| *id)
        .collect::<std::collections::HashSet<Uuid>>();

    assert_eq!(
        unique.len(),
        job_count,
        "no job was handed to both replicas: {entries:?}"
    );

    for row in settled.iter() {
        assert_eq!(row.status, COMPLETED, "the {} row settled", row.id);
        assert_eq!(row.attempts, 1, "the {} row used one attempt", row.id);

        let owner = entries
            .iter()
            .find(|(_, id)| *id == row.id)
            .expect("every completed row has a ledger entry")
            .0
            .clone();

        assert_eq!(
            row.worker_id.as_deref(),
            Some(owner.as_str()),
            "the row records the replica that actually ran it"
        );
    }

    for id in ids.iter() {
        assert!(
            settled.iter().any(|row| &row.id == id),
            "the fixture row {id} was not lost"
        );
    }

    assert_eq!(
        store::count_active(&pool, queue)
            .await
            .expect("counting active rows"),
        0,
        "no row is left claimed once both replicas stop"
    );

    clear(&pool, job_name).await;
}

#[tokio::test]
async fn a_replica_sweep_leaves_a_live_lease_alone() {
    let Some(pool) = database().await else {
        return;
    };
    let _guard = QUEUE_TEST_LOCK.lock().await;
    let queue = Queue::Calendar;
    let job_name = "queue-test-lease-window";

    clear(&pool, job_name).await;

    let EnqueueOutcome::Enqueued { id } = enqueue(
        &pool,
        queue,
        job_name,
        JobOptions::default().with_retry(1, Some(Backoff::fixed(0))),
    )
    .await
    else {
        panic!("the fixture enqueue must create a job row");
    };

    let holder = claim_named(&pool, queue, job_name, "holding-worker").await;
    let options = queue.worker_options();
    let inside_window = options.lock_duration - std::time::Duration::from_secs(10);

    sqlx::query(
        "UPDATE core.\"queueJob\" SET \"lockedAt\" = now() - ($2::bigint * interval '1 millisecond') \
         WHERE id = $1",
    )
    .bind(id)
    .bind(inside_window.as_millis() as i64)
    .execute(&pool)
        .await
        .expect("aging the lease inside its own lock window");

    let early = store::recover_stale(&pool, queue, options)
        .await
        .expect("the foreign sweep runs");

    assert_eq!(
        early.total(),
        0,
        "a lease inside its lock window is another consumer's live work, not stale work"
    );

    let row = job_row(&pool, id).await;

    assert_eq!(row.status, ACTIVE);
    assert_eq!(row.worker_id.as_deref(), Some("holding-worker"));
    assert_eq!(
        row.stalled_count, 0,
        "the stall counter only moves on a real abandoned lease"
    );
    assert!(
        store::renew(&pool, &holder)
            .await
            .expect("the holder renews its lease"),
        "the holder still owns the row"
    );

    let past_window = options.lock_duration + std::time::Duration::from_secs(10);

    sqlx::query(
        "UPDATE core.\"queueJob\" SET \"lockedAt\" = now() - ($2::bigint * interval '1 millisecond') \
         WHERE id = $1",
    )
    .bind(id)
    .bind(past_window.as_millis() as i64)
    .execute(&pool)
        .await
        .expect("aging the lease past its own lock window");

    let late = store::recover_stale(&pool, queue, options)
        .await
        .expect("the second sweep runs");

    assert_eq!(
        late.requeued, 1,
        "the same row becomes recoverable the moment its lease ages out"
    );
    assert_eq!(
        late.failed, 0,
        "the row still has a retry budget, so the sweep requeues it instead of failing it"
    );
    assert_eq!(
        store::complete(&pool, &holder, None)
            .await
            .expect("the old holder settles"),
        Completion::Ignored,
        "the fence is the row's lease token, which the sweep cleared"
    );

    let claimer = claim_named(&pool, queue, job_name, "second-worker").await;

    assert_eq!(
        store::complete(&pool, &claimer, None)
            .await
            .expect("the new holder settles"),
        Completion::Completed
    );

    let row = job_row(&pool, id).await;

    assert_eq!(row.status, COMPLETED);
    assert_eq!(row.attempts, 2);
    assert_eq!(row.worker_id.as_deref(), Some("second-worker"));

    clear(&pool, job_name).await;
}
