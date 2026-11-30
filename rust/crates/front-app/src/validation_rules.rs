use front_core::client::BrowserGraphQLClient;
use front_core::client::Endpoint;
use front_core::client::GraphQLClient;
use front_core::client::RequestOptions;
use front_core::projection::FieldMetadata;
use front_core::projection::ObjectMetadata;
use leptos::prelude::*;
use leptos_router::components::A;
use leptos_router::hooks::use_navigate;
use serde::Deserialize;
use serde_json::json;
use serde_json::Value;
use wasm_bindgen::JsCast;

use crate::app::server_url;
use crate::app::spawn_scoped;
use crate::app::AuthState;

const VALIDATION_RULES_QUERY: &str = "query ValidationRules($objectMetadataId: UUID!) { validationRules(objectMetadataId: $objectMetadataId) { id objectMetadataId errorFieldMetadataId name description icon expression message isActive } }";
const CREATE_VALIDATION_RULE_MUTATION: &str =
    "mutation CreateValidationRule($input: CreateValidationRuleInput!) { createValidationRule(input: $input) { id } }";
const UPDATE_VALIDATION_RULE_MUTATION: &str =
    "mutation UpdateValidationRule($input: UpdateValidationRuleInput!) { updateValidationRule(input: $input) { id } }";
const DELETE_VALIDATION_RULE_MUTATION: &str =
    "mutation DeleteValidationRule($id: UUID!) { deleteValidationRule(id: $id) { id } }";

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ValidationRule {
    pub id: String,
    pub object_metadata_id: String,
    pub error_field_metadata_id: Option<String>,
    pub name: String,
    pub description: Option<String>,
    pub icon: Option<String>,
    pub expression: String,
    pub message: String,
    pub is_active: bool,
}

async fn query_rules(token: &str, object_id: &str) -> Result<Vec<ValidationRule>, String> {
    let response = BrowserGraphQLClient::new()
        .execute_data(
            &server_url(),
            VALIDATION_RULES_QUERY,
            RequestOptions::new(Endpoint::Metadata)
                .bearer_token(token)
                .variables(json!({ "objectMetadataId": object_id })),
        )
        .await
        .map_err(|error| error.to_string())?;
    response
        .get("validationRules")
        .and_then(Value::as_array)
        .ok_or_else(|| String::from("Validation rules were not returned"))?
        .iter()
        .cloned()
        .map(|rule| serde_json::from_value(rule).map_err(|error| error.to_string()))
        .collect()
}

async fn create_rule(token: &str, input: Value) -> Result<String, String> {
    let response = BrowserGraphQLClient::new()
        .execute_data(
            &server_url(),
            CREATE_VALIDATION_RULE_MUTATION,
            RequestOptions::new(Endpoint::Metadata)
                .bearer_token(token)
                .variables(json!({ "input": input })),
        )
        .await
        .map_err(|error| error.to_string())?;
    response["createValidationRule"]["id"]
        .as_str()
        .map(str::to_string)
        .ok_or_else(|| String::from("Created validation rule has no id"))
}

async fn update_rule(token: &str, id: &str, update: Value) -> Result<(), String> {
    BrowserGraphQLClient::new()
        .execute_data(
            &server_url(),
            UPDATE_VALIDATION_RULE_MUTATION,
            RequestOptions::new(Endpoint::Metadata)
                .bearer_token(token)
                .variables(json!({ "input": { "id": id, "update": update } })),
        )
        .await
        .map_err(|error| error.to_string())?;
    Ok(())
}

async fn delete_rule(token: &str, id: &str) -> Result<(), String> {
    BrowserGraphQLClient::new()
        .execute_data(
            &server_url(),
            DELETE_VALIDATION_RULE_MUTATION,
            RequestOptions::new(Endpoint::Metadata)
                .bearer_token(token)
                .variables(json!({ "id": id })),
        )
        .await
        .map_err(|error| error.to_string())?;
    Ok(())
}

fn error_message(error: &str) -> String {
    error
        .split_once(": ")
        .map(|(_, message)| message.to_string())
        .unwrap_or_else(|| error.to_string())
}

