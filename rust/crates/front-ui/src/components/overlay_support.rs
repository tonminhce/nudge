#[cfg(target_arch = "wasm32")]
use std::cell::RefCell;
#[cfg(target_arch = "wasm32")]
use std::sync::atomic::{AtomicUsize, Ordering};

#[cfg(target_arch = "wasm32")]
use leptos::leptos_dom::helpers::{window_event_listener_untyped, WindowListenerHandle};
#[cfg(target_arch = "wasm32")]
use leptos::portal::Portal;
#[cfg(target_arch = "wasm32")]
use leptos::prelude::{IntoView, Set, Signal};
use leptos::wasm_bindgen::JsCast;
#[cfg(target_arch = "wasm32")]
use leptos::web_sys::{Document, KeyboardEvent, Window};
use leptos::web_sys::{Element, Event, HtmlElement};

#[cfg(target_arch = "wasm32")]
type HiddenBackgrounds = Vec<(Element, Option<String>, bool)>;

#[cfg(target_arch = "wasm32")]
thread_local! {
    static BODY_OVERFLOW: RefCell<Option<String>> = const { RefCell::new(None) };
    static OVERLAY_STACK: RefCell<Vec<u64>> = const { RefCell::new(Vec::new()) };
    static MODAL_BACKGROUND: RefCell<Vec<(u64, HiddenBackgrounds)>> =
        const { RefCell::new(Vec::new()) };
}

#[cfg(target_arch = "wasm32")]
const OVERLAY_CHANGED_EVENT: &str = "nudge:overlay-changed";

#[cfg(target_arch = "wasm32")]
static SCROLL_LOCKS: AtomicUsize = AtomicUsize::new(0);
#[cfg(target_arch = "wasm32")]
static NEXT_OVERLAY_ID: AtomicUsize = AtomicUsize::new(1);

#[cfg(target_arch = "wasm32")]
pub(crate) fn window() -> Option<Window> {
    leptos::web_sys::window()
}

#[cfg(target_arch = "wasm32")]
pub(crate) fn prefers_reduced_motion() -> bool {
    window()
        .and_then(|window| {
            window
                .match_media("(prefers-reduced-motion: reduce)")
                .ok()
                .flatten()
        })
        .is_some_and(|query| query.matches())
}

#[cfg(target_arch = "wasm32")]
pub(crate) fn document() -> Option<Document> {
    window().and_then(|window| window.document())
}

#[cfg(target_arch = "wasm32")]
pub(crate) fn overlay_portal(
    children: impl Fn() -> leptos::prelude::AnyView + Send + Sync + 'static,
) -> impl IntoView {
    use leptos::children::{ToChildren, TypedChildrenFn};
    let children = TypedChildrenFn::<leptos::prelude::AnyView>::to_children(children);
    Portal(
        leptos::portal::PortalProps::builder()
            .children(children)
            .build(),
    )
}

#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn overlay_portal(
    children: impl Fn() -> leptos::prelude::AnyView + Send + Sync + 'static,
) -> leptos::prelude::AnyView {
    children()
}

#[cfg(target_arch = "wasm32")]
pub(crate) fn focusable_elements(container: &Element) -> Vec<HtmlElement> {
    let Ok(elements) = container.query_selector_all(
            "a[href],area[href],button:not([disabled]),input:not([disabled]):not([type='hidden']),select:not([disabled]),textarea:not([disabled]),iframe,object,embed,[contenteditable='true'],[tabindex]:not([tabindex='-1'])",
        )
    else {
        return Vec::new();
    };
    let mut focusable = Vec::new();
    for index in 0..elements.length() {
        let Some(element) = elements.item(index) else {
            continue;
        };
        let Some(element) = element.dyn_into::<HtmlElement>().ok() else {
            continue;
        };
        let rect = element.get_bounding_client_rect();
        if !element.is_connected()
            || (rect.width() == 0.0 && rect.height() == 0.0)
            || element.get_attribute("aria-hidden").as_deref() == Some("true")
            || element.get_attribute("hidden").is_some()
            || element.closest("[inert]").ok().flatten().is_some()
            || element
                .closest("fieldset[disabled]")
                .ok()
                .flatten()
                .is_some()
            || element
                .get_attribute("tabindex")
                .and_then(|value| value.parse::<i32>().ok())
                .is_some_and(|index| index < 0)
        {
            continue;
        }
        let hidden = window()
            .and_then(|window| window.get_computed_style(&element).ok().flatten())
            .is_some_and(|style| {
                style.get_property_value("display").ok().as_deref() == Some("none")
                    || matches!(
                        style.get_property_value("visibility").ok().as_deref(),
                        Some("hidden" | "collapse")
                    )
            });
        if hidden {
            continue;
        }
        focusable.push(element);
    }
    focusable
}

