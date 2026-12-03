use front_core::date_format::format_date;
use front_core::date_format::format_date_time;
use front_core::projection::FieldMetadata;
use front_core::record_fields::display_field_value;
use front_core::record_fields::field_label;
use front_ui::components::Menu;
use front_ui::components::MenuItemDef;
use front_ui::components::MenuPlacement;
use front_ui::icons::IconChevronDown;
use leptos::prelude::*;
use serde_json::Value;
use wasm_bindgen::JsCast;

use crate::record_index::column_field_style;

pub const CALCULATE_LABEL: &str = "Calculate";
pub const COUNT_LABEL: &str = "Count all";
const NONE_VALUE: &str = "NONE";
const GROUP_COUNT_VALUE: &str = "GROUP:COUNT";
const GROUP_PERCENT_VALUE: &str = "GROUP:PERCENT";
const GROUP_BACK_VALUE: &str = "GROUP:BACK";
const SUBMENU_COUNT: &str = "COUNT";
const SUBMENU_PERCENT: &str = "PERCENT";
const MENU_ACCENT_SUBMENU: &str = "submenu";
const MENU_ACCENT_GROUP_HEADER: &str = "group-header";

#[derive(Clone, Copy)]
pub struct AggregateFooterState {
    pub columns: RwSignal<Vec<FieldMetadata>>,
    pub operations: RwSignal<Vec<Option<String>>>,
    pub records: RwSignal<Vec<Value>>,
    pub total_count: RwSignal<i64>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AggregateOperation {
    Count,
    CountUniqueValues,
    CountEmpty,
    CountNotEmpty,
    PercentageEmpty,
    PercentageNotEmpty,
    Min,
    Max,
    Average,
    Sum,
    CountTrue,
    CountFalse,
}

impl AggregateOperation {
    pub fn parse(raw: &str) -> Option<Self> {
        Some(match raw.trim().to_ascii_uppercase().as_str() {
            "COUNT" => Self::Count,
            "COUNT_UNIQUE_VALUES" => Self::CountUniqueValues,
            "COUNT_EMPTY" => Self::CountEmpty,
            "COUNT_NOT_EMPTY" => Self::CountNotEmpty,
            "PERCENTAGE_EMPTY" => Self::PercentageEmpty,
            "PERCENTAGE_NOT_EMPTY" => Self::PercentageNotEmpty,
            "MIN" => Self::Min,
            "MAX" => Self::Max,
            "AVG" | "AVERAGE" => Self::Average,
            "SUM" => Self::Sum,
            "COUNT_TRUE" => Self::CountTrue,
            "COUNT_FALSE" => Self::CountFalse,
            _ => return None,
        })
    }

    fn short_label(self, field: &FieldMetadata) -> &'static str {
        match self {
            Self::Min if is_date_field(field) => "Earliest",
            Self::Max if is_date_field(field) => "Latest",
            Self::Count => "All",
            Self::CountUniqueValues => "Unique",
            Self::CountEmpty | Self::PercentageEmpty => "Empty",
            Self::CountNotEmpty | Self::PercentageNotEmpty => "Not empty",
            Self::Min => "Min",
            Self::Max => "Max",
            Self::Average => "Average",
            Self::Sum => "Sum",
            Self::CountTrue => "True",
            Self::CountFalse => "False",
        }
    }

    fn code(self) -> &'static str {
        match self {
            Self::Count => "COUNT",
            Self::CountUniqueValues => "COUNT_UNIQUE_VALUES",
            Self::CountEmpty => "COUNT_EMPTY",
            Self::CountNotEmpty => "COUNT_NOT_EMPTY",
            Self::PercentageEmpty => "PERCENTAGE_EMPTY",
            Self::PercentageNotEmpty => "PERCENTAGE_NOT_EMPTY",
            Self::Min => "MIN",
            Self::Max => "MAX",
            Self::Average => "AVG",
            Self::Sum => "SUM",
            Self::CountTrue => "COUNT_TRUE",
            Self::CountFalse => "COUNT_FALSE",
        }
    }

    fn menu_label(self, field: &FieldMetadata) -> &'static str {
        match self {
            Self::Min if is_date_field(field) => "Earliest date",
            Self::Max if is_date_field(field) => "Latest date",
            Self::Count => "Count all",
            Self::CountUniqueValues => "Count unique values",
            Self::CountEmpty => "Count empty",
            Self::CountNotEmpty => "Count not empty",
            Self::PercentageEmpty => "Percent empty",
            Self::PercentageNotEmpty => "Percent not empty",
            Self::Min => "Min",
            Self::Max => "Max",
            Self::Average => "Average",
            Self::Sum => "Sum",
            Self::CountTrue => "Count true",
            Self::CountFalse => "Count false",
        }
    }
}

