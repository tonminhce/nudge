use std::collections::HashMap;
use std::future::Future;
use std::pin::Pin;
use std::sync::atomic::AtomicBool;
use std::sync::atomic::Ordering;
use std::sync::Arc;
use std::time::Duration;

use sqlx::PgPool;
use tokio::sync::Mutex;
use tokio::sync::OwnedSemaphorePermit;
use tokio::sync::RwLock;
use tokio::sync::Semaphore;
use tokio::task::JoinSet;
use uuid::Uuid;

use crate::queue::error::QueueError;
use crate::queue::job::ClaimedJob;
use crate::queue::job::Completion;
use crate::queue::job::JobRow;
use crate::queue::registry::Queue;
use crate::queue::registry::QUEUE_RETENTION_COMPLETED_MAX_AGE;
use crate::queue::registry::QUEUE_RETENTION_COMPLETED_MAX_COUNT;
use crate::queue::registry::QUEUE_RETENTION_FAILED_MAX_AGE;
use crate::queue::registry::QUEUE_RETENTION_FAILED_MAX_COUNT;
use crate::queue::store;

pub const DEFAULT_POLL_INTERVAL: Duration = Duration::from_millis(250);
pub const DEFAULT_SWEEP_INTERVAL: Duration = Duration::from_millis(5_000);
pub const QUEUE_SHUTDOWN_DRAIN_TIMEOUT: Duration = Duration::from_secs(30);

pub type JobFuture = Pin<Box<dyn Future<Output = JobResult> + Send>>;
pub type JobResult = Result<JobOutcome, String>;
type HandlerRegistry = HashMap<&'static str, HashMap<String, Arc<dyn JobHandler>>>;

#[derive(Debug, Clone, PartialEq)]
pub enum JobOutcome {
    Finished { return_value: Option<String> },
    Deferred { delay_milliseconds: u64 },
}

pub trait JobHandler: Send + Sync {
    fn handle(&self, job: ClaimedJob, pool: PgPool) -> JobFuture;
}

impl<F, Fut> JobHandler for F
where
    F: Fn(ClaimedJob, PgPool) -> Fut + Send + Sync,
    Fut: Future<Output = JobResult> + Send + 'static,
{
    fn handle(&self, job: ClaimedJob, pool: PgPool) -> JobFuture {
        Box::pin((self)(job, pool))
    }
}

pub trait JobObserver: Send + Sync {
    fn job_state_changed(&self, job: &JobRow);
}

pub struct QueueWorker {
    pool: PgPool,
    worker_id: String,
    handlers: RwLock<HandlerRegistry>,
    semaphores: Mutex<HashMap<&'static str, Arc<Semaphore>>>,
    observer: RwLock<Option<Arc<dyn JobObserver>>>,
    stopping: AtomicBool,
    poll_interval: Duration,
    sweep_interval: Duration,
}

impl QueueWorker {
    pub fn new(pool: PgPool) -> Arc<Self> {
        Self::installed(pool, DEFAULT_POLL_INTERVAL, DEFAULT_SWEEP_INTERVAL)
    }

    pub fn installed(pool: PgPool, poll_interval: Duration, sweep_interval: Duration) -> Arc<Self> {
        Arc::new(Self {
            pool,
            worker_id: Uuid::new_v4().simple().to_string(),
            handlers: RwLock::new(HashMap::new()),
            semaphores: Mutex::new(HashMap::new()),
            observer: RwLock::new(None),
            stopping: AtomicBool::new(false),
            poll_interval,
            sweep_interval,
        })
    }

    pub fn worker_id(&self) -> &str {
        &self.worker_id
    }

    pub fn pool(&self) -> &PgPool {
        &self.pool
    }

    pub fn is_stopping(&self) -> bool {
        self.stopping.load(Ordering::Acquire)
    }

    pub async fn register<H>(&self, queue: Queue, job_name: &str, handler: H)
    where
        H: JobHandler + 'static,
    {
        self.handlers
            .write()
            .await
            .entry(queue.as_str())
            .or_default()
            .insert(job_name.to_string(), Arc::new(handler));

        self.semaphores.lock().await.insert(
            queue.as_str(),
            Arc::new(Semaphore::new(queue.worker_options().concurrency)),
        );
    }

    pub async fn registered_queues(&self) -> Vec<Queue> {
        self.handlers
            .read()
            .await
            .keys()
            .filter_map(|name| Queue::from_name(name))
            .collect()
    }

