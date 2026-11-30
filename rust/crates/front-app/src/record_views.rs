use std::collections::BTreeMap;
use std::collections::HashMap;
use std::sync::Arc;

use front_core::metadata_store::RecordViewMetadata;
use front_core::projection::FieldMetadata;
use front_core::projection::ObjectMetadata;
use front_core::record_fields::display_field_value;
use front_core::record_fields::fields_for_view;
use front_core::record_fields::index_fields;
use front_ui::icons::IconCalendar;
use front_ui::icons::IconChevronLeft;
use front_ui::icons::IconChevronRight;
use front_ui::icons::IconLayoutKanban;
use front_ui::icons::IconLayoutList;
use front_ui::icons::IconTable;
use js_sys::Date;
use leptos::prelude::*;
use leptos_router::components::A;
use serde_json::json;
use serde_json::Value;
use wasm_bindgen::JsCast;
use web_sys::DragEvent;

use crate::app::AuthState;
use crate::records::update_record;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RecordViewType {
    Table,
    Kanban,
    Calendar,
    List,
}

#[derive(Clone)]
pub struct KanbanViewOptions {
    pub group_counts: Vec<(Option<String>, usize)>,
    pub on_drop_success: Callback<()>,
    pub token: Option<String>,
}

impl RecordViewType {
    pub fn parse(value: &str) -> Self {
        match value.to_lowercase().as_str() {
            "kanban" => Self::Kanban,
            "calendar" => Self::Calendar,
            "list" => Self::List,
            _ => Self::Table,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Table => "TABLE",
            Self::Kanban => "KANBAN",
            Self::Calendar => "CALENDAR",
            Self::List => "LIST",
        }
    }
}

pub fn view_type_icon(view_type: RecordViewType) -> AnyView {
    match view_type {
        RecordViewType::Table => view! { <IconTable size=16 /> }.into_any(),
        RecordViewType::Kanban => view! { <IconLayoutKanban size=16 /> }.into_any(),
        RecordViewType::Calendar => view! { <IconCalendar size=16 /> }.into_any(),
        RecordViewType::List => view! { <IconLayoutList size=16 /> }.into_any(),
    }
}

pub fn alternate_view(
    view_type: RecordViewType,
    records: Vec<Value>,
    object: ObjectMetadata,
    view_metadata: RecordViewMetadata,
    selected_view_id: Option<&str>,
    kanban_options: KanbanViewOptions,
) -> AnyView {
    let view_id = selected_view_id.map(str::to_string);
    match view_type {
        RecordViewType::List => {
            view! { <RecordListView records=records object=object view_metadata=view_metadata view_id=view_id /> }.into_any()
        }
        RecordViewType::Kanban => {
            view! { <RecordKanbanView records=records object=object view_metadata=view_metadata view_id=view_id group_counts=kanban_options.group_counts on_drop_success=kanban_options.on_drop_success token=kanban_options.token /> }.into_any()
        }
        RecordViewType::Calendar => {
            view! { <RecordCalendarView records=records object=object view_metadata=view_metadata view_id=view_id /> }.into_any()
        }
        RecordViewType::Table => view! { <span /> }.into_any(),
    }
}

fn label_field(object: &ObjectMetadata) -> FieldMetadata {
    object
        .label_identifier_field()
        .cloned()
        .unwrap_or_else(|| FieldMetadata {
            name: String::from("id"),
            field_type: String::from("UUID"),
            ..Default::default()
        })
}

pub(crate) fn display_record_field(record: &Value, field: &FieldMetadata) -> String {
    let value = record.get(&field.name);
    if field.field_type == "RELATION"
        && value.is_none_or(Value::is_null)
        && field
            .relation
            .as_ref()
            .is_some_and(|relation| relation.relation_type == "MANY_TO_ONE")
    {
        let id_field = format!("{}Id", field.name);
        if let Some(id) = record.get(&id_field) {
            let relation = serde_json::Map::from_iter([(id_field, id.clone())]);
            return display_field_value(field, &Value::Object(relation));
        }
    }
    display_field_value(field, value.unwrap_or(&Value::Null))
}

fn record_title(record: &Value, object: &ObjectMetadata) -> String {
    let field = label_field(object);
    let value = display_record_field(record, &field);
    if value.is_empty() {
        record["id"].as_str().unwrap_or_default().to_string()
    } else {
        value
    }
}

fn detail_fields(
    object: &ObjectMetadata,
    view_metadata: &RecordViewMetadata,
    view_id: Option<&str>,
) -> Vec<FieldMetadata> {
    view_id
        .map(|view_id| fields_for_view(object, view_metadata, view_id))
        .filter(|fields| !fields.is_empty())
        .unwrap_or_else(|| index_fields(object, view_metadata))
        .into_iter()
        .filter(|field| {
            field.name != "id"
                && object
                    .label_identifier_field()
                    .is_none_or(|label| label.name != field.name)
        })
        .cloned()
        .collect()
}

