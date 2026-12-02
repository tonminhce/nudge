use leptos::prelude::*;

#[cfg(target_arch = "wasm32")]
use wasm_bindgen::JsCast;

use front_ui::components::Tooltip;
use front_ui::components::TooltipSide;
use front_ui::icons::Icon;

use crate::dashboard::DashboardEditState;
use crate::dashboard::SettingsPage;
use crate::dashboard::TabSettingsFlags;

#[component]
pub fn DashboardSettingsPanel(state: DashboardEditState) -> impl IntoView {
    let page = state.settings_page();
    let is_open = Signal::derive(move || page.get().is_some());

    let entered = RwSignal::new(false);
    #[cfg(target_arch = "wasm32")]
    Effect::new(move |_| {
        entered.set(false);
        if page.get().is_some() {
            request_animation_frame(move || entered.set(true));
        }
    });

    #[cfg(target_arch = "wasm32")]
    {
        let close_state = state;
        let handle =
            leptos::leptos_dom::helpers::window_event_listener(leptos::ev::keydown, move |event| {
                if event.key() != "Escape" {
                    return;
                }
                if let Some(target) = event.target() {
                    if let Some(element) = target.dyn_ref::<web_sys::Element>() {
                        let tag = element.tag_name().to_lowercase();
                        if tag == "input" || tag == "textarea" {
                            return;
                        }
                    }
                }
                close_state.close_settings();
            });
        on_cleanup(move || handle.remove());
    }

    let shell_class = move || {
        if entered.get() {
            "dashboard-settings-shell dashboard-settings-shell--open"
        } else {
            "dashboard-settings-shell"
        }
    };
    let backdrop_class = move || {
        if entered.get() {
            "dashboard-settings-backdrop dashboard-settings-backdrop--visible"
        } else {
            "dashboard-settings-backdrop"
        }
    };

    view! {
        <Show when=move || is_open.get()>
            <div
                class=backdrop_class
                aria-hidden="true"
                on:click=move |_| state.close_settings()
            />
            <aside class=shell_class role="dialog" aria-modal="false" aria-label="Settings">
                <header class="dashboard-settings-header">
                    <h2 class="dashboard-settings-heading">{move || title_for(page.get())}</h2>
                    <button
                        type="button"
                        class="dashboard-settings-close"
                        aria-label="Close"
                        on:click=move |_| state.close_settings()
                    >
                        <Icon name="x" size=16 />
                    </button>
                </header>
                <div class="dashboard-settings-body">{move || body_for(&state, page.get())}</div>
            </aside>
        </Show>
    }
}

fn title_for(page: Option<SettingsPage>) -> &'static str {
    match page {
        Some(SettingsPage::Tab { .. }) => "Tab Settings",
        Some(SettingsPage::Widget { .. }) => "Widget Settings",
        None => "",
    }
}

fn body_for(state: &DashboardEditState, page: Option<SettingsPage>) -> AnyView {
    match page {
        Some(SettingsPage::Tab { tab_id }) => tab_settings_body(state, &tab_id),
        Some(SettingsPage::Widget { widget_id }) => widget_settings_body(state, &widget_id),
        None => view! { <span /> }.into_any(),
    }
}

fn tab_settings_body(state: &DashboardEditState, tab_id: &str) -> AnyView {
    let flags = state.tab_settings_flags(tab_id);
    let focus = state.focus_settings_title();

    let placement = match &flags {
        Some(flags) => tab_placement_group(state, tab_id, flags),
        None => view! { <span /> }.into_any(),
    };
    let manage = match &flags {
        Some(flags) => tab_manage_group(state, tab_id, flags),
        None => view! { <span /> }.into_any(),
    };

    view! {
        <SettingsTitleInput
            state=*state
            tab_id=tab_id.to_string()
            focus_signal=focus
        />
        {placement}
        {manage}
    }
    .into_any()
}