    pub async fn has_handler(&self, queue: Queue, job_name: &str) -> bool {
        self.handlers
            .read()
            .await
            .get(queue.as_str())
            .is_some_and(|by_name| by_name.contains_key(job_name))
    }

    pub async fn registered_job_names(&self, queue: Queue) -> Vec<String> {
        self.handlers
            .read()
            .await
            .get(queue.as_str())
            .map(|by_name| by_name.keys().cloned().collect())
            .unwrap_or_default()
    }

    pub async fn set_observer(&self, observer: Arc<dyn JobObserver>) {
        *self.observer.write().await = Some(observer);
    }

    pub fn start(self: &Arc<Self>) -> tokio::task::JoinHandle<()> {
        let worker = Arc::clone(self);

        tokio::spawn(async move {
            let mut tasks = JoinSet::new();
            let mut sweep = tokio::time::interval(worker.sweep_interval);

            while !worker.stopping.load(Ordering::Acquire) {
                tokio::select! {
                    _ = sweep.tick() => worker.sweep().await,
                    _ = tokio::time::sleep(worker.poll_interval) => {
                        worker.poll(&mut tasks).await;
                    }
                    Some(_) = tasks.join_next(), if !tasks.is_empty() => {}
                }
            }

            while tasks.join_next().await.is_some() {}
        })
    }

    pub fn stop(&self) {
        self.stopping.store(true, Ordering::Release);
    }

    pub async fn poll(self: &Arc<Self>, tasks: &mut JoinSet<()>) -> usize {
        let mut dispatched = 0;

        for queue in self.registered_queues().await {
            dispatched += self.poll_queue(tasks, queue).await;
        }

        dispatched
    }

    pub async fn poll_queue(self: &Arc<Self>, tasks: &mut JoinSet<()>, queue: Queue) -> usize {
        let mut held = self.take_permits(queue).await;

        if held.is_empty() {
            return 0;
        }

        let claimed = match self.claim(queue, held.len() as i64).await {
            Ok(jobs) => jobs,
            Err(error) => {
                tracing::warn!(queue = queue.as_str(), %error, "queue claim failed");

                return 0;
            }
        };

        let dispatched = claimed.len();

        for (job, permit) in claimed.into_iter().zip(held.drain(..)) {
            self.notify(&job.id()).await;
            let worker = Arc::clone(self);

            tasks.spawn(async move {
                let _permit = permit;

                if let Err(error) = worker.handle_job(job).await {
                    tracing::warn!(%error, "queue job finalisation failed");
                }
            });
        }

        dispatched
    }

    pub async fn claim(&self, queue: Queue, limit: i64) -> Result<Vec<ClaimedJob>, QueueError> {
        let owned = self.registered_job_names(queue).await;

        if owned.is_empty() {
            return Ok(Vec::new());
        }

        let names: Vec<&str> = owned.iter().map(String::as_str).collect();
        let mut connection = self.pool.acquire().await?;

        store::claim(
            &mut *connection,
            queue,
            &self.worker_id,
            &Uuid::new_v4().simple().to_string(),
            limit,
            &names,
        )
        .await
    }

    pub async fn run_once(self: &Arc<Self>) -> usize {
        let mut tasks = JoinSet::new();
        let dispatched = self.poll(&mut tasks).await;

        while tasks.join_next().await.is_some() {}

        dispatched
    }

    pub async fn drain_until_idle(self: &Arc<Self>) -> usize {
        let mut processed = 0;

        while !self.is_stopping() {
            let round = self.run_once().await;

            if round == 0 {
                return processed;
            }

            processed += round;
        }

        processed
    }

    pub async fn handle_job(&self, job: ClaimedJob) -> Result<Completion, QueueError> {
        let handler = self
            .handlers
            .read()
            .await
            .get(job.row.queue.as_str())
            .and_then(|by_name| by_name.get(&job.row.name))
            .cloned();

        let completion = match handler {
            Some(handler) => self.execute(&handler, job.clone()).await?,
            None => {
                let mut connection = self.pool.acquire().await?;

                store::fail(
                    &mut *connection,
                    &job,
                    &format!("No worker registered for the {} job", job.row.name),
                    rand::random(),
                )
                .await?
            }
        };

        if completion.is_terminal() {
            self.notify(&job.id()).await;
        }

        Ok(completion)
    }

