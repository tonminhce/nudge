use std::collections::HashMap;

use front_core::projection::FieldMetadata;
use front_core::record_fields::create_default_value;
use front_core::record_fields::display_field_value;
use front_core::record_fields::field_label;
use leptos::prelude::*;
use serde_json::Map;
use serde_json::Value;
use wasm_bindgen::JsCast;
use web_sys::Event;
use web_sys::HtmlInputElement;
use web_sys::HtmlSelectElement;

#[cfg(target_arch = "wasm32")]
use crate::file_field::FileFieldEditor;
use crate::file_field::TrackedUpload;

#[component]
pub fn RecordFieldEditor(
    field: FieldMetadata,
    draft: RwSignal<Map<String, Value>>,
    relation_options: HashMap<String, Vec<Value>>,
    pending_uploads: RwSignal<usize>,
    unattached_files: RwSignal<Vec<TrackedUpload>>,
) -> impl IntoView {
    #[cfg(not(target_arch = "wasm32"))]
    let _ = pending_uploads;
    #[cfg(not(target_arch = "wasm32"))]
    let _ = unattached_files;
    match field.field_type.as_str() {
        "TEXT" | "UUID" => view! {
            <TextFieldInput field=field.clone() draft=draft subfield=None input_type="text" label=field_label(&field).to_string() />
        }.into_any(),
        "FULL_NAME" => view! {
            <div class="record-edit-grid">
                <TextFieldInput field=field.clone() draft=draft subfield=Some("firstName") input_type="text" label=String::from("First name") />
                <TextFieldInput field=field.clone() draft=draft subfield=Some("lastName") input_type="text" label=String::from("Last name") />
            </div>
        }.into_any(),
        "EMAILS" => view! {
            <TextFieldInput field=field draft=draft subfield=Some("primaryEmail") input_type="email" label=String::from("Primary email") />
        }.into_any(),
        #[cfg(target_arch = "wasm32")]
        "FILES" => view! {
            <FileFieldEditor field=field draft=draft pending_uploads=pending_uploads unattached_files=unattached_files />
        }.into_any(),
        "LINKS" => view! {
            <div class="record-edit-grid">
                <TextFieldInput field=field.clone() draft=draft subfield=Some("primaryLinkLabel") input_type="text" label=String::from("Link label") />
                <TextFieldInput field=field.clone() draft=draft subfield=Some("primaryLinkUrl") input_type="url" label=String::from("Link URL") />
            </div>
        }.into_any(),
        "PHONES" => view! {
            <TextFieldInput field=field draft=draft subfield=Some("primaryPhoneNumber") input_type="tel" label=String::from("Primary phone number") />
        }.into_any(),
        "ADDRESS" => view! {
            <div class="record-edit-grid">
                <TextFieldInput field=field.clone() draft=draft subfield=Some("addressStreet1") input_type="text" label=String::from("Street 1") />
                <TextFieldInput field=field.clone() draft=draft subfield=Some("addressStreet2") input_type="text" label=String::from("Street 2") />
                <TextFieldInput field=field.clone() draft=draft subfield=Some("addressCity") input_type="text" label=String::from("City") />
                <TextFieldInput field=field.clone() draft=draft subfield=Some("addressState") input_type="text" label=String::from("State") />
                <TextFieldInput field=field.clone() draft=draft subfield=Some("addressCountry") input_type="text" label=String::from("Country") />
                <TextFieldInput field=field.clone() draft=draft subfield=Some("addressPostcode") input_type="text" label=String::from("Postcode") />
                <NumberFieldInput field=field.clone() draft=draft subfield=Some("addressLat") label=String::from("Latitude") step=String::from("any") />
                <NumberFieldInput field=field draft=draft subfield=Some("addressLng") label=String::from("Longitude") step=String::from("any") />
            </div>
        }.into_any(),
        "CURRENCY" => view! {
            <NumberFieldInput field=field draft=draft subfield=Some("amountMicros") label=String::from("Amount (micros)") step=String::from("1") />
        }.into_any(),
        "ACTOR" => view! {
            <TextFieldInput field=field draft=draft subfield=Some("name") input_type="text" label=String::from("Name") />
        }.into_any(),
        "SELECT" => view! {
            <SelectFieldInput field=field draft=draft />
        }.into_any(),
        "BOOLEAN" => {
            let label = field_label(&field).to_string();
            let display_field = field.clone();
            view! {
                <label class="record-field-checkbox">
                    {label}
                    <input type="checkbox" checked=move || current_field_value(&draft.get(), &display_field, None).as_bool().unwrap_or(false) on:change=move |event| {
                        let checked = event.target()
                            .and_then(|target| target.dyn_into::<HtmlInputElement>().ok())
                            .is_some_and(|input| input.checked());
                        set_field_value(&draft, &field, None, Value::Bool(checked));
                    } />
                </label>
            }.into_any()
        },
        "DATE" | "DATE_TIME" => view! {
            <DateFieldInput field=field draft=draft />
        }.into_any(),
        "NUMBER" => view! {
            <NumberFieldInput field=field.clone() draft=draft subfield=None label=field_label(&field).to_string() step=String::from("any") />
        }.into_any(),
        "RELATION" if relation_type(&field) == Some("MANY_TO_ONE") => view! {
            <RelationFieldInput field=field draft=draft relation_options=relation_options />
        }.into_any(),
        _ => view! {
            <JsonFieldInput field=field draft=draft />
        }.into_any(),
    }
}

