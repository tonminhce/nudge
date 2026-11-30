use leptos::children::ChildrenFn;
use leptos::prelude::*;
#[cfg(target_arch = "wasm32")]
use leptos::wasm_bindgen::closure::Closure;
use leptos::wasm_bindgen::JsCast;
#[cfg(target_arch = "wasm32")]
use leptos::web_sys::Event;

use crate::components::button::join_classes;
use crate::components::next_dom_id;
use crate::components::overlay_support::overlay_portal;
#[cfg(target_arch = "wasm32")]
use crate::components::popover::{position_popover, PopoverPlacement};

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum TooltipSide {
    Top,
    #[default]
    Right,
    Bottom,
    Left,
}

impl TooltipSide {
    pub fn as_str(self) -> &'static str {
        match self {
            TooltipSide::Top => "top",
            TooltipSide::Right => "right",
            TooltipSide::Bottom => "bottom",
            TooltipSide::Left => "left",
        }
    }

    #[cfg(target_arch = "wasm32")]
    fn placement(self) -> PopoverPlacement {
        match self {
            TooltipSide::Top => PopoverPlacement::Top,
            TooltipSide::Right => PopoverPlacement::Right,
            TooltipSide::Bottom => PopoverPlacement::Bottom,
            TooltipSide::Left => PopoverPlacement::Left,
        }
    }
}

pub const TOOLTIP_TRIGGER_CLASS: &str = "t-tooltip-trigger";
pub const TOOLTIP_POSITIONER_CLASS: &str = "t-tooltip-positioner";
pub const TOOLTIP_POPUP_CLASS: &str = "t-tooltip-popup";
pub const TOOLTIP_CONTENT_CLASS: &str = "t-tooltip-content";
pub const TOOLTIP_TITLE_CLASS: &str = "t-tooltip-title";
pub const TOOLTIP_ICON_CLASS: &str = "t-tooltip-icon";
pub const TOOLTIP_DESCRIPTION_CLASS: &str = "t-tooltip-description";
pub const TOOLTIP_ARROW_CLASS: &str = "t-tooltip-arrow";

