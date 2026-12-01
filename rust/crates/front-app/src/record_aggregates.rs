use front_core::date_format::format_date;
use front_core::date_format::format_date_time;
use front_core::projection::FieldMetadata;
use front_core::record_fields::display_field_value;
use front_core::record_fields::field_label;
use front_ui::icons::IconChevronDown;
use leptos::prelude::*;
use serde_json::Value;

pub const CALCULATE_LABEL: &str = "Calculate";
pub const COUNT_LABEL: &str = "Count all";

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
}

fn is_date_field(field: &FieldMetadata) -> bool {
    matches!(field.field_type.as_str(), "DATE_TIME" | "DATE")
}

fn is_number_field(field: &FieldMetadata) -> bool {
    matches!(field.field_type.as_str(), "NUMBER" | "RATING" | "CURRENCY")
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
    view! {
        <Show
            when=move || !state.records.with(|records| records.is_empty())
            fallback=|| view! { <span /> }
        >
            <div class="record-table-aggregates" role="row">
                <span class="cell-checkbox" role="cell"></span>
                {move || {
                    let operations = state.operations.get();
                    let records = state.records.get();
                    let total_count = state.total_count.get();
                    state
                        .columns
                        .get()
                        .into_iter()
                        .enumerate()
                        .map(|(index, field)| {
                            let operation = operations.get(index).cloned().flatten();
                            aggregate_footer_cell(
                                index,
                                &field,
                                operation.as_deref(),
                                &records,
                                total_count,
                            )
                        })
                        .collect::<Vec<_>>()
                }}
                <span role="cell"></span>
            </div>
        </Show>
    }
    .into_any()
}

fn aggregate_footer_cell(
    index: usize,
    field: &FieldMetadata,
    operation: Option<&str>,
    records: &[Value],
    total_count: i64,
) -> AnyView {
    let computed = operation
        .filter(|raw| AggregateOperation::parse(raw).is_some())
        .and_then(|raw| {
            aggregate_value(Some(raw), field, records, total_count)
                .map(|value| (aggregate_label(Some(raw), field), value))
        });
    let content = match computed {
        Some((label, value)) => view! {
            <span class="record-aggregate-computed">
                <span class="record-aggregate-label">{label}</span>
                <span class="record-aggregate-value">{value}</span>
            </span>
        }
        .into_any(),
        None if index == 0 => view! {
            <span class="record-aggregate-label">{CALCULATE_LABEL}</span>
            <span class="record-aggregate-caret">
                <IconChevronDown size=14 />
            </span>
        }
        .into_any(),
        None => view! { <span /> }.into_any(),
    };
    view! { <span class="record-aggregate-cell" role="cell">{content}</span> }.into_any()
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
        assert_eq!(footer.role.as_deref(), Some("row"));
        assert_eq!(
            nodes
                .iter()
                .filter(|node| node.role.as_deref() == Some("cell"))
                .count(),
            4
        );
        assert_eq!(
            nodes
                .iter()
                .filter(|node| node.has_class("record-aggregate-cell"))
                .count(),
            2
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
}
