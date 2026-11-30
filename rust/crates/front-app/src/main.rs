use std::sync::atomic::AtomicBool;
use std::sync::atomic::Ordering;

use leptos::prelude::*;
#[cfg(target_arch = "wasm32")]
use wasm_bindgen::JsCast;
#[cfg(target_arch = "wasm32")]
use wasm_bindgen::JsValue;

mod app;
mod auth;
mod command_menu;
mod head;
mod layout;
mod pages;
mod record_field_editor;
mod record_filters;
mod record_index;
mod record_merge;
mod record_order;
mod record_views;
mod records;
#[cfg(test)]
mod rendered_dom;
mod settings;
mod side_panel;
mod view_query;

use app::App;

static STARTED: AtomicBool = AtomicBool::new(false);

fn start() {
    if STARTED.swap(true, Ordering::SeqCst) {
        return;
    }
    match root_element() {
        Some(root) => mount_to(root, App).forget(),
        None => mount_to_body(App),
    }
}

#[cfg(target_arch = "wasm32")]
fn root_element() -> Option<web_sys::HtmlElement> {
    use wasm_bindgen::JsCast;

    document()
        .get_element_by_id("root")
        .and_then(|element| element.dyn_into::<web_sys::HtmlElement>().ok())
}

#[cfg(not(target_arch = "wasm32"))]
fn root_element() -> Option<web_sys::HtmlElement> {
    None
}

#[cfg(target_arch = "wasm32")]
#[wasm_bindgen::prelude::wasm_bindgen(start)]
pub fn wasm_start() {
    install_panic_hook();
    start();
}

#[cfg(target_arch = "wasm32")]
fn install_panic_hook() {
    std::panic::set_hook(Box::new(|info| {
        let message = format!("{info}");
        let global = js_sys::global().unchecked_into::<js_sys::Object>();
        let Ok(console) = js_sys::Reflect::get(&global, &JsValue::from_str("console")) else {
            return;
        };
        let Ok(error) = js_sys::Reflect::get(&console, &JsValue::from_str("error")) else {
            return;
        };
        let Ok(error) = error.dyn_into::<js_sys::Function>() else {
            return;
        };
        let _ = error.call1(&console, &JsValue::from_str(&message));
    }));
}

fn main() {
    start();
}

#[cfg(test)]
mod tests {
    #[test]
    fn upstream_motion_layer_is_bundled_with_reduced_motion() {
        let css = include_str!("../assets/animations.css");
        assert_eq!(css.matches("@keyframes").count(), 89);
        assert!(css.contains("@keyframes codicon-spin"));
        assert!(css.contains("@keyframes pulse"));
        assert!(css.contains("@keyframes _skeletonShimmer_17v1i_1"));
        assert!(css.contains("@keyframes sonner-fade-in"));
        assert!(css.contains("@keyframes ProseMirror-cursor-blink"));
        assert!(css.contains("prefers-reduced-motion"));
        assert!(css.contains("[data-animation=\"modal\"]"));
    }
}
