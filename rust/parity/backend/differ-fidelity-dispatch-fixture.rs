// Synthetic Axum router for the differ-fidelity self-check (NOT compiled into nudge-server).
//
// It reproduces the exact pattern in rust/crates/server/src/rest_metadata/mod.rs:119-143 that made
// the parity instrument blind: routes are registered from `format!`-built strings and an
// `any(...)` dispatcher over a `const PREFIX`, so a scanner that only reads literal
// `.route("...")` string arguments cannot see the served paths. api-surface-diff.py feeds this
// file's text through the same `_PORT_ROUTE_RE` the live scan uses and asserts the entity path is
// INVISIBLE to it (the old behaviour), while the metadata resolver / live behaviour probe still
// classifies the path as served (the new behaviour).

use axum::routing::any;
use axum::Router;

const PREFIX: &str = "/widget/";

pub fn router() -> Router {
    let mut router = Router::new();
    for name in ["gizmos", "sprockets"] {
        // Built at run time: `.route("literal")` scanning cannot resolve these.
        let base = format!("{PREFIX}{name}");
        let item = format!("{base}/{id}", id = "{id}");
        router = router.route(&base, any(dispatch)).route(&item, any(dispatch));
    }
    // The one literal registration the old scanner CAN see — a catch-all under the same prefix.
    router.route("/widget/{*tail}", any(dispatch))
}

async fn dispatch() {}