#[component]
pub fn ObjectValidationRulesRoute(
    object: ObjectMetadata,
    validation_rule_id: Option<String>,
    is_read_only: bool,
) -> impl IntoView {
    let auth = expect_context::<AuthState>();
    let rules = RwSignal::new(Vec::<ValidationRule>::new());
    let loading = RwSignal::new(true);
    let error = RwSignal::new(None::<String>);
    let generation = RwSignal::new(0_u32);
    let saving = RwSignal::new(false);
    let token_signal = auth.token;
    let object_id = object.id.clone();
    let object_plural = object.name_plural.clone();
    let object_for_load = object.clone();
    let selected_object_id = object.id.clone();
    let requested_rule_id = validation_rule_id.clone();

    Effect::new(move |_| {
        generation.set(generation.get_untracked() + 1);
        let this_generation = generation.get_untracked();
        let Some(token) = token_signal.get() else {
            error.set(Some(String::from("Authentication required")));
            loading.set(false);
            return;
        };
        loading.set(true);
        error.set(None);
        let object_id = object_id.clone();
        spawn_scoped(async move {
            let result = query_rules(&token, &object_id).await;
            if generation.get_untracked() != this_generation {
                return;
            }
            match result {
                Ok(found_rules) => rules.set(found_rules),
                Err(message) => error.set(Some(message)),
            }
            loading.set(false);
        });
    });

    let selected_rule = move || {
        requested_rule_id.as_deref().and_then(|id| {
            rules
                .get()
                .into_iter()
                .find(|rule| rule.id == id && rule.object_metadata_id == selected_object_id)
        })
    };
    let is_detail = validation_rule_id.is_some();

    view! {
        <div class="validation-rules-settings">
            <A href="/settings/objects">"Back to objects"</A>
            <h1>{object.label_singular.clone()} " validation rules"</h1>
            {move || error.get().map(|message| view! {
                <div class="record-error" role="alert">{error_message(&message)}</div>
            })}
            {move || {
                if loading.get() {
                    view! { <div class="record-loading" role="status">"Loading validation rules..."</div> }.into_any()
                } else if is_detail {
                    match selected_rule() {
                        Some(rule) => view! {
                            <ValidationRuleEditForm
                                object=object_for_load.clone()
                                rule=rule
                                is_read_only=is_read_only
                                saving=saving
                                rules=rules
                            />
                        }.into_any(),
                        None => view! { <div class="record-error" role="alert">"Validation rule not found."</div> }.into_any(),
                    }
                } else {
                    view! {
                        <ValidationRuleList
                            object=object_for_load.clone()
                            object_plural=object_plural.clone()
                            is_read_only=is_read_only
                            rules=rules
                            saving=saving
                            page_error=error
                        />
                    }.into_any()
                }
            }}
        </div>
    }
}

#[component]
fn ValidationRuleList(
    object: ObjectMetadata,
    object_plural: String,
    is_read_only: bool,
    rules: RwSignal<Vec<ValidationRule>>,
    saving: RwSignal<bool>,
    page_error: RwSignal<Option<String>>,
) -> impl IntoView {
    let navigate = use_navigate();
    let token = expect_context::<AuthState>().token;
    let object_id = object.id.clone();
    let object_for_create = object.clone();
    let rules_for_display = rules;
    let links_object_plural = object_plural.clone();

    let add_rule = move |_| {
        if is_read_only || saving.get_untracked() {
            return;
        }
        let Some(token) = token.get_untracked() else {
            return;
        };
        let object_id = object_id.clone();
        let object_plural = object_for_create.name_plural.clone();
        let rules = rules_for_display;
        let navigate = navigate.clone();
        page_error.set(None);
        saving.set(true);
        spawn_scoped(async move {
            let result = create_rule(
                &token,
                json!({
                    "objectMetadataId": object_id,
                    "name": "New rule",
                    "expression": "",
                    "message": "Validation rule failed.",
                    "isActive": false
                }),
            )
            .await;
            saving.set(false);
            match result {
                Ok(rule_id) => {
                    if let Ok(found_rules) = query_rules(&token, &object_id).await {
                        rules.set(found_rules);
                    }
                    navigate(
                        &format!("/settings/objects/{object_plural}/validation-rules/{rule_id}"),
                        Default::default(),
                    );
                }
                Err(message) => page_error.set(Some(error_message(&message))),
            }
        });
    };

    view! {
        <p>"Rules check record values when they are created or updated."</p>
        {move || {
            let current = rules_for_display.get();
            if current.is_empty() {
                view! { <p class="record-empty-state">"No validation rules yet."</p> }.into_any()
            } else {
                let object_plural = links_object_plural.clone();
                let rows = current
                    .into_iter()
                    .map(|rule| {
                        let href = format!("/settings/objects/{object_plural}/validation-rules/{}", rule.id);
                        let status = if rule.is_active { "Active" } else { "Inactive" };
                        view! {
                            <tr>
                                <td><A href=href>{rule.name}</A></td>
                                <td>{status}</td>
                                <td>{rule.expression}</td>
                            </tr>
                        }
                    })
                    .collect_view();
                view! {
                    <table class="record-table">
                        <thead><tr><th>"Name"</th><th>"Status"</th><th>"Expression"</th></tr></thead>
                        <tbody>{rows}</tbody>
                    </table>
                }.into_any()
            }
        }}
        {move || {
            if is_read_only {
                None
            } else {
                let add_rule = add_rule.clone();
                Some(view! {
                    <button type="button" class="t-button" data-variant="outline" data-color="neutral" data-size="sm" disabled=move || saving.get() on:click=add_rule>
                        "Add rule"
                    </button>
                })
            }
        }}
    }
}