fn default_field_value(field: &FieldMetadata) -> Value {
    create_default_value(field).unwrap_or(Value::Null)
}

fn current_field_value(
    draft: &Map<String, Value>,
    field: &FieldMetadata,
    subfield: Option<&str>,
) -> Value {
    draft
        .get(&field.name)
        .and_then(|value| subfield.map_or(Some(value), |subfield| value.get(subfield)))
        .cloned()
        .unwrap_or_else(|| {
            subfield
                .and_then(|subfield| default_field_value(field).get(subfield).cloned())
                .unwrap_or_else(|| default_field_value(field))
        })
}

fn set_field_value(
    draft: &RwSignal<Map<String, Value>>,
    field: &FieldMetadata,
    subfield: Option<&str>,
    value: Value,
) {
    draft.update(|draft| {
        if let Some(subfield) = subfield {
            let mut composite = draft
                .get(&field.name)
                .and_then(Value::as_object)
                .cloned()
                .unwrap_or_default();
            composite.insert(subfield.to_string(), value);
            draft.insert(field.name.clone(), Value::Object(composite));
        } else {
            draft.insert(field.name.clone(), value);
        }
    });
}

fn scalar_text(value: &Value) -> String {
    value.as_str().map(str::to_string).unwrap_or_else(|| {
        if value.is_null() {
            String::new()
        } else {
            value.to_string()
        }
    })
}

fn event_input_value(event: &Event) -> String {
    event
        .target()
        .and_then(|target| target.dyn_into::<HtmlInputElement>().ok())
        .map(|input| input.value())
        .unwrap_or_default()
}

#[component]
fn TextFieldInput(
    field: FieldMetadata,
    draft: RwSignal<Map<String, Value>>,
    subfield: Option<&'static str>,
    input_type: &'static str,
    label: String,
) -> impl IntoView {
    let display_field = field.clone();
    view! {
        <label>
            {label}
            <input class="t-input" type=input_type value=move || scalar_text(&current_field_value(&draft.get(), &display_field, subfield)) on:input=move |event| {
                set_field_value(&draft, &field, subfield, Value::String(event_input_value(&event)));
            } />
        </label>
    }
}

fn number_value(value: &str) -> Value {
    if value.is_empty() {
        return Value::Null;
    }
    value.parse::<i64>().map(Value::from).unwrap_or_else(|_| {
        value
            .parse::<f64>()
            .ok()
            .and_then(serde_json::Number::from_f64)
            .map(Value::Number)
            .unwrap_or(Value::Null)
    })
}

#[component]
fn NumberFieldInput(
    field: FieldMetadata,
    draft: RwSignal<Map<String, Value>>,
    subfield: Option<&'static str>,
    label: String,
    step: String,
) -> impl IntoView {
    let display_field = field.clone();
    view! {
        <label>
            {label}
            <input class="t-input" type="number" step=step value=move || scalar_text(&current_field_value(&draft.get(), &display_field, subfield)) on:input=move |event| {
                set_field_value(&draft, &field, subfield, number_value(&event_input_value(&event)));
            } />
        </label>
    }
}

fn select_options(field: &FieldMetadata) -> Vec<(String, String)> {
    field
        .options
        .as_ref()
        .and_then(Value::as_array)
        .map(|options| {
            options
                .iter()
                .filter_map(|option| {
                    let value = option
                        .get("value")
                        .and_then(Value::as_str)
                        .or_else(|| option.as_str())?;
                    let label = option.get("label").and_then(Value::as_str).unwrap_or(value);
                    Some((value.to_string(), label.to_string()))
                })
                .collect()
        })
        .unwrap_or_default()
}

