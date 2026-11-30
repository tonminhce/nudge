use leptos::prelude::*;
#[cfg(target_arch = "wasm32")]
use leptos::wasm_bindgen::closure::Closure;
#[cfg(target_arch = "wasm32")]
use leptos::wasm_bindgen::JsCast;
#[cfg(target_arch = "wasm32")]
use leptos::web_sys::Event;

use crate::components::button::join_classes;
use crate::components::input::{InputSize, INPUT_CLASS};
use crate::components::next_dom_id;
use crate::components::overlay_support::overlay_portal;
#[cfg(target_arch = "wasm32")]
use crate::components::popover::{position_popover, PopoverPlacement};

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct SelectItem {
    pub label: String,
    pub selected: bool,
    pub disabled: bool,
}

impl SelectItem {
    pub fn new(label: &str) -> Self {
        Self {
            label: label.to_string(),
            selected: false,
            disabled: false,
        }
    }

    pub fn selected(label: &str) -> Self {
        Self {
            label: label.to_string(),
            selected: true,
            disabled: false,
        }
    }
}

pub const SELECT_TRIGGER_CLASS: &str = "t-select-trigger";
pub const SELECT_VALUE_CLASS: &str = "t-select-value";
pub const SELECT_ICON_CLASS: &str = "t-select-icon";
pub const SELECT_POSITIONER_CLASS: &str = "t-select-positioner";
pub const SELECT_POPUP_CLASS: &str = "t-select-popup";
pub const SELECT_ITEM_CLASS: &str = "t-select-item";
pub const SELECT_INDICATOR_CLASS: &str = "t-select-indicator";
pub const SELECT_GROUP_LABEL_CLASS: &str = "t-select-groupLabel";
pub const SELECT_SEPARATOR_CLASS: &str = "t-select-separator";

pub fn select_trigger_class(size: InputSize, extra: &str) -> String {
    join_classes(&[
        Some(INPUT_CLASS),
        Some(size.class()),
        Some(SELECT_TRIGGER_CLASS),
        if extra.is_empty() { None } else { Some(extra) },
    ])
}