#[component]
pub fn RecordListView(
    records: Vec<Value>,
    object: ObjectMetadata,
    view_metadata: RecordViewMetadata,
    view_id: Option<String>,
) -> impl IntoView {
    let plural = RwSignal::new(object.name_plural.clone());
    let stored_object = StoredValue::new(object);
    let aria_label = stored_object.with_value(|object| object.label_plural.clone());
    let fields = stored_object
        .with_value(|object| detail_fields(object, &view_metadata, view_id.as_deref()));
    view! {
        <div class="record-list" role="list" aria-label=aria_label>
            <For each=move || records.clone() key=|record| record["id"].as_str().unwrap_or_default().to_string() let(record)>
                {
                    let record_id = record["id"].as_str().unwrap_or_default().to_string();
                    let title = stored_object.with_value(|object| record_title(&record, object));
                    let values = fields
                        .iter()
                        .map(|field| {
                            (
                                field.name.clone(),
                                display_record_field(&record, field),
                            )
                        })
                        .collect::<Vec<_>>();
                    view! {
                        <A href=move || format!("/objects/{}/{record_id}", plural.get()) attr:class="record-list-row" attr:role="listitem">
                            <span class="record-list-name">{title}</span>
                            <span class="record-list-fields">
                                <For each=move || values.clone() key=|(name, _)| name.clone() let((_, value))>
                                    <span>{value}</span>
                                </For>
                            </span>
                        </A>
                    }
                }
            </For>
        </div>
    }
}

pub(crate) fn kanban_group_field(
    object: &ObjectMetadata,
    view_metadata: &RecordViewMetadata,
    view_id: Option<&str>,
) -> FieldMetadata {
    let configured_field_id = view_id
        .and_then(|view_id| view_metadata.views.iter().find(|view| view.id == view_id))
        .and_then(|view| view.main_group_by_field_metadata_id.as_deref());
    configured_field_id
        .and_then(|field_id| object.fields_list.iter().find(|field| field.id == field_id))
        .filter(|field| field.field_type == "SELECT" && field.is_active)
        .or_else(|| {
            object
                .fields_list
                .iter()
                .find(|field| field.field_type == "SELECT" && field.is_active && !field.is_system)
        })
        .cloned()
        .unwrap_or_else(|| label_field(object))
}

#[derive(Clone)]
struct KanbanColumn {
    value: Option<String>,
    title: String,
    count: usize,
    records: Vec<Value>,
}

fn select_option(field: &FieldMetadata, value: &str) -> Option<(String, Option<String>)> {
    field
        .options
        .as_ref()?
        .as_array()?
        .iter()
        .find(|option| option.get("value").and_then(Value::as_str) == Some(value))
        .map(|option| {
            (
                option
                    .get("label")
                    .and_then(Value::as_str)
                    .unwrap_or(value)
                    .to_string(),
                option
                    .get("color")
                    .and_then(Value::as_str)
                    .map(str::to_string),
            )
        })
}

fn kanban_columns(
    records: &[Value],
    field: &FieldMetadata,
    view_metadata: &RecordViewMetadata,
    view_id: Option<&str>,
    group_counts: &[(Option<String>, usize)],
) -> Vec<KanbanColumn> {
    let hide_empty_groups = view_id
        .and_then(|view_id| view_metadata.views.iter().find(|view| view.id == view_id))
        .is_some_and(|view| view.should_hide_empty_groups);
    let mut configured_groups = view_id
        .into_iter()
        .flat_map(|view_id| {
            view_metadata
                .view_groups
                .iter()
                .filter(move |group| group.view_id == view_id && group.is_visible)
        })
        .cloned()
        .collect::<Vec<_>>();
    configured_groups.sort_by(|left, right| {
        left.position
            .partial_cmp(&right.position)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| left.id.cmp(&right.id))
    });

    let configured_values = if configured_groups.is_empty() {
        field
            .options
            .as_ref()
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(|option| option.get("value").and_then(Value::as_str))
            .map(|value| Some(value.to_string()))
            .collect::<Vec<_>>()
    } else {
        configured_groups
            .iter()
            .filter_map(|group| {
                if group.field_value.is_empty() {
                    field.is_nullable.then_some(None)
                } else {
                    select_option(field, &group.field_value)
                        .map(|_| Some(group.field_value.clone()))
                }
            })
            .collect::<Vec<_>>()
    };

    let has_empty_record = group_counts
        .iter()
        .any(|(value, count)| value.is_none() && *count > 0)
        || records.iter().any(|record| {
            record
                .get(&field.name)
                .is_none_or(|value| value.is_null() || value.as_str() == Some(""))
        });
    let mut values = configured_values;
    if field.is_nullable && has_empty_record && !values.iter().any(Option::is_none) {
        values.push(None);
    }

    let count_by_value = group_counts.iter().cloned().collect::<HashMap<_, _>>();
    let mut columns = values
        .into_iter()
        .map(|value| {
            let title = value
                .as_deref()
                .and_then(|value| select_option(field, value))
                .map(|(label, _)| label)
                .unwrap_or_else(|| String::from("No Value"));
            KanbanColumn {
                count: count_by_value.get(&value).copied().unwrap_or_default(),
                value,
                title,
                records: Vec::new(),
            }
        })
        .collect::<Vec<_>>();

    for record in records {
        let value = record
            .get(&field.name)
            .and_then(Value::as_str)
            .filter(|value| !value.is_empty())
            .map(str::to_string);
        if let Some(column) = columns.iter_mut().find(|column| column.value == value) {
            column.records.push(record.clone());
        }
    }
    if hide_empty_groups {
        columns.retain(|column| column.count > 0 || !column.records.is_empty());
    }
    columns
}