#[component]
fn SelectFieldInput(field: FieldMetadata, draft: RwSignal<Map<String, Value>>) -> impl IntoView {
    let label = field_label(&field).to_string();
    let options = select_options(&field);
    let display_field = RwSignal::new(field.clone());
    view! {
        <label>
            {label}
            <select class="record-sort" on:change=move |event| {
                let value = event.target()
                    .and_then(|target| target.dyn_into::<HtmlSelectElement>().ok())
                    .map(|select| select.value())
                    .unwrap_or_default();
                set_field_value(&draft, &field, None, if value.is_empty() { Value::Null } else { Value::String(value) });
            }>
                <option value="" selected=move || scalar_text(&current_field_value(&draft.get(), &display_field.get(), None)).is_empty()>"None"</option>
                <For each=move || options.clone() key=|(value, _)| value.clone() let((value, label))>
                    <option value=value.clone() selected=move || scalar_text(&current_field_value(&draft.get(), &display_field.get(), None)) == value>{label}</option>
                </For>
            </select>
        </label>
    }
}

fn relation_type(field: &FieldMetadata) -> Option<&str> {
    field
        .relation
        .as_ref()
        .map(|relation| relation.relation_type.as_str())
        .or_else(|| {
            field
                .settings
                .as_ref()
                .and_then(|settings| settings.get("relationType"))
                .and_then(Value::as_str)
        })
}

fn relation_id_field(field: &FieldMetadata) -> String {
    format!("{}Id", field.name)
}

fn current_relation_id(draft: &Map<String, Value>, field: &FieldMetadata) -> String {
    draft
        .get(&relation_id_field(field))
        .or_else(|| {
            draft
                .get(&field.name)
                .and_then(Value::as_object)
                .and_then(|relation| relation.get("id"))
        })
        .map(scalar_text)
        .unwrap_or_default()
}

fn relation_option_label(field: &FieldMetadata, option: &Value) -> String {
    let label = field
        .relation
        .as_ref()
        .and_then(|relation| relation.target_object_metadata.label_identifier_field())
        .map(|label| display_field_value(label, option.get(&label.name).unwrap_or(&Value::Null)))
        .filter(|label| !label.is_empty())
        .unwrap_or_else(|| option["id"].as_str().unwrap_or_default().to_string());
    if label.is_empty() {
        option.to_string()
    } else {
        label
    }
}

fn set_relation_value(
    draft: &RwSignal<Map<String, Value>>,
    field: &FieldMetadata,
    id: String,
    options: &[Value],
) {
    let relation = if id.is_empty() {
        Value::Null
    } else {
        options
            .iter()
            .find(|option| option["id"].as_str() == Some(id.as_str()))
            .cloned()
            .unwrap_or(Value::Null)
    };
    draft.update(|draft| {
        draft.insert(
            relation_id_field(field),
            if id.is_empty() {
                Value::Null
            } else {
                Value::String(id)
            },
        );
        draft.insert(field.name.clone(), relation);
    });
}

#[component]
fn RelationFieldInput(
    field: FieldMetadata,
    draft: RwSignal<Map<String, Value>>,
    relation_options: HashMap<String, Vec<Value>>,
) -> impl IntoView {
    let label = field_label(&field).to_string();
    let empty_label = format!("No {label}");
    let options = RwSignal::new(
        relation_options
            .get(&field.name)
            .cloned()
            .unwrap_or_default(),
    );
    let display_field = RwSignal::new(field.clone());
    view! {
        <label>
            {label}
            <select class="record-sort" on:change=move |event| {
                let value = event.target()
                    .and_then(|target| target.dyn_into::<HtmlSelectElement>().ok())
                    .map(|select| select.value())
                    .unwrap_or_default();
                set_relation_value(&draft, &field, value, &options.get());
            }>
                <option value="" selected=move || current_relation_id(&draft.get(), &display_field.get()).is_empty()>{empty_label.clone()}</option>
                <For each=move || options.get() key=|option| option["id"].as_str().unwrap_or_default().to_string() let(option)>
                    {
                        let id = option["id"].as_str().unwrap_or_default().to_string();
                        let label = relation_option_label(&display_field.get(), &option);
                        view! { <option value=id.clone() selected=move || current_relation_id(&draft.get(), &display_field.get()) == id>{label}</option> }
                    }
                </For>
            </select>
        </label>
    }
}

fn date_input_value(value: &str, date_time: bool) -> String {
    if date_time {
        value.chars().take(16).collect()
    } else {
        value.chars().take(10).collect()
    }
}

