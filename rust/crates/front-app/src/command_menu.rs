use std::collections::HashSet;

use front_core::access_context::CommandMenuContext;
use front_core::access_context::CommandMenuPageType;
use front_core::access_context::PermissionFlag;
use front_core::conditional_availability::evaluate_conditional_availability_expression;
use front_core::metadata_store::CommandMenuItem;
use front_core::projection::ObjectMetadata;
use front_core::query_builder::SearchQueryArgs;
use front_core::search::load_search_records;
use front_core::search::SearchRecord;
use front_core::search::MAX_SEARCH_RESULTS;
use front_ui::components::avatar::Avatar;
use front_ui::components::avatar::AvatarShape;
use front_ui::components::avatar::AvatarSize;
#[cfg(target_arch = "wasm32")]
use front_ui::components::overlay_support::acquire_scroll_lock;
#[cfg(target_arch = "wasm32")]
use front_ui::components::overlay_support::hide_modal_background;
#[cfg(target_arch = "wasm32")]
use front_ui::components::overlay_support::is_top_overlay;
#[cfg(target_arch = "wasm32")]
use front_ui::components::overlay_support::next_overlay_id;
#[cfg(target_arch = "wasm32")]
use front_ui::components::overlay_support::push_overlay;
#[cfg(target_arch = "wasm32")]
use front_ui::components::overlay_support::release_scroll_lock;
#[cfg(target_arch = "wasm32")]
use front_ui::components::overlay_support::remove_overlay;
#[cfg(target_arch = "wasm32")]
use front_ui::components::overlay_support::restore_modal_background;
use front_ui::icons::color::object_icon_color;
use front_ui::icons::icon_def;
use front_ui::icons::render_icon;
use front_ui::icons::IconFilter;
use front_ui::icons::IconStroke;
use front_ui::icons::IconX;
use gloo_timers::future::TimeoutFuture;
use leptos::portal::Portal;
use leptos::prelude::*;
use leptos_router::hooks::use_location;
use leptos_router::hooks::use_navigate;
use serde_json::json;
use serde_json::Map;
use serde_json::Value;
use wasm_bindgen::closure::Closure;
use wasm_bindgen::JsCast;
use web_sys::HtmlElement;
use web_sys::KeyboardEvent;

use crate::app::server_url;
use crate::app::AuthState;
use crate::app::WorkspaceAccess;
use crate::hotkeys::HotkeySpec;
use crate::hotkeys::Modifiers;
use crate::records::load_command_menu_items;
use crate::records::WorkspaceMetadata;

#[derive(Clone, Debug, PartialEq, Eq)]
struct MenuItem {
    id: String,
    title: String,
    subtitle: String,
    href: String,
    icon: String,
    image_url: Option<String>,
    hotkey: Option<String>,
    section: &'static str,
    record_object: String,
    record_id: String,
}

impl MenuItem {
    fn is_record(&self) -> bool {
        !self.record_object.is_empty()
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct MenuSection {
    label: &'static str,
    items: Vec<(usize, MenuItem)>,
}

fn matches_query(item: &MenuItem, query: &str) -> bool {
    query.is_empty()
        || item.title.to_lowercase().contains(query)
        || item.subtitle.to_lowercase().contains(query)
        || item.href.to_lowercase().contains(query)
}

pub(crate) fn context_for_path(path: &str, objects: &[ObjectMetadata]) -> CommandMenuContext {
    let path = path.split('?').next().unwrap_or(path).trim_matches('/');
    let segments = path
        .split('/')
        .filter(|segment| !segment.is_empty())
        .collect::<Vec<_>>();
    let object = match segments.as_slice() {
        ["objects", plural, ..] => objects.iter().find(|object| object.name_plural == *plural),
        ["object", singular, ..] => objects
            .iter()
            .find(|object| object.name_singular == *singular),
        _ => None,
    };
    let page_type = match segments.as_slice() {
        ["objects", _, ..] => CommandMenuPageType::Index,
        ["object", _, _, ..] => CommandMenuPageType::Record,
        ["settings", ..] => CommandMenuPageType::Settings,
        _ => CommandMenuPageType::Standalone,
    };
    let selected_record_ids = match segments.as_slice() {
        ["object", _, id, ..] => vec![(*id).to_string()],
        _ => Vec::new(),
    };
    CommandMenuContext {
        page_type,
        object_metadata_id: object.map(|object| object.id.clone()),
        core_object_name: object.map(|object| object.name_singular.clone()),
        selected_record_ids,
        page_layout_id: None,
        is_in_side_panel: matches!(segments.as_slice(), ["objects", _, _, ..]),
    }
}

fn current_object<'a>(
    context: &CommandMenuContext,
    objects: &'a [ObjectMetadata],
) -> Option<&'a ObjectMetadata> {
    context
        .object_metadata_id
        .as_deref()
        .and_then(|id| objects.iter().find(|object| object.id == id))
        .or_else(|| {
            context
                .core_object_name
                .as_deref()
                .and_then(|name| objects.iter().find(|object| object.name_singular == name))
        })
}

fn command_menu_evaluation_context(
    context: &CommandMenuContext,
    objects: &[ObjectMetadata],
    access: &WorkspaceAccess,
) -> Value {
    let object = current_object(context, objects);
    let permissions = access.permissions.get();
    let config = access.config.get();
    let feature_flags = config
        .public_feature_flags
        .iter()
        .filter_map(|flag| flag["key"].as_str())
        .map(|key| (key.to_string(), Value::Bool(true)))
        .collect::<Map<String, Value>>();
    let selected_records = context
        .selected_record_ids
        .iter()
        .map(|id| json!({"id": id}))
        .collect::<Vec<_>>();
    let object_metadata = object
        .map(|object| serde_json::to_value(object).unwrap_or(Value::Null))
        .unwrap_or_else(|| json!({}));
    let object_label = object
        .map(|object| {
            if context.page_type == CommandMenuPageType::Record {
                object.label_singular.clone()
            } else {
                object.label_plural.clone()
            }
        })
        .unwrap_or_default();
    json!({
        "pageType": match context.page_type {
            CommandMenuPageType::Index => "INDEX_PAGE",
            CommandMenuPageType::Record => "RECORD_PAGE",
            CommandMenuPageType::Standalone => "STANDALONE_PAGE",
            CommandMenuPageType::Settings => "SETTINGS_PAGE",
        },
        "isInSidePanel": context.is_in_side_panel,
        "isDashboardPageLayoutInEditMode": false,
        "isLayoutCustomizationModeEnabled": false,
        "favoriteRecordIds": [],
        "isSelectAll": false,
        "hasAnySoftDeleteFilterOnView": false,
        "numberOfSelectedRecords": selected_records.len(),
        "objectPermissions": {},
        "selectedRecords": selected_records,
        "featureFlags": feature_flags,
        "permissionFlags": permissions.flag_map(),
        "targetObjectReadPermissions": {},
        "targetObjectWritePermissions": {},
        "canImpersonate": permissions.allows(PermissionFlag::Impersonate),
        "canAccessFullAdminPanel": false,
        "objectMetadataItem": object_metadata,
        "objectMetadataLabel": object_label,
        "objectMetadataId": context.object_metadata_id,
        "coreObjectName": context.core_object_name,
        "pageLayoutId": context.page_layout_id,
        "currentView": null,
    })
}

fn object_route(object: &ObjectMetadata) -> String {
    format!("/objects/{}", object.name_plural)
}

fn create_route(object: &ObjectMetadata) -> String {
    format!("{}?create={}", object_route(object), object.name_singular)
}

fn safe_navigation_path(value: &str) -> Option<String> {
    let value = value.trim();
    let safe = value.starts_with('/')
        && !value.starts_with("//")
        && !value.contains('\\')
        && !value.chars().any(char::is_control);
    safe.then(|| value.to_string())
}

/// The route the reference's Ask-AI page command points at, shared by the metadata command
/// table and the `@` global leg so the two cannot drift apart.
const ASK_AI_ROUTE: &str = "/chat";

