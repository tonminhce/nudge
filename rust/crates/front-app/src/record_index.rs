use std::collections::HashMap;
use std::collections::HashSet;

use front_core::metadata_store::MinimalView;
use front_core::metadata_store::RecordViewMetadata;
use front_core::projection::FieldMetadata;
use front_core::projection::ObjectMetadata;
use front_core::record_fields::create_default_value;
use front_core::record_fields::display_field_value;
use front_core::record_fields::editable_fields;
use front_core::record_fields::field_label;
use front_core::record_fields::is_field_supported;
use front_core::record_fields::searchable_fields;
use front_core::record_fields::table_fields;
use front_core::record_fields::TableField;
#[cfg(target_arch = "wasm32")]
use front_core::sse::register_event_query;
#[cfg(target_arch = "wasm32")]
use front_core::sse::subscribe_event_stream;
#[cfg(target_arch = "wasm32")]
use front_core::sse::unregister_event_query;
#[cfg(target_arch = "wasm32")]
use front_core::sse::EventStreamCancellation;
#[cfg(any(target_arch = "wasm32", test))]
use front_core::sse::RecordOperationSignature;
#[cfg(any(target_arch = "wasm32", test))]
use front_core::sse::RecordOperationVariables;
#[cfg(target_arch = "wasm32")]
use front_core::sse::SseEvent;
use front_ui::components::{Menu, MenuItemDef, Modal};
use front_ui::icons::icon_def;
use front_ui::icons::render_icon;
use front_ui::icons::IconBuildingSkyscraper;
use front_ui::icons::IconChevronDown;
use front_ui::icons::IconColumns3;
use front_ui::icons::IconFilter;
use front_ui::icons::IconPlus;
use front_ui::icons::IconSearch;
use front_ui::icons::IconStroke;
use front_ui::icons::IconUsers;
use front_ui::icons::IconX;
use leptos::children::ToChildren;
use leptos::prelude::*;
use leptos_router::hooks::use_navigate;
use leptos_router::hooks::use_params_map;
use leptos_router::hooks::use_query_map;
use serde_json::Map;
use serde_json::Value;
use wasm_bindgen::JsCast;
use wasm_bindgen::JsValue;

use crate::app::read_storage;
use crate::app::remove_storage;
#[cfg(target_arch = "wasm32")]
use crate::app::server_url;
use crate::app::write_storage;
use crate::app::AuthState;
use crate::app::WorkspaceAccess;
#[cfg(target_arch = "wasm32")]
use crate::file_field::abort_all_uploads;
#[cfg(target_arch = "wasm32")]
use crate::file_field::abort_uploads_missing_from_draft;
use crate::file_field::TrackedUpload;
use crate::head::PageTitle;
use crate::record_aggregates::aggregate_label;
use crate::record_aggregates::aggregate_value;
use crate::record_field_editor::RecordFieldEditor;
use crate::record_filters::build_record_filter;
use crate::record_filters::combine_filters;
use crate::record_filters::FilterOperator;
use crate::record_filters::FilterRule;
use crate::record_merge::next_merge_refresh_revision;
use crate::record_merge::object_allows_merge;
use crate::record_merge::object_for_route;
use crate::record_merge::refresh_selection_permissions;
use crate::record_merge::selection_allows_merge;
use crate::record_merge::RecordMergeDialog;
use crate::record_merge::MAX_MERGE_RECORDS;
use crate::record_order::get_order_by_field_for_object;
use crate::record_order::turn_sorts_into_order_by;
use crate::record_order::RecordSortField;
use crate::record_order::ViewSortDirection;
use crate::record_views::alternate_view;
use crate::record_views::is_many_to_one_group_field;
use crate::record_views::kanban_group_field;
use crate::record_views::kanban_group_values;
use crate::record_views::view_type_icon;
use crate::record_views::KanbanViewOptions;
use crate::record_views::RecordViewType;
use crate::records::create_record;
use crate::records::create_view_from_current;
use crate::records::end_cursor;
use crate::records::load_group_records_page;
use crate::records::load_kanban_group_pages;
use crate::records::load_record_group_counts;
use crate::records::load_record_total_count;
use crate::records::load_records_cancellable;
use crate::records::load_relation_group_labels;
use crate::records::load_relation_options;
use crate::records::move_view;
use crate::records::records_from_response;
use crate::records::rename_view;
use crate::records::set_view_field_visibility;
use crate::records::set_view_filters;
use crate::records::set_view_sort;
use crate::records::view_filter_payloads;
use crate::records::KanbanGroupPage;
use crate::records::KanbanGroupQuery;
use crate::records::RecordMetadata;
use crate::records::RecordPageArgs;
use crate::records::RecordScanCancellation;
use crate::records::WorkspaceMetadata;
use crate::view_query::view_filter;
use crate::view_query::view_order_by;

struct LoadedRecordPage {
    records: Vec<Value>,
    cursor: Option<String>,
    total_count: i64,
    group_pages: Vec<KanbanGroupPage>,
}

pub const ROW_HEIGHT: usize = 32;
pub const ROW_SLOT_COUNT: usize = 240;
pub const OVERSCAN_ROWS: usize = 160;
pub const RECORD_COLUMN_CHECKBOX_WIDTH: usize = 32;
pub const RECORD_COLUMN_ADD_COLUMN_WIDTH: usize = 32;

pub const CREATED_AT_FIELD_NAME: &str = "createdAt";

fn is_row_activation_key(key: &str) -> bool {
    matches!(key, "Enter" | " ")
}

fn row_keydown_activates(key: &str, target_is_control: bool) -> bool {
    is_row_activation_key(key) && !target_is_control
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum RecordSort {
    NameAsc,
    NameDesc,
    Newest,
    Oldest,
}

impl RecordSort {
    fn parse(value: &str) -> Self {
        match value {
            "nameDesc" => Self::NameDesc,
            "newest" => Self::Newest,
            "oldest" => Self::Oldest,
            _ => Self::NameAsc,
        }
    }

    fn sort_fields(self, object: &ObjectMetadata) -> Vec<RecordSortField> {
        let (field_name, direction) = match self {
            Self::NameAsc | Self::NameDesc => {
                let Some(field) = object.label_identifier_field() else {
                    return Vec::new();
                };
                (
                    field.name.clone(),
                    if self == Self::NameAsc {
                        ViewSortDirection::Asc
                    } else {
                        ViewSortDirection::Desc
                    },
                )
            }
            Self::Newest => (CREATED_AT_FIELD_NAME.to_string(), ViewSortDirection::Desc),
            Self::Oldest => (CREATED_AT_FIELD_NAME.to_string(), ViewSortDirection::Asc),
        };
        vec![RecordSortField::new(&field_name, direction)]
    }
}

#[cfg(any(target_arch = "wasm32", test))]
#[derive(Clone, Debug, PartialEq, Eq)]
struct EventStreamSession {
    event_stream_id: String,
    base_url: String,
    token: String,
}

#[cfg(any(target_arch = "wasm32", test))]
fn registration_is_current(
    generation: usize,
    expected_generation: usize,
    session: Option<&EventStreamSession>,
    expected_session: &EventStreamSession,
) -> bool {
    generation == expected_generation && session == Some(expected_session)
}

#[cfg(any(target_arch = "wasm32", test))]
fn record_operation_signature(
    object: &ObjectMetadata,
    filter: Option<Value>,
    order_by: Option<Value>,
) -> RecordOperationSignature {
    RecordOperationSignature {
        object_name_singular: object.name_singular.clone(),
        variables: RecordOperationVariables {
            filter,
            order_by,
            limit: Some(200),
            cursor_filter: None,
        },
        fields: Some(
            serde_json::from_value(serde_json::json!({"id": true})).expect("field selection"),
        ),
    }
}

fn record_query_filter(
    object: &ObjectMetadata,
    view_metadata: &RecordViewMetadata,
    search: &str,
    rules: &[FilterRule],
    view_id: Option<&str>,
) -> Option<Value> {
    let mut parts = Vec::new();
    if let Some(filter) = text_filter(object, search) {
        parts.push(filter);
    }
    if let Some(view_id) = view_id {
        if let Some(filter) = view_filter(object, view_metadata, view_id) {
            parts.push(filter);
        }
    }
    if let Some(filter) = build_record_filter(object, rules) {
        parts.push(filter);
    }
    combine_filters(parts)
}

fn preferred_view<'a>(
    metadata: &'a RecordMetadata,
    object: &ObjectMetadata,
    selected_view_id: Option<&str>,
    stored_view_id: Option<&str>,
) -> Option<&'a MinimalView> {
    [selected_view_id, stored_view_id]
        .into_iter()
        .flatten()
        .find_map(|id| {
            metadata
                .view_metadata
                .views
                .iter()
                .find(|view| view.id == id && view.object_metadata_id == object.id)
        })
        .or_else(|| {
            metadata.view_metadata.views.iter().find(|view| {
                view.object_metadata_id == object.id && view.key.as_deref() == Some("INDEX")
            })
        })
}

fn explicit_view<'a>(
    metadata: &'a RecordMetadata,
    object: &ObjectMetadata,
    selected_view_id: Option<&str>,
    stored_view_id: Option<&str>,
) -> Option<&'a MinimalView> {
    [selected_view_id, stored_view_id]
        .into_iter()
        .flatten()
        .find_map(|id| {
            metadata
                .view_metadata
                .views
                .iter()
                .find(|view| view.id == id && view.object_metadata_id == object.id)
        })
}

fn resolved_view_type(
    explicit_view: Option<&MinimalView>,
    ad_hoc_view_type: RecordViewType,
) -> RecordViewType {
    explicit_view
        .map(|view| RecordViewType::parse(&view.view_type))
        .unwrap_or(ad_hoc_view_type)
}

fn field_has_many_to_one_relation(field: &FieldMetadata) -> bool {
    field
        .relation
        .as_ref()
        .is_some_and(|relation| relation.relation_type == "MANY_TO_ONE")
}

fn field_icon(field: &FieldMetadata) -> Option<String> {
    let name = field.icon.as_deref()?;
    let definition = icon_def(name)?;
    Some(render_icon(definition, 16, IconStroke::Md, "currentColor"))
}

pub fn virtual_range(scroll_top: usize, viewport_height: usize, total: usize) -> (usize, usize) {
    let first = scroll_top / ROW_HEIGHT;
    let start = first.saturating_sub(OVERSCAN_ROWS).min(total);
    let end = (start + ROW_SLOT_COUNT).min(total);
    let _ = viewport_height;
    (start, end)
}

fn virtual_rows(
    records: &[Value],
    scroll_top: usize,
    viewport_height: usize,
) -> Vec<(usize, Value)> {
    let (start, end) = virtual_range(scroll_top, viewport_height, records.len());
    records[start..end]
        .iter()
        .cloned()
        .enumerate()
        .map(|(offset, record)| (start + offset, record))
        .collect()
}

#[component]
fn FilterRuleRow(
    index: usize,
    rule: FilterRule,
    fields: RwSignal<Vec<FieldMetadata>>,
    on_change: Callback<(usize, FilterRule)>,
    on_remove: Callback<usize>,
) -> impl IntoView {
    let rule_signal = RwSignal::new(rule);
    let on_field_change = Callback::new(move |value: String| {
        let Some(field) = fields.get().into_iter().find(|field| field.name == value) else {
            return;
        };
        let operator = FilterOperator::allowed_for(&field)
            .first()
            .copied()
            .unwrap_or(FilterOperator::Eq);
        rule_signal.update(|rule| {
            rule.field = value.clone();
            rule.operator = operator;
        });
        on_change.run((index, rule_signal.get_untracked()));
    });
    let on_operator_change = Callback::new(move |value: String| {
        let Some(operator) = FilterOperator::parse(&value) else {
            return;
        };
        rule_signal.update(|rule| rule.operator = operator);
        on_change.run((index, rule_signal.get_untracked()));
    });
    let on_value_input = Callback::new(move |value: String| {
        rule_signal.update(|rule| rule.value = value);
        on_change.run((index, rule_signal.get_untracked()));
    });
    let operators = move || {
        fields
            .get()
            .into_iter()
            .find(|field| field.name == rule_signal.get().field)
            .map(|field| FilterOperator::allowed_for(&field))
            .unwrap_or_default()
    };
    let input_value = rule_signal.get_untracked().value;
    view! {
        <div class="record-filter-rule">
            <select
                class="t-input"
                aria-label="Filter field"
                on:change=move |event| {
                    let value = event
                        .target()
                        .and_then(|target| target.dyn_into::<web_sys::HtmlSelectElement>().ok())
                        .map(|select| select.value())
                        .unwrap_or_default();
                    on_field_change.run(value);
                }
            >
                <For each=move || fields.get() key=|field| field.name.clone() let(field)>
                    {
                        let option_value = field.name.clone();
                        let option_label = field_label(&field).to_string();
                        let option_selected = option_value.clone();
                        view! {
                            <option value=option_value selected=move || option_selected == rule_signal.get().field>
                                {option_label}
                            </option>
                        }
                    }
                </For>
            </select>
            <select
                class="t-input"
                aria-label="Filter operator"
                on:change=move |event| {
                    let value = event
                        .target()
                        .and_then(|target| target.dyn_into::<web_sys::HtmlSelectElement>().ok())
                        .map(|select| select.value())
                        .unwrap_or_default();
                    on_operator_change.run(value);
                }
            >
                <For each=move || operators() key=|operator| operator.as_str() let(operator)>
                    {
                        let option_value = operator.as_str();
                        let option_selected = operator;
                        view! {
                            <option value=option_value selected=move || option_selected == rule_signal.get().operator>
                                {option_value}
                            </option>
                        }
                    }
                </For>
            </select>
            <Show
                when=move || rule_signal.get().operator.needs_value()
                fallback=|| view! { <span /> }
            >
                <input
                    class="t-input"
                    aria-label="Filter value"
                    value=input_value.clone()
                    on:input=move |event| {
                        let value = event
                            .target()
                            .and_then(|target| target.dyn_into::<web_sys::HtmlInputElement>().ok())
                            .map(|input| input.value())
                            .unwrap_or_default();
                        on_value_input.run(value);
                    }
                />
            </Show>
            <button
                type="button"
                class="app-icon-button"
                aria-label="Remove filter"
                on:click=move |_| on_remove.run(index)
            >
                <IconX size=16 />
            </button>
        </div>
    }
}

