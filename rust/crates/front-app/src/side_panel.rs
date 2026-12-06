#[cfg(target_arch = "wasm32")]
use std::cell::RefCell;
use std::cmp::Ordering;

use front_core::client::BrowserGraphQLClient;
use front_core::client::Endpoint;
use front_core::client::GraphQLClient;
use front_core::client::RequestOptions;
use front_core::metadata_store::RecordViewMetadata;
use front_core::projection::FieldMetadata;
use front_core::projection::ObjectMetadata;
use front_core::query_builder::find_many_query;
use front_core::query_builder::FindManyArgs;
use front_core::record_fields::field_label;
use front_ui::components::avatar::{Avatar, AvatarShape, AvatarSize};
use front_ui::components::side_panel::SIDE_PANEL_DEFAULT_WIDTH;
use front_ui::components::side_panel::SIDE_PANEL_MAX_WIDTH;
use front_ui::components::side_panel::SIDE_PANEL_MIN_WIDTH;
use front_ui::icons::icon_def;
use front_ui::icons::render_icon;
use front_ui::icons::IconStroke;
use leptos::prelude::*;
use leptos_router::hooks::use_location;
use leptos_router::hooks::use_navigate;
use leptos_router::hooks::use_params_map;
use serde_json::Value;
use wasm_bindgen::JsCast;
use wasm_bindgen::JsValue;
use web_sys::HtmlElement;

use crate::app::AuthState;
use crate::head::PageTitle;
#[cfg(any(target_arch = "wasm32", test))]
use crate::hotkeys::HotkeySpec;
use crate::hotkeys::Modifiers;
use crate::record_views::display_record_field;
use crate::records::records_from_response;
use crate::records::WorkspaceMetadata;

const DEFAULT_PANEL_WIDTH: f64 = SIDE_PANEL_DEFAULT_WIDTH as f64;
const MIN_PANEL_WIDTH: f64 = SIDE_PANEL_MIN_WIDTH as f64;
const MAX_PANEL_WIDTH: f64 = SIDE_PANEL_MAX_WIDTH as f64;

#[cfg(target_arch = "wasm32")]
thread_local! {
    static PANEL_BACKGROUND: RefCell<Option<PanelBackground>> = const { RefCell::new(None) };
}

#[cfg(target_arch = "wasm32")]
struct PanelBackground {
    overflow: Option<String>,
    elements: Vec<(web_sys::Element, Option<String>, bool)>,
}

#[cfg(target_arch = "wasm32")]
fn acquire_panel_background() {
    if PANEL_BACKGROUND.with(|background| background.borrow().is_some()) {
        return;
    }
    let Some(document) = web_sys::window().and_then(|window| window.document()) else {
        return;
    };
    let overflow = document
        .body()
        .and_then(|body| body.style().get_property_value("overflow").ok());
    if let Some(body) = document.body() {
        let _ = body.style().set_property("overflow", "hidden");
    }
    let mut elements = Vec::new();
    for selector in [".app-header", ".navigation-drawer", ".workspace-main"] {
        let Ok(nodes) = document.query_selector_all(selector) else {
            continue;
        };
        for index in 0..nodes.length() {
            let Some(node) = nodes.item(index) else {
                continue;
            };
            let Ok(element) = node.dyn_into::<web_sys::Element>() else {
                continue;
            };
            let aria_hidden = element.get_attribute("aria-hidden");
            let inert = element.has_attribute("inert");
            elements.push((element, aria_hidden, inert));
        }
    }
    for (element, _, _) in &elements {
        let _ = element.set_attribute("aria-hidden", "true");
        let _ = element.set_attribute("inert", "");
    }
    PANEL_BACKGROUND
        .with(|background| *background.borrow_mut() = Some(PanelBackground { overflow, elements }));
}

#[cfg(target_arch = "wasm32")]
fn release_panel_background() {
    let Some(background) = PANEL_BACKGROUND.with(|background| background.borrow_mut().take())
    else {
        return;
    };
    for (element, aria_hidden, inert) in background.elements {
        if let Some(value) = aria_hidden {
            let _ = element.set_attribute("aria-hidden", &value);
        } else {
            let _ = element.remove_attribute("aria-hidden");
        }
        if inert {
            let _ = element.set_attribute("inert", "");
        } else {
            let _ = element.remove_attribute("inert");
        }
    }
    if let Some(document) = web_sys::window().and_then(|window| window.document()) {
        if let Some(body) = document.body() {
            if let Some(overflow) = background.overflow {
                let _ = body.style().set_property("overflow", &overflow);
            } else {
                let _ = body.style().remove_property("overflow");
            }
        }
    }
}

fn keyboard_key(event: &web_sys::KeyboardEvent) -> Option<String> {
    js_sys::Reflect::get(event.as_ref(), &JsValue::from_str("key"))
        .ok()
        .and_then(|value| value.as_string())
}

fn trap_panel_tab(event: &web_sys::KeyboardEvent, panel: &web_sys::Element) {
    let key = keyboard_key(event).unwrap_or_default();
    if !crate::hotkeys::tab_trap_chord().matches(&key, Modifiers::from_event(event)) {
        return;
    }
    let Ok(nodes) = panel.query_selector_all(
        "a[href], button:not([disabled]), input:not([disabled]), select:not([disabled]), textarea:not([disabled]), [tabindex]:not([tabindex=\"-1\"])",
    ) else {
        return;
    };
    let mut focusable = Vec::new();
    for index in 0..nodes.length() {
        let Some(node) = nodes.item(index) else {
            continue;
        };
        let Ok(element) = node.dyn_into::<HtmlElement>() else {
            continue;
        };
        let rect = element.get_bounding_client_rect();
        if element.is_connected()
            && (rect.width() != 0.0 || rect.height() != 0.0)
            && element.closest("[inert]").ok().flatten().is_none()
        {
            focusable.push(element);
        }
    }
    let Some(first) = focusable.first() else {
        return;
    };
    let Some(last) = focusable.last() else {
        return;
    };
    let active = web_sys::window()
        .and_then(|window| window.document())
        .and_then(|document| document.active_element());
    let outside = active
        .as_ref()
        .is_none_or(|active| !panel.contains(Some(active.unchecked_ref())));
    if event.shift_key() && (outside || active.as_ref() == Some(first.as_ref())) {
        event.prevent_default();
        let _ = last.focus();
    } else if !event.shift_key() && (outside || active.as_ref() == Some(last.as_ref())) {
        event.prevent_default();
        let _ = first.focus();
    }
}

