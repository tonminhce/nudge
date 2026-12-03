use crate::date_format::format_date;
use crate::date_format::format_date_time_at;
use crate::date_format::GridTimezone;
use crate::metadata_store::RecordViewField;
use crate::metadata_store::RecordViewMetadata;
use crate::projection::FieldMetadata;
use crate::projection::ObjectMetadata;
use serde_json::Value;

pub fn field_label(field: &FieldMetadata) -> &str {
    if field.label.trim().is_empty() {
        &field.name
    } else {
        &field.label
    }
}

pub fn is_field_supported(field: &FieldMetadata) -> bool {
    if !field.is_active
        || field.field_type == "POSITION"
        || (field.is_system && matches!(field.name.as_str(), "id" | "searchVector" | "position"))
    {
        return false;
    }

    if matches!(field.field_type.as_str(), "RELATION" | "MORPH_RELATION") {
        return field.relation.as_ref().is_some_and(|relation| {
            let target = &relation.target_object_metadata;
            (!target.id.is_empty() || !target.name_singular.is_empty())
                && target.label_identifier_field().is_some()
        });
    }

    true
}

pub fn fields_for_view<'a>(
    object: &'a ObjectMetadata,
    metadata: &RecordViewMetadata,
    view_id: &str,
) -> Vec<&'a FieldMetadata> {
    let mut fields = Vec::new();
    if !metadata
        .views
        .iter()
        .any(|view| view.id == view_id && view.object_metadata_id == object.id)
    {
        return fields;
    }
    for view_field in ordered_view_fields(metadata, view_id) {
        if let Some(field) = object
            .fields_list
            .iter()
            .find(|field| field.id == view_field.field_metadata_id)
        {
            if is_field_supported(field) {
                push_unique(&mut fields, field);
            }
        }
    }
    fields
}

pub fn index_fields<'a>(
    object: &'a ObjectMetadata,
    metadata: &RecordViewMetadata,
) -> Vec<&'a FieldMetadata> {
    let index_view = metadata
        .views
        .iter()
        .find(|view| view.object_metadata_id == object.id && view.key.as_deref() == Some("INDEX"));
    if let Some(view) = index_view {
        let fields = fields_for_view(object, metadata, &view.id);
        if !fields.is_empty() {
            return label_first(fields, object);
        }
    }
    let mut fields = Vec::new();
    if let Some(label) = object
        .label_identifier_field()
        .filter(|field| is_field_supported(field))
    {
        fields.push(label);
    }
    if let Some(created_at) = object
        .fields_list
        .iter()
        .find(|field| field.name == "createdAt")
        .filter(|field| is_field_supported(field))
    {
        push_unique(&mut fields, created_at);
    }
    fields
}

pub const DEFAULT_RECORD_COLUMN_WIDTH: usize = 150;

#[derive(Debug, Clone, PartialEq)]
pub struct TableField {
    pub field: FieldMetadata,
    pub width: usize,
    pub aggregate_operation: Option<String>,
}

impl TableField {
    pub fn has_many_to_one_relation(&self) -> bool {
        self.field
            .relation
            .as_ref()
            .is_some_and(|relation| relation.relation_type == "MANY_TO_ONE")
    }
}

fn view_field_width(view_field: &RecordViewField) -> usize {
    usize::try_from(view_field.size)
        .ok()
        .filter(|width| *width > 0)
        .unwrap_or(DEFAULT_RECORD_COLUMN_WIDTH)
}

pub fn view_table_fields(
    object: &ObjectMetadata,
    metadata: &RecordViewMetadata,
    view_id: &str,
) -> Vec<TableField> {
    let mut columns = Vec::new();
    if !metadata
        .views
        .iter()
        .any(|view| view.id == view_id && view.object_metadata_id == object.id)
    {
        return columns;
    }
    for view_field in ordered_view_fields(metadata, view_id) {
        let Some(field) = object
            .fields_list
            .iter()
            .find(|field| field.id == view_field.field_metadata_id)
        else {
            continue;
        };
        if !is_field_supported(field)
            || columns
                .iter()
                .any(|column: &TableField| column.field.id == field.id)
        {
            continue;
        }
        columns.push(TableField {
            field: field.clone(),
            width: view_field_width(view_field),
            aggregate_operation: view_field
                .aggregate_operation
                .clone()
                .filter(|operation| !operation.trim().is_empty()),
        });
    }
    columns
}

pub fn index_table_fields(
    object: &ObjectMetadata,
    metadata: &RecordViewMetadata,
) -> Vec<TableField> {
    let index_view = metadata
        .views
        .iter()
        .find(|view| view.object_metadata_id == object.id && view.key.as_deref() == Some("INDEX"));
    if let Some(view) = index_view {
        let columns = view_table_fields(object, metadata, &view.id);
        if !columns.is_empty() {
            return label_first_table_fields(columns, object);
        }
    }
    let mut columns = Vec::new();
    if let Some(label) = object
        .label_identifier_field()
        .filter(|field| is_field_supported(field))
    {
        columns.push(TableField {
            field: label.clone(),
            width: DEFAULT_RECORD_COLUMN_WIDTH,
            aggregate_operation: None,
        });
    }
    if let Some(created_at) = object
        .fields_list
        .iter()
        .find(|field| field.name == "createdAt")
        .filter(|field| is_field_supported(field))
    {
        if !columns
            .iter()
            .any(|column: &TableField| column.field.id == created_at.id)
        {
            columns.push(TableField {
                field: created_at.clone(),
                width: DEFAULT_RECORD_COLUMN_WIDTH,
                aggregate_operation: None,
            });
        }
    }
    columns
}

pub fn table_fields(
    object: &ObjectMetadata,
    metadata: &RecordViewMetadata,
    view_id: Option<&str>,
) -> Vec<TableField> {
    let selected = view_id.and_then(|view_id| {
        let columns = if metadata
            .views
            .iter()
            .any(|view| view.id == view_id && view.key.as_deref() == Some("INDEX"))
        {
            index_table_fields(object, metadata)
        } else {
            view_table_fields(object, metadata, view_id)
        };
        (!columns.is_empty()).then_some(columns)
    });
    selected.unwrap_or_else(|| index_table_fields(object, metadata))
}