    async fn execute(
        &self,
        handler: &Arc<dyn JobHandler>,
        job: ClaimedJob,
    ) -> Result<Completion, QueueError> {
        let lock_duration = job
            .row
            .queue()
            .unwrap_or(Queue::Email)
            .worker_options()
            .lock_duration;
        let renewal = tokio::spawn(renew_lease(
            self.pool.clone(),
            job.clone(),
            lock_duration / 2,
        ));
        let outcome = handler.handle(job.clone(), self.pool.clone()).await;

        renewal.abort();

        let mut connection = self.pool.acquire().await?;

        match outcome {
            Ok(JobOutcome::Finished { return_value }) => {
                store::complete(&mut *connection, &job, return_value.as_deref()).await
            }
            Ok(JobOutcome::Deferred { delay_milliseconds }) => {
                store::defer(&mut *connection, &job, delay_milliseconds).await
            }
            Err(reason) => store::fail(&mut *connection, &job, &reason, rand::random()).await,
        }
    }

    async fn notify(&self, job_id: &Uuid) {
        let observer = self.observer.read().await.clone();

        let Some(observer) = observer else {
            return;
        };

        if let Ok(Some(row)) = store::fetch(&self.pool, *job_id).await {
            observer.job_state_changed(&row);
        }
    }

    async fn take_permits(&self, queue: Queue) -> Vec<OwnedSemaphorePermit> {
        let slots = self.claimable_slots(queue).await;

        if slots == 0 {
            return Vec::new();
        }

        let Some(semaphore) = self.semaphores.lock().await.get(queue.as_str()).cloned() else {
            return Vec::new();
        };

        let mut permits = Vec::with_capacity(slots);

        for _ in 0..slots {
            let Ok(permit) = semaphore.clone().try_acquire_owned() else {
                break;
            };

            permits.push(permit);
        }

        permits
    }

    async fn claimable_slots(&self, queue: Queue) -> usize {
        let options = queue.worker_options();
        let mut slots = options.concurrency;
        let Ok(mut connection) = self.pool.acquire().await else {
            return 0;
        };

        if let Some(global) = options.global_concurrency {
            let Ok(active) = store::count_active(&mut *connection, queue).await else {
                return 0;
            };

            slots = slots.min(global.saturating_sub(active as usize));
        }

        if slots == 0 {
            return 0;
        }

        if let Some(limiter) = queue.global_limiter() {
            let Ok(started) = store::count_started_in_window(
                &mut *connection,
                queue,
                limiter.duration.as_millis() as i64,
            )
            .await
            else {
                return 0;
            };

            let used = started.max(0) as usize;

            slots = slots.min(limiter.max as usize - used.min(limiter.max as usize));
        }

        slots
    }

    pub async fn sweep(&self) {
        for queue in self.registered_queues().await {
            let options = queue.worker_options();
            let Ok(mut connection) = self.pool.acquire().await else {
                continue;
            };

            match store::recover_stale(&mut *connection, queue, options).await {
                Ok(recovery) if recovery.total() > 0 => {
                    tracing::info!(
                        queue = queue.as_str(),
                        requeued = recovery.requeued,
                        failed = recovery.failed,
                        "recovered stale queue jobs"
                    );
                }
                Err(error) => {
                    tracing::warn!(queue = queue.as_str(), %error, "stale recovery failed");
                }
                _ => {}
            }

            match store::prune(
                &mut *connection,
                queue,
                QUEUE_RETENTION_COMPLETED_MAX_AGE.as_millis() as i64,
                QUEUE_RETENTION_FAILED_MAX_AGE.as_millis() as i64,
                QUEUE_RETENTION_COMPLETED_MAX_COUNT.max(QUEUE_RETENTION_FAILED_MAX_COUNT),
            )
            .await
            {
                Ok(pruned) if pruned > 0 => {
                    tracing::info!(queue = queue.as_str(), pruned, "pruned expired queue jobs");
                }
                Err(error) => {
                    tracing::warn!(queue = queue.as_str(), %error, "queue retention prune failed");
                }
                _ => {}
            }
        }
    }
}

async fn renew_lease(pool: PgPool, job: ClaimedJob, period: Duration) {
    let mut ticker = tokio::time::interval(period.max(Duration::from_millis(50)));

    loop {
        ticker.tick().await;

        let Ok(mut connection) = pool.acquire().await else {
            return;
        };

        match store::renew(&mut *connection, &job).await {
            Ok(true) => {}
            Ok(false) => return,
            Err(_) => return,
        }
    }
}