fn metadata_command_route(
    item: &CommandMenuItem,
    objects: &[ObjectMetadata],
    context: &CommandMenuContext,
) -> Option<String> {
    if item.engine_component_key == "NAVIGATION" {
        if let Some(path) = item
            .payload
            .as_ref()
            .and_then(|payload| payload["path"].as_str())
        {
            return safe_navigation_path(path);
        }
        return item
            .navigation_target_object_metadata_id
            .as_deref()
            .and_then(|id| objects.iter().find(|object| object.id == id))
            .map(object_route);
    }
    if item.engine_component_key == "CREATE_NEW_RECORD" {
        return current_object(context, objects).map(create_route);
    }
    let route = match item.engine_component_key.as_str() {
        "GO_TO_PEOPLE" => objects
            .iter()
            .find(|object| object.name_singular == "person")
            .map(object_route),
        "GO_TO_COMPANIES" => objects
            .iter()
            .find(|object| object.name_singular == "company")
            .map(object_route),
        "GO_TO_OPPORTUNITIES" => objects
            .iter()
            .find(|object| object.name_singular == "opportunity")
            .map(object_route),
        "GO_TO_NOTES" => objects
            .iter()
            .find(|object| object.name_singular == "note")
            .map(object_route),
        "GO_TO_TASKS" => objects
            .iter()
            .find(|object| object.name_singular == "task")
            .map(object_route),
        "GO_TO_WORKFLOWS" => Some("/workflows".to_string()),
        "GO_TO_DASHBOARDS" => objects
            .iter()
            .find(|object| object.name_singular == "dashboard")
            .map(object_route),
        "GO_TO_RUNS" => Some("/workflows/runs".to_string()),
        "GO_TO_SETTINGS" => Some("/settings/profile".to_string()),
        "ASK_AI" | "NEW_AI_CHAT" => Some(ASK_AI_ROUTE.to_string()),
        _ => None,
    };
    route.filter(|route| !route.is_empty())
}

fn command_items(
    query: &str,
    objects: &[ObjectMetadata],
    metadata_items: &[CommandMenuItem],
    context: &CommandMenuContext,
    evaluation_context: &Value,
) -> Vec<MenuItem> {
    let query = query.to_lowercase();
    let mut items = Vec::new();
    let mut seen = HashSet::new();
    let mut contextual = metadata_items
        .iter()
        .filter(|item| {
            context.includes(item)
                && evaluate_conditional_availability_expression(
                    item.conditional_availability_expression.as_deref(),
                    evaluation_context,
                )
        })
        .collect::<Vec<_>>();
    contextual.sort_by(|left, right| {
        right
            .is_pinned
            .cmp(&left.is_pinned)
            .then_with(|| {
                left.position
                    .partial_cmp(&right.position)
                    .unwrap_or(std::cmp::Ordering::Equal)
            })
            .then_with(|| left.id.cmp(&right.id))
    });
    for item in contextual {
        let Some(href) = metadata_command_route(item, objects, context) else {
            continue;
        };
        let title = item.label.trim();
        if title.is_empty() {
            continue;
        }
        let key = format!("{href}|{}", title.to_lowercase());
        if !seen.insert(key) {
            continue;
        }
        items.push(MenuItem {
            id: format!("metadata:{}", item.id),
            title: title.to_string(),
            subtitle: item
                .short_label
                .clone()
                .unwrap_or_else(|| "Command".to_string()),
            href,
            icon: item.icon.clone().unwrap_or_else(|| "file".to_string()),
            image_url: None,
            hotkey: item.hot_keys.first().cloned(),
            section: if item.is_pinned { "Pinned" } else { "Commands" },
            record_object: String::new(),
            record_id: String::new(),
        });
    }

    let mut creatable = objects
        .iter()
        .filter(|object| {
            object.is_active && !object.is_remote && !object.is_system && object.is_ui_creatable
        })
        .collect::<Vec<_>>();
    creatable.sort_by(|left, right| left.label_plural.cmp(&right.label_plural));
    for object in creatable {
        let href = create_route(object);
        let key = format!("{href}|{}", object.label_singular.to_lowercase());
        if seen.insert(key) {
            items.push(MenuItem {
                id: format!("create:{}", object.id),
                title: format!("New {}", object.label_singular),
                subtitle: format!("Create a {}", object.label_singular.to_lowercase()),
                href,
                icon: object.icon.clone().unwrap_or_else(|| "plus".to_string()),
                image_url: None,
                hotkey: None,
                section: "Create",
                record_object: String::new(),
                record_id: String::new(),
            });
        }
    }

    let mut navigable = objects
        .iter()
        .filter(|object| object.is_active && !object.is_remote && !object.is_system)
        .collect::<Vec<_>>();
    navigable.sort_by(|left, right| left.label_plural.cmp(&right.label_plural));
    for object in navigable {
        let href = object_route(object);
        let key = format!("{href}|{}", object.label_plural.to_lowercase());
        if seen.insert(key) {
            items.push(MenuItem {
                id: format!("object:{}", object.id),
                title: object.label_plural.clone(),
                subtitle: format!("Open {} records", object.label_singular.to_lowercase()),
                href,
                icon: object.icon.clone().unwrap_or_else(|| "file".to_string()),
                image_url: None,
                hotkey: None,
                section: "Objects",
                record_object: String::new(),
                record_id: String::new(),
            });
        }
    }

    for (title, subtitle, href, icon) in [
        (
            "Workflows",
            "Open workflows",
            "/workflows",
            "settings-automation",
        ),
        ("AI chat", "Open AI chat", "/chat", "lego"),
        (
            "Settings",
            "Open workspace settings",
            "/settings/profile",
            "settings",
        ),
    ] {
        let key = format!("{href}|{}", title.to_lowercase());
        if seen.insert(key) {
            items.push(MenuItem {
                id: format!("workspace:{href}"),
                title: title.to_string(),
                subtitle: subtitle.to_string(),
                href: href.to_string(),
                icon: icon.to_string(),
                image_url: None,
                hotkey: None,
                section: "Workspace",
                record_object: String::new(),
                record_id: String::new(),
            });
        }
    }
    items.retain(|item| matches_query(item, &query));
    items
}

fn record_menu_item(record: SearchRecord) -> Option<MenuItem> {
    if record.record_id.is_empty() {
        return None;
    }
    let singular = record.object_name_singular;
    let image_url = record.image_url;
    Some(MenuItem {
        id: format!("record:{singular}:{}", record.record_id),
        title: record.label,
        subtitle: record.object_label_singular,
        href: format!("/object/{singular}/{}", record.record_id),
        icon: match singular.as_str() {
            "person" => "user",
            "company" => "building-skyscraper",
            "opportunity" => "target-arrow",
            "task" => "checkbox",
            "note" => "notes",
            _ => "file",
        }
        .to_string(),
        image_url,
        hotkey: None,
        section: "Results",
        record_object: singular.to_string(),
        record_id: record.record_id.clone(),
    })
}

fn searchable_objects(objects: &[ObjectMetadata]) -> Vec<ObjectMetadata> {
    let mut searchable = objects
        .iter()
        .filter(|object| {
            object.is_active && !object.is_remote && !object.is_system && object.is_searchable
        })
        .cloned()
        .collect::<Vec<_>>();
    searchable.sort_by(|left, right| left.label_plural.cmp(&right.label_plural));
    searchable
}

const CHANNEL_VISIBILITY_CONSTRAINED_OBJECTS: [&str; 10] = [
    "blocklist",
    "message",
    "messageThread",
    "messageParticipant",
    "messageChannelMessageAssociation",
    "messageChannelMessageAssociationMessageFolder",
    "messageThreadSubscriber",
    "calendarEvent",
    "calendarChannelEventAssociation",
    "calendarEventParticipant",
];

const ALL_OBJECTS_LABEL: &str = "All objects";

fn object_filter_options(objects: &[ObjectMetadata], show_hidden: bool) -> Vec<ObjectMetadata> {
    let mut options = objects
        .iter()
        .filter(|object| object.is_active)
        .filter(|object| show_hidden || object.is_searchable)
        .filter(|object| {
            !CHANNEL_VISIBILITY_CONSTRAINED_OBJECTS.contains(&object.name_singular.as_str())
        })
        .cloned()
        .collect::<Vec<_>>();
    options.sort_by(|left, right| left.label_singular.cmp(&right.label_singular));
    options
}