fn is_date_field(field: &FieldMetadata) -> bool {
    matches!(field.field_type.as_str(), "DATE_TIME" | "DATE")
}

fn is_number_field(field: &FieldMetadata) -> bool {
    matches!(field.field_type.as_str(), "NUMBER" | "RATING" | "CURRENCY")
}

fn is_relation_field(field: &FieldMetadata) -> bool {
    field.relation.is_some()
        || matches!(
            field.field_type.as_str(),
            "RELATION" | "MORPH_RELATION" | "MANY_TO_ONE" | "ONE_TO_MANY"
        )
}

fn available_operations(field: &FieldMetadata) -> Vec<AggregateOperation> {
    if is_relation_field(field) {
        return vec![AggregateOperation::Count];
    }
    let mut operations = vec![
        AggregateOperation::Count,
        AggregateOperation::CountEmpty,
        AggregateOperation::CountNotEmpty,
        AggregateOperation::CountUniqueValues,
    ];
    if field.field_type == "BOOLEAN" {
        operations.push(AggregateOperation::CountTrue);
        operations.push(AggregateOperation::CountFalse);
    }
    operations.push(AggregateOperation::PercentageEmpty);
    operations.push(AggregateOperation::PercentageNotEmpty);
    if is_number_field(field) {
        operations.push(AggregateOperation::Min);
        operations.push(AggregateOperation::Max);
        operations.push(AggregateOperation::Average);
        if field.field_type != "RATING" {
            operations.push(AggregateOperation::Sum);
        }
    }
    if is_date_field(field) {
        operations.push(AggregateOperation::Min);
        operations.push(AggregateOperation::Max);
    }
    operations
}

fn aggregate_menu_items(
    field: &FieldMetadata,
    current: Option<&str>,
    submenu: Option<&str>,
) -> Vec<MenuItemDef> {
    let none_item = MenuItemDef {
        selected: current.is_none(),
        ..MenuItemDef::with_value("None", NONE_VALUE)
    };
    match submenu {
        Some(SUBMENU_COUNT) => {
            let mut items = vec![MenuItemDef {
                accent: MENU_ACCENT_GROUP_HEADER,
                icon: Some("chevron-left"),
                ..MenuItemDef::with_value("Count", GROUP_BACK_VALUE)
            }];
            items.extend(
                group_operations(field)
                    .into_iter()
                    .map(|operation| MenuItemDef {
                        selected: current == Some(operation.code()),
                        ..MenuItemDef::with_value(operation.menu_label(field), operation.code())
                    }),
            );
            items.push(none_item);
            items
        }
        Some(SUBMENU_PERCENT) => {
            let mut items = vec![MenuItemDef {
                accent: MENU_ACCENT_GROUP_HEADER,
                icon: Some("chevron-left"),
                ..MenuItemDef::with_value("Percent", GROUP_BACK_VALUE)
            }];
            items.extend(
                [
                    AggregateOperation::PercentageEmpty,
                    AggregateOperation::PercentageNotEmpty,
                ]
                .into_iter()
                .map(|operation| MenuItemDef {
                    selected: current == Some(operation.code()),
                    ..MenuItemDef::with_value(operation.menu_label(field), operation.code())
                }),
            );
            items.push(none_item);
            items
        }
        _ => vec![
            MenuItemDef {
                accent: MENU_ACCENT_SUBMENU,
                ..MenuItemDef::with_value("Count", GROUP_COUNT_VALUE)
            },
            MenuItemDef {
                accent: MENU_ACCENT_SUBMENU,
                ..MenuItemDef::with_value("Percent", GROUP_PERCENT_VALUE)
            },
            none_item,
        ],
    }
}

fn group_operations(field: &FieldMetadata) -> Vec<AggregateOperation> {
    available_operations(field)
        .into_iter()
        .filter(|operation| {
            !matches!(
                operation,
                AggregateOperation::PercentageEmpty | AggregateOperation::PercentageNotEmpty
            )
        })
        .collect()
}

#[derive(Clone, Debug, PartialEq)]
enum Cell {
    Empty,
    Number(f64),
    Bool(bool),
    Moment(i64),
    Text(String),
}

