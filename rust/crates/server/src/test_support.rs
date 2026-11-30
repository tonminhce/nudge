pub(crate) fn test_redis_url() -> Option<String> {
    let required = std::env::var("NUDGE_REQUIRE_REDIS_TESTS").is_ok();

    let Ok(url) = std::env::var("TEST_REDIS_URL") else {
        if required {
            panic!("TEST_REDIS_URL must be set when NUDGE_REQUIRE_REDIS_TESTS is set");
        }

        return None;
    };

    if url.trim().is_empty() {
        if required {
            panic!("TEST_REDIS_URL must not be empty when NUDGE_REQUIRE_REDIS_TESTS is set");
        }

        return None;
    }

    Some(url)
}
