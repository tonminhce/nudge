use std::sync::Arc;
use std::sync::OnceLock;
use std::time::Duration;

use rand::Rng;
use redis::aio::MultiplexedConnection;
use redis::Client;
use sqlx::PgPool;
use tokio::sync::watch;
use uuid::Uuid;

use crate::email::config::EmailSendConfig;
use crate::email::queue::{
    email_attempt_has_retry, email_job_id, email_retry_delay_ms, unix_millis, ClaimedEmailJob,
    EmailDeliveryConfig, EmailQueueError, QueuedEmailJob, RedisEmailQueue,
    EMAIL_QUEUE_DEFAULT_DRAIN_TIMEOUT, EMAIL_QUEUE_LEASE_MS, EMAIL_QUEUE_RENEW_INTERVAL,
    EMAIL_QUEUE_WORKER_RESTART_DELAY,
};
use crate::email::sender::send;
use crate::email::templates::RenderedEmail;
use crate::queue::backoff::Backoff;
use crate::queue::job::ClaimedJob;
use crate::queue::job::JobInput;
use crate::queue::job::JobOptions;
use crate::queue::registry::Queue;
use crate::queue::worker::JobOutcome;
use crate::queue::worker::QueueWorker;

pub const EMAIL_QUEUE_POLL_INTERVAL: Duration = Duration::from_millis(250);
pub const EMAIL_QUEUE_PRUNE_INTERVAL: Duration = Duration::from_secs(300);
pub const DURABLE_EMAIL_JOB_NAME: &str = "EmailSenderJob";
pub const DURABLE_EMAIL_RETRY_LIMIT: u32 = 2;
pub const DURABLE_EMAIL_BACKOFF: Backoff = Backoff {
    strategy: crate::queue::backoff::BackoffStrategy::Exponential,
    initial_delay_milliseconds: 5_000,
    jitter: 0.5,
};

struct WorkerHandle {
    queue: RedisEmailQueue,
    shutdown: watch::Sender<bool>,
    finished: watch::Sender<bool>,
}

static EMAIL_WORKER: OnceLock<WorkerHandle> = OnceLock::new();

pub fn queue() -> Option<RedisEmailQueue> {
    EMAIL_WORKER.get().map(|handle| handle.queue.clone())
}

pub fn is_installed() -> bool {
    EMAIL_WORKER.get().is_some()
}

pub fn install(redis: Client, config: &EmailSendConfig, consume: bool) -> bool {
    if tokio::runtime::Handle::try_current().is_err() {
        return false;
    }

    let Some(delivery) = delivery_config(config) else {
        return false;
    };

    let queue = RedisEmailQueue::new(redis);
    let (shutdown, shutdown_rx) = watch::channel(false);
    let (finished, _) = watch::channel(false);

    if consume {
        let finished_tx = finished.clone();
        let worker = EmailWorker {
            queue: queue.clone(),
            worker_id: Uuid::new_v4().to_string(),
            delivery,
        };

        tokio::spawn(async move {
            worker.run(shutdown_rx).await;
            let _ = finished_tx.send(true);
        });
    }

    EMAIL_WORKER
        .set(WorkerHandle {
            queue,
            shutdown,
            finished,
        })
        .is_ok()
}

pub async fn shutdown() -> bool {
    let Some(handle) = EMAIL_WORKER.get() else {
        return false;
    };

    let _ = handle.shutdown.send(true);
    let mut finished = handle.finished.subscribe();

    tokio::time::timeout(EMAIL_QUEUE_DEFAULT_DRAIN_TIMEOUT, async {
        while !*finished.borrow() {
            if finished.changed().await.is_err() {
                return false;
            }
        }

        true
    })
    .await
    .unwrap_or(false)
}

pub async fn register_durable(worker: &Arc<QueueWorker>, config: &EmailSendConfig) -> bool {
    let Some(delivery) = delivery_config(config) else {
        return false;
    };

    worker
        .register(
            Queue::Email,
            DURABLE_EMAIL_JOB_NAME,
            move |job: ClaimedJob, _pool: PgPool| {
                let delivery = delivery.clone();

                async move {
                    let queued = serde_json::from_value::<QueuedEmailJob>(job.row.payload)
                        .map_err(|_| "the queued email payload is not readable".to_string())?;

                    send(&delivery.to_send_config(), &queued.message(&delivery))
                        .await
                        .map_err(|error| error.to_string())?;

                    Ok(JobOutcome::Finished { return_value: None })
                }
            },
        )
        .await;

    true
}

pub async fn enqueue_durable(
    from: Option<&str>,
    to: &str,
    subject: &str,
    rendered: &RenderedEmail,
) -> bool {
    let queued = QueuedEmailJob::new(email_job_id(None), from, to, subject, rendered);
    let Ok(payload) = serde_json::to_value(&queued) else {
        tracing::error!(
            delivery_id = queued.id.as_str(),
            "serialising the durable email job failed"
        );

        return false;
    };
    let input = JobInput::new(Queue::Email, DURABLE_EMAIL_JOB_NAME, &payload).with_options(
        JobOptions::default().with_retry(DURABLE_EMAIL_RETRY_LIMIT, Some(DURABLE_EMAIL_BACKOFF)),
    );

    crate::queue::try_enqueue_job(&input).await
}

