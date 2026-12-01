use leptos::callback::Callable;
use leptos::prelude::*;
#[cfg(target_arch = "wasm32")]
use leptos::wasm_bindgen::closure::Closure;
use leptos::wasm_bindgen::JsCast;

use crate::components::button::join_classes;
#[cfg(target_arch = "wasm32")]
use crate::components::overlay_support::document;
#[cfg(target_arch = "wasm32")]
use crate::components::overlay_support::restore_focus;
#[cfg(target_arch = "wasm32")]
use crate::components::overlay_support::window;
use crate::components::overlay_support::{is_editable_target, keyboard_key};
#[cfg(target_arch = "wasm32")]
use crate::components::popover::position_popover;
#[cfg(target_arch = "wasm32")]
use crate::components::popover::PopoverPlacement;
use crate::icons::{Icon, IconCheck, IconStroke};

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum MenuPlacement {
    #[default]
    BottomStart,
    Bottom,
    BottomEnd,
    TopStart,
    Top,
    TopEnd,
}

impl MenuPlacement {
    pub fn as_str(self) -> &'static str {
        match self {
            MenuPlacement::BottomStart => "bottom-start",
            MenuPlacement::Bottom => "bottom",
            MenuPlacement::BottomEnd => "bottom-end",
            MenuPlacement::TopStart => "top-start",
            MenuPlacement::Top => "top",
            MenuPlacement::TopEnd => "top-end",
        }
    }

    #[cfg(target_arch = "wasm32")]
    fn popover_placement(self) -> PopoverPlacement {
        match self {
            MenuPlacement::BottomStart => PopoverPlacement::BottomStart,
            MenuPlacement::Bottom => PopoverPlacement::Bottom,
            MenuPlacement::BottomEnd => PopoverPlacement::BottomEnd,
            MenuPlacement::TopStart => PopoverPlacement::TopStart,
            MenuPlacement::Top => PopoverPlacement::Top,
            MenuPlacement::TopEnd => PopoverPlacement::TopEnd,
        }
    }
}

#[cfg(target_arch = "wasm32")]
fn menu_is_staticly_positioned(element: &web_sys::HtmlElement) -> bool {
    match window().and_then(|window| window.get_computed_style(element).ok().flatten()) {
        Some(style) => style.get_property_value("position").ok().as_deref() == Some("static"),
        None => true,
    }
}

pub const MENU_ROOT_CLASS: &str = "t-menu-root";
pub const MENU_CONTENT_CLASS: &str = "t-menu-content";
pub const MENU_SECTION_CLASS: &str = "t-menu-section";
pub const MENU_GROUP_CLASS: &str = "t-menu-group";
pub const MENU_GROUP_LABEL_CLASS: &str = "t-menu-groupLabel";
pub const MENU_SEPARATOR_CLASS: &str = "t-menu-separator";
pub const MENU_ITEM_CLASS: &str = "t-menu-item";
pub const MENU_ITEM_LABEL_CLASS: &str = "t-menu-itemLabel";
pub const MENU_ITEM_START_ICON_CLASS: &str = "t-menu-itemStartIcon";
pub const MENU_ITEM_END_CLASS: &str = "t-menu-itemEnd";

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct MenuItemDef {
    pub label: String,
    pub value: String,
    pub selected: bool,
    pub disabled: bool,
    pub accent: &'static str,
    pub icon: Option<&'static str>,
}

impl MenuItemDef {
    pub fn new(label: &str) -> Self {
        Self {
            label: label.to_string(),
            value: label.to_string(),
            selected: false,
            disabled: false,
            accent: "default",
            icon: None,
        }
    }

    pub fn with_value(label: &str, value: &str) -> Self {
        Self {
            value: value.to_string(),
            ..Self::new(label)
        }
    }

    pub fn selected(label: &str) -> Self {
        Self {
            selected: true,
            ..Self::new(label)
        }
    }
}

