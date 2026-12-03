use leptos::callback::Callable;
use leptos::prelude::*;
#[cfg(target_arch = "wasm32")]
use leptos::wasm_bindgen::closure::Closure;
#[cfg(target_arch = "wasm32")]
use leptos::wasm_bindgen::JsCast;
#[cfg(target_arch = "wasm32")]
use leptos::web_sys::{Event, HtmlElement, MouseEvent};
#[cfg(target_arch = "wasm32")]
use leptos::{ev, leptos_dom::helpers::window_event_listener};
#[cfg(target_arch = "wasm32")]
use std::cell::Cell;
#[cfg(target_arch = "wasm32")]
use std::panic::AssertUnwindSafe;
#[cfg(target_arch = "wasm32")]
use std::rc::Rc;

use crate::components::button::join_classes;
use crate::components::next_dom_id;
#[cfg(target_arch = "wasm32")]
use crate::components::overlay_support::document;
use crate::components::overlay_support::keyboard_key;
use crate::components::overlay_support::overlay_portal;
#[cfg(target_arch = "wasm32")]
use crate::components::overlay_support::window;
#[cfg(target_arch = "wasm32")]
use crate::components::overlay_support::{
    focus_first, is_top_overlay, next_overlay_id, push_overlay, remove_overlay, restore_focus,
};
use crate::components::theme::{color_scheme_style, theme_class, ThemeState};

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum PopoverPlacement {
    TopStart,
    Top,
    TopEnd,
    RightStart,
    Right,
    RightEnd,
    #[default]
    BottomStart,
    Bottom,
    BottomEnd,
    LeftStart,
    Left,
    LeftEnd,
}

impl PopoverPlacement {
    pub fn as_str(self) -> &'static str {
        match self {
            PopoverPlacement::TopStart => "top-start",
            PopoverPlacement::Top => "top",
            PopoverPlacement::TopEnd => "top-end",
            PopoverPlacement::RightStart => "right-start",
            PopoverPlacement::Right => "right",
            PopoverPlacement::RightEnd => "right-end",
            PopoverPlacement::BottomStart => "bottom-start",
            PopoverPlacement::Bottom => "bottom",
            PopoverPlacement::BottomEnd => "bottom-end",
            PopoverPlacement::LeftStart => "left-start",
            PopoverPlacement::Left => "left",
            PopoverPlacement::LeftEnd => "left-end",
        }
    }

    #[cfg(target_arch = "wasm32")]
    fn side(self) -> &'static str {
        match self {
            PopoverPlacement::TopStart | PopoverPlacement::Top | PopoverPlacement::TopEnd => "top",
            PopoverPlacement::RightStart | PopoverPlacement::Right | PopoverPlacement::RightEnd => {
                "right"
            }
            PopoverPlacement::BottomStart
            | PopoverPlacement::Bottom
            | PopoverPlacement::BottomEnd => "bottom",
            PopoverPlacement::LeftStart | PopoverPlacement::Left | PopoverPlacement::LeftEnd => {
                "left"
            }
        }
    }

    #[cfg(target_arch = "wasm32")]
    fn align(self) -> &'static str {
        match self {
            PopoverPlacement::TopStart
            | PopoverPlacement::RightStart
            | PopoverPlacement::BottomStart
            | PopoverPlacement::LeftStart => "start",
            PopoverPlacement::Top
            | PopoverPlacement::Right
            | PopoverPlacement::Bottom
            | PopoverPlacement::Left => "center",
            PopoverPlacement::TopEnd
            | PopoverPlacement::RightEnd
            | PopoverPlacement::BottomEnd
            | PopoverPlacement::LeftEnd => "end",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum PopoverKind {
    #[default]
    Dialog,
    Menu,
    Picker,
}

impl PopoverKind {
    pub fn as_str(self) -> &'static str {
        match self {
            PopoverKind::Menu => "menu",
            PopoverKind::Picker => "picker",
            PopoverKind::Dialog => "dialog",
        }
    }

    pub fn role(self) -> &'static str {
        match self {
            PopoverKind::Menu => "menu",
            PopoverKind::Picker | PopoverKind::Dialog => "dialog",
        }
    }

    pub fn haspopup(self) -> &'static str {
        self.role()
    }
}