fn tab_placement_group(
    state: &DashboardEditState,
    tab_id: &str,
    flags: &TabSettingsFlags,
) -> AnyView {
    let tab_pin = tab_id.to_string();
    let tab_unpin = tab_id.to_string();
    let tab_left = tab_id.to_string();
    let tab_right = tab_id.to_string();
    let pin = *state;
    let unpin = *state;
    let left = *state;
    let right = *state;

    let mut items: Vec<AnyView> = Vec::new();
    if flags.can_set_as_pinned {
        let id = tab_pin.clone();
        items.push(settings_item(
            "pinned",
            "Pin tab",
            false,
            Callback::new(move |_: ()| pin.pin_tab(&id)),
        ));
    }
    if flags.can_unpin {
        let id = tab_unpin.clone();
        items.push(settings_item(
            "pinned-off",
            "Unpin tab",
            false,
            Callback::new(move |_: ()| unpin.unpin_tab(&id)),
        ));
    }
    if flags.can_move_left {
        let id = tab_left.clone();
        items.push(settings_item(
            "chevron-left",
            "Move left",
            false,
            Callback::new(move |_: ()| left.move_tab(&id, -1)),
        ));
    }
    if flags.can_move_right {
        let id = tab_right.clone();
        items.push(settings_item(
            "chevron-right",
            "Move right",
            false,
            Callback::new(move |_: ()| right.move_tab(&id, 1)),
        ));
    }
    settings_group("Placement", items)
}

fn tab_manage_group(state: &DashboardEditState, tab_id: &str, flags: &TabSettingsFlags) -> AnyView {
    let dup_state = *state;
    let dup_id = tab_id.to_string();
    let del_state = *state;
    let del_id = tab_id.to_string();

    let mut items: Vec<AnyView> = vec![settings_item(
        "copy",
        "Duplicate",
        false,
        Callback::new(move |_: ()| {
            dup_state.duplicate_tab(&dup_id);
        }),
    )];

    let reset_id = tab_id.to_string();
    let reset_state = *state;
    let reset_item = settings_item(
        "refresh",
        "Reset to default",
        flags.is_reset_disabled,
        Callback::new(move |_: ()| {
            reset_state.close_settings();
            reset_state.select_tab(&reset_id);
        }),
    );

    items.push(if flags.is_reset_disabled {
        view! {
            <Tooltip
                trigger=reset_item
                content="No default configuration available for this tab"
                side=TooltipSide::Bottom
            />
        }
        .into_any()
    } else {
        reset_item
    });

    if flags.can_delete {
        items.push(settings_item(
            "trash",
            "Delete",
            false,
            Callback::new(move |_: ()| {
                del_state.delete_tab(&del_id);
            }),
        ));
    }
    settings_group("Manage", items)
}

fn widget_settings_body(state: &DashboardEditState, widget_id: &str) -> AnyView {
    let widget = state.widget_by_id_in_any_tab(widget_id);
    let title = widget.as_ref().map(|w| w.title.clone()).unwrap_or_default();

    let replace_id = widget_id.to_string();
    let replace_state = *state;
    let delete_state = *state;

    let mut items: Vec<AnyView> = vec![settings_item(
        "grip-vertical",
        "Replace widget",
        false,
        Callback::new(move |_: ()| {
            replace_state.begin_replace_widget(&replace_id);
        }),
    )];

    let reset_item = settings_item(
        "refresh",
        "Reset to default",
        true,
        Callback::new(move |_: ()| {}),
    );
    items.push(
        view! {
            <Tooltip
                trigger=reset_item
                content="No default configuration available for this widget"
                side=TooltipSide::Bottom
            />
        }
        .into_any(),
    );

    items.push(settings_item(
        "trash",
        "Delete widget",
        false,
        Callback::new(move |_: ()| {
            delete_state.delete_open_widget();
        }),
    ));

    let manage = settings_group("Manage", items);
    view! {
        <WidgetTitle title=title />
        {manage}
    }
    .into_any()
}

fn settings_item(
    icon: &'static str,
    label: &'static str,
    disabled: bool,
    on_click: Callback<()>,
) -> AnyView {
    let cls = if disabled {
        "dashboard-settings-item dashboard-settings-item--disabled"
    } else {
        "dashboard-settings-item"
    };
    let aria = if disabled { "true" } else { "false" };
    let data = if disabled { Some("true") } else { None };
    view! {
        <button
            type="button"
            class=cls
            aria-disabled=aria
            data-disabled=data
            on:click=move |_| on_click.run(())
        >
            <span class="dashboard-settings-item-icon"><Icon name=icon size=16 /></span>
            <span class="dashboard-settings-item-label">{label}</span>
        </button>
    }
    .into_any()
}