fn cell(field: &FieldMetadata, record: &Value, now_millis: i64) -> Cell {
    let Some(raw) = record.get(field.name.as_str()) else {
        return Cell::Empty;
    };
    if raw.is_null() {
        return Cell::Empty;
    }
    if field.field_type == "CURRENCY" {
        return raw
            .get("amountMicros")
            .and_then(Value::as_f64)
            .map(|micros| Cell::Number(micros / 1_000_000.0))
            .unwrap_or(Cell::Empty);
    }
    if is_number_field(field) {
        if let Some(number) = raw.as_f64() {
            return Cell::Number(number);
        }
    }
    if field.field_type == "BOOLEAN" {
        if let Some(flag) = raw.as_bool() {
            return Cell::Bool(flag);
        }
    }
    if is_date_field(field) {
        let Some(text) = raw.as_str().filter(|text| !text.is_empty()) else {
            return Cell::Empty;
        };
        let formatted = if field.field_type == "DATE" {
            format_date(field.settings.as_ref(), text, now_millis)
        } else {
            format_date_time(field.settings.as_ref(), text, now_millis)
        };
        if formatted.is_empty() {
            return Cell::Empty;
        }
        return parse_millis(text).map_or(Cell::Text(formatted), Cell::Moment);
    }
    let text = display_field_value(field, raw);
    if text.is_empty() {
        Cell::Empty
    } else {
        Cell::Text(text)
    }
}

fn parse_millis(value: &str) -> Option<i64> {
    chrono::DateTime::parse_from_rfc3339(value)
        .ok()
        .map(|timestamp| timestamp.timestamp_millis())
}

pub fn aggregate_label(operation: Option<&str>, field: &FieldMetadata) -> String {
    match operation.and_then(AggregateOperation::parse) {
        None => String::from(CALCULATE_LABEL),
        Some(AggregateOperation::Count) => String::from(COUNT_LABEL),
        Some(operation) => format!("{} of {}", operation.short_label(field), field_label(field)),
    }
}

pub fn aggregate_value(
    operation: Option<&str>,
    field: &FieldMetadata,
    records: &[Value],
    total_count: i64,
) -> Option<String> {
    aggregate_value_at(
        operation,
        field,
        records,
        total_count,
        current_time_millis(),
    )
}

pub fn aggregate_value_at(
    operation: Option<&str>,
    field: &FieldMetadata,
    records: &[Value],
    total_count: i64,
    now_millis: i64,
) -> Option<String> {
    aggregate_operation_value(
        operation.and_then(AggregateOperation::parse),
        field,
        records,
        total_count,
        now_millis,
    )
}

fn aggregate_operation_value(
    operation: Option<AggregateOperation>,
    field: &FieldMetadata,
    records: &[Value],
    total_count: i64,
    now_millis: i64,
) -> Option<String> {
    let operation = operation?;
    let cells = records
        .iter()
        .map(|record| cell(field, record, now_millis))
        .collect::<Vec<_>>();
    let total = records.len();
    if total == 0 && operation != AggregateOperation::Count {
        return Some(String::from("-"));
    }
    let filled = cells
        .iter()
        .filter(|value| !matches!(value, Cell::Empty))
        .cloned()
        .collect::<Vec<_>>();
    let empty = total - filled.len();
    match operation {
        AggregateOperation::CountEmpty => Some(format_count(empty as f64)),
        AggregateOperation::CountNotEmpty => Some(format_count(filled.len() as f64)),
        AggregateOperation::PercentageEmpty => Some(format_percentage(empty, total)),
        AggregateOperation::PercentageNotEmpty => Some(format_percentage(filled.len(), total)),
        AggregateOperation::CountUniqueValues => {
            let mut unique: Vec<String> = Vec::new();
            for value in &filled {
                let key = match value {
                    Cell::Number(number) => format!("n{number}"),
                    Cell::Bool(flag) => format!("b{flag}"),
                    Cell::Moment(millis) => format!("m{millis}"),
                    Cell::Text(text) => text.clone(),
                    Cell::Empty => continue,
                };
                if !unique.contains(&key) {
                    unique.push(key);
                }
            }
            Some(format_count(unique.len() as f64))
        }
        AggregateOperation::CountTrue => Some(format_count(
            cells
                .iter()
                .filter(|value| matches!(value, Cell::Bool(true)))
                .count() as f64,
        )),
        AggregateOperation::CountFalse => Some(format_count(
            cells
                .iter()
                .filter(|value| matches!(value, Cell::Bool(false)))
                .count() as f64,
        )),
        AggregateOperation::Min | AggregateOperation::Max => {
            let is_descending = operation == AggregateOperation::Max;
            if is_number_field(field) {
                let mut numbers = filled.iter().filter_map(|value| match value {
                    Cell::Number(number) => Some(*number),
                    _ => None,
                });
                let first = numbers.next()?;
                return Some(format_number(numbers.fold(first, |acc, number| {
                    if is_descending {
                        acc.max(number)
                    } else {
                        acc.min(number)
                    }
                })));
            }
            let mut moments = filled.iter().filter_map(|value| match value {
                Cell::Moment(millis) => Some(*millis),
                _ => None,
            });
            let first = moments.next()?;
            let picked = moments.fold(first, |acc, millis| {
                if is_descending {
                    acc.max(millis)
                } else {
                    acc.min(millis)
                }
            });
            Some(if field.field_type == "DATE" {
                format_date(field.settings.as_ref(), &iso_date(picked), now_millis)
            } else {
                format_date_time(field.settings.as_ref(), &iso_date_time(picked), now_millis)
            })
        }
        AggregateOperation::Average | AggregateOperation::Sum => {
            let numbers = filled
                .iter()
                .filter_map(|value| match value {
                    Cell::Number(number) => Some(*number),
                    _ => None,
                })
                .collect::<Vec<_>>();
            if numbers.is_empty() {
                return Some(String::from("-"));
            }
            let total = numbers.iter().sum::<f64>();
            Some(format_number(if operation == AggregateOperation::Average {
                total / numbers.len() as f64
            } else {
                total
            }))
        }
        AggregateOperation::Count => Some(format_count(total_count.max(0) as f64)),
    }
}