fn label_first_table_fields(
    mut columns: Vec<TableField>,
    object: &ObjectMetadata,
) -> Vec<TableField> {
    if let Some(label) = object
        .label_identifier_field()
        .filter(|field| is_field_supported(field))
    {
        let position = columns
            .iter()
            .position(|column| column.field.id == label.id)
            .map(|position| columns.remove(position));
        if let Some(column) = position {
            columns.insert(0, column);
        } else {
            columns.insert(
                0,
                TableField {
                    field: label.clone(),
                    width: DEFAULT_RECORD_COLUMN_WIDTH,
                    aggregate_operation: None,
                },
            );
        }
    }
    columns
}

pub fn show_fields<'a>(
    object: &'a ObjectMetadata,
    metadata: &RecordViewMetadata,
) -> Vec<&'a FieldMetadata> {
    let view_name = format!("{}RecordPageFields", object.name_singular);
    let mut fields = Vec::new();
    let record_page_view = metadata
        .views
        .iter()
        .find(|view| view.object_metadata_id == object.id && view.name == view_name);

    if let Some(view) = record_page_view {
        for view_field in ordered_view_fields(metadata, &view.id) {
            if let Some(field) = object
                .fields_list
                .iter()
                .find(|field| field.id == view_field.field_metadata_id)
            {
                if is_field_supported(field) && is_inline_field(field) {
                    push_unique(&mut fields, field);
                }
            }
        }
    }

    if fields.is_empty() {
        fields.extend(
            object
                .fields_list
                .iter()
                .filter(|field| is_field_supported(field) && is_inline_field(field)),
        );
    }

    fields.sort_by(|left, right| left.name.cmp(&right.name));
    label_first(fields, object)
}

pub fn display_field_value(field: &FieldMetadata, value: &Value) -> String {
    display_field_value_at(field, value, current_time_millis())
}

pub fn display_field_value_with_member(
    field: &FieldMetadata,
    value: &Value,
    member: Option<&Value>,
) -> String {
    if field.field_type == "ACTOR" {
        let name = member
            .map(|member| display_full_name(member.get("name").unwrap_or(&Value::Null)))
            .filter(|name| !name.is_empty());
        if let Some(name) = name {
            return name;
        }
    }
    display_field_value(field, value)
}

fn display_field_value_at(field: &FieldMetadata, value: &Value, now_millis: i64) -> String {
    display_field_value_in(field, value, now_millis, &GridTimezone::viewer())
}

pub fn display_field_value_in(
    field: &FieldMetadata,
    value: &Value,
    now_millis: i64,
    timezone: &GridTimezone,
) -> String {
    if value.is_null() {
        return String::new();
    }

    match field.field_type.as_str() {
        "FULL_NAME" => display_full_name(value),
        "EMAILS" => display_emails(value),
        "LINKS" => display_links(value),
        "PHONES" => display_phones(value),
        "ADDRESS" => display_address(value),
        "CURRENCY" => display_currency(value),
        "ACTOR" => non_empty_string(value.get("name"))
            .unwrap_or_default()
            .to_owned(),
        "FILES" => display_files(value),
        "SELECT" => display_select(field, value),
        "RELATION" => display_many_to_one(field, value),
        "MORPH_RELATION" => String::new(),
        "DATE_TIME" => display_date_time(field, value, now_millis, timezone),
        "DATE" => display_date(field, value, now_millis),
        _ => match value {
            Value::String(text) => text.clone(),
            _ => value.to_string(),
        },
    }
}

fn display_date_time(
    field: &FieldMetadata,
    value: &Value,
    now_millis: i64,
    timezone: &GridTimezone,
) -> String {
    let Some(text) = value.as_str() else {
        return String::new();
    };
    format_date_time_at(field.settings.as_ref(), text, now_millis, timezone)
}