pub const POPOVER_CLASS: &str = "t-popover";
pub const POPOVER_TRIGGER_CLASS: &str = "t-popover-trigger";
pub const POPOVER_POSITIONER_CLASS: &str = "t-popover-positioner";
pub const POPOVER_CONTENT_CLASS: &str = "t-popover-content";

#[cfg(target_arch = "wasm32")]
struct PopupAnchor {
    left: f64,
    top: f64,
    side: &'static str,
    align: &'static str,
    anchor_width: f64,
    available_width: f64,
    available_height: f64,
}

#[cfg(target_arch = "wasm32")]
fn resolve_popup_anchor(
    trigger: &HtmlElement,
    content: &HtmlElement,
    placement: PopoverPlacement,
    side_offset: f64,
    align_offset: f64,
) -> Option<PopupAnchor> {
    let window = window()?;
    let anchor = trigger.get_bounding_client_rect();
    let popup = content.get_bounding_client_rect();
    let viewport_width = window
        .inner_width()
        .ok()
        .and_then(|width| width.as_f64())
        .unwrap_or(1024.0);
    let viewport_height = window
        .inner_height()
        .ok()
        .and_then(|height| height.as_f64())
        .unwrap_or(768.0);
    let padding = 5.0;
    let offset = side_offset;
    let mut side = placement.side();
    let align = placement.align();

    let fits = match side {
        "top" => anchor.top() - popup.height() - offset >= padding,
        "bottom" => anchor.bottom() + offset + popup.height() <= viewport_height - padding,
        "left" => anchor.left() - popup.width() - offset >= padding,
        "right" => anchor.right() + offset + popup.width() <= viewport_width - padding,
        _ => false,
    };
    if !fits {
        side = match side {
            "top" => "bottom",
            "bottom" => "top",
            "left" => "right",
            "right" => "left",
            _ => side,
        };
    }

    let (mut left, mut top) = match side {
        "top" | "bottom" => {
            let left = match align {
                "start" => anchor.left() + align_offset,
                "end" => anchor.right() - popup.width() + align_offset,
                _ => anchor.left() + (anchor.width() - popup.width()) / 2.0 + align_offset,
            };
            let top = if side == "top" {
                anchor.top() - popup.height() - offset
            } else {
                anchor.bottom() + offset
            };
            (left, top)
        }
        "left" | "right" => {
            let top = match align {
                "start" => anchor.top() + align_offset,
                "end" => anchor.bottom() - popup.height() + align_offset,
                _ => anchor.top() + (anchor.height() - popup.height()) / 2.0 + align_offset,
            };
            let left = if side == "left" {
                anchor.left() - popup.width() - offset
            } else {
                anchor.right() + offset
            };
            (left, top)
        }
        _ => (anchor.left(), anchor.bottom() + offset),
    };

    left = left.clamp(
        padding,
        (viewport_width - popup.width() - padding).max(padding),
    );
    top = top.clamp(
        padding,
        (viewport_height - popup.height() - padding).max(padding),
    );
    Some(PopupAnchor {
        left,
        top,
        side,
        align,
        anchor_width: anchor.width(),
        available_width: (viewport_width - 2.0 * padding).max(0.0),
        available_height: (viewport_height - 2.0 * padding).max(0.0),
    })
}