fn clamp_panel_width(width: f64, viewport_width: f64) -> f64 {
    let maximum = (viewport_width - 160.0).clamp(MIN_PANEL_WIDTH, MAX_PANEL_WIDTH);
    width.clamp(MIN_PANEL_WIDTH, maximum)
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct PanelEntry {
    path: String,
}

impl PanelEntry {
    fn route(&self) -> String {
        self.path.clone()
    }
}

pub fn encode_panel_path(path: &str) -> String {
    path.replace('/', "%2F")
}

pub fn decode_panel_path(value: &str) -> String {
    value.replace("%2F", "/")
}

pub fn panel_overlay_route(list_route: &str, record_route: &str) -> String {
    format!("{list_route}?panel={}", encode_panel_path(record_route))
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PanelTarget {
    pub path: String,
    pub object_name: String,
    pub id: String,
}

pub fn parse_panel_overlay(search: &str) -> Option<PanelTarget> {
    let value = search
        .split('&')
        .map(|part| part.trim_start_matches('?'))
        .find_map(|part| part.strip_prefix("panel="))?;
    let decoded = decode_panel_path(value);
    let mut parts = decoded.split('/').filter(|part| !part.is_empty());
    let route_kind = match parts.next() {
        Some("objects") => "objects",
        Some("object") => "object",
        _ => return None,
    };
    let (Some(object_name), Some(id), None) = (parts.next(), parts.next(), parts.next()) else {
        return None;
    };
    Some(PanelTarget {
        path: format!("/{route_kind}/{object_name}/{id}"),
        object_name: object_name.to_string(),
        id: id.to_string(),
    })
}

/// The panel value can spell the object with either name: the reference encodes the record route
/// (`/object/person/<id>`) while the list route only knows the plural, so both spellings resolve.
fn object_by_panel_name<'a>(
    objects: &'a [ObjectMetadata],
    name: &str,
) -> Option<&'a ObjectMetadata> {
    objects
        .iter()
        .find(|object| object.name_plural == name || object.name_singular == name)
}