fn display_date(field: &FieldMetadata, value: &Value, now_millis: i64) -> String {
    let Some(text) = value.as_str() else {
        return String::new();
    };
    format_date(field.settings.as_ref(), text, now_millis)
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

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum CellAvatarShape {
    Square,
    RoundedSquare,
    #[default]
    Circle,
}

impl CellAvatarShape {
    pub fn as_str(self) -> &'static str {
        match self {
            CellAvatarShape::Square => "square",
            CellAvatarShape::RoundedSquare => "rounded-square",
            CellAvatarShape::Circle => "circle",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CellChip {
    pub name: String,
    pub avatar_url: String,
    pub shape: CellAvatarShape,
    pub color_seed: String,
    pub plain: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CellRating {
    pub filled: usize,
    pub total: usize,
}

pub const RATING_MAX: usize = 5;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CellContent {
    Text(String),
    Chip(CellChip),
    Rating(CellRating),
}

fn is_identifier_display_type(field_type: &str) -> bool {
    matches!(field_type, "TEXT" | "FULL_NAME" | "NUMBER" | "UUID")
}

fn rating_filled(value: &Value) -> usize {
    if let Some(text) = value.as_str() {
        return text
            .strip_prefix("RATING_")
            .and_then(|suffix| suffix.parse::<usize>().ok())
            .map_or(0, |stars| stars.min(RATING_MAX));
    }
    value
        .as_u64()
        .map_or(0, |stars| (stars as usize).min(RATING_MAX))
}

pub fn record_cell_content(
    field: &FieldMetadata,
    value: &Value,
    record: &Value,
    is_label_identifier: bool,
) -> CellContent {
    if field.field_type == "ACTOR" {
        let workspace_member_id = non_empty_string(value.get("workspaceMemberId"));
        return CellContent::Chip(CellChip {
            name: non_empty_string(value.get("name"))
                .unwrap_or_default()
                .to_owned(),
            avatar_url: String::new(),
            shape: match workspace_member_id {
                Some(_) => CellAvatarShape::Circle,
                None => CellAvatarShape::Square,
            },
            color_seed: workspace_member_id.unwrap_or_default().to_owned(),
            plain: true,
        });
    }

    if is_label_identifier && is_identifier_display_type(&field.field_type) {
        return CellContent::Chip(CellChip {
            name: display_field_value(field, value),
            avatar_url: record
                .get("avatarUrl")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_owned(),
            shape: CellAvatarShape::Circle,
            color_seed: record["id"].as_str().unwrap_or_default().to_owned(),
            plain: false,
        });
    }

    if field.field_type == "RATING" {
        return CellContent::Rating(CellRating {
            filled: rating_filled(value),
            total: RATING_MAX,
        });
    }

    if matches!(
        field.field_type.as_str(),
        "NUMERIC" | "POSITION" | "TS_VECTOR"
    ) {
        return CellContent::Text(String::new());
    }

    CellContent::Text(display_field_value(field, value))
}

pub fn view_picker_count_label(total: i64) -> String {
    format!("· {total}")
}

pub fn shows_record_table_footer(loaded: usize, total: i64) -> bool {
    loaded < total.max(0) as usize
}

pub fn searchable_fields(object: &ObjectMetadata) -> Vec<&FieldMetadata> {
    object
        .fields_list
        .iter()
        .filter(|field| field.is_searchable && is_field_supported(field))
        .collect()
}

pub fn editable_fields(object: &ObjectMetadata) -> Vec<&FieldMetadata> {
    object
        .fields_list
        .iter()
        .filter(|field| {
            is_field_supported(field)
                && field.is_ui_editable
                && !field.is_system
                && field.name != "id"
                && is_record_form_field_type(&field.field_type)
                && (!is_relation_field(field) || relation_type(field) == Some("MANY_TO_ONE"))
        })
        .collect()
}

pub fn create_default_value(field: &FieldMetadata) -> Option<Value> {
    if let Some(default_value) = field
        .default_value
        .as_ref()
        .filter(|value| !value.is_null())
    {
        return Some(default_value.clone());
    }

    match field.field_type.as_str() {
        "TEXT" => Some(Value::String(String::new())),
        "BOOLEAN" => Some(Value::Bool(true)),
        "FULL_NAME" => Some(serde_json::json!({"firstName": "", "lastName": ""})),
        "EMAILS" => Some(serde_json::json!({
            "primaryEmail": "",
            "additionalEmails": null
        })),
        "FILES" => Some(serde_json::json!([])),
        "LINKS" => Some(serde_json::json!({
            "primaryLinkUrl": "",
            "primaryLinkLabel": "",
            "secondaryLinks": []
        })),
        "PHONES" => Some(serde_json::json!({
            "primaryPhoneNumber": "",
            "primaryPhoneCountryCode": "",
            "primaryPhoneCallingCode": "",
            "additionalPhones": null
        })),
        "ADDRESS" => Some(serde_json::json!({
            "addressStreet1": "",
            "addressStreet2": "",
            "addressCity": "",
            "addressState": "",
            "addressCountry": "",
            "addressPostcode": "",
            "addressLat": null,
            "addressLng": null
        })),
        "CURRENCY" => Some(serde_json::json!({
            "amountMicros": null,
            "currencyCode": null
        })),
        "ACTOR" => Some(serde_json::json!({
            "source": "MANUAL",
            "context": {},
            "name": "",
            "workspaceMemberId": null
        })),
        "RICH_TEXT" => Some(serde_json::json!({
            "blocknote": null,
            "markdown": null,
            "tiptap": null
        })),
        "RELATION" | "MORPH_RELATION" => {
            if relation_type(field) == Some("MANY_TO_ONE") {
                None
            } else {
                Some(Value::Array(Vec::new()))
            }
        }
        _ => None,
    }
}

fn ordered_view_fields<'a>(
    metadata: &'a RecordViewMetadata,
    view_id: &str,
) -> Vec<&'a RecordViewField> {
    let mut fields: Vec<_> = metadata
        .view_fields
        .iter()
        .filter(|field| field.view_id == view_id && field.is_visible && field.is_active)
        .collect();
    fields.sort_by(|left, right| left.position.total_cmp(&right.position));
    fields
}

fn push_unique<'a>(fields: &mut Vec<&'a FieldMetadata>, field: &'a FieldMetadata) {
    if !fields.iter().any(|existing| std::ptr::eq(*existing, field)) {
        fields.push(field);
    }
}

fn label_first<'a>(
    mut fields: Vec<&'a FieldMetadata>,
    object: &'a ObjectMetadata,
) -> Vec<&'a FieldMetadata> {
    if let Some(label) = object
        .label_identifier_field()
        .filter(|field| is_field_supported(field))
    {
        fields.retain(|field| !std::ptr::eq(*field, label));
        fields.insert(0, label);
    }
    fields
}

fn is_inline_field(field: &FieldMetadata) -> bool {
    if matches!(field.name.as_str(), "createdAt" | "deletedAt") {
        return false;
    }
    !is_relation_field(field) || relation_type(field) == Some("MANY_TO_ONE")
}