#[component]
fn ValidationRuleEditForm(
    object: ObjectMetadata,
    rule: ValidationRule,
    is_read_only: bool,
    saving: RwSignal<bool>,
    rules: RwSignal<Vec<ValidationRule>>,
) -> impl IntoView {
    let navigate = use_navigate();
    let token = expect_context::<AuthState>().token;
    let name = RwSignal::new(rule.name.clone());
    let expression = RwSignal::new(rule.expression.clone());
    let message = RwSignal::new(rule.message.clone());
    let description = RwSignal::new(rule.description.clone().unwrap_or_default());
    let icon = RwSignal::new(rule.icon.clone().unwrap_or_default());
    let error_field_id = RwSignal::new(rule.error_field_metadata_id.clone().unwrap_or_default());
    let is_active = RwSignal::new(rule.is_active);
    let delete_confirmation = RwSignal::new(false);
    let error = RwSignal::new(None::<String>);
    let rule_id = rule.id.clone();
    let object_plural = object.name_plural.clone();
    let fields = object.fields_list.clone();
    let save_name = name;
    let save_expression = expression;
    let save_message = message;
    let save_description = description;
    let save_icon = icon;
    let save_error_field_id = error_field_id;
    let save_is_active = is_active;
    let save_rule_id = rule_id.clone();
    let save_object_plural = object_plural.clone();
    let save_navigate = navigate.clone();
    let save = move |_| {
        if is_read_only || saving.get_untracked() {
            return;
        }
        let Some(token) = token.get_untracked() else {
            error.set(Some(String::from("Authentication required")));
            return;
        };
        saving.set(true);
        error.set(None);
        let id = save_rule_id.clone();
        let values = json!({
            "name": save_name.get_untracked(),
            "expression": save_expression.get_untracked(),
            "message": save_message.get_untracked(),
            "description": if save_description.get_untracked().trim().is_empty() { Value::Null } else { json!(save_description.get_untracked()) },
            "icon": if save_icon.get_untracked().is_empty() { Value::Null } else { json!(save_icon.get_untracked()) },
            "errorFieldMetadataId": if save_error_field_id.get_untracked().is_empty() { Value::Null } else { json!(save_error_field_id.get_untracked()) },
            "isActive": save_is_active.get_untracked(),
        });
        let object_plural = save_object_plural.clone();
        let navigate = save_navigate.clone();
        let rules = rules;
        let object_id = object.id.clone();
        let navigate = navigate.clone();
        spawn_scoped(async move {
            let result = update_rule(&token, &id, values).await;
            saving.set(false);
            match result {
                Ok(()) => {
                    if let Ok(found_rules) = query_rules(&token, &object_id).await {
                        rules.set(found_rules);
                    }
                    navigate(
                        &format!("/settings/objects/{object_plural}/validation-rules"),
                        Default::default(),
                    )
                }
                Err(message) => error.set(Some(error_message(&message))),
            }
        });
    };

    let delete_token = token;
    let delete_rule_id = rule_id;
    let delete_object_plural = object_plural;
    let delete_rules = rules;
    let open_delete_confirmation = move |_| {
        if !is_read_only && !saving.get_untracked() {
            delete_confirmation.set(true);
        }
    };
    let cancel_delete = move |_| delete_confirmation.set(false);
    let confirm_delete = move |_| {
        if is_read_only || saving.get_untracked() {
            return;
        }
        let Some(token) = delete_token.get_untracked() else {
            return;
        };
        saving.set(true);
        let id = delete_rule_id.clone();
        let route = format!("/settings/objects/{delete_object_plural}/validation-rules");
        let rules = delete_rules;
        let navigate = navigate.clone();
        spawn_scoped(async move {
            let result = delete_rule(&token, &id).await;
            saving.set(false);
            delete_confirmation.set(false);
            match result {
                Ok(()) => {
                    rules.update(|rules| rules.retain(|rule| rule.id != id));
                    navigate(&route, Default::default());
                }
                Err(message) => error.set(Some(error_message(&message))),
            }
        });
    };

    view! {
        <div class="validation-rule-edit-form">
            <label class="record-field-editor">
                "Name"
                <input class="t-input" prop:value=move || name.get() disabled=is_read_only on:input=move |event| name.set(event_target_value(&event)) />
            </label>
            <label class="record-field-editor">
                "Icon"
                <input class="t-input" prop:value=move || icon.get() disabled=is_read_only on:input=move |event| icon.set(event_target_value(&event)) />
            </label>
            <label class="record-field-editor">
                "Description"
                <textarea class="t-input" prop:value=move || description.get() disabled=is_read_only on:input=move |event| description.set(event_target_value(&event)) />
            </label>
            <label class="record-field-editor">
                "Expression"
                <textarea class="t-input" prop:value=move || expression.get() disabled=is_read_only on:input=move |event| expression.set(event_target_value(&event)) />
            </label>
            <label class="record-field-editor">
                "Error message"
                <textarea class="t-input" prop:value=move || message.get() disabled=is_read_only on:input=move |event| message.set(event_target_value(&event)) />
            </label>
            <label class="record-field-editor">
                "Error field"
                <select class="t-input" prop:value=move || error_field_id.get() disabled=is_read_only on:change=move |event| error_field_id.set(event_target_value(&event))>
                    <option value="">"No field"</option>
                    <For each=move || fields.clone() key=|field: &FieldMetadata| field.id.clone() let(field)>
                        <option value=field.id.clone()>{field.label}</option>
                    </For>
                </select>
            </label>
            <label class="record-field-editor">
                <input type="checkbox" prop:checked=move || is_active.get() disabled=is_read_only on:change=move |event| {
                    let active = event.target().and_then(|target| target.dyn_into::<web_sys::HtmlInputElement>().ok()).is_some_and(|input| input.checked());
                    is_active.set(active);
                } />
                "Active"
            </label>
            {move || error.get().map(|message| view! { <div class="record-error" role="alert">{message}</div> })}
            <div class="record-actions">
                <button type="button" class="t-button" data-variant="solid" data-color="accent" data-size="md" disabled=move || is_read_only || saving.get() on:click=save>"Save"</button>
                <button type="button" class="t-button" data-variant="outline" data-color="danger" data-size="md" disabled=move || is_read_only || saving.get() on:click=open_delete_confirmation>"Delete"</button>
            </div>
            {move || {
                if delete_confirmation.get() {
                    let cancel_delete = cancel_delete;
                    let confirm_delete = confirm_delete.clone();
                    Some(view! {
                        <div class="modal-backdrop" role="presentation">
                            <section class="confirm-dialog" role="alertdialog" aria-modal="true" aria-labelledby="validation-rule-delete-title">
                                <h2 id="validation-rule-delete-title">"Delete this rule?"</h2>
                                <p>"Records will no longer be checked against it. Existing records are not changed."</p>
                                <div class="record-actions">
                                    <button type="button" class="t-button" data-variant="outline" data-color="neutral" data-size="md" on:click=cancel_delete>"Cancel"</button>
                                    <button type="button" class="t-button" data-variant="solid" data-color="danger" data-size="md" disabled=move || saving.get() on:click=confirm_delete>"Delete"</button>
                                </div>
                            </section>
                        </div>
                    })
                } else {
                    None
                }
            }}
        </div>
    }
}