fn kanban_records_are_movable(
    object: &ObjectMetadata,
    field: &FieldMetadata,
    user: Option<&Value>,
) -> bool {
    if !object.is_ui_editable
        || object.is_remote
        || !field.is_active
        || !field.is_ui_editable
        || field.field_type != "SELECT"
    {
        return false;
    }

    let Some(permission) = user
        .and_then(|user| user.get("currentUserWorkspace"))
        .and_then(|workspace| workspace.get("objectRecordsPermissions"))
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .find(|permission| permission["objectMetadataId"].as_str() == Some(object.id.as_str()))
    else {
        return false;
    };

    let field_is_uneditable = permission["uneditableFields"]
        .as_array()
        .into_iter()
        .flatten()
        .any(|field_id| field_id.as_str() == Some(field.id.as_str()));
    if field_is_uneditable {
        return false;
    }

    permission["canUpdateAllRecords"].as_bool() == Some(true)
        || permission["rowLevelRecordsPermissions"]
            .as_array()
            .into_iter()
            .flatten()
            .any(|row_permission| row_permission["canUpdateRecords"].as_bool() == Some(true))
}

fn kanban_drop_update(field: &FieldMetadata, target: Option<String>) -> Value {
    json!({ (field.name.clone()): target })
}

#[component]
pub fn RecordKanbanView(
    records: Vec<Value>,
    object: ObjectMetadata,
    view_metadata: RecordViewMetadata,
    view_id: Option<String>,
    group_counts: Vec<(Option<String>, usize)>,
    on_drop_success: Callback<()>,
    token: Option<String>,
) -> impl IntoView {
    let auth = expect_context::<AuthState>();
    let plural = object.name_plural.clone();
    let label = label_field(&object);
    let group_field = kanban_group_field(&object, &view_metadata, view_id.as_deref());
    let user = auth.user.get();
    let can_move_records = kanban_records_are_movable(&object, &group_field, user.as_ref());
    let fields = detail_fields(&object, &view_metadata, view_id.as_deref())
        .into_iter()
        .filter(|field| field.name != group_field.name)
        .collect::<Vec<_>>();
    let columns = kanban_columns(
        &records,
        &group_field,
        &view_metadata,
        view_id.as_deref(),
        &group_counts,
    );
    let pending = RwSignal::new(false);
    let drop_error = RwSignal::new(None::<String>);
    view! {
        <div class="record-kanban" role="region" aria-label="Kanban board">
            <Show when=move || drop_error.get().is_some()>
                <p class="record-kanban-error" role="alert">{move || drop_error.get().unwrap_or_default()}</p>
            </Show>
            <For each=move || columns.clone() key=|column| column.value.clone().unwrap_or_default() let(column)>
                {
                    let target_value = column.value.clone();
                    let target_records = column.records.clone();
                    let target_count = column.count;
                    let target_title = column.title.clone();
                    let target_key = target_value.clone();
                    let records_for_drop = records.clone();
                    let object_for_drop = object.clone();
                    let field_for_drop = group_field.clone();
                    let token_for_drop = token.clone();
                    let auth_for_drop = auth.clone();
                    let pending_for_drop = pending;
                    let error_for_drop = drop_error;
                    let on_drop_success = on_drop_success;
                    let plural_for_cards = plural.clone();
                    let label_for_cards = label.clone();
                    let fields_for_cards = fields.clone();
                    view! {
                        <section class="record-kanban-column" data-kanban-value=target_key.clone()
                            on:dragover=move |event: DragEvent| {
                                if can_move_records {
                                    event.prevent_default();
                                }
                            }
                            on:drop=move |event: DragEvent| {
                                event.prevent_default();
                                if !can_move_records {
                                    return;
                                }
                                if pending_for_drop.get_untracked() {
                                    return;
                                }
                                let Some(record_id) = event.data_transfer()
                                    .and_then(|transfer| transfer.get_data("text/plain").ok())
                                else {
                                    return;
                                };
                                let Some(record) = records_for_drop.iter().find(|record| {
                                    record.get("id").and_then(Value::as_str) == Some(record_id.as_str())
                                }) else {
                                    return;
                                };
                                let current_value = record.get(&field_for_drop.name)
                                    .and_then(Value::as_str)
                                    .filter(|value| !value.is_empty())
                                    .map(str::to_string);
                                if current_value == target_value {
                                    return;
                                }
                                let Some(token) = token_for_drop.clone().or_else(|| auth_for_drop.token.get_untracked()) else {
                                    error_for_drop.set(Some(String::from("You must be signed in to move records")));
                                    return;
                                };
                                let target_value = target_value.clone();
                                let data = kanban_drop_update(&field_for_drop, target_value);
                                let object_for_request = object_for_drop.clone();
                                pending_for_drop.set(true);
                                error_for_drop.set(None);
                                crate::app::spawn_scoped(async move {
                                    match update_record(&token, &object_for_request, &record_id, data).await {
                                        Ok(_) => {
                                            pending_for_drop.set(false);
                                            on_drop_success.run(());
                                        }
                                        Err(message) => {
                                            pending_for_drop.set(false);
                                            error_for_drop.set(Some(message));
                                        }
                                    }
                                });
                            }
                        >
                            <header class="record-kanban-header">
                                <span class="record-kanban-header-option">{target_title}</span>
                                <span class="record-kanban-count">{target_count}</span>
                            </header>
                            <div class="record-kanban-cards">
                                <For each=move || target_records.clone() key=|record| record["id"].as_str().unwrap_or_default().to_string() let(record)>
                                    {
                                        let record_id = record["id"].as_str().unwrap_or_default().to_string();
                                        let href_id = record_id.clone();
                                        let title = display_record_field(&record, &label_for_cards);
                                        let values = fields_for_cards
                                            .iter()
                                            .map(|field| {
                                                (
                                                    field.name.clone(),
                                                    display_record_field(&record, field),
                                                )
                                            })
                                            .collect::<Vec<_>>();
                                        view! {
                                            <A href=format!("/objects/{}/{href_id}", plural_for_cards) attr:class="record-kanban-card" attr:draggable=can_move_records
                                                on:dragstart=move |event: DragEvent| {
                                                    if !can_move_records {
                                                        event.prevent_default();
                                                        return;
                                                    }
                                                    if let Some(transfer) = event.data_transfer() {
                                                        let _ = transfer.set_data("text/plain", &record_id);
                                                    }
                                                }
                                            >
                                                <span class="record-kanban-card-title">{title}</span>
                                                <For each=move || values.clone() key=|(name, _)| name.clone() let((_, value))>
                                                    <span class="record-kanban-card-email">{value}</span>
                                                </For>
                                            </A>
                                        }
                                    }
                                </For>
                            </div>
                        </section>
                    }
                }
            </For>
        </div>
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum CalendarLayout {
    Day,
    Week,
    Month,
}

impl CalendarLayout {
    fn parse(value: &str) -> Self {
        match value {
            "day" => Self::Day,
            "week" => Self::Week,
            _ => Self::Month,
        }
    }
}

fn parse_date(value: &str) -> Option<(i32, u32, u32)> {
    if value.len() < 10 {
        return None;
    }
    let year = value.get(0..4)?.parse().ok()?;
    let month = value.get(5..7)?.parse().ok()?;
    let day = value.get(8..10)?.parse().ok()?;
    if !(1..=12).contains(&month) || day == 0 || day > days_in_month(year, month) {
        return None;
    }
    Some((year, month, day))
}

fn current_date() -> (i32, u32, u32) {
    let date = Date::new_0();
    (
        date.get_full_year() as i32,
        date.get_month() + 1,
        date.get_date(),
    )
}

fn days_in_month(year: i32, month: u32) -> u32 {
    match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if year % 4 == 0 && (year % 100 != 0 || year % 400 == 0) => 29,
        2 => 28,
        _ => 0,
    }
}

fn days_from_civil(year: i32, month: u32, day: u32) -> i32 {
    let year = year - i32::from(month <= 2);
    let era = year.div_euclid(400);
    let year_of_era = year - era * 400;
    let adjusted_month = month as i32 + if month > 2 { -3 } else { 9 };
    let day_of_year = (153 * adjusted_month + 2) / 5 + day as i32 - 1;
    let day_of_era = year_of_era * 365 + year_of_era / 4 - year_of_era / 100 + day_of_year;
    era * 146097 + day_of_era - 719468
}

fn civil_from_days(mut days: i32) -> (i32, u32, u32) {
    days += 719468;
    let era = days.div_euclid(146097);
    let day_of_era = days - era * 146097;
    let year_of_era =
        (day_of_era - day_of_era / 1460 + day_of_era / 36524 - day_of_era / 146096) / 365;
    let mut year = year_of_era + era * 400;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let month_prime = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * month_prime + 2) / 5 + 1;
    let month = month_prime + if month_prime < 10 { 3 } else { -9 };
    year += i32::from(month <= 2);
    (year, month as u32, day as u32)
}

