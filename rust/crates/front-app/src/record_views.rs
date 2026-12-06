use std::collections::BTreeMap;
use std::collections::HashMap;
use std::sync::Arc;

use front_core::metadata_store::RecordViewGroup;
use front_core::metadata_store::RecordViewMetadata;
use front_core::projection::FieldMetadata;
use front_core::projection::ObjectMetadata;
use front_core::record_fields::display_field_value;
use front_core::record_fields::fields_for_view;
use front_core::record_fields::index_fields;
use front_core::record_fields::record_cell_content;
use front_core::record_fields::CellAvatarShape;
use front_core::record_fields::CellChip;
use front_core::record_fields::CellContent;
#[cfg(target_arch = "wasm32")]
use front_ui::components::overlay_support::has_open_overlay;
use front_ui::components::Avatar;
use front_ui::components::AvatarShape;
use front_ui::components::AvatarSize;
use front_ui::components::Chip;
use front_ui::components::ChipSize;
use front_ui::components::ChipVariant;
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
#[cfg(target_arch = "wasm32")]
use wasm_bindgen::closure::Closure;
use wasm_bindgen::JsCast;
use web_sys::DragEvent;
use web_sys::KeyboardEvent;

use crate::app::AuthState;
#[cfg(target_arch = "wasm32")]
use crate::command_menu::is_editable_event_target;
#[cfg(target_arch = "wasm32")]
use crate::hotkeys::board_navigation_chord;
#[cfg(target_arch = "wasm32")]
use crate::hotkeys::focus_board_card;
#[cfg(target_arch = "wasm32")]
use crate::hotkeys::HotkeySpec;
#[cfg(target_arch = "wasm32")]
use crate::hotkeys::Modifiers;
use crate::records::update_record;
use crate::records::KanbanGroupPage;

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
    pub group_pages: Vec<KanbanGroupPage>,
    pub loading_group: Option<Option<String>>,
    pub on_load_more: Callback<Option<String>>,
    pub relation_group_labels: HashMap<String, String>,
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
            view! { <RecordKanbanView records=records object=object view_metadata=view_metadata view_id=view_id group_counts=kanban_options.group_counts group_pages=kanban_options.group_pages loading_group=kanban_options.loading_group on_load_more=kanban_options.on_load_more relation_group_labels=kanban_options.relation_group_labels on_drop_success=kanban_options.on_drop_success token=kanban_options.token /> }.into_any()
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
        .filter(|field| {
            field.is_active
                && (field.field_type == "SELECT"
                    || (field.field_type == "RELATION"
                        && field
                            .relation
                            .as_ref()
                            .is_some_and(|relation| relation.relation_type == "MANY_TO_ONE")))
        })
        .or_else(|| {
            object
                .fields_list
                .iter()
                .find(|field| field.field_type == "SELECT" && field.is_active && !field.is_system)
        })
        .cloned()
        .unwrap_or_else(|| label_field(object))
}

fn board_avatar_shape(shape: CellAvatarShape) -> AvatarShape {
    match shape {
        CellAvatarShape::Square => AvatarShape::Square,
        CellAvatarShape::RoundedSquare => AvatarShape::RoundedSquare,
        CellAvatarShape::Circle => AvatarShape::Circle,
    }
}

fn board_card_chip(record: &Value, label: &FieldMetadata) -> CellChip {
    let name = display_record_field(record, label);
    match record_cell_content(label, &record[label.name.as_str()].clone(), record, true) {
        CellContent::Chip(chip) => chip,
        CellContent::Text(_) | CellContent::Rating(_) => CellChip {
            name: name.clone(),
            avatar_url: String::new(),
            shape: CellAvatarShape::Circle,
            color_seed: record["id"].as_str().unwrap_or_default().to_owned(),
            plain: true,
        },
    }
}

fn board_card_header(record: &Value, label: &FieldMetadata) -> AnyView {
    let chip = board_card_chip(record, label);
    view! {
        <Chip
            variant=ChipVariant::Plain
            size=ChipSize::Sm
            clickable=false
            class="record-kanban-card-chip"
            start_element=view! {
                <Avatar
                    name=chip.name.clone()
                    color_seed=chip.color_seed.clone()
                    image_url=chip.avatar_url.clone()
                    size=AvatarSize::Sm
                    shape=board_avatar_shape(chip.shape)
                />
            }
            .into_any()
        >
            {chip.name}
        </Chip>
    }
    .into_any()
}

fn board_card_rows(record: &Value, fields: &[FieldMetadata]) -> Vec<(String, String, String)> {
    fields
        .iter()
        .map(|field| {
            (
                field.name.clone(),
                field.label.clone(),
                display_record_field(record, field),
            )
        })
        .collect()
}

const BOARD_SKELETON_CARD_COUNT: usize = 10;