pub fn list_search_without_panel(search: &str) -> String {
    let kept: Vec<String> = search
        .split('&')
        .map(|part| part.trim_start_matches('?'))
        .filter(|part| !part.starts_with("panel="))
        .map(str::to_string)
        .collect();
    if kept.is_empty() {
        String::new()
    } else {
        format!("?{}", kept.join("&"))
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct PanelHistory {
    entries: Vec<PanelEntry>,
    index: usize,
}

impl PanelHistory {
    fn current(&self) -> Option<&PanelEntry> {
        self.entries.get(self.index)
    }

    fn push(&mut self, entry: PanelEntry) {
        if self.current() == Some(&entry) {
            return;
        }
        self.entries.truncate(self.index + 1);
        self.entries.push(entry);
        self.index = self.entries.len() - 1;
    }

    fn restore(&mut self, entry: PanelEntry) {
        if let Some(index) = self
            .entries
            .iter()
            .position(|candidate| *candidate == entry)
        {
            self.index = index;
        } else {
            self.push(entry);
        }
    }

    fn back(&mut self) -> Option<PanelEntry> {
        if self.index == 0 {
            return None;
        }
        self.index -= 1;
        self.current().cloned()
    }

    fn forward(&mut self) -> Option<PanelEntry> {
        let next = self.index + 1;
        if next >= self.entries.len() {
            return None;
        }
        self.index = next;
        self.current().cloned()
    }

    fn can_go_back(&self) -> bool {
        self.index > 0
    }

    fn can_go_forward(&self) -> bool {
        self.index + 1 < self.entries.len()
    }
}

fn record_title(record: &Value, object: &ObjectMetadata) -> String {
    let field = object
        .label_identifier_field()
        .cloned()
        .unwrap_or_else(|| FieldMetadata {
            name: String::from("id"),
            field_type: String::from("UUID"),
            ..Default::default()
        });
    let title = display_record_field(record, &field);
    if title.is_empty() {
        record["id"].as_str().unwrap_or_default().to_string()
    } else {
        title
    }
}

fn panel_icon(name: &str, size: u16) -> String {
    icon_def(name)
        .map(|definition| render_icon(definition, size, IconStroke::Sm, "currentColor"))
        .unwrap_or_default()
}

fn field_icon(field: &FieldMetadata) -> Option<String> {
    let definition = icon_def(field.icon.as_deref()?)?;
    Some(render_icon(definition, 16, IconStroke::Sm, "currentColor"))
}

fn is_widget_field(object: &ObjectMetadata, field: &FieldMetadata) -> bool {
    if !field.is_active
        || matches!(
            field.field_type.as_str(),
            "AVATAR" | "TS_VECTOR" | "POSITION"
        )
    {
        return false;
    }
    if matches!(
        field.name.as_str(),
        "id" | "deletedAt" | "avatar" | "avatarFile" | "avatarUrl"
    ) {
        return false;
    }
    !object.label_identifier_field().is_some_and(|label| {
        (!label.id.is_empty() && label.id == field.id) || label.name == field.name
    })
}

fn widget_fields(object: &ObjectMetadata, metadata: &RecordViewMetadata) -> Vec<FieldMetadata> {
    let mut fields: Vec<FieldMetadata> = Vec::new();
    let view = metadata
        .views
        .iter()
        .find(|view| view.object_metadata_id == object.id && view.view_type == "FIELDS_WIDGET");
    if let Some(view) = view {
        let mut ranked = metadata
            .view_fields
            .iter()
            .filter(|view_field| {
                view_field.view_id == view.id && view_field.is_visible && view_field.is_active
            })
            .map(|view_field| (view_field.position, view_field.field_metadata_id.as_str()))
            .collect::<Vec<(f64, &str)>>();
        ranked.sort_by(|left, right| left.0.partial_cmp(&right.0).unwrap_or(Ordering::Equal));
        for (_, field_id) in ranked {
            let candidate = object
                .fields_list
                .iter()
                .find(|field| field.id == field_id)
                .filter(|field| is_widget_field(object, field));
            if let Some(field) = candidate {
                if !fields.iter().any(|existing| existing.id == field.id) {
                    fields.push(field.clone());
                }
            }
        }
    }
    if fields.is_empty() {
        fields.extend(
            object
                .fields_list
                .iter()
                .filter(|field| is_widget_field(object, field))
                .cloned(),
        );
    }
    fields
}

#[component]
fn RecordDetails(
    record: RwSignal<Option<Value>>,
    object: RwSignal<Option<ObjectMetadata>>,
    view_metadata: RwSignal<Option<RecordViewMetadata>>,
) -> impl IntoView {
    view! {
        {move || {
            let (Some(record_value), Some(object_value), Some(view_metadata_value)) = (
                record.get(),
                object.get(),
                view_metadata.get(),
            ) else {
                return view! { <span /> }.into_any();
            };
            let fields = widget_fields(&object_value, &view_metadata_value);
            let record_value = StoredValue::new(record_value);
            view! {
                <div class="side-panel-field-list" data-record-show-field-list="">
                    <For each=move || fields.clone() key=|field| field.name.clone() let(field)>
                        <div class="side-panel-field-row">
                            <div class="side-panel-field-heading">
                                {field_icon(&field).map(|icon| view! {
                                    <span class="side-panel-field-icon" inner_html=icon></span>
                                })}
                                <span class="side-panel-field-label">{field_label(&field).to_string()}</span>
                            </div>
                            <div class="side-panel-field-value">
                                {
                                    let label = field_label(&field).to_string();
                                    let value_field = field.clone();
                                    move || {
                                        let text = record_value
                                            .with_value(|record| display_record_field(record, &value_field));
                                        if text.is_empty() {
                                            view! { <div class="side-panel-field-empty">{label.clone()}</div> }.into_any()
                                        } else {
                                            view! { <span class="side-panel-field-value-text">{text}</span> }.into_any()
                                        }
                                    }
                                }
                            </div>
                        </div>
                    </For>
                </div>
            }.into_any()
        }}
    }
}

#[derive(Clone, Copy)]
struct PanelNav {
    can_back: Signal<bool>,
    can_forward: Signal<bool>,
    on_back: Callback<()>,
    on_next: Callback<()>,
}

fn panel_expand_href(
    record: &RwSignal<Option<Value>>,
    object: &RwSignal<Option<ObjectMetadata>>,
) -> String {
    let singular = object
        .get()
        .map(|object| object.name_singular)
        .unwrap_or_default();
    let id = record
        .get()
        .and_then(|record| record["id"].as_str().map(str::to_string))
        .unwrap_or_default();
    if singular.is_empty() || id.is_empty() {
        return String::new();
    }
    format!("/object/{singular}/{id}")
}

#[component]
fn PanelHeader(
    record: RwSignal<Option<Value>>,
    object: RwSignal<Option<ObjectMetadata>>,
    close_ref: NodeRef<leptos::html::Button>,
    on_close: Callback<()>,
) -> impl IntoView {
    let title = move || {
        record
            .get()
            .and_then(|record| object.get().map(|object| record_title(&record, &object)))
            .unwrap_or_default()
    };
    let expand_href = move || panel_expand_href(&record, &object);
    let avatar_url = move || {
        record
            .get()
            .and_then(|record| record["avatarUrl"].as_str().map(str::to_string))
            .unwrap_or_default()
    };
    let avatar_seed = move || {
        record
            .get()
            .and_then(|record| record["id"].as_str().map(str::to_string))
            .unwrap_or_default()
    };
    view! {
        <div class="side-panel-header-shell">
            <header class="record-side-panel-header">
                <div class="side-panel-title">
                    <div class="side-panel-title-container">
                        <div class="side-panel-title-portal">
                            <div class="side-panel-identifier">
                                {move || {
                                    let name = title();
                                    view! {
                                        <div class="side-panel-identity-group">
                                            <div class="side-panel-avatar-slot">
                                                <Avatar
                                                    name=name.clone()
                                                    color_seed=avatar_seed()
                                                    size=AvatarSize::Md
                                                    shape=AvatarShape::Circle
                                                    image_url=avatar_url()
                                                />
                                            </div>
                                            <div class="side-panel-title-text-container">
                                                <h3 class="side-panel-title-text">
                                                    <div class="side-panel-title-label">
                                                        <span class="side-panel-title-value">{name}</span>
                                                    </div>
                                                </h3>
                                            </div>
                                        </div>
                                    }
                                }}
                            </div>
                        </div>
                    </div>
                </div>
                <div class="side-panel-actions">
                    <span class="side-panel-page-info" data-side-panel-page-info=""></span>
                    <Show when=move || !expand_href().is_empty() fallback=|| view! { <span /> }>
                        <a class="side-panel-icon-button" aria-label="Expand record" href=expand_href>
                            <span class="side-panel-icon-slot" inner_html=panel_icon("maximize", 16)></span>
                        </a>
                    </Show>
                    <button
                        node_ref=close_ref
                        class="side-panel-icon-button side-panel-icon-button-outline"
                        aria-label="Close side panel"
                        on:click=move |_| on_close.run(())
                    >
                        <span class="side-panel-icon-slot" inner_html=panel_icon("x", 16)></span>
                    </button>
                </div>
            </header>
        </div>
    }
}

/// The chord the reference's side-panel options dropdown registers on both families
/// (`SidePanelOptionsDropdown` chunk: `keys:["ctrl+o","meta+o"]` -> toggleDropdown). Declared in
/// one place so the live listener and the pin read the same registration.
#[cfg(any(target_arch = "wasm32", test))]
fn panel_options_chord() -> HotkeySpec {
    HotkeySpec::parse("ctrl+o, meta+o")
}

#[component]
fn PanelFooter(nav: PanelNav, menu_open: RwSignal<bool>) -> impl IntoView {
    #[cfg(target_arch = "wasm32")]
    {
        // The reference toggles the dropdown with the chord, it does not only open it.
        let options_spec = StoredValue::new_local(panel_options_chord());
        let handle =
            leptos::leptos_dom::helpers::window_event_listener(leptos::ev::keydown, move |event| {
                if options_spec.with_value(|spec| spec.matches_event(&event)) {
                    event.prevent_default();
                    menu_open.update(|open| *open = !*open);
                    return;
                }
                if keyboard_key(&event).as_deref() == Some("Escape") && menu_open.get_untracked() {
                    menu_open.set(false);
                }
            });
        on_cleanup(move || handle.remove());
    }
    view! {
        <footer class="side-panel-footer">
            <div class="side-panel-footer-actions">
                <Show when=move || menu_open.get() fallback=|| view! { <span /> }>
                    <div
                        class="side-panel-options-menu"
                        role="menu"
                        tabindex="-1"
                        data-side="top"
                        data-align="end"
                        data-click-outside-id="side-panel"
                        data-dropdown-content=""
                    >
                        <div class="side-panel-options-group" role="group">
                        <button
                            role="menuitem"
                            disabled=move || !nav.can_back.get()
                            on:click=move |_| {
                                nav.on_back.run(());
                                menu_open.set(false);
                            }
                        >
                            <span class="side-panel-icon-slot" inner_html=panel_icon("chevron-left", 16)></span>
                            "Previous record"
                        </button>
                        <button
                            role="menuitem"
                            disabled=move || !nav.can_forward.get()
                            on:click=move |_| {
                                nav.on_next.run(());
                                menu_open.set(false);
                            }
                        >
                            <span class="side-panel-icon-slot" inner_html=panel_icon("arrow-right", 16)></span>
                            "Next record"
                        </button>
                        </div>
                    </div>
                </Show>
                <button
                    class="side-panel-icon-button side-panel-icon-button-outline"
                    aria-label="Options"
                    aria-haspopup="menu"
                    aria-expanded=move || menu_open.get().then_some("true")
                    on:click=move |_| menu_open.update(|open| *open = !*open)
                >
                    <span class="side-panel-icon-slot" inner_html=panel_icon("dots-vertical", 16)></span>
                </button>
            </div>
        </footer>
    }
}

#[component]
pub fn RecordSidePanel(
    record: Value,
    object: ObjectMetadata,
    view_metadata: RecordViewMetadata,
    open: RwSignal<bool>,
) -> impl IntoView {
    let close_ref = NodeRef::<leptos::html::Button>::new();
    let mounted = RwSignal::new(open.get_untracked());
    let entered = RwSignal::new(if cfg!(target_arch = "wasm32") {
        false
    } else {
        open.get_untracked()
    });
    #[cfg(target_arch = "wasm32")]
    let was_motion_open = RwSignal::new(false);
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
        } else if was_motion_open.get_untracked() {
            entered.set(false);
            crate::app::spawn_scoped(async move {
                gloo_timers::future::TimeoutFuture::new(300).await;
                if !open.get_untracked() {
                    mounted.set(false);
                }
            });
        }
        was_motion_open.set(is_open);
    });
    let options_menu_open = RwSignal::new(false);
    #[cfg(target_arch = "wasm32")]
    let command_menu_open = expect_context::<RwSignal<bool>>();
    #[cfg(target_arch = "wasm32")]
    {
        let options_open_for_key = options_menu_open;
        let key_handle =
            leptos::leptos_dom::helpers::window_event_listener(leptos::ev::keydown, move |event| {
                if keyboard_key(&event).as_deref() == Some("Escape")
                    && open.get_untracked()
                    && !command_menu_open.get_untracked()
                    && !options_open_for_key.get_untracked()
                {
                    event.prevent_default();
                    open.set(false);
                }
            });
        on_cleanup(move || key_handle.remove());
    }
    Effect::new(move |_| {
        if open.get() {
            if let Some(button) = close_ref.get() {
                let _ = button.focus();
            }
        }
    });
    let record = RwSignal::new(Some(record));
    let object = RwSignal::new(Some(object));
    let view_metadata = RwSignal::new(Some(view_metadata));

    view! {
        <Show when=move || mounted.get() fallback=|| view! { <span /> }>
            <div class="side-panel-backdrop" data-state=move || if open.get() { "open" } else { "closed" } on:click=move |_| open.set(false)>
                <div
                    class="record-side-panel-shell"
                    style=move || format!("width: {}px;", if open.get() && entered.get() { DEFAULT_PANEL_WIDTH } else { 0.0 })
                    data-state=move || if open.get() { "open" } else { "closed" }
                    data-side-panel=""
                    data-click-outside-id="side-panel"
                    data-shrink-from-full-width="false"
                >
                <aside class="record-side-panel" data-state=move || if open.get() { "open" } else { "closed" } inert=move || (!open.get()).then_some("") role="dialog" aria-modal="true" on:click=|event| event.stop_propagation()>
                    <div class="side-panel-modal-container"></div>
                    <div class="side-panel-column">
                        <PanelHeader
                            record=record
                            object=object
                            close_ref=close_ref
                            on_close=Callback::new(move |_| open.set(false))
                        />
                        <div class="record-side-panel-content">
                            <div class="side-panel-page-surface" data-page-surface="side-panel">
                                <div class="side-panel-show-body" data-record-show-page-body="">
                                    <div class="side-panel-scroll">
                                        <RecordDetails record=record object=object view_metadata=view_metadata />
                                    </div>
                                    <PanelFooter menu_open=options_menu_open nav=PanelNav {
                                        can_back: Signal::derive(move || false),
                                        can_forward: Signal::derive(move || false),
                                        on_back: Callback::new(|_| {}),
                                        on_next: Callback::new(|_| {}),
                                    } />
                                </div>
                            </div>
                        </div>
                    </div>
                </aside>
                </div>
            </div>
        </Show>
    }
}