fn is_relation_field(field: &FieldMetadata) -> bool {
    matches!(field.field_type.as_str(), "RELATION" | "MORPH_RELATION")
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

fn is_record_form_field_type(field_type: &str) -> bool {
    matches!(
        field_type,
        "ACTOR"
            | "ADDRESS"
            | "ARRAY"
            | "BOOLEAN"
            | "CURRENCY"
            | "DATE"
            | "DATE_TIME"
            | "EMAILS"
            | "FILES"
            | "FULL_NAME"
            | "LINKS"
            | "MORPH_RELATION"
            | "MULTI_SELECT"
            | "NUMBER"
            | "PHONES"
            | "RAW_JSON"
            | "RELATION"
            | "RICH_TEXT"
            | "SELECT"
            | "TEXT"
            | "UUID"
    )
}

fn non_empty_string(value: Option<&Value>) -> Option<&str> {
    value
        .and_then(Value::as_str)
        .filter(|text| !text.is_empty())
}

fn push_text(parts: &mut Vec<String>, value: Option<&str>) {
    if let Some(value) = value.filter(|text| !text.is_empty()) {
        parts.push(value.to_owned());
    }
}

fn display_full_name(value: &Value) -> String {
    let mut parts = Vec::new();
    push_text(&mut parts, non_empty_string(value.get("firstName")));
    push_text(&mut parts, non_empty_string(value.get("lastName")));
    parts.join(" ")
}

fn display_emails(value: &Value) -> String {
    let mut parts = Vec::new();
    push_text(&mut parts, non_empty_string(value.get("primaryEmail")));
    if let Some(emails) = value.get("additionalEmails").and_then(Value::as_array) {
        for email in emails {
            push_text(&mut parts, non_empty_string(Some(email)));
        }
    }
    parts.join(", ")
}

fn display_links(value: &Value) -> String {
    let mut parts = Vec::new();
    let primary = non_empty_string(value.get("primaryLinkLabel"))
        .or_else(|| non_empty_string(value.get("primaryLinkUrl")));
    push_text(&mut parts, primary);
    if let Some(links) = value.get("secondaryLinks").and_then(Value::as_array) {
        for link in links {
            let label =
                non_empty_string(link.get("label")).or_else(|| non_empty_string(link.get("url")));
            push_text(&mut parts, label);
        }
    }
    parts.join(", ")
}

fn display_phones(value: &Value) -> String {
    let mut parts = Vec::new();
    if let Some(number) = display_phone(
        non_empty_string(value.get("primaryPhoneNumber")),
        non_empty_string(value.get("primaryPhoneCallingCode")),
    ) {
        parts.push(number);
    }
    if let Some(phones) = value.get("additionalPhones").and_then(Value::as_array) {
        for phone in phones {
            if let Some(number) = display_phone(
                non_empty_string(phone.get("number")),
                non_empty_string(phone.get("callingCode")),
            ) {
                parts.push(number);
            }
        }
    }
    parts.join(", ")
}

fn display_phone(number: Option<&str>, calling_code: Option<&str>) -> Option<String> {
    let number = number?;
    Some(match calling_code {
        Some(code) if !number.starts_with('+') => format!("{code} {number}"),
        _ => number.to_owned(),
    })
}

fn display_address(value: &Value) -> String {
    let mut parts = Vec::new();
    for key in [
        "addressStreet1",
        "addressStreet2",
        "addressCity",
        "addressState",
        "addressPostcode",
        "addressCountry",
    ] {
        push_text(&mut parts, non_empty_string(value.get(key)));
    }
    parts.join(", ")
}

fn display_currency(value: &Value) -> String {
    let amount = value.get("amountMicros").and_then(format_micros);
    let currency_code = non_empty_string(value.get("currencyCode"));
    match (amount, currency_code) {
        (Some(amount), Some(code)) => format!("{amount} {code}"),
        (Some(amount), None) => amount,
        (None, Some(code)) => code.to_owned(),
        (None, None) => String::new(),
    }
}

fn format_micros(value: &Value) -> Option<String> {
    if let Some(micros) = value.as_i64() {
        return Some(format_scaled_integer(i128::from(micros), 1_000_000));
    }
    if let Some(micros) = value.as_u64() {
        return Some(format_scaled_integer(i128::from(micros), 1_000_000));
    }
    value
        .as_f64()
        .map(|amount| trim_decimal((amount / 1_000_000.0).to_string()))
}

fn format_scaled_integer(value: i128, scale: i128) -> String {
    let sign = if value < 0 { "-" } else { "" };
    let absolute = value.unsigned_abs();
    let whole = absolute / scale as u128;
    let fraction = absolute % scale as u128;
    if fraction == 0 {
        return format!("{sign}{whole}");
    }
    format!("{sign}{whole}.{fraction:06}")
        .trim_end_matches('0')
        .to_owned()
}

fn trim_decimal(value: String) -> String {
    if value.contains('.') {
        value.trim_end_matches('0').trim_end_matches('.').to_owned()
    } else {
        value
    }
}

fn display_select(field: &FieldMetadata, value: &Value) -> String {
    field
        .options
        .as_ref()
        .and_then(Value::as_array)
        .and_then(|options| {
            options
                .iter()
                .find(|option| option.get("value") == Some(value))
        })
        .and_then(|option| option.get("label"))
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_owned()
}

fn display_files(value: &Value) -> String {
    value
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|file| file.get("label").and_then(Value::as_str))
        .collect::<Vec<_>>()
        .join(", ")
}