fn settings_group(title: &'static str, items: Vec<AnyView>) -> AnyView {
    view! {
        <div class="dashboard-settings-group">
            <p class="dashboard-settings-group-title">{title}</p>
            <div class="dashboard-settings-group-items">
                {items}
            </div>
        </div>
    }
    .into_any()
}

#[component]
fn SettingsTitleInput(
    state: DashboardEditState,
    tab_id: String,
    focus_signal: Signal<bool>,
) -> impl IntoView {
    let input_ref = NodeRef::<leptos::html::Input>::new();
    let value_signal = Signal::derive({
        let id = tab_id.clone();
        move || state.tab_title(&id).unwrap_or_default()
    });
    let id_for_change = tab_id.clone();

    Effect::new(move |_| {
        if focus_signal.get() {
            if let Some(input) = input_ref.get() {
                let _ = input.focus();
                select_input(&input);
            }
            state.clear_settings_focus();
        }
    });

    view! {
        <input
            node_ref=input_ref
            class="dashboard-settings-title-input"
            value=value_signal
            aria-label="Tab title"
            on:input=move |ev| {
                if let Some(value) = input_value(&ev) {
                    state.rename_tab(&id_for_change, &value);
                }
            }
            on:keydown=move |ev: web_sys::KeyboardEvent| {
                if ev.key() == "Enter" {
                    ev.prevent_default();
                }
            }
        />
    }
}

#[cfg(target_arch = "wasm32")]
fn select_input(input: &web_sys::HtmlInputElement) {
    input.select();
}

#[cfg(not(target_arch = "wasm32"))]
fn select_input(_input: &web_sys::HtmlInputElement) {}

#[cfg(target_arch = "wasm32")]
fn input_value(event: &web_sys::Event) -> Option<String> {
    use wasm_bindgen::JsCast;
    event.target().and_then(|target| {
        target
            .dyn_ref::<web_sys::HtmlInputElement>()
            .map(|input| input.value())
    })
}

#[cfg(not(target_arch = "wasm32"))]
fn input_value(_event: &web_sys::Event) -> Option<String> {
    None
}

#[component]
fn WidgetTitle(title: String) -> impl IntoView {
    view! { <p class="dashboard-settings-widget-title">{title}</p> }
}

#[cfg(test)]
mod tests {
    use crate::dashboard::copy_suffix;
    use crate::dashboard::tab_settings_flags;
    use crate::dashboard::DashboardTab;

    fn tab(id: &str) -> DashboardTab {
        DashboardTab {
            id: id.to_string(),
            title: id.to_string(),
            layout_mode: "GRID".to_string(),
            widgets: Vec::new(),
        }
    }

    #[test]
    fn copy_suffix_matches_reference_append_rule() {
        assert_eq!(copy_suffix("Revenue"), "Revenue (Copy)");
        assert_eq!(copy_suffix("Revenue (Copy)"), "Revenue (Copy)");
        assert_eq!(copy_suffix("revenue (copy)"), "revenue (copy)");
        assert_eq!(copy_suffix(""), "");
    }

    #[test]
    fn middle_tab_can_move_both_ways_and_delete() {
        let tabs = vec![tab("a"), tab("b"), tab("c")];
        let flags = tab_settings_flags(&tabs, "b").unwrap();
        assert!(flags.can_move_left && flags.can_move_right && flags.can_delete);
        assert!(flags.is_reset_disabled);
        assert!(!flags.can_set_as_pinned && !flags.can_unpin);
    }

    #[test]
    fn first_and_last_tabs_only_move_one_direction() {
        let tabs = vec![tab("a"), tab("b")];
        let first = tab_settings_flags(&tabs, "a").unwrap();
        assert!(!first.can_move_left && first.can_move_right);
        let last = tab_settings_flags(&tabs, "b").unwrap();
        assert!(last.can_move_left && !last.can_move_right);
    }

    #[test]
    fn single_tab_cannot_be_deleted() {
        let tabs = vec![tab("only")];
        let flags = tab_settings_flags(&tabs, "only").unwrap();
        assert!(!flags.can_delete);
        assert!(!flags.can_move_left && !flags.can_move_right);
    }
}
