use leptos::children::{ToChildren, TypedChildrenFn};
use leptos::prelude::*;
#[cfg(target_arch = "wasm32")]
use leptos::wasm_bindgen::closure::Closure;
use leptos::wasm_bindgen::JsCast;

use crate::components::button::join_classes;
use crate::components::next_dom_id;
use crate::components::overlay_support::keyboard_key;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum TabSize {
    Compact,
    #[default]
    Sm,
    Md,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum TabVariant {
    #[default]
    Plain,
    Filled,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum TabOrientation {
    #[default]
    Horizontal,
    Vertical,
}

impl TabSize {
    pub fn as_str(self) -> &'static str {
        match self {
            TabSize::Compact => "compact",
            TabSize::Sm => "sm",
            TabSize::Md => "md",
        }
    }
}

impl TabVariant {
    pub fn as_str(self) -> &'static str {
        match self {
            TabVariant::Plain => "plain",
            TabVariant::Filled => "filled",
        }
    }
}

impl TabOrientation {
    pub fn as_str(self) -> &'static str {
        match self {
            TabOrientation::Horizontal => "horizontal",
            TabOrientation::Vertical => "vertical",
        }
    }
}

pub const TABS_ROOT_CLASS: &str = "t-tabs-root";
pub const TABS_LIST_CLASS: &str = "t-tabs-list";
pub const TABS_TAB_CLASS: &str = "t-tabs-tab";
pub const TABS_CONTENT_CLASS: &str = "t-tabs-content";
pub const TABS_LABEL_CLASS: &str = "t-tabs-label";
pub const TABS_START_ICON_CLASS: &str = "t-tabs-startIcon";
pub const TABS_PANEL_CLASS: &str = "t-tabs-panel";
pub const TABS_INDICATOR_CLASS: &str = "t-tabs-indicator";
pub const TAB_BUTTON_CLASS: &str = "t-tabButton-button";

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct TabItem {
    pub value: String,
    pub label: String,
    pub disabled: bool,
}

impl TabItem {
    pub fn new(value: &str, label: &str) -> Self {
        Self {
            value: value.to_string(),
            label: label.to_string(),
            disabled: false,
        }
    }

    pub fn disabled(value: &str, label: &str) -> Self {
        Self {
            disabled: true,
            ..Self::new(value, label)
        }
    }
}

#[derive(Clone)]
struct TabsContext {
    prefix: String,
    selected: RwSignal<String>,
    controlled: bool,
    on_value_change: Option<Callback<String>>,
    keep_mounted: bool,
    orientation: TabOrientation,
}

impl TabsContext {
    fn tab_id(&self, value: &str) -> String {
        format!("{}-tab-{}", self.prefix, safe_id(value))
    }

    fn panel_id(&self, value: &str) -> String {
        format!("{}-panel-{}", self.prefix, safe_id(value))
    }
}