#[derive(Clone, Copy)]
struct RecordTableState {
    columns: RwSignal<Vec<TableField>>,
    can_merge: Memo<bool>,
    selected_records: RwSignal<Vec<Value>>,
}

fn table_grid_style(columns: &[TableField]) -> String {
    let widths = columns
        .iter()
        .map(|column| column.width)
        .collect::<Vec<_>>();
    let tracks = std::iter::once(RECORD_COLUMN_CHECKBOX_WIDTH)
        .chain(widths.iter().copied())
        .chain(std::iter::once(RECORD_COLUMN_ADD_COLUMN_WIDTH))
        .map(|width| format!("{width}px"))
        .collect::<Vec<_>>()
        .join(" ");
    let min_width = widths.iter().sum::<usize>()
        + RECORD_COLUMN_CHECKBOX_WIDTH
        + RECORD_COLUMN_ADD_COLUMN_WIDTH;
    format!("--record-columns: {tracks}; --record-min-width: {min_width}px;")
}

fn column_resize_handle(position: &'static str) -> AnyView {
    view! {
        <span
            class="record-column-resize"
            data-position=position
            role="separator"
            aria-orientation="vertical"
        ></span>
    }
    .into_any()
}

fn record_table_head(
    state: RecordTableState,
    all_visible_selected: Memo<bool>,
    on_select_all: UnsyncCallback<bool>,
    on_add_column: Callback<()>,
) -> AnyView {
    view! {
        <div class="record-table-head" role="row">
            <span class="cell-checkbox" role="columnheader">
                <Show when=move || state.can_merge.get() fallback=|| view! { <span /> }>
                    <input
                        type="checkbox"
                        aria-label="Select visible records"
                        checked=move || all_visible_selected.get()
                        on:change=move |event| {
                            let checked = event
                                .target()
                                .and_then(|target| target.dyn_into::<web_sys::HtmlInputElement>().ok())
                                .is_some_and(|input| input.checked());
                            on_select_all.run(checked);
                        }
                    />
                </Show>
            </span>
            {move || {
                state
                    .columns
                    .get()
                    .into_iter()
                    .enumerate()
                    .map(|(index, column)| {
                        let icon = field_icon(&column.field)
                            .map(|icon| view! { <span class="record-column-icon" inner_html=icon /> });
                        let label = field_label(&column.field).to_string();
                        let start = (index > 0).then(|| column_resize_handle("start"));
                        let end = column_resize_handle("end");
                        view! {
                            <span role="columnheader">
                                {start}
                                <span class="record-column-head">
                                    {icon}
                                    {label}
                                </span>
                                {end}
                            </span>
                        }
                    })
                    .collect::<Vec<_>>()
            }}
            <span class="record-table-add-column" role="columnheader">
                {column_resize_handle("start")}
                <button
                    type="button"
                    class="record-add-column-button"
                    aria-label="Add column"
                    on:click=move |_| on_add_column.run(())
                >
                    <IconPlus size=16 />
                </button>
            </span>
        </div>
    }
    .into_any()
}

fn record_table_row(
    index: usize,
    record: Value,
    plural: String,
    state: RecordTableState,
    on_activate: UnsyncCallback<String>,
    on_toggle: UnsyncCallback<(Value, bool)>,
) -> AnyView {
    let record_id = record["id"].as_str().unwrap_or_default().to_string();
    let click_plural = plural.clone();
    let row_route_id = record_id.clone();
    let keyboard_plural = plural;
    let row_keyboard_id = record_id.clone();
    let checkbox_id = StoredValue::new_local(record_id.clone());
    let selection_record = StoredValue::new_local(record.clone());
    view! {
        <div
            class="record-table-row record-row-link"
            role="row"
            tabindex="0"
            style=format!("top: {}px", index * ROW_HEIGHT)
            on:click=move |_| {
                let path = format!("/objects/{click_plural}/{row_route_id}");
                on_activate.run(path);
            }
            on:keydown=move |event| {
                let target_is_control = event
                    .target()
                    .and_then(|target| target.dyn_into::<web_sys::Element>().ok())
                    .is_some_and(|target| target.closest("input,button,a").ok().flatten().is_some());
                if row_keydown_activates(event.key().as_str(), target_is_control) {
                    event.prevent_default();
                    let path = format!("/objects/{keyboard_plural}/{row_keyboard_id}");
                    on_activate.run(path);
                }
            }
        >
            <span class="cell-checkbox" role="cell">
                <Show when=move || state.can_merge.get() fallback=|| view! { <span /> }>
                    <input
                        type="checkbox"
                        aria-label=format!("Select record {record_id}")
                        checked=move || checkbox_id.with_value(|id| state.selected_records.with(|selected| selected.iter().any(|item| item["id"].as_str() == Some(id.as_str()))))
                        disabled=move || !checkbox_id.with_value(|id| state.selected_records.with(|selected| selected.iter().any(|item| item["id"].as_str() == Some(id.as_str())))) && state.selected_records.with(|selected| selected.len() >= MAX_MERGE_RECORDS)
                        on:click=move |event| event.stop_propagation()
                        on:change=move |event| {
                            let checked = event
                                .target()
                                .and_then(|target| target.dyn_into::<web_sys::HtmlInputElement>().ok())
                                .is_some_and(|input| input.checked());
                            on_toggle.run((selection_record.with_value(Clone::clone), checked));
                        }
                    />
                </Show>
            </span>
            <For
                each=move || state.columns.get()
                key=|column| if column.field.id.is_empty() { column.field.name.clone() } else { column.field.id.clone() }
                let(column)
            >
                <span role="cell">{display_field_value(&column.field, &record[column.field.name.as_str()])}</span>
            </For>
            <span role="cell">"→"</span>
        </div>
    }
    .into_any()
}

fn record_table_add_new(column_count: usize, on_add_new: Callback<()>) -> AnyView {
    let filler = (column_count > 1).then(|| {
        view! {
            <span
                role="cell"
                class="record-table-row-filler"
                style=format!("grid-column: span {};", column_count - 1)
            ></span>
        }
        .into_any()
    });
    view! {
        <div class="record-table-add-new" role="row" on:click=move |_| on_add_new.run(())>
            <span class="cell-checkbox" role="cell">
                <IconPlus size=16 />
            </span>
            <span role="cell">
                <button type="button" class="record-add-new-button">"Add New"</button>
            </span>
            {filler}
            <span role="cell"></span>
        </div>
    }
    .into_any()
}

fn record_table_aggregates(
    state: RecordTableState,
    records: RwSignal<Vec<Value>>,
    total_count: RwSignal<i64>,
) -> AnyView {
    view! {
        <div class="record-table-aggregates" role="row">
            <span class="cell-checkbox" role="cell"></span>
            <For
                each=move || state.columns.get()
                key=|column| if column.field.id.is_empty() { column.field.name.clone() } else { column.field.id.clone() }
                let(column)
            >
                <span role="cell">
                    {
                        let operation = column.aggregate_operation.clone();
                        let field = column.field.clone();
                        move || {
                            let label = aggregate_label(operation.as_deref(), &field);
                            match aggregate_value(
                                operation.as_deref(),
                                &field,
                                &records.get(),
                                total_count.get(),
                            ) {
                                None => view! {
                                    <span class="record-aggregate-label">{label}</span>
                                }.into_any(),
                                Some(value) => view! {
                                    <span class="record-aggregate-computed">
                                        <span class="record-aggregate-label">{label}</span>
                                        <span class="record-aggregate-value">{value}</span>
                                    </span>
                                }.into_any(),
                            }
                        }
                    }
                </span>
            </For>
            <span role="cell"></span>
        </div>
    }
    .into_any()
}