fn display_many_to_one(field: &FieldMetadata, value: &Value) -> String {
    if relation_type(field) != Some("MANY_TO_ONE") {
        return String::new();
    }

    if let Some(target) = field
        .relation
        .as_ref()
        .map(|relation| &relation.target_object_metadata)
    {
        if let Some(label) = target.label_identifier_field() {
            if let Some(label_value) = value.get(&label.name) {
                let label_text = display_field_value(label, label_value);
                if !label_text.is_empty() {
                    return label_text;
                }
            }
        }
    }

    let join_column = format!("{}Id", field.name);
    value
        .get(&join_column)
        .map(|value| match value {
            Value::String(text) => text.clone(),
            _ => value.to_string(),
        })
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::metadata_store::MinimalView;
    use crate::projection::RelationMetadata;
    use serde_json::json;

    fn active_field(id: &str, name: &str, field_type: &str) -> FieldMetadata {
        serde_json::from_value(json!({
            "id": id,
            "name": name,
            "label": name,
            "type": field_type,
            "isActive": true
        }))
        .unwrap()
    }

    fn object(fields: Vec<FieldMetadata>) -> ObjectMetadata {
        ObjectMetadata {
            id: "person-id".to_owned(),
            name_singular: "person".to_owned(),
            name_plural: "people".to_owned(),
            label_singular: "Person".to_owned(),
            label_plural: "People".to_owned(),
            label_identifier_field_metadata_id: None,
            duplicate_criteria: None,
            fields_list: fields,
            ..Default::default()
        }
    }

    fn target_object(label_name: &str) -> ObjectMetadata {
        let mut target = object(vec![
            active_field("target-id", "id", "UUID"),
            active_field("target-label", label_name, "TEXT"),
        ]);
        target.id = "company-id".to_owned();
        target.name_singular = "company".to_owned();
        target.name_plural = "companies".to_owned();
        if label_name != "name" {
            target.label_identifier_field_metadata_id = Some("target-label".to_owned());
        }
        target
    }

    fn relation_field(name: &str, relation_type: &str, target: ObjectMetadata) -> FieldMetadata {
        let mut field = active_field(name, name, "RELATION");
        field.relation = Some(RelationMetadata {
            relation_type: relation_type.to_owned(),
            target_object_metadata: Box::new(target),
        });
        field
    }

    fn view(id: &str, name: &str, key: Option<&str>) -> MinimalView {
        serde_json::from_value(json!({
            "id": id,
            "name": name,
            "type": "TABLE",
            "key": key,
            "objectMetadataId": "person-id"
        }))
        .unwrap()
    }

    fn view_field(
        id: &str,
        field_id: &str,
        view_id: &str,
        position: f64,
        is_visible: bool,
        is_active: bool,
    ) -> RecordViewField {
        serde_json::from_value(json!({
            "id": id,
            "fieldMetadataId": field_id,
            "viewId": view_id,
            "position": position,
            "isVisible": is_visible,
            "isActive": is_active
        }))
        .unwrap()
    }

    fn sized_view_field(
        id: &str,
        field_id: &str,
        view_id: &str,
        position: f64,
        size: i64,
        aggregate_operation: Option<&str>,
    ) -> RecordViewField {
        serde_json::from_value(json!({
            "id": id,
            "fieldMetadataId": field_id,
            "viewId": view_id,
            "position": position,
            "size": size,
            "aggregateOperation": aggregate_operation,
            "isVisible": true,
            "isActive": true
        }))
        .unwrap()
    }

    fn names(fields: Vec<&FieldMetadata>) -> Vec<&str> {
        fields
            .into_iter()
            .map(|field| field.name.as_str())
            .collect()
    }

    #[test]
    fn field_labels_prefer_metadata_labels_and_fall_back_to_names() {
        let mut field = active_field("title", "title", "TEXT");
        field.label = "Custom title".to_owned();
        assert_eq!(field_label(&field), "Custom title");
        field.label.clear();
        assert_eq!(field_label(&field), "title");
    }

    #[test]
    fn index_fields_order_visible_active_rows_and_force_the_custom_label_first() {
        let mut person = object(vec![
            active_field("name", "name", "TEXT"),
            active_field("title-id", "title", "TEXT"),
            active_field("email", "emails", "EMAILS"),
            active_field("created", "createdAt", "DATE_TIME"),
            active_field("inactive", "inactive", "TEXT"),
            active_field("position", "position", "POSITION"),
        ]);
        person.fields_list[4].is_active = false;
        person.label_identifier_field_metadata_id = Some("title-id".to_owned());
        let metadata = RecordViewMetadata {
            views: vec![view("index", "Index", Some("INDEX"))],
            view_filters: Vec::new(),
            view_sorts: Vec::new(),
            view_groups: Vec::new(),
            view_fields: vec![
                view_field("vf-email", "email", "index", 3.0, true, true),
                view_field("vf-name", "name", "index", 2.0, false, true),
                view_field("vf-title", "title-id", "index", 5.0, true, true),
                view_field("vf-created", "created", "index", 1.0, true, false),
                view_field("vf-inactive", "inactive", "index", 0.0, true, true),
                view_field("vf-position", "position", "index", 4.0, true, true),
            ],
        };

        assert_eq!(
            names(index_fields(&person, &metadata)),
            vec!["title", "emails"]
        );
    }

    #[test]
    fn index_fields_fall_back_to_the_label_identifier_and_created_at() {
        let mut person = object(vec![
            active_field("name", "name", "TEXT"),
            active_field("title-id", "title", "TEXT"),
            active_field("created", "createdAt", "DATE_TIME"),
        ]);
        person.label_identifier_field_metadata_id = Some("title-id".to_owned());

        assert_eq!(
            names(index_fields(&person, &RecordViewMetadata::default())),
            vec!["title", "createdAt"]
        );
    }

    #[test]
    fn fields_for_view_uses_the_selected_view_and_rejects_foreign_views() {
        let mut person = object(vec![
            active_field("title-id", "title", "TEXT"),
            active_field("email", "emails", "EMAILS"),
            active_field("phone", "phones", "PHONES"),
        ]);
        person.label_identifier_field_metadata_id = Some("title-id".to_string());
        let mut metadata = RecordViewMetadata {
            views: vec![
                view("index", "Index", Some("INDEX")),
                view("custom", "Custom", None),
                view("foreign", "Foreign", None),
            ],
            view_filters: Vec::new(),
            view_sorts: Vec::new(),
            view_groups: Vec::new(),
            view_fields: vec![
                view_field("index-email", "email", "index", 0.0, true, true),
                view_field("custom-phone", "phone", "custom", 1.0, true, true),
                view_field("custom-title", "title-id", "custom", 2.0, true, true),
                view_field("foreign-email", "email", "foreign", 0.0, true, true),
            ],
        };
        metadata.views[2].object_metadata_id = "company-id".to_string();
        assert_eq!(
            names(fields_for_view(&person, &metadata, "custom")),
            vec!["phones", "title"]
        );
        assert!(fields_for_view(&person, &metadata, "missing").is_empty());
        assert!(fields_for_view(&person, &metadata, "foreign").is_empty());
    }

    #[test]
    fn table_fields_carry_the_view_size_and_aggregate_operation() {
        let mut person = object(vec![
            active_field("email", "emails", "EMAILS"),
            active_field("title-id", "name", "FULL_NAME"),
            active_field("phone", "phones", "PHONES"),
        ]);
        person.label_identifier_field_metadata_id = Some("title-id".to_string());
        let metadata = RecordViewMetadata {
            views: vec![view("index", "Index", Some("INDEX"))],
            view_filters: Vec::new(),
            view_sorts: Vec::new(),
            view_groups: Vec::new(),
            view_fields: vec![
                sized_view_field(
                    "index-email",
                    "email",
                    "index",
                    1.0,
                    150,
                    Some("COUNT_UNIQUE_VALUES"),
                ),
                sized_view_field("index-title", "title-id", "index", 0.0, 210, None),
                sized_view_field("index-phone", "phone", "index", 2.0, 0, None),
            ],
        };
        let columns = table_fields(&person, &metadata, Some("index"));
        let widths = columns
            .iter()
            .map(|column| (column.field.name.as_str(), column.width))
            .collect::<Vec<_>>();
        assert_eq!(
            widths,
            vec![("name", 210), ("emails", 150), ("phones", 150)]
        );
        let operations = columns
            .iter()
            .map(|column| column.aggregate_operation.as_deref())
            .collect::<Vec<_>>();
        assert_eq!(operations, vec![None, Some("COUNT_UNIQUE_VALUES"), None]);
    }

    #[test]
    fn show_fields_use_the_named_view_visibility_and_sort_inline_names() {
        let mut person = object(vec![
            active_field("title-id", "title", "TEXT"),
            active_field("zeta", "zeta", "TEXT"),
            active_field("alpha", "alpha", "TEXT"),
            active_field("omega", "omega", "TEXT"),
            relation_field("company", "MANY_TO_ONE", target_object("name")),
            active_field("created", "createdAt", "DATE_TIME"),
            active_field("deleted", "deletedAt", "DATE_TIME"),
            active_field("hidden", "hidden", "TEXT"),
            active_field("inactive", "inactive", "TEXT"),
        ]);
        person.label_identifier_field_metadata_id = Some("title-id".to_owned());
        let metadata = RecordViewMetadata {
            views: vec![view("record-page", "personRecordPageFields", None)],
            view_filters: Vec::new(),
            view_sorts: Vec::new(),
            view_groups: Vec::new(),
            view_fields: vec![
                view_field("vf-zeta", "zeta", "record-page", 0.0, true, true),
                view_field("vf-title", "title-id", "record-page", 1.0, true, true),
                view_field("vf-alpha", "alpha", "record-page", 2.0, true, true),
                view_field("vf-company", "company", "record-page", 3.0, true, true),
                view_field("vf-created", "created", "record-page", 4.0, true, true),
                view_field("vf-deleted", "deleted", "record-page", 5.0, true, true),
                view_field("vf-hidden", "hidden", "record-page", 6.0, false, true),
                view_field("vf-inactive", "inactive", "record-page", 7.0, true, false),
            ],
        };

        assert_eq!(
            names(show_fields(&person, &metadata)),
            vec!["title", "alpha", "company", "zeta"]
        );
    }

    #[test]
    fn show_fields_fall_back_to_all_supported_inline_fields() {
        let mut person = object(vec![
            active_field("title-id", "title", "TEXT"),
            active_field("zeta", "zeta", "TEXT"),
            active_field("alpha", "alpha", "TEXT"),
            active_field("omega", "omega", "TEXT"),
            relation_field("company", "MANY_TO_ONE", target_object("name")),
            active_field("created", "createdAt", "DATE_TIME"),
            active_field("deleted", "deletedAt", "DATE_TIME"),
            active_field("position", "position", "POSITION"),
        ]);
        person.label_identifier_field_metadata_id = Some("title-id".to_owned());

        assert_eq!(
            names(show_fields(&person, &RecordViewMetadata::default())),
            vec!["title", "alpha", "company", "omega", "zeta"]
        );
    }

    #[test]
    fn composite_values_format_and_null_values_are_empty() {
        let cases = [
            (
                "FULL_NAME",
                json!({"firstName": "Ada", "lastName": "Lovelace"}),
                "Ada Lovelace",
            ),
            (
                "EMAILS",
                json!({"primaryEmail": "ada@example.com", "additionalEmails": ["grace@example.com"]}),
                "ada@example.com, grace@example.com",
            ),
            (
                "LINKS",
                json!({
                    "primaryLinkLabel": "Website",
                    "primaryLinkUrl": "https://example.com",
                    "secondaryLinks": [{"label": null, "url": "https://secondary.example.com"}]
                }),
                "Website, https://secondary.example.com",
            ),
            (
                "PHONES",
                json!({
                    "primaryPhoneNumber": "555-0100",
                    "primaryPhoneCallingCode": "+1",
                    "additionalPhones": [{"number": "20 7946 0958", "callingCode": "+44"}]
                }),
                "+1 555-0100, +44 20 7946 0958",
            ),
            (
                "ADDRESS",
                json!({
                    "addressStreet1": "1 Main St",
                    "addressStreet2": "Suite 2",
                    "addressCity": "London",
                    "addressState": "Greater London",
                    "addressPostcode": "SW1A 1AA",
                    "addressCountry": "United Kingdom"
                }),
                "1 Main St, Suite 2, London, Greater London, SW1A 1AA, United Kingdom",
            ),
            (
                "CURRENCY",
                json!({"amountMicros": 12_340_000, "currencyCode": "USD"}),
                "12.34 USD",
            ),
            (
                "ACTOR",
                json!({"name": "Ada Lovelace", "source": "MANUAL"}),
                "Ada Lovelace",
            ),
        ];

        for (field_type, value, expected) in cases {
            let field = active_field("field", "field", field_type);
            assert_eq!(display_field_value(&field, &value), expected);
            assert_eq!(display_field_value(&field, &Value::Null), "");
        }
    }

    #[test]
    fn select_labels_and_generic_values_are_formatted() {
        let mut select = active_field("status", "status", "SELECT");
        select.options = Some(json!([{"value": "NEW", "label": "New"}]));
        assert_eq!(display_field_value(&select, &json!("NEW")), "New");
        assert_eq!(display_field_value(&select, &json!("UNKNOWN")), "");

        for (value, expected) in [
            (json!(true), "true"),
            (json!(42), "42"),
            (json!("text"), "text"),
            (json!(["a", "b"]), "[\"a\",\"b\"]"),
            (json!({"key": "value"}), "{\"key\":\"value\"}"),
            (Value::Null, ""),
        ] {
            assert_eq!(
                display_field_value(&active_field("field", "field", "TEXT"), &value),
                expected
            );
        }
    }

    #[test]
    fn file_fields_display_attachment_labels_and_default_to_an_empty_list() {
        let field = active_field("attachments", "attachments", "FILES");
        assert_eq!(
            display_field_value(
                &field,
                &json!([
                    {"fileId": "first", "label": "contract.pdf"},
                    {"fileId": "second", "label": "photo.png"}
                ])
            ),
            "contract.pdf, photo.png"
        );
        assert_eq!(display_field_value(&field, &json!([])), "");
        assert_eq!(create_default_value(&field), Some(json!([])));
    }

    #[test]
    fn date_time_fields_follow_the_field_display_format_settings() {
        let mut relative = active_field("createdAt", "createdAt", "DATE_TIME");
        relative.settings = Some(json!({"displayFormat": "RELATIVE"}));
        let now = 1_796_054_326_641_i64;
        assert_eq!(
            display_field_value_at(&relative, &json!("2026-11-30T13:58:46.641Z"), now),
            "about 2 hours ago"
        );
        assert_eq!(
            display_field_value_at(&relative, &json!("2026-11-28T15:58:46.641Z"), now),
            "2 days ago"
        );

        let absolute = active_field("createdAt", "createdAt", "DATE_TIME");
        assert_eq!(
            display_field_value_at(&absolute, &json!("2026-11-30T15:58:46.641Z"), now),
            "Nov 30, 2026 15:58"
        );

        let mut date = active_field("closeDate", "closeDate", "DATE");
        date.settings = Some(json!({"displayFormat": "RELATIVE"}));
        assert_eq!(
            display_field_value_at(&date, &json!("2026-11-30"), now),
            "Today"
        );
    }

    #[test]
    fn date_time_cells_follow_the_explicit_timezone() {
        let now = 1_796_054_326_641_i64;
        let viewer = GridTimezone::OffsetMinutes(420);
        let mut relative = active_field("createdAt", "createdAt", "DATE_TIME");
        relative.settings = Some(json!({"displayFormat": "RELATIVE"}));
        let absolute = active_field("createdAt", "createdAt", "DATE_TIME");
        let mut date = active_field("closeDate", "closeDate", "DATE");
        date.settings = Some(json!({"displayFormat": "RELATIVE"}));

        assert_eq!(
            display_field_value_in(&absolute, &json!("2026-11-30T15:58:46.641Z"), now, &viewer),
            "Nov 30, 2026 22:58"
        );
        assert_eq!(
            display_field_value_in(
                &absolute,
                &json!("2026-11-30T20:00:00Z"),
                now + 3_600_000,
                &viewer
            ),
            "Dec 1, 2026 03:00"
        );
        assert_eq!(
            display_field_value_in(
                &relative,
                &json!("2026-11-28T16:44:12.635Z"),
                1_796_060_641_000_i64,
                &GridTimezone::Utc
            ),
            "2 days ago"
        );
        assert_eq!(
            display_field_value_in(
                &relative,
                &json!("2026-11-28T16:44:12.635Z"),
                1_796_060_641_000_i64,
                &viewer
            ),
            "3 days ago"
        );
        assert_eq!(
            display_field_value_in(&date, &json!("2026-11-30"), now, &viewer),
            display_field_value_in(&date, &json!("2026-11-30"), now, &GridTimezone::Utc)
        );
    }

    #[test]
    fn many_to_one_relations_use_target_labels_or_join_ids() {
        let company = relation_field("company", "MANY_TO_ONE", target_object("title"));
        assert_eq!(
            display_field_value(&company, &json!({"title": "Acme"})),
            "Acme"
        );
        assert_eq!(
            display_field_value(&company, &json!({"companyId": "company-1"})),
            "company-1"
        );
        assert_eq!(
            display_field_value(&company, &json!({"title": null, "companyId": "company-2"})),
            "company-2"
        );
        assert_eq!(display_field_value(&company, &Value::Null), "");

        let attachments = relation_field("attachments", "ONE_TO_MANY", target_object("name"));
        assert_eq!(
            display_field_value(&attachments, &json!([{"name": "File"}])),
            ""
        );
        let mut morph = company;
        morph.field_type = "MORPH_RELATION".to_owned();
        assert_eq!(display_field_value(&morph, &json!({"title": "Acme"})), "");
    }

    #[test]
    fn supported_editable_and_searchable_filters_match_field_capabilities() {
        let mut text = active_field("text", "text", "TEXT");
        text.is_searchable = true;
        let mut readonly = active_field("readonly", "readonly", "TEXT");
        readonly.is_ui_editable = false;
        readonly.is_searchable = true;
        let mut inactive = active_field("inactive", "inactive", "TEXT");
        inactive.is_active = false;
        inactive.is_searchable = true;
        let mut created_at = active_field("created", "createdAt", "DATE_TIME");
        created_at.is_system = true;
        let mut id = active_field("id", "id", "UUID");
        id.is_system = true;
        id.is_searchable = true;
        let mut position = active_field("position", "position", "POSITION");
        position.is_searchable = true;
        let mut broken_relation = active_field("broken", "broken", "RELATION");
        broken_relation.is_ui_editable = true;
        let person = object(vec![
            text,
            inactive,
            readonly,
            created_at,
            id,
            position,
            active_field("amount", "amount", "NUMERIC"),
            relation_field("company", "MANY_TO_ONE", target_object("name")),
            broken_relation,
            relation_field("attachments", "ONE_TO_MANY", target_object("name")),
        ]);

        assert_eq!(
            names(
                person
                    .fields_list
                    .iter()
                    .filter(|field| is_field_supported(field))
                    .collect()
            ),
            vec![
                "text",
                "readonly",
                "createdAt",
                "amount",
                "company",
                "attachments"
            ]
        );
        assert_eq!(names(editable_fields(&person)), vec!["text", "company"]);
        assert_eq!(names(searchable_fields(&person)), vec!["text", "readonly"]);
    }

    #[test]
    fn label_identifier_cells_render_a_record_chip_and_other_cells_render_text() {
        let name = active_field("name", "name", "FULL_NAME");
        let record = json!({
            "id": "bc41a498-9c3b-44b7-a7b4-29d3b31af2ed",
            "avatarUrl": "",
            "name": {"firstName": "Bob", "lastName": "Diaz"}
        });
        assert_eq!(
            record_cell_content(&name, &record["name"], &record, true),
            CellContent::Chip(CellChip {
                name: "Bob Diaz".to_owned(),
                avatar_url: String::new(),
                shape: CellAvatarShape::Circle,
                color_seed: "bc41a498-9c3b-44b7-a7b4-29d3b31af2ed".to_owned(),
                plain: false,
            })
        );
        assert_eq!(
            record_cell_content(&name, &record["name"], &record, false),
            CellContent::Text("Bob Diaz".to_owned())
        );

        let emails = active_field("emails", "emails", "EMAILS");
        assert_eq!(
            record_cell_content(
                &emails,
                &json!({"primaryEmail": "bob@example.com"}),
                &record,
                false
            ),
            CellContent::Text("bob@example.com".to_owned())
        );

        let avatar = active_field("avatarUrl", "avatarUrl", "TEXT");
        assert_eq!(
            record_cell_content(
                &avatar,
                &json!("https://example.com/a.png"),
                &json!({"id": "r1", "avatarUrl": "https://example.com/a.png"}),
                true
            ),
            CellContent::Chip(CellChip {
                name: "https://example.com/a.png".to_owned(),
                avatar_url: "https://example.com/a.png".to_owned(),
                shape: CellAvatarShape::Circle,
                color_seed: "r1".to_owned(),
                plain: false,
            })
        );
    }

    #[test]
    fn rating_cells_render_a_star_slider_from_the_enum_value() {
        let rating = active_field("rating", "rating", "RATING");
        let record = json!({"id": "record-1"});
        let cases = [
            (json!("RATING_1"), 1),
            (json!("RATING_3"), 3),
            (json!("RATING_5"), 5),
            (json!(null), 0),
            (json!("RATING_9"), 5),
            (json!(""), 0),
        ];
        for (value, filled) in cases {
            assert_eq!(
                record_cell_content(&rating, &value, &record, false),
                CellContent::Rating(CellRating {
                    filled,
                    total: RATING_MAX,
                }),
                "rating value {value}"
            );
        }
    }

    #[test]
    fn numeric_cells_render_empty_instead_of_the_raw_value() {
        let numeric = active_field("credits", "credits", "NUMERIC");
        assert_eq!(
            record_cell_content(&numeric, &json!(42), &json!({"id": "r"}), false),
            CellContent::Text(String::new())
        );
        assert_eq!(
            record_cell_content(&numeric, &json!(42), &json!({"id": "r"}), true),
            CellContent::Text(String::new())
        );
    }

    #[test]
    fn position_and_ts_vector_cells_render_empty() {
        let position = active_field("position", "position", "POSITION");
        let ts_vector = active_field("searchVector", "searchVector", "TS_VECTOR");
        assert_eq!(
            record_cell_content(&position, &json!(3), &json!({"id": "r"}), false),
            CellContent::Text(String::new())
        );
        assert_eq!(
            record_cell_content(&ts_vector, &json!("'query':7"), &json!({"id": "r"}), false),
            CellContent::Text(String::new())
        );
    }

    #[test]
    fn actor_cells_render_a_chip_seeded_by_the_workspace_member() {
        let created_by = active_field("createdBy", "createdBy", "ACTOR");
        assert_eq!(
            record_cell_content(
                &created_by,
                &json!({
                    "source": "MANUAL",
                    "workspaceMemberId": "member-1",
                    "name": null,
                    "context": {}
                }),
                &json!({"id": "record-1"}),
                false
            ),
            CellContent::Chip(CellChip {
                name: String::new(),
                avatar_url: String::new(),
                shape: CellAvatarShape::Circle,
                color_seed: "member-1".to_owned(),
                plain: true,
            })
        );
        assert_eq!(
            record_cell_content(
                &created_by,
                &json!({"source": "API", "workspaceMemberId": null, "name": "Ada"}),
                &json!({"id": "record-1"}),
                false
            ),
            CellContent::Chip(CellChip {
                name: "Ada".to_owned(),
                avatar_url: String::new(),
                shape: CellAvatarShape::Square,
                color_seed: String::new(),
                plain: true,
            })
        );
    }

    #[test]
    fn default_values_use_metadata_or_upstream_empty_shapes() {
        let text = active_field("text", "text", "TEXT");
        assert_eq!(create_default_value(&text), Some(json!("")));

        let boolean = active_field("boolean", "boolean", "BOOLEAN");
        assert_eq!(create_default_value(&boolean), Some(json!(true)));
        let mut boolean_with_default = boolean;
        boolean_with_default.default_value = Some(json!(false));
        assert_eq!(
            create_default_value(&boolean_with_default),
            Some(json!(false))
        );

        assert_eq!(
            create_default_value(&active_field("name", "name", "FULL_NAME")),
            Some(json!({"firstName": "", "lastName": ""}))
        );
        assert_eq!(
            create_default_value(&active_field("status", "status", "SELECT")),
            None
        );
        assert_eq!(
            create_default_value(&relation_field(
                "company",
                "MANY_TO_ONE",
                target_object("name")
            )),
            None
        );
        assert_eq!(
            create_default_value(&relation_field(
                "attachments",
                "ONE_TO_MANY",
                target_object("name")
            )),
            Some(json!([]))
        );
    }

    #[test]
    fn the_view_chip_carries_the_only_record_count() {
        assert_eq!(view_picker_count_label(1), "· 1");
        assert_eq!(view_picker_count_label(42), "· 42");
    }

    #[test]
    fn the_footer_disappears_once_every_row_is_loaded() {
        assert!(!shows_record_table_footer(1, 1));
        assert!(!shows_record_table_footer(20, 20));
        assert!(!shows_record_table_footer(0, 0));
        assert!(shows_record_table_footer(20, 21));
        assert!(shows_record_table_footer(0, 1));
    }
}