#[derive(Clone)]
struct KanbanColumn {
    value: Option<String>,
    title: String,
    count: usize,
    records: Vec<Value>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct KeyboardCardMove {
    record_id: String,
    target_value: Option<String>,
}

fn next_keyboard_group_value(
    columns: &[KanbanColumn],
    current_value: &Option<String>,
    direction: isize,
) -> Option<Option<String>> {
    let current_index = columns
        .iter()
        .position(|column| &column.value == current_value)?;
    let next_index = current_index.checked_add_signed(direction)?;
    columns.get(next_index).map(|column| column.value.clone())
}

fn keyboard_group_title(columns: &[KanbanColumn], value: &Option<String>) -> String {
    columns
        .iter()
        .find(|column| &column.value == value)
        .map(|column| column.title.clone())
        .unwrap_or_else(|| String::from("No Value"))
}

fn keyboard_move_success_announcement(record: &str, target: &str) -> String {
    format!("Moved {record} to {target}.")
}

fn keyboard_move_failure_announcement(record: &str, target: &str, error: &str) -> String {
    format!("Could not move {record} to {target}. {error}")
}

fn keyboard_move_cancel_announcement(record: &str) -> String {
    format!("Cancelled moving {record}.")
}

#[cfg(any(target_arch = "wasm32", test))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum BoardNavigation {
    Left,
    Right,
    Up,
    Down,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct BoardCardIndex {
    column: usize,
    row: usize,
}

#[cfg(any(target_arch = "wasm32", test))]
fn first_available_board_card(columns: &[KanbanColumn]) -> Option<BoardCardIndex> {
    columns
        .iter()
        .enumerate()
        .find(|(_, column)| !column.records.is_empty())
        .map(|(column, _)| BoardCardIndex { column, row: 0 })
}

#[cfg(any(target_arch = "wasm32", test))]
fn move_board_card_horizontally(
    columns: &[KanbanColumn],
    current: BoardCardIndex,
    direction: BoardNavigation,
) -> Option<BoardCardIndex> {
    if columns.is_empty() {
        return None;
    }
    let limit = columns.len();
    let offset: isize = if direction == BoardNavigation::Right {
        1
    } else {
        -1
    };
    let mut column = current.column as isize + offset;
    if column < 0 {
        column = 0;
    }
    if column as usize >= limit {
        column = limit as isize - 1;
    }
    let mut column = column as usize;
    if column == current.column {
        return Some(current);
    }
    let initial = column;
    loop {
        if let Some(target) = columns.get(column) {
            if !target.records.is_empty() {
                return Some(BoardCardIndex {
                    column,
                    row: current.row.min(target.records.len() - 1),
                });
            }
        }
        let advanced = column as isize + offset;
        if advanced < 0 || advanced as usize >= limit {
            return first_available_board_card(columns);
        }
        column = advanced as usize;
        if (offset > 0 && column <= initial) || (offset < 0 && column >= initial) {
            return Some(current);
        }
    }
}

#[cfg(any(target_arch = "wasm32", test))]
fn move_board_card_vertically(
    columns: &[KanbanColumn],
    current: BoardCardIndex,
    direction: BoardNavigation,
) -> Option<BoardCardIndex> {
    let Some(column) = columns.get(current.column) else {
        return first_available_board_card(columns);
    };
    if column.records.is_empty() {
        return first_available_board_card(columns);
    }
    let offset: isize = if direction == BoardNavigation::Down {
        1
    } else {
        -1
    };
    let mut row = current.row as isize + offset;
    if row < 0 {
        row = 0;
    }
    if row as usize >= column.records.len() {
        row = column.records.len() as isize - 1;
    }
    let row = row as usize;
    if row == current.row {
        return Some(current);
    }
    Some(BoardCardIndex {
        column: current.column,
        row,
    })
}

#[cfg(any(target_arch = "wasm32", test))]
fn move_board_card_focus(
    columns: &[KanbanColumn],
    current: Option<BoardCardIndex>,
    direction: BoardNavigation,
) -> Option<BoardCardIndex> {
    if columns.is_empty() {
        return None;
    }
    let Some(current) = current else {
        return first_available_board_card(columns);
    };
    match direction {
        BoardNavigation::Left | BoardNavigation::Right => {
            move_board_card_horizontally(columns, current, direction)
        }
        BoardNavigation::Up | BoardNavigation::Down => {
            move_board_card_vertically(columns, current, direction)
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct BoardSelectionRange {
    anchor: String,
    head: String,
    added: Vec<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct BoardSelection {
    selected: Vec<String>,
    range: Option<BoardSelectionRange>,
}

impl BoardSelection {
    fn contains(&self, record_id: &str) -> bool {
        self.selected.iter().any(|selected| selected == record_id)
    }
}

#[cfg(any(target_arch = "wasm32", test))]
fn board_displayed_record_ids(columns: &[KanbanColumn]) -> Vec<String> {
    columns
        .iter()
        .flat_map(|column| column.records.iter())
        .filter_map(|record| record["id"].as_str().map(str::to_string))
        .collect()
}

#[cfg(any(target_arch = "wasm32", test))]
fn toggle_board_record_selection(
    selection: &mut BoardSelection,
    displayed: &[String],
    record_id: &str,
    should_select_range: bool,
) {
    if should_select_range {
        if let Some(range) = selection.range.clone() {
            let anchor_index = displayed.iter().position(|id| *id == range.anchor);
            let target_index = displayed.iter().position(|id| id == record_id);
            if let (Some(anchor_index), Some(target_index)) = (anchor_index, target_index) {
                let (lo, hi) = if anchor_index <= target_index {
                    (anchor_index, target_index)
                } else {
                    (target_index, anchor_index)
                };
                let range_ids = &displayed[lo..=hi];
                let previously_added = range.added.clone();
                let added = range_ids
                    .iter()
                    .filter(|id| {
                        previously_added.iter().any(|previous| previous == *id)
                            || !selection.contains(id)
                    })
                    .cloned()
                    .collect::<Vec<_>>();
                selection.selected.retain(|id| {
                    !previously_added.iter().any(|previous| previous == id)
                        || range_ids.iter().any(|range_id| range_id == id)
                });
                for id in range_ids {
                    if !selection.contains(id) {
                        selection.selected.push(id.clone());
                    }
                }
                selection.range = Some(BoardSelectionRange {
                    anchor: range.anchor,
                    head: record_id.to_string(),
                    added,
                });
                return;
            }
        }
    }
    if selection.contains(record_id) {
        selection.selected.retain(|id| id != record_id);
        selection.range = None;
    } else {
        selection.selected.push(record_id.to_string());
        selection.range = Some(BoardSelectionRange {
            anchor: record_id.to_string(),
            head: record_id.to_string(),
            added: Vec::new(),
        });
    }
}

#[cfg(any(target_arch = "wasm32", test))]
fn select_all_board_records(selection: &mut BoardSelection, selectable: &[String]) {
    if !selection.selected.is_empty() && selection.selected.len() == selectable.len() {
        *selection = BoardSelection::default();
        return;
    }
    for id in selectable {
        if !selection.contains(id) {
            selection.selected.push(id.clone());
        }
    }
    selection.range = None;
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

fn board_group_tag(field: &FieldMetadata, value: Option<&str>) -> (String, bool) {
    let color = value
        .and_then(|value| select_option(field, value))
        .and_then(|(_, color)| color)
        .filter(|color| color.bytes().all(|byte| byte.is_ascii_lowercase()));
    match color {
        Some(color) => (
            format!("--kb-chip-bg: var(--t-tag-background-{color}); --kb-chip-text: var(--t-tag-text-{color})"),
            false,
        ),
        None => (
            String::from("--kb-chip-bg: transparent; --kb-chip-text: var(--t-font-color-secondary)"),
            if field.field_type == "SELECT" {
                value.is_none()
            } else {
                !value.is_some_and(|value| !value.is_empty())
            },
        ),
    }
}

fn groups_for_view(
    view_metadata: &RecordViewMetadata,
    view_id: Option<&str>,
) -> Vec<RecordViewGroup> {
    let mut groups = view_id
        .into_iter()
        .flat_map(|view_id| {
            view_metadata
                .view_groups
                .iter()
                .filter(move |group| group.view_id == view_id)
        })
        .cloned()
        .collect::<Vec<_>>();
    groups.sort_by(|left, right| {
        left.position
            .partial_cmp(&right.position)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| left.id.cmp(&right.id))
    });
    groups
}

pub(crate) fn kanban_group_values(
    field: &FieldMetadata,
    view_metadata: &RecordViewMetadata,
    view_id: Option<&str>,
) -> Vec<Option<String>> {
    let groups = groups_for_view(view_metadata, view_id);
    if view_id.is_some() || !groups.is_empty() {
        return groups
            .into_iter()
            .filter(|group| group.is_visible)
            .filter_map(|group| {
                if group.field_value.is_empty() {
                    field.is_nullable.then_some(None)
                } else if field.field_type == "SELECT" {
                    select_option(field, &group.field_value).map(|_| Some(group.field_value))
                } else if is_many_to_one_group_field(field) {
                    Some(Some(group.field_value))
                } else {
                    None
                }
            })
            .collect();
    }

    if field.field_type != "SELECT" {
        return Vec::new();
    }

    let mut values = field
        .options
        .as_ref()
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|option| option.get("value").and_then(Value::as_str))
        .filter(|value| !value.is_empty())
        .map(|value| Some(value.to_string()))
        .collect::<Vec<_>>();
    if field.is_nullable {
        values.push(None);
    }
    values
}

pub(crate) fn is_many_to_one_group_field(field: &FieldMetadata) -> bool {
    field.field_type == "RELATION"
        && field
            .relation
            .as_ref()
            .is_some_and(|relation| relation.relation_type == "MANY_TO_ONE")
}

fn record_group_value(record: &Value, field: &FieldMetadata) -> Option<String> {
    if is_many_to_one_group_field(field) {
        return record
            .get(&field.name)
            .and_then(|relation| relation.get("id"))
            .and_then(Value::as_str)
            .or_else(|| {
                record
                    .get(format!("{}Id", field.name))
                    .and_then(Value::as_str)
            })
            .filter(|value| !value.is_empty())
            .map(str::to_string);
    }

    record
        .get(&field.name)
        .and_then(Value::as_str)
        .filter(|value| !value.is_empty())
        .map(str::to_string)
}

fn column_offers_load_more(
    value: &Option<String>,
    loaded_cards: usize,
    group_pages: &[KanbanGroupPage],
) -> bool {
    group_pages
        .iter()
        .any(|page| &page.value == value && page.shows_load_more(loaded_cards))
}

fn relation_group_title(
    records: &[Value],
    field: &FieldMetadata,
    relation_group_labels: &HashMap<String, String>,
    value: &str,
) -> String {
    if let Some(label) = relation_group_labels.get(value) {
        return label.clone();
    }
    let Some(target) = field
        .relation
        .as_ref()
        .map(|relation| relation.target_object_metadata.as_ref())
    else {
        return value.to_string();
    };
    let Some(label_field) = target.label_identifier_field() else {
        return value.to_string();
    };
    records
        .iter()
        .filter_map(|record| record.get(&field.name))
        .find(|related| related["id"].as_str() == Some(value))
        .map(|related| display_record_field(related, label_field))
        .filter(|label| !label.is_empty())
        .unwrap_or_else(|| value.to_string())
}

fn kanban_columns(
    records: &[Value],
    field: &FieldMetadata,
    view_metadata: &RecordViewMetadata,
    view_id: Option<&str>,
    group_counts: &[(Option<String>, usize)],
    relation_group_labels: &HashMap<String, String>,
) -> Vec<KanbanColumn> {
    let hide_empty_groups = view_id
        .and_then(|view_id| view_metadata.views.iter().find(|view| view.id == view_id))
        .is_some_and(|view| view.should_hide_empty_groups);
    let all_groups = groups_for_view(view_metadata, view_id);
    let has_configured_groups = view_id.is_some() || !all_groups.is_empty();
    let configured_values = if !has_configured_groups {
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
        all_groups
            .iter()
            .filter(|group| group.is_visible)
            .filter_map(|group| {
                if group.field_value.is_empty() {
                    field.is_nullable.then_some(None)
                } else if field.field_type == "SELECT" {
                    select_option(field, &group.field_value)
                        .map(|_| Some(group.field_value.clone()))
                } else if is_many_to_one_group_field(field) {
                    Some(Some(group.field_value.clone()))
                } else {
                    None
                }
            })
            .collect::<Vec<_>>()
    };

    let has_empty_record = group_counts
        .iter()
        .any(|(value, count)| value.is_none() && *count > 0)
        || records
            .iter()
            .any(|record| record_group_value(record, field).is_none());
    let mut values = configured_values;
    if !has_configured_groups
        && field.field_type == "SELECT"
        && field.is_nullable
        && has_empty_record
        && !values.iter().any(Option::is_none)
    {
        values.push(None);
    }

    let count_by_value = group_counts.iter().cloned().collect::<HashMap<_, _>>();
    let mut columns = values
        .into_iter()
        .map(|value| {
            let title = value.as_deref().map_or_else(
                || String::from("No Value"),
                |value| {
                    if field.field_type == "SELECT" {
                        select_option(field, value)
                            .map(|(label, _)| label)
                            .unwrap_or_else(|| value.to_string())
                    } else if is_many_to_one_group_field(field) {
                        relation_group_title(records, field, relation_group_labels, value)
                    } else {
                        value.to_string()
                    }
                },
            );
            KanbanColumn {
                count: count_by_value.get(&value).copied().unwrap_or_default(),
                value,
                title,
                records: Vec::new(),
            }
        })
        .collect::<Vec<_>>();

    for record in records {
        let value = record_group_value(record, field);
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
        || (field.field_type != "SELECT" && !is_many_to_one_group_field(field))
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
            .any(|row_permission| {
                row_permission["canUpdateRecords"].as_bool() == Some(true)
                    && !row_permission["uneditableFields"]
                        .as_array()
                        .into_iter()
                        .flatten()
                        .any(|field_id| field_id.as_str() == Some(field.id.as_str()))
            })
}

fn kanban_drop_update(field: &FieldMetadata, target: Option<String>) -> Value {
    let field_name = if is_many_to_one_group_field(field) {
        format!("{}Id", field.name)
    } else {
        field.name.clone()
    };
    json!({ (field_name): target })
}

pub const RECORD_BOARD_COLUMN_PADDING_AND_BORDER_WIDTH: usize = 17;

#[component]
pub fn RecordKanbanView(
    records: Vec<Value>,
    object: ObjectMetadata,
    view_metadata: RecordViewMetadata,
    view_id: Option<String>,
    group_counts: Vec<(Option<String>, usize)>,
    group_pages: Vec<KanbanGroupPage>,
    loading_group: Option<Option<String>>,
    on_load_more: Callback<Option<String>>,
    relation_group_labels: HashMap<String, String>,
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
    let columns = Arc::new(kanban_columns(
        &records,
        &group_field,
        &view_metadata,
        view_id.as_deref(),
        &group_counts,
        &relation_group_labels,
    ));
    let enumerated_columns = columns.iter().cloned().enumerate().collect::<Vec<_>>();
    let enumerated_header_columns = enumerated_columns.clone();
    let group_field_for_header = group_field.clone();
    let columns_for_cards = Arc::clone(&columns);
    let pending = RwSignal::new(false);
    let dragged_record = RwSignal::new(None::<String>);
    let drop_error = RwSignal::new(None::<String>);
    let keyboard_move = RwSignal::new(None::<KeyboardCardMove>);
    let keyboard_status = RwSignal::new(String::new());
    let focused_board_card = RwSignal::new(None::<BoardCardIndex>);
    let board_selection = RwSignal::new(BoardSelection::default());
    let move_record_to_group = Callback::new({
        let records = records.clone();
        let object = object.clone();
        let field = group_field.clone();
        let token = token.clone();
        let auth = auth.clone();
        move |(record_id, target_value, announcement): (
            String,
            Option<String>,
            Option<(String, String)>,
        )| {
            if pending.get_untracked() {
                return;
            }
            let Some(record) = records
                .iter()
                .find(|record| record["id"].as_str() == Some(record_id.as_str()))
            else {
                return;
            };
            if record_group_value(record, &field) == target_value {
                if let Some((record, target)) = announcement {
                    keyboard_status.set(format!("{record} is already in {target}."));
                }
                return;
            }
            let Some(token) = token.clone().or_else(|| auth.token.get_untracked()) else {
                drop_error.set(Some(String::from("You must be signed in to move records")));
                if let Some((record, target)) = announcement {
                    keyboard_status.set(keyboard_move_failure_announcement(
                        &record,
                        &target,
                        "You must be signed in.",
                    ));
                }
                return;
            };
            let data = kanban_drop_update(&field, target_value);
            let object = object.clone();
            let keyboard_status = keyboard_status;
            pending.set(true);
            drop_error.set(None);
            crate::app::spawn_scoped(async move {
                match update_record(&token, &object, &record_id, data).await {
                    Ok(_) => {
                        pending.set(false);
                        if let Some((record, target)) = announcement {
                            keyboard_status
                                .set(keyboard_move_success_announcement(&record, &target));
                        }
                        on_drop_success.run(());
                    }
                    Err(message) => {
                        pending.set(false);
                        if let Some((record, target)) = announcement {
                            keyboard_status.set(keyboard_move_failure_announcement(
                                &record, &target, &message,
                            ));
                        }
                        drop_error.set(Some(message));
                    }
                }
            });
        }
    });
    #[cfg(target_arch = "wasm32")]
    if let Some(window) = web_sys::window() {
        let displayed_record_ids = Arc::new(board_displayed_record_ids(&columns));
        let board_select = StoredValue::new_local(HotkeySpec::parse("x"));
        let board_select_range = StoredValue::new_local(HotkeySpec::parse("shift+x"));
        let board_select_all = StoredValue::new_local(HotkeySpec::parse("ctrl+a, meta+a"));
        let board_escape = StoredValue::new_local(HotkeySpec::parse("Escape"));
        let board_navigate = StoredValue::new_local(board_navigation_chord());
        let board_hotkeys = StoredValue::new_local(Closure::<dyn FnMut(&KeyboardEvent)>::new(
            move |event: &KeyboardEvent| {
                if has_open_overlay() || is_editable_event_target(event) {
                    return;
                }
                if keyboard_move.get_untracked().is_some() {
                    return;
                }
                let card_target = event
                    .target()
                    .and_then(|target| target.dyn_into::<web_sys::Element>().ok())
                    .and_then(|element| element.closest(".record-kanban-card").ok().flatten())
                    .and_then(|card| card.dyn_into::<web_sys::HtmlElement>().ok());
                let modifiers = Modifiers::from_event(event);
                let card_index = card_target.as_ref().and_then(|card| {
                    let raw = card.get_attribute("data-kanban-card")?;
                    let (column, row) = raw.split_once('-')?;
                    Some(BoardCardIndex {
                        column: column.parse().ok()?,
                        row: row.parse().ok()?,
                    })
                });
                let direction = if board_navigate
                    .with_value(|spec| spec.matches(event.key().as_str(), modifiers))
                {
                    match event.key().as_str() {
                        "ArrowLeft" => Some(BoardNavigation::Left),
                        "ArrowRight" => Some(BoardNavigation::Right),
                        "ArrowUp" => Some(BoardNavigation::Up),
                        "ArrowDown" => Some(BoardNavigation::Down),
                        _ => None,
                    }
                } else {
                    None
                };
                if card_target.is_some() {
                    let Some(card_index) = card_index else {
                        return;
                    };
                    if let Some(direction) = direction.filter(|_| modifiers == Modifiers::NONE) {
                        let next = move_board_card_focus(&columns, Some(card_index), direction);
                        if next == Some(card_index) || next.is_none() {
                            return;
                        }
                        event.prevent_default();
                        event.stop_immediate_propagation();
                        if let Some(next) = next {
                            focused_board_card.set(Some(next));
                            focus_board_card(next.column, next.row);
                        }
                        return;
                    }
                    if board_escape.with_value(|spec| spec.matches_event(event)) {
                        event.prevent_default();
                        event.stop_immediate_propagation();
                        focused_board_card.set(None);
                        board_selection.set(BoardSelection::default());
                        if let Some(card) = card_target.as_ref() {
                            let _ = card.blur();
                        }
                        return;
                    }
                    if let Some(record_id) = card_target
                        .as_ref()
                        .and_then(|card| card.get_attribute("data-record-id"))
                    {
                        if board_select.with_value(|spec| spec.matches_event(event)) {
                            event.prevent_default();
                            event.stop_immediate_propagation();
                            board_selection.update(|selection| {
                                toggle_board_record_selection(
                                    selection,
                                    &displayed_record_ids,
                                    &record_id,
                                    false,
                                )
                            });
                            return;
                        }
                        if board_select_range.with_value(|spec| spec.matches_event(event)) {
                            event.prevent_default();
                            event.stop_immediate_propagation();
                            board_selection.update(|selection| {
                                toggle_board_record_selection(
                                    selection,
                                    &displayed_record_ids,
                                    &record_id,
                                    true,
                                )
                            });
                            return;
                        }
                    }
                    if board_select_all.with_value(|spec| spec.matches_event(event)) {
                        event.prevent_default();
                        event.stop_immediate_propagation();
                        board_selection.update(|selection| {
                            select_all_board_records(selection, &displayed_record_ids)
                        });
                        return;
                    }
                    return;
                }
                if let Some(_direction) = direction.filter(|_| modifiers == Modifiers::NONE) {
                    event.prevent_default();
                    event.stop_immediate_propagation();
                    let next = move_board_card_focus(
                        &columns,
                        focused_board_card.get_untracked(),
                        BoardNavigation::Down,
                    );
                    if let Some(next) = next {
                        focused_board_card.set(Some(next));
                        focus_board_card(next.column, next.row);
                    }
                    return;
                }
                if board_escape.with_value(|spec| spec.matches_event(event)) {
                    event.prevent_default();
                    event.stop_immediate_propagation();
                    focused_board_card.set(None);
                    board_selection.set(BoardSelection::default());
                    return;
                }
                if board_select_all.with_value(|spec| spec.matches_event(event)) {
                    event.prevent_default();
                    event.stop_immediate_propagation();
                    board_selection.update(|selection| {
                        select_all_board_records(selection, &displayed_record_ids)
                    });
                }
            },
        ));
        board_hotkeys.with_value(|callback| {
            let _ = window.add_event_listener_with_callback_and_bool(
                "keydown",
                callback.as_ref().unchecked_ref(),
                true,
            );
        });
        let board_hotkeys_for_cleanup = board_hotkeys;
        on_cleanup(move || {
            let Some(window) = web_sys::window() else {
                return;
            };
            board_hotkeys_for_cleanup.with_value(|callback| {
                let _ = window.remove_event_listener_with_callback_and_bool(
                    "keydown",
                    callback.as_ref().unchecked_ref(),
                    true,
                );
            });
        });
    }
    view! {
        <div class="record-kanban" role="region" aria-label="Kanban board" style=format!("--record-board-column-inset: {RECORD_BOARD_COLUMN_PADDING_AND_BORDER_WIDTH}px")>
            <span class="record-kanban-sr-only" role="status" aria-live="polite">
                {move || keyboard_status.get()}
            </span>
            <Show when=move || drop_error.get().is_some()>
                <p class="record-kanban-error" role="alert">{move || drop_error.get().unwrap_or_default()}</p>
            </Show>
            <div class="record-kanban-board">
                <div class="record-kanban-header-row">
                    <For each=move || enumerated_header_columns.clone() key=|(_, column)| column.value.clone().unwrap_or_default() let((_, column))>
                        {
                            let title = column.title.clone();
                            let count = column.count;
                            let value_key = column.value.clone();
                            let (chip_style, chip_is_no_value) =
                                board_group_tag(&group_field_for_header, value_key.as_deref());
                            view! {
                                <div class="record-kanban-header-cell" data-kanban-value=value_key.unwrap_or_default()>
                                    <div class="record-kanban-header-left">
                                        <span class="record-kanban-header-option" data-tag={if chip_is_no_value { "outline" } else { "value" }} style=chip_style>{title}</span>
                                        <span class="record-kanban-count">{count}</span>
                                    </div>
                                </div>
                            }
                        }
                    </For>
                </div>
                <div class="record-kanban-body">
                    <For each=move || enumerated_columns.clone() key=|(_, column)| column.value.clone().unwrap_or_default() let((column_index, column))>
                {
                    let target_value = column.value.clone();
                    let target_records = column.records.clone();
                    let enumerated_records = target_records
                        .clone()
                        .into_iter()
                        .enumerate()
                        .collect::<Vec<_>>();
                    let target_key = target_value.clone();
                    let loaded_cards = target_records.len();
                    let skeleton_row_count = fields.len();
                    let more_group_value = target_value.clone();
                    let show_load_more =
                        column_offers_load_more(&more_group_value, loaded_cards, &group_pages);
                    let more_loading = loading_group
                        .as_ref()
                        .is_some_and(|loading| loading == &more_group_value);
                    let load_more_for_column = on_load_more;
                    let pending_for_drop = pending;
                    let move_record_for_drop = move_record_to_group;
                    let plural_for_cards = plural.clone();
                    let label_for_cards = label.clone();
                    let fields_for_cards = fields.clone();
                    let group_field_for_cards = group_field.clone();
                    let columns_for_card = Arc::clone(&columns_for_cards);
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
                                move_record_for_drop.run((record_id, target_value.clone(), None));
                            }
                        >
                            <div class="record-kanban-cards">
                                <For each=move || enumerated_records.clone() key=|(_, record)| record["id"].as_str().unwrap_or_default().to_string() let((row_index, record))>
                                    {
                                        let record_id = record["id"].as_str().unwrap_or_default().to_string();
                                        let keyboard_record_id = record_id.clone();
                                        let href_id = record_id.clone();
                                        let card_position = format!("{column_index}-{row_index}");
                                        let selected_record_id = record_id.clone();
                                        let focus_index = BoardCardIndex {
                                            column: column_index,
                                            row: row_index,
                                        };
                                        let title = display_record_field(&record, &label_for_cards);
                                        let group_field_for_card = group_field_for_cards.clone();
                                        let record_group_value =
                                            record_group_value(&record, &group_field_for_card);
                                        let columns_for_keyboard = Arc::clone(&columns_for_card);
                                        let keyboard_record_id_for_class = keyboard_record_id.clone();
                                        let keyboard_record_id_for_grabbed = keyboard_record_id.clone();
                                        let keyboard_record_id_for_keydown = keyboard_record_id.clone();
                                        let keyboard_move_for_card = keyboard_move;
                                        let keyboard_status_for_card = keyboard_status;
                                        let board_selection_for_card = board_selection;
                                        let focused_board_card_for_card = focused_board_card;
                                        let move_record_for_card = move_record_to_group;
                                        let keyboard_title = title.clone();
                                        let dragged_record_for_start = dragged_record;
                                        let dragged_record_for_end = dragged_record;
                                        let dragged_record_for_attr = dragged_record;
                                        let dragged_record_for_grabbed = dragged_record;
                                        let record_id_for_grabbed = record_id.clone();
                                        let record_id_for_drag_attr = record_id.clone();
                                        let rows = board_card_rows(&record, &fields_for_cards);
                                        let header = board_card_header(&record, &label_for_cards);
                                        view! {
                                            <A href=format!("/objects/{}/{href_id}", plural_for_cards)
                                                attr:class=move || if keyboard_move.get().as_ref().is_some_and(|active| active.record_id == keyboard_record_id_for_class) { "record-kanban-card record-kanban-card-keyboard-active" } else { "record-kanban-card" }
                                                attr:draggable=can_move_records
                                                attr:tabindex="0"
                                                attr:data-kanban-card=card_position
                                                attr:data-record-id=selected_record_id.clone()
                                                attr:data-selected=move || if board_selection_for_card.with(|selection| selection.contains(&selected_record_id)) { "true" } else { "false" }
                                                attr:data-focused=move || if focused_board_card_for_card.get() == Some(focus_index) { "true" } else { "false" }
                                                attr:aria-keyshortcuts="Space Enter Escape ArrowLeft ArrowRight ArrowUp ArrowDown x shift+x ctrl+a meta+a"
                                                attr:aria-grabbed=move || if keyboard_move.get().as_ref().is_some_and(|active| active.record_id == keyboard_record_id_for_grabbed) || dragged_record_for_grabbed.get().as_deref() == Some(record_id_for_grabbed.as_str()) { "true" } else { "false" }
                                                attr:data-dragging=move || if dragged_record_for_attr.get().as_deref() == Some(record_id_for_drag_attr.as_str()) { "true" } else { "false" }
                                                on:focus=move |_| focused_board_card_for_card.set(Some(focus_index))
                                                on:dragstart=move |event: DragEvent| {
                                                    if !can_move_records {
                                                        event.prevent_default();
                                                        return;
                                                    }
                                                    dragged_record_for_start.set(Some(record_id.clone()));
                                                    if let Some(transfer) = event.data_transfer() {
                                                        let _ = transfer.set_data("text/plain", &record_id);
                                                    }
                                                }
                                                on:dragend=move |_| {
                                                    dragged_record_for_end.set(None);
                                                }
                                                on:keydown=move |event: KeyboardEvent| {
                                                    let active = keyboard_move_for_card.get_untracked();
                                                    if active.as_ref().is_some_and(|active| active.record_id != keyboard_record_id_for_keydown) {
                                                        return;
                                                    }
                                                    match (active, event.key().as_str()) {
                                                        (None, " ") if can_move_records => {
                                                            event.prevent_default();
                                                            keyboard_move_for_card.set(Some(KeyboardCardMove {
                                                                record_id: keyboard_record_id.clone(),
                                                                target_value: record_group_value.clone(),
                                                            }));
                                                            keyboard_status_for_card.set(format!(
                                                                "Picked up {keyboard_title}. Use the left or right arrow key to choose a column. Press Space or Enter to move, or Escape to cancel."
                                                            ));
                                                        }
                                                        (Some(active), "ArrowLeft" | "ArrowRight") => {
                                                            event.prevent_default();
                                                            let direction = if event.key() == "ArrowLeft" { -1 } else { 1 };
                                                            if let Some(target_value) = next_keyboard_group_value(
                                                                &columns_for_keyboard,
                                                                &active.target_value,
                                                                direction,
                                                            ) {
                                                                let target_title = keyboard_group_title(
                                                                    &columns_for_keyboard,
                                                                    &target_value,
                                                                );
                                                                keyboard_move_for_card.set(Some(KeyboardCardMove {
                                                                    record_id: active.record_id,
                                                                    target_value,
                                                                }));
                                                                keyboard_status_for_card.set(format!(
                                                                    "{keyboard_title} will move to {target_title}. Press Space or Enter to move, or Escape to cancel."
                                                                ));
                                                            }
                                                        }
                                                        (Some(active), " " | "Enter") => {
                                                            event.prevent_default();
                                                            keyboard_move_for_card.set(None);
                                                            let target_title = keyboard_group_title(
                                                                &columns_for_keyboard,
                                                                &active.target_value,
                                                            );
                                                            move_record_for_card.run((
                                                                active.record_id,
                                                                active.target_value,
                                                                Some((keyboard_title.clone(), target_title)),
                                                            ));
                                                        }
                                                        (Some(_), "Escape") => {
                                                            event.prevent_default();
                                                            keyboard_move_for_card.set(None);
                                                            keyboard_status_for_card.set(
                                                                keyboard_move_cancel_announcement(
                                                                    &keyboard_title,
                                                                ),
                                                            );
                                                        }
                                                        _ => {}
                                                    }
                                                }
                                            >
                                                <div class="record-kanban-card-header">{header}</div>
                                                <div class="record-kanban-card-body">
                                                    <For each=move || rows.clone() key=|(name, _, _)| name.clone() let((name, field_label, value))>
                                                        {
                                                            let is_empty = value.is_empty();
                                                            let class = if is_empty { "record-kanban-card-field record-kanban-card-field-empty" } else { "record-kanban-card-field" };
                                                            let text = if is_empty { field_label } else { value };
                                                            view! { <span class=class data-field=name>{text}</span> }
                                                        }
                                                    </For>
                                                </div>
                                            </A>
                                        }
                                    }
                                </For>
                                <Show when=move || show_load_more>
                                    {
                                        let click_group_value = more_group_value.clone();
                                        if more_loading {
                                            let skeleton_rows = skeleton_row_count;
                                            view! {
                                                <div class="record-kanban-skeletons">
                                                    {(0..BOARD_SKELETON_CARD_COUNT)
                                                        .map(|index| view! {
                                                            <div class="record-kanban-skeleton-card" attr:data-skeleton-index=index>
                                                                <div class="record-kanban-skeleton-header">
                                                                    <span class="record-kanban-skeleton-title"></span>
                                                                </div>
                                                                <div class="record-kanban-skeleton-body">
                                                                    {(0..skeleton_rows)
                                                                        .map(|_| view! {
                                                                            <div class="record-kanban-skeleton-row">
                                                                                <span class="record-kanban-skeleton-icon"></span>
                                                                                <span class="record-kanban-skeleton-text"></span>
                                                                            </div>
                                                                        })
                                                                        .collect::<Vec<_>>()}
                                                                </div>
                                                            </div>
                                                        })
                                                        .collect::<Vec<_>>()}
                                                </div>
                                            }
                                            .into_any()
                                        } else {
                                            view! {
                                                <button class="t-button record-kanban-load-more" data-variant="ghost" data-color="neutral" data-size="sm"
                                                    on:click=move |_| load_more_for_column.run(click_group_value.clone())>
                                                    "Load more"
                                                </button>
                                            }
                                            .into_any()
                                        }
                                    }
                                </Show>
                            </div>
                        </section>
                    }
                }
            </For>
                </div>
            </div>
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
    fn keyboard_move_announcements_distinguish_success_failure_and_cancel() {
        assert_eq!(
            keyboard_move_success_announcement("Ada", "Qualified"),
            "Moved Ada to Qualified."
        );
        assert_eq!(
            keyboard_move_failure_announcement("Ada", "Qualified", "permission denied"),
            "Could not move Ada to Qualified. permission denied"
        );
        assert_eq!(
            keyboard_move_cancel_announcement("Ada"),
            "Cancelled moving Ada."
        );
    }

    #[test]
    fn keyboard_group_navigation_uses_visible_order_and_stops_at_edges() {
        let columns = vec![
            KanbanColumn {
                value: Some(String::from("A")),
                title: String::from("Alpha"),
                count: 1,
                records: Vec::new(),
            },
            KanbanColumn {
                value: None,
                title: String::from("No Value"),
                count: 0,
                records: Vec::new(),
            },
            KanbanColumn {
                value: Some(String::from("B")),
                title: String::from("Beta"),
                count: 2,
                records: Vec::new(),
            },
        ];

        assert_eq!(
            next_keyboard_group_value(&columns, &Some(String::from("A")), 1),
            Some(None)
        );
        assert_eq!(
            next_keyboard_group_value(&columns, &None, -1),
            Some(Some(String::from("A")))
        );
        assert_eq!(
            next_keyboard_group_value(&columns, &Some(String::from("B")), 1),
            None
        );
    }

    fn board_columns(groups: &[(&str, &[&str])]) -> Vec<KanbanColumn> {
        groups
            .iter()
            .map(|(value, ids)| KanbanColumn {
                value: (!value.is_empty()).then(|| value.to_string()),
                title: value.to_string(),
                count: ids.len(),
                records: ids
                    .iter()
                    .map(|id| serde_json::json!({ "id": id }))
                    .collect(),
            })
            .collect()
    }

    fn card(column: usize, row: usize) -> BoardCardIndex {
        BoardCardIndex { column, row }
    }

    #[test]
    fn board_card_ids_flatten_columns_before_rows() {
        let columns = board_columns(&[("A", &["a1", "a2"]), ("", &[]), ("B", &["b1"])]);
        assert_eq!(
            board_displayed_record_ids(&columns),
            vec![String::from("a1"), String::from("a2"), String::from("b1")]
        );
    }

    #[test]
    fn board_vertical_navigation_clamps_inside_the_column() {
        let columns = board_columns(&[("A", &["a1", "a2", "a3"]), ("B", &["b1"])]);

        assert_eq!(
            move_board_card_focus(&columns, None, BoardNavigation::Down),
            Some(card(0, 0))
        );
        assert_eq!(
            move_board_card_focus(&columns, Some(card(0, 0)), BoardNavigation::Down),
            Some(card(0, 1))
        );
        assert_eq!(
            move_board_card_focus(&columns, Some(card(0, 2)), BoardNavigation::Down),
            Some(card(0, 2)),
            "the row focus clamps at the last card, it does not wrap"
        );
        assert_eq!(
            move_board_card_focus(&columns, Some(card(0, 0)), BoardNavigation::Up),
            Some(card(0, 0)),
            "the row focus clamps at the first card"
        );
        assert_eq!(
            move_board_card_focus(&columns, Some(card(1, 5)), BoardNavigation::Up),
            Some(card(1, 0))
        );
    }

    #[test]
    fn board_horizontal_navigation_skips_empty_columns() {
        let columns = board_columns(&[("A", &["a1"]), ("B", &[]), ("C", &["c1", "c2"])]);

        assert_eq!(
            move_board_card_focus(&columns, Some(card(0, 0)), BoardNavigation::Right),
            Some(card(2, 0)),
            "empty middle columns are skipped"
        );
        assert_eq!(
            move_board_card_focus(&columns, Some(card(2, 1)), BoardNavigation::Left),
            Some(card(0, 0)),
            "the row index clamps to the shorter target column"
        );
        assert_eq!(
            move_board_card_focus(&columns, Some(card(0, 0)), BoardNavigation::Left),
            Some(card(0, 0)),
            "the column focus clamps at the first column"
        );
        assert_eq!(
            move_board_card_focus(&columns, Some(card(2, 0)), BoardNavigation::Right),
            Some(card(2, 0)),
            "the column focus clamps at the last column"
        );
    }

    #[test]
    fn board_navigation_falls_back_to_the_first_column_when_only_edges_are_empty() {
        let columns = board_columns(&[("A", &["a1"]), ("B", &[])]);

        assert_eq!(
            move_board_card_focus(&columns, Some(card(0, 0)), BoardNavigation::Right),
            Some(card(0, 0)),
            "an empty target column walks out of range and refocuses the first record"
        );
        assert_eq!(
            move_board_card_focus(&columns, None, BoardNavigation::Left),
            Some(card(0, 0)),
            "with no focused card the first available record receives focus"
        );
        assert_eq!(
            move_board_card_focus(&board_columns(&[("A", &[])]), None, BoardNavigation::Down),
            None,
            "an empty board has no card to focus"
        );
        assert_eq!(
            move_board_card_focus(&[], Some(card(3, 0)), BoardNavigation::Up),
            None
        );
    }

    #[test]
    fn board_x_selects_and_anchors_the_card_record() {
        let displayed = board_displayed_record_ids(&board_columns(&[("A", &["a1", "a2", "a3"])]));
        let mut selection = BoardSelection::default();

        toggle_board_record_selection(&mut selection, &displayed, "a1", false);
        assert_eq!(selection.selected, vec![String::from("a1")]);
        assert_eq!(
            selection.range,
            Some(BoardSelectionRange {
                anchor: String::from("a1"),
                head: String::from("a1"),
                added: Vec::new(),
            })
        );

        toggle_board_record_selection(&mut selection, &displayed, "a1", false);
        assert!(selection.selected.is_empty());
        assert_eq!(selection.range, None);
    }

    #[test]
    fn board_shift_x_extends_from_the_anchor_across_columns() {
        let columns = board_columns(&[("A", &["a1", "a2"]), ("B", &["b1"])]);
        let displayed = board_displayed_record_ids(&columns);
        let mut selection = BoardSelection::default();

        toggle_board_record_selection(&mut selection, &displayed, "a1", false);
        toggle_board_record_selection(&mut selection, &displayed, "b1", true);
        assert_eq!(
            selection.selected,
            vec![String::from("a1"), String::from("a2"), String::from("b1")],
            "the range spans the flattened column order"
        );
        assert_eq!(
            selection.range,
            Some(BoardSelectionRange {
                anchor: String::from("a1"),
                head: String::from("b1"),
                added: vec![String::from("a2"), String::from("b1")],
            }),
            "the anchor survives and the range tracks the head"
        );
    }

    #[test]
    fn board_shift_x_retracts_and_deselects_ids_outside_the_new_range() {
        let displayed =
            board_displayed_record_ids(&board_columns(&[("A", &["a1", "a2", "a3", "a4"])]));
        let mut selection = BoardSelection::default();

        toggle_board_record_selection(&mut selection, &displayed, "a1", false);
        toggle_board_record_selection(&mut selection, &displayed, "a4", true);
        assert_eq!(selection.selected.len(), 4);

        toggle_board_record_selection(&mut selection, &displayed, "a2", true);
        assert_eq!(
            selection.selected,
            vec![String::from("a1"), String::from("a2")],
            "ids the range had added outside the new span are deselected"
        );
        assert_eq!(
            selection.range,
            Some(BoardSelectionRange {
                anchor: String::from("a1"),
                head: String::from("a2"),
                added: vec![String::from("a2")],
            })
        );
    }

    #[test]
    fn board_shift_x_without_a_visible_anchor_falls_back_to_a_single_toggle() {
        let displayed = board_displayed_record_ids(&board_columns(&[("A", &["a1", "a2"])]));
        let mut selection = BoardSelection::default();

        toggle_board_record_selection(&mut selection, &displayed, "a2", true);
        assert_eq!(selection.selected, vec![String::from("a2")]);

        selection.selected.push(String::from("gone"));
        selection.range = Some(BoardSelectionRange {
            anchor: String::from("gone"),
            head: String::from("gone"),
            added: Vec::new(),
        });
        toggle_board_record_selection(&mut selection, &displayed, "a1", true);
        assert!(
            selection.contains("a1"),
            "the target is selected by the toggle"
        );
        assert!(
            selection.contains("a2"),
            "a plain toggle never rewrites the other selections"
        );
        assert_eq!(
            selection.range.map(|range| range.anchor),
            Some(String::from("a1"))
        );
    }

    #[test]
    fn board_select_all_toggles_between_every_record_and_none() {
        let displayed =
            board_displayed_record_ids(&board_columns(&[("A", &["a1", "a2"]), ("B", &["b1"])]));
        let mut selection = BoardSelection::default();

        select_all_board_records(&mut selection, &displayed);
        assert_eq!(selection.selected, displayed);
        assert_eq!(selection.range, None);

        select_all_board_records(&mut selection, &displayed);
        assert!(selection.selected.is_empty());

        toggle_board_record_selection(&mut selection, &displayed, "a1", false);
        select_all_board_records(&mut selection, &displayed);
        assert_eq!(selection.selected.len(), 3);
        assert_eq!(selection.range, None);

        let mut empty = BoardSelection::default();
        select_all_board_records(&mut empty, &[]);
        assert!(empty.selected.is_empty());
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

    fn relation_group_object() -> ObjectMetadata {
        serde_json::from_value(serde_json::json!({
            "id": "person-object",
            "nameSingular": "person",
            "namePlural": "people",
            "labelSingular": "Person",
            "labelPlural": "People",
            "isUIEditable": true,
            "fieldsList": [
                {"id": "person-name", "name": "name", "label": "Name", "type": "TEXT", "isActive": true, "isUIEditable": true},
                {
                    "id": "company-field",
                    "name": "company",
                    "label": "Company",
                    "type": "RELATION",
                    "isActive": true,
                    "isUIEditable": true,
                    "relation": {
                        "type": "MANY_TO_ONE",
                        "targetObjectMetadata": {
                            "id": "company-object",
                            "nameSingular": "company",
                            "namePlural": "companies",
                            "labelSingular": "Company",
                            "labelPlural": "Companies",
                            "labelIdentifierFieldMetadataId": "company-name",
                            "fieldsList": [
                                {"id": "company-name", "name": "name", "label": "Name", "type": "TEXT", "isActive": true}
                            ]
                        }
                    }
                }
            ]
        }))
        .expect("relation-group object metadata")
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
        let columns = kanban_columns(&records, &field, &metadata, None, &counts, &HashMap::new());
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
    fn board_group_tag_maps_option_colors_to_tag_tokens() {
        let transparent = String::from(
            "--kb-chip-bg: transparent; --kb-chip-text: var(--t-font-color-secondary)",
        );
        let colored = String::from(
            "--kb-chip-bg: var(--t-tag-background-orange); --kb-chip-text: var(--t-tag-text-orange)",
        );
        let mut field = FieldMetadata {
            field_type: String::from("SELECT"),
            options: Some(serde_json::json!([
                {"value": "QUALIFIED", "label": "Qualified", "color": "orange"},
                {"value": "NEW", "label": "New"},
                {"value": "RISKY", "label": "Risky", "color": "var(--t-color-red)"}
            ])),
            ..Default::default()
        };

        assert_eq!(board_group_tag(&field, Some("QUALIFIED")), (colored, false));
        assert_eq!(
            board_group_tag(&field, Some("NEW")),
            (transparent.clone(), false)
        );
        assert_eq!(board_group_tag(&field, None), (transparent.clone(), true));
        assert_eq!(
            board_group_tag(&field, Some("RISKY")),
            (transparent.clone(), false)
        );

        field.field_type = String::from("MANY_TO_ONE");
        assert_eq!(
            board_group_tag(&field, Some("company-id")),
            (transparent.clone(), false)
        );
        assert_eq!(board_group_tag(&field, Some("")), (transparent, true));
    }

    #[test]
    fn empty_kanban_board_keeps_empty_columns_visible_by_default() {
        let object = custom_object();
        let metadata = RecordViewMetadata::default();
        let field = kanban_group_field(&object, &metadata, None);

        let columns = kanban_columns(&[], &field, &metadata, None, &[], &HashMap::new());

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

        let columns = kanban_columns(&[], &field, &metadata, Some("kanban"), &[], &HashMap::new());

        assert!(columns.is_empty());
    }

    #[test]
    fn a_named_view_with_no_stored_groups_does_not_fall_back_to_field_options() {
        let object = custom_object();
        let metadata = RecordViewMetadata {
            views: vec![front_core::metadata_store::MinimalView {
                id: "empty-groups".to_string(),
                object_metadata_id: object.id.clone(),
                main_group_by_field_metadata_id: Some("stage-id".to_string()),
                view_type: "KANBAN".to_string(),
                ..Default::default()
            }],
            ..Default::default()
        };
        let field = kanban_group_field(&object, &metadata, Some("empty-groups"));

        assert!(kanban_group_values(&field, &metadata, Some("empty-groups")).is_empty());
        assert!(kanban_columns(
            &[],
            &field,
            &metadata,
            Some("empty-groups"),
            &[],
            &HashMap::new(),
        )
        .is_empty());
    }

    #[test]
    fn configured_group_order_visibility_and_hidden_no_value_are_preserved() {
        let object = custom_object();
        let metadata = RecordViewMetadata {
            views: vec![front_core::metadata_store::MinimalView {
                id: "kanban".to_string(),
                object_metadata_id: object.id.clone(),
                main_group_by_field_metadata_id: Some("stage-id".to_string()),
                view_type: "KANBAN".to_string(),
                ..Default::default()
            }],
            view_groups: vec![
                front_core::metadata_store::RecordViewGroup {
                    id: "hidden-no-value".to_string(),
                    view_id: "kanban".to_string(),
                    field_value: String::new(),
                    position: 0.0,
                    is_visible: false,
                },
                front_core::metadata_store::RecordViewGroup {
                    id: "new".to_string(),
                    view_id: "kanban".to_string(),
                    field_value: "NEW".to_string(),
                    position: 2.0,
                    is_visible: true,
                },
                front_core::metadata_store::RecordViewGroup {
                    id: "qualified".to_string(),
                    view_id: "kanban".to_string(),
                    field_value: "QUALIFIED".to_string(),
                    position: 1.0,
                    is_visible: true,
                },
            ],
            ..Default::default()
        };
        let field = kanban_group_field(&object, &metadata, Some("kanban"));
        let records = vec![serde_json::json!({ "id": "1", "stage": null })];
        let counts = vec![
            (Some("NEW".to_string()), 0),
            (Some("QUALIFIED".to_string()), 0),
            (None, 1),
        ];

        let columns = kanban_columns(
            &records,
            &field,
            &metadata,
            Some("kanban"),
            &counts,
            &HashMap::new(),
        );

        assert_eq!(
            columns
                .iter()
                .map(|column| column.value.clone())
                .collect::<Vec<_>>(),
            vec![Some("QUALIFIED".to_string()), Some("NEW".to_string())]
        );
        assert_eq!(columns[0].title, "Qualified");
        assert!(columns.iter().all(|column| column.value.is_some()));
    }

    #[test]
    fn all_hidden_groups_do_not_reappear_for_null_records() {
        let object = custom_object();
        let metadata = RecordViewMetadata {
            views: vec![front_core::metadata_store::MinimalView {
                id: "kanban".to_string(),
                object_metadata_id: object.id.clone(),
                main_group_by_field_metadata_id: Some("stage-id".to_string()),
                view_type: "KANBAN".to_string(),
                ..Default::default()
            }],
            view_groups: vec![
                front_core::metadata_store::RecordViewGroup {
                    id: "hidden-qualified".to_string(),
                    view_id: "kanban".to_string(),
                    field_value: "QUALIFIED".to_string(),
                    position: 0.0,
                    is_visible: false,
                },
                front_core::metadata_store::RecordViewGroup {
                    id: "hidden-no-value".to_string(),
                    view_id: "kanban".to_string(),
                    field_value: String::new(),
                    position: 1.0,
                    is_visible: false,
                },
            ],
            ..Default::default()
        };
        let field = kanban_group_field(&object, &metadata, Some("kanban"));
        let records = vec![serde_json::json!({ "id": "null-stage", "stage": null })];

        assert!(kanban_columns(
            &records,
            &field,
            &metadata,
            Some("kanban"),
            &[(None, 1)],
            &HashMap::new(),
        )
        .is_empty());
    }

    #[test]
    fn relation_grouped_kanban_renders_counts_and_updates_the_relation_id() {
        let object = relation_group_object();
        let metadata = RecordViewMetadata {
            views: vec![front_core::metadata_store::MinimalView {
                id: "company-board".to_string(),
                object_metadata_id: object.id.clone(),
                main_group_by_field_metadata_id: Some("company-field".to_string()),
                view_type: "KANBAN".to_string(),
                ..Default::default()
            }],
            view_groups: vec![
                front_core::metadata_store::RecordViewGroup {
                    id: "company-b".to_string(),
                    view_id: "company-board".to_string(),
                    field_value: "company-b".to_string(),
                    position: 0.0,
                    is_visible: true,
                },
                front_core::metadata_store::RecordViewGroup {
                    id: "company-a".to_string(),
                    view_id: "company-board".to_string(),
                    field_value: "company-a".to_string(),
                    position: 1.0,
                    is_visible: true,
                },
                front_core::metadata_store::RecordViewGroup {
                    id: "company-none".to_string(),
                    view_id: "company-board".to_string(),
                    field_value: String::new(),
                    position: 2.0,
                    is_visible: true,
                },
            ],
            ..Default::default()
        };
        let field = kanban_group_field(&object, &metadata, Some("company-board"));
        let records = vec![
            serde_json::json!({"id": "person-a", "company": {"id": "company-a", "name": "Acme"}}),
            serde_json::json!({"id": "person-b", "company": {"id": "company-a", "name": "Acme"}}),
            serde_json::json!({"id": "person-none", "company": null}),
        ];
        let counts = vec![
            (Some("company-b".to_string()), 0),
            (Some("company-a".to_string()), 2),
            (None, 1),
        ];

        let columns = kanban_columns(
            &records,
            &field,
            &metadata,
            Some("company-board"),
            &counts,
            &HashMap::from([(String::from("company-b"), String::from("Globex"))]),
        );

        assert_eq!(field.field_type, "RELATION");
        assert_eq!(columns.len(), 3);
        assert_eq!(columns[0].value.as_deref(), Some("company-b"));
        assert_eq!(columns[0].title, "Globex");
        assert_eq!(columns[1].title, "Acme");
        assert_eq!(columns[1].count, 2);
        assert_eq!(columns[1].records.len(), 2);
        assert_eq!(columns[2].title, "No Value");
        assert_eq!(
            kanban_drop_update(&field, Some("company-b".to_string())),
            serde_json::json!({ "companyId": "company-b" })
        );
    }

    #[test]
    fn relation_group_values_preserve_view_group_order_and_visibility_for_counts() {
        let object = relation_group_object();
        let metadata = RecordViewMetadata {
            views: vec![front_core::metadata_store::MinimalView {
                id: "company-board".to_string(),
                object_metadata_id: object.id.clone(),
                main_group_by_field_metadata_id: Some("company-field".to_string()),
                view_type: "KANBAN".to_string(),
                ..Default::default()
            }],
            view_groups: vec![
                front_core::metadata_store::RecordViewGroup {
                    id: "hidden".to_string(),
                    view_id: "company-board".to_string(),
                    field_value: "company-hidden".to_string(),
                    position: 0.0,
                    is_visible: false,
                },
                front_core::metadata_store::RecordViewGroup {
                    id: "visible".to_string(),
                    view_id: "company-board".to_string(),
                    field_value: "company-visible".to_string(),
                    position: 1.0,
                    is_visible: true,
                },
            ],
            ..Default::default()
        };
        let field = kanban_group_field(&object, &metadata, Some("company-board"));

        assert_eq!(
            kanban_group_values(&field, &metadata, Some("company-board")),
            vec![Some("company-visible".to_string())]
        );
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

        let mixed_row_permissions = permissions(
            false,
            serde_json::json!([
                { "canUpdateRecords": false, "uneditableFields": [] },
                { "canUpdateRecords": true, "uneditableFields": ["stage-id"] },
            ]),
            serde_json::json!([]),
        );
        assert!(!kanban_records_are_movable(
            &object,
            &field,
            Some(&mixed_row_permissions)
        ));

        let mixed_row_update = permissions(
            false,
            serde_json::json!([
                { "canUpdateRecords": false, "uneditableFields": [] },
                { "canUpdateRecords": true, "uneditableFields": [] },
            ]),
            serde_json::json!([]),
        );
        assert!(kanban_records_are_movable(
            &object,
            &field,
            Some(&mixed_row_update)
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

    fn rendered_board(hide_empty_groups: bool) -> String {
        let mut object = custom_object();
        object.is_ui_editable = true;
        let metadata = RecordViewMetadata {
            views: vec![front_core::metadata_store::MinimalView {
                id: "kanban".to_string(),
                object_metadata_id: object.id.clone(),
                main_group_by_field_metadata_id: Some("stage-id".to_string()),
                should_hide_empty_groups: hide_empty_groups,
                view_type: "KANBAN".to_string(),
                ..Default::default()
            }],
            view_groups: vec![
                RecordViewGroup {
                    id: "qualified".to_string(),
                    view_id: "kanban".to_string(),
                    field_value: "QUALIFIED".to_string(),
                    position: 0.0,
                    is_visible: true,
                },
                RecordViewGroup {
                    id: "new".to_string(),
                    view_id: "kanban".to_string(),
                    field_value: "NEW".to_string(),
                    position: 1.0,
                    is_visible: true,
                },
            ],
            ..Default::default()
        };
        let records: Vec<Value> = Vec::new();
        let group_pages: Vec<KanbanGroupPage> = Vec::new();
        let group_counts: Vec<(Option<String>, usize)> = Vec::new();
        let user = json!({
            "currentUserWorkspace": {
                "objectRecordsPermissions": [{
                    "objectMetadataId": object.id.clone(),
                    "canUpdateAllRecords": true,
                    "uneditableFields": [],
                    "rowLevelRecordsPermissions": [],
                }]
            }
        });
        Owner::default().with(move || {
            provide_context(AuthState {
                token: RwSignal::new(Some(String::from("token"))),
                workspace_id: RwSignal::new(Some(String::from("workspace"))),
                user: RwSignal::new(Some(user)),
            });
            view! {
                <RecordKanbanView
                    records=records
                    object=object
                    view_metadata=metadata
                    view_id=Some(String::from("kanban"))
                    group_counts=group_counts
                    group_pages=group_pages
                    loading_group=None
                    on_load_more=Callback::new(|_: Option<String>| {})
                    relation_group_labels=HashMap::new()
                    on_drop_success=Callback::new(|_: ()| {})
                    token=Some(String::from("token"))
                />
            }
            .into_view()
            .to_html()
        })
    }

    #[test]
    fn the_rendered_board_exposes_the_region_headers_and_live_status() {
        let html = rendered_board(false);

        assert!(html.contains("role=\"region\""), "{html}");
        assert!(html.contains("aria-label=\"Kanban board\""), "{html}");
        assert!(html.contains("record-kanban-column"), "{html}");
        assert!(
            html.contains("class=\"record-kanban-count\""),
            "each column shows its count: {html}"
        );
        assert!(
            html.contains("class=\"record-kanban-sr-only\"")
                && html.contains("role=\"status\"")
                && html.contains("aria-live=\"polite\""),
            "the announcement region must exist before the first move: {html}"
        );
        let qualified = html.find("Qualified").expect("qualified header");
        let new = html.find("New").expect("new header");
        assert!(qualified < new, "columns follow stored position: {html}");
    }

    #[test]
    fn the_lane_titles_live_in_one_row_above_the_columns() {
        let html = rendered_board(false);

        assert_eq!(
            html.matches("record-kanban-header-row").count(),
            1,
            "one sticky header row: {html}"
        );
        assert!(
            !html.contains("<header class=\"record-kanban-header\">"),
            "the header moved out of each column: {html}"
        );
        let header_row = html
            .find("record-kanban-header-row")
            .expect("header row rendered");
        let columns = html
            .find("record-kanban-body")
            .expect("columns wrapper rendered");
        assert!(
            header_row < columns,
            "the header row sits above the columns: {html}"
        );
    }

    #[test]
    fn the_rendered_board_drops_empty_columns_when_the_view_hides_them() {
        let html = rendered_board(true);

        assert!(
            !html.contains("record-kanban-column"),
            "empty columns must not render: {html}"
        );
        assert!(html.contains("aria-label=\"Kanban board\""), "{html}");
    }

    #[test]
    fn a_column_offers_load_more_only_while_its_page_has_a_cursor() {
        let qualified = Some("QUALIFIED".to_string());
        let pages = vec![KanbanGroupPage {
            value: qualified.clone(),
            records: Vec::new(),
            cursor: Some("next-cursor".to_string()),
        }];

        assert!(column_offers_load_more(
            &qualified,
            crate::records::KANBAN_RECORDS_PER_GROUP,
            &pages
        ));
        assert!(
            !column_offers_load_more(
                &qualified,
                crate::records::KANBAN_RECORDS_PER_GROUP - 1,
                &pages
            ),
            "a partial column page must not offer more"
        );
        assert!(
            !column_offers_load_more(&Some("NEW".to_string()), 20, &pages),
            "only the fetched column may offer more"
        );
        assert!(
            !column_offers_load_more(
                &qualified,
                20,
                &[KanbanGroupPage {
                    value: qualified.clone(),
                    records: Vec::new(),
                    cursor: None,
                }]
            ),
            "an exhausted column must not offer more"
        );
    }
}