struct EmailWorker {
    queue: RedisEmailQueue,
    worker_id: String,
    delivery: EmailDeliveryConfig,
}

impl EmailWorker {
    async fn run(self, mut shutdown: watch::Receiver<bool>) {
        loop {
            if *shutdown.borrow() {
                return;
            }

            let mut connection = match self.queue.connection().await {
                Ok(connection) => connection,
                Err(error) => {
                    tracing::warn!(
                        error_kind = error.log_kind(),
                        "the email delivery queue connection failed"
                    );
                    tokio::time::sleep(EMAIL_QUEUE_WORKER_RESTART_DELAY).await;
                    continue;
                }
            };

            let acquired = self
                .queue
                .acquire_worker_lease(
                    &mut connection,
                    &self.worker_id,
                    unix_millis(),
                    EMAIL_QUEUE_LEASE_MS,
                )
                .await;

            match acquired {
                Ok(true) => {}
                Ok(false) => {
                    tokio::time::sleep(EMAIL_QUEUE_WORKER_RESTART_DELAY).await;
                    continue;
                }
                Err(error) => {
                    tracing::warn!(
                        error_kind = error.log_kind(),
                        "the email delivery worker lease failed"
                    );
                    tokio::time::sleep(EMAIL_QUEUE_WORKER_RESTART_DELAY).await;
                    continue;
                }
            }

            if let Err(error) = self.deliver(&mut connection, &mut shutdown).await {
                tracing::warn!(
                    error_kind = error.log_kind(),
                    "the email delivery worker stopped with an error"
                );
            }

            let _ = self
                .queue
                .release_worker_lease(&mut connection, &self.worker_id)
                .await;
        }
    }

    async fn deliver(
        &self,
        connection: &mut MultiplexedConnection,
        shutdown: &mut watch::Receiver<bool>,
    ) -> Result<(), EmailQueueError> {
        let mut last_prune = unix_millis();

        loop {
            if *shutdown.borrow() {
                return Ok(());
            }

            let now = unix_millis();
            if now.saturating_sub(last_prune) >= EMAIL_QUEUE_PRUNE_INTERVAL.as_millis() as u64 {
                if let Err(error) = self.queue.prune_with_connection(connection, now).await {
                    tracing::warn!(
                        error_kind = error.log_kind(),
                        "pruning the email delivery queue failed"
                    );
                }
                last_prune = now;
            }

            let lease_token = Uuid::new_v4().to_string();
            let claimed = self
                .queue
                .claim_with_connection(connection, now, EMAIL_QUEUE_LEASE_MS, lease_token)
                .await?;

            let Some(claimed) = claimed else {
                tokio::time::sleep(EMAIL_QUEUE_POLL_INTERVAL).await;
                continue;
            };

            if let Err(error) = self.process(connection, &claimed).await {
                tracing::warn!(
                    delivery_id = claimed.job.id.as_str(),
                    error_kind = error.log_kind(),
                    "the email delivery queue update failed"
                );
                return Err(error);
            }
        }
    }

    async fn process(
        &self,
        connection: &mut MultiplexedConnection,
        claimed: &ClaimedEmailJob,
    ) -> Result<(), EmailQueueError> {
        let attempts = claimed.attempts;
        let completed_attempts = attempts + 1;

        let renewer = tokio::spawn(renew_lease(self.queue.clone(), claimed.clone()));
        let outcome = self.deliver_job(claimed).await;
        renewer.abort();

        match outcome {
            Ok(()) => {
                self.queue
                    .complete_with_connection(
                        connection,
                        claimed,
                        completed_attempts,
                        unix_millis(),
                    )
                    .await?;
            }
            Err(error) => {
                tracing::warn!(
                    delivery_id = claimed.job.id.as_str(),
                    attempts = completed_attempts,
                    error_kind = error.log_kind(),
                    "the email delivery attempt failed"
                );

                if email_attempt_has_retry(attempts) {
                    let random = rand::thread_rng().gen_range(0.0..1.0);
                    let delay = email_retry_delay_ms(completed_attempts, random);
                    self.queue
                        .release_with_connection(
                            connection,
                            claimed,
                            completed_attempts,
                            unix_millis(),
                            delay,
                        )
                        .await?;
                } else {
                    self.queue
                        .fail_with_connection(
                            connection,
                            claimed,
                            completed_attempts,
                            unix_millis(),
                        )
                        .await?;
                }
            }
        }

        Ok(())
    }

    async fn deliver_job(&self, claimed: &ClaimedEmailJob) -> Result<(), EmailQueueError> {
        let message = claimed.job.message(&self.delivery);
        send(&self.delivery.to_send_config(), &message)
            .await
            .map_err(|_| EmailQueueError::Delivery)
    }
}