#[cfg(target_arch = "wasm32")]
pub(crate) fn focus_first(container: &Element) {
    let focusable = focusable_elements(container);
    if let Some(autofocus) = focusable
        .iter()
        .find(|element| element.has_attribute("autofocus"))
    {
        let _ = autofocus.focus();
        return;
    }
    if let Some(first) = focusable.first() {
        let _ = first.focus();
        return;
    }
    if let Ok(container) = container.clone().dyn_into::<HtmlElement>() {
        let _ = container.focus();
    }
}

#[cfg(target_arch = "wasm32")]
pub(crate) fn trap_focus(event: &KeyboardEvent, container: &Element) {
    if keyboard_key(event.as_ref()).as_deref() != Some("Tab") {
        return;
    }
    let focusable = focusable_elements(container);
    let Some(first) = focusable.first() else {
        event.prevent_default();
        if let Ok(container) = container.clone().dyn_into::<HtmlElement>() {
            let _ = container.focus();
        }
        return;
    };
    let last = focusable.last().cloned();
    let active = document()
        .and_then(|document| document.active_element())
        .and_then(|element| element.dyn_into::<HtmlElement>().ok());
    let active_is_first = active.as_ref().is_some_and(|active| active == first);
    let active_is_last = last
        .as_ref()
        .is_some_and(|last| active.as_ref() == Some(last));
    let active_inside = active
        .as_ref()
        .is_some_and(|active| focusable.iter().any(|focusable| focusable == active));

    if event.shift_key() && (active_is_first || !active_inside) {
        event.prevent_default();
        if let Some(last) = last {
            let _ = last.focus();
        }
    } else if !event.shift_key() && (active_is_last || !active_inside) {
        event.prevent_default();
        let _ = first.focus();
    }
}

#[cfg(target_arch = "wasm32")]
pub(crate) fn restore_focus(previous: Option<Element>) {
    if let Some(previous) = previous.and_then(|element| element.dyn_into::<HtmlElement>().ok()) {
        if previous.is_connected() {
            let _ = previous.focus();
        }
    }
}

pub(crate) fn keyboard_key(event: &Event) -> Option<String> {
    js_sys::Reflect::get(
        event.as_ref(),
        &leptos::wasm_bindgen::JsValue::from_str("key"),
    )
    .ok()
    .and_then(|value| value.as_string())
}

pub(crate) fn is_editable_target(target: Option<Element>) -> bool {
    let Some(target) = target else {
        return false;
    };
    if let Ok(input) = target.clone().dyn_into::<HtmlElement>() {
        if input.is_content_editable() {
            return true;
        }
    }
    let tag = target.tag_name().to_lowercase();
    matches!(tag.as_str(), "input" | "textarea" | "select")
        || target
            .closest("[contenteditable='true'],[role='textbox']")
            .ok()
            .flatten()
            .is_some()
}

#[cfg(target_arch = "wasm32")]
pub fn next_overlay_id() -> u64 {
    NEXT_OVERLAY_ID.fetch_add(1, Ordering::SeqCst) as u64
}

#[cfg(target_arch = "wasm32")]
fn notify_overlay_changed() {
    if let (Some(window), Ok(event)) = (window(), Event::new(OVERLAY_CHANGED_EVENT)) {
        let _ = window.dispatch_event(&event);
    }
}

#[cfg(target_arch = "wasm32")]
pub fn push_overlay(id: u64) {
    OVERLAY_STACK.with(|stack| {
        let mut stack = stack.borrow_mut();
        if !stack.contains(&id) {
            stack.push(id);
        }
    });
    notify_overlay_changed();
}

#[cfg(target_arch = "wasm32")]
pub fn remove_overlay(id: u64) {
    OVERLAY_STACK.with(|stack| stack.borrow_mut().retain(|entry| *entry != id));
    notify_overlay_changed();
}