fn shift_days(date: (i32, u32, u32), amount: i32) -> (i32, u32, u32) {
    civil_from_days(days_from_civil(date.0, date.1, date.2) + amount)
}

fn shift_months(date: (i32, u32, u32), amount: i32) -> (i32, u32, u32) {
    let month_index = date.0 * 12 + date.1 as i32 - 1 + amount;
    let year = month_index.div_euclid(12);
    let month = month_index.rem_euclid(12) as u32 + 1;
    (year, month, date.2.min(days_in_month(year, month)))
}

fn month_weeks(year: i32, month: u32) -> Vec<Vec<Option<(i32, u32, u32)>>> {
    let offset = (days_from_civil(year, month, 1) + 3).rem_euclid(7) as usize;
    let total_days = days_in_month(year, month) as usize;
    let cell_count = (offset + total_days).next_multiple_of(7);
    (0..cell_count)
        .step_by(7)
        .map(|start| {
            (start..start + 7)
                .map(|index| {
                    index
                        .checked_sub(offset)
                        .filter(|day| *day < total_days)
                        .map(|day| (year, month, day as u32 + 1))
                })
                .collect()
        })
        .collect()
}

fn week_days(date: (i32, u32, u32)) -> Vec<Option<(i32, u32, u32)>> {
    let weekday = (days_from_civil(date.0, date.1, date.2) + 3).rem_euclid(7);
    let monday = shift_days(date, -weekday);
    (0..7)
        .map(|offset| Some(shift_days(monday, offset)))
        .collect()
}

