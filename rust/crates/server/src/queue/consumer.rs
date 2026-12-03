use std::sync::OnceLock;

use tracing::warn;

pub const QUEUE_CONSUMER_ENV: &str = "NUDGE_QUEUE_CONSUMER";
pub const MAX_NAMESPACE_LEN: usize = 32;

static NAMESPACE: OnceLock<Option<String>> = OnceLock::new();

pub fn is_valid_namespace(raw: &str) -> bool {
    !raw.is_empty()
        && raw.len() <= MAX_NAMESPACE_LEN
        && raw
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-' || byte == b'_')
}

fn namespace() -> Option<&'static str> {
    NAMESPACE
        .get_or_init(|| {
            let raw = std::env::var(QUEUE_CONSUMER_ENV).unwrap_or_default();
            let raw = raw.trim();

            if raw.is_empty() {
                return None;
            }
            if !is_valid_namespace(raw) {
                warn!(
                    consumer = raw,
                    max_len = MAX_NAMESPACE_LEN,
                    "ignoring a queue consumer namespace that is not [A-Za-z0-9_-]"
                );

                return None;
            }

            Some(raw.to_string())
        })
        .as_deref()
}

pub fn join(prefix: &str, space: Option<&str>) -> String {
    match space {
        Some(space) => format!("{prefix}:{space}"),
        None => prefix.to_string(),
    }
}

pub fn namespaced(prefix: &str) -> String {
    join(prefix, namespace())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_absent_namespace_leaves_the_key_layout_untouched() {
        assert_eq!(
            join("nudge:webhook:delivery:v1", None),
            "nudge:webhook:delivery:v1"
        );
    }

    #[test]
    fn a_namespace_lands_between_the_prefix_and_the_suffix() {
        assert_eq!(
            join("nudge:webhook:delivery:v1", Some("worker-a")),
            "nudge:webhook:delivery:v1:worker-a"
        );
    }

    #[test]
    fn only_a_key_safe_namespace_is_accepted() {
        assert!(is_valid_namespace("worker-a"));
        assert!(is_valid_namespace("Stage_2"));
        assert!(is_valid_namespace(&"x".repeat(MAX_NAMESPACE_LEN)));
        assert!(!is_valid_namespace(""));
        assert!(!is_valid_namespace(&"x".repeat(MAX_NAMESPACE_LEN + 1)));
        assert!(!is_valid_namespace("worker a"));
        assert!(!is_valid_namespace("worker:a"));
        assert!(!is_valid_namespace("worker*"));
        assert!(!is_valid_namespace("wörker"));
    }

    #[test]
    fn the_deployed_namespace_is_the_shared_default_until_the_env_names_one() {
        let expected = join(
            "nudge:webhook:delivery:v1",
            std::env::var(QUEUE_CONSUMER_ENV)
                .ok()
                .map(|raw| raw.trim().to_string())
                .filter(|raw| is_valid_namespace(raw))
                .as_deref(),
        );

        assert_eq!(namespaced("nudge:webhook:delivery:v1"), expected);
    }
}