fn format_count(count: f64) -> String {
    format_number(count)
}

fn format_percentage(part: usize, total: usize) -> String {
    if total == 0 {
        return String::from("0%");
    }
    format!("{}%", format_number((part as f64 / total as f64) * 100.0))
}

fn format_number(number: f64) -> String {
    if (number - number.round()).abs() < f64::EPSILON {
        return format!("{}", number.round() as i64);
    }
    let rounded = (number * 100.0).round() / 100.0;
    let text = format!("{rounded}");
    text.strip_suffix(".0").map(str::to_string).unwrap_or(text)
}

fn iso_date(millis: i64) -> String {
    chrono::DateTime::<chrono::Utc>::from_timestamp_millis(millis)
        .map(|timestamp| timestamp.format("%Y-%m-%d").to_string())
        .unwrap_or_default()
}

fn iso_date_time(millis: i64) -> String {
    chrono::DateTime::<chrono::Utc>::from_timestamp_millis(millis)
        .map(|timestamp| timestamp.to_rfc3339())
        .unwrap_or_default()
}

#[cfg(target_arch = "wasm32")]
fn current_time_millis() -> i64 {
    js_sys::Date::now() as i64
}

#[cfg(not(target_arch = "wasm32"))]
fn current_time_millis() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|elapsed| elapsed.as_millis() as i64)
        .unwrap_or_default()
}