#[cfg(target_arch = "wasm32")]
fn position_popup_once(
    trigger: &HtmlElement,
    content: &HtmlElement,
    placement: PopoverPlacement,
) -> (f64, f64) {
    let popup = content.get_bounding_client_rect();
    if let Some(anchor) = resolve_popup_anchor(trigger, content, placement, 8.0, 0.0) {
        let _ = content.style().set_property("inset", "auto");
        let _ = content.style().set_property("position", "fixed");
        let _ = content
            .style()
            .set_property("left", &format!("{}px", anchor.left));
        let _ = content
            .style()
            .set_property("top", &format!("{}px", anchor.top));
        let _ = content
            .style()
            .set_property("--anchor-width", &format!("{}px", anchor.anchor_width));
        let _ = content.style().set_property(
            "--available-width",
            &format!("{}px", anchor.available_width),
        );
        let _ = content.style().set_property(
            "--available-height",
            &format!("{}px", anchor.available_height),
        );
        let _ = content.set_attribute("data-side", anchor.side);
        let _ = content.set_attribute("data-align", anchor.align);
    }
    (popup.width(), popup.height())
}

#[cfg(target_arch = "wasm32")]
const POPUP_SETTLE_FRAMES: u32 = 8;

#[cfg(target_arch = "wasm32")]
fn settle_popup(
    trigger: HtmlElement,
    content: HtmlElement,
    placement: PopoverPlacement,
    measured: (f64, f64),
    frames: Rc<Cell<u32>>,
) {
    request_animation_frame(move || {
        if !content.is_connected() || frames.get() >= POPUP_SETTLE_FRAMES {
            return;
        }
        let rect = content.get_bounding_client_rect();
        if (rect.width() - measured.0).abs() <= 0.5 && (rect.height() - measured.1).abs() <= 0.5 {
            return;
        }
        frames.set(frames.get() + 1);
        let next = position_popup_once(&trigger, &content, placement);
        settle_popup(trigger, content, placement, next, frames);
    });
}

#[cfg(target_arch = "wasm32")]
pub(crate) fn position_popup(
    trigger: &HtmlElement,
    content: &HtmlElement,
    placement: PopoverPlacement,
) {
    let measured = position_popup_once(trigger, content, placement);
    settle_popup(
        trigger.clone(),
        content.clone(),
        placement,
        measured,
        Rc::new(Cell::new(0)),
    );
}

#[cfg(target_arch = "wasm32")]
pub(crate) fn position_popover(
    trigger: &HtmlElement,
    positioner: &HtmlElement,
    content: &HtmlElement,
    placement: PopoverPlacement,
    side_offset: f64,
    align_offset: f64,
) {
    let Some(anchor) = resolve_popup_anchor(trigger, content, placement, side_offset, align_offset)
    else {
        return;
    };
    let popup = content.get_bounding_client_rect();
    let scroll_left = window()
        .and_then(|window| window.scroll_x().ok().filter(|value| value.is_finite()))
        .unwrap_or(0.0);
    let scroll_top = window()
        .and_then(|window| window.scroll_y().ok())
        .unwrap_or(0.0);
    if let Some(container) = positioner.parent_element() {
        let _ = container.set_attribute("dir", "ltr");
        let container = container.dyn_ref::<HtmlElement>().cloned();
        if let Some(container) = container {
            let _ = container.style().set_property("position", "absolute");
            let _ = container.style().set_property("top", "0px");
            let _ = container.style().set_property("left", "0px");
        }
    }
    let _ = positioner
        .style()
        .set_property("width", &format!("{}px", popup.width()));
    let _ = positioner
        .style()
        .set_property("height", &format!("{}px", popup.height()));
    let _ = positioner.style().set_property(
        "transform",
        &format!(
            "translate({}px, {}px)",
            anchor.left + scroll_left,
            anchor.top + scroll_top
        ),
    );
    let _ = positioner
        .style()
        .set_property("--anchor-width", &format!("{}px", anchor.anchor_width));
    let _ = positioner.style().set_property(
        "--available-width",
        &format!("{}px", anchor.available_width),
    );
    let _ = positioner.style().set_property(
        "--available-height",
        &format!("{}px", anchor.available_height),
    );
    let _ = positioner.set_attribute("data-side", anchor.side);
    let _ = positioner.set_attribute("data-align", anchor.align);
    let _ = content.set_attribute("data-side", anchor.side);
    let _ = content.set_attribute("data-align", anchor.align);
}