fn format_date(date: (i32, u32, u32)) -> String {
    format!("{:04}-{:02}-{:02}", date.0, date.1, date.2)
}

fn calendar_date_field(object: &ObjectMetadata) -> Option<FieldMetadata> {
    object
        .fields_list
        .iter()
        .find(|field| field.is_active && matches!(field.field_type.as_str(), "DATE" | "DATE_TIME"))
        .cloned()
}

fn record_date<'a>(record: &'a Value, field: Option<&FieldMetadata>) -> Option<&'a str> {
    record
        .get(field.map_or("createdAt", |field| field.name.as_str()))
        .and_then(Value::as_str)
}

fn group_by_day(records: &[Value], field: Option<&FieldMetadata>) -> BTreeMap<String, Vec<Value>> {
    let mut groups = BTreeMap::new();
    for record in records {
        let Some(date) = record_date(record, field).and_then(parse_date) else {
            continue;
        };
        groups
            .entry(format_date(date))
            .or_insert_with(Vec::new)
            .push(record.clone());
    }
    groups
}

fn calendar_weeks(
    layout: CalendarLayout,
    selected: (i32, u32, u32),
) -> Vec<Vec<Option<(i32, u32, u32)>>> {
    match layout {
        CalendarLayout::Month => month_weeks(selected.0, selected.1),
        CalendarLayout::Week => vec![week_days(selected)],
        CalendarLayout::Day => vec![vec![Some(selected)]],
    }
}