#[component]
pub fn Tooltip(
    trigger: AnyView,
    #[prop(into)] content: String,
    #[prop(optional, into)] title: String,
    #[prop(optional, into)] description: String,
    #[prop(optional)] icon: Option<ChildrenFn>,
    #[prop(optional)] side: Option<TooltipSide>,
    #[prop(optional, into)] open: Option<Signal<bool>>,
    #[prop(optional, into)] on_open_change: Option<Callback<bool>>,
    #[prop(optional)] with_exit_animation: bool,
    #[prop(optional)] class: &'static str,
) -> impl IntoView {
    let side = side.unwrap_or_default();
    let controlled = open.is_some();
    let (internal_open, set_internal_open) = signal(false);
    let open = open.unwrap_or(internal_open.into());
    let request_open_change = move |next: bool| {
        if let Some(on_open_change) = on_open_change {
            on_open_change.run(next);
        }
        if !controlled {
            set_internal_open.set(next);
        }
    };
    let anchor_ref = NodeRef::<leptos::html::Div>::new();
    let popup_ref = NodeRef::<leptos::html::Div>::new();
    let mounted = RwSignal::new(open.get_untracked());
    let entered = RwSignal::new(false);
    #[cfg(target_arch = "wasm32")]
    let was_open = RwSignal::new(false);
    #[cfg(target_arch = "wasm32")]
    Effect::new(move |_| {
        let is_open = open.get();
        if is_open {
            mounted.set(true);
            if !was_open.get_untracked() {
                entered.set(false);
                request_animation_frame(move || {
                    if !open.get_untracked() {
                        return;
                    }
                    if let (Some(anchor), Some(popup)) =
                        (anchor_ref.get_untracked(), popup_ref.get_untracked())
                    {
                        position_popover(
                            anchor.unchecked_ref(),
                            popup.unchecked_ref(),
                            side.placement(),
                        );
                    }
                    entered.set(true);
                });
            }
        } else if was_open.get_untracked() {
            entered.set(false);
            if with_exit_animation && !crate::components::overlay_support::prefers_reduced_motion()
            {
                crate::spawn_scoped(async move {
                    gloo_timers::future::TimeoutFuture::new(150).await;
                    if !open.get_untracked() {
                        mounted.set(false);
                    }
                });
            } else {
                mounted.set(false);
            }
        }
        was_open.set(is_open);
    });
    #[cfg(target_arch = "wasm32")]
    {
        let move_anchor = anchor_ref;
        let move_popup = popup_ref;
        let move_store = StoredValue::new_local(Closure::wrap(Box::new(move |_: Event| {
            if !open.get_untracked() {
                return;
            }
            let (Some(anchor), Some(popup)) =
                (move_anchor.get_untracked(), move_popup.get_untracked())
            else {
                return;
            };
            position_popover(
                anchor.unchecked_ref(),
                popup.unchecked_ref(),
                side.placement(),
            );
        }) as Box<dyn FnMut(Event)>));
        if let Some(window) = web_sys::window() {
            move_store.with_value(|callback| {
                let _ = window
                    .add_event_listener_with_callback("resize", callback.as_ref().unchecked_ref());
            });
            if let Some(document) = window.document() {
                move_store.with_value(|callback| {
                    let _ = document.add_event_listener_with_callback_and_bool(
                        "scroll",
                        callback.as_ref().unchecked_ref(),
                        true,
                    );
                });
            }
        }
        on_cleanup(move || {
            if let Some(window) = web_sys::window() {
                move_store.with_value(|callback| {
                    let _ = window.remove_event_listener_with_callback(
                        "resize",
                        callback.as_ref().unchecked_ref(),
                    );
                });
                if let Some(document) = window.document() {
                    move_store.with_value(|callback| {
                        let _ = document.remove_event_listener_with_callback_and_bool(
                            "scroll",
                            callback.as_ref().unchecked_ref(),
                            true,
                        );
                    });
                }
            }
        });
    }
    let base_id = next_dom_id("t-tooltip");
    let popup_id = format!("{base_id}-popup");
    let title_present = !title.is_empty();
    let description_present = !description.is_empty();
    let root_class = join_classes(&[
        Some(TOOLTIP_POSITIONER_CLASS),
        Some(TOOLTIP_POPUP_CLASS),
        if class.is_empty() { None } else { Some(class) },
    ]);
    let icon_slot = StoredValue::new_local(icon);
    let title_slot = StoredValue::new_local(title);
    let description_slot = StoredValue::new_local(description);
    let content_slot = StoredValue::new_local(content);
    let popup_id_for_portal = popup_id.clone();
    let portal_children = move || {
        let root_class = root_class.clone();
        let popup_id = popup_id_for_portal.clone();
        let icon_slot = icon_slot;
        overlay_portal(move || {
            let root_class = root_class.clone();
            let popup_id = popup_id.clone();
            let icon_slot = icon_slot;
            view! {
                <Show when=move || mounted.get() fallback=|| view! { <span hidden></span> }>
                    <div
                        node_ref=popup_ref
                        id=popup_id.clone()
                        class=root_class.clone()
                        role="tooltip"
                        data-open=move || open.get().then_some("")
                        data-state=move || if open.get() { "open" } else { "closed" }
                        data-starting-style=move || (open.get() && !entered.get()).then_some("")
                        data-ending-style=move || (!open.get() && mounted.get()).then_some("")
                        data-with-exit-animation=with_exit_animation.then_some("")
                        data-side=side.as_str()
                        aria-hidden=move || (!open.get()).then_some("true")
                        inert=move || (!open.get()).then_some("")
                        style="background: var(--t-tooltip-background); color: var(--t-tooltip-color);"
                    >
                        <div class=TOOLTIP_CONTENT_CLASS>
                            {icon_slot.with_value(|icon| icon.clone().map(|render| view! { <span class=TOOLTIP_ICON_CLASS>{render()}</span> }))}
                            {title_present.then(|| view! { <span class=TOOLTIP_TITLE_CLASS>{title_slot.with_value(String::clone)}</span> })}
                            {description_present.then(|| {
                                view! { <span class=TOOLTIP_DESCRIPTION_CLASS>{description_slot.with_value(String::clone)}</span> }
                            })}
                            {if !title_present && !description_present {
                                Some(view! { <span class=TOOLTIP_TITLE_CLASS>{content_slot.with_value(String::clone)}</span> })
                            } else {
                                None
                            }}
                        </div>
                        <div class=TOOLTIP_ARROW_CLASS></div>
                    </div>
                </Show>
            }
            .into_any()
        })
        .into_view()
        .into_any()
    };
    let popup_id_for_trigger = popup_id;
    view! {
        <div
            node_ref=anchor_ref
            class=TOOLTIP_TRIGGER_CLASS
            aria-describedby=popup_id_for_trigger
            on:mouseenter=move |_| request_open_change(true)
            on:mouseover=move |_| request_open_change(true)
            on:mouseleave=move |_| request_open_change(false)
            on:mouseout=move |event| {
                let related_target = event.related_target().and_then(|target| {
                    target.dyn_into::<leptos::web_sys::Element>().ok()
                });
                if !related_target.is_some_and(|target| {
                    anchor_ref.get().is_some_and(|anchor| anchor.contains(Some(&target)))
                }) {
                    request_open_change(false);
                }
            }
            on:focusin=move |_| request_open_change(true)
            on:focusout=move |_| request_open_change(false)
        >
            {trigger}
        </div>
        {portal_children()}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn trigger() -> AnyView {
        view! { <button type="button">"Help"</button> }.into_any()
    }

    #[test]
    fn tooltip_uses_a_trigger_and_portal_popup() {
        let out = (view! { <Tooltip content="Save" trigger=trigger() open=true /> })
            .into_view()
            .to_html();
        assert!(out.contains(TOOLTIP_TRIGGER_CLASS), "{out}");
        assert!(out.contains(TOOLTIP_POSITIONER_CLASS), "{out}");
        assert!(out.contains(TOOLTIP_POPUP_CLASS), "{out}");
        assert!(out.contains("role=\"tooltip\""), "{out}");
        assert!(out.contains("aria-describedby=\"t-tooltip-"), "{out}");
        assert!(
            out.contains("background: var(--t-tooltip-background)"),
            "{out}"
        );
        assert!(out.contains("color: var(--t-tooltip-color)"), "{out}");
        assert!(out.contains(">Save<"), "{out}");
        assert!(out.contains(TOOLTIP_ARROW_CLASS), "{out}");
        assert!(out.contains("data-side=\"right\""), "{out}");
    }

    #[test]
    fn tooltip_title_and_description_are_slots() {
        let out = (view! {
            <Tooltip
                content="fallback"
                trigger=trigger()
                open=true
                title="Heading"
                description="More detail"
                side=TooltipSide::Top
            />
        })
        .into_view()
        .to_html();
        assert!(out.contains(">Heading<"), "{out}");
        assert!(out.contains(TOOLTIP_DESCRIPTION_CLASS), "{out}");
        assert!(out.contains(">More detail<"), "{out}");
        assert!(!out.contains(">fallback<"), "{out}");
        assert!(out.contains("data-side=\"top\""), "{out}");
    }

    #[test]
    fn controlled_tooltip_emits_exit_animation_state() {
        let out = (view! {
            <Tooltip content="Save" trigger=trigger() open=true with_exit_animation=true />
        })
        .into_view()
        .to_html();
        assert!(out.contains("data-open"), "{out}");
        assert!(out.contains("data-with-exit-animation"), "{out}");
    }
}