#[component]
pub fn RecordIndexPage() -> impl IntoView {
    let params = use_params_map();
    let query = use_query_map();
    let navigate = StoredValue::new_local(use_navigate());
    let auth = expect_context::<AuthState>();
    let access = expect_context::<WorkspaceAccess>();
    let metadata_cache = expect_context::<WorkspaceMetadata>();
    let records = RwSignal::new(Vec::<Value>::new());
    let metadata = RwSignal::new(None::<RecordMetadata>);
    let columns = RwSignal::new(Vec::<TableField>::new());
    let create_fields = RwSignal::new(Vec::<FieldMetadata>::new());
    let create_draft = RwSignal::new(Map::<String, Value>::new());
    let relation_options = RwSignal::new(HashMap::<String, Vec<Value>>::new());
    let pending_uploads = RwSignal::new(0_usize);
    let unattached_files = RwSignal::new(Vec::<TrackedUpload>::new());
    let loaded_order = RwSignal::new(None::<(String, Option<Value>)>);
    let cursor = RwSignal::new(None::<String>);
    let kanban_group_counts = RwSignal::new(Vec::<(Option<String>, usize)>::new());
    let kanban_group_pages = RwSignal::new(Vec::<KanbanGroupPage>::new());
    let kanban_more_group = RwSignal::new(None::<Option<String>>);
    let kanban_relation_group_labels = RwSignal::new(HashMap::<String, String>::new());
    let total_count = RwSignal::new(0_i64);
    let loading = RwSignal::new(false);
    let error = RwSignal::new(None::<String>);
    let search = RwSignal::new(String::new());
    let applied_search = RwSignal::new(String::new());
    let filter_rules = RwSignal::new(Vec::<FilterRule>::new());
    let applied_filters = RwSignal::new(Vec::<FilterRule>::new());
    let applied_filter = RwSignal::new(None::<Value>);
    let applied_order = RwSignal::new(None::<Value>);
    let sort = RwSignal::new(RecordSort::NameAsc);
    let show_filters = RwSignal::new(false);
    let show_views = RwSignal::new(false);
    let show_columns = RwSignal::new(false);
    let saving_columns = RwSignal::new(false);
    let create_view_open = RwSignal::new(false);
    let rename_view_open = RwSignal::new(false);
    let rename_view_name = RwSignal::new(String::new());
    let renaming_view = RwSignal::new(false);
    let new_view_name = RwSignal::new(String::new());
    let new_view_type = RwSignal::new(RecordViewType::Table);
    let new_view_private = RwSignal::new(false);
    let creating_view = RwSignal::new(false);
    let view_trigger_ref = NodeRef::<leptos::html::Button>::new();
    let columns_trigger_ref = NodeRef::<leptos::html::Button>::new();
    let view_type = RwSignal::new(RecordViewType::Table);
    let selected_view_id = RwSignal::new(None::<String>);
    let loaded_plural = RwSignal::new(None::<String>);
    let show_create = RwSignal::new(false);
    let revision = RwSignal::new(0_usize);
    let load_generation = RwSignal::new(0_usize);
    let active_scan = RwSignal::new_local(None::<RecordScanCancellation>);
    #[cfg(target_arch = "wasm32")]
    let stream_session = RwSignal::new(None::<EventStreamSession>);
    #[cfg(target_arch = "wasm32")]
    let registration_generation = RwSignal::new(0_usize);
    let create_error = RwSignal::new(None::<String>);
    let creating = RwSignal::new(false);
    let scroll_top = RwSignal::new(0_usize);
    let viewport_height = RwSignal::new(600_usize);
    let on_kanban_drop_success = Callback::new(move |_: ()| {
        revision.update(|revision| *revision += 1);
    });

    let active_scan_for_cleanup = active_scan;
    on_cleanup(move || {
        if let Some(scan) = active_scan_for_cleanup.get_untracked() {
            scan.cancel();
        }
    });

    let selected_records = RwSignal::new(Vec::<Value>::new());
    let merge_open = RwSignal::new(false);
    let selection_permission_generation = RwSignal::new(0_usize);
    let selection_permissions_loading = RwSignal::new(false);
    let selection_permissions_error = RwSignal::new(None::<String>);

    Effect::new(move |_| {
        if let Some(window) = web_sys::window() {
            viewport_height.set(
                window
                    .inner_height()
                    .unwrap_or(JsValue::from(800.0))
                    .as_f64()
                    .unwrap_or(800.0) as usize
                    - 180,
            );
        }
    });

    let metadata_cache_for_create = metadata_cache.clone();
    let metadata_cache_for_columns = metadata_cache.clone();
    let metadata_cache_for_sort = StoredValue::new(metadata_cache.clone());
    let metadata_cache_for_filters = StoredValue::new(metadata_cache.clone());
    #[cfg(target_arch = "wasm32")]
    let metadata_cache_for_stream = metadata_cache.clone();
    Effect::new(move |_| {
        let plural = params.get().get("plural").unwrap_or_default();
        if loaded_plural.get_untracked().as_deref() != Some(plural.as_str()) {
            loaded_plural.set(Some(plural.clone()));
            selected_view_id.set(None);
        }
        load_generation.set(load_generation.get_untracked() + 1);
        let generation = load_generation.get_untracked();
        if let Some(scan) = active_scan.get_untracked() {
            scan.cancel();
        }
        active_scan.set(None);
        if let Some(stored) = read_storage(&format!("nudge.view.{plural}")) {
            view_type.set(RecordViewType::parse(&stored));
        }
        let Some(token) = auth.token.get() else {
            return;
        };
        let cancellation = RecordScanCancellation::new();
        active_scan.set(Some(cancellation.clone()));
        let _ = revision.get();
        let query = applied_search.get();
        let rules = applied_filters.get();
        let sort = sort.get();
        loading.set(true);
        error.set(None);
        records.set(Vec::new());
        selected_records.set(Vec::new());
        selection_permission_generation.update(|generation| *generation += 1);
        selection_permissions_loading.set(false);
        selection_permissions_error.set(None);
        cursor.set(None);
        kanban_group_counts.set(Vec::new());
        kanban_group_pages.set(Vec::new());
        kanban_more_group.set(None);
        kanban_relation_group_labels.set(HashMap::new());
        scroll_top.set(0);
        let metadata_cache = metadata_cache.clone();
        crate::app::spawn_scoped(async move {
            let result = async {
                let record_metadata = metadata_cache.load(&token).await?;
                let object = record_metadata
                    .objects
                    .iter()
                    .find(|object| object.name_plural == plural)
                    .cloned()
                    .ok_or_else(|| format!("Object '{plural}' was not found"))?;
                let stored_view_id = read_storage(&format!("nudge.viewId.{plural}"));
                let requested_view_id = selected_view_id.get_untracked();
                let selected_view = preferred_view(
                    &record_metadata,
                    &object,
                    requested_view_id.as_deref(),
                    stored_view_id.as_deref(),
                )
                .cloned();
                let explicit_view = explicit_view(
                    &record_metadata,
                    &object,
                    requested_view_id.as_deref(),
                    stored_view_id.as_deref(),
                );
                let selected_view_type =
                    explicit_view.map(|view| RecordViewType::parse(&view.view_type));
                let selected_view_id = explicit_view.map(|view| view.id.clone());
                let resolved_view_type =
                    resolved_view_type(explicit_view, view_type.get_untracked());
                let group_field = (resolved_view_type == RecordViewType::Kanban).then(|| {
                    kanban_group_field(
                        &object,
                        &record_metadata.view_metadata,
                        selected_view_id.as_deref(),
                    )
                });
                let fields = table_fields(
                    &object,
                    &record_metadata.view_metadata,
                    selected_view.as_ref().map(|view| view.id.as_str()),
                );
                let depth = usize::from(
                    fields.iter().any(TableField::has_many_to_one_relation)
                        || group_field
                            .as_ref()
                            .is_some_and(field_has_many_to_one_relation),
                );
                let order_by = selected_view_id
                    .as_deref()
                    .and_then(|view_id| {
                        view_order_by(&object, &record_metadata.view_metadata, view_id)
                    })
                    .or_else(|| order_by(&object, sort));
                let filter = record_query_filter(
                    &object,
                    &record_metadata.view_metadata,
                    &query,
                    &rules,
                    selected_view_id.as_deref(),
                );
                let group_values = group_field
                    .as_ref()
                    .map(|field| {
                        kanban_group_values(
                            field,
                            &record_metadata.view_metadata,
                            selected_view_id.as_deref(),
                        )
                    })
                    .unwrap_or_default();
                let page = if let Some(group_field) = group_field.as_ref() {
                    let group_query = KanbanGroupQuery {
                        object: object.clone(),
                        field: group_field.clone(),
                        filter: filter.clone(),
                        order_by: order_by.clone(),
                        depth,
                    };
                    let group_pages = load_kanban_group_pages(
                        &token,
                        &group_query,
                        group_values.clone(),
                        &cancellation,
                    )
                    .await?;
                    LoadedRecordPage {
                        records: group_pages
                            .iter()
                            .flat_map(|page| page.records.clone())
                            .collect(),
                        cursor: None,
                        total_count: load_record_total_count(
                            &token,
                            &object,
                            filter.clone(),
                            &cancellation,
                        )
                        .await?,
                        group_pages,
                    }
                } else {
                    let response = load_records_cancellable(
                        &token,
                        &object,
                        RecordPageArgs {
                            filter: filter.clone(),
                            order_by: order_by.clone(),
                            depth,
                            ..Default::default()
                        },
                        &cancellation,
                    )
                    .await?;
                    let total_count = load_record_total_count(
                        &token,
                        &object,
                        filter.clone(),
                        &cancellation,
                    )
                    .await?;
                    LoadedRecordPage {
                        records: records_from_response(&response, &object.name_plural),
                        cursor: end_cursor(&response, &object.name_plural),
                        total_count,
                        group_pages: Vec::new(),
                    }
                };
                let group_counts = if let Some(group_field) = group_field.as_ref() {
                    load_record_group_counts(
                        &token,
                        &object,
                        group_field,
                        group_values.clone(),
                        filter.clone(),
                        &cancellation,
                    )
                    .await?
                } else {
                    Vec::new()
                };
                let relation_group_labels = if let Some(relation) = group_field
                    .as_ref()
                    .filter(|field| is_many_to_one_group_field(field))
                    .and_then(|field| field.relation.as_ref())
                {
                    load_relation_group_labels(
                        &token,
                        &relation.target_object_metadata,
                        &group_values,
                        &cancellation,
                    )
                    .await?
                } else {
                    HashMap::new()
                };
                Ok::<_, String>((
                    object,
                    record_metadata.view_metadata,
                    page,
                    order_by,
                    fields,
                    selected_view_id,
                    selected_view_type,
                    filter,
                    group_counts,
                    relation_group_labels,
                ))
            }
            .await;
            if load_generation.get_untracked() != generation {
                return;
            }
            match result {
                Ok((
                    object,
                    view_metadata,
                    page,
                    order_by,
                    fields,
                    next_view_id,
                    next_view_type,
                    filter,
                    group_counts,
                    relation_group_labels,
                )) => {
                    applied_filter.set(filter);
                    applied_order.set(order_by.clone());
                    selected_view_id.set(next_view_id);
                    if let Some(next_view_type) = next_view_type {
                        view_type.set(next_view_type);
                    }
                    let next_order = (object.name_singular.clone(), order_by);
                    if loaded_order.get_untracked().as_ref() != Some(&next_order) {
                        loaded_order.set(Some(next_order));
                    }
                    total_count.set(page.total_count);
                    records.set(page.records);
                    cursor.set(page.cursor);
                    kanban_group_pages.set(page.group_pages);
                    kanban_more_group.set(None);
                    kanban_group_counts.set(group_counts);
                    kanban_relation_group_labels.set(relation_group_labels);
                    create_fields.set(editable_fields(&object).into_iter().cloned().collect());
                    columns.set(fields);
                    metadata.set(Some(RecordMetadata {
                        objects: vec![object],
                        view_metadata,
                    }));
                    loading.set(false);
                }
                Err(message) => {
                    error.set(Some(message));
                    loading.set(false);
                }
            }
        });
    });

    #[cfg(target_arch = "wasm32")]
    let stream_object = Memo::new(move |_| {
        metadata.get().and_then(|metadata| {
            metadata
                .objects
                .first()
                .map(|object| object.name_singular.clone())
        })
    });
    #[cfg(target_arch = "wasm32")]
    let seen_metadata_hash = RwSignal::new(None::<String>);

    #[cfg(target_arch = "wasm32")]
    Effect::new(move |_| {
        let Some(token) = auth.token.get() else {
            return;
        };
        let Some(singular) = stream_object.get() else {
            return;
        };
        let event_stream_id = format!("nudge-{}-{}", js_sys::Date::now(), js_sys::Math::random());
        let query_id = format!("{singular}-{event_stream_id}");
        let session = EventStreamSession {
            event_stream_id: event_stream_id.clone(),
            base_url: server_url(),
            token: token.clone(),
        };
        let base_url = session.base_url.clone();
        let active = RwSignal::new(true);
        let cancellation = RwSignal::new(None::<EventStreamCancellation>);

        let cleanup_session = session.clone();
        let cleanup_query_id = query_id.clone();
        on_cleanup(move || {
            active.set(false);
            if let Some(cancellation) = cancellation.get_untracked() {
                cancellation.cancel();
            }
            if stream_session.get_untracked().as_ref() == Some(&cleanup_session) {
                stream_session.set(None);
            }
            registration_generation.update(|generation| *generation += 1);
            crate::app::spawn_scoped(async move {
                let _ = unregister_event_query(
                    &cleanup_session.base_url,
                    &cleanup_session.token,
                    &cleanup_session.event_stream_id,
                    &cleanup_query_id,
                )
                .await;
            });
        });

        let callback_session = session.clone();
        let callback_query_id = query_id.clone();
        let callback_singular = singular.clone();
        let callback_metadata_cache = metadata_cache_for_stream.clone();
        let callback_metadata_hash = seen_metadata_hash;
        let (stream_cancellation, subscription) =
            match subscribe_event_stream(&base_url, &token, &event_stream_id, move |event| {
                if !active.get_untracked() {
                    return;
                }
                match event {
                    SseEvent::Ready { event_stream_id } => {
                        if event_stream_id == callback_session.event_stream_id {
                            stream_session.set(Some(callback_session.clone()));
                        }
                    }
                    SseEvent::ObjectRecord { event, query_ids }
                        if matches!(event.action.as_str(), "created" | "updated" | "deleted")
                            && event.object_name_singular == callback_singular
                            && query_ids.iter().any(|id| id == &callback_query_id) =>
                    {
                        revision.update(|revision| *revision += 1);
                    }
                    SseEvent::Metadata(event) => {
                        if event.updated_collection_hash.is_some()
                            && event.updated_collection_hash
                                == callback_metadata_hash.get_untracked()
                        {
                            return;
                        }
                        callback_metadata_hash.set(event.updated_collection_hash.clone());
                        callback_metadata_cache.invalidate();
                        revision.update(|revision| *revision += 1);
                    }
                    _ => {}
                }
            }) {
                Ok(subscription) => subscription,
                Err(message) => {
                    error.set(Some(message.to_string()));
                    return;
                }
            };
        cancellation.set(Some(stream_cancellation));
        crate::app::spawn_scoped(async move {
            let result = subscription.await;
            cancellation.set(None);
            if active.get_untracked() {
                if let Err(message) = result {
                    error.set(Some(message.to_string()));
                }
            }
        });
    });

    #[cfg(target_arch = "wasm32")]
    Effect::new(move |_| {
        let Some(session) = stream_session.get() else {
            return;
        };
        let Some((object_name_singular, _)) = loaded_order.get() else {
            return;
        };
        let Some(metadata) = metadata.get_untracked() else {
            return;
        };
        let Some(object) = metadata.objects.first() else {
            return;
        };
        registration_generation.update(|generation| *generation += 1);
        let generation = registration_generation.get_untracked();
        let query_id = format!("{object_name_singular}-{}", session.event_stream_id);
        let signature = record_operation_signature(
            object,
            applied_filter.get_untracked(),
            applied_order.get_untracked(),
        );
        let expected_session = session.clone();
        crate::app::spawn_scoped(async move {
            let result = register_event_query(
                &session.base_url,
                &session.token,
                &session.event_stream_id,
                &query_id,
                &signature,
            )
            .await;
            if !registration_is_current(
                registration_generation.get_untracked(),
                generation,
                stream_session.get_untracked().as_ref(),
                &expected_session,
            ) {
                return;
            }
            match result {
                Ok(true) => revision.update(|revision| *revision += 1),
                Ok(false) => {
                    error.set(Some("Event stream query registration failed".to_string()));
                }
                Err(message) => error.set(Some(message.to_string())),
            }
        });
        on_cleanup(move || {
            registration_generation.update(|generation| *generation += 1);
        });
    });

    let load_more = move || {
        let Some(token) = auth.token.get() else {
            return;
        };
        let Some(object) = metadata
            .get()
            .and_then(|metadata| metadata.objects.first().cloned())
        else {
            return;
        };
        let Some(after) = cursor.get() else {
            return;
        };
        let Some(cancellation) = active_scan.get_untracked() else {
            return;
        };
        if loading.get() {
            return;
        }
        let depth = usize::from(
            columns
                .get_untracked()
                .iter()
                .any(TableField::has_many_to_one_relation),
        );
        let generation = load_generation.get_untracked();
        loading.set(true);
        crate::app::spawn_scoped(async move {
            let result = load_records_cancellable(
                &token,
                &object,
                RecordPageArgs {
                    after: Some(after),
                    filter: applied_filter.get_untracked(),
                    order_by: applied_order.get_untracked(),
                    depth,
                    limit: Some(200),
                },
                &cancellation,
            )
            .await;
            if load_generation.get_untracked() != generation {
                return;
            }
            match result {
                Ok(response) => {
                    records.update(|records| {
                        records.extend(records_from_response(&response, &object.name_plural));
                    });
                    cursor.set(end_cursor(&response, &object.name_plural));
                    loading.set(false);
                }
                Err(message) => {
                    error.set(Some(message));
                    loading.set(false);
                }
            }
        });
    };
    let load_more_scroll = load_more;

    let load_more_group = move |value: Option<String>| {
        let Some(token) = auth.token.get() else {
            return;
        };
        let Some(record_metadata) = metadata.get() else {
            return;
        };
        let Some(object) = record_metadata.objects.first().cloned() else {
            return;
        };
        let Some(cancellation) = active_scan.get_untracked() else {
            return;
        };
        let Some(page) = kanban_group_pages
            .get()
            .into_iter()
            .find(|page| page.value == value)
        else {
            return;
        };
        let Some(after) = page.cursor.clone() else {
            return;
        };
        if loading.get() || kanban_more_group.get().is_some() {
            return;
        }
        let group_field = kanban_group_field(
            &object,
            &record_metadata.view_metadata,
            selected_view_id.get().as_deref(),
        );
        let depth = usize::from(
            columns
                .get_untracked()
                .iter()
                .any(TableField::has_many_to_one_relation)
                || field_has_many_to_one_relation(&group_field),
        );
        let group_query = KanbanGroupQuery {
            object,
            field: group_field,
            filter: applied_filter.get_untracked(),
            order_by: applied_order.get_untracked(),
            depth,
        };
        let generation = load_generation.get_untracked();
        kanban_more_group.set(Some(value.clone()));
        leptos::task::spawn_local(async move {
            let result = load_group_records_page(
                &token,
                &group_query,
                value.as_deref(),
                Some(after),
                &cancellation,
            )
            .await;
            if load_generation.get_untracked() != generation {
                return;
            }
            match result {
                Ok(next) => {
                    let existing = records.get_untracked();
                    let loaded = existing
                        .iter()
                        .filter_map(|record| record["id"].as_str())
                        .collect::<HashSet<_>>();
                    records.update(|records| {
                        records.extend(
                            next.records
                                .iter()
                                .filter(|record| {
                                    record["id"].as_str().is_none_or(|id| !loaded.contains(id))
                                })
                                .cloned(),
                        );
                    });
                    kanban_group_pages.update(|pages| {
                        if let Some(page) = pages.iter_mut().find(|page| page.value == next.value) {
                            page.cursor = next.cursor;
                        }
                    });
                    kanban_more_group.set(None);
                }
                Err(message) => {
                    error.set(Some(message));
                    kanban_more_group.set(None);
                }
            }
        });
    };
    let load_more_group = Callback::new(load_more_group);

    let open_create = move || {
        show_create.set(true);
        create_error.set(None);
        relation_options.set(HashMap::new());
        pending_uploads.set(0);
        #[cfg(target_arch = "wasm32")]
        abort_all_uploads(unattached_files, auth.token.get_untracked());
        let Some(object) = metadata
            .get()
            .and_then(|metadata| metadata.objects.first().cloned())
        else {
            create_draft.set(Map::new());
            return;
        };
        let mut draft = Map::new();
        for field in editable_fields(&object) {
            draft.insert(
                field.name.clone(),
                create_default_value(field).unwrap_or(Value::Null),
            );
        }
        create_draft.set(draft);
        let Some(token) = auth.token.get() else {
            return;
        };
        crate::app::spawn_scoped(async move {
            match load_relation_options(&token, &object).await {
                Ok(options) => relation_options.set(options),
                Err(message) => create_error.set(Some(message)),
            }
        });
    };

    Effect::new(move || {
        if query.get().get("create").is_some() {
            open_create();
        }
    });

    let submit_create = move || {
        if pending_uploads.get_untracked() > 0 {
            create_error.set(Some(String::from(
                "Wait for file uploads to finish before creating this record.",
            )));
            return;
        }
        let Some(token) = auth.token.get() else {
            return;
        };
        let Some(object) = metadata
            .get()
            .and_then(|metadata| metadata.objects.first().cloned())
        else {
            return;
        };
        let fields = create_fields.get_untracked();
        let data = create_payload(&fields, &create_draft.get_untracked());
        creating.set(true);
        create_error.set(None);
        crate::app::spawn_scoped(async move {
            match create_record(&token, &object, Value::Object(data)).await {
                Ok(_) => {
                    creating.set(false);
                    show_create.set(false);
                    create_draft.set(Map::new());
                    relation_options.set(HashMap::new());
                    unattached_files.set(Vec::new());
                    revision.update(|revision| *revision += 1);
                }
                Err(message) => {
                    creating.set(false);
                    create_error.set(Some(message));
                    #[cfg(target_arch = "wasm32")]
                    abort_uploads_missing_from_draft(
                        unattached_files,
                        &create_draft.get_untracked(),
                        Some(token.clone()),
                    );
                }
            }
        });
    };

    let plural = move || params.get().get("plural").unwrap_or_default();
    let merge_object = Signal::derive(move || {
        let current_plural = params.get().get("plural").unwrap_or_default();
        metadata
            .get()
            .and_then(|metadata| object_for_route(&metadata.objects, &current_plural))
    });
    let initial_merge_records = Signal::derive(move || selected_records.get());
    let can_merge_object_access = access.clone();
    let can_merge_routed_object = merge_object;
    let can_merge = Memo::new(move |_| {
        can_merge_routed_object.get().is_some_and(|object| {
            object_allows_merge(&can_merge_object_access.permissions.get(), &object)
        })
    });
    let table_state = RecordTableState {
        columns,
        can_merge,
        selected_records,
    };
    let can_merge_selected_access = access.clone();
    let can_merge_selected = Memo::new(move |_| {
        let Some(object) = merge_object.get() else {
            return false;
        };
        !selection_permissions_loading.get()
            && selection_allows_merge(
                &can_merge_selected_access.permissions.get(),
                &object,
                &selected_records.get(),
            )
    });
    let selection_access_denied_access = access.clone();
    let selection_access_denied = Memo::new(move |_| {
        let selected = selected_records.get();
        let Some(object) = merge_object.get() else {
            return false;
        };
        !selection_permissions_loading.get()
            && selected.len() >= 2
            && object_allows_merge(&selection_access_denied_access.permissions.get(), &object)
            && !selection_allows_merge(
                &selection_access_denied_access.permissions.get(),
                &object,
                &selected,
            )
    });
    let all_visible_selected = Memo::new(move |_| {
        records.with(|visible| {
            !visible.is_empty()
                && visible.iter().all(|record| {
                    let Some(id) = record["id"].as_str() else {
                        return false;
                    };
                    selected_records.with(|selected| {
                        selected.iter().any(|item| item["id"].as_str() == Some(id))
                    })
                })
        })
    });
    let refresh_selection = StoredValue::new_local({
        let refresh_auth = auth.clone();
        let routed_object = merge_object;
        move |records: Vec<Value>| {
            let Some(object) = routed_object.get_untracked() else {
                selected_records.set(records);
                selection_permissions_error.set(Some("Object metadata is unavailable".to_string()));
                selection_permissions_loading.set(false);
                return;
            };
            selection_permissions_error.set(None);
            refresh_selection_permissions(
                selected_records,
                selection_permission_generation,
                selection_permissions_loading,
                selection_permissions_error,
                object,
                refresh_auth.token.get_untracked(),
                records,
            );
        }
    });
    let on_select_all = UnsyncCallback::new(move |checked: bool| {
        let visible = records.get_untracked();
        let visible_ids = visible
            .iter()
            .filter_map(|record| record["id"].as_str())
            .map(str::to_string)
            .collect::<HashSet<_>>();
        let mut selected = selected_records.get_untracked();
        if checked {
            for record in &visible {
                let Some(id) = record["id"].as_str() else {
                    continue;
                };
                if selected.iter().any(|item| item["id"].as_str() == Some(id)) {
                    continue;
                }
                if selected.len() == MAX_MERGE_RECORDS {
                    break;
                }
                selected.push(record.clone());
            }
        } else {
            selected.retain(|record| {
                record["id"]
                    .as_str()
                    .is_none_or(|id| !visible_ids.contains(id))
            });
        }
        refresh_selection.with_value(|refresh| refresh(selected));
    });
    let on_row_toggle = UnsyncCallback::new(move |(record, checked): (Value, bool)| {
        let id = record["id"].as_str().unwrap_or_default().to_string();
        let mut selected = selected_records.get_untracked();
        if checked {
            if selected.len() < MAX_MERGE_RECORDS
                && !selected
                    .iter()
                    .any(|item| item["id"].as_str() == Some(id.as_str()))
            {
                selected.push(record);
            }
        } else {
            selected.retain(|item| item["id"].as_str() != Some(id.as_str()));
        }
        refresh_selection.with_value(|refresh| refresh(selected));
    });
    let on_row_activate = UnsyncCallback::new(move |path: String| {
        navigate.with_value(|navigate| navigate(&path, Default::default()));
    });
    let on_add_column = Callback::new(move |_: ()| {
        show_columns.set(true);
    });
    let on_add_new_record = Callback::new(move |_: ()| {
        open_create();
    });
    let on_merge_success = Callback::new(move |_: String| {
        selected_records.set(Vec::new());
        selection_permission_generation.update(|generation| *generation += 1);
        selection_permissions_loading.set(false);
        revision.update(|revision| *revision = next_merge_refresh_revision(*revision));
    });
    let merge_open_signal = merge_open;
    let merge_navigate = navigate;
    let merge_object_for_route = merge_object;
    let on_open_merged = Callback::new(move |record_id: String| {
        merge_open_signal.set(false);
        if let Some(object) = merge_object_for_route.get_untracked() {
            let path = crate::record_merge::merged_record_path(&object.name_singular, &record_id);
            merge_navigate.with_value(|navigate| navigate(&path, Default::default()));
        }
    });
    let title = move || {
        metadata
            .get()
            .and_then(|metadata| {
                metadata
                    .objects
                    .first()
                    .map(|object| object.label_plural.clone())
            })
            .filter(|label| !label.is_empty())
            .unwrap_or_else(plural)
    };
    let create_label = move || {
        metadata
            .get()
            .and_then(|metadata| {
                metadata
                    .objects
                    .first()
                    .map(|object| object.label_singular.clone())
            })
            .filter(|label| !label.is_empty())
            .map(|label| format!("Add {}", label.to_lowercase()))
            .unwrap_or_else(|| String::from("Add record"))
    };
    let label_name = move || {
        metadata
            .get()
            .and_then(|metadata| {
                let object = metadata.objects.first()?;
                object
                    .label_identifier_field()
                    .map(|field| field_label(field).to_string())
            })
            .filter(|label| !label.is_empty())
            .unwrap_or_else(|| String::from("Record"))
    };
    let icon = move || -> AnyView {
        match plural().as_str() {
            "companies" => view! { <IconBuildingSkyscraper size=20 /> }.into_any(),
            _ => view! { <IconUsers size=20 /> }.into_any(),
        }
    };
    let rows = move || {
        records.with(|records| virtual_rows(records, scroll_top.get(), viewport_height.get()))
    };
    let table_style = move || table_grid_style(&columns.get());
    let alternate = move || {
        metadata
            .get()
            .and_then(|metadata| {
                metadata
                    .objects
                    .first()
                    .cloned()
                    .map(|object| (object, metadata.view_metadata.clone()))
            })
            .map(|(object, view_metadata)| {
                alternate_view(
                    view_type.get(),
                    records.get(),
                    object,
                    view_metadata,
                    selected_view_id.get().as_deref(),
                    KanbanViewOptions {
                        group_counts: kanban_group_counts.get(),
                        group_pages: kanban_group_pages.get(),
                        loading_group: kanban_more_group.get(),
                        on_load_more: load_more_group,
                        on_drop_success: on_kanban_drop_success,
                        relation_group_labels: kanban_relation_group_labels.get(),
                        token: auth.token.get(),
                    },
                )
            })
            .unwrap_or_else(|| view! { <span /> }.into_any())
    };
    let named_views = Memo::new(move |_| {
        metadata
            .get()
            .map(|metadata| {
                let Some(object) = metadata.objects.first() else {
                    return Vec::<MinimalView>::new();
                };
                metadata
                    .view_metadata
                    .views
                    .iter()
                    .filter(|view| {
                        view.object_metadata_id == object.id
                            && (view.key.is_some() || !view.name.ends_with("RecordPageFields"))
                    })
                    .cloned()
                    .collect::<Vec<_>>()
            })
            .unwrap_or_default()
    });
    let selected_view_label = Memo::new(move |_| {
        selected_view_id
            .get()
            .and_then(|id| named_views.get().into_iter().find(|view| view.id == id))
            .map(|view| view.name)
            .filter(|name| !name.is_empty())
            .unwrap_or_else(|| String::from("All"))
    });
    let can_persist_view_changes = Memo::new(move |_| {
        let has_views = auth
            .user
            .get()
            .as_ref()
            .map(front_core::access_context::PermissionContext::from_current_user)
            .map(|permissions| {
                permissions.allows(front_core::access_context::PermissionFlag::Views)
            })
            .unwrap_or(false);
        if has_views {
            return true;
        }
        let Some(view_id) = selected_view_id.get() else {
            return false;
        };
        let Some(caller) = auth.user.get().and_then(|user| {
            user["currentUserWorkspace"]["id"]
                .as_str()
                .map(str::to_string)
        }) else {
            return false;
        };
        metadata
            .get()
            .and_then(|metadata| {
                metadata
                    .view_metadata
                    .views
                    .iter()
                    .find(|view| view.id == view_id)
                    .cloned()
            })
            .map(|view| {
                view.visibility == "UNLISTED"
                    && view.created_by_user_workspace_id.as_deref() == Some(caller.as_str())
            })
            .unwrap_or(false)
    });
    let column_choices = Memo::new(move |_| {
        let Some(metadata) = metadata.get() else {
            return Vec::new();
        };
        let Some(object) = metadata.objects.first() else {
            return Vec::new();
        };
        let visible = selected_view_id
            .get()
            .map(|view_id| {
                metadata
                    .view_metadata
                    .view_fields
                    .iter()
                    .filter(|field| field.view_id == view_id && field.is_visible && field.is_active)
                    .map(|field| field.field_metadata_id.clone())
                    .collect::<Vec<_>>()
            })
            .unwrap_or_default();
        object
            .fields_list
            .iter()
            .filter(|field| is_field_supported(field))
            .map(|field| {
                (
                    field.id.clone(),
                    field_label(field).to_string(),
                    visible.contains(&field.id),
                )
            })
            .collect::<Vec<_>>()
    });
    let toggle_column = Callback::new(move |field_id: String| {
        let Some(token) = auth.token.get_untracked() else {
            return;
        };
        let Some(record_metadata) = metadata.get_untracked() else {
            return;
        };
        let Some(view_id) = selected_view_id.get_untracked() else {
            error.set(Some(
                "Select a view before changing the visible columns".to_string(),
            ));
            return;
        };
        let Some((_, _, is_visible)) = column_choices
            .get()
            .into_iter()
            .find(|(id, _, _)| *id == field_id)
        else {
            return;
        };
        let view_metadata = record_metadata.view_metadata.clone();
        let cache = metadata_cache_for_columns.clone();
        saving_columns.set(true);
        error.set(None);
        leptos::task::spawn_local(async move {
            let result =
                set_view_field_visibility(&token, &view_id, &field_id, !is_visible, &view_metadata)
                    .await;
            saving_columns.set(false);
            match result {
                Ok(()) => {
                    cache.invalidate();
                    revision.update(|revision| *revision += 1);
                }
                Err(message) => error.set(Some(message)),
            }
        });
    });
    let filterable_fields = RwSignal::new(Vec::<FieldMetadata>::new());
    Effect::new(move |_| {
        let fields = metadata
            .get()
            .and_then(|metadata| metadata.objects.first().cloned())
            .map(|object| {
                object
                    .fields_list
                    .into_iter()
                    .filter(|field| {
                        field.is_active && !FilterOperator::allowed_for(field).is_empty()
                    })
                    .collect::<Vec<_>>()
            })
            .unwrap_or_default();
        filterable_fields.set(fields);
    });
    let add_filter_rule = move |_| {
        let Some(field) = filterable_fields.get().first().cloned() else {
            return;
        };
        let operator = FilterOperator::allowed_for(&field)
            .first()
            .copied()
            .unwrap_or(FilterOperator::Eq);
        filter_rules.update(|rules| {
            rules.push(FilterRule {
                field: field.name.clone(),
                operator,
                value: String::new(),
            });
        });
    };
    let update_filter_rule = Callback::new(move |(index, rule): (usize, FilterRule)| {
        filter_rules.update(|rules| {
            if let Some(current) = rules.get_mut(index) {
                *current = rule;
            }
        });
    });
    let remove_filter_rule = Callback::new(move |index: usize| {
        filter_rules.update(|rules| {
            if index < rules.len() {
                rules.remove(index);
            }
        });
    });
    let select_view = move |label: String| {
        if label == "Rename view" {
            if let Some(view) = selected_view_id.get_untracked() {
                rename_view_name.set(
                    named_views
                        .get()
                        .into_iter()
                        .find(|candidate| candidate.id == view)
                        .map(|candidate| candidate.name.clone())
                        .unwrap_or_default(),
                );
                rename_view_open.set(true);
                show_views.set(false);
            }
            return;
        }
        if label == "Move view up" || label == "Move view down" {
            let Some(view_id) = selected_view_id.get_untracked() else {
                return;
            };
            let Some(token) = auth.token.get_untracked() else {
                return;
            };
            let Some(record_metadata) = metadata.get_untracked() else {
                return;
            };
            let Some(object) = record_metadata.objects.first().cloned() else {
                return;
            };
            let mut ordered = record_metadata
                .view_metadata
                .views
                .iter()
                .filter(|view| view.object_metadata_id == object.id)
                .cloned()
                .collect::<Vec<_>>();
            ordered.sort_by(|left, right| {
                left.position
                    .partial_cmp(&right.position)
                    .unwrap_or(std::cmp::Ordering::Equal)
                    .then_with(|| left.id.cmp(&right.id))
            });
            let Some(index) = ordered.iter().position(|view| view.id == view_id) else {
                return;
            };
            let target = if label == "Move view up" {
                match index.checked_sub(1) {
                    Some(target) => target,
                    None => return,
                }
            } else {
                match index.checked_add(1) {
                    Some(target) if target < ordered.len() => target,
                    _ => return,
                }
            };
            let current_position = ordered[index].position;
            let target_position = ordered[target].position;
            let target_id = ordered[target].id.clone();
            let cache = metadata_cache_for_sort.get_value();
            leptos::task::spawn_local(async move {
                let moved = move_view(&token, &view_id, target_position).await;
                let swapped = if moved.is_ok() {
                    move_view(&token, &target_id, current_position).await
                } else {
                    moved
                };
                match swapped {
                    Ok(()) => {
                        cache.invalidate();
                        revision.update(|revision| *revision += 1);
                    }
                    Err(message) => error.set(Some(message)),
                }
            });
            show_views.set(false);
            return;
        }
        if label == "Create view" {
            new_view_type.set(view_type.get());
            create_view_open.set(true);
            show_views.set(false);
            return;
        }
        if let Some(view) = named_views
            .get()
            .into_iter()
            .find(|view| view.name == label)
        {
            selected_view_id.set(Some(view.id.clone()));
            let kind = RecordViewType::parse(&view.view_type);
            view_type.set(kind);
            write_storage(&format!("nudge.viewId.{}", plural()), &view.id);
            write_storage(&format!("nudge.view.{}", plural()), kind.as_str());
            if let Some(metadata) = metadata.get() {
                if let Some(object) = metadata.objects.first() {
                    columns.set(table_fields(
                        object,
                        &metadata.view_metadata,
                        Some(view.id.as_str()),
                    ));
                }
            }
        } else {
            let kind = match label.as_str() {
                "Kanban" => RecordViewType::Kanban,
                "Calendar" => RecordViewType::Calendar,
                "List" => RecordViewType::List,
                _ => RecordViewType::Table,
            };
            selected_view_id.set(None);
            remove_storage(&format!("nudge.viewId.{}", plural()));
            view_type.set(kind);
            write_storage(&format!("nudge.view.{}", plural()), kind.as_str());
        }
        show_views.set(false);
        revision.update(|revision| *revision += 1);
    };
    let submit_rename_view = Callback::new(move |_: ()| {
        let name = rename_view_name.get_untracked().trim().to_string();
        if name.is_empty() || renaming_view.get_untracked() {
            return;
        }
        let Some(view_id) = selected_view_id.get_untracked() else {
            return;
        };
        let Some(token) = auth.token.get_untracked() else {
            return;
        };
        let cache = metadata_cache_for_sort.get_value();
        renaming_view.set(true);
        error.set(None);
        leptos::task::spawn_local(async move {
            match rename_view(&token, &view_id, &name).await {
                Ok(()) => {
                    rename_view_open.set(false);
                    rename_view_name.set(String::new());
                    cache.invalidate();
                    revision.update(|revision| *revision += 1);
                }
                Err(message) => error.set(Some(message)),
            }
            renaming_view.set(false);
        });
    });
    let submit_create_view = Callback::new(move |_: ()| {
        let name = new_view_name.get_untracked();
        let name = name.trim().to_string();
        if name.is_empty() || creating_view.get_untracked() {
            return;
        }
        let Some(token) = auth.token.get_untracked() else {
            return;
        };
        let Some(record_metadata) = metadata.get_untracked() else {
            return;
        };
        let Some(object) = record_metadata.objects.first().cloned() else {
            return;
        };
        let stored_view_id = read_storage(&format!("nudge.viewId.{}", plural()));
        let Some(source) = preferred_view(
            &record_metadata,
            &object,
            selected_view_id.get_untracked().as_deref(),
            stored_view_id.as_deref(),
        )
        .cloned() else {
            error.set(Some(
                "This object has no view to copy settings from yet".to_string(),
            ));
            return;
        };
        let kind = new_view_type.get_untracked();
        let main_group_by_field_metadata_id = if kind == RecordViewType::Kanban {
            let field =
                kanban_group_field(&object, &record_metadata.view_metadata, Some(&source.id));
            let groupable = field.field_type == "SELECT" || is_many_to_one_group_field(&field);
            if !groupable {
                error.set(Some(String::from(
                    "Kanban views require a selectable or many-to-one group-by field",
                )));
                return;
            }
            Some(field.id)
        } else {
            None
        };
        let is_private = new_view_private.get_untracked();
        creating_view.set(true);
        error.set(None);
        let view_metadata = record_metadata.view_metadata.clone();
        let cache = metadata_cache_for_create.clone();
        crate::app::spawn_scoped(async move {
            let result = create_view_from_current(
                &token,
                &source,
                &name,
                kind.as_str(),
                is_private,
                main_group_by_field_metadata_id.as_deref(),
                &view_metadata,
            )
            .await;
            creating_view.set(false);
            match result {
                Ok(view) => {
                    let id = view["id"].as_str().unwrap_or_default().to_string();
                    selected_view_id.set(Some(id.clone()));
                    view_type.set(kind);
                    write_storage(&format!("nudge.viewId.{}", plural()), &id);
                    write_storage(&format!("nudge.view.{}", plural()), kind.as_str());
                    create_view_open.set(false);
                    new_view_name.set(String::new());
                    cache.invalidate();
                    revision.update(|revision| *revision += 1);
                }
                Err(message) => error.set(Some(message)),
            }
        });
    });

    view! {
        <div class="record-index">
            {move || metadata.get().and_then(|metadata| metadata.objects.first().map(|object| {
                let label = object.label_plural.clone();
                view! { <PageTitle title=move || label.clone() /> }
            }))}
            <header class="record-index-header">
                <div class="record-title">{move || icon()}<h1>{title}</h1><span class="record-count">{move || total_count.get()}</span></div>
                <div class="record-actions">
                    <button class="t-button" data-variant="outline" data-color="neutral" data-size="md"
                        on:click=move |_| show_filters.set(!show_filters.get())>
                        <IconSearch size=16 />"Search"
                    </button>
                    <button class="t-button" data-variant="outline" data-color="neutral" data-size="md"
                        on:click=move |_| show_filters.set(!show_filters.get())>
                        <IconFilter size=16 />"Filter"
                    </button>
                    <button class="t-button" data-variant="solid" data-color="accent" data-size="md"
                        on:click=move |_| open_create()>
                        <IconPlus size=16 />{create_label}
                    </button>
                </div>
            </header>
            <Show when=move || view_type.get() == RecordViewType::Table && !selected_records.with(|records| records.is_empty()) fallback=|| view! { <span /> }>
                <div class="record-selection-toolbar" role="status" aria-live="polite">
                    <span>{move || format!("{} selected", selected_records.with(|records| records.len()))}</span>
                    <Show when=move || selected_records.with(|records| records.len() == MAX_MERGE_RECORDS) fallback=|| view! { <span /> }>
                        <span class="merge-progress-label">{format!("Up to {MAX_MERGE_RECORDS} records per merge")}</span>
                    </Show>
                    <div class="record-selection-toolbar-actions">
                        <button
                            type="button"
                            class="t-button"
                            data-variant="outline"
                            data-color="neutral"
                            data-size="sm"
                            on:click=move |_| refresh_selection.with_value(|refresh| refresh(Vec::new()))
                        >
                            "Clear selection"
                        </button>
                        <Show when=move || can_merge_selected.get() fallback=|| view! { <span /> }>
                            <button
                                type="button"
                                class="t-button"
                                data-variant="solid"
                                data-color="accent"
                                data-size="md"
                                disabled=move || loading.get()
                                on:click=move |_| merge_open.set(true)
                            >
                                "Merge selected"
                            </button>
                        </Show>
                    </div>
                    {move || selection_permissions_loading.get().then(|| view! { <span role="status">"Checking record permissions..."</span> })}
                    {move || selection_permissions_error.get().map(|message| view! { <div class="record-error" role="alert">{message}</div> })}
                    {move || selection_access_denied.get().then(|| view! { <div class="record-error" role="alert">"Every selected record must allow both update and permanent delete to merge."</div> })}
                </div>
            </Show>
            <Show when=move || rename_view_open.get() fallback=|| view! { <span /> }>
                <form class="record-create-view" on:submit=move |event| {
                    event.prevent_default();
                    submit_rename_view.run(());
                }>
                    <label>"Name"</label>
                    <input
                        class="t-input"
                        placeholder="View name"
                        aria-label="View name"
                        bind:value=rename_view_name
                    />
                    <button
                        class="t-button"
                        type="submit"
                        data-variant="solid"
                        data-color="accent"
                        data-size="md"
                        disabled=move || renaming_view.get() || rename_view_name.get().trim().is_empty()
                    >
                        {move || if renaming_view.get() { "Saving..." } else { "Save" }}
                    </button>
                    <button
                        class="t-button"
                        type="button"
                        data-variant="outline"
                        data-color="neutral"
                        data-size="md"
                        on:click=move |_| {
                            rename_view_open.set(false);
                            rename_view_name.set(String::new());
                        }
                    >
                        "Cancel"
                    </button>
                </form>
            </Show>
            <Show when=move || show_filters.get() fallback=|| view! { <span /> }>
                <form class="record-filter-bar" on:submit=move |event| {
                    event.prevent_default();
                    applied_search.set(search.get());
                    let rules = filter_rules.get();
                    let Some(view_id) = selected_view_id.get_untracked() else {
                        applied_filters.set(rules);
                        return;
                    };
                    if !can_persist_view_changes.get_untracked() {
                        applied_filters.set(rules);
                        return;
                    }
                    let Some(token) = auth.token.get_untracked() else {
                        applied_filters.set(rules);
                        return;
                    };
                    let Some(record_metadata) = metadata.get_untracked() else {
                        applied_filters.set(rules);
                        return;
                    };
                    let Some(object) = record_metadata.objects.first().cloned() else {
                        applied_filters.set(rules);
                        return;
                    };
                    let (payloads, unsupported) = view_filter_payloads(&object, &rules);
                    let view_metadata = record_metadata.view_metadata.clone();
                    let cache = metadata_cache_for_filters.get_value();
                    leptos::task::spawn_local(async move {
                        match set_view_filters(&token, &view_id, &payloads, &view_metadata).await {
                            Ok(()) => {
                                applied_filters.set(Vec::new());
                                cache.invalidate();
                                revision.update(|revision| *revision += 1);
                                if !unsupported.is_empty() {
                                    error.set(Some(format!(
                                        "These filters stay for this session only: {}",
                                        unsupported.join(", ")
                                    )));
                                }
                            }
                            Err(message) => error.set(Some(message)),
                        }
                    });
                }>
                    <IconSearch size=16 />
                    <input class="t-input" placeholder=move || format!("Search by {}", label_name()) bind:value=search />
                    <select class="record-sort" on:change=move |event| {
                        let value = event
                            .target()
                            .and_then(|target| target.dyn_into::<web_sys::HtmlSelectElement>().ok())
                            .map(|select| select.value())
                            .unwrap_or_default();
                        let selected_sort = RecordSort::parse(&value);
                        sort.set(selected_sort);
                        let Some(token) = auth.token.get_untracked() else {
                            return;
                        };
                        let Some(record_metadata) = metadata.get_untracked() else {
                            return;
                        };
                        let Some(view_id) = selected_view_id.get_untracked() else {
                            return;
                        };
                        let Some(object) = record_metadata.objects.first().cloned() else {
                            return;
                        };
                        let field_name = match selected_sort {
                            RecordSort::Newest | RecordSort::Oldest => "createdAt",
                            _ => object
                                .label_identifier_field()
                                .map(|field| field.name.as_str())
                                .unwrap_or("name"),
                        };
                        let Some(field) = object.fields_list.iter().find(|field| field.name == field_name) else {
                            return;
                        };
                        let direction = match selected_sort {
                            RecordSort::NameDesc | RecordSort::Newest => "DESC",
                            _ => "ASC",
                        };
                        let field_metadata_id = field.id.clone();
                        let view_metadata = record_metadata.view_metadata.clone();
                        let cache = metadata_cache_for_sort.get_value();
                        leptos::task::spawn_local(async move {
                            match set_view_sort(
                                &token,
                                &view_id,
                                &field_metadata_id,
                                direction,
                                &view_metadata,
                            )
                            .await
                            {
                                Ok(()) => {
                                    cache.invalidate();
                                    revision.update(|revision| *revision += 1);
                                }
                                Err(message) => error.set(Some(message)),
                            }
                        });
                    }>
                        <option value="nameAsc" selected=true>{move || format!("{} A-Z", label_name())}</option>
                        <option value="nameDesc">{move || format!("{} Z-A", label_name())}</option>
                        <option value="newest">"Newest first"</option>
                        <option value="oldest">"Oldest first"</option>
                    </select>
                    <div class="record-filter-rules">
                        <For each=move || filter_rules.get().into_iter().enumerate() key=|(index, _)| *index let((index, rule))>
                            <FilterRuleRow
                                index=index
                                rule=rule
                                fields=filterable_fields
                                on_change=update_filter_rule
                                on_remove=remove_filter_rule
                            />
                        </For>
                        <button
                            type="button"
                            class="t-button"
                            data-variant="outline"
                            data-color="neutral"
                            data-size="md"
                            on:click=move |_| add_filter_rule(())
                        >
                            "Add filter"
                        </button>
                    </div>
                    <button class="t-button" type="submit" data-variant="solid" data-color="accent" data-size="md">"Apply"</button>
                </form>
            </Show>
            <div class="view-picker">
                <button node_ref=view_trigger_ref class="view-picker-trigger" aria-expanded=move || if show_views.get() { "true" } else { "false" } on:click=move |_| show_views.set(!show_views.get())>
                    {move || view_type_icon(view_type.get())}
                    <span>{move || selected_view_label.get()}</span>
                    <span class="view-picker-count">{"· "}{move || total_count.get()}</span>
                    <IconChevronDown size=14 />
                </button>
                <For
                    each=move || [(view_type.get(), selected_view_id.get(), named_views.get().len(), revision.get())]
                    key=|state| format!("{state:?}")
                    let(_)
                >
                    <Menu
                        open=show_views
                        trigger_ref=view_trigger_ref
                        aria_label="View type"
                        on_close=move |_| show_views.set(false)
                        on_select=select_view
                        items={
                            let mut items = named_views
                                .get()
                                .into_iter()
                                .map(|view| MenuItemDef {
                                    selected: selected_view_id.get().as_ref() == Some(&view.id),
                                    icon: Some(match view.view_type.as_str() {
                                        "KANBAN" => "layout-kanban",
                                        "CALENDAR" => "calendar",
                                        "LIST" => "layout-list",
                                        _ => "table",
                                    }),
                                    ..MenuItemDef::new(&view.name)
                                })
                                .collect::<Vec<_>>();
                            items.extend([
                                MenuItemDef {
                                    selected: view_type.get() == RecordViewType::Table,
                                    icon: Some("table"),
                                    ..MenuItemDef::new("Table")
                                },
                                MenuItemDef {
                                    selected: view_type.get() == RecordViewType::Kanban,
                                    icon: Some("layout-kanban"),
                                    ..MenuItemDef::new("Kanban")
                                },
                                MenuItemDef {
                                    selected: view_type.get() == RecordViewType::Calendar,
                                    icon: Some("calendar"),
                                    ..MenuItemDef::new("Calendar")
                                },
                                MenuItemDef {
                                    selected: view_type.get() == RecordViewType::List,
                                    icon: Some("layout-list"),
                                    ..MenuItemDef::new("List")
                                },
                            ]);
                            if can_persist_view_changes.get() {
                                items.push(MenuItemDef {
                                    icon: Some("plus"),
                                    ..MenuItemDef::new("Create view")
                                });
                            }
                            if selected_view_id.get().is_some() && can_persist_view_changes.get() {
                                items.push(MenuItemDef {
                                    icon: Some("pencil"),
                                    ..MenuItemDef::new("Rename view")
                                });
                                items.push(MenuItemDef {
                                    icon: Some("arrow-up"),
                                    ..MenuItemDef::new("Move view up")
                                });
                                items.push(MenuItemDef {
                                    icon: Some("arrow-down"),
                                    ..MenuItemDef::new("Move view down")
                                });
                            }
                            items
                        }
                    />
                </For>
            </div>
            <div class="view-picker">
                <button node_ref=columns_trigger_ref class="view-picker-trigger" aria-label="Columns" aria-expanded=move || if show_columns.get() { "true" } else { "false" } disabled=move || saving_columns.get() || !can_persist_view_changes.get() on:click=move |_| show_columns.set(!show_columns.get())>
                    <IconColumns3 size=14 />
                    <span>"Columns"</span>
                    <IconChevronDown size=14 />
                </button>
                <For
                    each=move || [column_choices.get()]
                    key=|choices| format!("{choices:?}")
                    let(_)
                >
                    <Menu
                        open=show_columns
                        trigger_ref=columns_trigger_ref
                        aria_label="Columns"
                        on_close=move |_| show_columns.set(false)
                        on_select=toggle_column
                        items={
                            column_choices
                                .get()
                                .into_iter()
                                .map(|(id, label, is_visible)| MenuItemDef {
                                    selected: is_visible,
                                    ..MenuItemDef::with_value(&label, &id)
                                })
                                .collect::<Vec<_>>()
                        }
                    />
                </For>
            </div>
            <Show when=move || create_view_open.get() fallback=|| view! { <span /> }>
                <form class="record-create-view" on:submit=move |event| {
                    event.prevent_default();
                    submit_create_view.run(());
                }>
                    <label>"Name"</label>
                    <input
                        class="t-input"
                        placeholder="My view"
                        aria-label="New view name"
                        bind:value=new_view_name
                    />
                    <label class="record-create-view-private">
                        <input
                            type="checkbox"
                            checked=move || new_view_private.get()
                            on:change=move |event| {
                                let checked = event
                                    .target()
                                    .and_then(|target| target.dyn_into::<web_sys::HtmlInputElement>().ok())
                                    .map(|input| input.checked())
                                    .unwrap_or(false);
                                new_view_private.set(checked);
                            }
                        />
                        "Private"
                    </label>
                    <label>"Type"</label>
                    <select
                        aria-label="New view type"
                        prop:value=move || new_view_type.get().as_str()
                        on:change=move |event| {
                            let value = event
                                .target()
                                .and_then(|target| target.dyn_into::<web_sys::HtmlSelectElement>().ok())
                                .map(|select| select.value())
                                .unwrap_or_default();
                            new_view_type.set(RecordViewType::parse(&value));
                        }
                    >
                        <option value="TABLE">"Table"</option>
                        <option value="KANBAN">"Kanban"</option>
                        <option value="CALENDAR">"Calendar"</option>
                        <option value="LIST">"List"</option>
                    </select>
                    <button
                        class="t-button"
                        type="submit"
                        data-variant="solid"
                        data-color="accent"
                        data-size="md"
                        disabled=move || creating_view.get() || new_view_name.get().trim().is_empty()
                    >
                        {move || if creating_view.get() { "Creating..." } else { "Create view" }}
                    </button>
                    <button
                        class="t-button"
                        type="button"
                        data-variant="outline"
                        data-color="neutral"
                        data-size="md"
                        on:click=move |_| {
                            create_view_open.set(false);
                            new_view_name.set(String::new());
                        }
                    >
                        "Cancel"
                    </button>
                </form>
            </Show>
            {move || error.get().map(|message| view! { <div class="record-error" role="alert">{message}</div> })}
            <Show
                when=move || !loading.get() && (!records.with(|records| records.is_empty()) || view_type.get() == RecordViewType::Kanban)
                fallback=move || view! {
                    <div class="record-loading">
                        <div data-empty-state=move || (!loading.get()).then_some("")>
                        {move || if loading.get() { "Loading records..." } else { "No records found" }}
                        </div>
                    </div>
                }
            >
                <Show when=move || view_type.get() == RecordViewType::Table fallback=alternate>
                <div class="record-table" role="table" aria-label="Records" style=table_style>
                    {move || record_table_head(table_state, all_visible_selected, on_select_all, on_add_column)}
                    <div class="record-table-body" role="rowgroup"
                        style=move || format!("height: {}px", records.with(|records| records.len()) * ROW_HEIGHT)
                        on:scroll=move |event| {
                            let Some(target) = event.target().and_then(|target| target.dyn_into::<web_sys::Element>().ok()) else {
                                return;
                            };
                            scroll_top.set(target.scroll_top() as usize);
                            viewport_height.set(target.client_height() as usize);
                            if target.scroll_top() + target.client_height() >= target.scroll_height() - 600 {
                                load_more_scroll();
                            }
                        }>
                        <For each=rows key=|(index, _)| *index let((index, record))>
                            {
                                let row_plural = plural();
                                record_table_row(index, record, row_plural, table_state, on_row_activate, on_row_toggle)
                            }
                        </For>
                    </div>
                    {move || record_table_add_new(columns.get().len(), on_add_new_record)}
                    {move || record_table_aggregates(table_state, records, total_count)}
                </div>
                <div class="record-pagination">
                    <span>{move || format!("Showing {} of {}", records.with(|records| records.len()), total_count.get())}</span>
                    <button class="t-button" data-variant="outline" data-color="neutral" data-size="md"
                        disabled=move || loading.get() || cursor.get().is_none() on:click=move |_| load_more()>
                        {move || if loading.get() { "Loading..." } else { "Load more" }}
                    </button>
                </div>
                </Show>
            </Show>
            <Modal
                title=move || create_label()
                open=show_create
                on_open_change=move |next| {
                    if next || pending_uploads.get_untracked() == 0 {
                        show_create.set(next);
                    }
                }
                footer=ChildrenFn::to_children(move || view! {
                    <button type="button" form="record-create-form" class="t-button" data-variant="outline" data-color="neutral" data-size="md"
                        disabled=move || pending_uploads.get().gt(&0) on:click=move |_| show_create.set(false)>"Cancel"</button>
                    <button type="submit" form="record-create-form" class="t-button" data-variant="solid" data-color="accent" data-size="md"
                        disabled=move || creating.get() || (pending_uploads.get() > 0)>
                        {move || if creating.get() { "Creating..." } else if pending_uploads.get() > 0 { "Uploading..." } else { "Create" }}
                    </button>
                })
            >
                <form id="record-create-form" class="create-form" on:submit=move |event| {
                    event.prevent_default();
                    submit_create();
                }>
                    <For each=move || create_fields.get() key=|field| if field.id.is_empty() { field.name.clone() } else { field.id.clone() } let(field)>
                        <RecordFieldEditor field=field draft=create_draft relation_options=relation_options.get() pending_uploads=pending_uploads unattached_files=unattached_files />
                    </For>
                    {move || create_error.get().map(|message| view! { <div class="record-error" role="alert">{message}</div> })}
                </form>
            </Modal>
            <RecordMergeDialog
                object=merge_object
                initial_records=initial_merge_records
                open=merge_open
                on_merge_success=on_merge_success
                on_open_merged=on_open_merged
            />
        </div>
    }
}

