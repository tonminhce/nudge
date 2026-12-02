use std::time::Duration;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BackoffStrategy {
    Fixed,
    Exponential,
}

impl BackoffStrategy {
    pub fn as_str(self) -> &'static str {
        match self {
            BackoffStrategy::Fixed => "fixed",
            BackoffStrategy::Exponential => "exponential",
        }
    }

    pub fn from_name(name: &str) -> Option<BackoffStrategy> {
        match name {
            "fixed" => Some(BackoffStrategy::Fixed),
            "exponential" => Some(BackoffStrategy::Exponential),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Backoff {
    pub strategy: BackoffStrategy,
    pub initial_delay_milliseconds: u64,
    pub jitter: f64,
}

impl Backoff {
    pub fn fixed(initial_delay_milliseconds: u64) -> Self {
        Self {
            strategy: BackoffStrategy::Fixed,
            initial_delay_milliseconds,
            jitter: 0.0,
        }
    }

    pub fn exponential(initial_delay_milliseconds: u64, jitter: f64) -> Self {
        Self {
            strategy: BackoffStrategy::Exponential,
            initial_delay_milliseconds,
            jitter,
        }
    }

    pub fn without_jitter(self) -> Self {
        Self {
            jitter: 0.0,
            ..self
        }
    }
}

pub fn backoff_ceiling_milliseconds(backoff: Backoff, attempts_made: u32) -> u64 {
    match backoff.strategy {
        BackoffStrategy::Fixed => backoff.initial_delay_milliseconds,
        BackoffStrategy::Exponential => {
            let ceiling = (backoff.initial_delay_milliseconds as f64
                * 2_f64.powf(attempts_made as f64 - 1.0))
            .round();

            if ceiling.is_finite() {
                ceiling as u64
            } else {
                u64::MAX
            }
        }
    }
}

pub fn backoff_delay_milliseconds(backoff: Backoff, attempts_made: u32, random: f64) -> u64 {
    let ceiling = backoff_ceiling_milliseconds(backoff, attempts_made);
    let jitter = backoff.jitter.clamp(0.0, 1.0);

    if jitter <= 0.0 {
        return ceiling;
    }

    let floor = ceiling as f64 * (1.0 - jitter);

    (random.clamp(0.0, 1.0) * ceiling as f64 * jitter + floor).floor() as u64
}

pub fn upstream_backoff_delay(backoff: Backoff, attempts_made: u32) -> Duration {
    use rand::Rng;

    let random = rand::thread_rng().gen_range(0.0..1.0);

    Duration::from_millis(backoff_delay_milliseconds(backoff, attempts_made, random))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exponential_backoff_doubles_the_initial_delay_per_attempt() {
        let backoff = Backoff::exponential(5_000, 0.0);

        assert_eq!(backoff_delay_milliseconds(backoff, 0, 0.5), 2_500);
        assert_eq!(backoff_delay_milliseconds(backoff, 1, 0.5), 5_000);
        assert_eq!(backoff_delay_milliseconds(backoff, 2, 0.5), 10_000);
        assert_eq!(backoff_delay_milliseconds(backoff, 3, 0.5), 20_000);
        assert_eq!(backoff_delay_milliseconds(backoff, 4, 0.0), 40_000);
        assert_eq!(backoff_delay_milliseconds(backoff, 5, 1.0), 80_000);
    }

    #[test]
    fn fixed_backoff_never_grows_with_the_attempt_count() {
        let backoff = Backoff {
            strategy: BackoffStrategy::Fixed,
            initial_delay_milliseconds: 1_000,
            jitter: 0.0,
        };

        for attempts in 1..6 {
            assert_eq!(backoff_delay_milliseconds(backoff, attempts, 0.37), 1_000);
        }
    }

    #[test]
    fn jitter_lands_inside_the_upstream_half_open_band() {
        let backoff = Backoff::exponential(5_000, 0.5);

        assert_eq!(backoff_delay_milliseconds(backoff, 1, 0.0), 2_500);
        assert_eq!(backoff_delay_milliseconds(backoff, 1, 0.5), 3_750);
        assert_eq!(backoff_delay_milliseconds(backoff, 2, 0.0), 5_000);
        assert_eq!(backoff_delay_milliseconds(backoff, 2, 1.0), 10_000);
        assert_eq!(backoff_delay_milliseconds(backoff, 4, 0.5), 30_000);
    }

    #[test]
    fn jitter_below_the_ceiling_survives_absurd_attempt_counts() {
        let backoff = Backoff::exponential(30_000, 0.0);

        assert_eq!(backoff_delay_milliseconds(backoff, 12, 0.0), 30_000 * 2_048);
        assert_eq!(
            backoff_delay_milliseconds(backoff, u32::MAX, 0.0),
            u64::MAX,
            "the attempt counter must not wrap into a shorter delay"
        );
    }

    #[test]
    fn the_sampled_delay_stays_within_the_jitter_band_for_every_attempt() {
        let backoff = Backoff::exponential(5_000, 0.5);

        for attempts in 1..5 {
            let ceiling = backoff_ceiling_milliseconds(backoff, attempts);

            for _ in 0..64 {
                let delay = upstream_backoff_delay(backoff, attempts).as_millis() as u64;

                assert!(
                    (ceiling / 2..=ceiling).contains(&delay),
                    "attempt {attempts} produced {delay} outside [{}, {ceiling}]",
                    ceiling / 2
                );
            }
        }
    }

    #[test]
    fn deferred_workspace_operation_backoff_matches_the_upstream_constant() {
        let backoff = Backoff::exponential(30_000, 0.0);

        assert_eq!(
            backoff_ceiling_milliseconds(backoff, 1),
            crate::workspace_migrations::deferred::INITIAL_BACKOFF_MS
        );
        assert_eq!(
            backoff_delay_milliseconds(backoff, 2, 0.0),
            crate::workspace_migrations::deferred::next_attempt_backoff_ms(2)
        );
        assert_eq!(
            backoff_delay_milliseconds(backoff, 3, 0.0),
            crate::workspace_migrations::deferred::next_attempt_backoff_ms(3)
        );
    }

    #[test]
    fn strategies_round_trip_through_the_upstream_strings() {
        assert_eq!(BackoffStrategy::Fixed.as_str(), "fixed");
        assert_eq!(BackoffStrategy::Exponential.as_str(), "exponential");
        assert_eq!(
            BackoffStrategy::from_name("exponential"),
            Some(BackoffStrategy::Exponential)
        );
        assert_eq!(BackoffStrategy::from_name("linear"), None);
    }
}