fn date_value(value: &str, date_time: bool) -> Value {
    if value.is_empty() {
        return Value::Null;
    }
    if date_time {
        let value = if value.len() == 16 {
            format!("{value}:00.000Z")
        } else if value.ends_with('Z') {
            value.to_string()
        } else {
            format!("{value}Z")
        };
        Value::String(value.to_string())
    } else {
        Value::String(value.to_string())
    }
}

#[component]
fn DateFieldInput(field: FieldMetadata, draft: RwSignal<Map<String, Value>>) -> impl IntoView {
    let date_time = field.field_type == "DATE_TIME";
    let input_type = if date_time { "datetime-local" } else { "date" };
    let label = field_label(&field).to_string();
    let display_field = field.clone();
    view! {
        <label>
            {label}
            <input class="t-input" type=input_type value=move || date_input_value(&scalar_text(&current_field_value(&draft.get(), &display_field, None)), date_time) on:input=move |event| {
                set_field_value(&draft, &field, None, date_value(&event_input_value(&event), date_time));
            } />
        </label>
    }
}

#[component]
fn JsonFieldInput(field: FieldMetadata, draft: RwSignal<Map<String, Value>>) -> impl IntoView {
    let label = field_label(&field).to_string();
    let initial = draft.with(|draft| {
        draft
            .get(&field.name)
            .cloned()
            .unwrap_or_else(|| default_field_value(&field))
    });
    let text = RwSignal::new(initial.to_string());
    Effect::new(move |_| {
        if let Ok(value) = serde_json::from_str::<Value>(&text.get()) {
            set_field_value(&draft, &field, None, value);
        }
    });
    view! {
        <label>
            {label}
            <textarea class="t-input" rows=4 bind:value=text />
        </label>
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use front_core::projection::ObjectMetadata;
    use front_core::projection::RelationMetadata;
    use serde_json::json;

    fn field(field_type: &str) -> FieldMetadata {
        FieldMetadata {
            name: String::from("customField"),
            label: String::from("Custom field"),
            field_type: field_type.to_string(),
            is_active: true,
            ..Default::default()
        }
    }

    #[test]
    fn composite_edits_preserve_other_subfields() {
        let draft = RwSignal::new(Map::from_iter([(
            String::from("customField"),
            json!({"firstName": "Ada", "lastName": "Lovelace"}),
        )]));
        set_field_value(
            &draft,
            &field("FULL_NAME"),
            Some("firstName"),
            json!("Grace"),
        );
        assert_eq!(draft.get_untracked()["customField"]["firstName"], "Grace");
        assert_eq!(draft.get_untracked()["customField"]["lastName"], "Lovelace");
    }

    #[test]
    fn unsupported_json_edits_do_not_invent_a_name_field() {
        let draft = RwSignal::new(Map::new());
        set_field_value(&draft, &field("RAW_JSON"), None, json!({"enabled": true}));
        assert!(draft.get_untracked()["customField"]["enabled"]
            .as_bool()
            .unwrap_or(false));
        assert!(!draft.get_untracked().contains_key("name"));
    }

    #[test]
    fn relation_edits_update_the_join_column_and_expanded_record() {
        let target = ObjectMetadata {
            id: String::from("company"),
            name_singular: String::from("company"),
            name_plural: String::from("companies"),
            label_identifier_field_metadata_id: Some(String::from("title")),
            fields_list: vec![FieldMetadata {
                id: String::from("title"),
                name: String::from("title"),
                label: String::from("Title"),
                field_type: String::from("TEXT"),
                is_active: true,
                ..Default::default()
            }],
            ..Default::default()
        };
        let mut relation = field("RELATION");
        relation.name = String::from("owner");
        relation.relation = Some(RelationMetadata {
            relation_type: String::from("MANY_TO_ONE"),
            target_object_metadata: Box::new(target),
        });
        let options = vec![json!({"id": "person-2", "title": "Grace Hopper"})];
        let draft = RwSignal::new(Map::new());
        set_relation_value(&draft, &relation, String::from("person-2"), &options);
        assert_eq!(draft.get_untracked()["ownerId"], "person-2");
        assert_eq!(draft.get_untracked()["owner"]["title"], "Grace Hopper");
        assert_eq!(
            relation_option_label(&relation, &options[0]),
            "Grace Hopper"
        );
        set_relation_value(&draft, &relation, String::new(), &options);
        assert!(draft.get_untracked()["ownerId"].is_null());
        assert!(draft.get_untracked()["owner"].is_null());
        assert!(!draft.get_untracked().contains_key("name"));
    }
}