pub(crate) fn text_filter(object: &ObjectMetadata, query: &str) -> Option<Value> {
    let query = query.trim();
    if query.is_empty() {
        return None;
    }
    let pattern = format!("%{query}%");
    let mut predicates = Vec::new();
    for field in searchable_fields(object) {
        push_text_filter(field, &pattern, None, &mut predicates);
    }
    match predicates.len() {
        0 => None,
        1 => predicates.pop(),
        _ => Some(serde_json::json!({"or": predicates})),
    }
}

fn push_text_filter(
    field: &FieldMetadata,
    pattern: &str,
    relation_prefix: Option<&str>,
    predicates: &mut Vec<Value>,
) {
    let mut leaf = Map::new();
    leaf.insert(String::from("ilike"), Value::String(pattern.to_string()));
    let value = match field.field_type.as_str() {
        "FULL_NAME" => {
            for subfield in ["firstName", "lastName"] {
                let value = serde_json::json!({
                    (field.name.as_str()): { (subfield): {"ilike": pattern}}
                });
                if let Some(prefix) = relation_prefix {
                    predicates.push(serde_json::json!({ (prefix): value}));
                } else {
                    predicates.push(value);
                }
            }
            return;
        }
        "EMAILS" => serde_json::json!({ (field.name.as_str()): {"primaryEmail": leaf}}),
        "LINKS" => serde_json::json!({ (field.name.as_str()): {"primaryLinkUrl": leaf}}),
        "PHONES" => serde_json::json!({ (field.name.as_str()): {"primaryPhoneNumber": leaf}}),
        "RELATION" => {
            let Some(label) = field
                .relation
                .as_ref()
                .and_then(|relation| relation.target_object_metadata.label_identifier_field())
            else {
                return;
            };
            let mut nested = Vec::new();
            push_text_filter(label, pattern, Some(&field.name), &mut nested);
            predicates.extend(nested);
            return;
        }
        "TEXT" | "VARCHAR" | "SELECT" | "MULTI_SELECT" | "UUID" => {
            serde_json::json!({ (field.name.as_str()): leaf})
        }
        _ => return,
    };
    if let Some(prefix) = relation_prefix {
        predicates.push(serde_json::json!({ (prefix): value}));
    } else {
        predicates.push(value);
    }
}

