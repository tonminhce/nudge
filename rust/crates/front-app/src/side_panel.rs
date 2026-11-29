use front_core::metadata_store::RecordViewMetadata;
use front_core::projection::FieldMetadata;
use front_core::projection::ObjectMetadata;
use front_core::record_fields::field_label;
use front_core::record_fields::show_fields;
use front_ui::icons::IconX;
use leptos::prelude::*;
#[cfg(target_arch = "wasm32")]
use leptos::{ev, leptos_dom::helpers::window_event_listener};
use serde_json::Value;
#[cfg(target_arch = "wasm32")]
use wasm_bindgen::JsValue;

use crate::record_views::display_record_field;

#[component]
pub fn RecordSidePanel(
    record: Value,
    object: ObjectMetadata,
    view_metadata: RecordViewMetadata,
    open: RwSignal<bool>,
) -> impl IntoView {
    let close_ref = NodeRef::<leptos::html::Button>::new();
    #[cfg(target_arch = "wasm32")]
    {
        let key_handle = window_event_listener(ev::keydown, move |event| {
            let key = js_sys::Reflect::get(event.as_ref(), &JsValue::from_str("key"))
                .ok()
                .and_then(|value| value.as_string());
            if key.as_deref() == Some("Escape") && open.get_untracked() {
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

    let label = object.label_singular.clone();
    let title_field = object
        .label_identifier_field()
        .cloned()
        .unwrap_or_else(|| FieldMetadata {
            name: String::from("id"),
            field_type: String::from("UUID"),
            ..Default::default()
        });
    let title = display_record_field(&record, &title_field);
    let title = if title.is_empty() {
        record["id"].as_str().unwrap_or_default().to_string()
    } else {
        title
    };
    let fields = show_fields(&object, &view_metadata)
        .into_iter()
        .filter(|field| field.name != "id")
        .cloned()
        .collect::<Vec<_>>();
    let id = record["id"].as_str().unwrap_or_default().to_string();
    let record = StoredValue::new(record);
    let fields = RwSignal::new(fields);
    let title = RwSignal::new(title);
    let id = RwSignal::new(id);
    let label = RwSignal::new(label);

    view! {
        <Show when=move || open.get() fallback=|| view! { <span /> }>
            <div class="side-panel-backdrop" on:click=move |_| open.set(false)>
                <aside class="record-side-panel" role="dialog" aria-modal="true" aria-label=move || format!("{} details", label.get()) on:click=|event| event.stop_propagation()>
                    <header class="record-side-panel-header">
                        <div>
                            <span class="record-side-panel-eyebrow">"Record details"</span>
                            <h2>{title.get()}</h2>
                        </div>
                        <button node_ref=close_ref class="app-icon-button" aria-label="Close record details" on:click=move |_| open.set(false)>
                            <IconX size=18 />
                        </button>
                    </header>
                    <div class="record-side-panel-content">
                        <section class="record-side-panel-section">
                            <h3>"Details"</h3>
                            <dl class="record-details">
                                <For each=move || fields.get() key=|field| field.name.clone() let(field)>
                                    <dt>{field_label(&field).to_string()}</dt>
                                    <dd>{record.with_value(|record| display_record_field(record, &field))}</dd>
                                </For>
                            </dl>
                        </section>
                        <section class="record-side-panel-section">
                            <h3>"Record"</h3>
                            <dl class="record-details">
                                <dt>"ID"</dt><dd class="record-side-panel-id">{id.get()}</dd>
                            </dl>
                        </section>
                    </div>
                </aside>
            </div>
        </Show>
    }
}