fn object_filter_icon(object: &ObjectMetadata) -> String {
    let color = object_icon_color(
        &object.name_singular,
        object.color.as_deref(),
        object.is_system,
    );
    icon_def(&object.icon.clone().unwrap_or_default())
        .or_else(|| icon_def("file"))
        .map(|def| render_icon(def, 16, IconStroke::Sm, &color))
        .unwrap_or_default()
}

fn all_objects_icon() -> String {
    icon_def("cube")
        .map(|def| render_icon(def, 16, IconStroke::Sm, "var(--t-color-gray10)"))
        .unwrap_or_default()
}

fn check_icon() -> String {
    icon_def("check")
        .map(|def| render_icon(def, 16, IconStroke::Md, "currentColor"))
        .unwrap_or_default()
}

fn show_hidden_icon() -> String {
    icon_def("cube")
        .map(|def| render_icon(def, 24, IconStroke::Md, "currentColor"))
        .unwrap_or_default()
}

fn avatar_shape_for_object(singular: &str) -> AvatarShape {
    match singular {
        "person" | "workspaceMember" | "workspace_member" => AvatarShape::Circle,
        _ => AvatarShape::Square,
    }
}

fn section_items(items: Vec<MenuItem>) -> Vec<MenuSection> {
    let mut sections = Vec::<MenuSection>::new();
    for (index, item) in items.into_iter().enumerate() {
        let position = sections
            .iter()
            .position(|section| section.label == item.section);
        let section_index = match position {
            Some(index) => index,
            None => {
                sections.push(MenuSection {
                    label: item.section,
                    items: Vec::new(),
                });
                sections.len() - 1
            }
        };
        sections[section_index].items.push((index, item));
    }
    sections
}

pub(crate) fn is_editable_event_target(event: &KeyboardEvent) -> bool {
    event
        .target()
        .and_then(|target| target.dyn_into::<HtmlElement>().ok())
        .map(|element| {
            matches!(element.tag_name().as_str(), "INPUT" | "TEXTAREA" | "SELECT")
                || element.is_content_editable()
        })
        .unwrap_or(false)
}

fn keyboard_key(event: &KeyboardEvent) -> String {
    js_sys::Reflect::get(
        event.as_ref(),
        &leptos::wasm_bindgen::JsValue::from_str("key"),
    )
    .ok()
    .and_then(|value| value.as_string())
    .unwrap_or_default()
}

fn trap_command_menu_tab(event: &KeyboardEvent, panel: &web_sys::Element) {
    if !crate::hotkeys::tab_trap_chord().matches_event(event) {
        return;
    }
    let Ok(elements) = panel.query_selector_all(
        "a[href], button:not([disabled]), input:not([disabled]), select:not([disabled]), textarea:not([disabled]), [tabindex]:not([tabindex=\"-1\"])",
    ) else {
        return;
    };
    let mut focusable = Vec::new();
    for index in 0..elements.length() {
        let Some(element) = elements.item(index) else {
            continue;
        };
        let Ok(element) = element.dyn_into::<HtmlElement>() else {
            continue;
        };
        let rect = element.get_bounding_client_rect();
        if element.is_connected()
            && (rect.width() != 0.0 || rect.height() != 0.0)
            && !element.has_attribute("hidden")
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
    let at_first = active.as_ref() == Some(first.as_ref());
    let at_last = active.as_ref() == Some(last.as_ref());
    let outside = active
        .as_ref()
        .is_none_or(|active| !panel.contains(Some(active.unchecked_ref())));
    if event.shift_key() && (at_first || outside) {
        event.prevent_default();
        let _ = last.focus();
    } else if !event.shift_key() && (at_last || outside) {
        event.prevent_default();
        let _ = first.focus();
    }
}

fn hotkey_matches(key: &str, ctrl: bool, meta: bool, alt: bool, shift: bool, hotkey: &str) -> bool {
    let mut expected_ctrl = false;
    let mut expected_meta = false;
    let mut expected_alt = false;
    let mut expected_shift = false;
    let mut expected_key = None;
    let mut uses_mod = false;
    for part in hotkey.split('+') {
        match part.trim().to_lowercase().as_str() {
            "mod" => {
                expected_ctrl = true;
                uses_mod = true;
            }
            "ctrl" | "control" => expected_ctrl = true,
            "meta" | "cmd" | "command" => expected_meta = true,
            "alt" | "option" => expected_alt = true,
            "shift" => expected_shift = true,
            "" => {}
            value => expected_key = Some(value.to_string()),
        }
    }
    let Some(expected_key) = expected_key else {
        return false;
    };
    let modifier_matches = if uses_mod {
        (ctrl || meta) && alt == expected_alt && shift == expected_shift
    } else {
        ctrl == expected_ctrl
            && meta == expected_meta
            && alt == expected_alt
            && shift == expected_shift
    };
    modifier_matches && key.to_lowercase() == expected_key
}

/// The chord an event matched, decided by the tier's own parser rather than a hand-written
/// comparison, so every registration in this family is one kind of site.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum CommandMenuChord {
    Toggle,
    Search,
    AskAi,
    Close,
    GoBack,
    Other,
}

/// The always-on chords, one per combo the reference registers in its app-shell chunk:
/// `keys:["ctrl+k","meta+k"]`, `keys:["/"]` -> openRecordsSearchPage, `keys:["@"]` ->
/// openAskAiPage, `keys:[Key.Escape]`, and the side-panel help row that teaches
/// "Go back when search is empty" on the Backspace glyph.
pub(crate) struct CommandMenuChords {
    toggle: HotkeySpec,
    search: HotkeySpec,
    ask_ai: HotkeySpec,
    close: HotkeySpec,
    go_back: HotkeySpec,
}

impl CommandMenuChords {
    fn new() -> Self {
        CommandMenuChords {
            toggle: HotkeySpec::parse("ctrl+k, meta+k"),
            search: HotkeySpec::parse("/"),
            ask_ai: HotkeySpec::parse("@"),
            close: HotkeySpec::parse("Escape"),
            go_back: HotkeySpec::parse("Backspace"),
        }
    }

    fn classify(&self, key: &str, mods: &Modifiers) -> CommandMenuChord {
        if self.toggle.matches(key, *mods) {
            CommandMenuChord::Toggle
        } else if self.search.matches(key, *mods) {
            CommandMenuChord::Search
        } else if self.ask_ai.matches(key, *mods) {
            CommandMenuChord::AskAi
        } else if self.close.matches(key, *mods) {
            CommandMenuChord::Close
        } else if self.go_back.matches(key, *mods) {
            CommandMenuChord::GoBack
        } else {
            CommandMenuChord::Other
        }
    }
}

/// What the listener does with a matched chord, before the metadata hotkey table is consulted.
/// `/` and `@` are siblings on the reference and neither may fire from inside a text field;
/// Backspace only ends the search when the query holds nothing, which is what the reference's
/// own help row teaches.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum CommandMenuKey {
    Toggle,
    OpenSearch,
    OpenAskAi,
    CloseFilter,
    CloseMenu,
    ClearQuery,
    Ignored,
}

fn command_menu_key(
    chord: CommandMenuChord,
    open: bool,
    on_top: bool,
    filter_open: bool,
    query_empty: bool,
    editable: bool,
) -> CommandMenuKey {
    match chord {
        CommandMenuChord::Toggle => CommandMenuKey::Toggle,
        CommandMenuChord::Search if !open && !editable => CommandMenuKey::OpenSearch,
        CommandMenuChord::AskAi if !open && !editable => CommandMenuKey::OpenAskAi,
        CommandMenuChord::Close if open && on_top => {
            if filter_open {
                CommandMenuKey::CloseFilter
            } else if query_empty {
                CommandMenuKey::CloseMenu
            } else {
                CommandMenuKey::ClearQuery
            }
        }
        CommandMenuChord::GoBack if open && on_top && !filter_open && query_empty => {
            CommandMenuKey::CloseMenu
        }
        _ => CommandMenuKey::Ignored,
    }
}

fn command_menu_is_top(overlay_id: u64) -> bool {
    #[cfg(target_arch = "wasm32")]
    {
        is_top_overlay(overlay_id)
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        let _ = overlay_id;
        true
    }
}