fn safe_id(value: &str) -> String {
    value
        .as_bytes()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

#[component]
pub fn Tabs(
    #[prop(optional)] default_value: &'static str,
    #[prop(optional, into)] value: Option<Signal<String>>,
    #[prop(optional)] on_value_change: Option<Callback<String>>,
    #[prop(optional)] keep_mounted: bool,
    #[prop(optional)] orientation: Option<TabOrientation>,
    children: Children,
) -> impl IntoView {
    let orientation = orientation.unwrap_or_default();
    let controlled = value.is_some();
    let initial = value
        .map(|value| value.get_untracked())
        .unwrap_or_else(|| default_value.to_string());
    let selected = RwSignal::new(initial);
    #[cfg(target_arch = "wasm32")]
    Effect::new(move |_| {
        if let Some(external) = value {
            let external = external.get();
            if external != selected.get_untracked() {
                selected.set(external);
            }
        }
    });
    let prefix = next_dom_id("t-tabs");
    provide_context(TabsContext {
        prefix,
        selected,
        controlled,
        on_value_change,
        keep_mounted,
        orientation,
    });
    view! {
        <div class=TABS_ROOT_CLASS data-orientation=orientation.as_str()>
            {children()}
        </div>
    }
}

fn next_enabled_tab(
    key: &str,
    current: usize,
    tabs: &[TabItem],
    orientation: TabOrientation,
    loop_focus: bool,
    rtl: bool,
) -> Option<usize> {
    if tabs.is_empty() {
        return None;
    }
    let forward = match key {
        "Home" | "End" => true,
        "ArrowRight" => !rtl,
        "ArrowLeft" => rtl,
        "ArrowDown" => true,
        "ArrowUp" => false,
        _ => return None,
    };
    let valid = matches!(
        (orientation, key),
        (TabOrientation::Horizontal, "ArrowRight" | "ArrowLeft")
            | (TabOrientation::Vertical, "ArrowDown" | "ArrowUp")
            | (_, "Home" | "End")
    );
    if !valid {
        return None;
    }
    let last = tabs.len() - 1;
    let target = match key {
        "Home" => 0,
        "End" => last,
        _ => {
            let mut candidate = current;
            for _ in 0..tabs.len() {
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
                if !tabs[candidate].disabled {
                    return Some(candidate);
                }
            }
            return None;
        }
    };
    if tabs[target].disabled {
        let direction = if key == "End" { -1_isize } else { 1 };
        let mut candidate = target as isize;
        for _ in 0..tabs.len() {
            candidate += direction;
            if candidate < 0 || candidate >= tabs.len() as isize {
                if !loop_focus {
                    return None;
                }
                candidate = if direction > 0 { 0 } else { last as isize };
            }
            if !tabs[candidate as usize].disabled {
                return Some(candidate as usize);
            }
        }
        None
    } else {
        Some(target)
    }
}

#[cfg(target_arch = "wasm32")]
fn position_tab_indicator(
    list: &web_sys::Element,
    indicator: &web_sys::HtmlElement,
    orientation: TabOrientation,
) {
    let Some(selected) = list
        .query_selector("[role='tab'][aria-selected='true']")
        .ok()
        .flatten()
    else {
        let _ = indicator.style().set_property("opacity", "0");
        return;
    };
    let list_rect = list.get_bounding_client_rect();
    let tab_rect = selected.get_bounding_client_rect();
    let style = indicator.style();
    let rtl = web_sys::window()
        .and_then(|window| window.document())
        .and_then(|document| document.document_element())
        .is_some_and(|root| root.get_attribute("dir").as_deref() == Some("rtl"));
    match orientation {
        TabOrientation::Horizontal => {
            let _ = style.set_property("--active-tab-width", &format!("{}px", tab_rect.width()));
            let _ = style.remove_property("--active-tab-height");
            let _ = style.remove_property("--active-tab-top");
            if rtl {
                let right = list_rect.right() - tab_rect.right() + list.scroll_left() as f64;
                let _ = style.set_property("--active-tab-left", "auto");
                let _ = style.set_property("--active-tab-right", &format!("{right}px"));
            } else {
                let left = tab_rect.left() - list_rect.left() + list.scroll_left() as f64;
                let _ = style.set_property("--active-tab-left", &format!("{left}px"));
                let _ = style.set_property("--active-tab-right", "auto");
            }
        }
        TabOrientation::Vertical => {
            let top = tab_rect.top() - list_rect.top() + list.scroll_top() as f64;
            let _ = style.set_property("--active-tab-height", &format!("{}px", tab_rect.height()));
            let _ = style.set_property("--active-tab-top", &format!("{top}px"));
            let _ = style.remove_property("--active-tab-width");
            let _ = style.remove_property("--active-tab-left");
            let _ = style.remove_property("--active-tab-right");
        }
    }
    let _ = style.set_property("opacity", "1");
}

#[component]
pub fn TabList(
    tabs: Vec<TabItem>,
    #[prop(optional)] size: Option<TabSize>,
    #[prop(optional)] variant: Option<TabVariant>,
    #[prop(optional)] orientation: Option<TabOrientation>,
    #[prop(optional = true)] loop_focus: bool,
    #[prop(optional)] class: &'static str,
) -> impl IntoView {
    let size = size.unwrap_or_default();
    let variant = variant.unwrap_or_default();
    let context = expect_context::<TabsContext>();
    let orientation = orientation.unwrap_or(context.orientation);
    let on_value_change = context.on_value_change;
    let controlled = context.controlled;
    let selected = context.selected;
    let initial_index = tabs
        .iter()
        .position(|tab| tab.value == selected.get_untracked() && !tab.disabled)
        .or_else(|| tabs.iter().position(|tab| !tab.disabled))
        .unwrap_or(0);
    let focused_index = RwSignal::new(initial_index);
    let focused_tab = RwSignal::new(None::<usize>);
    let list_ref = NodeRef::<leptos::html::Div>::new();
    let indicator_ref = NodeRef::<leptos::html::Span>::new();
    let root_class = join_classes(&[
        Some(TABS_LIST_CLASS),
        if class.is_empty() { None } else { Some(class) },
    ]);

    #[cfg(target_arch = "wasm32")]
    let tabs_for_effect = tabs.clone();
    #[cfg(target_arch = "wasm32")]
    Effect::new(move |_| {
        let selected_value = selected.get();
        if let Some(index) = tabs_for_effect
            .iter()
            .position(|tab| tab.value == selected_value && !tab.disabled)
        {
            focused_index.set(index);
        }
    });

    #[cfg(target_arch = "wasm32")]
    Effect::new(move |_| {
        let _ = selected.get();
        request_animation_frame(move || {
            let (Some(list), Some(indicator)) =
                (list_ref.get_untracked(), indicator_ref.get_untracked())
            else {
                return;
            };
            position_tab_indicator(list.as_ref(), indicator.as_ref(), orientation);
        });
    });

    #[cfg(target_arch = "wasm32")]
    {
        let resize_store = StoredValue::new_local(Closure::<dyn FnMut()>::new(move || {
            request_animation_frame(move || {
                let (Some(list), Some(indicator)) =
                    (list_ref.get_untracked(), indicator_ref.get_untracked())
                else {
                    return;
                };
                position_tab_indicator(list.as_ref(), indicator.as_ref(), orientation);
            });
        }));
        let observer_store = StoredValue::new_local(None::<web_sys::ResizeObserver>);
        request_animation_frame(move || {
            let Some(list) = list_ref.get_untracked() else {
                return;
            };
            let Ok(observer) = resize_store.with_value(|callback| {
                web_sys::ResizeObserver::new(callback.as_ref().unchecked_ref())
            }) else {
                return;
            };
            observer.observe(list.as_ref());
            observer_store.set_value(Some(observer));
        });
        on_cleanup(move || {
            resize_store.with_value(|_| {});
            observer_store.with_value(|observer| {
                if let Some(observer) = observer {
                    observer.disconnect();
                }
            });
        });
    }

    let tabs_view: Vec<_> = tabs
        .iter()
        .enumerate()
        .map(|(index, tab)| {
            let tab_value = tab.value.clone();
            let selected_value = tab.value.clone();
            let label = tab.label.clone();
            let disabled = tab.disabled;
            let id = context.tab_id(&tab.value);
            let panel_id = context.panel_id(&tab.value);
            view! {
                <button
                    type="button"
                    id=id
                    class=join_classes(&[Some(TABS_TAB_CLASS), Some(TAB_BUTTON_CLASS)])
                    role="tab"
                    aria-selected=move || (selected.get() == selected_value.clone()).to_string()
                    aria-controls=panel_id
                    aria-disabled=disabled.then_some("true")
                    disabled=disabled
                    tabindex=move || if focused_index.get() == index { "0" } else { "-1" }
                    data-active={
                        let value = tab_value.clone();
                        move || (selected.get() == value.clone()).then_some("")
                    }
                    data-disabled=disabled.then_some("")
                    data-highlighted=move || (focused_tab.get() == Some(index)).then_some("")
                    data-size=size.as_str()
                    data-variant=variant.as_str()
                    data-value=tab.value.clone()
                    on:click=move |_| {
                        if disabled {
                            return;
                        }
                        if selected.get_untracked() != tab_value.clone() {
                            if !controlled {
                                selected.set(tab_value.clone());
                            }
                            if let Some(on_value_change) = on_value_change {
                                on_value_change.run(tab_value.clone());
                            }
                        }
                    }
                    on:focus=move |_| {
                        focused_index.set(index);
                        focused_tab.set(Some(index));
                    }
                    on:blur=move |_| {
                        if focused_tab.get_untracked() == Some(index) {
                            focused_tab.set(None);
                        }
                    }
                >
                    <span class=TABS_CONTENT_CLASS>
                        <span class=TABS_LABEL_CLASS>{label}</span>
                    </span>
                </button>
            }
        })
        .collect();

    view! {
        <div
            node_ref=list_ref
            class=root_class
            role="tablist"
            aria-orientation=move || (orientation == TabOrientation::Vertical).then_some("vertical")
            data-size=size.as_str()
            data-variant=variant.as_str()
            data-orientation=orientation.as_str()
            on:keydown=move |event| {
                if event.alt_key() || event.ctrl_key() || event.meta_key() || event.shift_key() {
                    return;
                }
                let key = keyboard_key(event.as_ref()).unwrap_or_default();
                let current = focused_index.get_untracked();
                if matches!(key.as_str(), "Enter" | " ") {
                    event.prevent_default();
                    let Some(tab) = tabs.get(current) else {
                        return;
                    };
                    if tab.disabled {
                        return;
                    }
                    let next = tab.value.clone();
                    if selected.get_untracked() != next {
                        if !controlled {
                            selected.set(next.clone());
                        }
                        if let Some(on_value_change) = on_value_change {
                            on_value_change.run(next);
                        }
                    }
                    return;
                }
                let rtl = web_sys::window()
                    .and_then(|window| window.document())
                    .and_then(|document| document.document_element())
                    .is_some_and(|root| root.get_attribute("dir").as_deref() == Some("rtl"));
                let Some(next) = next_enabled_tab(
                    &key,
                    current,
                    &tabs,
                    orientation,
                    loop_focus,
                    rtl,
                ) else {
                    return;
                };
                event.prevent_default();
                event.stop_propagation();
                focused_index.set(next);
                request_animation_frame(move || {
                    let Some(list) = list_ref.get_untracked() else {
                        return;
                    };
                    let Some(tab) = list
                        .query_selector_all("[role='tab']")
                        .ok()
                        .and_then(|nodes| nodes.item(next as u32))
                        .and_then(|node| node.dyn_into::<web_sys::HtmlElement>().ok())
                    else {
                        return;
                    };
                    let _ = tab.focus();
                });
            }
        >
            {tabs_view}
            <span
                node_ref=indicator_ref
                class=TABS_INDICATOR_CLASS
                role="presentation"
                aria-hidden="true"
            ></span>
        </div>
    }
}

#[component]
pub fn TabPanel(
    #[prop(optional)] value: &'static str,
    #[prop(optional)] children: Option<ChildrenFn>,
    #[prop(optional)] class: &'static str,
) -> impl IntoView {
    let panel_class = join_classes(&[
        Some(TABS_PANEL_CLASS),
        if class.is_empty() { None } else { Some(class) },
    ]);
    let context = expect_context::<TabsContext>();
    let active = move || context.selected.get() == value;
    let children = children.unwrap_or_else(|| ChildrenFn::to_children(|| ()));
    let children = TypedChildrenFn::<AnyView>::to_children(move || children.clone()());
    view! {
        <div
            class=panel_class
            id=context.panel_id(value)
            role="tabpanel"
            aria-labelledby=context.tab_id(value)
            data-value=value
            data-hidden=move || (!active()).then_some("")
            hidden=move || !active()
            tabindex=move || if active() { "0" } else { "-1" }
        >
            {Show(
                ShowProps::builder()
                    .children(children)
                    .when(move || context.keep_mounted || active())
                    .fallback(|| view! { <span hidden></span> })
                    .build(),
            )}
        </div>
    }
    .into_any()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn render(build: impl FnOnce() -> AnyView) -> String {
        Owner::default().with(move || build().to_html())
    }

    #[test]
    fn tablist_emits_tablist_role_and_tabs() {
        let out = render(|| {
            view! {
                <Tabs default_value="a">
                    <TabList
                        tabs=vec![TabItem::new("a", "Alpha"), TabItem::new("b", "Beta")]
                    />
                </Tabs>
            }
            .into_any()
        });
        assert!(out.contains(TABS_LIST_CLASS), "{out}");
        assert!(out.contains("role=\"tablist\""), "{out}");
        assert!(out.matches(TABS_TAB_CLASS).count() >= 2, "{out}");
        assert!(out.contains("role=\"tab\""), "{out}");
        assert!(out.contains(">Alpha<"), "{out}");
        assert!(out.contains(">Beta<"), "{out}");
        assert!(out.contains("data-active"), "{out}");
        assert!(out.contains("aria-selected=\"true\""), "{out}");
        assert!(out.contains("aria-selected=\"false\""), "{out}");
        assert!(out.contains("aria-controls=\""), "{out}");
        assert!(out.contains("data-size=\"sm\""), "{out}");
        assert!(out.contains("data-variant=\"plain\""), "{out}");
    }

    #[test]
    fn selected_tab_matches_value() {
        let out = render(|| {
            view! {
                <Tabs default_value="b">
                    <TabList
                        tabs=vec![TabItem::new("a", "A"), TabItem::new("b", "B")]
                    />
                </Tabs>
            }
            .into_any()
        });
        let b_idx = out.find(">B<").unwrap();
        let a_idx = out.find(">A<").unwrap();
        let b_selected = out[..b_idx].matches("data-active").count();
        let a_selected = out[..a_idx].matches("data-active").count();
        assert_eq!(a_selected, 0, "tab a must not be highlighted");
        assert!(b_selected > a_selected, "tab b must be highlighted");
        assert!(out.contains("data-value=\"b\""), "{out}");
    }

    #[test]
    fn indicator_and_tab_button_classes() {
        let out = render(|| {
            view! {
                <Tabs default_value="x">
                    <TabList tabs=vec![TabItem::new("x", "X")] size=TabSize::Sm/>
                </Tabs>
            }
            .into_any()
        });
        assert!(out.contains(TABS_INDICATOR_CLASS), "{out}");
        assert!(out.contains(TAB_BUTTON_CLASS), "{out}");
        assert!(out.contains(TABS_LABEL_CLASS), "{out}");
        assert!(out.contains("data-size=\"sm\""), "{out}");
    }

    #[test]
    fn tab_panel_uses_role_and_value() {
        let out = render(|| {
            view! {
                <Tabs default_value="a">
                    <TabPanel value="a">{"Body"}</TabPanel>
                </Tabs>
            }
            .into_any()
        });
        assert!(out.contains(TABS_PANEL_CLASS), "{out}");
        assert!(out.contains("role=\"tabpanel\""), "{out}");
        assert!(out.contains("data-value=\"a\""), "{out}");
        assert!(out.contains("aria-labelledby=\""), "{out}");
        assert!(out.contains(">Body<"), "{out}");
    }

    #[test]
    fn root_links_tabs_and_panels_with_stable_ids() {
        let out = render(|| {
            view! {
                <Tabs default_value="a">
                    <TabList tabs=vec![TabItem::new("a", "A"), TabItem::new("b", "B")] />
                    <TabPanel value="a">{"Panel A"}</TabPanel>
                    <TabPanel value="b">{"Panel B"}</TabPanel>
                </Tabs>
            }
            .into_any()
        });
        assert!(out.contains("aria-controls=\"t-tabs-"), "{out}");
        assert!(out.contains("aria-labelledby=\"t-tabs-"), "{out}");
        assert!(out.contains(">Panel A<"), "{out}");
        assert!(!out.contains(">Panel B<"), "{out}");
    }

    #[test]
    fn keyboard_navigation_wraps_and_skips_disabled_tabs() {
        let tabs = vec![
            TabItem::new("a", "A"),
            TabItem::disabled("b", "B"),
            TabItem::new("c", "C"),
        ];
        assert_eq!(
            next_enabled_tab(
                "ArrowRight",
                0,
                &tabs,
                TabOrientation::Horizontal,
                true,
                false
            ),
            Some(2)
        );
        assert_eq!(
            next_enabled_tab(
                "ArrowRight",
                2,
                &tabs,
                TabOrientation::Horizontal,
                true,
                false
            ),
            Some(0)
        );
        assert_eq!(
            next_enabled_tab(
                "ArrowLeft",
                0,
                &tabs,
                TabOrientation::Horizontal,
                true,
                false
            ),
            Some(2)
        );
        assert_eq!(
            next_enabled_tab(
                "ArrowRight",
                0,
                &tabs,
                TabOrientation::Horizontal,
                false,
                false
            ),
            Some(2)
        );
        assert_eq!(
            next_enabled_tab("ArrowDown", 0, &tabs, TabOrientation::Vertical, true, false),
            Some(2)
        );
        assert_eq!(
            next_enabled_tab(
                "ArrowDown",
                0,
                &tabs,
                TabOrientation::Horizontal,
                true,
                false
            ),
            None
        );
    }
}