#[component]
pub fn Popover(
    trigger: AnyView,
    content: ChildrenFn,
    #[prop(optional, into)] open: Option<Signal<bool>>,
    #[prop(optional)] default_open: bool,
    #[prop(optional, into)] on_open_change: Option<Callback<bool>>,
    #[prop(optional)] placement: Option<PopoverPlacement>,
    #[prop(optional)] kind: PopoverKind,
    #[prop(default = true)] native_button: bool,
    #[prop(optional)] side_offset: Option<f64>,
    #[prop(optional)] align_offset: Option<f64>,
    #[prop(optional)] class: &'static str,
    #[prop(optional)] id: &'static str,
) -> impl IntoView {
    let controlled = open.is_some();
    let (internal_open, set_internal_open) = signal(default_open);
    let open = open.unwrap_or(internal_open.into());
    let request_open_change = move |next: bool| {
        if let Some(on_open_change) = on_open_change {
            on_open_change.run(next);
        }
        if !controlled {
            set_internal_open.set(next);
        }
    };
    #[cfg(target_arch = "wasm32")]
    let placement = placement.unwrap_or_default();
    #[cfg(target_arch = "wasm32")]
    let side_offset = side_offset.unwrap_or(8.0);
    #[cfg(target_arch = "wasm32")]
    let align_offset = align_offset.unwrap_or(0.0);
    #[cfg(not(target_arch = "wasm32"))]
    let _ = (placement, side_offset, align_offset);
    let root_class = join_classes(&[
        Some(POPOVER_CLASS),
        if class.is_empty() { None } else { Some(class) },
    ]);
    let base_id = if id.is_empty() {
        next_dom_id("t-popover")
    } else {
        id.to_string()
    };
    let trigger_id = format!("{base_id}-trigger");
    let content_id = format!("{base_id}-content");
    let root_ref = NodeRef::<leptos::html::Div>::new();
    let trigger_ref = NodeRef::<leptos::html::Button>::new();
    let div_trigger_ref = NodeRef::<leptos::html::Div>::new();
    let positioner_ref = NodeRef::<leptos::html::Div>::new();
    let content_ref = NodeRef::<leptos::html::Div>::new();
    #[cfg(target_arch = "wasm32")]
    let trigger_element: Rc<dyn Fn() -> Option<HtmlElement>> =
        Rc::new(move || -> Option<HtmlElement> {
            if native_button {
                trigger_ref
                    .get_untracked()
                    .map(|trigger| trigger.unchecked_ref::<HtmlElement>().clone())
            } else {
                div_trigger_ref
                    .get_untracked()
                    .map(|trigger| trigger.unchecked_ref::<HtmlElement>().clone())
            }
        });
    #[cfg(target_arch = "wasm32")]
    let previous_focus = RwSignal::new(None::<web_sys::Element>);
    #[cfg(target_arch = "wasm32")]
    let was_open = RwSignal::new(false);
    let mounted = RwSignal::new(open.get_untracked());
    let entered = RwSignal::new(if cfg!(target_arch = "wasm32") {
        false
    } else {
        open.get_untracked()
    });
    #[cfg(target_arch = "wasm32")]
    let restore_on_close = RwSignal::new(true);
    #[cfg(target_arch = "wasm32")]
    let overlay_id = next_overlay_id();

    #[cfg(target_arch = "wasm32")]
    let reposition_trigger = trigger_element.clone();
    #[cfg(target_arch = "wasm32")]
    let size_callback = StoredValue::new_local(Closure::wrap(Box::new(move || {
        if !open.get_untracked() {
            return;
        }
        let (Some(trigger), Some(positioner), Some(content)) = (
            reposition_trigger(),
            positioner_ref.get_untracked(),
            content_ref.get_untracked(),
        ) else {
            return;
        };
        position_popover(
            &trigger,
            positioner.as_ref(),
            content.as_ref(),
            placement,
            side_offset,
            align_offset,
        );
    }) as Box<dyn FnMut()>));
    #[cfg(target_arch = "wasm32")]
    let size_observer = StoredValue::new_local(None::<web_sys::ResizeObserver>);

    #[cfg(target_arch = "wasm32")]
    let trigger_element_for_effect = trigger_element.clone();
    #[cfg(target_arch = "wasm32")]
    Effect::new(move |_| {
        let is_open = open.get();
        if is_open {
            mounted.set(true);
            restore_on_close.set(true);
            if !was_open.get_untracked() {
                entered.set(false);
                previous_focus.set(
                    document()
                        .and_then(|document| document.active_element())
                        .and_then(|element| element.dyn_into::<web_sys::Element>().ok()),
                );
                push_overlay(overlay_id);
                let trigger_lookup = trigger_element_for_effect.clone();
                let position_now: Rc<dyn Fn() -> bool> = Rc::new(move || {
                    if !open.get_untracked() {
                        return true;
                    }
                    let (Some(trigger), Some(positioner), Some(content)) = (
                        trigger_lookup(),
                        positioner_ref.get_untracked(),
                        content_ref.get_untracked(),
                    ) else {
                        return false;
                    };
                    position_popover(
                        &trigger,
                        positioner.as_ref(),
                        content.as_ref(),
                        placement,
                        side_offset,
                        align_offset,
                    );
                    if size_observer.with_value(|observer| observer.is_none()) {
                        if let Ok(next) = size_callback.with_value(|callback| {
                            web_sys::ResizeObserver::new(callback.as_ref().unchecked_ref())
                        }) {
                            next.observe(content.as_ref());
                            size_observer.set_value(Some(next));
                        }
                    }
                    entered.set(true);
                    request_animation_frame(move || {
                        if !open.get_untracked() {
                            return;
                        }
                        if let Some(content) = content_ref.get_untracked() {
                            focus_first(content.as_ref());
                        }
                    });
                    true
                });
                request_animation_frame({
                    let retry = position_now.clone();
                    move || {
                        if position_now() {
                            return;
                        }
                        crate::spawn_scoped(async move {
                            for _ in 0..10 {
                                gloo_timers::future::TimeoutFuture::new(16).await;
                                if retry() {
                                    return;
                                }
                            }
                        });
                    }
                });
            }
        } else {
            entered.set(false);
            if was_open.get_untracked() {
                size_observer.update_value(|observer| {
                    if let Some(observer) = observer.take() {
                        observer.disconnect();
                    }
                });
                remove_overlay(overlay_id);
                if restore_on_close.get_untracked() {
                    restore_focus(previous_focus.get_untracked());
                }
            }
            crate::spawn_scoped(async move {
                gloo_timers::future::TimeoutFuture::new(150).await;
                if !open.get_untracked() {
                    mounted.set(false);
                }
            });
        }
        was_open.set(is_open);
    });

    #[cfg(target_arch = "wasm32")]
    on_cleanup(move || {
        size_observer.update_value(|observer| {
            if let Some(observer) = observer.take() {
                observer.disconnect();
            }
        });
        remove_overlay(overlay_id);
        if was_open.get_untracked() && restore_on_close.get_untracked() {
            restore_focus(previous_focus.get_untracked());
        }
    });

    #[cfg(target_arch = "wasm32")]
    {
        let outside_root = root_ref;
        let outside_content = content_ref;
        let outside_store = StoredValue::new_local(Closure::<dyn FnMut(&MouseEvent)>::new(
            move |event: &MouseEvent| {
                if !open.get_untracked() || !is_top_overlay(overlay_id) {
                    return;
                }
                let Some(target) = event
                    .target()
                    .and_then(|target| target.dyn_into::<web_sys::Element>().ok())
                else {
                    return;
                };
                let inside_root = outside_root
                    .get_untracked()
                    .is_some_and(|root| root.contains(Some(&target)));
                let inside_content = outside_content
                    .get_untracked()
                    .is_some_and(|content| content.contains(Some(&target)));
                if !inside_root && !inside_content {
                    restore_on_close.set(false);
                    request_open_change(false);
                }
            },
        ));
        if let Some(document) = document() {
            outside_store.with_value(|callback| {
                let _ = document
                    .add_event_listener_with_callback("click", callback.as_ref().unchecked_ref());
            });
        }
        on_cleanup(move || {
            if let Some(document) = document() {
                outside_store.with_value(|callback| {
                    let _ = document.remove_event_listener_with_callback(
                        "click",
                        callback.as_ref().unchecked_ref(),
                    );
                });
            }
        });

        let key_handle = window_event_listener(ev::keydown, move |event| {
            if open.get_untracked()
                && is_top_overlay(overlay_id)
                && keyboard_key(event.as_ref()).as_deref() == Some("Escape")
            {
                event.prevent_default();
                event.stop_propagation();
                event.stop_immediate_propagation();
                request_open_change(false);
            }
        });
        on_cleanup(move || key_handle.remove());

        let focus_root = root_ref;
        let focus_content = content_ref;
        let focus_store = StoredValue::new_local(Closure::<dyn FnMut(&web_sys::FocusEvent)>::new(
            move |event: &web_sys::FocusEvent| {
                if !open.get_untracked() || !is_top_overlay(overlay_id) {
                    return;
                }
                let Some(target) = event
                    .target()
                    .and_then(|target| target.dyn_into::<web_sys::Element>().ok())
                else {
                    return;
                };
                let inside_root = focus_root
                    .get_untracked()
                    .is_some_and(|root| root.contains(Some(&target)));
                let inside_content = focus_content
                    .get_untracked()
                    .is_some_and(|content| content.contains(Some(&target)));
                if !inside_root && !inside_content {
                    restore_on_close.set(false);
                    request_open_change(false);
                }
            },
        ));
        if let Some(document) = document() {
            focus_store.with_value(|callback| {
                let _ = document
                    .add_event_listener_with_callback("focusin", callback.as_ref().unchecked_ref());
            });
        }
        on_cleanup(move || {
            if let Some(document) = document() {
                focus_store.with_value(|callback| {
                    let _ = document.remove_event_listener_with_callback(
                        "focusin",
                        callback.as_ref().unchecked_ref(),
                    );
                });
            }
        });

        let move_trigger = AssertUnwindSafe(trigger_element);
        let move_positioner = AssertUnwindSafe(positioner_ref);
        let move_content = AssertUnwindSafe(content_ref);
        let move_store = StoredValue::new_local(Closure::wrap(Box::new(move |_: Event| {
            if !open.get_untracked() {
                return;
            }
            if let (Some(trigger), Some(positioner), Some(content)) = (
                move_trigger.0(),
                move_positioner.0.get_untracked(),
                move_content.0.get_untracked(),
            ) {
                position_popover(
                    &trigger,
                    positioner.as_ref(),
                    content.as_ref(),
                    placement,
                    side_offset,
                    align_offset,
                );
            }
        }) as Box<dyn FnMut(Event)>));
        if let Some(window) = window() {
            move_store.with_value(|callback| {
                let _ = window
                    .add_event_listener_with_callback("resize", callback.as_ref().unchecked_ref());
            });
        }
        if let Some(document) = document() {
            move_store.with_value(|callback| {
                let _ = document.add_event_listener_with_callback_and_bool(
                    "scroll",
                    callback.as_ref().unchecked_ref(),
                    true,
                );
            });
        }
        on_cleanup(move || {
            if let Some(window) = window() {
                move_store.with_value(|callback| {
                    let _ = window.remove_event_listener_with_callback(
                        "resize",
                        callback.as_ref().unchecked_ref(),
                    );
                });
            }
            if let Some(document) = document() {
                move_store.with_value(|callback| {
                    let _ = document.remove_event_listener_with_callback_and_bool(
                        "scroll",
                        callback.as_ref().unchecked_ref(),
                        true,
                    );
                });
            }
        });
    }

    let popup_class = join_classes(&[
        Some(POPOVER_CONTENT_CLASS),
        if class.is_empty() { None } else { Some(class) },
        use_context::<ThemeState>().map(|theme| theme_class(theme.scheme)),
    ]);
    let popup_style = use_context::<ThemeState>().map(|theme| color_scheme_style(theme.scheme));
    let content_slot = StoredValue::new_local(content);
    let portal_trigger_id = trigger_id.clone();
    let portal_content_id = content_id.clone();
    let portal_children = move || {
        let popup_class = popup_class.clone();
        let portal_trigger_id = portal_trigger_id.clone();
        let portal_content_id = portal_content_id.clone();
        let popup_style = popup_style.clone();
        overlay_portal(move || {
            let popup_class = popup_class.clone();
            let portal_trigger_id = portal_trigger_id.clone();
            let portal_content_id = portal_content_id.clone();
            let popup_style = popup_style.clone();
            view! {
                <Show when=move || mounted.get() fallback=|| view! { <span hidden></span> }>
                    <div
                        node_ref=positioner_ref
                        class=POPOVER_POSITIONER_CLASS
                        role="presentation"
                        dir="ltr"
                        data-open=move || open.get().then_some("")
                    >
                        <div
                            node_ref=content_ref
                        id=portal_content_id.clone()
                        class=popup_class.clone()
                        style=popup_style.clone()
                        role=kind.role()
                        tabindex="-1"
                        aria-labelledby=portal_trigger_id.clone()
                        data-open=move || open.get().then_some("")
                        data-dropdown-content=""
                        data-type=kind.as_str()
                        data-starting-style=move || (open.get() && !entered.get()).then_some("")
                        data-ending-style=move || (!open.get() && mounted.get()).then_some("")
                        inert=move || (!open.get()).then_some("")
                    >
                        {move || content_slot.with_value(|content| content.clone()())}
                        </div>
                    </div>
                </Show>
            }
            .into_any()
        })
        .into_view()
        .into_any()
    };

    let trigger_body = trigger;
    let trigger_view: AnyView = if native_button {
        view! {
            <button
                node_ref=trigger_ref
                id=trigger_id.clone()
                type="button"
                tabindex="0"
                class=POPOVER_TRIGGER_CLASS
                aria-haspopup=kind.haspopup()
                aria-expanded=move || open.get().to_string()
                aria-controls=move || open.get().then(|| content_id.clone())
                data-popup-open=move || open.get().then_some("")
                data-pressed=move || open.get().then_some("")
                on:click=move |_| request_open_change(!open.get_untracked())
            >
                {trigger_body}
            </button>
        }
        .into_any()
    } else {
        view! {
            <div
                node_ref=div_trigger_ref
                id=trigger_id.clone()
                role="button"
                tabindex="0"
                class=POPOVER_TRIGGER_CLASS
                aria-haspopup=kind.haspopup()
                aria-expanded=move || open.get().to_string()
                aria-controls=move || open.get().then(|| content_id.clone())
                data-popup-open=move || open.get().then_some("")
                data-pressed=move || open.get().then_some("")
                on:click=move |_| request_open_change(!open.get_untracked())
                on:keydown=move |event| {
                    if matches!(
                        keyboard_key(event.as_ref()).as_deref(),
                        Some("Enter") | Some(" ")
                    ) {
                        event.prevent_default();
                        request_open_change(!open.get_untracked());
                    }
                }
            >
                {trigger_body}
            </div>
        }
        .into_any()
    };

    view! {
        <div
            node_ref=root_ref
            class=root_class
            data-state=move || if open.get() { "open" } else { "closed" }
        >
            {trigger_view}
            {portal_children()}
        </div>
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn open_popover_links_trigger_and_dialog() {
        let out = (view! {
            <Popover
                open=true
                id="profile-popover"
                placement=PopoverPlacement::TopEnd
                class="profile-popover"
                trigger=view! { "Profile" }.into_any()
                content=ChildrenFn::to_children(|| view! { "Account details" })
            />
        })
        .into_view()
        .to_html();
        assert!(out.contains("class=\"t-popover profile-popover\""), "{out}");
        assert!(out.contains("data-state=\"open\""), "{out}");
        assert!(out.contains("class=\"t-popover-positioner\""), "{out}");
        assert!(out.contains("type=\"button\""), "{out}");
        assert!(out.contains("aria-haspopup=\"dialog\""), "{out}");
        assert!(out.contains("aria-expanded=\"true\""), "{out}");
        assert!(out.contains("data-popup-open"), "{out}");
        assert!(
            out.contains("aria-controls=\"profile-popover-content\""),
            "{out}"
        );
        assert!(out.contains("id=\"profile-popover-trigger\""), "{out}");
        assert!(out.contains("role=\"dialog\""), "{out}");
        assert!(out.contains("data-type=\"dialog\""), "{out}");
        assert!(out.contains("data-dropdown-content"), "{out}");
        assert!(
            out.contains("aria-labelledby=\"profile-popover-trigger\""),
            "{out}"
        );
        assert!(out.contains(">Profile<"), "{out}");
        assert!(out.contains(">Account details<"), "{out}");
    }

    #[test]
    fn menu_popover_renders_a_non_native_trigger_and_menu_popup() {
        let out = (view! {
            <Popover
                open=true
                id="workspace-popover"
                kind=PopoverKind::Menu
                native_button=false
                trigger=view! { "Acme" }.into_any()
                content=ChildrenFn::to_children(|| view! { "Theme" })
            />
        })
        .into_view()
        .to_html();
        assert!(
            !out.contains("<button id=\"workspace-popover-trigger\""),
            "{out}"
        );
        assert!(
            out.contains("id=\"workspace-popover-trigger\" role=\"button\""),
            "{out}"
        );
        assert!(out.contains("aria-haspopup=\"menu\""), "{out}");
        assert!(out.contains("role=\"menu\""), "{out}");
        assert!(out.contains("data-type=\"menu\""), "{out}");
        assert!(out.contains(">Acme<"), "{out}");
        assert!(out.contains(">Theme<"), "{out}");
    }

    #[test]
    fn closed_popover_is_unmounted_and_hides_the_trigger_link() {
        let out = (view! {
            <Popover
                trigger=view! { "Open" }.into_any()
                content=ChildrenFn::to_children(|| view! { "Details" })
            />
        })
        .into_view()
        .to_html();
        assert!(out.contains("class=\"t-popover\""), "{out}");
        assert!(out.contains("data-state=\"closed\""), "{out}");
        assert!(out.contains("aria-expanded=\"false\""), "{out}");
        assert!(!out.contains("aria-controls="), "{out}");
        assert!(!out.contains("data-popup-open"), "{out}");
        assert!(!out.contains("t-popover-positioner"), "{out}");
        assert!(!out.contains("role=\"dialog\""), "{out}");
        assert!(!out.contains(">Details<"), "{out}");
    }

    #[test]
    fn signal_and_open_change_callback_compile_through_props_builder() {
        let (open, set_open) = signal(false);
        let props = PopoverProps::builder()
            .open(open)
            .on_open_change(move |next: bool| set_open.set(next))
            .trigger(view! { "Open" }.into_any())
            .content(ChildrenFn::to_children(|| view! { "Details" }))
            .build();
        let out = Popover(props).into_view().to_html();
        assert!(out.contains("aria-expanded=\"false\""), "{out}");

        set_open.set(true);
        let out = Popover(
            PopoverProps::builder()
                .open(open)
                .trigger(view! { "Open" }.into_any())
                .content(ChildrenFn::to_children(|| view! { "Details" }))
                .build(),
        )
        .into_view()
        .to_html();
        assert!(out.contains("aria-expanded=\"true\""), "{out}");
    }

    #[test]
    fn placement_strings_cover_all_sides_and_alignments() {
        for (placement, expected) in [
            (PopoverPlacement::TopStart, "top-start"),
            (PopoverPlacement::Right, "right"),
            (PopoverPlacement::BottomEnd, "bottom-end"),
            (PopoverPlacement::LeftStart, "left-start"),
        ] {
            assert_eq!(placement.as_str(), expected);
        }
    }
}