#[component]
pub fn CommandMenu() -> impl IntoView {
    let open = expect_context::<RwSignal<bool>>();
    let mounted = RwSignal::new(open.get_untracked());
    let entered = RwSignal::new(if cfg!(target_arch = "wasm32") {
        false
    } else {
        open.get_untracked()
    });
    let auth = expect_context::<AuthState>();
    let access = expect_context::<WorkspaceAccess>();
    let metadata_cache = expect_context::<WorkspaceMetadata>();
    let location = use_location();
    let navigate = StoredValue::new_local(use_navigate());
    let input_ref = NodeRef::<leptos::html::Input>::new();
    let panel_ref = NodeRef::<leptos::html::Aside>::new();
    let filter_search_ref = NodeRef::<leptos::html::Input>::new();
    let query = RwSignal::new(String::new());
    let objects = RwSignal::new(Vec::<ObjectMetadata>::new());
    let metadata_items = RwSignal::new(Vec::<CommandMenuItem>::new());
    let metadata_error = RwSignal::new(None::<String>);
    let metadata_generation = RwSignal::new(0_usize);
    let record_results = RwSignal::new(Vec::<MenuItem>::new());
    let searching = RwSignal::new(false);
    let search_error = RwSignal::new(None::<String>);
    let search_revision = RwSignal::new(0_usize);
    let selected_index = RwSignal::new(0_usize);
    let filter_object = RwSignal::new(None::<String>);
    let filter_search = RwSignal::new(String::new());
    let filter_open = RwSignal::new(false);
    let filter_show_hidden = RwSignal::new(false);
    let navigate_for_hotkeys = navigate;
    let access_for_hotkeys = access.clone();
    #[cfg(target_arch = "wasm32")]
    let overlay_id = next_overlay_id();
    #[cfg(not(target_arch = "wasm32"))]
    let overlay_id = 0_u64;
    #[cfg(target_arch = "wasm32")]
    let previous_focus = RwSignal::new(None::<web_sys::Element>);
    #[cfg(target_arch = "wasm32")]
    let was_open = RwSignal::new(false);
    #[cfg(target_arch = "wasm32")]
    let was_motion_open = RwSignal::new(false);

    let window = web_sys::window();
    let chords = StoredValue::new_local(CommandMenuChords::new());
    let hotkey_store = StoredValue::new_local(Closure::<dyn FnMut(&KeyboardEvent)>::new(
        move |event: &KeyboardEvent| {
            let key = keyboard_key(event).to_lowercase();
            let mods = Modifiers::from_event(event);
            let chord = chords.with_value(|chords| chords.classify(&key, &mods));
            let action = command_menu_key(
                chord,
                open.get_untracked(),
                command_menu_is_top(overlay_id),
                filter_open.get_untracked(),
                query.get_untracked().is_empty(),
                is_editable_event_target(event),
            );
            match action {
                CommandMenuKey::Toggle => {
                    event.prevent_default();
                    open.update(|open| *open = !*open);
                }
                CommandMenuKey::OpenSearch => {
                    event.prevent_default();
                    open.set(true);
                }
                CommandMenuKey::OpenAskAi => {
                    event.prevent_default();
                    open.set(false);
                    navigate_for_hotkeys
                        .with_value(|navigate| navigate(ASK_AI_ROUTE, Default::default()));
                }
                CommandMenuKey::CloseFilter => {
                    event.prevent_default();
                    filter_open.set(false);
                }
                CommandMenuKey::CloseMenu => {
                    event.prevent_default();
                    open.set(false);
                }
                CommandMenuKey::ClearQuery => {
                    event.prevent_default();
                    query.set(String::new());
                }
                CommandMenuKey::Ignored
                    if !open.get_untracked() && !is_editable_event_target(event) =>
                {
                    let context = context_for_path(
                        &location.pathname.get_untracked(),
                        &objects.get_untracked(),
                    );
                    let evaluation_context = command_menu_evaluation_context(
                        &context,
                        &objects.get_untracked(),
                        &access_for_hotkeys,
                    );
                    let commands = command_items(
                        "",
                        &objects.get_untracked(),
                        &metadata_items.get_untracked(),
                        &context,
                        &evaluation_context,
                    );
                    let matched = commands.iter().find(|command| {
                        command.id.strip_prefix("metadata:").is_some_and(|id| {
                            metadata_items
                                .get_untracked()
                                .iter()
                                .find(|item| item.id == id)
                                .is_some_and(|item| {
                                    item.hot_keys.iter().any(|hotkey| {
                                        hotkey_matches(
                                            &key,
                                            event.ctrl_key(),
                                            event.meta_key(),
                                            event.alt_key(),
                                            event.shift_key(),
                                            hotkey,
                                        )
                                    })
                                })
                        })
                    });
                    if let Some(command) = matched {
                        event.prevent_default();
                        open.set(false);
                        navigate_for_hotkeys
                            .with_value(|navigate| navigate(&command.href, Default::default()));
                    }
                }
                CommandMenuKey::Ignored => {}
            }
        },
    ));
    if let Some(window) = window.as_ref() {
        hotkey_store.with_value(|callback| {
            let _ = window
                .add_event_listener_with_callback("keydown", callback.as_ref().unchecked_ref());
        });
    }
    on_cleanup(move || {
        if let Some(window) = web_sys::window() {
            hotkey_store.with_value(|callback| {
                let _ = window.remove_event_listener_with_callback(
                    "keydown",
                    callback.as_ref().unchecked_ref(),
                );
            });
        }
    });
    #[cfg(target_arch = "wasm32")]
    on_cleanup(move || {
        if was_open.get_untracked() {
            remove_overlay(overlay_id);
            release_scroll_lock();
            restore_modal_background(overlay_id);
            if let Some(previous) = previous_focus.get_untracked() {
                let _ = previous
                    .dyn_into::<HtmlElement>()
                    .ok()
                    .map(|element| element.focus());
            }
        }
    });

    let popup_close_store = StoredValue::new_local(Closure::<dyn FnMut(&web_sys::Event)>::new(
        move |event: &web_sys::Event| {
            if !filter_open.get_untracked() {
                return;
            }
            let Some(target) = event.target() else {
                return;
            };
            let Ok(element) = target.dyn_into::<web_sys::Element>() else {
                return;
            };
            let inside_popup = element
                .closest("#command-menu-filter-popup")
                .map(|found| found.is_some())
                .unwrap_or(false);
            let inside_anchor = element
                .closest("button[aria-label=\"Filter by object type\"]")
                .map(|found| found.is_some())
                .unwrap_or(false);
            if !inside_popup && !inside_anchor {
                filter_open.set(false);
            }
        },
    ));
    if let Some(document) = window.as_ref().and_then(|window| window.document()) {
        popup_close_store.with_value(|callback| {
            let _ = document
                .add_event_listener_with_callback("mousedown", callback.as_ref().unchecked_ref());
        });
    }
    on_cleanup(move || {
        if let Some(document) = web_sys::window().and_then(|window| window.document()) {
            popup_close_store.with_value(|callback| {
                let _ = document.remove_event_listener_with_callback(
                    "mousedown",
                    callback.as_ref().unchecked_ref(),
                );
            });
        }
    });
    Effect::new(move |_| {
        if filter_open.get() {
            crate::app::spawn_scoped(async move {
                TimeoutFuture::new(0).await;
                if filter_open.get_untracked() {
                    if let Some(input) = filter_search_ref.get() {
                        let _ = input.focus();
                    }
                }
            });
        }
    });

    Effect::new(move |_| {
        let is_open = open.get();
        #[cfg(target_arch = "wasm32")]
        {
            if is_open {
                mounted.set(true);
                if !was_motion_open.get_untracked() {
                    entered.set(false);
                }
            } else {
                entered.set(false);
                if was_motion_open.get_untracked() {
                    crate::app::spawn_scoped(async move {
                        TimeoutFuture::new(300).await;
                        if !open.get_untracked() {
                            mounted.set(false);
                        }
                    });
                }
            }
            was_motion_open.set(is_open);
            if is_open && !was_open.get_untracked() {
                previous_focus.set(
                    web_sys::window()
                        .and_then(|window| window.document())
                        .and_then(|document| document.active_element()),
                );
                push_overlay(overlay_id);
                acquire_scroll_lock();
            }
            if !is_open && was_open.get_untracked() {
                remove_overlay(overlay_id);
                release_scroll_lock();
                restore_modal_background(overlay_id);
                if let Some(previous) = previous_focus.get_untracked() {
                    let _ = previous
                        .dyn_into::<HtmlElement>()
                        .ok()
                        .map(|element| element.focus());
                }
            }
            was_open.set(is_open);
        }
        if is_open {
            leptos::prelude::request_animation_frame(move || {
                if open.get_untracked() && command_menu_is_top(overlay_id) {
                    entered.set(true);
                    #[cfg(target_arch = "wasm32")]
                    if let Some(panel) = panel_ref.get() {
                        hide_modal_background(overlay_id, panel.as_ref());
                    }
                    if let Some(input) = input_ref.get() {
                        let _ = input.focus();
                    }
                }
            });
        }
    });

    let auth_for_metadata = auth.clone();
    Effect::new(move |_| {
        let _ = metadata_cache.revision.get();
        metadata_generation.update(|generation| *generation += 1);
        let generation = metadata_generation.get_untracked();
        objects.set(Vec::new());
        metadata_items.set(Vec::new());
        metadata_error.set(None);
        let Some(token) = auth_for_metadata.token.get() else {
            return;
        };
        let metadata_cache = metadata_cache.clone();
        crate::app::spawn_scoped(async move {
            let result = metadata_cache.load(&token).await;
            if metadata_generation.get_untracked() != generation {
                return;
            }
            match result {
                Ok(metadata) => objects.set(metadata.objects),
                Err(message) => metadata_error.set(Some(message)),
            }
            match load_command_menu_items(&token).await {
                Ok(items) => metadata_items.set(items),
                Err(message) => metadata_error.set(Some(message)),
            }
        });
    });

    let auth_for_search = auth.clone();
    let objects_for_search = objects;
    Effect::new(move |_| {
        let is_open = open.get();
        let current_query = query.get();
        let selected_filter = filter_object.get();
        search_revision.update(|revision| *revision += 1);
        let revision = search_revision.get_untracked();
        if !is_open {
            record_results.set(Vec::new());
            searching.set(false);
            search_error.set(None);
            return;
        }
        let current_query = current_query.trim().to_string();
        selected_index.set(0);
        let Some(token) = auth_for_search.token.get_untracked() else {
            record_results.set(Vec::new());
            searching.set(false);
            return;
        };
        let base_url = server_url();
        searching.set(true);
        search_error.set(None);
        crate::app::spawn_scoped(async move {
            TimeoutFuture::new(300).await;
            if !open.get_untracked()
                || query.get_untracked().trim() != current_query.as_str()
                || search_revision.get_untracked() != revision
            {
                return;
            }
            let included = selected_filter
                .clone()
                .map(|singular| vec![singular])
                .unwrap_or_else(|| {
                    searchable_objects(&objects_for_search.get_untracked())
                        .into_iter()
                        .map(|object| object.name_singular)
                        .collect()
                });
            let result = load_search_records(
                &base_url,
                &token,
                SearchQueryArgs {
                    search_input: current_query.clone(),
                    limit: MAX_SEARCH_RESULTS,
                    after: None,
                    included_object_name_singulars: Some(included),
                    excluded_object_name_singulars: None,
                    filter: Some(Value::Object(Map::new())),
                },
            )
            .await
            .map(|connection| {
                connection
                    .edges
                    .into_iter()
                    .filter_map(|edge| record_menu_item(edge.node))
                    .collect::<Vec<_>>()
            })
            .map_err(|error| error.to_string());
            if search_revision.get_untracked() != revision
                || !open.get_untracked()
                || query.get_untracked().trim() != current_query.as_str()
            {
                return;
            }
            match result {
                Ok(results) => {
                    record_results.set(results);
                    searching.set(false);
                }
                Err(message) => {
                    record_results.set(Vec::new());
                    searching.set(false);
                    search_error.set(Some(message));
                }
            }
        });
    });

    let items = Memo::new(move |_| {
        let context = context_for_path(&location.pathname.get(), &objects.get());
        let evaluation_context = command_menu_evaluation_context(&context, &objects.get(), &access);
        let mut items = record_results.get();
        items.extend(command_items(
            &query.get().to_lowercase(),
            &objects.get(),
            &metadata_items.get(),
            &context,
            &evaluation_context,
        ));
        items
    });
    let sections = Memo::new(move |_| section_items(items.get()));
    let filter_options = Memo::new(move |_| {
        let needle = filter_search.get().to_lowercase();
        object_filter_options(&objects.get(), filter_show_hidden.get())
            .into_iter()
            .filter(|object| object.label_plural.to_lowercase().contains(&needle))
            .map(|object| {
                (
                    object.name_singular.clone(),
                    object.label_plural.clone(),
                    object_filter_icon(&object),
                )
            })
            .collect::<Vec<_>>()
    });

    Effect::new(move |_| {
        let count = items.get().len();
        if selected_index.get_untracked() >= count {
            selected_index.set(count.saturating_sub(1));
        }
    });

    let run_selected = move || {
        let selected = selected_index.get_untracked();
        if let Some(item) = items.get().get(selected).cloned() {
            open.set(false);
            navigate.with_value(|navigate| navigate(&item.href, Default::default()));
        }
    };

    view! {
        <Portal>
            <Show when=move || mounted.get() fallback=|| view! { <span /> }>
            <div class="command-menu-backdrop" data-state=move || if open.get() { "open" } else { "closed" } on:click=move |_| open.set(false)>
                <aside node_ref=panel_ref class="command-menu-panel" data-state=move || if open.get() { "open" } else { "closed" } data-starting-style=move || (open.get() && !entered.get()).then_some("") data-ending-style=move || (!open.get() && mounted.get()).then_some("") inert=move || (!open.get()).then_some("") data-testid="command-menu" data-click-outside-id="command-menu" on:click=|event| event.stop_propagation() on:keydown=move |event| {
                    if let Some(panel) = panel_ref.get() {
                        trap_command_menu_tab(&event, panel.as_ref());
                    }
                }>
                    <header class="command-menu-search">
                        <input
                            node_ref=input_ref
                            class="command-menu-input"
                            type="text"
                            data-testid="side-panel-focus"
                            placeholder="Type anything..."
                            aria-label="Search"
                            bind:value=query
                            on:keydown=move |event| match keyboard_key(&event).as_str() {
                                "ArrowDown" => {
                                    event.prevent_default();
                                    let count = items.get().len();
                                    selected_index.update(|index| *index = if count == 0 { 0 } else { (*index + 1) % count });
                                }
                                "ArrowUp" => {
                                    event.prevent_default();
                                    let count = items.get().len();
                                    selected_index.update(|index| *index = if count == 0 { 0 } else { (*index + count - 1) % count });
                                }
                                "Enter" => {
                                    event.prevent_default();
                                    run_selected();
                                }
                                "Escape" => {
                                    event.prevent_default();
                                    event.stop_propagation();
                                    if filter_open.get_untracked() {
                                        filter_open.set(false);
                                    } else if query.get_untracked().is_empty() {
                                        open.set(false);
                                    } else {
                                        query.set(String::new());
                                    }
                                }
                                _ => {}
                            }
                        />
                        <button
                            type="button"
                            class="command-menu-filter"
                            aria-label="Filter by object type"
                            aria-haspopup="dialog"
                            aria-expanded=move || if filter_open.get() { "true" } else { "false" }
                            on:click=move |_| filter_open.update(|filter_open| *filter_open = !*filter_open)
                        >
                            <IconFilter size=16 />
                        </button>
                        <button class="app-icon-button command-menu-close" aria-label="Close side panel" on:click=move |_| open.set(false)>
                            <IconX size=16 />
                        </button>
                        {move || if filter_open.get() {
                            view! {
                                <div class="command-menu-filter-popup" role="dialog" aria-label="Object" id="command-menu-filter-popup">
                                    <div class="command-menu-filter-header">"Object"</div>
                                    <div class="command-menu-filter-search-container">
                                        <input
                                            class="command-menu-filter-search"
                                            type="search"
                                            placeholder="Search"
                                            aria-label="Search"
                                            node_ref=filter_search_ref
                                            bind:value=filter_search
                                        />
                                    </div>
                                    <div class="command-menu-filter-separator" role="separator" aria-orientation="horizontal"></div>
                                    <div class="command-menu-filter-section" role="group">
                                        {move || if ALL_OBJECTS_LABEL.to_lowercase().contains(&filter_search.get().to_lowercase()) {
                                            view! {
                                                <button
                                                    type="button"
                                                    class="command-menu-filter-option"
                                                    data-selected=move || filter_object.get().is_none().then_some("")
                                                    on:click=move |_| {
                                                        filter_object.set(None);
                                                        filter_open.set(false);
                                                    }
                                                >
                                                    <span class="command-menu-filter-tile">
                                                        <span class="command-menu-dynamic-icon" inner_html=all_objects_icon()></span>
                                                    </span>
                                                    <span class="command-menu-filter-label">{ALL_OBJECTS_LABEL}</span>
                                                    {move || if filter_object.get().is_none() {
                                                        view! { <span class="command-menu-filter-check" inner_html=check_icon()></span> }.into_any()
                                                    } else {
                                                        view! { <span /> }.into_any()
                                                    }}
                                                </button>
                                            }.into_any()
                                        } else {
                                            view! { <span /> }.into_any()
                                        }}
                                        <For
                                            each=move || filter_options.get()
                                            key=|(singular, _, _)| singular.clone()
                                            let((singular, label, icon))
                                        >
                                            {
                                                let selected_value = singular.clone();
                                                let check_value = singular.clone();
                                                let click_value = singular;
                                                view! {
                                                    <button
                                                        type="button"
                                                        class="command-menu-filter-option"
                                                        data-selected=move || (filter_object.get().as_deref() == Some(selected_value.as_str())).then_some("")
                                                        on:click=move |_| {
                                                            filter_object.set(Some(click_value.clone()));
                                                            filter_open.set(false);
                                                        }
                                                    >
                                                        <span class="command-menu-dynamic-icon" inner_html=icon></span>
                                                        <span class="command-menu-filter-label">{label}</span>
                                                        {move || if filter_object.get().as_deref() == Some(check_value.as_str()) {
                                                            view! { <span class="command-menu-filter-check" inner_html=check_icon()></span> }.into_any()
                                                        } else {
                                                            view! { <span /> }.into_any()
                                                        }}
                                                    </button>
                                                }
                                            }
                                        </For>
                                    </div>
                                    <div class="command-menu-filter-separator" role="separator" aria-orientation="horizontal"></div>
                                    <div class="command-menu-filter-section">
                                        <label class="command-menu-filter-row">
                                            <span class="command-menu-dynamic-icon" inner_html=show_hidden_icon()></span>
                                            <span class="command-menu-filter-row-label">"Show hidden objects"</span>
                                            <button
                                                class="command-menu-filter-switch"
                                                type="button"
                                                role="switch"
                                                aria-label="Show hidden objects"
                                                aria-checked=move || filter_show_hidden.get().to_string()
                                                on:click=move |_| filter_show_hidden.update(|shown| *shown = !*shown)
                                            >
                                                <span class="command-menu-filter-switch-thumb" aria-hidden="true"></span>
                                            </button>
                                        </label>
                                    </div>
                                </div>
                            }
                            .into_any()
                        } else {
                            view! { <span /> }.into_any()
                        }}
                    </header>
                    <div class="command-menu-content">
                        {move || if searching.get() {
                            view! { <div class="command-menu-status" role="status" aria-live="polite">"Searching records..."</div> }.into_any()
                        } else if let Some(message) = search_error.get() {
                            view! { <div class="record-error" role="alert">{message}</div> }.into_any()
                        } else if let Some(message) = metadata_error.get() {
                            view! { <div class="command-menu-status" role="status">{"Some commands are unavailable: "}{message}</div> }.into_any()
                        } else {
                            view! { <span /> }.into_any()
                        }}
                        <div id="command-menu-results">
                            <For each=move || sections.get() key=|section| section.label let(section)>
                                <div class="command-menu-section">
                                    <div class="command-menu-section-label">{section.label}</div>
                                    <For each=move || section.items.clone() key=|(_, item)| item.id.clone() let((index, item))>
                                        {
                                            let href = item.href.clone();
                                            let image_url = item.image_url.clone();
                                            let icon = item.icon.clone();
                                            let hotkey = item.hotkey.clone();
                                            let record_object = item.record_object.clone();
                                            let record_id = item.record_id.clone();
                                            let avatar_name = item.title.clone();
                                            let is_record = item.is_record();
                                            let visual = if is_record {
                                                view! {
                                                    <Avatar
                                                        name=avatar_name
                                                        color_seed=record_id
                                                        size=AvatarSize::Md
                                                        shape=avatar_shape_for_object(&record_object)
                                                    />
                                                }
                                                .into_any()
                                            } else if let Some(url) = image_url.as_ref().filter(|url| !url.is_empty()) {
                                                view! { <img class="command-menu-item-avatar" src=url.clone() alt="" /> }.into_any()
                                            } else {
                                                let svg = icon_def(&icon)
                                                    .or_else(|| icon_def("file"))
                                                    .map(|def| render_icon(def, 16, IconStroke::Sm, "currentColor"))
                                                    .unwrap_or_default();
                                                view! { <span class="command-menu-dynamic-icon" inner_html=svg></span> }.into_any()
                                            };
                                            view! {
                                                <button
                                                    type="button"
                                                    id=item.id.clone()
                                                    class=move || if selected_index.get() == index { "command-menu-item selected" } else { "command-menu-item" }
                                                    on:click=move |_| {
                                                        open.set(false);
                                                        navigate.with_value(|navigate| navigate(&href, Default::default()));
                                                    }
                                                >
                                                    <span class="command-menu-item-start">{visual}</span>
                                                    <span class="command-menu-item-label">
                                                        <span class="command-menu-item-text">{item.title}</span>
                                                        <span class="command-menu-item-description">{item.subtitle}</span>
                                                    </span>
                                                    {move || hotkey.as_ref().map(|hotkey| view! {
                                                        <kbd class="command-menu-item-hotkey">{hotkey.clone()}</kbd>
                                                    })}
                                                </button>
                                            }
                                        }
                                    </For>
                                </div>
                            </For>
                            {move || if items.get().is_empty() && !searching.get() {
                                view! { <div class="command-menu-empty">"No results found"</div> }.into_any()
                            } else {
                                view! { <span /> }.into_any()
                            }}
                        </div>
                    </div>

                </aside>
            </div>
            </Show>
        </Portal>
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use front_core::metadata_store::CommandMenuAvailabilityType;
    use serde_json::json;

    fn object(name: &str, plural: &str, creatable: bool) -> ObjectMetadata {
        serde_json::from_value(json!({
            "id": format!("{name}-id"),
            "nameSingular": name,
            "namePlural": plural,
            "labelSingular": format!("{name} record"),
            "labelPlural": plural,
            "icon": "file",
            "isActive": true,
            "isSystem": false,
            "isRemote": false,
            "isUICreatable": creatable,
            "fieldsList": []
        }))
        .unwrap()
    }

    #[test]
    fn command_filter_matches_metadata_titles_subtitles_and_routes() {
        let objects = vec![object("company", "companies", true)];
        let context = context_for_path("/objects/companies", &objects);
        let items = command_items("company", &objects, &[], &context, &json!({}));
        assert!(items.iter().any(|item| item.title == "companies"));
        assert!(items.iter().any(|item| item.title == "New company record"));
        assert!(
            command_items("settings", &objects, &[], &context, &json!({}))
                .iter()
                .any(|item| item.href == "/settings/profile")
        );
    }

    #[test]
    fn route_context_distinguishes_index_record_and_settings_pages() {
        let objects = vec![object("person", "people", true)];
        let index = context_for_path("/objects/people?view=table", &objects);
        assert_eq!(index.page_type, CommandMenuPageType::Index);
        assert_eq!(index.core_object_name.as_deref(), Some("person"));
        assert!(index.selected_record_ids.is_empty());
        let record = context_for_path("/object/person/person-1", &objects);
        assert_eq!(record.page_type, CommandMenuPageType::Record);
        assert_eq!(record.selected_record_ids, ["person-1"]);
        assert_eq!(
            context_for_path("/settings/profile", &objects).page_type,
            CommandMenuPageType::Settings
        );
        assert!(context_for_path("/objects/people/person-1", &objects).is_in_side_panel);
        assert!(!context_for_path("/objects/people", &objects).is_in_side_panel);
    }

    #[test]
    fn contextual_commands_require_matching_object_and_selection() {
        let objects = vec![object("person", "people", true)];
        let item = CommandMenuItem {
            id: "create".to_string(),
            label: "Create person".to_string(),
            engine_component_key: "CREATE_NEW_RECORD".to_string(),
            availability_type: CommandMenuAvailabilityType::GlobalObjectContext,
            availability_object_metadata_id: Some("person-id".to_string()),
            is_active: true,
            position: 1.0,
            ..Default::default()
        };
        let person = context_for_path("/objects/people", &objects);
        let company = CommandMenuContext {
            object_metadata_id: Some("company-id".to_string()),
            page_type: CommandMenuPageType::Index,
            ..Default::default()
        };
        assert!(command_items(
            "",
            &objects,
            std::slice::from_ref(&item),
            &person,
            &json!({})
        )
        .iter()
        .any(|item| item.id == "metadata:create"));
        assert!(!command_items("", &objects, &[item], &company, &json!({}))
            .iter()
            .any(|item| item.id == "metadata:create"));
    }

    #[test]
    fn engine_navigation_commands_resolve_their_route_from_object_metadata() {
        let objects = vec![
            object("person", "people", true),
            object("company", "companies", true),
            object("opportunity", "opportunities", true),
            object("note", "notes", true),
            object("task", "tasks", true),
            object("dashboard", "dashboards", true),
        ];
        let context = context_for_path("/objects/people", &objects);
        let item = |key: &str| CommandMenuItem {
            id: key.to_string(),
            label: key.to_string(),
            engine_component_key: key.to_string(),
            is_active: true,
            ..Default::default()
        };
        for (key, href) in [
            ("GO_TO_PEOPLE", "/objects/people"),
            ("GO_TO_COMPANIES", "/objects/companies"),
            ("GO_TO_OPPORTUNITIES", "/objects/opportunities"),
            ("GO_TO_NOTES", "/objects/notes"),
            ("GO_TO_TASKS", "/objects/tasks"),
            ("GO_TO_DASHBOARDS", "/objects/dashboards"),
        ] {
            assert_eq!(
                metadata_command_route(&item(key), &objects, &context).as_deref(),
                Some(href),
                "{key}"
            );
        }
        let objects_without_dashboards = vec![
            object("person", "people", true),
            object("task", "tasks", true),
        ];
        assert_eq!(
            metadata_command_route(
                &item("GO_TO_DASHBOARDS"),
                &objects_without_dashboards,
                &context
            ),
            None
        );
    }

    #[test]
    fn conditional_commands_fail_closed_and_follow_the_evaluation_context() {
        let objects = vec![object("person", "people", true)];
        let context = context_for_path("/objects/people", &objects);
        let mut item = CommandMenuItem {
            id: "conditional".to_string(),
            label: "Conditional navigation".to_string(),
            engine_component_key: "NAVIGATION".to_string(),
            payload: Some(json!({"path": "/objects/people"})),
            conditional_availability_expression: Some(
                "permissionFlags.DATA_MODEL == true && numberOfSelectedRecords == 0".to_string(),
            ),
            is_active: true,
            ..Default::default()
        };
        let denied =
            json!({"permissionFlags": {"DATA_MODEL": false}, "numberOfSelectedRecords": 0});
        let allowed =
            json!({"permissionFlags": {"DATA_MODEL": true}, "numberOfSelectedRecords": 0});
        assert!(
            !command_items("", &objects, std::slice::from_ref(&item), &context, &denied)
                .iter()
                .any(|item| item.id == "metadata:conditional")
        );
        assert!(command_items(
            "",
            &objects,
            std::slice::from_ref(&item),
            &context,
            &allowed
        )
        .iter()
        .any(|item| item.id == "metadata:conditional"));
        item.conditional_availability_expression =
            Some("permissionFlags.DATA_MODEL ==".to_string());
        assert!(!command_items(
            "",
            &objects,
            std::slice::from_ref(&item),
            &context,
            &allowed
        )
        .iter()
        .any(|item| item.id == "metadata:conditional"));
    }

    #[test]
    fn navigation_commands_reject_external_paths_and_unsupported_engines() {
        let objects = vec![object("person", "people", true)];
        let context = context_for_path("/objects/people", &objects);
        let external = CommandMenuItem {
            id: "external".to_string(),
            label: "External".to_string(),
            engine_component_key: "NAVIGATION".to_string(),
            payload: Some(json!({"path": "//example.com"})),
            is_active: true,
            ..Default::default()
        };
        let workflow = CommandMenuItem {
            id: "workflow".to_string(),
            label: "Run workflow".to_string(),
            engine_component_key: "TRIGGER_WORKFLOW_VERSION".to_string(),
            is_active: true,
            ..Default::default()
        };
        assert!(
            !command_items("", &objects, &[external, workflow], &context, &json!({}))
                .iter()
                .any(|item| item.id.starts_with("metadata:"))
        );
        assert!(safe_navigation_path("/objects/people?view=table").is_some());
        assert!(safe_navigation_path("/\\example.com").is_none());
        assert!(safe_navigation_path("/objects/people\nInjected").is_none());
    }

    #[test]
    fn command_hotkeys_match_modifiers_and_key_case() {
        assert!(hotkey_matches("K", false, true, false, false, "mod+k"));
        assert!(hotkey_matches("k", true, false, false, false, "mod+k"));
        assert!(hotkey_matches(
            "k",
            true,
            false,
            true,
            true,
            "ctrl+alt+shift+k"
        ));
        assert!(!hotkey_matches("k", false, true, false, true, "mod+k"));
        assert!(!hotkey_matches("k", true, false, false, false, "meta+k"));
        assert!(!hotkey_matches("k", false, false, false, false, "mod"));
    }

    #[test]
    fn search_record_maps_to_the_upstream_object_route() {
        let item = record_menu_item(SearchRecord {
            record_id: String::from("company-1"),
            object_name_singular: String::from("company"),
            object_label_singular: String::from("Company"),
            label: String::from("Visible Company A"),
            image_url: None,
            ts_rank_cd: 0.1,
            ts_rank: 0.06079271,
        })
        .expect("record menu item");

        assert_eq!(item.id, "record:company:company-1");
        assert_eq!(item.title, "Visible Company A");
        assert_eq!(item.subtitle, "Company");
        assert_eq!(item.href, "/object/company/company-1");
        assert_eq!(item.icon, "building-skyscraper");
        assert_eq!(item.section, "Results");
        assert_eq!(item.record_object, "company");
        assert_eq!(item.record_id, "company-1");
        assert!(item.is_record());
    }

    #[test]
    fn command_items_are_not_records_and_render_no_avatar() {
        let objects = vec![object("company", "companies", true)];
        let context = context_for_path("/objects/companies", &objects);
        let items = command_items("company", &objects, &[], &context, &json!({}));
        assert!(!items.is_empty());
        assert!(items.iter().all(|item| !item.is_record()));
        assert!(items.iter().all(|item| item.record_object.is_empty()));
        assert!(items.iter().all(|item| item.section != "Results"));
    }

    #[test]
    fn results_section_leads_the_menu_sections() {
        let record = record_menu_item(SearchRecord {
            record_id: String::from("company-1"),
            object_name_singular: String::from("company"),
            object_label_singular: String::from("Company"),
            label: String::from("Acme Corp"),
            image_url: None,
            ts_rank_cd: 0.1,
            ts_rank: 0.06,
        })
        .expect("record menu item");
        let objects = vec![object("company", "companies", true)];
        let context = context_for_path("/objects/companies", &objects);
        let mut items = vec![record];
        items.extend(command_items("", &objects, &[], &context, &json!({})));

        let sections = section_items(items);
        assert_eq!(
            sections.first().map(|section| section.label),
            Some("Results")
        );
    }

    #[test]
    fn record_avatars_use_the_upstream_person_and_workspace_member_circles() {
        assert!(matches!(
            avatar_shape_for_object("person"),
            AvatarShape::Circle
        ));
        assert!(matches!(
            avatar_shape_for_object("workspaceMember"),
            AvatarShape::Circle
        ));
        assert!(matches!(
            avatar_shape_for_object("company"),
            AvatarShape::Square
        ));
        assert!(matches!(
            avatar_shape_for_object("note"),
            AvatarShape::Square
        ));
    }

    #[test]
    fn object_filter_options_reveal_hidden_only_on_demand() {
        let with_flags = |name: &str, label: &str, searchable: bool| {
            serde_json::from_value::<ObjectMetadata>(json!({
                "id": format!("{name}-id"),
                "nameSingular": name,
                "namePlural": format!("{name}s"),
                "labelSingular": label,
                "labelPlural": format!("{label}s"),
                "icon": "file",
                "isActive": true,
                "isSystem": false,
                "isRemote": false,
                "isSearchable": searchable,
                "isUICreatable": false,
                "fieldsList": []
            }))
            .unwrap()
        };
        let objects = vec![
            with_flags("company", "Company", true),
            with_flags("note", "Note", false),
            with_flags("message", "Message", true),
        ];

        let visible = object_filter_options(&objects, false);
        assert_eq!(
            visible
                .iter()
                .map(|object| object.name_singular.as_str())
                .collect::<Vec<_>>(),
            vec!["company"]
        );
        let shown = object_filter_options(&objects, true);
        assert_eq!(
            shown
                .iter()
                .map(|object| object.name_singular.as_str())
                .collect::<Vec<_>>(),
            vec!["company", "note"]
        );
    }

    #[test]
    fn searchable_objects_follow_metadata_and_sort_by_plural_label() {
        let searchable = |name: &str, plural: &str, searchable: bool, system: bool| {
            serde_json::from_value::<ObjectMetadata>(json!({
                "id": format!("{name}-id"),
                "nameSingular": name,
                "namePlural": plural,
                "labelSingular": name,
                "labelPlural": plural,
                "icon": "file",
                "isActive": true,
                "isSystem": system,
                "isRemote": false,
                "isSearchable": searchable,
                "isUICreatable": false,
                "fieldsList": []
            }))
            .unwrap()
        };
        let objects = vec![
            searchable("task", "tasks", true, false),
            searchable("person", "people", true, false),
            searchable("company", "companies", true, false),
            searchable("workflow", "workflows", false, false),
            searchable("view", "views", true, true),
        ];

        let picked = searchable_objects(&objects);
        assert_eq!(
            picked
                .iter()
                .map(|object| object.label_plural.clone())
                .collect::<Vec<_>>(),
            vec!["companies", "people", "tasks"]
        );
        assert_eq!(
            picked
                .iter()
                .map(|object| object.name_singular.clone())
                .collect::<Vec<_>>(),
            vec!["company", "person", "task"]
        );
    }

    #[test]
    fn the_registered_chords_are_the_combos_the_reference_registers() {
        let chords = CommandMenuChords::new();
        let none = Modifiers::NONE;
        let ctrl = Modifiers {
            ctrl: true,
            ..Modifiers::NONE
        };
        let meta = Modifiers {
            meta: true,
            ..Modifiers::NONE
        };
        assert_eq!(chords.classify("/", &none), CommandMenuChord::Search);
        assert_eq!(chords.classify("@", &none), CommandMenuChord::AskAi);
        assert_eq!(chords.classify("k", &ctrl), CommandMenuChord::Toggle);
        assert_eq!(chords.classify("K", &meta), CommandMenuChord::Toggle);
        assert_eq!(chords.classify("Escape", &none), CommandMenuChord::Close);
        assert_eq!(
            chords.classify("Backspace", &none),
            CommandMenuChord::GoBack
        );
        assert_eq!(chords.classify("x", &none), CommandMenuChord::Other);
        // `/` and `@` carry no modifier on the reference, so a modified press is not that chord.
        assert_eq!(chords.classify("/", &meta), CommandMenuChord::Other);
        assert_eq!(chords.classify("k", &none), CommandMenuChord::Other);
    }

    #[test]
    fn the_slash_and_at_legs_open_the_two_surfaces_the_reference_registers() {
        assert_eq!(
            command_menu_key(CommandMenuChord::Search, false, true, false, true, false),
            CommandMenuKey::OpenSearch
        );
        assert_eq!(
            command_menu_key(CommandMenuChord::AskAi, false, true, false, true, false),
            CommandMenuKey::OpenAskAi
        );
        assert_eq!(
            command_menu_key(CommandMenuChord::AskAi, false, true, false, true, true),
            CommandMenuKey::Ignored
        );
        assert_eq!(
            command_menu_key(CommandMenuChord::Search, true, true, false, true, false),
            CommandMenuKey::Ignored
        );
        assert_eq!(ASK_AI_ROUTE, "/chat");
    }

    #[test]
    fn the_registered_chords_answer_to_the_keys_the_reference_names() {
        // The leg above pins the decision table; this one pins the TEXT, so a chord registered under
        // another key (the reference's `@` written as `?`) is caught here rather than silently moving.
        let chords = CommandMenuChords::new();
        let none = Modifiers::NONE;
        let ctrl = Modifiers {
            ctrl: true,
            ..Modifiers::NONE
        };
        let meta = Modifiers {
            meta: true,
            ..Modifiers::NONE
        };
        assert_eq!(chords.classify("/", &none), CommandMenuChord::Search);
        assert_eq!(chords.classify("@", &none), CommandMenuChord::AskAi);
        assert_eq!(
            chords.classify("Backspace", &none),
            CommandMenuChord::GoBack
        );
        assert_eq!(chords.classify("Escape", &none), CommandMenuChord::Close);
        assert_eq!(chords.classify("k", &ctrl), CommandMenuChord::Toggle);
        assert_eq!(chords.classify("K", &meta), CommandMenuChord::Toggle);
        assert_eq!(chords.classify("?", &none), CommandMenuChord::Other);
        assert_eq!(chords.classify("Backspace", &ctrl), CommandMenuChord::Other);
    }

    #[test]
    fn the_toggle_chord_applies_from_either_menu_state() {
        assert_eq!(
            command_menu_key(CommandMenuChord::Toggle, false, true, false, true, false),
            CommandMenuKey::Toggle
        );
        assert_eq!(
            command_menu_key(CommandMenuChord::Toggle, true, true, false, false, true),
            CommandMenuKey::Toggle
        );
    }

    #[test]
    fn backspace_walks_out_of_the_menu_only_when_the_query_is_empty() {
        // The reference's side-panel help row teaches "Go back when search is empty" on the
        // Backspace glyph, so the key ends the search only with nothing typed.
        assert_eq!(
            command_menu_key(CommandMenuChord::GoBack, true, true, false, true, true),
            CommandMenuKey::CloseMenu
        );
        assert_eq!(
            command_menu_key(CommandMenuChord::GoBack, true, true, false, false, true),
            CommandMenuKey::Ignored
        );
        assert_eq!(
            command_menu_key(CommandMenuChord::GoBack, true, true, true, true, true),
            CommandMenuKey::Ignored
        );
        assert_eq!(
            command_menu_key(CommandMenuChord::GoBack, false, true, false, true, false),
            CommandMenuKey::Ignored
        );
    }

    #[test]
    fn the_escape_leg_still_walks_filter_then_query_then_menu() {
        assert_eq!(
            command_menu_key(CommandMenuChord::Close, true, true, true, false, true),
            CommandMenuKey::CloseFilter
        );
        assert_eq!(
            command_menu_key(CommandMenuChord::Close, true, true, false, false, true),
            CommandMenuKey::ClearQuery
        );
        assert_eq!(
            command_menu_key(CommandMenuChord::Close, true, true, false, true, true),
            CommandMenuKey::CloseMenu
        );
        assert_eq!(
            command_menu_key(CommandMenuChord::Close, true, false, false, true, true),
            CommandMenuKey::Ignored
        );
    }
}
