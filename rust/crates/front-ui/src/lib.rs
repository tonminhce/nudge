#![recursion_limit = "512"]

pub mod components;
pub mod gallery;
pub mod icons;
pub mod tokens;

pub const UPSTREAM_TAG: &str = "twenty/v2.61.0";
pub const UPSTREAM_UI_ROOT: &str = "packages/twenty-ui/src";

pub fn spawn_scoped(future: impl std::future::Future<Output = ()> + 'static) {
    leptos::task::spawn_local_scoped_with_cancellation(future);
}