fn create_payload(fields: &[FieldMetadata], draft: &Map<String, Value>) -> Map<String, Value> {
    let mut data = Map::new();
    for field in fields {
        let relation = field
            .relation
            .as_ref()
            .is_some_and(|relation| relation.relation_type == "MANY_TO_ONE");
        let id_field = format!("{}Id", field.name);
        let value = if relation {
            draft
                .get(&id_field)
                .or_else(|| draft.get(&field.name).and_then(|value| value.get("id")))
                .cloned()
                .unwrap_or(Value::Null)
        } else {
            let value = draft
                .get(&field.name)
                .cloned()
                .unwrap_or_else(|| create_default_value(field).unwrap_or(Value::Null));
            if field.field_type == "FILES" {
                front_core::file_upload::sanitize_files_field_value(&value)
            } else {
                value
            }
        };
        if !is_empty_value(&value) {
            data.insert(
                if relation {
                    id_field
                } else {
                    field.name.clone()
                },
                value,
            );
        }
    }
    data
}

fn is_empty_value(value: &Value) -> bool {
    match value {
        Value::Null => true,
        Value::String(value) => value.trim().is_empty(),
        Value::Array(values) => values.is_empty(),
        Value::Object(values) => values.values().all(is_empty_value),
        _ => false,
    }
}