fn next_enabled_index(
    key: &str,
    current: usize,
    items: &[MenuItemDef],
    loop_focus: bool,
) -> Option<usize> {
    if items.is_empty() {
        return None;
    }
    let last = items.len() - 1;
    if key == "Home" || key == "End" {
        for offset in 0..items.len() {
            let index = if key == "Home" { offset } else { last - offset };
            if !items[index].disabled {
                return Some(index);
            }
        }
        return None;
    }
    let forward = match key {
        "ArrowDown" => true,
        "ArrowUp" => false,
        _ => return None,
    };
    let mut candidate = current;
    for _ in 0..items.len() {
        candidate = if forward {
            if candidate == last {
                if !loop_focus {
                    return None;
                }
                0
            } else {
                candidate + 1
            }
        } else if candidate == 0 {
            if !loop_focus {
                return None;
            }
            last
        } else {
            candidate - 1
        };
        if !items[candidate].disabled {
            return Some(candidate);
        }
    }
    None
}

fn next_typeahead_index(
    query: &str,
    current: usize,
    items: &[MenuItemDef],
    repeated: bool,
) -> Option<usize> {
    if query.is_empty() {
        return None;
    }
    let start = if repeated { current + 1 } else { current };
    for offset in 0..items.len() {
        let index = (start + offset) % items.len();
        if !items[index].disabled
            && items[index]
                .label
                .to_lowercase()
                .starts_with(&query.to_lowercase())
        {
            return Some(index);
        }
    }
    None
}