#[cfg(target_arch = "wasm32")]
pub fn is_top_overlay(id: u64) -> bool {
    OVERLAY_STACK.with(|stack| stack.borrow().last().copied() == Some(id))
}

#[cfg(target_arch = "wasm32")]
pub fn has_open_overlay() -> bool {
    OVERLAY_STACK.with(|stack| !stack.borrow().is_empty())
}

#[cfg(not(target_arch = "wasm32"))]
pub fn has_open_overlay() -> bool {
    false
}

#[cfg(target_arch = "wasm32")]
pub fn overlay_top_signal(id: u64) -> (Signal<bool>, WindowListenerHandle) {
    let (top, set_top) = leptos::prelude::signal(is_top_overlay(id));
    let handle = window_event_listener_untyped(OVERLAY_CHANGED_EVENT, move |_| {
        set_top.set(is_top_overlay(id));
    });
    (top.into(), handle)
}

#[cfg(target_arch = "wasm32")]
pub fn hide_modal_background(id: u64, popup: &Element) {
    let Some(document) = document() else {
        return;
    };
    let Some(body) = document.body() else {
        return;
    };
    let mut portal = popup.clone();
    let container = loop {
        let Some(parent) = portal.parent_element() else {
            return;
        };
        if parent.is_same_node(Some(&body)) {
            break portal;
        }
        portal = parent;
    };
    let _ = container.remove_attribute("inert");
    let _ = container.remove_attribute("aria-hidden");
    let mut hidden = Vec::new();
    let already_hidden = MODAL_BACKGROUND
        .with(|background| background.borrow().iter().any(|(entry, _)| *entry == id));
    if already_hidden {
        return;
    }
    for index in 0..body.children().length() {
        let Some(child) = body.children().item(index) else {
            continue;
        };
        if child == container {
            continue;
        }
        hidden.push((
            child.clone(),
            child.get_attribute("aria-hidden"),
            child.has_attribute("inert"),
        ));
        let _ = child.set_attribute("aria-hidden", "true");
        let _ = child.set_attribute("inert", "");
    }
    MODAL_BACKGROUND.with(|background| background.borrow_mut().push((id, hidden)));
}

#[cfg(target_arch = "wasm32")]
pub fn restore_modal_background(id: u64) {
    MODAL_BACKGROUND.with(|background| {
        let mut background = background.borrow_mut();
        let Some(index) = background.iter().position(|(entry, _)| *entry == id) else {
            return;
        };
        let (_, hidden) = background.remove(index);
        for (element, aria_hidden, inert) in hidden {
            if let Some(aria_hidden) = aria_hidden {
                let _ = element.set_attribute("aria-hidden", &aria_hidden);
            } else {
                let _ = element.remove_attribute("aria-hidden");
            }
            if inert {
                let _ = element.set_attribute("inert", "");
            } else {
                let _ = element.remove_attribute("inert");
            }
        }
        for (_, layer) in background.iter() {
            for (element, _, _) in layer {
                let _ = element.set_attribute("aria-hidden", "true");
                let _ = element.set_attribute("inert", "");
            }
        }
    });
}

#[cfg(target_arch = "wasm32")]
pub fn acquire_scroll_lock() {
    if SCROLL_LOCKS.fetch_add(1, Ordering::SeqCst) == 0 {
        let Some(document) = document() else {
            return;
        };
        let Some(body) = document.body() else {
            return;
        };
        BODY_OVERFLOW.with(|overflow| {
            *overflow.borrow_mut() = body.style().get_property_value("overflow").ok();
        });
        let _ = body.style().set_property("overflow", "hidden");
    }
}

#[cfg(target_arch = "wasm32")]
pub fn release_scroll_lock() {
    if SCROLL_LOCKS.fetch_sub(1, Ordering::SeqCst) == 1 {
        let Some(document) = document() else {
            return;
        };
        let Some(body) = document.body() else {
            return;
        };
        BODY_OVERFLOW.with(|overflow| {
            if let Some(previous) = overflow.borrow_mut().take() {
                let _ = body.style().set_property("overflow", &previous);
            } else {
                let _ = body.style().remove_property("overflow");
            }
        });
    }
}