#[component]
pub fn RecordCalendarView(
    records: Vec<Value>,
    object: ObjectMetadata,
    view_metadata: RecordViewMetadata,
    view_id: Option<String>,
) -> impl IntoView {
    let title_field = view_id
        .as_deref()
        .map(|view_id| fields_for_view(&object, &view_metadata, view_id))
        .filter(|fields| !fields.is_empty())
        .unwrap_or_else(|| index_fields(&object, &view_metadata))
        .into_iter()
        .next()
        .cloned()
        .unwrap_or_else(|| label_field(&object));
    let plural = RwSignal::new(object.name_plural.clone());
    let title_field = RwSignal::new(title_field);
    let date_field = calendar_date_field(&object);
    let initial = records
        .iter()
        .find_map(|record| record_date(record, date_field.as_ref()).and_then(parse_date))
        .unwrap_or_else(current_date);
    let selected = RwSignal::new(initial);
    let layout = RwSignal::new(CalendarLayout::Month);
    let records_by_day = Arc::new(group_by_day(&records, date_field.as_ref()));
    let month_label = move || {
        let date = selected.get();
        format!("{} {}", MONTHS[date.1 as usize - 1], date.0)
    };

    view! {
        <div class="record-calendar" role="region" aria-label="Record calendar">
            <header class="record-calendar-topbar">
                <div class="record-calendar-topbar-left">
                    <select class="record-sort" aria-label="Calendar layout" on:change=move |event| {
                        let value = event.target()
                            .and_then(|target| target.dyn_into::<web_sys::HtmlSelectElement>().ok())
                            .map(|select| select.value())
                            .unwrap_or_default();
                        layout.set(CalendarLayout::parse(&value));
                    }>
                        <option value="day">"Day"</option>
                        <option value="week">"Week"</option>
                        <option value="month" selected=true>"Month"</option>
                    </select>
                    <span class="record-calendar-month">{month_label}</span>
                </div>
                <div class="record-calendar-topbar-right">
                    <button class="app-icon-button" aria-label="Previous period" on:click=move |_| {
                        selected.update(|date| *date = match layout.get() {
                            CalendarLayout::Month => shift_months(*date, -1),
                            CalendarLayout::Week => shift_days(*date, -7),
                            CalendarLayout::Day => shift_days(*date, -1),
                        });
                    }><IconChevronLeft size=16 /></button>
                    <button class="t-button" data-variant="ghost" data-color="neutral" data-size="sm" on:click=move |_| selected.set(current_date())>"Today"</button>
                    <button class="app-icon-button" aria-label="Next period" on:click=move |_| {
                        selected.update(|date| *date = match layout.get() {
                            CalendarLayout::Month => shift_months(*date, 1),
                            CalendarLayout::Week => shift_days(*date, 7),
                            CalendarLayout::Day => shift_days(*date, 1),
                        });
                    }><IconChevronRight size=16 /></button>
                </div>
            </header>
            <div class="record-calendar-weekdays">
                <span>"Mon"</span><span>"Tue"</span><span>"Wed"</span><span>"Thu"</span><span>"Fri"</span><span>"Sat"</span><span>"Sun"</span>
            </div>
            {move || {
                let weeks = calendar_weeks(layout.get(), selected.get());
                view! {
                    <CalendarGrid weeks=weeks records_by_day=records_by_day.clone() selected=selected plural=plural.get() title_field=title_field.get() />
                }
            }}
        </div>
    }
}

#[component]
fn CalendarGrid(
    weeks: Vec<Vec<Option<(i32, u32, u32)>>>,
    records_by_day: Arc<BTreeMap<String, Vec<Value>>>,
    selected: RwSignal<(i32, u32, u32)>,
    plural: String,
    title_field: FieldMetadata,
) -> impl IntoView {
    let records_by_day = RwSignal::new(records_by_day);
    let plural = RwSignal::new(plural);
    let label = RwSignal::new(title_field);
    view! {
        <div class="record-calendar-grid">
            <For each=move || weeks.clone() key=|index| index.clone() let(week)>
                <div class="record-calendar-week">
                    <For each=move || week.clone() key=|index| *index let(date)>
                        {
                            let records_for_cell = records_by_day.get();
                            view! {
                                <div class="record-calendar-day" data-selected=move || if date.is_some_and(|date| selected.get() == date) { "true" } else { "false" }>
                                    {move || date.map(|date| {
                                        let day_records = records_for_cell.get(&format_date(date)).cloned().unwrap_or_default();
                                        view! {
                                            <span class="record-calendar-day-number">{date.2}</span>
                                            <div class="record-calendar-day-records">
                                                <For each=move || day_records.clone() key=|record| record["id"].as_str().unwrap_or_default().to_string() let(record)>
                                                    {
                                                        let record_id = record["id"].as_str().unwrap_or_default().to_string();
                                                        view! {
                                                            <A href=move || format!("/objects/{}/{record_id}", plural.get()) attr:class="record-calendar-card">
                                                                {display_record_field(&record, &label.get())}
                                                            </A>
                                                        }
                                                    }
                                                </For>
                                            </div>
                                        }
                                    })}
                                </div>
                            }
                        }
                    </For>
                </div>
            </For>
        </div>
    }
}