#[component]
pub fn Menu(
    #[prop(optional)] items: Vec<MenuItemDef>,
    #[prop(optional, into)] open: Option<Signal<bool>>,
    #[prop(optional)] default_open: bool,
    #[prop(optional)] trigger_ref: Option<NodeRef<leptos::html::Button>>,
    #[prop(optional)] placement: Option<MenuPlacement>,
    #[prop(optional)] group_label: &'static str,
    #[prop(optional)] header: Option<AnyView>,
    #[prop(optional)] class: &'static str,
    #[prop(optional)] aria_label: &'static str,
    #[prop(optional, into)] on_select: Option<Callback<String>>,
    #[prop(optional, into)] on_close: Option<Callback<()>>,
) -> impl IntoView {
    let controlled = open.is_some();
    #[cfg(not(target_arch = "wasm32"))]
    let _ = trigger_ref;
    let (internal_open, set_internal_open) = signal(default_open);
    let open = open.unwrap_or(internal_open.into());
    let mounted = RwSignal::new(open.get_untracked());
    let entered = RwSignal::new(if cfg!(target_arch = "wasm32") {
        false
    } else {
        open.get_untracked()
    });
    #[cfg(target_arch = "wasm32")]
    let was_motion_open = RwSignal::new(false);
    let request_close = move || {
        if let Some(on_close) = on_close {
            on_close.run(());
        }
        if !controlled {
            set_internal_open.set(false);
        }
    };
    let placement = placement.unwrap_or_default();
    let root_class = join_classes(&[
        Some(MENU_ROOT_CLASS),
        if class.is_empty() { None } else { Some(class) },
    ]);
    let root_ref = NodeRef::<leptos::html::Div>::new();
    let item_refs: Vec<NodeRef<leptos::html::Button>> =
        (0..items.len()).map(|_| NodeRef::new()).collect();
    let initial_index = items
        .iter()
        .position(|item| item.selected && !item.disabled)
        .or_else(|| items.iter().position(|item| !item.disabled))
        .unwrap_or(0);
    let focused_index = RwSignal::new(initial_index);
    let typeahead = RwSignal::new((String::new(), 0.0_f64));
    #[cfg(target_arch = "wasm32")]
    let previous_focus = StoredValue::new_local(None::<web_sys::Element>);
    #[cfg(target_arch = "wasm32")]
    let was_open = RwSignal::new(false);
    #[cfg(target_arch = "wasm32")]
    let refs_for_effect = item_refs.clone();

    #[cfg(target_arch = "wasm32")]
    Effect::new(move |_| {
        let is_open = open.get();
        if is_open {
            mounted.set(true);
            if !was_motion_open.get_untracked() {
                entered.set(false);
                request_animation_frame(move || {
                    if open.get_untracked() {
                        entered.set(true);
                    }
                });
            }
        } else {
            entered.set(false);
            crate::spawn_scoped(async move {
                gloo_timers::future::TimeoutFuture::new(150).await;
                if !open.get_untracked() {
                    mounted.set(false);
                }
            });
        }
        was_motion_open.set(is_open);
    });

    #[cfg(target_arch = "wasm32")]
    Effect::new(move |_| {
        let is_open = open.get();
        if is_open && !was_open.get_untracked() {
            previous_focus.set_value(
                document()
                    .and_then(|document| document.active_element())
                    .and_then(|element| element.dyn_into::<web_sys::Element>().ok()),
            );
            let index = focused_index.get_untracked();
            let refs = refs_for_effect.clone();
            let anchor_root = root_ref;
            let anchor_trigger = trigger_ref;
            let anchor_placement = placement;
            request_animation_frame(move || {
                if !open.get_untracked() {
                    return;
                }
                if let Some(root) = anchor_root.get_untracked() {
                    if let Some(trigger) =
                        anchor_trigger.and_then(|trigger| trigger.get_untracked())
                    {
                        if menu_is_staticly_positioned(&root) {
                            position_popover(&trigger, &root, anchor_placement.popover_placement());
                        }
                    }
                }
                if let Some(item) = refs.get(index).and_then(|node| node.get_untracked()) {
                    let _ = item.focus();
                }
            });
        } else if !is_open && was_open.get_untracked() {
            let active_inside = document()
                .and_then(|document| document.active_element())
                .and_then(|element| element.dyn_into::<web_sys::Element>().ok())
                .is_some_and(|active| {
                    root_ref
                        .get_untracked()
                        .is_some_and(|root| root.contains(Some(&active)))
                });
            if active_inside {
                restore_focus(previous_focus.with_value(|previous| previous.clone()));
            }
        }
        was_open.set(is_open);
    });

    #[cfg(target_arch = "wasm32")]
    on_cleanup(move || {
        if was_open.get_untracked() {
            restore_focus(previous_focus.with_value(|previous| previous.clone()));
        }
    });

    #[cfg(target_arch = "wasm32")]
    {
        let outside_root = root_ref;
        let outside_trigger = trigger_ref;
        let outside_store = StoredValue::new_local(
            Closure::<dyn FnMut(&web_sys::MouseEvent)>::new(move |event: &web_sys::MouseEvent| {
                if !open.get_untracked() {
                    return;
                }
                let Some(target) = event
                    .target()
                    .and_then(|target| target.dyn_into::<web_sys::Element>().ok())
                else {
                    return;
                };
                let inside = outside_root
                    .get_untracked()
                    .is_some_and(|root| root.contains(Some(&target)))
                    || outside_trigger
                        .and_then(|trigger| trigger.get_untracked())
                        .is_some_and(|trigger| trigger.contains(Some(&target)));
                if !inside {
                    request_close();
                }
            }),
        );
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

        let focus_root = root_ref;
        let focus_trigger = trigger_ref;
        let focus_store = StoredValue::new_local(Closure::<dyn FnMut(&web_sys::FocusEvent)>::new(
            move |event: &web_sys::FocusEvent| {
                if !open.get_untracked() {
                    return;
                }
                let Some(target) = event
                    .target()
                    .and_then(|target| target.dyn_into::<web_sys::Element>().ok())
                else {
                    return;
                };
                let inside = focus_root
                    .get_untracked()
                    .is_some_and(|root| root.contains(Some(&target)))
                    || focus_trigger
                        .and_then(|trigger| trigger.get_untracked())
                        .is_some_and(|trigger| trigger.contains(Some(&target)));
                if !inside {
                    request_close();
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
    }

    let items_view: Vec<_> = items
        .iter()
        .enumerate()
        .map(|(index, item)| {
            let label = item.label.clone();
            let selected = item.selected;
            let disabled = item.disabled;
            let accent = item.accent;
            let item_ref = item_refs[index];
            let value_for_click = item.value.clone();
            let selection_mode = items.iter().any(|item| item.selected);
            view! {
                <button
                    node_ref=item_ref
                    type="button"
                    class=MENU_ITEM_CLASS
                    role=if selection_mode { "menuitemradio" } else { "menuitem" }
                    disabled=disabled
                    aria-disabled=disabled.then_some("true")
                    aria-checked=selection_mode.then_some(selected.to_string())
                    data-accent=accent
                    data-selected=selected.then_some("")
                    data-disabled=disabled.then_some("")
                    data-highlighted=move || (focused_index.get() == index).then_some("")
                    tabindex=move || if focused_index.get() == index { "0" } else { "-1" }
                    on:focus=move |_| focused_index.set(index)
                    on:click=move |_| {
                        if disabled {
                            return;
                        }
                        if let Some(on_select) = on_select {
                            on_select.run(value_for_click.clone());
                        }
                    }
                >
                    {item.icon.map(|name| view! {
                        <span class=MENU_ITEM_START_ICON_CLASS aria-hidden="true">
                            <Icon name=name size=16 stroke=IconStroke::Sm />
                        </span>
                    })}
                    <span class=MENU_ITEM_LABEL_CLASS>{label}</span>
                    <span class=MENU_ITEM_END_CLASS>
                        {selected.then_some(view! { <IconCheck size=16 /> })}
                    </span>
                </button>
            }
        })
        .collect();
    let header_slot = header;
    let group = if group_label.is_empty() {
        None
    } else {
        Some(group_label.to_string())
    };
    let items_for_keyboard = items.clone();
    let refs_for_keyboard = item_refs.clone();

    view! {
        <div
            node_ref=root_ref
            class=root_class
            role="menu"
            aria-label=aria_label
            data-placement=placement.as_str()
            data-state=move || if open.get() { "open" } else { "closed" }
            data-starting-style=move || (open.get() && !entered.get()).then_some("")
            data-ending-style=move || (!open.get() && mounted.get()).then_some("")
            inert=move || (!open.get()).then_some("")
            hidden=move || !mounted.get()
            on:keydown=move |event| {
                if !open.get_untracked() {
                    return;
                }
                let key = keyboard_key(event.as_ref()).unwrap_or_default();
                if key == "Escape" || (key == "Tab" && event.shift_key()) {
                    event.prevent_default();
                    event.stop_propagation();
                    request_close();
                    return;
                }
                if key == "Tab" {
                    return;
                }
                if event.alt_key() || event.ctrl_key() || event.meta_key() {
                    return;
                }
                let current = focused_index.get_untracked();
                if let Some(next) = next_enabled_index(
                    &key,
                    current,
                    &items_for_keyboard,
                    true,
                ) {
                    event.prevent_default();
                    event.stop_propagation();
                    focused_index.set(next);
                    let refs = refs_for_keyboard.clone();
                    request_animation_frame(move || {
                        if let Some(item) = refs.get(next).and_then(|node| node.get_untracked()) {
                            let _ = item.focus();
                        }
                    });
                    return;
                }
                if key.len() == 1
                    && !key.chars().next().is_some_and(char::is_whitespace)
                    && !is_editable_target(event.target().and_then(|target| {
                        target.dyn_into::<web_sys::Element>().ok()
                    }))
                {
                    let now = js_sys::Date::now();
                    let (previous, at) = typeahead.get_untracked();
                    let within_window = now - at < 500.0;
                    let repeated = within_window && previous == key;
                    let query = if within_window && !repeated {
                        format!("{previous}{key}")
                    } else {
                        key.clone()
                    };
                    typeahead.set((query.clone(), now));
                    if let Some(next) = next_typeahead_index(
                        &query,
                        current,
                        &items_for_keyboard,
                        repeated,
                    ) {
                        event.prevent_default();
                        focused_index.set(next);
                        let refs = refs_for_keyboard.clone();
                        request_animation_frame(move || {
                            if let Some(item) = refs.get(next).and_then(|node| node.get_untracked()) {
                                let _ = item.focus();
                            }
                        });
                    }
                }
            }
        >
            {header_slot.map(|node| view! { <div class=MENU_SECTION_CLASS>{node}</div> })}
            {group.map(|label| view! {
                <div class=MENU_GROUP_CLASS>
                    <div class=MENU_GROUP_LABEL_CLASS>{label}</div>
                </div>
            })}
            <div class=MENU_CONTENT_CLASS>{items_view}</div>
            <div class=MENU_SEPARATOR_CLASS role="separator"></div>
        </div>
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn menu_emits_menu_roles_and_item_contract() {
        let out = (view! {
            <Menu
                items=vec![
                    MenuItemDef::selected("Edit"),
                    MenuItemDef {
                        disabled: true,
                        accent: "danger",
                        ..MenuItemDef::new("Delete")
                    },
                ]
                open=true
            />
        })
        .into_view()
        .to_html();
        assert!(out.contains(MENU_ROOT_CLASS), "{out}");
        assert!(out.contains("role=\"menu\""), "{out}");
        assert!(out.contains("data-placement=\"bottom-start\""), "{out}");
        assert!(out.contains("data-state=\"open\""), "{out}");
        assert!(out.contains(MENU_CONTENT_CLASS), "{out}");
        assert!(out.contains("role=\"menuitemradio\""), "{out}");
        assert!(out.matches("role=\"menuitemradio\"").count() == 2, "{out}");
        assert!(out.contains("aria-checked=\"false\""), "{out}");
        assert!(out.contains("disabled"), "{out}");
        assert!(out.contains(">Edit<"), "{out}");
        assert!(out.contains(">Delete<"), "{out}");
        assert!(out.contains("data-selected"), "{out}");
        assert!(out.contains("aria-disabled=\"true\""), "{out}");
        assert!(out.contains("data-accent=\"danger\""), "{out}");
        assert!(out.contains(MENU_SEPARATOR_CLASS), "{out}");
    }

    #[test]
    fn menu_group_label_and_header() {
        let out = (view! {
            <Menu
                group_label="Actions"
                header=view! { <div class="h">{"Header"}</div> }.into_any()
            />
        })
        .into_view()
        .to_html();
        assert!(out.contains(MENU_GROUP_LABEL_CLASS), "{out}");
        assert!(out.contains(">Actions<"), "{out}");
        assert!(out.contains(">Header<"), "{out}");
        assert!(out.contains(MENU_SECTION_CLASS), "{out}");
    }

    #[test]
    fn placement_tokens() {
        assert_eq!(MenuPlacement::BottomStart.as_str(), "bottom-start");
        assert_eq!(MenuPlacement::TopEnd.as_str(), "top-end");
    }

    #[test]
    fn keyboard_navigation_wraps_and_skips_disabled_items() {
        let items = vec![
            MenuItemDef::new("Edit"),
            MenuItemDef {
                disabled: true,
                ..MenuItemDef::new("Delete")
            },
            MenuItemDef::new("Archive"),
        ];
        assert_eq!(next_enabled_index("ArrowDown", 0, &items, true), Some(2));
        assert_eq!(next_enabled_index("ArrowDown", 2, &items, true), Some(0));
        assert_eq!(next_enabled_index("ArrowUp", 0, &items, true), Some(2));
        assert_eq!(next_enabled_index("End", 0, &items, true), Some(2));
        assert_eq!(next_enabled_index("Home", 2, &items, true), Some(0));
    }

    #[test]
    fn typeahead_matches_case_insensitive_prefixes_and_cycles() {
        let items = vec![
            MenuItemDef::new("Edit"),
            MenuItemDef::new("Export"),
            MenuItemDef::new("Archive"),
        ];
        assert_eq!(next_typeahead_index("e", 0, &items, false), Some(0));
        assert_eq!(next_typeahead_index("e", 0, &items, true), Some(1));
        assert_eq!(next_typeahead_index("a", 0, &items, false), Some(2));
    }
}