async fn renew_lease(queue: RedisEmailQueue, claimed: ClaimedEmailJob) {
    let mut connection = match queue.connection().await {
        Ok(connection) => connection,
        Err(_) => return,
    };

    loop {
        tokio::time::sleep(EMAIL_QUEUE_RENEW_INTERVAL).await;
        let renewed = queue
            .renew_with_connection(
                &mut connection,
                &claimed,
                unix_millis(),
                EMAIL_QUEUE_LEASE_MS,
            )
            .await
            .unwrap_or(false);
        if !renewed {
            return;
        }
    }
}

fn delivery_config(config: &EmailSendConfig) -> Option<EmailDeliveryConfig> {
    let smtp = config.smtp.as_ref();

    Some(EmailDeliveryConfig {
        from_name: config.from_name.clone(),
        from_address: config.from_address.clone(),
        driver: config.driver.as_str().to_string(),
        smtp_host: smtp.map(|smtp| smtp.host.clone()),
        smtp_port: smtp.map(|smtp| smtp.port),
        smtp_user: smtp.and_then(|smtp| smtp.auth.as_ref().map(|auth| auth.user.clone())),
        smtp_password: smtp.and_then(|smtp| smtp.auth.as_ref().map(|auth| auth.pass.clone())),
        smtp_secure: smtp.is_some_and(|smtp| smtp.secure),
        smtp_ignore_tls: smtp.is_some_and(|smtp| smtp.ignore_tls),
        smtp_require_tls: smtp.is_some_and(|smtp| smtp.require_tls),
        smtp_name: smtp.and_then(|smtp| smtp.name.clone()),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::email::config::{EmailDriver, EmailSendConfig, SmtpTransportOptions};

    fn config() -> EmailSendConfig {
        EmailSendConfig {
            driver: EmailDriver::Logger,
            from_name: "Nudge".to_string(),
            from_address: "noreply@example.test".to_string(),
            smtp: Some(SmtpTransportOptions {
                host: "smtp.example.test".to_string(),
                port: 587,
                auth: None,
                secure: false,
                ignore_tls: true,
                require_tls: false,
                name: None,
            }),
        }
    }

    #[test]
    fn the_worker_uses_a_single_delivery_attempt_per_claim() {
        assert!(email_attempt_has_retry(0));
        assert!(email_attempt_has_retry(2));
        assert!(!email_attempt_has_retry(3));
    }

    #[test]
    fn the_delivery_config_never_exposes_the_smtp_password() {
        let mut config = config();
        config.smtp.as_mut().unwrap().auth = Some(crate::email::config::SmtpAuth {
            user: "smtp-user".to_string(),
            pass: "smtp-secret".to_string(),
        });

        let rendered = format!("{:?}", config);

        assert!(!rendered.contains("smtp-secret"));
    }

    #[tokio::test]
    async fn the_worker_delivers_a_queued_email_and_records_the_receipt() {
        let Some(url) = crate::test_support::test_redis_url() else {
            return;
        };
        let client = Client::open(url).unwrap();
        let mut connection = client.get_multiplexed_async_connection().await.unwrap();
        let prefix = format!("email-worker-test-{}", Uuid::new_v4());
        let queue = RedisEmailQueue::with_prefix(client.clone(), prefix.clone());
        let delivery = delivery_config(&config()).unwrap();
        let worker = EmailWorker {
            queue: queue.clone(),
            worker_id: Uuid::new_v4().to_string(),
            delivery,
        };
        let (shutdown, shutdown_rx) = watch::channel(false);
        let handle = tokio::spawn(async move { worker.run(shutdown_rx).await });

        let rendered = crate::email::templates::send_email_verification_link_email(
            "https://app.test/verify?token=1",
            "en",
            false,
        );
        let job = crate::email::queue::QueuedEmailJob::new(
            crate::email::queue::email_job_id(None),
            None,
            "user@example.test",
            "Welcome",
            &rendered,
        );
        let job_id = job.id.clone();
        assert!(queue.enqueue(job).await.unwrap().enqueued);

        let receipt = crate::email::queue::completed_receipt_key(&prefix, &job_id);
        let mut delivered = false;
        for _ in 0..200 {
            let exists: i32 = redis::cmd("EXISTS")
                .arg(&receipt)
                .query_async(&mut connection)
                .await
                .unwrap();
            if exists == 1 {
                delivered = true;
                break;
            }
            tokio::time::sleep(Duration::from_millis(25)).await;
        }
        assert!(delivered, "the queued email was not delivered");

        let _ = shutdown.send(true);
        let _ = handle.await;

        let keys: Vec<String> = redis::cmd("KEYS")
            .arg(format!("{prefix}:*"))
            .query_async(&mut connection)
            .await
            .unwrap();
        if !keys.is_empty() {
            redis::cmd("DEL")
                .arg(keys)
                .exec_async(&mut connection)
                .await
                .unwrap();
        }
    }
}