const MONTHS: [&str; 12] = [
    "January",
    "February",
    "March",
    "April",
    "May",
    "June",
    "July",
    "August",
    "September",
    "October",
    "November",
    "December",
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn view_type_parsing_matches_upstream_names() {
        assert_eq!(RecordViewType::parse("table"), RecordViewType::Table);
        assert_eq!(RecordViewType::parse("kanban"), RecordViewType::Kanban);
        assert_eq!(RecordViewType::parse("calendar"), RecordViewType::Calendar);
        assert_eq!(RecordViewType::parse("list"), RecordViewType::List);
        assert_eq!(RecordViewType::parse("other"), RecordViewType::Table);
    }

    #[test]
    fn view_type_names_use_the_metadata_api_enum() {
        assert_eq!(RecordViewType::parse("TABLE"), RecordViewType::Table);
        assert_eq!(RecordViewType::parse("KANBAN"), RecordViewType::Kanban);
        assert_eq!(RecordViewType::parse("CALENDAR"), RecordViewType::Calendar);
        assert_eq!(RecordViewType::parse("LIST"), RecordViewType::List);
        assert_eq!(RecordViewType::Table.as_str(), "TABLE");
        assert_eq!(RecordViewType::Kanban.as_str(), "KANBAN");
        assert_eq!(RecordViewType::Calendar.as_str(), "CALENDAR");
        assert_eq!(RecordViewType::List.as_str(), "LIST");
    }

    #[test]
    fn month_grid_starts_on_monday_and_clamps_the_month() {
        let weeks = month_weeks(2026, 11);
        assert_eq!(weeks.len(), 6);
        assert_eq!(weeks[0][0], None);
        assert_eq!(weeks[0][6], Some((2026, 11, 1)));
        assert_eq!(
            weeks.iter().flatten().filter_map(|date| *date).next_back(),
            Some((2026, 11, 30))
        );
    }

    #[test]
    fn week_grid_starts_on_monday_across_month_boundaries() {
        assert_eq!(
            week_days((2026, 11, 27)),
            vec![
                Some((2026, 11, 23)),
                Some((2026, 11, 24)),
                Some((2026, 11, 25)),
                Some((2026, 11, 26)),
                Some((2026, 11, 27)),
                Some((2026, 11, 28)),
                Some((2026, 11, 29)),
            ]
        );
    }

    #[test]
    fn day_layout_keeps_only_the_selected_date() {
        assert_eq!(
            calendar_weeks(CalendarLayout::Day, (2026, 11, 27)),
            vec![vec![Some((2026, 11, 27))]]
        );
    }

    #[test]
    fn date_shifts_handle_leap_years_and_short_months() {
        assert_eq!(shift_months((2024, 1, 31), 1), (2024, 2, 29));
        assert_eq!(shift_months((2023, 1, 31), 1), (2023, 2, 28));
        assert_eq!(shift_days((2026, 12, 31), 1), (2027, 1, 1));
    }

    fn custom_object() -> ObjectMetadata {
        serde_json::from_value(serde_json::json!({
            "id": "custom-object",
            "nameSingular": "custom",
            "namePlural": "customs",
            "labelSingular": "Custom record",
            "labelPlural": "Custom records",
            "labelIdentifierFieldMetadataId": "title-id",
            "fieldsList": [
                {"id": "title-id", "name": "title", "label": "Custom title", "type": "TEXT", "isActive": true},
                {"id": "legacy-stage-id", "name": "legacyStage", "label": "Legacy stage", "type": "SELECT", "isActive": false},
                {"id": "stage-id", "name": "stage", "label": "Stage", "type": "SELECT", "isActive": true, "options": [{"value": "QUALIFIED", "label": "Qualified"}, {"value": "NEW", "label": "New"}]},
                {"id": "due-id", "name": "dueAt", "label": "Due", "type": "DATE_TIME", "isActive": true},
                {"id": "created-id", "name": "createdAt", "label": "Created at", "type": "DATE_TIME", "isActive": true, "isSystem": true}
            ]
        }))
        .unwrap()
    }

    #[test]
    fn custom_title_uses_the_label_identifier_metadata() {
        let object = custom_object();
        let record =
            serde_json::json!({"id": "1", "title": "Metadata title", "name": "Wrong title"});
        assert_eq!(record_title(&record, &object), "Metadata title");
    }

    #[test]
    fn kanban_uses_view_select_options_and_keeps_empty_groups() {
        let object = custom_object();
        let records = vec![
            serde_json::json!({"id": "1", "title": "One", "stage": "QUALIFIED", "legacyStage": "Old"}),
            serde_json::json!({"id": "2", "title": "Two", "stage": "QUALIFIED"}),
            serde_json::json!({"id": "3", "title": "Three", "stage": null}),
        ];
        let metadata = RecordViewMetadata::default();
        let field = kanban_group_field(&object, &metadata, None);
        let counts = vec![
            (Some(String::from("QUALIFIED")), 2),
            (Some(String::from("NEW")), 0),
            (None, 1),
        ];
        let columns = kanban_columns(&records, &field, &metadata, None, &counts);
        assert_eq!(columns.len(), 3);
        assert_eq!(columns[0].title, "Qualified");
        assert_eq!(columns[0].count, 2);
        assert_eq!(columns[0].records.len(), 2);
        assert_eq!(columns[1].title, "New");
        assert_eq!(columns[1].count, 0);
        assert!(columns[1].records.is_empty());
        assert_eq!(columns[2].title, "No Value");
        assert_eq!(columns[2].count, 1);
        assert_eq!(columns[2].records.len(), 1);
    }

    #[test]
    fn empty_kanban_board_keeps_empty_columns_visible_by_default() {
        let object = custom_object();
        let metadata = RecordViewMetadata::default();
        let field = kanban_group_field(&object, &metadata, None);

        let columns = kanban_columns(&[], &field, &metadata, None, &[]);

        assert_eq!(columns.len(), 2);
        assert_eq!(columns[0].title, "Qualified");
        assert_eq!(columns[1].title, "New");
        assert!(columns.iter().all(|column| column.count == 0));
        assert!(columns.iter().all(|column| column.records.is_empty()));
    }

    #[test]
    fn kanban_hides_empty_columns_when_the_view_requests_it() {
        let object = custom_object();
        let metadata = RecordViewMetadata {
            views: vec![front_core::metadata_store::MinimalView {
                id: "kanban".to_string(),
                object_metadata_id: object.id.clone(),
                main_group_by_field_metadata_id: Some("stage-id".to_string()),
                should_hide_empty_groups: true,
                view_type: "KANBAN".to_string(),
                ..Default::default()
            }],
            ..Default::default()
        };
        let field = kanban_group_field(&object, &metadata, Some("kanban"));

        let columns = kanban_columns(&[], &field, &metadata, Some("kanban"), &[]);

        assert!(columns.is_empty());
    }

    #[test]
    fn kanban_drop_targets_the_configured_group_by_field() {
        let object = custom_object();
        let metadata = RecordViewMetadata {
            views: vec![front_core::metadata_store::MinimalView {
                id: "kanban".to_string(),
                object_metadata_id: object.id.clone(),
                main_group_by_field_metadata_id: Some("stage-id".to_string()),
                view_type: "KANBAN".to_string(),
                ..Default::default()
            }],
            ..Default::default()
        };
        let field = kanban_group_field(&object, &metadata, Some("kanban"));

        assert_eq!(field.name, "stage");
        assert_eq!(
            kanban_drop_update(&field, Some("NEW".to_string())),
            serde_json::json!({ "stage": "NEW" })
        );
    }

    #[test]
    fn kanban_record_drag_requires_an_editable_object_and_group_field() {
        let mut object = custom_object();
        object.is_ui_editable = true;
        let mut field = object
            .fields_list
            .iter()
            .find(|field| field.name == "stage")
            .cloned()
            .expect("stage field");
        let permissions = serde_json::json!({
            "currentUserWorkspace": {
                "objectRecordsPermissions": [{
                    "objectMetadataId": object.id.clone(),
                    "canUpdateAllRecords": true,
                    "uneditableFields": [],
                    "rowLevelRecordsPermissions": [],
                }]
            }
        });

        assert!(kanban_records_are_movable(
            &object,
            &field,
            Some(&permissions)
        ));
        object.is_ui_editable = false;
        assert!(!kanban_records_are_movable(
            &object,
            &field,
            Some(&permissions)
        ));
        object.is_ui_editable = true;
        field.is_ui_editable = false;
        assert!(!kanban_records_are_movable(
            &object,
            &field,
            Some(&permissions)
        ));
    }

    #[test]
    fn kanban_record_drag_follows_object_and_field_update_permissions() {
        let mut object = custom_object();
        object.is_ui_editable = true;
        let field = object
            .fields_list
            .iter()
            .find(|field| field.name == "stage")
            .cloned()
            .expect("stage field");
        let permissions = |can_update_all: bool, row_level: Value, uneditable_fields: Value| {
            serde_json::json!({
                "currentUserWorkspace": {
                    "objectRecordsPermissions": [{
                        "objectMetadataId": object.id.clone(),
                        "canUpdateAllRecords": can_update_all,
                        "uneditableFields": uneditable_fields,
                        "rowLevelRecordsPermissions": row_level,
                    }]
                }
            })
        };

        let no_update = permissions(false, serde_json::json!([]), serde_json::json!([]));
        assert!(!kanban_records_are_movable(
            &object,
            &field,
            Some(&no_update)
        ));

        let row_level_update = permissions(
            false,
            serde_json::json!([{ "canUpdateRecords": true }]),
            serde_json::json!([]),
        );
        assert!(kanban_records_are_movable(
            &object,
            &field,
            Some(&row_level_update)
        ));

        let field_denied = permissions(
            true,
            serde_json::json!([]),
            serde_json::json!([field.id.clone()]),
        );
        assert!(!kanban_records_are_movable(
            &object,
            &field,
            Some(&field_denied)
        ));

        assert!(!kanban_records_are_movable(&object, &field, None));
    }

    #[test]
    fn calendar_uses_the_first_metadata_date_field() {
        let object = custom_object();
        let field = calendar_date_field(&object);
        let records = vec![
            serde_json::json!({"id": "1", "dueAt": "2026-11-20T12:00:00.000Z", "createdAt": "2026-11-27T12:00:00.000Z"}),
            serde_json::json!({"id": "2", "dueAt": "2026-11-20", "createdAt": "2026-11-28T12:00:00.000Z"}),
        ];
        let groups = group_by_day(&records, field.as_ref());
        assert_eq!(groups["2026-11-20"].len(), 2);
        assert_eq!(groups.len(), 1);
    }
}