pub fn record_table_aggregates(state: AggregateFooterState) -> AnyView {
    let active_menu = RwSignal::new(None::<usize>);
    let active_submenu = RwSignal::new(None::<&'static str>);
    let submenu_pending = RwSignal::new(false);
    view! {
        <Show
            when=move || !state.records.with(|records| records.is_empty())
            fallback=|| view! { <span /> }
        >
            <div class="record-table-aggregates">
                <div class="cell-checkbox table-cell record-table-column-checkbox"></div>
                {move || {
                    state
                        .columns
                        .get()
                        .into_iter()
                        .enumerate()
                        .map(|(index, field)| {
                            aggregate_footer_cell(
                                state,
                                active_menu,
                                active_submenu,
                                submenu_pending,
                                index,
                                field,
                            )
                        })
                        .collect::<Vec<_>>()
                }}
                <div class="table-cell record-table-column-add-column-placeholder"></div>
                <div class="table-cell record-table-column-last-empty-column"></div>
            </div>
        </Show>
    }
    .into_any()
}

fn aggregate_footer_cell(
    state: AggregateFooterState,
    active_menu: RwSignal<Option<usize>>,
    active_submenu: RwSignal<Option<&'static str>>,
    submenu_pending: RwSignal<bool>,
    index: usize,
    field: FieldMetadata,
) -> AnyView {
    let is_open = Signal::derive(move || active_menu.get() == Some(index));
    let toggle = move |event: leptos::ev::MouseEvent| {
        let from_menu = event
            .target()
            .and_then(|target| target.dyn_into::<web_sys::Element>().ok())
            .and_then(|element| element.closest(".record-aggregate-menu").ok())
            .flatten()
            .is_some();
        if from_menu {
            return;
        }
        event.stop_propagation();
        submenu_pending.set(false);
        active_submenu.set(None);
        active_menu.update(|open| {
            *open = if *open == Some(index) {
                None
            } else {
                Some(index)
            };
        });
    };
    let content = {
        let field = field.clone();
        move || {
            let records = state.records.get();
            let total_count = state.total_count.get();
            let operation = state
                .operations
                .get()
                .get(index)
                .cloned()
                .flatten()
                .filter(|raw| AggregateOperation::parse(raw).is_some());
            if let Some(raw) = operation.as_deref() {
                if let Some(value) = aggregate_value(Some(raw), &field, &records, total_count) {
                    return view! {
                        <div class="record-aggregate-content">
                        <span class="record-aggregate-computed">
                            <span class="record-aggregate-label">{aggregate_label(Some(raw), &field)}</span>
                            <span class="record-aggregate-value">{value}</span>
                        </span>
                        </div>
                    }
                    .into_any();
                }
            }
            if active_menu.get() == Some(index) || index == 0 {
                view! {
                    <div class="record-aggregate-content">
                        <span class="record-aggregate-label">{CALCULATE_LABEL}</span>
                        <span class="record-aggregate-caret">
                            <IconChevronDown size=14 />
                        </span>
                    </div>
                }
                .into_any()
            } else {
                view! { <span /> }.into_any()
            }
        }
    };
    let menu = {
        let field = field.clone();
        move || {
            if active_menu.get() != Some(index) {
                return None;
            }
            let current = state
                .operations
                .get()
                .get(index)
                .cloned()
                .flatten()
                .filter(|raw| AggregateOperation::parse(raw).is_some());
            let items = aggregate_menu_items(&field, current.as_deref(), active_submenu.get());
            let operations = state.operations;
            let on_select = Callback::new(move |value: String| {
                if value == GROUP_COUNT_VALUE || value == GROUP_PERCENT_VALUE {
                    let next = if value == GROUP_COUNT_VALUE {
                        SUBMENU_COUNT
                    } else {
                        SUBMENU_PERCENT
                    };
                    submenu_pending.set(true);
                    let submenu = active_submenu;
                    request_animation_frame(move || submenu.set(Some(next)));
                    return;
                }
                if value == GROUP_BACK_VALUE {
                    submenu_pending.set(true);
                    let submenu = active_submenu;
                    request_animation_frame(move || submenu.set(None));
                    return;
                }
                let picked = if value == NONE_VALUE {
                    None
                } else {
                    Some(value)
                };
                operations.update(|list| {
                    while list.len() <= index {
                        list.push(None);
                    }
                    list[index] = picked;
                });
                active_menu.set(None);
                active_submenu.set(None);
                submenu_pending.set(false);
            });
            let on_close = Callback::new(move |_: ()| {
                if submenu_pending.get_untracked() {
                    submenu_pending.set(false);
                    return;
                }
                active_menu.set(None);
                active_submenu.set(None);
            });
            Some(view! {
                <span class=move || {
                    if active_submenu.get().is_some() {
                        "record-aggregate-menu record-aggregate-menu-drilled"
                    } else {
                        "record-aggregate-menu"
                    }
                }>
                    <Menu
                        open=is_open
                        placement=MenuPlacement::BottomStart
                        aria_label="Aggregate operation"
                        on_close=on_close
                        on_select=on_select
                        items=items
                    />
                </span>
            })
        }
    };
    view! {
        <div
            class=format!("record-aggregate-cell footer-cell record-table-column-field-{index}")
            style=column_field_style(&field)
            aria-haspopup="dialog"
            aria-expanded=move || if is_open.get() { "true" } else { "false" }
            on:click=toggle
        >
            {content}
            {menu}
        </div>
    }
    .into_any()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn field(name: &str, field_type: &str, settings: Option<Value>) -> FieldMetadata {
        serde_json::from_value(json!({
            "id": format!("{name}-id"),
            "name": name,
            "label": name,
            "type": field_type,
            "isActive": true,
            "settings": settings,
        }))
        .unwrap()
    }

    #[test]
    fn a_column_without_an_operation_offers_to_calculate() {
        let name = field("name", "FULL_NAME", None);
        assert_eq!(aggregate_label(None, &name), CALCULATE_LABEL);
        assert_eq!(aggregate_label(Some("UNKNOWN"), &name), CALCULATE_LABEL);
        assert!(aggregate_value(None, &name, &[], 0).is_none());
    }

    #[test]
    fn labels_use_the_upstream_short_operation_and_the_field_label() {
        let emails = field("emails", "EMAILS", None);
        let phones = field("phones", "PHONES", None);
        let created = field("createdAt", "DATE_TIME", None);
        let amount = field("amount", "NUMBER", None);
        assert_eq!(
            aggregate_label(Some("COUNT_UNIQUE_VALUES"), &emails),
            "Unique of emails"
        );
        assert_eq!(
            aggregate_label(Some("PERCENTAGE_EMPTY"), &phones),
            "Empty of phones"
        );
        assert_eq!(
            aggregate_label(Some("MIN"), &created),
            "Earliest of createdAt"
        );
        assert_eq!(
            aggregate_label(Some("MAX"), &created),
            "Latest of createdAt"
        );
        assert_eq!(aggregate_label(Some("MIN"), &amount), "Min of amount");
    }

    #[test]
    fn count_is_the_only_footer_label_without_the_field_name() {
        let amount = field("amount", "NUMBER", None);
        assert_eq!(aggregate_label(Some("COUNT"), &amount), "Count all");
        assert_eq!(
            aggregate_label(Some("COUNT_UNIQUE_VALUES"), &amount),
            "Unique of amount"
        );
    }

    #[test]
    fn counts_ignore_empty_composite_values() {
        let emails = field("emails", "EMAILS", None);
        let records = vec![
            json!({ "emails": { "primaryEmail": "ada@example.com" } }),
            json!({ "emails": { "primaryEmail": "ada@example.com" } }),
            json!({ "emails": {} }),
            json!({}),
        ];
        assert_eq!(
            aggregate_value(Some("COUNT_UNIQUE_VALUES"), &emails, &records, 4).as_deref(),
            Some("1")
        );
        assert_eq!(
            aggregate_value(Some("COUNT_EMPTY"), &emails, &records, 4).as_deref(),
            Some("2")
        );
        assert_eq!(
            aggregate_value(Some("COUNT_NOT_EMPTY"), &emails, &records, 4).as_deref(),
            Some("2")
        );
        assert_eq!(
            aggregate_value(Some("PERCENTAGE_EMPTY"), &emails, &records, 4).as_deref(),
            Some("50%")
        );
        assert_eq!(
            aggregate_value(Some("COUNT"), &emails, &records, 4).as_deref(),
            Some("4")
        );
    }

    #[test]
    fn a_count_reports_the_filtered_total_not_the_loaded_page() {
        let name = field("name", "FULL_NAME", None);
        let records = vec![json!({ "name": { "firstName": "Ada" } })];
        assert_eq!(
            aggregate_value(Some("COUNT"), &name, &records, 482).as_deref(),
            Some("482")
        );
    }

    #[test]
    fn an_all_empty_column_reports_a_hundred_percent() {
        let phones = field("phones", "PHONES", None);
        let records = vec![json!({ "phones": {} }), json!({ "phones": {} })];
        assert_eq!(
            aggregate_value(Some("PERCENTAGE_EMPTY"), &phones, &records, 2).as_deref(),
            Some("100%")
        );
        assert_eq!(
            aggregate_value(Some("PERCENTAGE_NOT_EMPTY"), &phones, &records, 2).as_deref(),
            Some("0%")
        );
    }

    #[test]
    fn numeric_aggregates_read_the_raw_value() {
        let amount = field("amount", "NUMBER", None);
        let records = vec![json!({ "amount": 10 }), json!({ "amount": 4 }), json!({})];
        assert_eq!(
            aggregate_value(Some("SUM"), &amount, &records, 3).as_deref(),
            Some("14")
        );
        assert_eq!(
            aggregate_value(Some("AVG"), &amount, &records, 3).as_deref(),
            Some("7")
        );
        assert_eq!(
            aggregate_value(Some("MIN"), &amount, &records, 3).as_deref(),
            Some("4")
        );
        assert_eq!(
            aggregate_value(Some("MAX"), &amount, &records, 3).as_deref(),
            Some("10")
        );
    }

    #[test]
    fn date_extremes_pick_the_earlier_or_later_timestamp() {
        let created = field(
            "createdAt",
            "DATE_TIME",
            Some(json!({ "displayFormat": "RELATIVE" })),
        );
        let records = vec![
            json!({ "createdAt": "2026-11-20T10:00:00Z" }),
            json!({ "createdAt": "2026-11-28T10:00:00Z" }),
        ];
        let now = chrono::DateTime::parse_from_rfc3339("2026-11-30T10:00:00Z")
            .unwrap()
            .timestamp_millis();
        assert_eq!(
            aggregate_value_at(Some("MIN"), &created, &records, 2, now).as_deref(),
            Some("10 days ago")
        );
        assert_eq!(
            aggregate_value_at(Some("MAX"), &created, &records, 2, now).as_deref(),
            Some("2 days ago")
        );
    }

    #[test]
    fn an_empty_table_has_no_numeric_aggregate_to_show() {
        let amount = field("amount", "NUMBER", None);
        assert_eq!(
            aggregate_value(Some("SUM"), &amount, &[], 0).as_deref(),
            Some("-")
        );
        assert_eq!(
            aggregate_value(Some("COUNT"), &amount, &[], 0).as_deref(),
            Some("0")
        );
    }

    fn render_footer(
        columns: Vec<FieldMetadata>,
        operations: Vec<Option<String>>,
        records: Vec<Value>,
        total_count: i64,
    ) -> String {
        let owner = Owner::default();
        owner.with(|| {
            let state = AggregateFooterState {
                columns: RwSignal::new(columns),
                operations: RwSignal::new(operations),
                records: RwSignal::new(records),
                total_count: RwSignal::new(total_count),
            };
            Memo::new(move |_| record_table_aggregates(state).into_view().to_html()).get_untracked()
        })
    }

    #[test]
    fn the_footer_row_is_absent_while_the_table_has_no_rows() {
        let html = render_footer(
            vec![field("name", "FULL_NAME", None)],
            vec![None],
            vec![],
            0,
        );
        assert!(!html.contains("record-table-aggregates"));
    }

    #[test]
    fn the_footer_renders_a_cell_per_column_bounded_by_the_row_placeholders() {
        let html = render_footer(
            vec![
                field("name", "FULL_NAME", None),
                field("emails", "EMAILS", None),
            ],
            vec![None, None],
            vec![json!({ "name": { "firstName": "Ada" } })],
            1,
        );
        let nodes = crate::rendered_dom::rendered_nodes(&html);
        let footer = nodes
            .iter()
            .find(|node| node.has_class("record-table-aggregates"))
            .expect("rendered footer row");
        assert_eq!(footer.tag, "div");
        assert_eq!(footer.role, None);
        assert_eq!(
            nodes
                .iter()
                .filter(|node| {
                    node.attribute("class")
                        .unwrap_or_default()
                        .contains("record-table-column-field-")
                })
                .count(),
            2
        );
        assert_eq!(
            nodes
                .iter()
                .filter(|node| node.has_class("record-aggregate-cell"))
                .count(),
            2
        );
        assert!(
            nodes
                .iter()
                .filter(|node| node.has_class("record-aggregate-cell"))
                .all(|node| node.tag == "div" && node.role.is_none()),
            "the reference footer cells are plain divs"
        );
        assert!(
            nodes
                .iter()
                .filter(|node| node.has_class("record-aggregate-cell"))
                .all(|node| node.attribute("aria-haspopup") == Some("dialog")),
            "the reference footer renders every aggregate cell as a dialog trigger"
        );
    }

    #[test]
    fn the_first_column_offers_to_calculate_and_the_rest_stay_empty() {
        let html = render_footer(
            vec![
                field("name", "FULL_NAME", None),
                field("emails", "EMAILS", None),
            ],
            vec![None, None],
            vec![json!({ "name": { "firstName": "Ada" } })],
            1,
        );
        let nodes = crate::rendered_dom::rendered_nodes(&html);
        assert_eq!(html.matches("Calculate").count(), 1);
        assert_eq!(
            nodes.iter().filter(|node| node.tag == "svg").count(),
            1,
            "only the first column carries the dropdown caret"
        );
        assert_eq!(
            nodes
                .iter()
                .filter(|node| node.has_class("record-aggregate-computed"))
                .count(),
            0
        );
    }

    #[test]
    fn an_operated_column_replaces_the_prompt_with_label_and_value() {
        let html = render_footer(
            vec![
                field("emails", "EMAILS", None),
                field("name", "FULL_NAME", None),
            ],
            vec![Some(String::from("COUNT_UNIQUE_VALUES")), None],
            vec![
                json!({ "emails": { "primaryEmail": "ada@example.com" } }),
                json!({ "emails": { "primaryEmail": "grace@example.com" } }),
                json!({ "emails": {} }),
            ],
            9,
        );
        let nodes = crate::rendered_dom::rendered_nodes(&html);
        assert!(!html.contains("Calculate"));
        assert!(html.contains("Unique of emails"));
        assert!(html.contains(">2<"));
        assert_eq!(
            nodes
                .iter()
                .filter(|node| node.has_class("record-aggregate-computed"))
                .count(),
            1
        );
        assert_eq!(
            nodes.iter().filter(|node| node.tag == "svg").count(),
            0,
            "a computed column has no dropdown caret"
        );
    }

    #[test]
    fn a_count_column_shows_the_filtered_total_without_the_field_name() {
        let html = render_footer(
            vec![field("name", "FULL_NAME", None)],
            vec![Some(String::from("COUNT"))],
            vec![json!({ "name": { "firstName": "Ada" } })],
            482,
        );
        assert!(html.contains("Count all"));
        assert!(html.contains(">482<"));
    }

    #[test]
    fn a_relation_column_only_offers_a_count() {
        let owner = field("company", "RELATION", None);
        assert_eq!(
            available_operations(&owner),
            vec![AggregateOperation::Count]
        );
    }

    #[test]
    fn a_number_column_offers_the_arithmetic_operations() {
        let amount = field("amount", "NUMBER", None);
        let operations = available_operations(&amount);
        for expected in [
            AggregateOperation::Min,
            AggregateOperation::Max,
            AggregateOperation::Average,
            AggregateOperation::Sum,
        ] {
            assert!(
                operations.contains(&expected),
                "number column is missing {expected:?}"
            );
        }
    }

    #[test]
    fn a_rating_column_sums_neither_averages_nothing_but_still_compares() {
        let rating = field("rating", "RATING", None);
        let operations = available_operations(&rating);
        assert!(operations.contains(&AggregateOperation::Average));
        assert!(
            !operations.contains(&AggregateOperation::Sum),
            "rating cannot be summed"
        );
    }

    #[test]
    fn a_boolean_column_offers_the_true_and_false_counts() {
        let won = field("won", "BOOLEAN", None);
        let operations = available_operations(&won);
        assert!(operations.contains(&AggregateOperation::CountTrue));
        assert!(operations.contains(&AggregateOperation::CountFalse));
    }

    #[test]
    fn a_date_column_labels_its_extremes_as_dates() {
        let created = field("createdAt", "DATE_TIME", None);
        let items = aggregate_menu_items(&created, None, Some(SUBMENU_COUNT));
        let labels = items
            .iter()
            .map(|item| item.label.as_str())
            .collect::<Vec<_>>();
        assert!(labels.contains(&"Earliest date"));
        assert!(labels.contains(&"Latest date"));
    }

    #[test]
    fn every_operation_menu_ends_with_the_none_choice() {
        let emails = field("emails", "EMAILS", None);
        let items = aggregate_menu_items(&emails, Some("COUNT_UNIQUE_VALUES"), Some(SUBMENU_COUNT));
        let last = items.last().expect("menu items");
        assert_eq!(last.value, NONE_VALUE);
        assert_eq!(last.label, "None");
        assert!(
            !last.selected,
            "an aggregate is active, so None must not be checked"
        );
        let unique = items
            .iter()
            .find(|item| item.value == "COUNT_UNIQUE_VALUES")
            .expect("unique option");
        assert!(unique.selected, "the active aggregate is checked");
    }

    #[test]
    fn the_collapsed_menu_offers_the_count_and_percent_groups() {
        let emails = field("emails", "EMAILS", None);
        let items = aggregate_menu_items(&emails, None, None);
        assert_eq!(items.len(), 3, "{items:?}");
        assert_eq!(items[0].label, "Count");
        assert_eq!(items[0].accent, MENU_ACCENT_SUBMENU);
        assert_eq!(items[0].value, GROUP_COUNT_VALUE);
        assert_eq!(items[1].label, "Percent");
        assert_eq!(items[1].accent, MENU_ACCENT_SUBMENU);
        assert_eq!(items[2].label, "None");
        assert!(items[2].selected, "no aggregate is active");
    }

    #[test]
    fn the_count_group_hides_the_percent_operations() {
        let emails = field("emails", "EMAILS", None);
        let items = aggregate_menu_items(&emails, None, Some(SUBMENU_COUNT));
        let values = items
            .iter()
            .map(|item| item.value.as_str())
            .collect::<Vec<_>>();
        assert!(!values.contains(&"PERCENTAGE_EMPTY"), "{values:?}");
        assert!(!values.contains(&"PERCENTAGE_NOT_EMPTY"), "{values:?}");
        assert_eq!(
            items.first().map(|item| item.value.as_str()),
            Some(GROUP_BACK_VALUE)
        );
        let header = items.first().expect("menu items");
        assert_eq!(header.accent, MENU_ACCENT_GROUP_HEADER);
        assert_eq!(header.icon, Some("chevron-left"));
        assert_eq!(header.label, "Count");
    }
}
