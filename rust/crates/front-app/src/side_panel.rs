#[cfg(target_arch = "wasm32")]
use std::cell::RefCell;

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
use front_core::record_fields::show_fields;
use front_ui::components::side_panel::SIDE_PANEL_DEFAULT_WIDTH;
use front_ui::components::side_panel::SIDE_PANEL_MAX_WIDTH;
use front_ui::components::side_panel::SIDE_PANEL_MIN_WIDTH;
use front_ui::icons::IconArrowRight;
use front_ui::icons::IconChevronLeft;
use front_ui::icons::IconExternalLink;
use front_ui::icons::IconX;
use leptos::prelude::*;
use leptos_router::components::A;
use leptos_router::hooks::use_location;
use leptos_router::hooks::use_navigate;
use leptos_router::hooks::use_params_map;
use serde_json::Value;
use wasm_bindgen::JsCast;
use wasm_bindgen::JsValue;
use web_sys::HtmlElement;

use crate::app::AuthState;
use crate::head::PageTitle;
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
    if keyboard_key(event).as_deref() != Some("Tab") {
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
    plural: String,
    id: String,
}

impl PanelEntry {
    fn route(&self) -> String {
        format!("/objects/{}/{}", self.plural, self.id)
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

#[component]
fn RecordDetails(
    record: RwSignal<Option<Value>>,
    object: RwSignal<Option<ObjectMetadata>>,
    view_metadata: RwSignal<Option<RecordViewMetadata>>,
) -> impl IntoView {
    view! {
        {move || {
            let Some(record_value) = record.get() else {
                return view! { <span /> }.into_any();
            };
            let Some(object_value) = object.get() else {
                return view! { <span /> }.into_any();
            };
            let Some(view_metadata_value) = view_metadata.get() else {
                return view! { <span /> }.into_any();
            };
            let fields = show_fields(&object_value, &view_metadata_value)
                .into_iter()
                .filter(|field| field.name != "id")
                .cloned()
                .collect::<Vec<_>>();
            let id = record_value["id"].as_str().unwrap_or_default().to_string();
            let record_value = StoredValue::new(record_value);
            view! {
                <section class="record-side-panel-section">
                    <h3>"Details"</h3>
                    <dl class="record-details">
                        <For each=move || fields.clone() key=|field| field.name.clone() let(field)>
                            <dt>{field_label(&field).to_string()}</dt>
                            <dd>{record_value.with_value(|record| display_record_field(record, &field))}</dd>
                        </For>
                    </dl>
                </section>
                <section class="record-side-panel-section">
                    <h3>"Record"</h3>
                    <dl class="record-details">
                        <dt>"ID"</dt><dd class="record-side-panel-id">{id}</dd>
                    </dl>
                </section>
            }.into_any()
        }}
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
    #[cfg(target_arch = "wasm32")]
    let command_menu_open = expect_context::<RwSignal<bool>>();
    #[cfg(target_arch = "wasm32")]
    {
        let key_handle =
            leptos::leptos_dom::helpers::window_event_listener(leptos::ev::keydown, move |event| {
                if keyboard_key(&event).as_deref() == Some("Escape")
                    && open.get_untracked()
                    && !command_menu_open.get_untracked()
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
                >
                <aside class="record-side-panel" data-state=move || if open.get() { "open" } else { "closed" } inert=move || (!open.get()).then_some("") role="dialog" aria-modal="true" on:click=|event| event.stop_propagation()>
                    <header class="record-side-panel-header">
                        <div>
                            <span class="record-side-panel-eyebrow">"Record details"</span>
                            <h2>{move || record.get().and_then(|record| object.get().map(|object| record_title(&record, &object))).unwrap_or_default()}</h2>
                        </div>
                        <button node_ref=close_ref class="app-icon-button" aria-label="Close record details" on:click=move |_| open.set(false)>
                            <IconX size=18 />
                        </button>
                    </header>
                    <div class="record-side-panel-content">
                        <RecordDetails record=record object=object view_metadata=view_metadata />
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
    let open = Memo::new(move |_| {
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
    let previous_focus = RwSignal::new(None::<web_sys::Element>);
    #[cfg(target_arch = "wasm32")]
    let was_open = RwSignal::new(false);

    let close_panel = Callback::new(move |_| {
        let plural = params.get().get("plural").unwrap_or_default();
        if plural.is_empty() {
            return;
        }
        let search = location.search.get_untracked();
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
        let close_for_key = close_panel.clone();
        let open_for_key = open;
        let key_handle =
            leptos::leptos_dom::helpers::window_event_listener(leptos::ev::keydown, move |event| {
                if keyboard_key(&event).as_deref() == Some("Escape")
                    && open_for_key.get_untracked()
                    && !command_menu_open.get_untracked()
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
        let is_open = open.get();
        #[cfg(target_arch = "wasm32")]
        {
            if is_open && !was_open.get_untracked() {
                previous_focus.set(
                    web_sys::window()
                        .and_then(|window| window.document())
                        .and_then(|document| document.active_element()),
                );
                acquire_panel_background();
            }
            if !is_open && was_open.get_untracked() {
                release_panel_background();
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
            if let Some(button) = close_ref.get() {
                let _ = button.focus();
            }
        }
    });

    Effect::new(move |_| {
        let _ = metadata_cache.revision.get();
        let params = params.get();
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
        let entry = PanelEntry {
            plural: plural.clone(),
            id: id.clone(),
        };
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
                let object = metadata
                    .objects
                    .into_iter()
                    .find(|object| object.name_plural == plural)
                    .ok_or_else(|| format!("Object '{plural}' was not found"))?;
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
    let full_page_href = move || {
        let singular = object
            .get()
            .map(|object| object.name_singular)
            .unwrap_or_default();
        history
            .get()
            .current()
            .cloned()
            .map(|entry| format!("/object/{singular}/{}", entry.id))
            .unwrap_or_default()
    };

    view! {
        <Show when=move || mounted.get() fallback=|| view! { <span /> }>
            <div class="side-panel-backdrop" data-state=move || if open.get() { "open" } else { "closed" } on:click=move |_| close_panel.run(())>
                <div
                    class="record-side-panel-shell routed-record-side-panel-shell"
                    style=move || format!("width: {}px;", if open.get() && entered.get() { width.get() } else { 0.0 })
                    data-state=move || if open.get() { "open" } else { "closed" }
                    data-resizing=move || resize_start.get().is_some().then_some("")
                >
                <aside
                    node_ref=panel_ref
                    class="record-side-panel routed-record-side-panel"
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
                    <div
                        class="side-panel-resizer"
                        role="separator"
                        aria-label="Resize record panel"
                        aria-orientation="vertical"
                        aria-valuemin=MIN_PANEL_WIDTH as i32
                        aria-valuemax=MAX_PANEL_WIDTH as i32
                        aria-valuenow=move || width.get() as i32
                        on:pointerdown=start_resize
                        on:pointermove=resize
                        on:pointerup=stop_resize
                        on:pointercancel=stop_resize
                    ></div>
                    <PageTitle title=move || panel_title() />
                    <header class="record-side-panel-header">
                        <div class="side-panel-navigation">
                            <button class="app-icon-button" aria-label="Previous record" disabled=move || !history.get().can_go_back() on:click=go_back>
                                <IconChevronLeft size=18 />
                            </button>
                            <button class="app-icon-button" aria-label="Next record" disabled=move || !history.get().can_go_forward() on:click=go_forward>
                                <IconArrowRight size=18 />
                            </button>
                            <div>
                                <span class="record-side-panel-eyebrow">{move || object.get().map(|object| object.label_singular).unwrap_or_default()}</span>
                                <h2>{panel_title}</h2>
                            </div>
                        </div>
                        <div class="side-panel-actions">
                            <Show when=move || object.get().is_some() fallback=|| view! { <span /> }>
                                <A attr:class="app-icon-button" href=full_page_href attr:aria-label="Open full record page"><IconExternalLink size=18 /></A>
                            </Show>
                            <button node_ref=close_ref class="app-icon-button" aria-label="Close record details" on:click=move |_| close_panel.run(())>
                                <IconX size=18 />
                            </button>
                        </div>
                    </header>
                    <div class="record-side-panel-content">
                        {move || if loading.get() {
                            view! { <div class="record-loading" role="status">"Loading record..."</div> }.into_any()
                        } else if let Some(message) = error.get() {
                            view! { <div class="record-error" role="alert">{message}</div> }.into_any()
                        } else {
                            view! { <RecordDetails record=record object=object view_metadata=view_metadata /> }.into_any()
                        }}
                    </div>
                </aside>
                </div>
            </div>
        </Show>
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(id: &str) -> PanelEntry {
        PanelEntry {
            plural: String::from("people"),
            id: id.to_string(),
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
    fn panel_routes_keep_plural_and_record_ids() {
        let entry = entry("person-1");
        assert_eq!(entry.route(), "/objects/people/person-1");
    }
}