#[component]
pub fn RoutedRecordSidePanel() -> impl IntoView {
    let params = use_params_map();
    let location = use_location();
    let auth = expect_context::<AuthState>();
    let metadata_cache = expect_context::<WorkspaceMetadata>();
    #[cfg(target_arch = "wasm32")]
    let command_menu_open = expect_context::<RwSignal<bool>>();
    let navigate = StoredValue::new_local(use_navigate());
    let panel_ref = NodeRef::<leptos::html::Aside>::new();
    let close_ref = NodeRef::<leptos::html::Button>::new();
    let width = RwSignal::new(DEFAULT_PANEL_WIDTH);
    let resize_start = RwSignal::new(None::<(f64, f64)>);
    let record = RwSignal::new(None::<Value>);
    let object = RwSignal::new(None::<ObjectMetadata>);
    let view_metadata = RwSignal::new(None::<RecordViewMetadata>);
    let loading = RwSignal::new(false);
    let error = RwSignal::new(None::<String>);
    let generation = RwSignal::new(0_usize);
    let history = RwSignal::new(PanelHistory::default());
    let local_target = RwSignal::new(None::<PanelEntry>);
    let browser_navigation = RwSignal::new(false);
    let panel_overlay = Memo::new(move |_| {
        let search = location.search.get();
        parse_panel_overlay(&search)
    });
    let open = Memo::new(move |_| {
        if panel_overlay.get().is_some() {
            return true;
        }
        params.get().get("id").is_some_and(|id| {
            !id.is_empty()
                && params
                    .get()
                    .get("plural")
                    .is_some_and(|plural| !plural.is_empty())
        })
    });
    let mounted = RwSignal::new(open.get_untracked());
    let entered = RwSignal::new(if cfg!(target_arch = "wasm32") {
        false
    } else {
        open.get_untracked()
    });
    #[cfg(target_arch = "wasm32")]
    let was_motion_open = RwSignal::new(false);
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
        } else if was_motion_open.get_untracked() {
            entered.set(false);
            crate::app::spawn_scoped(async move {
                gloo_timers::future::TimeoutFuture::new(300).await;
                if !open.get_untracked() {
                    mounted.set(false);
                }
            });
        }
        was_motion_open.set(is_open);
    });
    #[cfg(target_arch = "wasm32")]
    let was_open = RwSignal::new(false);

    let options_menu_open = RwSignal::new(false);

    let close_panel = Callback::new(move |_| {
        options_menu_open.set(false);
        let plural = params.get().get("plural").unwrap_or_default();
        if plural.is_empty() {
            return;
        }
        let search = list_search_without_panel(&location.search.get_untracked());
        let hash = location.hash.get_untracked();
        navigate.with_value(|navigate| {
            navigate(
                &format!("/objects/{plural}{search}{hash}"),
                Default::default(),
            )
        });
    });

    #[cfg(target_arch = "wasm32")]
    {
        let close_for_key = close_panel;
        let open_for_key = open;
        let options_open_for_key = options_menu_open;
        let key_handle =
            leptos::leptos_dom::helpers::window_event_listener(leptos::ev::keydown, move |event| {
                if keyboard_key(&event).as_deref() == Some("Escape")
                    && open_for_key.get_untracked()
                    && !command_menu_open.get_untracked()
                    && !options_open_for_key.get_untracked()
                {
                    event.prevent_default();
                    close_for_key.run(());
                }
            });
        let browser_navigation_for_popstate = browser_navigation;
        let popstate_handle =
            leptos::leptos_dom::helpers::window_event_listener_untyped("popstate", move |_| {
                browser_navigation_for_popstate.set(true)
            });
        on_cleanup(move || {
            key_handle.remove();
            popstate_handle.remove();
            release_panel_background();
        });
    }

    Effect::new(move |_| {
        #[cfg(target_arch = "wasm32")]
        {
            let is_open = open.get();
            if is_open && !was_open.get_untracked() {
                acquire_panel_background();
            }
            if !is_open && was_open.get_untracked() {
                release_panel_background();
            }
            was_open.set(is_open);
        }
    });

    Effect::new(move |_| {
        let _ = metadata_cache.revision.get();
        let params = params.get();
        let (path, object_name, id) = match panel_overlay.get() {
            Some(target) => (target.path, target.object_name, target.id),
            None => {
                let plural = params.get("plural").unwrap_or_default();
                let Some(id) = params.get("id").filter(|id| !id.is_empty()) else {
                    generation.set(generation.get_untracked() + 1);
                    history.set(PanelHistory::default());
                    record.set(None);
                    object.set(None);
                    view_metadata.set(None);
                    loading.set(false);
                    error.set(None);
                    return;
                };
                if plural.is_empty() {
                    return;
                }
                (format!("/objects/{plural}/{id}"), plural.to_string(), id)
            }
        };
        let entry = PanelEntry { path };
        let local = local_target.get_untracked();
        let from_browser = browser_navigation.get_untracked();
        history.update(|history| {
            if local.as_ref() == Some(&entry) || from_browser {
                history.restore(entry);
            } else {
                history.push(entry);
            }
        });
        local_target.set(None);
        browser_navigation.set(false);
        generation.set(generation.get_untracked() + 1);
        let current_generation = generation.get_untracked();
        record.set(None);
        object.set(None);
        view_metadata.set(None);
        error.set(None);
        let Some(token) = auth.token.get() else {
            loading.set(false);
            return;
        };
        loading.set(true);
        let metadata_cache = metadata_cache.clone();
        crate::app::spawn_scoped(async move {
            let result = async {
                let metadata = metadata_cache.load(&token).await?;
                let object = object_by_panel_name(&metadata.objects, &object_name)
                    .cloned()
                    .ok_or_else(|| format!("Object '{object_name}' was not found"))?;
                let document = find_many_query(
                    &object,
                    FindManyArgs {
                        limit: Some(1),
                        filter: Some(serde_json::json!({"id": {"eq": id}})),
                        depth: 1,
                        ..Default::default()
                    },
                )
                .map_err(|error| error.to_string())?;
                let response = BrowserGraphQLClient::new()
                    .execute_data(
                        &crate::app::server_url(),
                        &document.query,
                        RequestOptions::new(Endpoint::Core)
                            .variables(Value::Object(document.variables))
                            .bearer_token(token),
                    )
                    .await
                    .map_err(|error| error.to_string())?;
                let record = records_from_response(&response, &object.name_plural)
                    .into_iter()
                    .next()
                    .ok_or_else(|| "Record not found".to_string())?;
                Ok::<_, String>((record, object, metadata.view_metadata))
            }
            .await;
            if generation.get_untracked() != current_generation {
                return;
            }
            match result {
                Ok((found_record, found_object, found_view_metadata)) => {
                    record.set(Some(found_record));
                    object.set(Some(found_object));
                    view_metadata.set(Some(found_view_metadata));
                    loading.set(false);
                }
                Err(message) => {
                    error.set(Some(message));
                    loading.set(false);
                }
            }
        });
    });

    let go_back = move |_| {
        let mut current = history.get_untracked();
        let Some(entry) = current.back() else {
            return;
        };
        history.set(current);
        local_target.set(Some(entry.clone()));
        navigate.with_value(|navigate| navigate(&entry.route(), Default::default()));
    };
    let go_forward = move |_| {
        let mut current = history.get_untracked();
        let Some(entry) = current.forward() else {
            return;
        };
        history.set(current);
        local_target.set(Some(entry.clone()));
        navigate.with_value(|navigate| navigate(&entry.route(), Default::default()));
    };
    let start_resize = move |event: web_sys::PointerEvent| {
        event.prevent_default();
        resize_start.set(Some((event.client_x() as f64, width.get_untracked())));
        if let Some(target) = event
            .target()
            .and_then(|target| target.dyn_into::<HtmlElement>().ok())
        {
            let _ = target.set_pointer_capture(event.pointer_id());
        }
    };
    let resize = move |event: web_sys::PointerEvent| {
        let Some((start_x, start_width)) = resize_start.get_untracked() else {
            return;
        };
        let viewport = web_sys::window()
            .map(|window| {
                window
                    .inner_width()
                    .ok()
                    .and_then(|value| value.as_f64())
                    .unwrap_or(1024.0)
            })
            .unwrap_or(1024.0);
        width.set(clamp_panel_width(
            start_width + start_x - event.client_x() as f64,
            viewport,
        ));
    };
    let stop_resize = move |event: web_sys::PointerEvent| {
        resize_start.set(None);
        if let Some(target) = event
            .target()
            .and_then(|target| target.dyn_into::<HtmlElement>().ok())
        {
            let _ = target.release_pointer_capture(event.pointer_id());
        }
    };
    let panel_title = move || {
        record
            .get()
            .and_then(|record| object.get().map(|object| record_title(&record, &object)))
            .unwrap_or_default()
    };
    view! {
        <Show when=move || mounted.get() fallback=|| view! { <span /> }>
            <div class="side-panel-backdrop" data-state=move || if open.get() { "open" } else { "closed" } on:click=move |_| close_panel.run(())>
                <div
                    class=move || {
                        if panel_overlay.get().is_some() {
                            "record-side-panel-shell"
                        } else {
                            "record-side-panel-shell routed-record-side-panel-shell"
                        }
                    }
                    style=move || format!("width: {}px;", if open.get() && entered.get() { width.get() } else { 0.0 })
                    data-state=move || if open.get() { "open" } else { "closed" }
                    data-resizing=move || resize_start.get().is_some().then_some("")
                    data-side-panel=""
                    data-click-outside-id="side-panel"
                    data-shrink-from-full-width="false"
                >
                <aside
                    node_ref=panel_ref
                    class=move || {
                        if panel_overlay.get().is_some() {
                            "record-side-panel"
                        } else {
                            "record-side-panel routed-record-side-panel"
                        }
                    }
                    style=move || format!("width: {}px;", width.get())
                    data-state=move || if open.get() { "open" } else { "closed" }
                    inert=move || (!open.get()).then_some("")
                    role="dialog"
                    aria-modal="true"
                    aria-label="Record details"
                    on:click=|event| event.stop_propagation()
                    on:keydown=move |event| {
                        if let Some(panel) = panel_ref.get() {
                            trap_panel_tab(&event, panel.as_ref());
                        }
                    }
                >
                    <div class="side-panel-modal-container"></div>
                    <div class="side-panel-column">
                        <PageTitle title=move || panel_title() />
                        <PanelHeader
                            record=record
                            object=object
                            close_ref=close_ref
                            on_close=Callback::new(move |_| close_panel.run(()))
                        />
                        <div class="record-side-panel-content">
                            <div class="side-panel-page-surface" data-page-surface="side-panel">
                                <div class="side-panel-show-body" data-record-show-page-body="">
                                    <div class="side-panel-scroll">
                                        {move || if loading.get() {
                                            view! { <div class="record-loading" role="status">"Loading record..."</div> }.into_any()
                                        } else if let Some(message) = error.get() {
                                            view! { <div class="record-error" role="alert">{message}</div> }.into_any()
                                        } else {
                                            view! { <RecordDetails record=record object=object view_metadata=view_metadata /> }.into_any()
                                        }}
                                    </div>
                                    <PanelFooter menu_open=options_menu_open nav=PanelNav {
                                        can_back: Signal::derive(move || history.get().can_go_back()),
                                        can_forward: Signal::derive(move || history.get().can_go_forward()),
                                        on_back: Callback::new(move |_| go_back(())),
                                        on_next: Callback::new(move |_| go_forward(())),
                                    } />
                                </div>
                            </div>
                        </div>
                    </div>
                    <div
                        class="side-panel-resizer"
                        role="separator"
                        aria-label="Resize side panel"
                        aria-orientation="vertical"
                        aria-valuemin=MIN_PANEL_WIDTH as i32
                        aria-valuemax=MAX_PANEL_WIDTH as i32
                        aria-valuenow=move || width.get() as i32
                        on:pointerdown=start_resize
                        on:pointermove=resize
                        on:pointerup=stop_resize
                        on:pointercancel=stop_resize
                    ></div>
                </aside>
                </div>
            </div>
        </Show>
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use front_core::metadata_store::MinimalView;
    use front_core::metadata_store::RecordViewField;

    #[test]
    fn the_options_menu_chord_is_registered_on_both_modifier_families() {
        let chord = panel_options_chord();
        assert!(chord.matches(
            "o",
            Modifiers {
                ctrl: true,
                ..Modifiers::NONE
            }
        ));
        assert!(chord.matches(
            "O",
            Modifiers {
                meta: true,
                ..Modifiers::NONE
            }
        ));
        assert!(!chord.matches("o", Modifiers::NONE));
    }

    #[test]
    fn the_panel_opens_as_an_overlay_query_on_the_list_route() {
        assert_eq!(
            panel_overlay_route("/objects/people", "/objects/people/record-1"),
            "/objects/people?panel=%2Fobjects%2Fpeople%2Frecord-1",
            "the reference keeps the list route and carries the record in a panel query"
        );
        assert_eq!(
            parse_panel_overlay("?panel=%2Fobjects%2Fpeople%2Frecord-1"),
            Some(PanelTarget {
                path: String::from("/objects/people/record-1"),
                object_name: String::from("people"),
                id: String::from("record-1"),
            }),
            "the panel query must resolve back to the record target"
        );
        assert_eq!(
            parse_panel_overlay("?viewId=7&panel=%2Fobjects%2Fpeople%2Frecord-1"),
            Some(PanelTarget {
                path: String::from("/objects/people/record-1"),
                object_name: String::from("people"),
                id: String::from("record-1"),
            }),
            "the panel query must survive another query parameter"
        );
        assert_eq!(
            parse_panel_overlay("?viewId=7"),
            None,
            "without a panel query the list route has no panel target"
        );
        assert_eq!(
            list_search_without_panel("?panel=%2Fobjects%2Fpeople%2Frecord-1"),
            String::new(),
            "closing the panel must drop the panel query"
        );
        assert_eq!(
            list_search_without_panel("?viewId=7&panel=%2Fobjects%2Fpeople%2Frecord-1"),
            String::from("?viewId=7"),
            "closing the panel must keep the other query parameters"
        );
    }

    #[test]
    fn the_reference_spells_the_panel_value_with_the_record_route() {
        // Measured two-sided on /objects/people (parity/frontui/cc4-9/paird-{port,reference}.json): the
        // reference keeps the index mounted and writes `?panel=%2Fobject%2Fperson%2F<id>` — the record's
        // own singular show route — so that exact string is the target, not the list-shaped one.
        let target = panel_overlay_route("/objects/people", "/object/person/record-1");
        assert_eq!(
            target, "/objects/people?panel=%2Fobject%2Fperson%2Frecord-1",
            "the list route stays and the record route is percent-encoded into the panel query"
        );
        let search = target
            .split_once('?')
            .map(|(_, search)| search)
            .unwrap_or_default();
        assert_eq!(
            parse_panel_overlay(search),
            Some(PanelTarget {
                path: String::from("/object/person/record-1"),
                object_name: String::from("person"),
                id: String::from("record-1"),
            }),
            "the singular panel value must decode back to the record route it came from"
        );
    }

    #[test]
    fn either_object_spelling_resolves_the_panel_record() {
        let objects = vec![ObjectMetadata {
            id: String::from("person"),
            name_singular: String::from("person"),
            name_plural: String::from("people"),
            ..Default::default()
        }];
        assert_eq!(
            object_by_panel_name(&objects, "person").map(|object| object.name_plural.clone()),
            Some(String::from("people")),
            "the reference's panel value names the object in its singular form"
        );
        assert_eq!(
            object_by_panel_name(&objects, "people").map(|object| object.name_plural.clone()),
            Some(String::from("people")),
            "the list-shaped panel value the port already emits must keep resolving"
        );
        assert!(
            object_by_panel_name(&objects, "companies").is_none(),
            "an unknown object must still fail rather than open the wrong record"
        );
    }

    fn routed_panel_source() -> &'static str {
        let markup = include_str!("side_panel.rs");
        let start = markup
            .find("pub fn RoutedRecordSidePanel")
            .expect("the routed panel component");
        let end = markup[start..]
            .find("#[cfg(test)]")
            .map(|offset| start + offset)
            .unwrap_or(markup.len());
        &markup[start..end]
    }

    #[test]
    fn the_routed_panel_leaves_the_focus_to_the_browser() {
        let routed = routed_panel_source();
        assert!(
            !routed.contains(".focus()"),
            "the reference opens the panel without taking the focus into it and closes it without \
             putting the focus back, so the port must not call focus at all"
        );
        assert!(
            !routed.contains("previous_focus"),
            "remembering the previous focus is only useful if the panel moves it"
        );
        assert_eq!(
            routed.matches("acquire_panel_background()").count(),
            1,
            "the background is locked once when the panel opens"
        );
        assert_eq!(
            routed.matches("release_panel_background()").count(),
            2,
            "the background is handed back when the panel closes and when the component is dropped"
        );
    }

    fn field(id: &str, name: &str, field_type: &str) -> FieldMetadata {
        FieldMetadata {
            id: id.to_string(),
            name: name.to_string(),
            label: name.to_string(),
            field_type: field_type.to_string(),
            is_active: true,
            ..Default::default()
        }
    }

    fn entry(id: &str) -> PanelEntry {
        PanelEntry {
            path: format!("/objects/people/{id}"),
        }
    }

    #[test]
    fn panel_width_is_bounded_by_the_viewport_and_design_limits() {
        assert_eq!(clamp_panel_width(100.0, 1200.0), MIN_PANEL_WIDTH);
        assert_eq!(clamp_panel_width(520.0, 1200.0), 520.0);
        assert_eq!(clamp_panel_width(2000.0, 1200.0), 600.0);
        assert_eq!(clamp_panel_width(2000.0, 600.0), 440.0);
        assert_eq!(clamp_panel_width(2000.0, 320.0), 320.0);
    }

    #[test]
    fn panel_history_supports_back_forward_and_branching() {
        let mut history = PanelHistory::default();
        history.push(entry("a"));
        history.push(entry("b"));
        history.push(entry("c"));
        assert!(history.can_go_back());
        assert!(!history.can_go_forward());
        assert_eq!(history.back(), Some(entry("b")));
        assert_eq!(history.back(), Some(entry("a")));
        assert!(!history.can_go_back());
        assert_eq!(history.forward(), Some(entry("b")));
        history.push(entry("d"));
        assert!(!history.can_go_forward());
        assert_eq!(history.current(), Some(&entry("d")));
    }

    #[test]
    fn panel_history_reconciles_browser_and_local_navigation() {
        let mut history = PanelHistory::default();
        history.push(entry("a"));
        history.push(entry("b"));
        history.push(entry("c"));
        history.restore(entry("a"));
        assert_eq!(history.current(), Some(&entry("a")));
        history.restore(entry("d"));
        assert_eq!(history.current(), Some(&entry("d")));
        assert_eq!(history.entries.len(), 2);
    }

    #[test]
    fn panel_history_navigates_to_the_record_route_it_was_opened_with() {
        assert_eq!(
            PanelEntry {
                path: String::from("/objects/people/person-1"),
            }
            .route(),
            "/objects/people/person-1",
            "the list-shaped panel value stays a record route of the list"
        );
        assert_eq!(
            PanelEntry {
                path: String::from("/object/person/person-1"),
            }
            .route(),
            "/object/person/person-1",
            "the reference's singular panel value must not be rewritten into a plural route"
        );
    }

    #[test]
    fn panel_header_identity_nests_like_the_reference_identifier_bar() {
        let source = include_str!("side_panel.rs");
        let order = [
            "class=\"side-panel-header-shell\"",
            "class=\"record-side-panel-header\"",
            "class=\"side-panel-title\"",
            "class=\"side-panel-title-container\"",
            "class=\"side-panel-title-portal\"",
            "class=\"side-panel-identifier\"",
            "class=\"side-panel-identity-group\"",
            "class=\"side-panel-avatar-slot\"",
            "class=\"side-panel-title-text-container\"",
            "class=\"side-panel-title-text\"",
            "class=\"side-panel-title-label\"",
            "class=\"side-panel-title-value\"",
            "class=\"side-panel-page-info\"",
            "aria-label=\"Expand record\"",
            "aria-label=\"Close side panel\"",
        ];
        let mut cursor = 0_usize;
        for marker in order {
            let offset = cursor
                + source[cursor..]
                    .find(marker)
                    .unwrap_or_else(|| panic!("missing {marker} after offset {cursor}"));
            cursor = offset + marker.len();
        }
        assert!(
            source.contains("<div class=\"side-panel-title-label\">"),
            "the reference renders the title label as a div, not an inline span"
        );
        let removed_wrapper = ["side-panel-title-", "identity"].concat();
        assert!(
            !source.contains(&removed_wrapper),
            "the reference nests the identity group directly under the identifier"
        );
    }

    #[test]
    fn panel_body_keeps_the_show_surface_before_the_footer() {
        let source = include_str!("side_panel.rs");
        let routed = &source[source
            .find("pub fn RoutedRecordSidePanel")
            .expect("routed panel component")..];
        let mut cursor = 0_usize;
        for marker in [
            "class=\"record-side-panel-content\"",
            "data-page-surface=\"side-panel\"",
            "data-record-show-page-body",
            "class=\"side-panel-scroll\"",
            "<PanelFooter",
        ] {
            let offset = cursor
                + routed[cursor..]
                    .find(marker)
                    .unwrap_or_else(|| panic!("routed panel is missing {marker} after {cursor}"));
            cursor = offset + marker.len();
        }
        let details_start = source
            .find("fn RecordDetails")
            .expect("record details component");
        let body = source
            .find("data-record-show-page-body")
            .expect("show page body marker");
        let details = &source[details_start..body];
        assert!(
            details.contains("data-record-show-field-list"),
            "field list must render inside RecordDetails"
        );
        for row in [
            "class=\"side-panel-field-heading\"",
            "class=\"side-panel-field-icon\"",
            "class=\"side-panel-field-label\"",
            "class=\"side-panel-field-value\"",
        ] {
            assert!(details.contains(row), "missing field row markup {row}");
        }
    }

    #[test]
    fn panel_avatar_hue_seeds_from_the_record_identifier() {
        let source = include_str!("side_panel.rs");
        let seed_start = source
            .find("let avatar_seed = move || {")
            .expect("avatar seed closure");
        let seed_body = &source[seed_start..seed_start + 220];
        assert!(
            seed_body.contains("record[\"id\"].as_str()"),
            "avatar seed must read the record identifier: {seed_body}"
        );
        assert!(source.contains("color_seed=avatar_seed()"));
        let fixture_id = "bc41a498-9c3b-44b7-a7b4-29d3b31af2ed";
        assert_eq!(
            front_ui::components::avatar::string_to_theme_color(fixture_id),
            "cyan"
        );
        assert_ne!(
            front_ui::components::avatar::string_to_theme_color("Bob Diaz"),
            "cyan"
        );
    }

    #[test]
    fn panel_rows_follow_the_fields_widget_order_and_reference_exclusions() {
        let widget_view = MinimalView {
            id: String::from("view-1"),
            name: String::from("Person Record Page Fields"),
            view_type: String::from("FIELDS_WIDGET"),
            object_metadata_id: String::from("person"),
            ..Default::default()
        };
        let object = ObjectMetadata {
            id: String::from("person"),
            name_singular: String::from("person"),
            name_plural: String::from("people"),
            label_identifier_field_metadata_id: Some(String::from("field-name")),
            is_active: true,
            fields_list: vec![
                field("field-created", "createdAt", "DATE_TIME"),
                field("field-name", "name", "FULL_NAME"),
                field("field-id", "id", "UUID"),
                field("field-company", "company", "RELATION"),
                field("field-avatar", "avatarUrl", "TEXT"),
                field("field-vector", "searchVector", "TS_VECTOR"),
                field("field-position", "position", "POSITION"),
                field("field-deleted", "deletedAt", "DATE_TIME"),
                field("field-email", "emails", "EMAILS"),
                field("field-title", "jobTitle", "TEXT"),
            ],
            ..Default::default()
        };
        let view_fields = [
            ("field-title", 0.0),
            ("field-email", 1.0),
            ("field-created", 2.0),
            ("field-name", 3.0),
            ("field-deleted", 4.0),
        ]
        .iter()
        .map(|(field_id, position)| RecordViewField {
            field_metadata_id: (*field_id).to_string(),
            view_id: widget_view.id.clone(),
            position: *position,
            ..Default::default()
        })
        .collect::<Vec<_>>();
        let metadata = RecordViewMetadata {
            views: vec![widget_view.clone()],
            view_fields: view_fields.clone(),
            ..Default::default()
        };
        let ordered = widget_fields(&object, &metadata)
            .iter()
            .map(|field| field.name.clone())
            .collect::<Vec<_>>();
        assert_eq!(ordered, ["jobTitle", "emails", "createdAt"]);

        let declaration = widget_fields(
            &object,
            &RecordViewMetadata {
                views: vec![MinimalView {
                    view_type: String::from("TABLE"),
                    ..widget_view
                }],
                view_fields,
                ..Default::default()
            },
        )
        .iter()
        .map(|field| field.name.clone())
        .collect::<Vec<_>>();
        assert_eq!(declaration, ["createdAt", "company", "emails", "jobTitle"]);
    }

    #[test]
    fn panel_rows_show_the_label_for_an_empty_value() {
        let source = include_str!("side_panel.rs");
        let details_start = source
            .find("fn RecordDetails")
            .expect("record details component");
        let body = source
            .find("data-record-show-page-body")
            .expect("show page body marker");
        let details = &source[details_start..body];
        assert!(
            details.contains("class=\"side-panel-field-empty\""),
            "an empty value must render the reference's label placeholder"
        );
        assert!(
            details.contains("if text.is_empty()"),
            "the placeholder must replace the value node, not sit beside it"
        );
    }

    #[test]
    fn both_panel_frames_carry_the_reference_shell_wrappers() {
        let source = include_str!("side_panel.rs");
        let frames = [
            ("pub fn RecordSidePanel", "pub fn RoutedRecordSidePanel"),
            ("pub fn RoutedRecordSidePanel", "#[cfg(test)]"),
        ];
        for (start_marker, end_marker) in frames {
            let start = source
                .find(start_marker)
                .unwrap_or_else(|| panic!("missing {start_marker}"));
            let end = source[start..]
                .find(end_marker)
                .unwrap_or_else(|| panic!("missing {end_marker} after {start_marker}"))
                + start;
            let frame = &source[start..end];
            let shell = frame.find("data-side-panel=\"\"").unwrap_or_else(|| {
                panic!("{start_marker} must mark its shell with data-side-panel")
            });
            let aside = frame
                .find("<aside")
                .expect("every panel frame has an aside");
            assert!(
                shell < aside,
                "{start_marker} must put data-side-panel on the wrapper above the aside"
            );
            for marker in [
                "data-click-outside-id=\"side-panel\"",
                "class=\"side-panel-modal-container\"",
                "class=\"side-panel-column\"",
                "data-page-surface=\"side-panel\"",
                "data-record-show-page-body",
                "class=\"side-panel-scroll\"",
                "<PanelFooter",
            ] {
                assert!(
                    frame.contains(marker),
                    "{start_marker} panel frame is missing {marker}"
                );
            }
        }
    }

    #[test]
    fn options_menu_matches_the_reference_popup_structure() {
        let source = include_str!("side_panel.rs");
        let footer_start = source
            .find("fn PanelFooter")
            .expect("panel footer component");
        let footer_end = source[footer_start..]
            .find("pub fn RecordSidePanel")
            .map(|offset| footer_start + offset)
            .expect("footer component ends before the panel frame");
        let footer = &source[footer_start..footer_end];
        assert_eq!(
            footer.matches("role=\"menuitem\"").count(),
            2,
            "the reference groups its items under one menu"
        );
        for marker in [
            "class=\"side-panel-options-menu\"",
            "role=\"menu\"",
            "tabindex=\"-1\"",
            "role=\"group\"",
            "data-align=\"end\"",
            "data-click-outside-id=\"side-panel\"",
            "data-dropdown-content=\"\"",
            "aria-label=\"Options\"",
            "aria-haspopup=\"menu\"",
            "aria-expanded=",
            "class=\"side-panel-footer\"",
        ] {
            assert!(footer.contains(marker), "options menu is missing {marker}");
        }
        assert!(
            footer.find("role=\"menu\"").is_some_and(|menu| menu
                < footer
                    .find("role=\"group\"")
                    .expect("the reference nests its items in a role=group container")),
            "the group must sit inside the popup"
        );
    }

    #[test]
    fn show_page_rules_carry_the_measured_reference_geometry() {
        let css = include_str!("../assets/show-page.css")
            .split_whitespace()
            .collect::<Vec<&str>>()
            .join(" ");
        let scope = ".record-side-panel-shell[data-side-panel]";
        for rule in [
            format!("{scope} {{ overflow: hidden; }}"),
            format!(
                "{scope} .side-panel-modal-container {{ position: absolute; z-index: 1; display: block; width: 100%; height: 100%; pointer-events: none; }}"
            ),
            format!(
                "{scope} .record-side-panel {{ position: relative; display: flex; overflow: hidden; flex-direction: column; }}"
            ),
            format!(
                "{scope} .record-side-panel-content {{ display: flex; min-height: 0; flex: 1; flex-direction: column; justify-content: flex-start; padding: 0; overflow-x: hidden; overflow-y: auto; overscroll-behavior: contain; background: var(--t-background-primary); }}"
            ),
            format!(
                "{scope} .side-panel-field-empty {{ display: flex; min-width: 0; height: 20px; align-items: center; overflow: hidden; color: var(--t-font-color-light); text-overflow: ellipsis; white-space: nowrap; }}"
            ),
            format!(
                "{scope} .side-panel-options-menu {{ position: absolute; right: 0; bottom: calc(100% + 8px); z-index: 3; display: flex; width: 200px; flex-direction: column; gap: var(--t-spacing-1); padding: var(--t-spacing-1); overflow: auto; border: 1px solid var(--t-border-color-medium); border-radius: var(--t-border-radius-sm); background: var(--t-background-primary); box-shadow: var(--t-box-shadow-strong); }}"
            ),
            format!(
                "{scope} .record-side-panel-header {{ position: relative; gap: var(--t-spacing-4); padding: 0 var(--t-spacing-2); overflow: hidden; border-bottom: 1px solid var(--t-border-color-medium); background: var(--t-background-secondary); font-size: var(--t-font-size-lg); }}"
            ),
            format!(
                "{scope} .side-panel-header-shell {{ display: block; width: 100%; }}"
            ),
            format!(
                "{scope} .side-panel-identifier {{ display: flex; min-width: 0; flex: 1; align-items: center; gap: var(--t-spacing-1); font-size: var(--t-font-size-md); font-weight: var(--t-font-weight-semi-bold); color: var(--t-font-color-primary); }}"
            ),
            format!(
                "{scope} .side-panel-identity-group {{ display: flex; min-width: 0; overflow: hidden; align-items: center; gap: var(--t-spacing-1); }}"
            ),
            format!(
                "{scope} .side-panel-actions {{ flex: none; gap: var(--t-spacing-1); }}"
            ),
            format!(
                "{scope} .side-panel-page-info {{ display: flex; width: 0; height: 24px; flex: none; overflow: hidden; align-items: center; }}"
            ),
            format!("{scope} .side-panel-icon-button {{ position: relative;"),
            format!(
                "{scope} .side-panel-avatar-slot {{ display: flex; width: 24px; height: 24px; flex: none; align-items: center; justify-content: center; border-radius: var(--t-border-radius-sm); background: var(--t-color-transparent-gray2); }}"
            ),
            format!(
                "{scope} .side-panel-title-text {{ display: block; min-width: 0; overflow: hidden; margin: 0; font-size: var(--t-font-size-md); font-weight: var(--t-font-weight-semi-bold); }}"
            ),
            format!(
                "{scope} .side-panel-title-label {{ display: flex; max-width: 100%; height: 24px; align-items: center; padding: 0 5px; border-radius: var(--t-border-radius-md); color: var(--t-font-color-primary); }}"
            ),
            format!(
                "{scope} .side-panel-footer {{ display: flex; box-sizing: border-box; width: 100%; flex: none; padding: var(--t-spacing-2) var(--t-spacing-3); border-top: 1px solid var(--t-border-color-light); background: var(--t-background-secondary); }}"
            ),
            format!(
                "{scope} .side-panel-field-label {{ width: 90px; overflow: hidden; color: var(--t-font-color-tertiary); font-size: var(--t-font-size-sm); text-overflow: ellipsis; white-space: nowrap; }}"
            ),
        ] {
            assert!(css.contains(&rule), "missing css rule: {rule}");
        }
    }
}