#[component]
pub fn Select(
    placeholder: &'static str,
    #[prop(optional)] value: &'static str,
    #[prop(optional, into)] open: Option<Signal<bool>>,
    #[prop(optional)] default_open: bool,
    #[prop(optional, into)] on_open_change: Option<Callback<bool>>,
    #[prop(optional)] size: Option<InputSize>,
    #[prop(optional)] items: Vec<SelectItem>,
    #[prop(optional)] group_label: &'static str,
    #[prop(optional)] class: &'static str,
) -> impl IntoView {
    let controlled = open.is_some();
    let (internal_open, set_internal_open) = signal(default_open);
    let open = open.unwrap_or(internal_open.into());
    let trigger_id = next_dom_id("t-select-trigger");
    let popup_id = format!("{trigger_id}-popup");
    let trigger_ref = NodeRef::<leptos::html::Button>::new();
    let popup_ref = NodeRef::<leptos::html::Div>::new();
    let request_open_change = move |next: bool| {
        if let Some(on_open_change) = on_open_change {
            on_open_change.run(next);
        }
        if !controlled {
            set_internal_open.set(next);
        }
    };
    let mounted = RwSignal::new(open.get_untracked());
    let entered = RwSignal::new(if cfg!(target_arch = "wasm32") {
        false
    } else {
        open.get_untracked()
    });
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
                    if open.get_untracked() {
                        if let (Some(trigger), Some(popup)) =
                            (trigger_ref.get_untracked(), popup_ref.get_untracked())
                        {
                            position_popover(
                                trigger.unchecked_ref(),
                                popup.unchecked_ref(),
                                PopoverPlacement::BottomStart,
                            );
                        }
                        entered.set(true);
                    }
                });
            }
        } else if was_open.get_untracked() {
            entered.set(false);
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
    {
        let move_trigger = trigger_ref;
        let move_popup = popup_ref;
        let move_store = StoredValue::new_local(Closure::wrap(Box::new(move |_: Event| {
            if !open.get_untracked() {
                return;
            }
            let (Some(trigger), Some(popup)) =
                (move_trigger.get_untracked(), move_popup.get_untracked())
            else {
                return;
            };
            position_popover(
                trigger.unchecked_ref(),
                popup.unchecked_ref(),
                PopoverPlacement::BottomStart,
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
    let size = size.unwrap_or_default();
    let trigger_class = select_trigger_class(size, class);
    let items_view: Vec<_> = items
        .iter()
        .map(|item| {
            let label = item.label.clone();
            let selected = item.selected;
            let disabled = item.disabled;
            view! {
                <div
                    class=SELECT_ITEM_CLASS
                    role="option"
                    aria-selected=selected.then_some("true")
                    data-selected=selected.then_some("")
                    data-disabled=disabled.then_some("")
                    on:click=move |_| {
                        if !disabled {
                            request_open_change(false);
                        }
                    }
                >
                    <span class=SELECT_INDICATOR_CLASS></span>
                    {label}
                </div>
            }
        })
        .collect();
    let shown = if value.is_empty() { placeholder } else { value }.to_string();
    let group = if group_label.is_empty() {
        None
    } else {
        Some(group_label.to_string())
    };
    let items_slot = StoredValue::new_local(items_view);
    let portal_trigger_id = trigger_id.clone();
    let portal_popup_id = popup_id.clone();
    let group_slot = StoredValue::new_local(group);
    let portal_children = move || {
        let portal_trigger_id = portal_trigger_id.clone();
        let portal_popup_id = portal_popup_id.clone();
        let group_slot = group_slot;
        overlay_portal(move || {
            let portal_trigger_id = portal_trigger_id.clone();
            let portal_popup_id = portal_popup_id.clone();
            let group_slot = group_slot;
            view! {
                <Show when=move || mounted.get() fallback=|| view! { <span hidden></span> }>
                    <div
                        node_ref=popup_ref
                        id=portal_popup_id.clone()
                        class=SELECT_POPUP_CLASS
                        role="listbox"
                        aria-labelledby=portal_trigger_id.clone()
                        data-state=move || if open.get() { "open" } else { "closed" }
                        data-starting-style=move || (open.get() && !entered.get()).then_some("")
                        data-ending-style=move || (!open.get() && mounted.get()).then_some("")
                        data-side="bottom"
                        inert=move || (!open.get()).then_some("")
                        tabindex="-1"
                    >
                        {move || group_slot.with_value(|group| group.clone().map(|label| view! { <div class=SELECT_GROUP_LABEL_CLASS>{label}</div> }))}
                        <div class=SELECT_SEPARATOR_CLASS></div>
                        {move || items_slot.with_value(Clone::clone)}
                    </div>
                </Show>
            }
            .into_any()
        })
        .into_view()
        .into_any()
    };
    view! {
        <div class=SELECT_POSITIONER_CLASS data-open=move || open.get().then_some("")>
            <button
                node_ref=trigger_ref
                id=trigger_id
                type="button"
                class=trigger_class
                data-size=size.as_str()
                aria-haspopup="listbox"
                aria-controls=popup_id
                aria-expanded=move || open.get().then_some("true")
                on:click=move |_| request_open_change(!open.get_untracked())
            >
                <span class=SELECT_VALUE_CLASS>{shown}</span>
                <span class=SELECT_ICON_CLASS aria-hidden="true"></span>
            </button>
        </div>
        {portal_children()}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn trigger_uses_input_group_classes_and_select_classes() {
        let out = (view! {
            <Select
                placeholder="Pick"
                open=true
                items=vec![SelectItem { label: "A".into(), selected: true, disabled: false }]
            />
        })
        .into_view()
        .to_html();
        assert!(out.contains(SELECT_TRIGGER_CLASS), "{out}");
        assert!(out.contains(INPUT_CLASS), "{out}");
        assert!(out.contains("t-input-md"), "{out}");
        assert!(out.contains(">Pick<"), "{out}");
        assert!(out.contains(SELECT_VALUE_CLASS), "{out}");
        assert!(out.contains(SELECT_ICON_CLASS), "{out}");
        assert!(out.contains(SELECT_POPUP_CLASS), "{out}");
        assert!(out.contains("role=\"listbox\""), "{out}");
        assert!(out.contains(SELECT_ITEM_CLASS), "{out}");
        assert!(out.contains("data-selected"), "{out}");
        assert!(out.contains(SELECT_INDICATOR_CLASS), "{out}");
        assert!(out.contains("aria-haspopup=\"listbox\""), "{out}");
        assert!(out.contains("aria-controls=\"t-select-trigger-"), "{out}");
        assert!(out.contains("data-state=\"open\""), "{out}");
    }

    #[test]
    fn closed_select_does_not_mount_the_portaled_popup() {
        let out = (view! { <Select placeholder="Pick" /> })
            .into_view()
            .to_html();
        assert!(out.contains(SELECT_POSITIONER_CLASS), "{out}");
        assert!(!out.contains(SELECT_POPUP_CLASS), "{out}");
    }

    #[test]
    fn selected_value_replaces_placeholder() {
        let out = (view! { <Select placeholder="Pick" value="Chosen"/> })
            .into_view()
            .to_html();
        assert!(out.contains(">Chosen<"), "{out}");
        assert!(!out.contains(">Pick<"), "{out}");
    }

    #[test]
    fn select_separator_and_group_label_render() {
        let out = (view! { <Select placeholder="p" group_label="Group" open=true/> })
            .into_view()
            .to_html();
        assert!(out.contains(SELECT_GROUP_LABEL_CLASS), "{out}");
        assert!(out.contains(">Group<"), "{out}");
        assert!(out.contains(SELECT_SEPARATOR_CLASS), "{out}");
    }

    #[test]
    fn select_size_maps_to_input_size_classes() {
        let out = (view! { <Select placeholder="p" size=InputSize::Sm/> })
            .into_view()
            .to_html();
        assert!(out.contains("t-input-sm"), "{out}");
        assert!(out.contains("data-size=\"sm\""), "{out}");
    }

    #[test]
    fn trigger_class_composes_input_and_select_contracts() {
        let cls = select_trigger_class(InputSize::Md, "");
        assert_eq!(
            cls,
            format!("{INPUT_CLASS} t-input-md {SELECT_TRIGGER_CLASS}"),
            "trigger class must equal the upstream composition (SelectTrigger.tsx:18)"
        );
    }

    #[test]
    fn open_state_marks_positioner_and_expanded() {
        let out = (view! { <Select placeholder="p" open=true/> })
            .into_view()
            .to_html();
        assert!(out.contains("data-open"), "{out}");
        assert!(out.contains("aria-expanded=\"true\""), "{out}");
        let out = (view! { <Select placeholder="p"/> }).into_view().to_html();
        assert!(!out.contains("data-open"), "{out}");
    }
}