fn order_by(object: &ObjectMetadata, sort: RecordSort) -> Option<Value> {
    let mut entries = turn_sorts_into_order_by(object, &sort.sort_fields(object));
    if entries.is_empty() {
        entries = get_order_by_field_for_object(object, None);
    }
    Some(Value::Array(entries))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rendered_dom::rendered_nodes;
    use front_core::projection::FieldMetadata;
    use front_core::projection::RelationMetadata;

    fn metadata_field(name: &str, field_type: &str) -> FieldMetadata {
        FieldMetadata {
            id: name.to_string(),
            name: name.to_string(),
            label: name.to_string(),
            field_type: field_type.to_string(),
            is_active: true,
            is_searchable: true,
            ..Default::default()
        }
    }

    #[test]
    fn preferred_view_uses_selected_then_stored_then_index_and_rejects_foreign_ids() {
        let object = ObjectMetadata {
            id: "person-id".to_string(),
            name_singular: "person".to_string(),
            name_plural: "people".to_string(),
            ..Default::default()
        };
        let metadata = RecordMetadata {
            objects: vec![object.clone()],
            view_metadata: RecordViewMetadata {
                views: vec![
                    MinimalView {
                        id: "index".to_string(),
                        name: "All people".to_string(),
                        view_type: "TABLE".to_string(),
                        key: Some("INDEX".to_string()),
                        object_metadata_id: "person-id".to_string(),
                        position: 0.0,
                        icon: "IconList".to_string(),
                        visibility: "WORKSPACE".to_string(),
                        ..Default::default()
                    },
                    MinimalView {
                        id: "stored".to_string(),
                        name: "Stored".to_string(),
                        view_type: "KANBAN".to_string(),
                        key: None,
                        object_metadata_id: "person-id".to_string(),
                        position: 1.0,
                        ..Default::default()
                    },
                    MinimalView {
                        id: "selected".to_string(),
                        name: "Selected".to_string(),
                        view_type: "CALENDAR".to_string(),
                        key: None,
                        object_metadata_id: "person-id".to_string(),
                        position: 2.0,
                        ..Default::default()
                    },
                    MinimalView {
                        id: "foreign".to_string(),
                        name: "Foreign".to_string(),
                        view_type: "TABLE".to_string(),
                        key: None,
                        object_metadata_id: "company-id".to_string(),
                        position: 3.0,
                        ..Default::default()
                    },
                ],
                view_fields: Vec::new(),
                view_filters: Vec::new(),
                view_sorts: Vec::new(),
                view_groups: Vec::new(),
            },
        };
        assert_eq!(
            preferred_view(&metadata, &object, Some("selected"), Some("stored"))
                .map(|view| view.id.as_str()),
            Some("selected")
        );
        assert_eq!(
            preferred_view(&metadata, &object, Some("foreign"), Some("stored"))
                .map(|view| view.id.as_str()),
            Some("stored")
        );
        assert_eq!(
            preferred_view(&metadata, &object, None, None).map(|view| view.id.as_str()),
            Some("index")
        );
    }

    #[test]
    fn ad_hoc_kanban_keeps_kanban_type_when_index_is_only_the_metadata_fallback() {
        let object = ObjectMetadata {
            id: "person-id".to_string(),
            name_singular: "person".to_string(),
            name_plural: "people".to_string(),
            ..Default::default()
        };
        let metadata = RecordMetadata {
            objects: vec![object.clone()],
            view_metadata: RecordViewMetadata {
                views: vec![MinimalView {
                    id: "index".to_string(),
                    name: "All people".to_string(),
                    view_type: "TABLE".to_string(),
                    key: Some("INDEX".to_string()),
                    object_metadata_id: "person-id".to_string(),
                    ..Default::default()
                }],
                ..Default::default()
            },
        };

        assert_eq!(
            preferred_view(&metadata, &object, None, None).map(|view| view.id.as_str()),
            Some("index")
        );
        let explicit = explicit_view(&metadata, &object, None, None);
        assert!(explicit.is_none());
        assert_eq!(
            resolved_view_type(explicit, RecordViewType::Kanban),
            RecordViewType::Kanban
        );
    }

    fn company_metadata() -> ObjectMetadata {
        ObjectMetadata {
            id: String::from("company"),
            name_singular: String::from("company"),
            name_plural: String::from("companies"),
            label_singular: String::from("Company"),
            label_plural: String::from("Companies"),
            label_identifier_field_metadata_id: Some(String::from("name")),
            duplicate_criteria: None,
            fields_list: vec![
                metadata_field("name", "TEXT"),
                metadata_field("domainName", "LINKS"),
                metadata_field("address", "ADDRESS"),
                metadata_field("createdAt", "DATE_TIME"),
                metadata_field("position", "POSITION"),
            ],
            ..Default::default()
        }
    }

    fn person_metadata() -> ObjectMetadata {
        let company = company_metadata();
        let relation = FieldMetadata {
            relation: Some(RelationMetadata {
                relation_type: String::from("MANY_TO_ONE"),
                target_object_metadata: Box::new(company),
            }),
            ..metadata_field("company", "RELATION")
        };
        ObjectMetadata {
            id: String::from("person"),
            name_singular: String::from("person"),
            name_plural: String::from("people"),
            label_singular: String::from("Person"),
            label_plural: String::from("People"),
            label_identifier_field_metadata_id: Some(String::from("name")),
            duplicate_criteria: None,
            fields_list: vec![
                metadata_field("name", "FULL_NAME"),
                metadata_field("emails", "EMAILS"),
                relation,
                metadata_field("createdAt", "DATE_TIME"),
                metadata_field("position", "POSITION"),
            ],
            ..Default::default()
        }
    }

    #[test]
    fn company_search_uses_a_case_insensitive_contains() {
        let filter = text_filter(&company_metadata(), "Acme").unwrap();
        let predicates = filter["or"].as_array().unwrap();
        assert!(predicates.iter().any(|predicate| {
            predicate["name"]["ilike"] == "%Acme%" && predicate["name"].get("startsWith").is_none()
        }));
    }

    #[test]
    fn an_empty_search_sends_no_filter_at_all() {
        assert!(text_filter(&person_metadata(), "   ").is_none());
        assert!(text_filter(&company_metadata(), "").is_none());
    }

    #[test]
    fn virtual_table_reuses_at_most_two_hundred_forty_slots() {
        let (start, end) = virtual_range(32_000, 600, 10_000);
        assert_eq!(start, 840);
        assert_eq!(end - start, ROW_SLOT_COUNT);
    }

    #[test]
    fn record_rows_activate_with_enter_and_space_keys() {
        assert!(is_row_activation_key("Enter"));
        assert!(is_row_activation_key(" "));
        assert!(!is_row_activation_key("Tab"));
        assert!(!is_row_activation_key("Escape"));
    }

    #[test]
    fn row_keyboard_activation_is_skipped_for_inner_controls() {
        assert!(row_keydown_activates("Enter", false));
        assert!(row_keydown_activates(" ", false));
        assert!(!row_keydown_activates("Tab", false));
        assert!(!row_keydown_activates("Escape", false));
        assert!(!row_keydown_activates("Enter", true));
        assert!(!row_keydown_activates(" ", true));
    }

    fn table_column(name: &str, field_type: &str) -> TableField {
        table_column_sized(name, field_type, 150, None)
    }

    fn table_column_sized(
        name: &str,
        field_type: &str,
        width: usize,
        aggregate_operation: Option<&str>,
    ) -> TableField {
        TableField {
            field: metadata_field(name, field_type),
            width,
            aggregate_operation: aggregate_operation.map(str::to_string),
        }
    }

    fn rendered_record_table() -> String {
        let owner = Owner::default();
        owner.with(|| {
            let columns = RwSignal::new(vec![
                table_column_sized("name", "FULL_NAME", 210, None),
                table_column("company", "RELATION"),
            ]);
            let records = RwSignal::new(vec![serde_json::json!({
                "id": "person-1",
                "name": {"firstName": "Ada", "lastName": "Lovelace"}
            })]);
            let can_merge = Memo::new(|_| true);
            let all_visible_selected = Memo::new(|_| false);
            let on_select_all = UnsyncCallback::new(|_: bool| {});
            let on_activate = UnsyncCallback::new(|_: String| {});
            let on_toggle = UnsyncCallback::new(|_: (Value, bool)| {});
            let on_add_column = Callback::new(|_: ()| {});
            let on_add_new = Callback::new(|_: ()| {});
            let selected_records = RwSignal::new(Vec::<Value>::new());
            let state = RecordTableState {
                columns,
                can_merge,
                selected_records,
            };
            Memo::new(move |_| {
                let head =
                    record_table_head(state, all_visible_selected, on_select_all, on_add_column);
                let row = record_table_row(
                    0,
                    serde_json::json!({
                        "id": "person-1",
                        "name": {"firstName": "Ada", "lastName": "Lovelace"}
                    }),
                    String::from("people"),
                    state,
                    on_activate,
                    on_toggle,
                );
                view! {
                    <div class="record-table" role="table" aria-label="Records">
                        {head}
                        <div class="record-table-body" role="rowgroup">{row}</div>
                        {record_table_add_new(columns.get_untracked().len(), on_add_new)}
                        {record_table_aggregates(state, records, RwSignal::new(1_i64))}
                    </div>
                }
                .into_view()
                .to_html()
            })
            .get_untracked()
        })
    }

    #[test]
    fn the_column_header_carries_the_field_icon_before_the_label() {
        let owner = Owner::default();
        let html = owner.with(|| {
            let mut emails = metadata_field("emails", "EMAILS");
            emails.icon = Some(String::from("IconMail"));
            let columns = RwSignal::new(vec![TableField {
                field: emails,
                width: 150,
                aggregate_operation: None,
            }]);
            let can_merge = Memo::new(|_| true);
            let all_visible_selected = Memo::new(|_| false);
            let on_select_all = UnsyncCallback::new(|_: bool| {});
            let on_add_column = Callback::new(|_: ()| {});
            let state = RecordTableState {
                columns,
                can_merge,
                selected_records: RwSignal::new(Vec::<Value>::new()),
            };
            Memo::new(move |_| {
                let head =
                    record_table_head(state, all_visible_selected, on_select_all, on_add_column);
                view! {
                    <div class="record-table" role="table" aria-label="Records">
                        {head}
                    </div>
                }
                .into_view()
                .to_html()
            })
            .get_untracked()
        });
        let nodes = rendered_nodes(&html);
        let icon = nodes
            .iter()
            .find(|node| node.has_class("tabler-icon-mail"))
            .expect("rendered field icon");
        assert_eq!(icon.tag, "svg");
        assert!(nodes.iter().any(|node| node.has_class("record-column-icon")
            && node.parent_has_class("record-column-head")
            && node.has_ancestor_role("columnheader")));
        let icon_at = html.find("tabler-icon-mail").expect("icon markup");
        let label_at = html.find("emails").expect("column label");
        assert!(icon_at < label_at, "the icon must precede the column label");
    }

    #[test]
    fn rendered_record_table_has_a_complete_accessible_table_tree() {
        let html = rendered_record_table();
        let nodes = rendered_nodes(&html);
        let table = nodes
            .iter()
            .find(|node| node.role.as_deref() == Some("table"))
            .expect("rendered record table");
        let head = nodes
            .iter()
            .find(|node| node.has_class("record-table-head"))
            .expect("rendered table head");
        let body = nodes
            .iter()
            .find(|node| node.has_class("record-table-body"))
            .expect("rendered table body");
        let row = nodes
            .iter()
            .find(|node| node.has_class("record-row-link"))
            .expect("rendered table row");

        assert_eq!(table.tag, "div");
        assert_eq!(table.attribute("aria-label"), Some("Records"));
        assert_eq!(head.role.as_deref(), Some("row"));
        assert_eq!(head.parent_role.as_deref(), Some("table"));
        assert_eq!(body.role.as_deref(), Some("rowgroup"));
        assert_eq!(body.parent_role.as_deref(), Some("table"));
        assert_eq!(row.role.as_deref(), Some("row"));
        assert_eq!(row.parent_role.as_deref(), Some("rowgroup"));
        assert_eq!(row.attribute("tabindex"), Some("0"));
        assert_eq!(
            nodes
                .iter()
                .filter(|node| node.role.as_deref() == Some("columnheader"))
                .count(),
            4
        );
        assert_eq!(
            nodes
                .iter()
                .filter(|node| node.role.as_deref() == Some("cell"))
                .count(),
            12
        );
        assert!(nodes.iter().all(|node| {
            node.role.as_deref() != Some("columnheader")
                || node.parent_role.as_deref() == Some("row")
        }));
        assert!(nodes.iter().all(|node| {
            node.role.as_deref() != Some("cell") || node.parent_role.as_deref() == Some("row")
        }));
    }

    #[test]
    fn the_grid_tracks_the_view_sizes_of_every_visible_column() {
        let columns = vec![
            table_column_sized("name", "FULL_NAME", 210, None),
            table_column("emails", "EMAILS"),
            table_column("createdAt", "DATE_TIME"),
        ];
        assert_eq!(
            table_grid_style(&columns),
            "--record-columns: 32px 210px 150px 150px 32px; --record-min-width: 574px;"
        );
    }

    #[test]
    fn a_table_without_columns_keeps_the_flanking_tracks() {
        assert_eq!(
            table_grid_style(&[]),
            "--record-columns: 32px 32px; --record-min-width: 64px;"
        );
    }

    #[test]
    fn every_column_header_offers_a_resize_separator_and_the_row_ends_with_add_column() {
        let html = rendered_record_table();
        let nodes = rendered_nodes(&html);
        let separators = nodes
            .iter()
            .filter(|node| node.has_class("record-column-resize"))
            .collect::<Vec<_>>();
        assert!(separators
            .iter()
            .all(|node| node.parent_role.as_deref() == Some("columnheader")
                && node.attribute("role") == Some("separator")
                && node.attribute("aria-orientation") == Some("vertical")));
        let positions = separators
            .iter()
            .map(|node| node.attribute("data-position"))
            .collect::<Vec<_>>();
        assert_eq!(
            positions,
            vec![Some("end"), Some("start"), Some("end"), Some("start")],
            "the first column has no leading separator and the add column cell keeps one"
        );
        let add_column = nodes
            .iter()
            .find(|node| node.has_class("record-table-add-column"))
            .expect("add column header cell");
        assert_eq!(add_column.role.as_deref(), Some("columnheader"));
        assert!(nodes
            .iter()
            .any(|node| node.attribute("aria-label") == Some("Add column")
                && node.parent_role.as_deref() == Some("columnheader")));
    }

    #[test]
    fn the_grid_adds_a_new_record_row_and_an_aggregate_row_under_the_records() {
        let html = rendered_record_table();
        let nodes = rendered_nodes(&html);
        let add_new = nodes
            .iter()
            .find(|node| node.has_class("record-table-add-new"))
            .expect("add new row");
        assert_eq!(add_new.role.as_deref(), Some("row"));
        assert_eq!(add_new.parent_role.as_deref(), Some("table"));
        let aggregates = nodes
            .iter()
            .find(|node| node.has_class("record-table-aggregates"))
            .expect("aggregate row");
        assert_eq!(aggregates.role.as_deref(), Some("row"));
        assert_eq!(aggregates.parent_role.as_deref(), Some("table"));
        assert!(html.contains("Add New"));
        assert!(
            html.contains("record-table-add-new"),
            "the add new row is rendered"
        );
        assert!(
            html.find("record-table-add-new") < html.find("record-table-aggregates"),
            "the aggregate row follows the add new row"
        );
        assert!(
            html.find("record-table-body") < html.find("record-table-add-new"),
            "both rows sit under the records"
        );
        assert!(
            html.contains("Calculate"),
            "a column without an aggregate operation offers to calculate"
        );
    }

    #[test]
    fn an_aggregate_column_renders_the_operation_label_and_the_value() {
        let owner = Owner::default();
        let html = owner.with(|| {
            let columns = RwSignal::new(vec![
                table_column_sized("emails", "EMAILS", 150, Some("COUNT_UNIQUE_VALUES")),
                table_column_sized("phones", "PHONES", 150, Some("PERCENTAGE_EMPTY")),
            ]);
            let records = RwSignal::new(vec![
                serde_json::json!({ "emails": { "primaryEmail": "ada@example.com" } }),
                serde_json::json!({ "emails": { "primaryEmail": "ada@example.com" } }),
            ]);
            let state = RecordTableState {
                columns,
                can_merge: Memo::new(|_| false),
                selected_records: RwSignal::new(Vec::<Value>::new()),
            };
            Memo::new(move |_| {
                record_table_aggregates(state, records, RwSignal::new(2_i64))
                    .into_view()
                    .to_html()
            })
            .get_untracked()
        });
        assert!(html.contains("Unique of emails"));
        assert!(html.contains("Empty of phones"));
        assert!(
            html.contains("record-aggregate-value\">1<"),
            "both rows share one email: {html}"
        );
        assert!(html.contains("record-aggregate-value\">100%<"));
        assert!(!html.contains("Calculate"));
    }

    #[test]
    fn rendered_record_row_keeps_a_focusable_checkbox_cell() {
        let html = rendered_record_table();
        let nodes = rendered_nodes(&html);
        let checkboxes = nodes
            .iter()
            .filter(|node| node.attribute("type") == Some("checkbox"))
            .collect::<Vec<_>>();
        let header_checkbox = checkboxes
            .iter()
            .find(|checkbox| checkbox.attribute("aria-label") == Some("Select visible records"))
            .expect("rendered header checkbox");
        let row_checkbox = checkboxes
            .iter()
            .find(|checkbox| checkbox.attribute("aria-label") == Some("Select record person-1"))
            .expect("rendered row checkbox");

        assert_eq!(checkboxes.len(), 2);
        assert_eq!(header_checkbox.tag, "input");
        assert_eq!(header_checkbox.parent_role.as_deref(), Some("columnheader"));
        assert_eq!(row_checkbox.tag, "input");
        assert_eq!(row_checkbox.parent_role.as_deref(), Some("cell"));
    }

    #[test]
    fn virtual_table_clamps_the_last_window_to_the_record_count() {
        let (start, end) = virtual_range(319_968, 600, 10_000);
        assert_eq!(start, 9_839);
        assert_eq!(end, 10_000);
    }

    #[test]
    fn virtual_rows_preserve_the_visible_slice_and_original_indices() {
        let records = (0..10_000)
            .map(|index| serde_json::json!({"id": index}))
            .collect::<Vec<_>>();
        let rows = virtual_rows(&records, 300 * ROW_HEIGHT, 600);

        assert_eq!(rows.len(), ROW_SLOT_COUNT);
        for (offset, (index, record)) in rows.iter().enumerate() {
            let expected_index = 140 + offset;
            assert_eq!(*index, expected_index);
            assert_eq!(record, &records[expected_index]);
        }
    }

    #[test]
    fn person_search_uses_the_upstream_composite_filter_shape() {
        let filter = text_filter(&person_metadata(), "Ada").unwrap();
        let predicates = filter["or"].as_array().unwrap();
        assert!(predicates
            .iter()
            .any(|predicate| { predicate["name"]["firstName"]["ilike"] == "%Ada%" }));
        assert!(predicates
            .iter()
            .any(|predicate| { predicate["emails"]["primaryEmail"]["ilike"] == "%Ada%" }));
        assert!(predicates
            .iter()
            .any(|predicate| { predicate["company"]["name"]["ilike"] == "%Ada%" }));
    }

    #[test]
    fn custom_label_metadata_drives_search_sort_and_payloads() {
        let object = ObjectMetadata {
            id: String::from("note-id"),
            name_singular: String::from("note"),
            name_plural: String::from("notes"),
            label_identifier_field_metadata_id: Some(String::from("title-id")),
            fields_list: vec![
                FieldMetadata {
                    id: String::from("title-id"),
                    name: String::from("title"),
                    label: String::from("Title"),
                    field_type: String::from("TEXT"),
                    is_active: true,
                    is_searchable: true,
                    ..Default::default()
                },
                metadata_field("name", "TEXT"),
                metadata_field("createdAt", "DATE_TIME"),
            ],
            ..Default::default()
        };
        assert_eq!(
            text_filter(&object, "Roadmap"),
            Some(serde_json::json!({"or": [
                {"title": {"ilike": "%Roadmap%"}},
                {"name": {"ilike": "%Roadmap%"}}
            ]}))
        );
        assert_eq!(
            order_by(&object, RecordSort::NameAsc),
            Some(serde_json::json!([
                {"title": "AscNullsLast"}
            ]))
        );
        let draft = serde_json::json!({
            "title": "Roadmap",
            "name": {"firstName": "", "lastName": ""},
            "empty": null
        })
        .as_object()
        .unwrap()
        .clone();
        assert_eq!(
            create_payload(&object.fields_list, &draft),
            serde_json::from_value::<Map<String, Value>>(serde_json::json!({
                "title": "Roadmap"
            }))
            .unwrap()
        );
    }

    #[test]
    fn create_payload_uses_relation_join_columns_only() {
        let target = ObjectMetadata {
            id: String::from("company-id"),
            name_singular: String::from("company"),
            name_plural: String::from("companies"),
            fields_list: vec![metadata_field("name", "TEXT")],
            ..Default::default()
        };
        let relation = FieldMetadata {
            name: String::from("company"),
            label: String::from("Company"),
            field_type: String::from("RELATION"),
            relation: Some(RelationMetadata {
                relation_type: String::from("MANY_TO_ONE"),
                target_object_metadata: Box::new(target),
            }),
            ..Default::default()
        };
        let draft = serde_json::json!({
            "companyId": "company-1",
            "company": {"id": "company-1", "name": "Acme"}
        })
        .as_object()
        .unwrap()
        .clone();
        assert_eq!(
            create_payload(&[relation], &draft),
            Map::from_iter([(
                String::from("companyId"),
                Value::String(String::from("company-1"))
            )])
        );
    }

    #[test]
    fn create_payload_includes_uploaded_files_and_omits_empty_file_fields() {
        let files_field = metadata_field("attachments", "FILES");
        let uploaded_files = serde_json::json!([{
            "fileId": "file-1",
            "label": "contract.pdf",
            "extension": "pdf",
            "url": "/file/files-field/file-1"
        }]);
        let draft = serde_json::json!({"attachments": uploaded_files})
            .as_object()
            .unwrap()
            .clone();

        assert_eq!(
            create_payload(std::slice::from_ref(&files_field), &draft)["attachments"],
            serde_json::json!([{"fileId": "file-1", "label": "contract.pdf"}])
        );
        assert!(
            !create_payload(std::slice::from_ref(&files_field), &Map::new())
                .contains_key("attachments")
        );
        assert!(!create_payload(
            &[files_field],
            &Map::from_iter([(String::from("attachments"), serde_json::json!([]))])
        )
        .contains_key("attachments"));
    }

    #[test]
    fn person_name_sort_expands_to_the_composite_sub_fields() {
        let ascending = order_by(&person_metadata(), RecordSort::NameAsc).unwrap();
        assert_eq!(
            ascending,
            serde_json::json!([
                { "name": { "firstName": "AscNullsLast" } },
                { "name": { "lastName": "AscNullsLast" } },
                { "position": "AscNullsFirst" }
            ])
        );
        let descending = order_by(&person_metadata(), RecordSort::NameDesc).unwrap();
        assert_eq!(
            descending,
            serde_json::json!([
                { "name": { "firstName": "DescNullsLast" } },
                { "name": { "lastName": "DescNullsLast" } },
                { "position": "AscNullsFirst" }
            ])
        );
    }

    #[test]
    fn scalar_name_sort_keeps_a_single_order_leaf() {
        assert_eq!(
            order_by(&company_metadata(), RecordSort::NameAsc).unwrap(),
            serde_json::json!([{"name": "AscNullsLast"}, {"position": "AscNullsFirst"}])
        );
        assert_eq!(
            order_by(&company_metadata(), RecordSort::NameDesc).unwrap(),
            serde_json::json!([{"name": "DescNullsLast"}, {"position": "AscNullsFirst"}])
        );
    }

    #[test]
    fn recency_sorts_keep_nulls_last_in_both_directions() {
        let note = ObjectMetadata {
            name_singular: String::from("note"),
            name_plural: String::from("notes"),
            fields_list: vec![metadata_field("createdAt", "DATE_TIME")],
            ..Default::default()
        };
        assert_eq!(
            order_by(&note, RecordSort::Newest).unwrap(),
            serde_json::json!([{"createdAt": "DescNullsLast"}])
        );
        assert_eq!(
            order_by(&note, RecordSort::Oldest).unwrap(),
            serde_json::json!([{"createdAt": "AscNullsLast"}])
        );
    }

    #[test]
    fn event_registration_reuses_the_loading_filter_and_order() {
        let person = person_metadata();
        let order_by = order_by(&person, RecordSort::NameDesc);
        let signature =
            record_operation_signature(&person, text_filter(&person, "Ada"), order_by.clone());
        assert_eq!(signature.object_name_singular, "person");
        assert_eq!(signature.variables.filter, text_filter(&person, "Ada"));
        assert_eq!(signature.variables.order_by, order_by);
        assert_eq!(signature.variables.limit, Some(200));
    }

    #[test]
    fn the_name_sort_expands_from_the_person_full_name_metadata_type() {
        assert_eq!(
            order_by(&person_metadata(), RecordSort::NameAsc).unwrap(),
            serde_json::json!([
                {"name": {"firstName": "AscNullsLast"}},
                {"name": {"lastName": "AscNullsLast"}},
                {"position": "AscNullsFirst"}
            ])
        );
    }

    #[test]
    fn the_name_sort_stays_scalar_when_the_label_field_is_text() {
        assert_eq!(
            order_by(&company_metadata(), RecordSort::NameDesc).unwrap(),
            serde_json::json!([
                {"name": "DescNullsLast"},
                {"position": "AscNullsFirst"}
            ])
        );
    }

    #[test]
    fn recency_sorts_follow_the_created_at_metadata_type() {
        let company = company_metadata();
        assert_eq!(
            order_by(&company, RecordSort::Newest).unwrap(),
            serde_json::json!([
                {"createdAt": "DescNullsLast"},
                {"position": "AscNullsFirst"}
            ])
        );
        assert_eq!(
            order_by(&company, RecordSort::Oldest).unwrap(),
            serde_json::json!([
                {"createdAt": "AscNullsLast"},
                {"position": "AscNullsFirst"}
            ])
        );
    }

    #[test]
    fn a_relation_sort_follows_the_related_label_identifier() {
        let sorts = vec![RecordSortField::new("company", ViewSortDirection::Desc)];
        assert_eq!(
            turn_sorts_into_order_by(&person_metadata(), &sorts),
            vec![
                serde_json::json!({"company": {"name": "DescNullsLast"}}),
                serde_json::json!({"position": "AscNullsFirst"})
            ]
        );
    }

    #[test]
    fn an_unresolvable_label_sort_falls_back_to_the_position_order() {
        let note = ObjectMetadata {
            name_singular: String::from("note"),
            name_plural: String::from("notes"),
            label_singular: String::from("Note"),
            label_plural: String::from("Notes"),
            duplicate_criteria: None,
            fields_list: vec![
                metadata_field("title", "TEXT"),
                metadata_field("position", "POSITION"),
            ],
            ..Default::default()
        };
        assert_eq!(
            order_by(&note, RecordSort::NameAsc).unwrap(),
            serde_json::json!([{"position": "AscNullsFirst"}])
        );
    }

    #[test]
    fn an_object_without_any_orderable_field_defaults_to_created_at_desc() {
        let application = ObjectMetadata {
            name_singular: String::from("application"),
            name_plural: String::from("applications"),
            label_singular: String::from("Application"),
            label_plural: String::from("Applications"),
            duplicate_criteria: None,
            fields_list: vec![metadata_field("id", "UUID")],
            ..Default::default()
        };
        assert_eq!(
            order_by(&application, RecordSort::NameAsc).unwrap(),
            serde_json::json!([{"createdAt": "DescNullsLast"}])
        );
    }

    #[test]
    fn stale_registration_generations_and_stream_sessions_are_ignored() {
        let session = EventStreamSession {
            event_stream_id: String::from("stream-1"),
            base_url: String::from("http://localhost"),
            token: String::from("token"),
        };
        assert!(registration_is_current(2, 2, Some(&session), &session));
        assert!(!registration_is_current(1, 2, Some(&session), &session));
        let replacement = EventStreamSession {
            event_stream_id: String::from("stream-2"),
            ..session.clone()
        };
        assert!(!registration_is_current(2, 2, Some(&replacement), &session));
        assert!(!registration_is_current(2, 2, None, &session));
    }
}
