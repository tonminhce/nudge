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
use front_core::record_fields::fields_for_view;
use front_core::record_fields::index_fields;
use front_core::record_fields::is_field_supported;
use front_core::record_fields::record_cell_content;
use front_core::record_fields::searchable_fields;
use front_core::record_fields::shows_record_table_footer;
use front_core::record_fields::table_fields;
use front_core::record_fields::view_picker_count_label;
use front_core::record_fields::CellAvatarShape;
use front_core::record_fields::CellContent;
use front_core::record_fields::CellRating;
use front_core::record_fields::DEFAULT_RECORD_COLUMN_WIDTH;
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
use front_ui::components::overlay_support::has_open_overlay;
use front_ui::components::Avatar;
use front_ui::components::AvatarShape;
use front_ui::components::AvatarSize;
use front_ui::components::Chip;
use front_ui::components::ChipSize;
use front_ui::components::ChipVariant;
use front_ui::components::Menu;
use front_ui::components::MenuItemDef;
use front_ui::components::MenuPlacement;
use front_ui::components::Modal;
use front_ui::components::Popover;
use front_ui::components::Separator;
use front_ui::components::SeparatorOrientation;
use front_ui::components::Tooltip;
use front_ui::components::TooltipSide;
use front_ui::components::{PopoverKind, PopoverPlacement};
use front_ui::icons::color::object_icon_color;
use front_ui::icons::color::GRAY8;
use front_ui::icons::icon_def;
use front_ui::icons::object_icon;
use front_ui::icons::render_icon;
use front_ui::icons::IconBuildingSkyscraper;
use front_ui::icons::IconChevronDown;
use front_ui::icons::IconDotsVertical;
use front_ui::icons::IconPlus;
use front_ui::icons::IconSearch;
use front_ui::icons::IconSettings;
use front_ui::icons::IconStroke;
use front_ui::icons::IconTwentyStarFilled;
use front_ui::icons::IconUsers;
use front_ui::icons::IconX;
use futures_util::try_join;
use leptos::prelude::*;
use leptos_router::hooks::use_navigate;
use leptos_router::hooks::use_params_map;
use leptos_router::hooks::use_query_map;
use serde_json::Map;
use serde_json::Value;
use wasm_bindgen::closure::Closure;
use wasm_bindgen::JsCast;
use wasm_bindgen::JsValue;

use crate::app::read_storage;
use crate::app::remove_storage;
#[cfg(target_arch = "wasm32")]
use crate::app::server_url;
use crate::app::write_storage;
use crate::app::AuthState;
use crate::app::WorkspaceAccess;
use crate::command_menu::is_editable_event_target;
#[cfg(target_arch = "wasm32")]
use crate::file_field::abort_all_uploads;
#[cfg(target_arch = "wasm32")]
use crate::file_field::abort_uploads_missing_from_draft;
use crate::file_field::TrackedUpload;
use crate::head::PageTitle;
use crate::hotkeys::focus_row_at;
use crate::hotkeys::HotkeySpec;
use crate::hotkeys::Modifiers;
use crate::record_aggregates::record_table_aggregates;
use crate::record_aggregates::AggregateFooterState;
use crate::record_empty_state::is_soft_delete_rule;
use crate::record_empty_state::resolve_grid_empty_state;
use crate::record_empty_state::rules_have_soft_delete_filter;
use crate::record_empty_state::view_has_soft_delete_filter;
use crate::record_empty_state::GridEmptyState;
use crate::record_empty_state::GridEmptyStateActions;
use crate::record_empty_state::GridEmptyStateInput;
use crate::record_empty_state::GridEmptyStateView;
use crate::record_field_editor::RecordFieldEditor;
use crate::record_filters::build_record_filter;
use crate::record_filters::combine_filters;
use crate::record_filters::FilterOperator;
use crate::record_filters::FilterRule;
use crate::record_merge::merge_gate_message;
use crate::record_merge::next_merge_refresh_revision;
use crate::record_merge::object_allows_merge;
use crate::record_merge::object_for_route;
use crate::record_merge::refresh_selection_permissions;
use crate::record_merge::selection_allows_merge;
use crate::record_merge::selection_merge_gate;
use crate::record_merge::MergeGate;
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
use crate::records::column_drag_destination;
use crate::records::create_record;
use crate::records::create_view_from_current;
use crate::records::dragged_view_field_position;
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
use crate::records::set_view_field_position;
use crate::records::set_view_field_visibility;
use crate::records::set_view_filters;
use crate::records::set_view_sort;
use crate::records::update_record;
use crate::records::view_field_id_for;
use crate::records::view_field_positions;
use crate::records::view_filter_payloads;
use crate::records::KanbanGroupPage;
use crate::records::KanbanGroupQuery;
use crate::records::RecordMetadata;
use crate::records::RecordPageArgs;
use crate::records::RecordScanCancellation;
use crate::records::ViewFieldPosition;
use crate::records::WorkspaceMetadata;
use crate::view_query::view_filter;
use crate::view_query::view_order_by;

struct LoadedRecordPage {
    records: Vec<Value>,
    cursor: Option<String>,
    total_count: i64,
    group_pages: Vec<KanbanGroupPage>,
}

pub const ROW_HEIGHT: usize = 33;
/// The reference's Add New band is one pixel shorter than a data row and flows inside the body.
pub const ADD_NEW_ROW_HEIGHT: usize = 32;
pub const RECORD_TABLE_SKELETON_ROW_COUNT: usize = 20;
pub const CREATE_RECORD_MENU_VALUE: &str = "__create_record__";
pub const CREATE_ANOTHER_MENU_VALUE: &str = "__create_another__";
pub const EDIT_FORM_MENU_VALUE: &str = "__edit_form__";
pub const ROW_SLOT_COUNT: usize = 240;
pub const OVERSCAN_ROWS: usize = 160;

pub const CREATED_AT_FIELD_NAME: &str = "createdAt";

// The reference's record-index hook registers Enter and the space bar to open the focused row and
// keeps `Shift+Enter` for row navigation, so the activation chord must not claim the shifted key.
// Declared through the tier's chord parser because a raw `matches!(key, "Enter" | " ")` binds the
// key without registering it, which leaves the parity instrument reading the row as unbound.
fn row_activation_chord() -> HotkeySpec {
    HotkeySpec::parse("Enter, space")
}

fn row_keydown_activates(key: &str, mods: Modifiers, target_is_control: bool) -> bool {
    !target_is_control && row_activation_chord().matches(key, mods)
}

/// The chords this surface registers, declared once so the pins below and the live listeners
/// read the same text. The help trigger is the pair the reference's own shell chunk names
/// (`keys:["shift+?","meta+?"]`); the "up" leg is the reference's record-index triple
/// (`keys:[ArrowUp, "Shift+Enter", "k"]`).
#[cfg(any(target_arch = "wasm32", test))]
fn help_trigger_chord() -> HotkeySpec {
    HotkeySpec::parse("shift+?, meta+?")
}

fn grid_row_up_chord() -> HotkeySpec {
    HotkeySpec::parse("ArrowUp, k, shift+Enter")
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum RecordSort {
    NameAsc,
    NameDesc,
    Newest,
    Oldest,
}

impl RecordSort {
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

fn load_signature(
    plural: &str,
    search: &str,
    sort: Option<RecordSort>,
    rules: &[FilterRule],
) -> String {
    let rules = rules
        .iter()
        .map(|rule| format!("{rule:?}"))
        .collect::<Vec<_>>()
        .join(";");
    format!("{plural}|{search}|{sort:?}|{rules}")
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
    columns: RwSignal<Vec<FieldMetadata>>,
    can_merge: Memo<bool>,
    selected_records: RwSignal<Vec<Value>>,
    label_field_id: RwSignal<Option<String>>,
    focused_row: RwSignal<Option<usize>>,
}

fn avatar_shape(shape: CellAvatarShape) -> AvatarShape {
    match shape {
        CellAvatarShape::Square => AvatarShape::Square,
        CellAvatarShape::RoundedSquare => AvatarShape::RoundedSquare,
        CellAvatarShape::Circle => AvatarShape::Circle,
    }
}

fn field_description_tooltip(label: String, description: String) -> AnyView {
    if description.is_empty() {
        return view! { <span class="record-header-label">{label}</span> }.into_any();
    }
    let tooltip_label = label.clone();
    let tooltip_trigger = label;
    let tooltip_description = description.clone();
    view! {
        <Tooltip
            trigger=view! { <span class="record-header-label">{tooltip_trigger}</span> }.into_any()
            content=tooltip_label.clone()
            title=tooltip_label
            description=tooltip_description.clone()
            side=TooltipSide::Top
        />
        <span hidden>{tooltip_description}</span>
    }
    .into_any()
}

const COLUMN_DRAG_ACTIVATION_DISTANCE: f64 = 8.0;
const COLUMN_DRAG_BODY_CLASS: &str = "record-column-dragging";
const ROW_DRAG_SEAM_GAP: f64 = 8.0;
const COLUMN_DRAG_DESCRIPTION: &str = "To pick up a draggable item, press the space bar. \
    While dragging, use the arrow keys to move the item in a given direction. \
    Press space again to drop the item in its new position, or press escape to cancel.";

#[derive(Clone, Copy, PartialEq)]
struct ColumnDrag {
    index: usize,
    seam: Option<usize>,
    destination: Option<usize>,
    target: Option<usize>,
    keyboard: bool,
    left: f64,
    top: f64,
    width: f64,
    height: f64,
    translate_x: f64,
}

#[derive(Clone, Copy, PartialEq)]
struct PendingColumnDrag {
    index: usize,
    pointer_x: f64,
    pointer_y: f64,
}

impl ColumnDrag {
    fn highlight_slot(&self) -> Option<usize> {
        let seam = self.seam?;
        if !self.keyboard {
            return Some(seam);
        }
        Some(keyboard_highlight(self.index, seam))
    }
}

fn keyboard_highlight(index: usize, seam: usize) -> usize {
    if seam == index - 1 {
        index
    } else {
        seam
    }
}

fn destination_for_slot(seam: usize, source_index: usize, sortable_count: usize) -> usize {
    column_drag_destination(seam, source_index).min(sortable_count.saturating_sub(1))
}

#[derive(Clone, Copy)]
struct ColumnDragState {
    head: NodeRef<leptos::html::Div>,
    columns: RwSignal<Vec<FieldMetadata>>,
    pending: RwSignal<Option<PendingColumnDrag>>,
    drag: RwSignal<Option<ColumnDrag>>,
    clone_slot: RwSignal<Option<(usize, FieldMetadata)>>,
    announcement: RwSignal<Option<String>>,
    suppress_click: RwSignal<bool>,
    on_commit: Callback<(usize, usize)>,
}

impl ColumnDragState {
    fn nodes(&self, selector: &str) -> Vec<web_sys::Element> {
        let Some(head) = self.head.get() else {
            return Vec::new();
        };
        let Ok(nodes) = head.query_selector_all(selector) else {
            return Vec::new();
        };
        (0..nodes.length())
            .filter_map(|index| nodes.item(index))
            .filter_map(|node| node.dyn_into::<web_sys::Element>().ok())
            .collect()
    }

    fn sortable_cells(&self) -> Vec<web_sys::Element> {
        self.nodes(":scope > .record-header-cell")
            .into_iter()
            .skip(1)
            .collect()
    }

    fn rect(node: &web_sys::Element) -> Option<(f64, f64, f64, f64)> {
        let rect = node.get_bounding_client_rect();
        Some((rect.left(), rect.top(), rect.width(), rect.height()))
    }

    fn cell_left(&self, slice_index: usize) -> Option<f64> {
        let cells = self.sortable_cells();
        if let Some(cell) = cells.get(slice_index).and_then(Self::rect) {
            return Some(cell.0);
        }
        let last = Self::rect(cells.last()?)?;
        Some(last.0 + last.2)
    }

    fn layout_seams(&self) {
        let cells = self.sortable_cells();
        let seams = self.nodes(".record-column-drop-slot");
        if cells.is_empty() || seams.len() != cells.len() + 1 {
            return;
        }
        let origin = self
            .nodes(".record-column-drop-layers")
            .first()
            .and_then(Self::rect)
            .map(|rect| rect.0)
            .unwrap_or_default();
        let trailing = self.cell_left(cells.len()).unwrap_or_default();
        for (index, seam) in seams.iter().enumerate() {
            let left = self.cell_left(index).unwrap_or(trailing);
            let Ok(seam) = seam.clone().dyn_into::<web_sys::HtmlElement>() else {
                continue;
            };
            let _ = seam
                .style()
                .set_property("left", &format!("{}px", (left - origin - 1.0).round()));
        }
    }

    fn drop_slot_at(&self, x: f64) -> Option<(usize, usize)> {
        let mut best: Option<(f64, usize, f64)> = None;
        for (index, cell) in self.sortable_cells().iter().enumerate() {
            let (left, _, width, _) = Self::rect(cell)?;
            let midpoint = left + width / 2.0;
            let distance = (midpoint - x).abs();
            if best
                .as_ref()
                .is_none_or(|(best_distance, _, _)| distance < *best_distance)
            {
                best = Some((distance, index, midpoint));
            }
        }
        let (_, index, midpoint) = best?;
        Some((if x < midpoint { index } else { index + 1 }, index))
    }

    fn field_id(&self, index: usize) -> String {
        self.columns
            .get_untracked()
            .get(index)
            .map(|field| field.id.clone())
            .unwrap_or_default()
    }

    fn slot_at(&self, x: f64, source_index: usize) -> Option<(usize, usize, usize)> {
        let sortable_count = self.sortable_cells().len();
        let (seam, closest) = self.drop_slot_at(x)?;
        Some((
            seam,
            destination_for_slot(seam, source_index - 1, sortable_count),
            closest + 1,
        ))
    }

    fn keyboard_target(seam: usize, sortable_count: usize) -> usize {
        (seam + 1).min(sortable_count)
    }

    fn announce(&self, text: String) {
        self.announcement.set(Some(text));
    }

    fn announce_pickup(&self, index: usize) {
        self.announce(format!(
            "Picked up draggable item {}.",
            self.field_id(index)
        ));
    }

    fn announce_moved(&self, index: usize, target: usize) {
        self.announce(format!(
            "Draggable item {} was moved over droppable target {}.",
            self.field_id(index),
            self.field_id(target)
        ));
    }

    fn announce_dropped(&self, index: usize, target: usize) {
        self.announce(format!(
            "Draggable item {} was dropped over droppable target {}.",
            self.field_id(index),
            self.field_id(target)
        ));
    }

    fn announce_cancelled(&self, index: usize) {
        self.announce(format!(
            "Dragging was cancelled. Draggable item {} was dropped.",
            self.field_id(index)
        ));
    }

    fn set_body_dragging(&self, active: bool) {
        let Some(body) = web_sys::window()
            .and_then(|window| window.document())
            .and_then(|document| document.body())
        else {
            return;
        };
        let classes = body.class_list();
        if active {
            let _ = classes.add_1(COLUMN_DRAG_BODY_CLASS);
        } else {
            let _ = classes.remove_1(COLUMN_DRAG_BODY_CLASS);
        }
    }

    fn reset(&self) {
        self.drag.set(None);
        self.pending.set(None);
        self.clone_slot.set(None);
        self.set_body_dragging(false);
    }

    fn begin_pointer(
        &self,
        index: usize,
        pointer_x: f64,
        pointer_y: f64,
        target: &web_sys::Element,
    ) {
        if index == 0 || self.drag.get_untracked().is_some() {
            return;
        }
        if target
            .closest(".record-header-cell")
            .ok()
            .flatten()
            .is_none()
        {
            return;
        }
        self.pending.set(Some(PendingColumnDrag {
            index,
            pointer_x,
            pointer_y,
        }));
    }

    fn cell_box(&self, slice_index: usize) -> Option<(f64, f64, f64, f64)> {
        let (left, top, width, height) = self
            .sortable_cells()
            .get(slice_index)
            .and_then(Self::rect)?;
        let head_height = self
            .head
            .get()
            .map(|head| head.get_bounding_client_rect().height())
            .unwrap_or(height);
        Some((left, top, width, head_height))
    }

    fn activate(&self, pending: PendingColumnDrag, pointer_x: f64) {
        let Some((left, top, width, height)) = self.cell_box(pending.index - 1) else {
            return;
        };
        let slot = self.slot_at(pointer_x, pending.index);
        let Some(field) = self.columns.get_untracked().get(pending.index).cloned() else {
            return;
        };
        self.clone_slot.set(Some((pending.index, field)));
        self.suppress_click.set(true);
        self.drag.set(Some(ColumnDrag {
            index: pending.index,
            seam: slot.map(|(seam, _, _)| seam),
            destination: slot.map(|(_, destination, _)| destination),
            target: slot.map(|(_, _, target)| target),
            keyboard: false,
            left,
            top,
            width,
            height,
            translate_x: pointer_x - pending.pointer_x,
        }));
        self.set_body_dragging(true);
        self.layout_seams();
        if let Some((_, _, target)) = slot {
            self.announce_moved(pending.index, target);
        }
    }

    fn move_pointer(&self, pointer_x: f64, pointer_y: f64) {
        if self
            .drag
            .get_untracked()
            .is_some_and(|state| state.keyboard)
        {
            return;
        }
        let Some(pending) = self.pending.get_untracked() else {
            return;
        };
        let Some(active) = self.drag.get_untracked() else {
            let delta_x = pointer_x - pending.pointer_x;
            let delta_y = pointer_y - pending.pointer_y;
            if delta_x.hypot(delta_y) < COLUMN_DRAG_ACTIVATION_DISTANCE {
                return;
            }
            self.activate(pending, pointer_x);
            return;
        };
        let slot = self.slot_at(pointer_x, active.index);
        self.drag.set(Some(ColumnDrag {
            seam: slot.map(|(seam, _, _)| seam).or(active.seam),
            destination: slot
                .map(|(_, destination, _)| destination)
                .or(active.destination),
            target: slot.map(|(_, _, target)| target).or(active.target),
            translate_x: pointer_x - pending.pointer_x,
            ..active
        }));
        if let Some((seam, _, target)) = slot {
            if active.seam != Some(seam) {
                self.announce_moved(active.index, target);
            }
        }
    }

    fn end_pointer(&self) {
        let Some(active) = self.drag.get_untracked() else {
            self.pending.set(None);
            return;
        };
        if active.keyboard {
            return;
        }
        match (active.seam, active.destination, active.target) {
            (Some(seam), Some(_), Some(target)) => {
                self.announce_dropped(active.index, target);
                self.on_commit.run((active.index, seam));
            }
            _ => self.announce_cancelled(active.index),
        }
        self.reset();
    }

    fn pick_up(&self, index: usize) {
        if index == 0 {
            return;
        }
        let seam_count = self.sortable_cells().len();
        let Some((left, top, width, height)) = self.cell_box(index - 1) else {
            return;
        };
        self.pending.set(Some(PendingColumnDrag {
            index,
            pointer_x: left,
            pointer_y: top,
        }));
        let Some(field) = self.columns.get_untracked().get(index).cloned() else {
            return;
        };
        self.clone_slot.set(Some((index, field)));
        self.drag.set(Some(ColumnDrag {
            index,
            seam: None,
            destination: None,
            target: Some(Self::keyboard_target(index, seam_count)),
            keyboard: true,
            left,
            top,
            width,
            height,
            translate_x: 0.0,
        }));
        self.set_body_dragging(true);
        self.layout_seams();
        self.announce_pickup(index);
    }

    fn step(&self, direction: i32) {
        let Some(active) = self.drag.get_untracked().filter(|state| state.keyboard) else {
            return;
        };
        let seam_count = self.sortable_cells().len();
        let current = active.seam.unwrap_or(active.index - 1);
        let next = if direction > 0 {
            current + 1
        } else {
            current.saturating_sub(1)
        };
        let next = next.min(seam_count);
        if next == current {
            return;
        }
        let translate =
            self.cell_left(next).unwrap_or_default() - self.cell_left(current).unwrap_or_default();
        let destination = destination_for_slot(next, active.index - 1, seam_count);
        let target = Self::keyboard_target(keyboard_highlight(active.index, next), seam_count);
        self.drag.set(Some(ColumnDrag {
            seam: Some(next),
            destination: Some(destination),
            target: Some(target),
            translate_x: active.translate_x + translate,
            ..active
        }));
        self.announce_moved(active.index, target);
    }

    fn drop_keyboard(&self) {
        let Some(active) = self.drag.get_untracked().filter(|state| state.keyboard) else {
            return;
        };
        match active.target {
            Some(target) => self.announce_dropped(active.index, target),
            None => self.announce_cancelled(active.index),
        }
        if let Some(seam) = active.seam {
            self.on_commit.run((active.index, seam));
        }
        self.reset();
    }

    fn cancel_keyboard(&self, index: usize) {
        self.announce_cancelled(index);
        self.reset();
    }

    fn handle_key_down(&self, index: usize, event: &web_sys::KeyboardEvent) {
        if index == 0 {
            return;
        }
        let active = self.drag.get_untracked();
        if active.is_some_and(|state| state.keyboard && state.index == index) {
            match event.key().as_str() {
                " " | "Enter" => {
                    event.prevent_default();
                    self.drop_keyboard();
                }
                "Escape" => {
                    event.prevent_default();
                    self.cancel_keyboard(index);
                }
                "ArrowRight" => {
                    event.prevent_default();
                    self.step(1);
                }
                "ArrowLeft" => {
                    event.prevent_default();
                    self.step(-1);
                }
                _ => {}
            }
            return;
        }
        if active.is_some() {
            return;
        }
        if event.key() == " " || event.key() == "Enter" {
            event.prevent_default();
            self.pick_up(index);
        }
    }

    fn handle_window_key_down(&self, event: &web_sys::KeyboardEvent) {
        let Some(active) = self.drag.get_untracked() else {
            return;
        };
        if active.keyboard || event.key() != "Escape" {
            return;
        }
        self.announce_cancelled(active.index);
        self.reset();
    }
}

fn install_column_drag_listeners(state: ColumnDragState) {
    let move_state = state;
    let on_move = StoredValue::new_local(Closure::<dyn FnMut(&web_sys::PointerEvent)>::new(
        move |event: &web_sys::PointerEvent| {
            move_state.move_pointer(event.client_x() as f64, event.client_y() as f64);
        },
    ));
    let end_state = state;
    let on_end = StoredValue::new_local(Closure::<dyn FnMut(&web_sys::PointerEvent)>::new(
        move |_event: &web_sys::PointerEvent| end_state.end_pointer(),
    ));
    let key_state = state;
    let on_key = StoredValue::new_local(Closure::<dyn FnMut(&web_sys::KeyboardEvent)>::new(
        move |event: &web_sys::KeyboardEvent| key_state.handle_window_key_down(event),
    ));
    let Some(window) = web_sys::window() else {
        return;
    };
    on_move.with_value(|callback| {
        let _ = window
            .add_event_listener_with_callback("pointermove", callback.as_ref().unchecked_ref());
    });
    on_end.with_value(|callback| {
        let _ =
            window.add_event_listener_with_callback("pointerup", callback.as_ref().unchecked_ref());
        let _ = window
            .add_event_listener_with_callback("pointercancel", callback.as_ref().unchecked_ref());
    });
    on_key.with_value(|callback| {
        let _ =
            window.add_event_listener_with_callback("keydown", callback.as_ref().unchecked_ref());
    });
    on_cleanup(move || {
        let Some(window) = web_sys::window() else {
            return;
        };
        on_move.with_value(|callback| {
            let _ = window.remove_event_listener_with_callback(
                "pointermove",
                callback.as_ref().unchecked_ref(),
            );
        });
        on_end.with_value(|callback| {
            let _ = window.remove_event_listener_with_callback(
                "pointerup",
                callback.as_ref().unchecked_ref(),
            );
            let _ = window.remove_event_listener_with_callback(
                "pointercancel",
                callback.as_ref().unchecked_ref(),
            );
        });
        on_key.with_value(|callback| {
            let _ = window
                .remove_event_listener_with_callback("keydown", callback.as_ref().unchecked_ref());
        });
    });
}

const ROW_DRAG_ACTIVATION_DISTANCE: f64 = 8.0;

#[derive(Clone, Copy)]
struct PendingRowDrag {
    source: usize,
    pointer_y: f64,
}

#[derive(Clone, Copy)]
struct RowDrag {
    source: usize,
    seam: Option<usize>,
    offset_y: f64,
}

fn row_seam_from_rects(rows: &[(usize, f64, f64)], pointer_y: f64) -> Option<usize> {
    let mut best: Option<(f64, usize, f64)> = None;
    for &(index, top, height) in rows {
        let midpoint = top + height / 2.0;
        let distance = (midpoint - pointer_y).abs();
        if best.is_none_or(|(best_distance, _, _)| distance < best_distance) {
            best = Some((distance, index, midpoint));
        }
    }
    let (_, index, midpoint) = best?;
    Some(if pointer_y < midpoint {
        index
    } else {
        index + 1
    })
}

pub fn record_row_drag_enabled(active_sort_count: usize) -> bool {
    active_sort_count == 0
}

pub fn record_row_positions(records: &[Value]) -> Vec<ViewFieldPosition> {
    records
        .iter()
        .filter_map(|record| {
            let id = record["id"].as_str()?;
            Some(ViewFieldPosition {
                id: id.to_string(),
                position: record["position"].as_f64().unwrap_or_default(),
            })
        })
        .collect()
}

pub fn dropped_record_position(
    ordered: &[ViewFieldPosition],
    dragged_id: &str,
    destination_index: usize,
) -> Option<f64> {
    let last = ordered.len().checked_sub(1)?;
    let target = &ordered[destination_index.min(last)];
    dragged_view_field_position(ordered, dragged_id, &target.id)
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RecordRowDrop {
    pub source: usize,
    pub destination: usize,
    pub position: f64,
}

pub fn record_row_drop(
    records: &[Value],
    dragged_id: &str,
    seam: usize,
    active_sort_count: usize,
) -> Option<RecordRowDrop> {
    if !record_row_drag_enabled(active_sort_count) {
        return None;
    }
    let ordered = record_row_positions(records);
    let source = ordered.iter().position(|row| row.id == dragged_id)?;
    let destination = column_drag_destination(seam, source);
    if destination == source {
        return None;
    }
    let position = dropped_record_position(&ordered, dragged_id, destination)?;
    Some(RecordRowDrop {
        source,
        destination,
        position,
    })
}

pub fn reorder_records(records: &[Value], source: usize, destination: usize) -> Option<Vec<Value>> {
    let mut next = records.to_vec();
    if source >= next.len() {
        return None;
    }
    let record = next.remove(source);
    next.insert(destination.min(next.len()), record);
    Some(next)
}

#[derive(Clone, Copy)]
struct RowDragState {
    body: NodeRef<leptos::html::Div>,
    pending: RwSignal<Option<PendingRowDrag>>,
    drag: RwSignal<Option<RowDrag>>,
    suppress_click: RwSignal<bool>,
    on_commit: Callback<(usize, usize)>,
}

impl RowDragState {
    fn row_gap(&self, index: usize) -> f64 {
        let Some(drag) = self.drag.get_untracked() else {
            return 0.0;
        };
        let Some(seam) = drag.seam else {
            return 0.0;
        };
        if index >= seam {
            ROW_DRAG_SEAM_GAP
        } else {
            0.0
        }
    }

    fn row_rects(&self) -> Vec<(usize, f64, f64)> {
        let Some(body) = self.body.get() else {
            return Vec::new();
        };
        let Ok(nodes) = body.query_selector_all(":scope > .record-table-row[data-record-id]")
        else {
            return Vec::new();
        };
        (0..nodes.length())
            .filter_map(|position| nodes.item(position))
            .filter_map(|node| node.dyn_into::<web_sys::Element>().ok())
            .filter_map(|element| {
                let index = element
                    .get_attribute("data-row-index")?
                    .parse::<usize>()
                    .ok()?;
                let rect = element.get_bounding_client_rect();
                Some((index, rect.top(), rect.height()))
            })
            .collect()
    }

    fn seam_at(&self, pointer_y: f64) -> Option<usize> {
        row_seam_from_rects(&self.row_rects(), pointer_y)
    }

    fn reset(&self) {
        self.drag.set(None);
        self.pending.set(None);
    }

    fn begin_pointer(&self, source: usize, pointer_y: f64, target: &web_sys::Element) {
        if self.drag.get_untracked().is_some() {
            return;
        }
        if target.closest(".cell-drag").ok().flatten().is_none() {
            return;
        }
        self.suppress_click.set(true);
        self.pending.set(Some(PendingRowDrag { source, pointer_y }));
    }

    fn activate(&self, pending: PendingRowDrag, pointer_y: f64) {
        self.drag.set(Some(RowDrag {
            source: pending.source,
            seam: self.seam_at(pointer_y),
            offset_y: pointer_y - pending.pointer_y,
        }));
    }

    fn move_pointer(&self, pointer_y: f64) {
        let Some(pending) = self.pending.get_untracked() else {
            return;
        };
        let Some(active) = self.drag.get_untracked() else {
            if (pointer_y - pending.pointer_y).abs() < ROW_DRAG_ACTIVATION_DISTANCE {
                return;
            }
            self.activate(pending, pointer_y);
            return;
        };
        self.drag.set(Some(RowDrag {
            seam: self.seam_at(pointer_y).or(active.seam),
            offset_y: pointer_y - pending.pointer_y,
            ..active
        }));
    }

    fn end_pointer(&self) {
        let Some(active) = self.drag.get_untracked() else {
            self.pending.set(None);
            return;
        };
        if let Some(seam) = active.seam {
            self.on_commit.run((active.source, seam));
        }
        self.reset();
    }
}

fn install_row_drag_listeners(state: RowDragState) {
    let move_state = state;
    let on_move = StoredValue::new_local(Closure::<dyn FnMut(&web_sys::PointerEvent)>::new(
        move |event: &web_sys::PointerEvent| move_state.move_pointer(event.client_y() as f64),
    ));
    let end_state = state;
    let on_end = StoredValue::new_local(Closure::<dyn FnMut(&web_sys::PointerEvent)>::new(
        move |_event: &web_sys::PointerEvent| end_state.end_pointer(),
    ));
    let Some(window) = web_sys::window() else {
        return;
    };
    on_move.with_value(|callback| {
        let _ = window
            .add_event_listener_with_callback("pointermove", callback.as_ref().unchecked_ref());
    });
    on_end.with_value(|callback| {
        let _ =
            window.add_event_listener_with_callback("pointerup", callback.as_ref().unchecked_ref());
        let _ = window
            .add_event_listener_with_callback("pointercancel", callback.as_ref().unchecked_ref());
    });
    on_cleanup(move || {
        let Some(window) = web_sys::window() else {
            return;
        };
        on_move.with_value(|callback| {
            let _ = window.remove_event_listener_with_callback(
                "pointermove",
                callback.as_ref().unchecked_ref(),
            );
        });
        on_end.with_value(|callback| {
            let _ = window.remove_event_listener_with_callback(
                "pointerup",
                callback.as_ref().unchecked_ref(),
            );
            let _ = window.remove_event_listener_with_callback(
                "pointercancel",
                callback.as_ref().unchecked_ref(),
            );
        });
    });
}

fn record_table_drag_clone(
    drag: ColumnDragState,
    field: FieldMetadata,
    index: usize,
    menu: ColumnMenuState,
) -> AnyView {
    view! {
        <div
            class="record-column-drag-clone"
            data-dnd-dragging="true"
            style=move || {
                drag.drag
                    .get()
                    .filter(|state| state.index == index)
                    .map(|state| format!("left: {}px; top: {}px; width: {}px; height: {}px; translate: {}px 0px",
                        state.left.round(), state.top.round(), state.width.round(), state.height.round(), state.translate_x.round()))
            }
        >
            {record_table_header_cell(field, index, drag, menu.detached())}
        </div>
    }
    .into_any()
}

const COLUMN_MENU_FILTER: &str = "filter";
const COLUMN_MENU_SORT: &str = "sort";
const COLUMN_MENU_MOVE_LEFT: &str = "move-left";
const COLUMN_MENU_MOVE_RIGHT: &str = "move-right";
const COLUMN_MENU_HIDE: &str = "hide";
const COLUMN_MENU_ARIA_LABEL: &str = "Column options";
const ADD_COLUMN_ARIA_LABEL: &str = "Add column";

const FILTERABLE_FIELD_TYPES: [&str; 21] = [
    "BOOLEAN",
    "DATE_TIME",
    "DATE",
    "TEXT",
    "EMAILS",
    "NUMBER",
    "LINKS",
    "FULL_NAME",
    "ADDRESS",
    "RELATION",
    "SELECT",
    "MULTI_SELECT",
    "CURRENCY",
    "RATING",
    "ACTOR",
    "PHONES",
    "ARRAY",
    "UUID",
    "FILES",
    "RAW_JSON",
    "VARCHAR",
];

const SORTABLE_FIELD_TYPES: [&str; 14] = [
    "DATE_TIME",
    "DATE",
    "NUMBER",
    "TEXT",
    "BOOLEAN",
    "SELECT",
    "EMAILS",
    "FULL_NAME",
    "RATING",
    "CURRENCY",
    "ACTOR",
    "LINKS",
    "PHONES",
    "ADDRESS",
];

const HIDDEN_SYSTEM_FIELD_NAMES: [&str; 3] = ["id", "searchVector", "position"];

fn is_hidden_system_field(field: &FieldMetadata) -> bool {
    field.is_system && HIDDEN_SYSTEM_FIELD_NAMES.contains(&field.name.as_str())
}

fn is_many_to_one_field(field: &FieldMetadata) -> bool {
    field
        .relation
        .as_ref()
        .is_some_and(|relation| relation.relation_type == "MANY_TO_ONE")
}

fn field_is_filterable(field: &FieldMetadata) -> bool {
    let relation_handled = field.field_type != "RELATION" || is_many_to_one_field(field);
    (!is_hidden_system_field(field) || field.name == "id")
        && field.is_active
        && relation_handled
        && FILTERABLE_FIELD_TYPES.contains(&field.field_type.as_str())
}

fn field_is_sortable(field: &FieldMetadata) -> bool {
    field.is_active
        && !is_hidden_system_field(field)
        && (SORTABLE_FIELD_TYPES.contains(&field.field_type.as_str())
            || is_many_to_one_field(field))
}

#[derive(Clone, Copy)]
struct ColumnMenuState {
    open: RwSignal<Option<String>>,
    columns: RwSignal<Vec<FieldMetadata>>,
    on_filter: Callback<FieldMetadata>,
    on_sort: Callback<FieldMetadata>,
    on_hide: Callback<String>,
    on_move: Callback<(usize, i32)>,
}

impl ColumnMenuState {
    fn detached(&self) -> Self {
        Self {
            open: RwSignal::new(None::<String>),
            ..*self
        }
    }
}

fn column_menu_item(
    label: &str,
    value: String,
    icon: &'static str,
    separated: bool,
) -> MenuItemDef {
    MenuItemDef {
        icon: Some(icon),
        accent: if separated { "separated" } else { "default" },
        ..MenuItemDef::with_value(label, &value)
    }
}

fn column_menu_items(
    field: &FieldMetadata,
    index: usize,
    columns: &[FieldMetadata],
    movable: bool,
) -> Vec<MenuItemDef> {
    let filterable = field_is_filterable(field);
    let sortable = field_is_sortable(field);
    let can_move = movable
        && field.id
            == columns
                .get(index)
                .map(|held| held.id.clone())
                .unwrap_or_default();
    let can_move_left = can_move && columns.get(1).is_some_and(|second| second.id != field.id);
    let can_move_right = can_move && columns.last().is_some_and(|last| last.id != field.id);
    let mut actions = Vec::new();
    if can_move_left {
        actions.push((
            "Move left",
            format!("{COLUMN_MENU_MOVE_LEFT}:{index}"),
            "arrow-left",
        ));
    }
    if can_move_right {
        actions.push((
            "Move right",
            format!("{COLUMN_MENU_MOVE_RIGHT}:{index}"),
            "arrow-right",
        ));
    }
    if can_move {
        actions.push((
            "Hide",
            format!("{COLUMN_MENU_HIDE}:{}", field.id),
            "eye-off",
        ));
    }
    let mut items = Vec::new();
    if filterable {
        items.push(column_menu_item(
            "Filter",
            format!("{COLUMN_MENU_FILTER}:{}", field.id),
            "filter",
            false,
        ));
    }
    if sortable {
        items.push(column_menu_item(
            "Sort",
            format!("{COLUMN_MENU_SORT}:{}", field.id),
            "arrows-sort",
            false,
        ));
    }
    let separator = (filterable || sortable) && !actions.is_empty();
    items.extend(
        actions
            .into_iter()
            .enumerate()
            .map(|(position, (label, value, icon))| {
                column_menu_item(label, value, icon, separator && position == 0)
            }),
    );
    items
}

fn run_column_menu_action(value: &str, field: &FieldMetadata, menu: ColumnMenuState) {
    let Some((action, argument)) = value.split_once(':') else {
        return;
    };
    match action {
        COLUMN_MENU_FILTER => menu.on_filter.run(field.clone()),
        COLUMN_MENU_SORT => menu.on_sort.run(field.clone()),
        COLUMN_MENU_HIDE => menu.on_hide.run(argument.to_string()),
        COLUMN_MENU_MOVE_LEFT => menu.on_move.run((argument.parse().unwrap_or_default(), -1)),
        COLUMN_MENU_MOVE_RIGHT => menu.on_move.run((argument.parse().unwrap_or_default(), 1)),
        _ => {}
    }
}

fn column_menu_select(menu: ColumnMenuState, field: FieldMetadata) -> Callback<String> {
    Callback::new(move |value: String| {
        let stays_open = value.starts_with(&format!("{COLUMN_MENU_MOVE_LEFT}:"))
            || value.starts_with(&format!("{COLUMN_MENU_MOVE_RIGHT}:"));
        run_column_menu_action(&value, &field, menu);
        if !stays_open {
            menu.open.set(None);
        }
    })
}

pub(crate) fn column_field_style(field: &FieldMetadata) -> String {
    let width = format!("var(--record-field-width-{})", field.name);
    format!("min-width: {width}; max-width: {width}; width: {width}")
}

pub(crate) fn column_resize_handle(leading: bool) -> AnyView {
    let class = if leading {
        "record-column-resize record-column-resize-leading"
    } else {
        "record-column-resize record-column-resize-trailing"
    };
    view! {
        <div
            class=class
            role="separator"
            aria-orientation="vertical"
            data-dnd-drag-disable="true"
        />
    }
    .into_any()
}

/// Quoted from the reference row's grip cell: three pills stacked in an 8x32 box, no stroke.
const ROW_GRIP_PATHS: &str = concat!(
    "<path stroke=\"null\" fill=\"#D6D6D6\" d=\"m0,7.5l4.5,0c0.82843,0 1.5,0.67157 1.5,1.5c0,0.82843 -0.67157,1.5 -1.5,1.5l-4.5,0l0,-3z\"></path>",
    "<path fill=\"#D6D6D6\" d=\"m0,14.5l4.5,0c0.82843,0 1.5,0.6716 1.5,1.5c0,0.8284 -0.67157,1.5 -1.5,1.5l-4.5,0l0,-3z\"></path>",
    "<path fill=\"#D6D6D6\" d=\"m0,21.5l4.5,0c0.82843,0 1.5,0.6716 1.5,1.5c0,0.8284 -0.67157,1.5 -1.5,1.5l-4.5,0l0,-3z\"></path>",
);

fn record_table_header_cell(
    field: FieldMetadata,
    index: usize,
    drag: ColumnDragState,
    menu: ColumnMenuState,
) -> AnyView {
    let label = field_label(&field).to_string();
    let description = field
        .description
        .clone()
        .filter(|text| !text.trim().is_empty())
        .unwrap_or_default();
    let sortable = index > 0;
    let menu_open = menu.open;
    let menu_columns = menu.columns;
    let open_field_id = field.id.clone();
    let is_open =
        Signal::derive(move || menu_open.get().as_deref() == Some(open_field_id.as_str()));
    let click_field_id = field.id.clone();
    let items_field = field.clone();
    let menu_items = Signal::derive(move || {
        let columns = menu_columns.get();
        vec![column_menu_items(&items_field, index, &columns, sortable)]
    });
    let on_select = column_menu_select(menu, field.clone());
    view! {
        <div
            class=format!("record-header-cell header-cell record-table-column-field-{index}")
            style=column_field_style(&field)
        >
            {(index != 0).then(|| column_resize_handle(true))}
            <div
                class="record-header-title"
                data-dnd-sortable-handle=move || if sortable { Some("true") } else { None }
                data-base-ui-click-trigger=""
                aria-haspopup="menu"
                aria-expanded=move || if is_open.get() { "true" } else { "false" }
                role=move || if sortable { Some("button") } else { None }
                tabindex=move || if sortable { Some("0") } else { None }
                aria-roledescription=move || if sortable { Some("draggable") } else { None }
                aria-pressed=move || {
                    sortable.then(|| if drag.drag.get().is_some_and(|state| state.index == index) { "true" } else { "false" })
                }
                aria-grabbed=move || {
                    sortable.then(|| if drag.drag.get().is_some_and(|state| state.index == index) { "true" } else { "false" })
                }
                aria-disabled=move || if sortable { Some("false") } else { None }
                aria-describedby=move || if sortable { Some("dnd-kit-description-1") } else { None }
                on:mousedown=move |event| event.prevent_default()
                on:pointerdown=move |event| {
                    let Some(target) = event
                        .target()
                        .and_then(|target| target.dyn_into::<web_sys::Element>().ok())
                    else {
                        return;
                    };
                    drag.begin_pointer(index, event.client_x() as f64, event.client_y() as f64, &target);
                }
                on:click=move |event| {
                    event.stop_propagation();
                    if drag.suppress_click.get_untracked() {
                        drag.suppress_click.set(false);
                        return;
                    }
                    menu.open.update(|open| {
                        *open = if open.as_deref() == Some(click_field_id.as_str()) {
                            None
                        } else {
                            Some(click_field_id.clone())
                        };
                    });
                }
                on:keydown=move |event| drag.handle_key_down(index, &event)
            >
                {field_icon(&field).map(|icon| view! { <span class="record-column-icon" inner_html=icon /> })}
                {field_description_tooltip(label, description)}
            </div>
            <Show when=move || is_open.get()>
                <For
                    each=move || menu_items.get()
                    key=|items| format!("{items:?}")
                    let(items)
                >
                    <Menu
                        open=is_open
                        class="record-column-menu"
                        aria_label=COLUMN_MENU_ARIA_LABEL
                        items=items
                        on_close=move |_| menu.open.set(None)
                        on_select=on_select
                    />
                </For>
            </Show>
            {column_resize_handle(false)}
        </div>
    }
    .into_any()
}

pub fn record_table_cell(
    field: FieldMetadata,
    record: Value,
    is_label_identifier: bool,
) -> AnyView {
    record_table_cell_with_show(field, record, is_label_identifier, None)
}

fn record_table_cell_with_show(
    field: FieldMetadata,
    record: Value,
    is_label_identifier: bool,
    on_show: Option<UnsyncCallback<()>>,
) -> AnyView {
    let value = record[field.name.as_str()].clone();
    let show = if is_label_identifier { on_show } else { None };
    let inner = match field.field_type.as_str() {
        "RATING" => match record_cell_content(&field, &value, &record, is_label_identifier) {
            CellContent::Rating(rating) => record_table_rating(rating),
            _ => record_table_empty_cell(),
        },
        "NUMERIC" | "POSITION" | "TS_VECTOR" => record_table_empty_cell(),
        _ => match record_cell_content(&field, &value, &record, is_label_identifier) {
            CellContent::Text(text) => {
                let zone_field = field.clone();
                let zone_value = value.clone();
                match (field.field_type.as_str(), use_context::<AuthState>()) {
                    ("DATE_TIME", Some(auth)) => view! {
                        <span>{move || {
                            let _ = auth.user.get();
                            display_field_value(&zone_field, &zone_value)
                        }}</span>
                    }
                    .into_any(),
                    _ => view! { <span>{text}</span> }.into_any(),
                }
            }
            CellContent::Chip(chip) => {
                let name = chip.name.clone();
                let label = name.clone();
                let image_url = chip.avatar_url.clone();
                let color_seed = chip.color_seed.clone();
                let shape = avatar_shape(chip.shape);
                let variant = if chip.plain {
                    ChipVariant::Plain
                } else {
                    ChipVariant::Soft
                };
                view! {
                    <Chip
                        variant=variant
                        size=ChipSize::Sm
                        start_element=view! {
                            <Avatar
                                name=name.clone()
                                color_seed=color_seed
                                image_url=image_url
                                size=AvatarSize::Sm
                                shape=shape
                            />
                        }
                        .into_any()
                    >
                        {label}
                    </Chip>
                }
                .into_any()
            }
            CellContent::Rating(rating) => record_table_rating(rating),
        },
    };
    let cell_class = if is_label_identifier {
        "record-table-cell table-cell table-cell-0-0 record-table-column-field-0"
    } else {
        "record-table-cell table-cell"
    };
    view! {
        <div class=cell_class style=column_field_style(&field)>
            <div class="record-table-cell-content">
                <div class="record-table-cell-display" data-testid="editable-cell-display-mode">
                    <div
                        class="record-table-cell-inner"
                        on:click=move |event| {
                            if let Some(show) = show {
                                event.stop_propagation();
                                show.run(());
                            }
                        }
                    >
                        {inner}
                    </div>
                </div>
            </div>
        </div>
    }
    .into_any()
}

pub fn record_show_path(singular: &str, record_id: &str) -> String {
    format!("/object/{singular}/{record_id}")
}

/// The URL a record click must produce: the list route keeps its path and the record's own show route
/// travels percent-encoded in the `panel` query, which is what the reference writes.
pub fn record_panel_target(list_plural: &str, record_route: &str) -> String {
    crate::side_panel::panel_overlay_route(&format!("/objects/{list_plural}"), record_route)
}

/// The document title the reference puts on a record index: the selected view's name, then the object's
/// plural label. `/home` redirects to the default view of an object, so the same rule produces both
/// measured readings ("All People - People" and "All Probes - Probes").
pub fn record_index_document_title(view_name: &str, label_plural: &str) -> String {
    let view_name = view_name.trim();
    if view_name.is_empty() || view_name == label_plural {
        label_plural.to_string()
    } else {
        format!("{view_name} - {label_plural}")
    }
}

fn record_table_empty_cell() -> AnyView {
    view! { <span>{String::new()}</span> }.into_any()
}

#[expect(clippy::too_many_arguments)]
fn record_grid_empty_body(
    view_type: RecordViewType,
    table_state: RecordTableState,
    all_visible_selected: Memo<bool>,
    on_select_all: UnsyncCallback<bool>,
    column_drag_state: ColumnDragState,
    column_menu: ColumnMenuState,
    add_column: AddColumnState,
    empty: GridEmptyState,
    actions: GridEmptyStateActions,
) -> AnyView {
    view! {
        <div class="record-loading record-grid-empty-host">
            <Show when=move || view_type == RecordViewType::Table && !table_state.columns.get().is_empty()>
                {move || record_table_head(table_state, all_visible_selected, on_select_all, column_drag_state, column_menu, add_column)}
            </Show>
            <GridEmptyStateView state=empty actions=actions />
        </div>
    }
    .into_any()
}

fn record_table_rating(rating: CellRating) -> AnyView {
    let stars = (0..rating.total)
        .map(|index| {
            let active = if index < rating.filled {
                "true"
            } else {
                "false"
            };
            view! {
                <div class="record-table-rating-star" data-active=active>
                    <IconTwentyStarFilled size=16 />
                </div>
            }
        })
        .collect::<Vec<_>>();
    view! {
        <div
            class="record-table-rating"
            role="slider"
            aria-label="Rating"
            aria-valuemin="1"
            aria-valuemax=rating.total.to_string()
            aria-valuenow=rating.filled.to_string()
            tabindex="0"
        >
            {stars}
        </div>
    }
    .into_any()
}

fn record_table_add_new_row(on_add: UnsyncCallback<()>) -> AnyView {
    view! {
        <div class="record-table-add-new-row">
            <div class="cell-drag record-table-column-drag-and-drop"></div>
            <div class="cell-checkbox record-table-add-new-icon">
                <IconPlus size=14 stroke=IconStroke::Sm />
            </div>
            <div class="record-table-add-new-cell">
                <button type="button" class="record-table-add-new" on:click=move |_| on_add.run(())>
                    <span class="record-table-add-new-label">"Add New"</span>
                </button>
            </div>
        </div>
    }
    .into_any()
}

fn record_index_title(
    icon: AnyView,
    title: String,
    on_command_menu: UnsyncCallback<()>,
) -> AnyView {
    view! {
        <div class="record-title">{icon}<h1>{title}</h1></div>
        <button
            type="button"
            class="record-title-kebab"
            aria-label="Command Menu"
            tabindex="0"
            on:click=move |_| on_command_menu.run(())
        >
            <IconDotsVertical size=16 />
        </button>
    }
    .into_any()
}

#[derive(Clone, Copy)]
struct AddColumnState {
    open: RwSignal<bool>,
    query: RwSignal<String>,
    focused: RwSignal<usize>,
    options: Memo<Vec<FieldMetadata>>,
    on_add: Callback<String>,
    on_customize: Callback<()>,
}

fn add_column_shown(state: AddColumnState) -> Vec<FieldMetadata> {
    let held = state.query.get_untracked();
    state
        .options
        .get_untracked()
        .into_iter()
        .filter(|field| add_column_matches(field, &held))
        .collect()
}

fn add_column_rover(state: AddColumnState) -> usize {
    add_column_shown(state).len() + 1
}

#[derive(Debug, PartialEq, Eq)]
enum AddColumnStep {
    Item(usize),
    SearchField,
}

fn add_column_move_focus(state: AddColumnState, next: AddColumnStep) {
    let Some(document) = web_sys::window().and_then(|window| window.document()) else {
        return;
    };
    match next {
        AddColumnStep::SearchField => {
            let Ok(Some(input)) = document.query_selector(".record-column-add-search-input") else {
                return;
            };
            if let Ok(element) = input.dyn_into::<web_sys::HtmlElement>() {
                let _ = element.focus();
            }
        }
        AddColumnStep::Item(index) => {
            state.focused.set(index);
            let Ok(options) = document.query_selector_all(".record-column-add-option") else {
                return;
            };
            if let Some(option) = options.get(index as u32) {
                if let Ok(element) = option.dyn_into::<web_sys::HtmlElement>() {
                    let _ = element.focus();
                }
            }
        }
    }
}

fn add_column_next(index: usize, total: usize, key: &str) -> Option<AddColumnStep> {
    match key {
        "ArrowDown" => Some(AddColumnStep::Item((index + 1) % total)),
        "ArrowUp" if index == 0 => Some(AddColumnStep::SearchField),
        "ArrowUp" => Some(AddColumnStep::Item((index + total - 1) % total)),
        _ => None,
    }
}

fn add_column_entry(total: usize, key: &str) -> Option<AddColumnStep> {
    match key {
        "ArrowDown" => Some(AddColumnStep::Item(0)),
        "ArrowUp" => Some(AddColumnStep::Item(total - 1)),
        _ => None,
    }
}

fn add_column_rove_key(state: AddColumnState, index: usize, event: &web_sys::KeyboardEvent) {
    let Some(next) = add_column_next(index, add_column_rover(state), &event.key()) else {
        return;
    };
    event.prevent_default();
    add_column_move_focus(state, next);
}

fn add_column_search_key(state: AddColumnState, event: &web_sys::KeyboardEvent) {
    let Some(next) = add_column_entry(add_column_rover(state), &event.key()) else {
        return;
    };
    event.prevent_default();
    add_column_move_focus(state, next);
}

fn add_column_footer_index(state: AddColumnState) -> usize {
    let held = state.query.get();
    state
        .options
        .get()
        .iter()
        .filter(|field| add_column_matches(field, &held))
        .count()
}

fn add_column_matches(field: &FieldMetadata, query: &str) -> bool {
    query.trim().is_empty()
        || field_label(field)
            .to_lowercase()
            .contains(&query.trim().to_lowercase())
}

fn add_column_option(field: FieldMetadata, state: AddColumnState, index: usize) -> AnyView {
    let icon = field_icon(&field);
    let field_id = field.id.clone();
    let roved = state.focused;
    view! {
        <button
            type="button"
            class="record-column-add-option"
            data-dropdown-item=""
            data-dropdown-option-item=""
            data-indicator="none"
            tabindex=move || if roved.get() == index { "0" } else { "-1" }
            on:keydown=move |event| add_column_rove_key(state, index, &event)
            on:click=move |_| state.on_add.run(field_id.clone())
        >
            <span class="record-column-add-option-icon" aria-hidden="true">
                {icon.map(|markup| view! { <span inner_html=markup /> })}
            </span>
            <span class="record-column-add-option-label">{field_label(&field).to_string()}</span>
        </button>
    }
    .into_any()
}

fn add_column_picker(state: AddColumnState) -> AnyView {
    let query = state.query;
    view! {
        <div class="record-column-add-search">
            <input
                type="search"
                class="record-column-add-search-input"
                autocomplete="off"
                placeholder="Search fields"
                aria-label="Search fields"
                data-dropdown-search=""
                data-variant="plain"
                bind:value=query
                on:keydown=move |event| add_column_search_key(state, &event)
            />
        </div>
        <Separator orientation=SeparatorOrientation::Horizontal decorative=false />
        <div class="record-column-add-group" role="group" data-scrollable="true">
            {move || {
                let held = query.get();
                let options = state
                    .options
                    .get()
                    .into_iter()
                    .filter(|field| add_column_matches(field, &held))
                    .collect::<Vec<_>>();
                if options.is_empty() {
                    let any_hidden = !state.options.get().is_empty();
                    return view! {
                        <div class="record-column-add-empty">
                            {if any_hidden { "No results" } else { "All fields are already visible" }}
                        </div>
                    }
                    .into_any();
                }
                options
                    .into_iter()
                    .enumerate()
                    .map(|(index, field)| add_column_option(field, state, index))
                    .collect::<Vec<_>>()
                    .into_any()
            }}
        </div>
        <Separator orientation=SeparatorOrientation::Horizontal decorative=false />
        <div class="record-column-add-group">
            <button
                type="button"
                class="record-column-add-option"
                data-dropdown-item=""
                data-indicator="none"
                tabindex=move || if state.focused.get() == add_column_footer_index(state) { "0" } else { "-1" }
                on:keydown=move |event| {
                    let last = add_column_rover(state) - 1;
                    add_column_rove_key(state, last, &event);
                }
                on:click=move |_| {
                    state.on_customize.run(());
                    state.open.set(false);
                }
            >
                <span class="record-column-add-option-icon" aria-hidden="true">
                    <IconSettings size=16 stroke=IconStroke::Sm />
                </span>
                <span class="record-column-add-option-label">"Customize fields"</span>
            </button>
        </div>
    }
    .into_any()
}

fn add_column_trigger() -> AnyView {
    view! {
        <span class="record-column-add-icon" role="img" aria-label=ADD_COLUMN_ARIA_LABEL>
            <IconPlus size=16 stroke=IconStroke::Md />
        </span>
    }
    .into_any()
}

const SORT_DIRECTION_ASC: &str = "ASC";
const SORT_DIRECTION_DESC: &str = "DESC";

#[derive(Clone, Copy)]
struct SortPickerState {
    open: RwSignal<bool>,
    query: RwSignal<String>,
    direction: RwSignal<&'static str>,
    direction_open: RwSignal<bool>,
    visible: Memo<Vec<FieldMetadata>>,
    hidden: Memo<Vec<FieldMetadata>>,
    on_pick: Callback<(String, &'static str)>,
}

fn sort_direction_label(direction: &str) -> &'static str {
    if direction == SORT_DIRECTION_DESC {
        "Descending"
    } else {
        "Ascending"
    }
}

fn sort_options_match(field: &FieldMetadata, query: &str) -> bool {
    query.trim().is_empty()
        || field_label(field)
            .to_lowercase()
            .contains(&query.trim().to_lowercase())
}

fn sort_option(field: FieldMetadata, test_id: String, state: SortPickerState) -> AnyView {
    let icon = field_icon(&field);
    let field_id = field.id.clone();
    view! {
        <button
            type="button"
            class="record-sort-option"
            data-color="neutral"
            data-indicator="check"
            data-dropdown-item=""
            data-dropdown-option-item=""
            aria-pressed="false"
            data-testid=test_id
            on:click=move |_| {
                state
                    .on_pick
                    .run((field_id.clone(), state.direction.get_untracked()))
            }
        >
            <span class="record-sort-option-icon" aria-hidden="true">
                {icon.map(|markup| view! { <span inner_html=markup /> })}
            </span>
            <span class="record-sort-option-label">{field_label(&field).to_string()}</span>
        </button>
    }
    .into_any()
}

fn sort_group(
    title: &'static str,
    prefix: &'static str,
    fields: Vec<FieldMetadata>,
    state: SortPickerState,
) -> AnyView {
    let options = fields
        .into_iter()
        .enumerate()
        .map(|(index, field)| sort_option(field, format!("{prefix}-select-sort-{index}"), state))
        .collect::<Vec<_>>();
    view! {
        <div class="record-sort-group" role="group">
            <div class="record-sort-group-label">{title}</div>
            {options}
        </div>
    }
    .into_any()
}

fn record_sort_picker(state: SortPickerState) -> AnyView {
    let query = state.query;
    let direction_trigger = NodeRef::<leptos::html::Button>::new();
    view! {
        <div class="record-sort-header">
            <button
                type="button"
                class="record-sort-close"
                aria-label="Close"
                data-variant="ghost"
                data-color="neutral"
                data-size="sm"
                data-shape="square"
                data-emphasis="standard"
                data-icon-size="sm"
                on:click=move |_| state.open.set(false)
            >
                <IconX size=14 stroke=IconStroke::Md />
            </button>
            <div class="record-sort-title">"Sort"</div>
        </div>
        <div class="record-sort-direction-wrap">
            <button
                node_ref=direction_trigger
                type="button"
                class="record-sort-direction"
                data-base-ui-click-trigger=""
                aria-haspopup="dialog"
                aria-expanded=move || if state.direction_open.get() { "true" } else { "false" }
                on:click=move |_| state.direction_open.update(|open| *open = !*open)
            >
                <span>{move || sort_direction_label(state.direction.get())}</span>
                <IconChevronDown size=14 stroke=IconStroke::Md />
            </button>
            <For
                each=move || {
                    let direction = state.direction.get();
                    [vec![
                        MenuItemDef {
                            selected: direction == SORT_DIRECTION_ASC,
                            ..MenuItemDef::with_value("Ascending", SORT_DIRECTION_ASC)
                        },
                        MenuItemDef {
                            selected: direction == SORT_DIRECTION_DESC,
                            ..MenuItemDef::with_value("Descending", SORT_DIRECTION_DESC)
                        },
                    ]]
                }
                key=|items| format!("{items:?}")
                let(items)
            >
                <Menu
                    class="record-sort-direction-menu"
                    open=state.direction_open
                    trigger_ref=direction_trigger
                    aria_label="Direction"
                    items=items
                    on_close=move |_| state.direction_open.set(false)
                    on_select=move |value| {
                        state.direction.set(if value == SORT_DIRECTION_DESC {
                            SORT_DIRECTION_DESC
                        } else {
                            SORT_DIRECTION_ASC
                        });
                        state.direction_open.set(false);
                    }
                />
            </For>
        </div>
        <Separator orientation=SeparatorOrientation::Horizontal decorative=false />
        <div class="record-sort-search">
            <input
                type="search"
                class="record-sort-search-input"
                autocomplete="off"
                placeholder="Search fields"
                aria-label="Search fields"
                data-dropdown-search=""
                data-variant="plain"
                data-focus-ring="false"
                autofocus
                bind:value=query
            />
        </div>
        {move || {
            let held = query.get();
            let visible = state
                .visible
                .get()
                .into_iter()
                .filter(|field| sort_options_match(field, &held))
                .collect::<Vec<_>>();
            let hidden = state
                .hidden
                .get()
                .into_iter()
                .filter(|field| sort_options_match(field, &held))
                .collect::<Vec<_>>();
            if visible.is_empty() && hidden.is_empty() {
                return view! { <div class="record-sort-empty">"No results" </div> }.into_any();
            }
            let separator =
                view! { <Separator orientation=SeparatorOrientation::Horizontal decorative=false /> }
                    .into_any();
            let mut views = vec![separator];
            if !visible.is_empty() {
                views.push(sort_group("Visible fields", "visible", visible.clone(), state));
            }
            if !visible.is_empty() && !hidden.is_empty() {
                views.push(
                    view! { <Separator orientation=SeparatorOrientation::Horizontal decorative=false /> }
                        .into_any(),
                );
            }
            if !hidden.is_empty() {
                views.push(sort_group("Hidden fields", "hidden", hidden, state));
            }
            views.into_any()
        }}
    }
    .into_any()
}

fn record_sort_trigger() -> AnyView {
    view! { <span class="record-sort-trigger-label">"Sort"</span> }.into_any()
}

#[derive(Clone)]
struct FilterPanelState {
    open: RwSignal<bool>,
    search: RwSignal<String>,
    rules: RwSignal<Vec<FilterRule>>,
    fields: RwSignal<Vec<FieldMetadata>>,
    label: Callback<(), String>,
    on_apply: Callback<()>,
    on_add_rule: Callback<()>,
    on_change_rule: Callback<(usize, FilterRule)>,
    on_remove_rule: Callback<usize>,
}

fn record_filter_panel(state: FilterPanelState) -> AnyView {
    let search = state.search;
    let label = state.label;
    view! {
        <div class="record-filter-header">
            <button
                type="button"
                class="record-filter-close"
                aria-label="Close"
                on:click=move |_| state.open.set(false)
            >
                <IconX size=14 stroke=IconStroke::Md />
            </button>
            <div class="record-filter-title">"Filter"</div>
        </div>
        <form
            class="record-filter-form"
            on:submit=move |event| {
                event.prevent_default();
                state.on_apply.run(());
            }
        >
            <div class="record-filter-search">
                <IconSearch size=16 />
                <input
                    class="t-input"
                    autofocus
                    placeholder=move || format!("Search by {}", label.run(()))
                    bind:value=search
                />
            </div>
            <div class="record-filter-rules">
                <For
                    each=move || state.rules.get().into_iter().enumerate()
                    key=|(index, _)| *index
                    let((index, rule))
                >
                    <FilterRuleRow
                        index=index
                        rule=rule
                        fields=state.fields
                        on_change=state.on_change_rule
                        on_remove=state.on_remove_rule
                    />
                </For>
                <button
                    type="button"
                    class="t-button"
                    data-variant="outline"
                    data-color="neutral"
                    data-size="md"
                    on:click=move |_| state.on_add_rule.run(())
                >
                    "Add filter"
                </button>
            </div>
            <div class="record-filter-actions">
                <button
                    class="t-button"
                    type="submit"
                    data-variant="solid"
                    data-color="accent"
                    data-size="md"
                >
                    "Apply"
                </button>
            </div>
        </form>
    }
    .into_any()
}

fn record_table_head(
    state: RecordTableState,
    all_visible_selected: Memo<bool>,
    on_select_all: UnsyncCallback<bool>,
    drag: ColumnDragState,
    menu: ColumnMenuState,
    add_column: AddColumnState,
) -> AnyView {
    let column_slots = move || {
        (0..state.columns.get().len())
            .zip(state.columns.get())
            .collect::<Vec<(usize, FieldMetadata)>>()
    };
    let seam_slots = move || (0..state.columns.get().len()).collect::<Vec<usize>>();
    view! {
        <div node_ref=drag.head class="record-table-head">
            <div class="cell-drag header-cell record-table-column-drag-and-drop"></div>
            <div class="cell-checkbox header-cell record-table-column-checkbox">
                <Show when=move || state.can_merge.get() fallback=|| view! { <span /> }>
                    <input
                        type="checkbox"
                        aria-label="Select all rows"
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
            </div>
            <For
                each=column_slots
                key=|(index, field)| (*index, if field.id.is_empty() { field.name.clone() } else { field.id.clone() })
                let((index, field))
            >
                {record_table_header_cell(field, index, drag, menu)}
            </For>
            <div class="header-cell record-table-column-add-column-button">
                {column_resize_handle(true)}
                <Popover
                    class="record-column-add-popover"
                    placement=PopoverPlacement::BottomEnd
                    open=move || add_column.open.get()
                    on_open_change=Callback::new(move |next: bool| {
                        if !next {
                            add_column.query.set(String::new());
                        }
                        add_column.focused.set(0);
                        add_column.open.set(next);
                    })
                    trigger=add_column_trigger()
                    content=ChildrenFn::to_children(move || add_column_picker(add_column))
                />
            </div>
            <div class="header-cell record-table-column-last-empty-column"></div>
            <div class="record-column-drop-layers" aria-hidden="true">
                <For each=seam_slots key=|slot| *slot let(slot)>
                    <div class="record-column-drop-slot">
                        <div
                            class="record-column-drop-target"
                            data-orientation="vertical"
                            data-drag-over=move || {
                                drag.drag
                                    .get()
                                    .and_then(|state| state.highlight_slot())
                                    .filter(|highlight| *highlight == slot)
                                    .map(|_| "true")
                            }
                        />
                    </div>
                </For>
            </div>
            {move || {
                let Some((index, field)) = drag.clone_slot.get() else {
                    return view! { <span /> }.into_any();
                };
                record_table_drag_clone(drag, field, index, menu)
            }}
            <div id="dnd-kit-description-1" class="record-dnd-description">{COLUMN_DRAG_DESCRIPTION}</div>
            <div id="dnd-kit-announcement-1" role="status" aria-live="polite" class="record-dnd-live">
                {move || drag.announcement.get().unwrap_or_default()}
            </div>
            <div id="dnd-kit-announcement-2" role="status" aria-live="polite" class="record-dnd-live"></div>
        </div>
    }
    .into_any()
}

#[expect(clippy::too_many_arguments)]
fn record_table_row(
    index: usize,
    record: Value,
    singular: String,
    state: RecordTableState,
    row_drag: RowDragState,
    on_activate: UnsyncCallback<String>,
    on_show: UnsyncCallback<String>,
    on_toggle: UnsyncCallback<(Value, bool)>,
    clone: bool,
) -> AnyView {
    let record_id = record["id"].as_str().unwrap_or_default().to_string();
    let show_path = record_show_path(&singular, &record_id);
    let keyboard_show_path = show_path.clone();
    let on_show_cell = UnsyncCallback::new(move |_: ()| {
        on_show.run(show_path.clone());
    });
    let checkbox_id = StoredValue::new_local(record_id.clone());
    let row_dataset_id = record_id.clone();
    let row_selectable_id = record_id.clone();
    let row_test_id = format!("row-id-{record_id}");
    let selection_record = StoredValue::new_local(record.clone());
    view! {
        <div
            class=move || {
                if clone {
                    "record-table-row record-row-link record-table-row-clone"
                } else {
                    "record-table-row record-row-link"
                }
            }
            tabindex="0"
            data-testid=row_test_id
            data-selectable-id=row_selectable_id
            data-active="false"
            data-focused=move || {
                if state.focused_row.get() == Some(index) {
                    "true"
                } else {
                    "false"
                }
            }
            data-record-id=row_dataset_id
            data-row-index=index
            data-dnd-dragging=move || {
                row_drag
                    .drag
                    .get()
                    .filter(|drag| !clone && drag.source == index && drag.seam.is_some())
                    .map(|_| "true")
            }
            style=move || {
                let dragging = row_drag
                    .drag
                    .get()
                    .filter(|drag| drag.source == index && drag.seam.is_some());
                if clone {
                    let Some(drag) = dragging else {
                        return format!("top: {}px", index * ROW_HEIGHT);
                    };
                    return format!(
                        "top: {}px; transform: translateY({}px)",
                        index * ROW_HEIGHT,
                        drag.offset_y.round()
                    );
                }
                let gap = row_drag.row_gap(index);
                let base = format!("top: {}px", index as f64 * ROW_HEIGHT as f64 + gap);
                if dragging.is_some() {
                    return format!("{base}; opacity: 0.3");
                }
                base
            }
            on:click=move |_| {
                if row_drag.suppress_click.get_untracked() {
                    row_drag.suppress_click.set(false);
                }
            }
            on:keydown=move |event| {
                let target_is_control = event
                    .target()
                    .and_then(|target| target.dyn_into::<web_sys::Element>().ok())
                    .is_some_and(|target| target.closest("input,button,a").ok().flatten().is_some());
                if row_keydown_activates(
                    event.key().as_str(),
                    Modifiers::from_event(&event),
                    target_is_control,
                ) {
                    event.prevent_default();
                    on_activate.run(keyboard_show_path.clone());
                }
            }
        >
            <div
                class="cell-drag table-cell record-table-column-drag-and-drop"
                data-dragging=move || if clone { Some("true") } else { None }
                on:pointerdown=move |event| {
                    let Some(target) = event
                        .target()
                        .and_then(|target| target.dyn_into::<web_sys::Element>().ok())
                    else {
                        return;
                    };
                    event.prevent_default();
                    row_drag.begin_pointer(index, event.client_y() as f64, &target);
                }
            >
                <div
                    class="record-row-grip"
                    tabindex="0"
                    role="button"
                    aria-roledescription="draggable"
                    aria-describedby="dnd-kit-description-2"
                    aria-pressed="false"
                    aria-grabbed="false"
                    aria-disabled="false"
                >
                    <div class="record-row-grip-icon">
                        <svg
                            xmlns="http://www.w3.org/2000/svg"
                            width="8"
                            height="32"
                            fill="none"
                            inner_html=ROW_GRIP_PATHS
                        />
                    </div>
                </div>
            </div>
            <div class="cell-checkbox table-cell record-table-column-checkbox">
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
            </div>
            <For
                each=move || state.columns.get()
                key=|field| if field.id.is_empty() { field.name.clone() } else { field.id.clone() }
                let(field)
            >
                {record_table_cell_with_show(
                    field.clone(),
                    record.clone(),
                    state.label_field_id.get().as_deref() == Some(field.id.as_str()),
                    Some(on_show_cell),
                )}
            </For>
            <div class="table-cell record-table-column-add-column-button"></div>
            <div class="table-cell record-table-column-last-empty-column"></div>
            <div class="record-row-seam">
                <div
                    data-orientation="horizontal"
                    data-leading="true"
                    class="record-row-seam-track"
                >
                </div>
            </div>
        </div>
    }
    .into_any()
}

fn record_table_skeleton_row(state: RecordTableState, index: usize) -> AnyView {
    view! {
        <div
            class="record-table-row record-table-skeleton-row"
            aria-hidden="true"
            style=format!("top: {}px", index * ROW_HEIGHT)
        >
            <div class="cell-drag table-cell record-table-column-drag-and-drop"></div>
            <div class="cell-checkbox table-cell record-table-column-checkbox"></div>
            <For
                each=move || state.columns.get()
                key=|field| if field.id.is_empty() { field.name.clone() } else { field.id.clone() }
                let(_field)
            >
                {view! {
                    <div class="record-table-cell table-cell">
                        <div class="record-table-cell-display">
                            <span class="record-skeleton-block"></span>
                        </div>
                    </div>
                }
                .into_any()}
            </For>
            <div class="table-cell record-table-column-last-empty-column"></div>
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
    let columns = RwSignal::new(Vec::<FieldMetadata>::new());
    let column_widths = RwSignal::new(Vec::<usize>::new());
    let column_aggregates = RwSignal::new(Vec::<Option<String>>::new());
    let label_field_id = RwSignal::new(None::<String>);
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
    let object_total_count = RwSignal::new(0_i64);
    let loading = RwSignal::new(false);
    let appending = RwSignal::new(false);
    let error = RwSignal::new(None::<String>);
    let load_failed = RwSignal::new(false);
    let search = RwSignal::new(String::new());
    let applied_search = RwSignal::new(String::new());
    let filter_rules = RwSignal::new(Vec::<FilterRule>::new());
    let applied_filters = RwSignal::new(Vec::<FilterRule>::new());
    let applied_filter = RwSignal::new(None::<Value>);
    let applied_order = RwSignal::new(None::<Value>);
    let sort = RwSignal::new(None::<RecordSort>);
    let show_filters = RwSignal::new(false);
    let show_views = RwSignal::new(false);
    let show_columns = RwSignal::new(false);
    let show_sorts = RwSignal::new(false);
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
    let create_another = RwSignal::new(false);
    let show_create_options = RwSignal::new(false);
    let create_options_trigger_ref = NodeRef::<leptos::html::Button>::new();
    let revision = RwSignal::new(0_usize);
    let load_generation = RwSignal::new(0_usize);
    let last_load_signature = RwSignal::new(String::new());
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
    let metadata_cache_for_drag = metadata_cache.clone();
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
        let signature = load_signature(plural.as_str(), &query, sort, &rules);
        let silent_refresh =
            signature == last_load_signature.get_untracked() && !records.get_untracked().is_empty();
        last_load_signature.set(signature);
        error.set(None);
        load_failed.set(false);
        selected_records.set(Vec::new());
        selection_permission_generation.update(|generation| *generation += 1);
        selection_permissions_loading.set(false);
        selection_permissions_error.set(None);
        cursor.set(None);
        kanban_group_counts.set(Vec::new());
        kanban_group_pages.set(Vec::new());
        kanban_more_group.set(None);
        kanban_relation_group_labels.set(HashMap::new());
        if !silent_refresh {
            loading.set(true);
            records.set(Vec::new());
            scroll_top.set(0);
        }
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
                let fields = selected_view
                    .as_ref()
                    .and_then(|view| {
                        let fields = if view.key.as_deref() == Some("INDEX") {
                            index_fields(&object, &record_metadata.view_metadata)
                        } else {
                            fields_for_view(&object, &record_metadata.view_metadata, &view.id)
                        };
                        (!fields.is_empty()).then_some(fields)
                    })
                    .unwrap_or_else(|| index_fields(&object, &record_metadata.view_metadata))
                    .into_iter()
                    .cloned()
                    .collect::<Vec<_>>();
                let view_columns = table_fields(
                    &object,
                    &record_metadata.view_metadata,
                    selected_view_id.as_deref(),
                );
                let widths = view_columns
                    .iter()
                    .map(|column| (column.field.id.clone(), column.width))
                    .collect::<HashMap<_, _>>();
                let operations = view_columns
                    .iter()
                    .filter_map(|column| {
                        column
                            .aggregate_operation
                            .as_ref()
                            .map(|operation| (column.field.id.clone(), operation.clone()))
                    })
                    .collect::<HashMap<_, _>>();
                let field_widths = fields
                    .iter()
                    .map(|field| {
                        widths
                            .get(&field.id)
                            .copied()
                            .unwrap_or(DEFAULT_RECORD_COLUMN_WIDTH)
                    })
                    .collect::<Vec<_>>();
                let field_aggregates = fields
                    .iter()
                    .map(|field| operations.get(&field.id).cloned())
                    .collect::<Vec<_>>();
                let depth = usize::from(
                    fields.iter().any(field_has_many_to_one_relation)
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
                    );
                    let total_count =
                        load_record_total_count(&token, &object, filter.clone(), &cancellation);
                    let (group_pages, total_count) = try_join!(group_pages, total_count)?;
                    LoadedRecordPage {
                        records: group_pages
                            .iter()
                            .flat_map(|page| page.records.clone())
                            .collect(),
                        cursor: None,
                        total_count,
                        group_pages,
                    }
                } else {
                    let page_request = load_records_cancellable(
                        &token,
                        &object,
                        RecordPageArgs {
                            filter: filter.clone(),
                            order_by: order_by.clone(),
                            depth,
                            ..Default::default()
                        },
                        &cancellation,
                    );
                    let count_request =
                        load_record_total_count(&token, &object, filter.clone(), &cancellation);
                    let (response, total_count) = try_join!(page_request, count_request)?;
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
                let object_total = if page.records.is_empty() {
                    load_record_total_count(&token, &object, None, &cancellation).await?
                } else {
                    page.total_count
                };
                Ok::<_, String>((
                    object,
                    record_metadata.view_metadata,
                    page,
                    object_total,
                    order_by,
                    fields,
                    field_widths,
                    field_aggregates,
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
                    object_total,
                    order_by,
                    fields,
                    field_widths,
                    field_aggregates,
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
                    object_total_count.set(object_total);
                    records.set(page.records);
                    cursor.set(page.cursor);
                    kanban_group_pages.set(page.group_pages);
                    kanban_more_group.set(None);
                    kanban_group_counts.set(group_counts);
                    kanban_relation_group_labels.set(relation_group_labels);
                    create_fields.set(editable_fields(&object).into_iter().cloned().collect());
                    label_field_id.set(
                        object
                            .label_identifier_field()
                            .map(|field| field.id.clone()),
                    );
                    columns.set(fields);
                    column_widths.set(field_widths);
                    column_aggregates.set(field_aggregates);
                    metadata.set(Some(RecordMetadata {
                        objects: vec![object],
                        view_metadata,
                    }));
                    loading.set(false);
                }
                Err(message) => {
                    error.set(Some(message));
                    load_failed.set(true);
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
                        if front_core::metadata_store::metadata_event_action(
                            callback_metadata_hash.get_untracked().as_deref(),
                            event.updated_collection_hash.as_deref(),
                        ) == front_core::metadata_store::MetadataEventAction::Skip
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
        if loading.get() || appending.get() {
            return;
        }
        let depth = usize::from(columns.get_untracked().iter().any(|field| {
            field
                .relation
                .as_ref()
                .is_some_and(|relation| relation.relation_type == "MANY_TO_ONE")
        }));
        let generation = load_generation.get_untracked();
        appending.set(true);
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
                    appending.set(false);
                }
                Err(message) => {
                    error.set(Some(message));
                    appending.set(false);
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
                .any(field_has_many_to_one_relation)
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
        create_draft.set(default_create_draft(&object));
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

    let add_new = UnsyncCallback::new(move |_: ()| open_create());

    let submit_create = Callback::new(move |_: ()| {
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
                    unattached_files.set(Vec::new());
                    revision.update(|revision| *revision += 1);
                    if create_another.get_untracked() {
                        create_draft.set(default_create_draft(&object));
                    } else {
                        show_create.set(false);
                        show_create_options.set(false);
                        create_draft.set(Map::new());
                        relation_options.set(HashMap::new());
                    }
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
    });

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
    let focused_row = RwSignal::new(None::<usize>);
    let table_state = RecordTableState {
        columns,
        can_merge,
        selected_records,
        label_field_id,
        focused_row,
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
    let selection_gate_access = access.clone();
    let selection_merge_gate_signal = Memo::new(move |_| {
        let selected = selected_records.get();
        let Some(object) = merge_object.get() else {
            return MergeGate::Allowed;
        };
        // Silent unless the object grant is good and there is a real multi-selection: an object that
        // does not support merge, or a single row, is the toolbar's concern, not a record-level alert.
        if selection_permissions_loading.get()
            || selected.len() < 2
            || !object_allows_merge(&selection_gate_access.permissions.get(), &object)
        {
            return MergeGate::Allowed;
        }
        selection_merge_gate(&selection_gate_access.permissions.get(), &object, &selected)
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
    let shortcuts_open = RwSignal::new(false);
    #[cfg(target_arch = "wasm32")]
    // Measured on the reference: the dialog opens with Shift+? and Cmd+? only — Shift+/
    // (the unshifted same-key alias) opened nothing (`/objects/people`, capture
    // parity/frontui/hotkeys/reference-dialog.json, openedBy="shift+?").
    crate::hotkeys::install_shortcut_trigger(shortcuts_open, help_trigger_chord());
    let row_singular = move || {
        let plural = plural();
        metadata
            .get_untracked()
            .and_then(|metadata| {
                metadata
                    .objects
                    .into_iter()
                    .find(|object| object.name_plural == plural)
            })
            .map(|object| object.name_singular)
            .unwrap_or_default()
    };
    // Measured two-sided on /objects/people (parity/frontui/cc4-9/paird-{port,reference}.json): a record
    // click keeps the reference's list route mounted and writes the record's own show route into the
    // query (`?panel=%2Fobject%2Fperson%2F<id>`). The port used to navigate the whole page away.
    let on_row_panel = UnsyncCallback::new(move |path: String| {
        let list_plural = params.get().get("plural").unwrap_or_default();
        let target = record_panel_target(&list_plural, &path);
        navigate.with_value(|navigate| navigate(&target, Default::default()));
    });
    let on_reset_selection = UnsyncCallback::new(move |_: ()| {
        if selected_records.get_untracked().is_empty() {
            return;
        }
        refresh_selection.with_value(|refresh| refresh(Vec::new()));
    });
    let on_select_range = UnsyncCallback::new(move |to_index: usize| {
        let visible = records.get_untracked();
        let selected = selected_records.get_untracked();
        let selected_ids: HashSet<&str> = selected
            .iter()
            .filter_map(|record| record["id"].as_str())
            .collect();
        let anchor = visible
            .iter()
            .enumerate()
            .find(|(_, record)| {
                record["id"]
                    .as_str()
                    .is_some_and(|id| selected_ids.contains(id))
            })
            .map(|(index, _)| index);
        let Some(anchor) = anchor else {
            let Some(record) = visible.get(to_index).cloned() else {
                return;
            };
            if selected.len() < MAX_MERGE_RECORDS {
                let mut next = selected.clone();
                next.push(record);
                refresh_selection.with_value(|refresh| refresh(next));
            }
            return;
        };
        let (lo, hi) = if anchor <= to_index {
            (anchor, to_index)
        } else {
            (to_index, anchor)
        };
        let mut next = selected.clone();
        let next_ids: HashSet<String> = next
            .iter()
            .filter_map(|record| record["id"].as_str().map(str::to_string))
            .collect();
        for record in visible.iter().take(hi + 1).skip(lo) {
            if next.len() >= MAX_MERGE_RECORDS {
                break;
            }
            let Some(id) = record["id"].as_str() else {
                continue;
            };
            if next_ids.contains(id) {
                continue;
            }
            next.push(record.clone());
        }
        refresh_selection.with_value(|refresh| refresh(next));
    });
    let grid_select = StoredValue::new_local(HotkeySpec::parse("x"));
    let grid_select_range = StoredValue::new_local(HotkeySpec::parse("shift+x"));
    let grid_select_all = StoredValue::new_local(HotkeySpec::parse("ctrl+a, meta+a"));
    let grid_escape = StoredValue::new_local(HotkeySpec::parse("Escape"));
    // The reference's record-index hook registers the "up" leg as [ArrowUp, "Shift+Enter", "k"]
    // and the "down" leg as [ArrowDown, "j"] (useCombinedFindManyRecords chunk, keys arrays at
    // offsets 361636 / 361752), so the shifted chord belongs to navigation, not to activation.
    let grid_row_up = StoredValue::new_local(grid_row_up_chord());
    let grid_row_down = StoredValue::new_local(HotkeySpec::parse("ArrowDown, j"));
    let create_submit = StoredValue::new_local(HotkeySpec::parse("ctrl+Enter, meta+Enter"));
    let grid_hotkeys = StoredValue::new_local(Closure::<dyn FnMut(&web_sys::KeyboardEvent)>::new(
        move |event: &web_sys::KeyboardEvent| {
            if has_open_overlay() || is_editable_event_target(event) {
                return;
            }
            if params.get_untracked().get("id").is_some() {
                return;
            }
            let visible = records.get_untracked();
            if visible.is_empty() {
                return;
            }
            let target_index = event
                .target()
                .and_then(|target| target.dyn_into::<web_sys::Element>().ok())
                .and_then(|element| element.closest(".record-table-row").ok().flatten())
                .and_then(|row| row.get_attribute("data-row-index"))
                .and_then(|value| value.parse::<usize>().ok());
            let current = focused_row.get_untracked().or(target_index);
            if grid_row_up.with_value(|spec| spec.matches_event(event)) {
                event.prevent_default();
                let next = current.map_or(0, |index| index.saturating_sub(1));
                focused_row.set(Some(next));
                focus_row_at(next);
                return;
            }
            if grid_row_down.with_value(|spec| spec.matches_event(event)) {
                event.prevent_default();
                let next = current.map_or(0, |index| (index + 1).min(visible.len() - 1));
                focused_row.set(Some(next));
                focus_row_at(next);
                return;
            }
            if grid_escape.with_value(|spec| spec.matches_event(event)) {
                event.prevent_default();
                focused_row.set(None);
                if let Some(active) = web_sys::window()
                    .and_then(|window| window.document())
                    .and_then(|document| document.active_element())
                    .and_then(|active| active.dyn_into::<web_sys::HtmlElement>().ok())
                {
                    if active.closest(".record-table-row").ok().flatten().is_some() {
                        let _ = active.blur();
                    }
                }
                on_reset_selection.run(());
                return;
            }
            // Select-all has no row subject, so it answers before the chord family that needs one: the
            // reference's grid answers Ctrl/Cmd+A from the document, with no row focused.
            if grid_select_all.with_value(|spec| spec.matches_event(event)) {
                event.prevent_default();
                on_select_all.run(!all_visible_selected.get_untracked());
                return;
            }
            let Some(active_index) = current else {
                return;
            };
            let Some(record) = visible.get(active_index) else {
                return;
            };
            if grid_select.with_value(|spec| spec.matches_event(event)) {
                event.prevent_default();
                let id = record["id"].as_str().unwrap_or_default();
                let selected = table_state
                    .selected_records
                    .get_untracked()
                    .iter()
                    .any(|item| item["id"].as_str() == Some(id));
                on_row_toggle.run((record.clone(), !selected));
            } else if grid_select_range.with_value(|spec| spec.matches_event(event)) {
                event.prevent_default();
                on_select_range.run(active_index);
            }
        },
    ));
    if let Some(window) = web_sys::window() {
        grid_hotkeys.with_value(|callback| {
            let _ = window
                .add_event_listener_with_callback("keydown", callback.as_ref().unchecked_ref());
        });
    }
    on_cleanup(move || {
        if let Some(window) = web_sys::window() {
            grid_hotkeys.with_value(|callback| {
                let _ = window.remove_event_listener_with_callback(
                    "keydown",
                    callback.as_ref().unchecked_ref(),
                );
            });
        }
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
    let label_metadata = Signal::derive(move || metadata.get());
    let create_label = Signal::derive(move || {
        format!(
            "Create {}",
            capitalize_first(&first_object_label(label_metadata, "record"))
        )
    });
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
        object_glyph_view(
            metadata
                .get()
                .and_then(|metadata| metadata.objects.first().cloned()),
            IconStroke::Md,
            20,
        )
    };
    let create_header_icon = move || -> AnyView {
        object_glyph_view(
            metadata
                .get()
                .and_then(|metadata| metadata.objects.first().cloned()),
            IconStroke::Sm,
            16,
        )
    };
    let rows = move || {
        records.with(|records| virtual_rows(records, scroll_top.get(), viewport_height.get()))
    };
    let table_style = move || {
        let widths = column_widths.get();
        let field_width_vars = columns
            .get()
            .iter()
            .zip(widths.iter())
            .map(|(field, width)| format!("--record-field-width-{}: {width}px;", field.name))
            .collect::<Vec<_>>()
            .join(" ");
        let tracks = widths
            .iter()
            .map(|width| format!("{width}px"))
            .collect::<Vec<_>>()
            .join(" ");
        let rest = widths
            .iter()
            .skip(1)
            .map(|width| format!("{width}px"))
            .collect::<Vec<_>>()
            .join(" ");
        let rest_sum: usize = widths.iter().skip(1).sum();
        let total: usize = widths.iter().sum();
        let first = widths.first().copied().unwrap_or_default();
        format!(
            "--record-columns: 12px 28px {tracks} 32px minmax(0, 1fr); \
             --record-field-tracks: {tracks}; \
             --record-add-new-width: {first}px; \
             --record-min-width: {}px; \
             --record-field-widths-rest: {rest}; \
             --record-fields-sum: {rest_sum}px; {field_width_vars}",
            total + 72 + widths.len()
        )
    };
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
            .unwrap_or_else(|| format!("All {}", title()))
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
    let column_drag_head = NodeRef::<leptos::html::Div>::new();
    let column_drag_state = ColumnDragState {
        head: column_drag_head,
        columns,
        pending: RwSignal::new(None::<PendingColumnDrag>),
        drag: RwSignal::new(None::<ColumnDrag>),
        clone_slot: RwSignal::new(None::<(usize, FieldMetadata)>),
        announcement: RwSignal::new(None::<String>),
        suppress_click: RwSignal::new(false),
        on_commit: Callback::new(move |(source, seam): (usize, usize)| {
            let ordered = columns.get_untracked();
            let Some(moved) = ordered.get(source) else {
                return;
            };
            let destination = column_drag_destination(seam, source - 1) + 1;
            let Some(target) = ordered.get(destination) else {
                return;
            };
            if destination == source {
                return;
            }
            let moved_id = moved.id.clone();
            let target_id = target.id.clone();
            let mut widths = column_widths.get_untracked();
            let mut aggregates = column_aggregates.get_untracked();
            columns.update(|columns| {
                let moved = columns.remove(source);
                columns.insert(destination, moved);
            });
            if widths.len() == ordered.len() {
                let width = widths.remove(source);
                widths.insert(destination, width);
                column_widths.set(widths);
            }
            if aggregates.len() == ordered.len() {
                let operation = aggregates.remove(source);
                aggregates.insert(destination, operation);
                column_aggregates.set(aggregates);
            }
            if !can_persist_view_changes.get_untracked() {
                return;
            }
            let Some(token) = auth.token.get_untracked() else {
                return;
            };
            let Some(record_metadata) = metadata.get_untracked() else {
                return;
            };
            let view_id = selected_view_id.get_untracked().or_else(|| {
                record_metadata.objects.first().and_then(|object| {
                    preferred_view(&record_metadata, object, None, None).map(|view| view.id.clone())
                })
            });
            let Some(view_id) = view_id else {
                return;
            };
            let view_metadata = record_metadata.view_metadata.clone();
            let fields = view_field_positions(&view_id, &view_metadata);
            let Some(moved_view_field_id) = view_field_id_for(&view_id, &moved_id, &view_metadata)
            else {
                return;
            };
            let Some(target_view_field_id) =
                view_field_id_for(&view_id, &target_id, &view_metadata)
            else {
                return;
            };
            let Some(position) =
                dragged_view_field_position(&fields, &moved_view_field_id, &target_view_field_id)
            else {
                return;
            };
            let cache = metadata_cache_for_drag.clone();
            error.set(None);
            leptos::task::spawn_local(async move {
                match set_view_field_position(&token, &moved_view_field_id, position).await {
                    Ok(()) => {
                        cache.invalidate();
                        revision.update(|revision| *revision += 1);
                    }
                    Err(message) => error.set(Some(message)),
                }
            });
        }),
    };
    install_column_drag_listeners(column_drag_state);
    Effect::new(move |_| {
        let _ = columns.get();
        if column_drag_state.drag.get().is_some() {
            column_drag_state.layout_seams();
        }
    });
    let row_sort_count = Signal::derive(move || {
        let view_sorts = selected_view_id.get().map_or(0, |view_id| {
            metadata.get().map_or(0, |record_metadata| {
                record_metadata.view_metadata.sorts_for_view(&view_id).len()
            })
        });
        if sort.get().is_some() {
            view_sorts + 1
        } else {
            view_sorts
        }
    });
    let row_drag_body = NodeRef::<leptos::html::Div>::new();
    let row_drag_state = RowDragState {
        body: row_drag_body,
        pending: RwSignal::new(None::<PendingRowDrag>),
        drag: RwSignal::new(None::<RowDrag>),
        suppress_click: RwSignal::new(false),
        on_commit: Callback::new(move |(source, seam): (usize, usize)| {
            let current = records.get_untracked();
            let Some(dragged_id) = current
                .get(source)
                .and_then(|record| record["id"].as_str())
                .map(str::to_string)
            else {
                return;
            };
            let Some(drop) =
                record_row_drop(&current, &dragged_id, seam, row_sort_count.get_untracked())
            else {
                return;
            };
            let Some(mut reordered) = reorder_records(&current, drop.source, drop.destination)
            else {
                return;
            };
            if let Some(moved) = reordered
                .get_mut(drop.destination)
                .and_then(Value::as_object_mut)
            {
                moved.insert(String::from("position"), Value::from(drop.position));
            }
            let previous = current;
            records.set(reordered);
            let Some(token) = auth.token.get_untracked() else {
                return;
            };
            let plural = params.get_untracked().get("plural").unwrap_or_default();
            let Some(record_metadata) = metadata.get_untracked() else {
                return;
            };
            let Some(object) = record_metadata
                .objects
                .into_iter()
                .find(|item| item.name_plural == plural)
            else {
                return;
            };
            let position = drop.position;
            error.set(None);
            leptos::task::spawn_local(async move {
                let data = serde_json::json!({ "position": position });
                if update_record(&token, &object, &dragged_id, data)
                    .await
                    .is_err()
                {
                    records.set(previous);
                }
            });
        }),
    };
    install_row_drag_listeners(row_drag_state);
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
        if field_id == CREATE_RECORD_MENU_VALUE {
            open_create();
            return;
        }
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
    let add_filter_rule = Callback::new(move |_: ()| {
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
    });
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
    let apply_filters = Callback::new({
        let auth = auth.clone();
        move |_: ()| {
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
        }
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
                    label_field_id.set(
                        object
                            .label_identifier_field()
                            .map(|field| field.id.clone()),
                    );
                    let fields = fields_for_view(object, &metadata.view_metadata, &view.id)
                        .into_iter()
                        .cloned()
                        .collect::<Vec<_>>();
                    let view_columns =
                        table_fields(object, &metadata.view_metadata, Some(&view.id));
                    let widths = view_columns
                        .iter()
                        .map(|column| (column.field.id.clone(), column.width))
                        .collect::<HashMap<_, _>>();
                    let operations = view_columns
                        .iter()
                        .filter_map(|column| {
                            column
                                .aggregate_operation
                                .as_ref()
                                .map(|operation| (column.field.id.clone(), operation.clone()))
                        })
                        .collect::<HashMap<_, _>>();
                    column_widths.set(
                        fields
                            .iter()
                            .map(|field| {
                                widths
                                    .get(&field.id)
                                    .copied()
                                    .unwrap_or(DEFAULT_RECORD_COLUMN_WIDTH)
                            })
                            .collect(),
                    );
                    column_aggregates.set(
                        fields
                            .iter()
                            .map(|field| operations.get(&field.id).cloned())
                            .collect(),
                    );
                    columns.set(fields);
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

    let go_to_settings = Callback::new(move |_: ()| {
        navigate.with_value(|navigate| navigate("/settings/objects", Default::default()));
    });
    let remove_deleted_filter = Callback::new(move |_: ()| {
        let object = metadata
            .get()
            .and_then(|metadata| metadata.objects.first().cloned());
        filter_rules.update(|rules| {
            if let Some(object) = &object {
                rules.retain(|rule| !is_soft_delete_rule(object, rule));
            }
        });
        applied_filters.update(|rules| {
            if let Some(object) = &object {
                rules.retain(|rule| !is_soft_delete_rule(object, rule));
            }
        });
        revision.update(|revision| *revision += 1);
    });
    let add_record_from_empty_state = Callback::new(move |_: ()| {
        open_create();
    });
    let grid_empty_state = move || {
        let object = metadata
            .get()
            .and_then(|metadata| metadata.objects.first().cloned());
        let view_metadata = metadata
            .get()
            .map(|metadata| metadata.view_metadata.clone())
            .unwrap_or_default();
        let view_id = selected_view_id.get();
        let rules = applied_filters.get();
        let permissions = access.permissions.get();
        let (label_singular, label_plural, object_name_singular, is_remote, can_create) =
            match &object {
                Some(object) => {
                    let permissions_loaded = auth.user.get().is_some();
                    let can_create =
                        !permissions_loaded || permissions.allows_create_object_records(&object.id);
                    let label_singular = if object.label_singular.is_empty() {
                        label_name()
                    } else {
                        object.label_singular.clone()
                    };
                    let label_plural = if object.label_plural.is_empty() {
                        title()
                    } else {
                        object.label_plural.clone()
                    };
                    (
                        label_singular,
                        label_plural,
                        object.name_singular.clone(),
                        object.is_remote,
                        can_create,
                    )
                }
                None => (title(), title(), String::new(), false, true),
            };
        let can_add_record =
            can_create && object.as_ref().is_some_and(|object| object.is_ui_creatable);
        let is_soft_delete_active = object.as_ref().is_some_and(|object| {
            view_has_soft_delete_filter(object, &view_metadata, view_id.as_deref())
        }) || object
            .as_ref()
            .is_some_and(|object| rules_have_soft_delete_filter(object, &rules));
        resolve_grid_empty_state(&GridEmptyStateInput {
            load_failed: load_failed.get(),
            can_create,
            can_add_record,
            is_remote,
            is_soft_delete_active,
            total_count: object_total_count.get(),
            object_name_singular,
            label_singular,
            label_plural,
        })
    };

    let apply_sort = Callback::new(move |(field, direction): (FieldMetadata, &'static str)| {
        let descending = direction == SORT_DIRECTION_DESC;
        let label_field_id = metadata.get_untracked().and_then(|record_metadata| {
            record_metadata
                .objects
                .first()
                .and_then(|object| object.label_identifier_field())
                .map(|label| label.id.clone())
        });
        if field.name == CREATED_AT_FIELD_NAME {
            sort.set(Some(if descending {
                RecordSort::Newest
            } else {
                RecordSort::Oldest
            }));
        } else if label_field_id.as_deref() == Some(field.id.as_str()) {
            sort.set(Some(if descending {
                RecordSort::NameDesc
            } else {
                RecordSort::NameAsc
            }));
        }
        let Some(token) = auth.token.get_untracked() else {
            return;
        };
        let Some(record_metadata) = metadata.get_untracked() else {
            return;
        };
        let Some(view_id) = selected_view_id.get_untracked() else {
            return;
        };
        let field_metadata_id = field.id.clone();
        let view_metadata = record_metadata.view_metadata.clone();
        let cache = metadata_cache_for_sort.get_value();
        error.set(None);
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
    });
    let column_menu = ColumnMenuState {
        open: RwSignal::new(None::<String>),
        columns,
        on_filter: Callback::new(move |field: FieldMetadata| {
            let operator = FilterOperator::allowed_for(&field)
                .first()
                .copied()
                .unwrap_or(FilterOperator::Eq);
            filter_rules.update(|rules| {
                if !rules.iter().any(|rule| rule.field == field.name) {
                    rules.push(FilterRule {
                        field: field.name.clone(),
                        operator,
                        value: String::new(),
                    });
                }
            });
            show_filters.set(true);
        }),
        on_sort: Callback::new(move |field: FieldMetadata| {
            let Some(record_metadata) = metadata.get_untracked() else {
                return;
            };
            let Some(view_id) = selected_view_id.get_untracked() else {
                return;
            };
            let direction = if record_metadata
                .view_metadata
                .sorts_for_view(&view_id)
                .into_iter()
                .any(|held| held.field_metadata_id == field.id && held.direction == "DESC")
            {
                SORT_DIRECTION_ASC
            } else {
                SORT_DIRECTION_DESC
            };
            apply_sort.run((field, direction));
        }),
        on_hide: Callback::new(move |field_id: String| {
            toggle_column.run(field_id);
        }),
        on_move: Callback::new(move |(index, delta): (usize, i32)| {
            let seam = if delta > 0 {
                index + 1
            } else {
                index.saturating_sub(2)
            };
            column_drag_state.on_commit.run((index, seam));
        }),
    };
    let add_column_open = RwSignal::new(false);
    let add_column = AddColumnState {
        open: add_column_open,
        query: RwSignal::new(String::new()),
        focused: RwSignal::new(0),
        options: Memo::new(move |_| {
            let shown = columns
                .get()
                .into_iter()
                .map(|field| field.id)
                .collect::<HashSet<_>>();
            metadata
                .get()
                .and_then(|metadata| metadata.objects.first().cloned())
                .map(|object| {
                    object
                        .fields_list
                        .into_iter()
                        .filter(|field| is_field_supported(field) && !shown.contains(&field.id))
                        .collect::<Vec<_>>()
                })
                .unwrap_or_default()
        }),
        on_add: Callback::new(move |field_id: String| {
            add_column_open.set(false);
            toggle_column.run(field_id);
        }),
        on_customize: go_to_settings,
    };
    let sort_direction = RwSignal::new(SORT_DIRECTION_ASC);
    let sort_direction_open = RwSignal::new(false);
    let sort_query = RwSignal::new(String::new());
    let sort_picker = SortPickerState {
        open: show_sorts,
        query: sort_query,
        direction: sort_direction,
        direction_open: sort_direction_open,
        visible: Memo::new(move |_| {
            columns
                .get()
                .into_iter()
                .filter(field_is_sortable)
                .collect::<Vec<_>>()
        }),
        hidden: Memo::new(move |_| {
            let shown = columns
                .get()
                .into_iter()
                .map(|field| field.id)
                .collect::<HashSet<_>>();
            let mut hidden = metadata
                .get()
                .and_then(|metadata| metadata.objects.first().cloned())
                .map(|object| {
                    object
                        .fields_list
                        .into_iter()
                        .filter(|field| field_is_sortable(field) && !shown.contains(&field.id))
                        .collect::<Vec<_>>()
                })
                .unwrap_or_default();
            hidden.sort_by(|left, right| {
                field_label(left)
                    .to_lowercase()
                    .cmp(&field_label(right).to_lowercase())
            });
            hidden
        }),
        on_pick: Callback::new(move |(field_id, direction): (String, &'static str)| {
            show_sorts.set(false);
            let Some(object) = metadata
                .get_untracked()
                .and_then(|record_metadata| record_metadata.objects.first().cloned())
            else {
                return;
            };
            let Some(field) = object
                .fields_list
                .iter()
                .find(|field| field.id == field_id)
                .cloned()
            else {
                return;
            };
            apply_sort.run((field, direction));
        }),
    };
    let filter_panel = FilterPanelState {
        open: show_filters,
        search,
        rules: filter_rules,
        fields: filterable_fields,
        label: Callback::new(move |_: ()| label_name()),
        on_apply: apply_filters,
        on_add_rule: add_filter_rule,
        on_change_rule: update_filter_rule,
        on_remove_rule: remove_filter_rule,
    };

    view! {
        <div class="record-index">
            <crate::hotkeys::KeyboardShortcutsDialog
                open=shortcuts_open
                on_open_change=Callback::new(move |next: bool| shortcuts_open.set(next))
            />
            {move || metadata.get().and_then(|metadata| metadata.objects.first().map(|object| {
                let label = object.label_plural.clone();
                let view_label = selected_view_label;
                view! { <PageTitle title=move || record_index_document_title(&view_label.get(), &label) /> }
            }))}
            <header class="record-index-header">
                {move || {
                    let command_menu_open = expect_context::<RwSignal<bool>>();
                    record_index_title(
                        icon(),
                        title(),
                        UnsyncCallback::new(move |_: ()| command_menu_open.set(true)),
                    )
                }}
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
                    {move || selection_merge_gate_signal.get().is_denied().then(|| view! { <div class="record-error" role="alert">{merge_gate_message(MergeGate::Denied)}</div> })}
                    {move || selection_merge_gate_signal.get().is_unavailable().then(|| view! { <div class="record-error" role="alert">{merge_gate_message(MergeGate::Unavailable)}</div> })}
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
            <div class="record-index-toolbar">
                <div class="view-picker">
                    <button node_ref=view_trigger_ref class="view-picker-trigger" aria-expanded=move || if show_views.get() { "true" } else { "false" } on:click=move |_| show_views.set(!show_views.get())>
                    {move || view_type_icon(view_type.get())}
                    <span class="view-picker-name"><span>{move || selected_view_label.get()}</span></span>
                    <span class="view-picker-count">
                        {move || view_picker_count_label(total_count.get())}
                        <IconChevronDown size=14 color=GRAY8 />
                    </span>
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
                <div class="record-index-toolbar-actions">
                    <Popover
                        class="record-filter-popover"
                        kind=PopoverKind::Picker
                        placement=PopoverPlacement::BottomEnd
                        open=move || show_filters.get()
                        on_open_change=Callback::new(move |next: bool| show_filters.set(next))
                        trigger=view! { <span class="record-index-toolbar-button-label">"Filter"</span> }.into_any()
                        content=ChildrenFn::to_children(move || record_filter_panel(filter_panel.clone()))
                    />
                    <Popover
                        class="record-sort-popover"
                        kind=PopoverKind::Picker
                        placement=PopoverPlacement::BottomEnd
                        open=move || show_sorts.get()
                        on_open_change=Callback::new(move |next: bool| {
                            sort_direction.set(SORT_DIRECTION_ASC);
                            sort_direction_open.set(false);
                            if !next {
                                sort_query.set(String::new());
                            }
                            show_sorts.set(next);
                        })
                        trigger=record_sort_trigger()
                        content=ChildrenFn::to_children(move || record_sort_picker(sort_picker))
                    />
                    <div class="record-index-toolbar-action">
                        <button node_ref=columns_trigger_ref class="record-index-toolbar-button" type="button" aria-expanded=move || if show_columns.get() { "true" } else { "false" } disabled=move || saving_columns.get() on:click=move |_| show_columns.set(!show_columns.get())>
                            <span class="record-index-toolbar-button-label">"Options"</span>
                        </button>
                    </div>
                    <For
                        each=move || [column_choices.get()]
                        key=|choices| format!("{choices:?}")
                        let(_)
                    >
                        <Menu
                            open=show_columns
                            trigger_ref=columns_trigger_ref
                            aria_label="Options"
                            on_close=move |_| show_columns.set(false)
                            on_select=toggle_column
                            items={
                                let mut items = vec![MenuItemDef::with_value(
                                    &create_label.get(),
                                    CREATE_RECORD_MENU_VALUE,
                                )];
                                items.extend(
                                    column_choices
                                        .get()
                                        .into_iter()
                                        .map(|(id, label, is_visible)| MenuItemDef {
                                            selected: is_visible,
                                            ..MenuItemDef::with_value(&label, &id)
                                        })
                                        .collect::<Vec<_>>(),
                                );
                                items
                            }
                        />
                    </For>
                </div>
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
                fallback=move || {
                    if loading.get() {
                        if table_state.columns.get().is_empty() {
                            return view! { <div class="record-loading" /> }.into_any();
                        }
                        return view! {
                            <div class="record-loading record-table-skeleton-host">
                                <div class="record-table record-table-skeleton" aria-busy="true" style=table_style>
                                    {record_table_head(table_state, all_visible_selected, on_select_all, column_drag_state, column_menu, add_column)}
                                    <div class="record-table-body record-table-skeleton-body"
                                        style=format!("height: {}px", RECORD_TABLE_SKELETON_ROW_COUNT * ROW_HEIGHT)>
                                        {move || (0..RECORD_TABLE_SKELETON_ROW_COUNT)
                                            .map(|index| record_table_skeleton_row(table_state, index))
                                            .collect_view()}
                                    </div>
                                </div>
                            </div>
                        }
                        .into_any();
                    }
                    record_grid_empty_body(
                        view_type.get(),
                        table_state,
                        all_visible_selected,
                        on_select_all,
                        column_drag_state,
                        column_menu,
                        add_column,
                        grid_empty_state(),
                        GridEmptyStateActions {
                            add_record: add_record_from_empty_state,
                            go_to_settings,
                            remove_deleted_filter,
                        },
                    )
                    .into_any()                }
            >
                <Show when=move || view_type.get() == RecordViewType::Table fallback=alternate>
                <div class="record-table" style=table_style>
                    {move || record_table_head(table_state, all_visible_selected, on_select_all, column_drag_state, column_menu, add_column)}
                    <div class="record-table-body"
                        node_ref=row_drag_body
                        style=move || format!(
                            "height: {}px",
                            records.with(|records| records.len()) * ROW_HEIGHT
                                + ADD_NEW_ROW_HEIGHT
                        )
                        on:scroll=move |event| {
                            let Some(target) = event.target().and_then(|target| target.dyn_into::<web_sys::Element>().ok()) else {
                                return;
                            };
                            scroll_top.set(target.scroll_top() as usize);
                            viewport_height.set(target.client_height() as usize);
                            if target.scroll_top() + target.client_height() >= target.scroll_height() - 600 {
                                load_more_scroll();
                            }
                        }
                        >
                        <For each=rows key=|(index, _)| *index let((index, record))>
                            {
                                record_table_row(index, record, row_singular(), table_state, row_drag_state, on_row_panel, on_row_panel, on_row_toggle, false)
                            }
                        </For>
                        {move || {
                            let Some(drag) = row_drag_state.drag.get() else {
                                return view! { <span /> }.into_any();
                            };
                            let Some(record) = records.get().get(drag.source).cloned() else {
                                return view! { <span /> }.into_any();
                            };
                            record_table_row(drag.source, record, row_singular(), table_state, row_drag_state, on_row_panel, on_row_panel, on_row_toggle, true)
                        }}
                        {record_table_add_new_row(add_new)}
                    </div>
                    {record_table_aggregates(AggregateFooterState {
                        columns,
                        operations: column_aggregates,
                        records,
                        total_count,
                    })}
                    <div class="record-table-tail-band"></div>
                </div>
                <Show when=move || shows_record_table_footer(records.with(|records| records.len()), total_count.get()) fallback=|| view! { <span /> }>
                    <div class="record-pagination">
                        <span>{move || {
                            let summary = format!(
                                "Showing {} of {}",
                                records.with(|records| records.len()),
                                total_count.get()
                            );
                            let selected = table_state.selected_records.get_untracked().len();
                            if selected == 0 {
                                summary
                            } else {
                                format!("{summary} · {selected} selected")
                            }
                        }}</span>
                        <button class="t-button" data-variant="outline" data-color="neutral" data-size="md"
                            disabled=move || loading.get() || appending.get() || cursor.get().is_none() on:click=move |_| load_more()>
                            {move || if appending.get() { "Loading..." } else { "Load more" }}
                        </button>
                    </div>
                </Show>
                </Show>
            </Show>
            <Modal
                title=move || create_label.get()
                class="record-create-panel"
                backdrop=false
                open=show_create
                on_open_change=move |next| {
                    if next || pending_uploads.get_untracked() == 0 {
                        show_create.set(next);
                        if !next {
                            show_create_options.set(false);
                        }
                    }
                }
            >
                <div class="record-create-shell">
                    <div class="record-create-header-shell">
                        <div class="record-create-header">
                            <div class="record-create-title-block">
                                <div class="record-create-title-inner">
                                    <div class="record-create-title-content">
                                        <div class="record-create-title-label">
                                            <div class="record-create-title-identity">
                                                <div class="record-create-icon-chip">{create_header_icon()}</div>
                                                <div class="record-create-title-text">
                                                    <h3 class="record-create-title-heading">
                                                        <div class="record-create-title">{move || create_label.get()}</div>
                                                    </h3>
                                                </div>
                                            </div>
                                        </div>
                                    </div>
                                </div>
                            </div>
                            <div class="record-create-header-actions">
                                <button
                                    type="button"
                                    class="t-button"
                                    data-variant="outline"
                                    data-color="neutral"
                                    data-size="sm"
                                    data-icon-size="sm"
                                    data-shape="square"
                                    aria-label="Close side panel"
                                    on:click=move |_| show_create.set(false)
                                >
                                    <span class="t-button-content">
                                        <span class="t-button-icon" aria-hidden="true">
                                            <span class="record-create-button-icon"><IconX size=16 /></span>
                                        </span>
                                    </span>
                                </button>
                            </div>
                        </div>
                    </div>
                    <div class="record-create-content" tabindex="-1">
                        <div class="record-create-scroll">
                            <form id="record-create-form" class="record-create-form" on:submit=move |event| {
                                event.prevent_default();
                                submit_create.run(());
                            } on:keydown=move |event| {
                                if create_submit.with_value(|spec| spec.matches_event(&event)) {
                                    event.prevent_default();
                                    submit_create.run(());
                                }
                            }>
                                <div class="record-create-fields">
                                    <For each=move || create_fields.get() key=|field| if field.id.is_empty() { field.name.clone() } else { field.id.clone() } let(field)>
                                        <RecordFieldEditor field=field draft=create_draft relation_options=relation_options.get() pending_uploads=pending_uploads unattached_files=unattached_files />
                                    </For>
                                </div>
                                {move || create_error.get().map(|message| view! { <div class="record-error" role="alert">{message}</div> })}
                            </form>
                            <div class="record-create-footer">
                                <div class="record-create-actions">
                                    <button
                                        node_ref=create_options_trigger_ref
                                        type="button"
                                        class="t-button"
                                        data-variant="outline"
                                        data-color="neutral"
                                        data-size="sm"
                                        data-icon-size="sm"
                                        data-shape="square"
                                        aria-label="Options"
                                        aria-haspopup="menu"
                                        aria-expanded=move || if show_create_options.get() { "true" } else { "false" }
                                        on:click=move |_| show_create_options.set(!show_create_options.get())
                                    >
                                        <span class="t-button-content">
                                            <span class="t-button-icon" aria-hidden="true">
                                                <span class="record-create-button-icon"><IconDotsVertical size=16 /></span>
                                            </span>
                                        </span>
                                    </button>
                                    <For each=move || [create_another.get()] key=|enabled| *enabled let(enabled)>
                                        <Menu
                                            open=show_create_options
                                            trigger_ref=create_options_trigger_ref
                                            placement=MenuPlacement::TopEnd
                                            aria_label="Options"
                                            on_close=move |_| show_create_options.set(false)
                                            on_select=move |value| {
                                                if value == CREATE_ANOTHER_MENU_VALUE {
                                                    create_another.set(!create_another.get_untracked());
                                                }
                                            }
                                            items={
                                                vec![
                                                    MenuItemDef {
                                                        selected: enabled,
                                                        icon: Some("plus"),
                                                        ..MenuItemDef::with_value(
                                                            "Create another",
                                                            CREATE_ANOTHER_MENU_VALUE,
                                                        )
                                                    },
                                                    MenuItemDef {
                                                        icon: Some("edit"),
                                                        ..MenuItemDef::with_value("Edit form", EDIT_FORM_MENU_VALUE)
                                                    },
                                                ]
                                            }
                                        />
                                    </For>
                                    <button
                                        type="submit"
                                        form="record-create-form"
                                        class="t-button"
                                        data-variant="solid"
                                        data-color="accent"
                                        data-size="sm"
                                        data-testid="record-creation-form-create-button"
                                        disabled=move || creating.get() || (pending_uploads.get() > 0)
                                    >
                                        <span class="t-button-content">
                                            <span class="t-button-icon" aria-hidden="true"><IconPlus size=14 /></span>
                                            <span class="t-button-label">
                                                {move || if creating.get() { "Creating..." } else if pending_uploads.get() > 0 { "Uploading..." } else { "Create" }}
                                            </span>
                                            <span class="record-create-kbd" data-variant="button" aria-hidden="true" role="img" aria-label="Command + Enter">
                                                <span class="record-create-kbd-content">{"⌘⏎"}</span>
                                            </span>
                                        </span>
                                    </button>
                                </div>
                            </div>
                        </div>
                    </div>
                </div>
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

fn first_object_label(metadata: Signal<Option<RecordMetadata>>, fallback: &str) -> String {
    metadata
        .get()
        .and_then(|metadata| {
            metadata
                .objects
                .first()
                .map(|object| object.label_singular.clone())
        })
        .filter(|label| !label.is_empty())
        .unwrap_or_else(|| fallback.to_string())
}

fn capitalize_first(label: &str) -> String {
    let mut chars = label.chars();
    match chars.next() {
        Some(first) => first.to_uppercase().collect::<String>() + chars.as_str(),
        None => String::new(),
    }
}

fn object_glyph_view(
    object: Option<ObjectMetadata>,
    stroke: IconStroke,
    fallback_size: u16,
) -> AnyView {
    let Some(object) = object else {
        return view! { <IconUsers size=fallback_size /> }.into_any();
    };
    let Some(name) = object
        .icon
        .as_deref()
        .filter(|icon| !icon.is_empty())
        .or_else(|| object_icon(&object.name_singular))
    else {
        return view! { <IconBuildingSkyscraper size=fallback_size /> }.into_any();
    };
    let Some(def) = icon_def(name) else {
        return view! { <IconUsers size=fallback_size /> }.into_any();
    };
    let color = object_icon_color(&object.name_singular, None, object.is_system);
    let markup = render_icon(def, 16, stroke, &color);
    view! { <span class="record-title-icon" inner_html=markup /> }.into_any()
}

fn default_create_draft(object: &ObjectMetadata) -> Map<String, Value> {
    editable_fields(object)
        .into_iter()
        .map(|field| {
            (
                field.name.clone(),
                create_default_value(field).unwrap_or(Value::Null),
            )
        })
        .collect()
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

fn order_by(object: &ObjectMetadata, sort: Option<RecordSort>) -> Option<Value> {
    let mut entries = turn_sorts_into_order_by(
        object,
        &sort
            .map(|sort| sort.sort_fields(object))
            .unwrap_or_default(),
    );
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

    const SHIFTED: Modifiers = Modifiers {
        ctrl: false,
        meta: false,
        shift: true,
        alt: false,
    };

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

    fn rendered_text(html: &str) -> String {
        let characters: Vec<char> = html.chars().collect();
        let mut text = String::new();
        let mut index = 0;
        while index < characters.len() {
            if characters[index] != '<' {
                text.push(characters[index]);
                index += 1;
                continue;
            }
            if characters[index..].starts_with(&['<', '!', '-', '-']) {
                index = match characters[index..]
                    .iter()
                    .position(|character| *character == '>')
                {
                    Some(offset) => index + offset + 1,
                    None => characters.len(),
                };
                continue;
            }
            while index < characters.len() && characters[index] != '>' {
                index += 1;
            }
            index += 1;
        }
        text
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
        let (start, end) = virtual_range(1_000 * ROW_HEIGHT, 600, 10_000);
        assert_eq!(start, 840);
        assert_eq!(end - start, ROW_SLOT_COUNT);
    }

    #[test]
    fn record_rows_activate_with_enter_and_space_keys() {
        assert!(row_keydown_activates("Enter", Modifiers::NONE, false));
        assert!(row_keydown_activates(" ", Modifiers::NONE, false));
        assert!(!row_keydown_activates("Tab", Modifiers::NONE, false));
        assert!(!row_keydown_activates("Escape", Modifiers::NONE, false));
    }

    #[test]
    fn row_keyboard_activation_is_skipped_for_inner_controls() {
        assert!(row_keydown_activates("Enter", Modifiers::NONE, false));
        assert!(row_keydown_activates(" ", Modifiers::NONE, false));
        assert!(!row_keydown_activates("Enter", Modifiers::NONE, true));
        assert!(!row_keydown_activates(" ", Modifiers::NONE, true));
    }

    #[test]
    fn the_up_leg_carries_the_reference_alternates_and_the_down_leg_does_not() {
        // Reference registration: keys:[ArrowUp, "Shift+Enter", "k"] and keys:[ArrowDown, "j"].
        let up = grid_row_up_chord();
        assert!(up.matches("ArrowUp", Modifiers::NONE));
        assert!(up.matches("k", Modifiers::NONE));
        assert!(up.matches(
            "Enter",
            Modifiers {
                shift: true,
                ..Modifiers::NONE
            }
        ));
        assert!(!up.matches("Enter", Modifiers::NONE));
        assert!(!up.matches("ArrowDown", Modifiers::NONE));
        let down = HotkeySpec::parse("ArrowDown, j");
        assert!(down.matches("ArrowDown", Modifiers::NONE));
        assert!(down.matches("j", Modifiers::NONE));
        assert!(!down.matches("Enter", Modifiers::NONE));
    }

    #[test]
    fn a_shifted_enter_belongs_to_row_navigation_not_row_activation() {
        // The reference's record-index hook registers [ArrowUp, "Shift+Enter", "k"] as the up
        // leg and Enter alone as the activation leg, so the shifted chord must not open a record.
        assert!(!row_keydown_activates("Enter", SHIFTED, false));
        assert!(!row_keydown_activates(" ", SHIFTED, false));
        assert!(row_keydown_activates("Enter", Modifiers::NONE, false));
    }

    #[test]
    fn the_help_trigger_is_the_pair_the_reference_registers() {
        // Measured: the reference shell chunk names keys:["shift+?","meta+?"], and the live
        // dialog opened under that pair — the bare "/" key and the shifted same physical key
        // (reported as "?" with no modifier state) opened nothing
        // (parity/frontui/hotkeys/reference-dialog.json, openedBy="shift+?").
        let help = help_trigger_chord();
        let shifted = Modifiers {
            shift: true,
            ..Modifiers::NONE
        };
        let meta = Modifiers {
            meta: true,
            ..Modifiers::NONE
        };
        assert!(help.matches("?", shifted));
        assert!(help.matches("?", meta));
        assert!(!help.matches("?", Modifiers::NONE));
        assert!(!help.matches("/", shifted));
        assert!(!help.matches("/", Modifiers::NONE));
    }

    #[test]
    fn the_row_drop_seam_is_the_nearest_rows_vertical_half() {
        let rows = [(0usize, 0.0f64, 33.0), (1, 33.0, 33.0), (2, 66.0, 33.0)];

        assert_eq!(row_seam_from_rects(&rows, 10.0), Some(0));
        assert_eq!(row_seam_from_rects(&rows, 20.0), Some(1));
        assert_eq!(row_seam_from_rects(&rows, 40.0), Some(1));
        assert_eq!(row_seam_from_rects(&rows, 55.0), Some(2));
        assert_eq!(row_seam_from_rects(&rows, 200.0), Some(3));
        assert_eq!(row_seam_from_rects(&[], 10.0), None);
    }

    #[test]
    fn a_seam_below_a_neighbour_feeds_the_record_row_drop_decision() {
        let rows = vec![
            serde_json::json!({"id": "a", "position": 1}),
            serde_json::json!({"id": "b", "position": 2}),
        ];
        let rects = [(0usize, 0.0f64, 33.0), (1, 33.0, 33.0)];

        let seam = row_seam_from_rects(&rects, 55.0).expect("seam");
        assert_eq!(seam, 2);
        let drop = record_row_drop(&rows, "a", seam, 0).expect("drop");
        assert_eq!((drop.source, drop.destination), (0, 1));
    }

    fn record_positions_fixture() -> Vec<ViewFieldPosition> {
        ["1.0", "2.0", "3.0", "4.0"]
            .iter()
            .zip(["a", "b", "c", "d"])
            .map(|(position, id)| ViewFieldPosition {
                id: id.to_string(),
                position: position.parse().expect("position"),
            })
            .collect()
    }

    #[test]
    fn record_row_drag_is_enabled_only_without_active_sorts() {
        assert!(record_row_drag_enabled(0));
        assert!(!record_row_drag_enabled(1));
        assert!(!record_row_drag_enabled(2));
    }

    #[test]
    fn record_row_positions_read_id_and_position_in_view_order() {
        let records = [
            serde_json::json!({"id": "a", "position": 1}),
            serde_json::json!({"id": "b", "position": 2}),
            serde_json::json!({"id": "c"}),
        ]
        .to_vec();

        assert_eq!(
            record_row_positions(&records),
            vec![
                ViewFieldPosition {
                    id: String::from("a"),
                    position: 1.0
                },
                ViewFieldPosition {
                    id: String::from("b"),
                    position: 2.0
                },
                ViewFieldPosition {
                    id: String::from("c"),
                    position: 0.0
                },
            ]
        );
    }

    #[test]
    fn record_row_positions_skip_rows_without_an_id() {
        let records = [
            serde_json::json!({"id": "a", "position": 1}),
            serde_json::json!({"position": 2}),
        ]
        .to_vec();

        assert_eq!(
            record_row_positions(&records),
            vec![ViewFieldPosition {
                id: String::from("a"),
                position: 1.0
            }]
        );
    }

    #[test]
    fn a_record_moved_past_the_last_row_lands_after_it() {
        let rows = record_positions_fixture();

        assert_eq!(dropped_record_position(&rows, "a", 4), Some(5.0));
        assert_eq!(dropped_record_position(&rows, "a", 9), Some(5.0));
    }

    #[test]
    fn a_record_moved_to_the_first_row_lands_before_it() {
        let rows = record_positions_fixture();

        assert_eq!(dropped_record_position(&rows, "c", 0), Some(0.0));
    }

    #[test]
    fn a_record_moved_between_two_rows_lands_on_the_midpoint() {
        let rows = record_positions_fixture();

        assert_eq!(dropped_record_position(&rows, "a", 1), Some(2.5));
        assert_eq!(dropped_record_position(&rows, "d", 2), Some(2.5));
    }

    #[test]
    fn a_record_dropped_on_itself_keeps_its_position() {
        let rows = record_positions_fixture();

        assert_eq!(dropped_record_position(&rows, "b", 1), Some(2.0));
    }

    #[test]
    fn a_record_dropped_into_an_empty_view_is_not_moved() {
        assert_eq!(dropped_record_position(&[], "a", 0), None);
    }

    fn record_rows_fixture() -> Vec<Value> {
        [
            serde_json::json!({"id": "a", "position": 1}),
            serde_json::json!({"id": "b", "position": 2}),
            serde_json::json!({"id": "c", "position": 3}),
            serde_json::json!({"id": "d", "position": 4}),
        ]
        .to_vec()
    }

    fn row_ids(records: &[Value]) -> Vec<&str> {
        records
            .iter()
            .filter_map(|record| record["id"].as_str())
            .collect()
    }

    #[test]
    fn a_row_dropped_between_two_rows_resolves_the_seam_target_and_position() {
        let rows = record_rows_fixture();

        assert_eq!(
            record_row_drop(&rows, "a", 2, 0),
            Some(RecordRowDrop {
                source: 0,
                destination: 1,
                position: 2.5,
            })
        );
    }

    #[test]
    fn a_row_dropped_at_the_trailing_seam_moves_after_the_last_row() {
        let rows = record_rows_fixture();

        assert_eq!(
            record_row_drop(&rows, "a", 4, 0),
            Some(RecordRowDrop {
                source: 0,
                destination: 3,
                position: 5.0,
            })
        );
    }

    #[test]
    fn a_row_dropped_at_the_leading_seam_moves_to_the_top() {
        let rows = record_rows_fixture();

        assert_eq!(
            record_row_drop(&rows, "c", 0, 0),
            Some(RecordRowDrop {
                source: 2,
                destination: 0,
                position: 0.0,
            })
        );
    }

    #[test]
    fn a_row_dropped_on_its_own_seam_is_not_moved() {
        let rows = record_rows_fixture();

        assert_eq!(record_row_drop(&rows, "b", 1, 0), None);
        assert_eq!(record_row_drop(&rows, "b", 2, 0), None);
    }

    #[test]
    fn a_row_drag_with_active_sorts_is_not_persisted() {
        let rows = record_rows_fixture();

        assert_eq!(record_row_drop(&rows, "a", 2, 1), None);
        assert_eq!(record_row_drop(&rows, "a", 2, 2), None);
    }

    #[test]
    fn an_unknown_dragged_record_is_not_moved() {
        let rows = record_rows_fixture();

        assert_eq!(record_row_drop(&rows, "z", 2, 0), None);
    }

    #[test]
    fn reordering_moves_the_record_to_the_destination_index() {
        let rows = record_rows_fixture();

        assert_eq!(
            row_ids(&reorder_records(&rows, 0, 1).expect("reordered")),
            vec!["b", "a", "c", "d"]
        );
        assert_eq!(
            row_ids(&reorder_records(&rows, 3, 0).expect("reordered")),
            vec!["d", "a", "b", "c"]
        );
    }

    #[test]
    fn reordering_an_unknown_source_index_returns_nothing() {
        let rows = record_rows_fixture();

        assert!(reorder_records(&rows, 9, 0).is_none());
    }

    #[test]
    fn the_record_row_drag_cell_stays_bare_and_its_grip_is_the_handle() {
        let html = rendered_record_table();
        let nodes = rendered_nodes(&html);

        let cell = nodes
            .iter()
            .find(|node| node.has_class("cell-drag") && node.has_class("table-cell"))
            .expect("row drag cell");
        assert_eq!(
            cell.attribute("data-dnd-sortable-handle"),
            None,
            "the reference marks only header titles as sortable handles: {html}"
        );
        let grip = nodes
            .iter()
            .find(|node| node.has_class("record-row-grip"))
            .expect("row grip");
        assert_eq!(grip.attribute("role"), Some("button"));
        assert_eq!(grip.attribute("tabindex"), Some("0"));
        assert_eq!(grip.attribute("aria-roledescription"), Some("draggable"));
    }

    #[test]
    fn the_command_menu_kebab_is_an_explicit_tab_stop() {
        let owner = Owner::default();
        let html = owner.with(|| {
            let on_menu = UnsyncCallback::new(|_: ()| {});
            let icon = view! { <span class="record-title-icon"></span> }.into_any();
            record_index_title(icon, "People".to_string(), on_menu)
                .into_view()
                .to_html()
        });
        let nodes = crate::rendered_dom::rendered_nodes(&html);
        let kebab = nodes
            .iter()
            .find(|node| node.has_class("record-title-kebab"))
            .expect("row command menu button");
        assert_eq!(kebab.attribute("tabindex"), Some("0"), "{html}");
        assert_eq!(
            kebab.attribute("aria-label"),
            Some("Command Menu"),
            "{html}"
        );
    }

    fn column_drag_fixture(columns: RwSignal<Vec<FieldMetadata>>) -> ColumnDragState {
        ColumnDragState {
            head: NodeRef::new(),
            columns,
            pending: RwSignal::new(None::<PendingColumnDrag>),
            drag: RwSignal::new(None::<ColumnDrag>),
            clone_slot: RwSignal::new(None::<(usize, FieldMetadata)>),
            announcement: RwSignal::new(None::<String>),
            suppress_click: RwSignal::new(false),
            on_commit: Callback::new(|_: (usize, usize)| {}),
        }
    }

    fn row_drag_fixture() -> RowDragState {
        RowDragState {
            body: NodeRef::new(),
            pending: RwSignal::new(None::<PendingRowDrag>),
            drag: RwSignal::new(None::<RowDrag>),
            suppress_click: RwSignal::new(false),
            on_commit: Callback::new(|_: (usize, usize)| {}),
        }
    }

    fn column_controls_fixture(
        columns: RwSignal<Vec<FieldMetadata>>,
    ) -> (ColumnMenuState, AddColumnState) {
        let noop_field = Callback::new(|_: FieldMetadata| {});
        let menu = ColumnMenuState {
            open: RwSignal::new(None::<String>),
            columns,
            on_filter: noop_field,
            on_sort: noop_field,
            on_hide: Callback::new(|_: String| {}),
            on_move: Callback::new(|_: (usize, i32)| {}),
        };
        let add_column = AddColumnState {
            open: RwSignal::new(false),
            query: RwSignal::new(String::new()),
            focused: RwSignal::new(0),
            options: Memo::new(move |_| columns.get()),
            on_add: Callback::new(|_: String| {}),
            on_customize: Callback::new(|_: ()| {}),
        };
        (menu, add_column)
    }

    #[test]
    fn a_dragged_row_leaves_a_dimmed_source_and_a_following_clone() {
        let owner = Owner::default();
        owner.with(|| {
            let columns = RwSignal::new(vec![metadata_field("name", "FULL_NAME")]);
            let state = RecordTableState {
                columns,
                can_merge: Memo::new(|_| false),
                selected_records: RwSignal::new(Vec::<Value>::new()),
                label_field_id: RwSignal::new(Some(String::from("name"))),
                focused_row: RwSignal::new(None),
            };
            let on_activate = UnsyncCallback::new(|_: String| {});
            let on_show = UnsyncCallback::new(|_: String| {});
            let on_toggle = UnsyncCallback::new(|_: (Value, bool)| {});
            let drag = row_drag_fixture();
            drag.drag.set(Some(RowDrag {
                source: 0,
                seam: Some(1),
                offset_y: 20.0,
            }));
            let record = serde_json::json!({"id": "record-1", "name": "Ada"});
            let source = record_table_row(
                0,
                record.clone(),
                String::from("person"),
                state,
                drag,
                on_activate,
                on_show,
                on_toggle,
                false,
            )
            .into_view()
            .to_html();
            let clone = record_table_row(
                0,
                record.clone(),
                String::from("person"),
                state,
                drag,
                on_activate,
                on_show,
                on_toggle,
                true,
            )
            .into_view()
            .to_html();
            let below = record_table_row(
                1,
                record,
                String::from("person"),
                state,
                drag,
                on_activate,
                on_show,
                on_toggle,
                false,
            )
            .into_view()
            .to_html();
            assert!(
                source.contains("opacity: 0.3"),
                "the reference dims the dragged row in place: {source}"
            );
            assert!(
                !source.contains("translateY"),
                "the reference keeps the dragged row in place: {source}"
            );
            assert!(
                clone.contains("record-table-row-clone"),
                "the reference renders a clone that follows the pointer: {clone}"
            );
            assert!(
                clone.contains("translateY(20px)"),
                "the clone must follow the pointer: {clone}"
            );
            assert!(
                clone.contains("data-dragging=\"true\""),
                "the reference marks the clone handle as dragging: {clone}"
            );
            assert!(
                below.contains("top: 41px"),
                "the reference opens an 8px gap below the drop seam: {below}"
            );
        });
    }

    #[test]
    fn the_row_and_its_cells_carry_the_reference_identity_attributes() {
        let owner = Owner::default();
        owner.with(|| {
            let columns = RwSignal::new(vec![
                metadata_field("name", "FULL_NAME"),
                metadata_field("company", "RELATION"),
            ]);
            let state = RecordTableState {
                columns,
                can_merge: Memo::new(|_| false),
                selected_records: RwSignal::new(Vec::<Value>::new()),
                label_field_id: RwSignal::new(Some(String::from("name"))),
                focused_row: RwSignal::new(None),
            };
            let on_activate = UnsyncCallback::new(|_: String| {});
            let on_show = UnsyncCallback::new(|_: String| {});
            let on_toggle = UnsyncCallback::new(|_: (Value, bool)| {});
            let record = serde_json::json!({"id": "record-1", "name": "Ada", "company": "Nudge"});
            let row = record_table_row(
                0,
                record.clone(),
                String::from("person"),
                state,
                row_drag_fixture(),
                on_activate,
                on_show,
                on_toggle,
                false,
            )
            .into_view()
            .to_html();
            let clone = record_table_row(
                0,
                record,
                String::from("person"),
                state,
                row_drag_fixture(),
                on_activate,
                on_show,
                on_toggle,
                true,
            )
            .into_view()
            .to_html();
            assert_eq!(row.matches("data-testid=\"row-id-record-1\"").count(), 1);
            assert_eq!(row.matches("data-selectable-id=\"record-1\"").count(), 1);
            assert_eq!(row.matches("data-active=\"false\"").count(), 1);
            assert_eq!(row.matches("data-focused=\"false\"").count(), 1);
            state.focused_row.set(Some(1));
            let first_focused = record_table_row(
                0,
                serde_json::json!({"id": "record-1", "name": "Ada"}),
                String::from("person"),
                state,
                row_drag_fixture(),
                on_activate,
                on_show,
                on_toggle,
                false,
            )
            .into_view()
            .to_html();
            let second_focused = record_table_row(
                1,
                serde_json::json!({"id": "record-2", "name": "Ada"}),
                String::from("person"),
                state,
                row_drag_fixture(),
                on_activate,
                on_show,
                on_toggle,
                false,
            )
            .into_view()
            .to_html();
            assert_eq!(first_focused.matches("data-focused=\"false\"").count(), 1);
            assert_eq!(second_focused.matches("data-focused=\"true\"").count(), 1);
            state.focused_row.set(None);
            assert_eq!(
                row.matches("data-testid=\"editable-cell-display-mode\"")
                    .count(),
                2,
                "every rendered cell carries the display-mode test id: {row}"
            );
            assert!(
                row.contains(
                    "record-table-cell table-cell table-cell-0-0 record-table-column-field-0"
                ),
                "the label cell carries the reference field column class: {row}"
            );
            assert!(
                clone.contains("data-testid=\"row-id-record-1\"")
                    && clone.contains("data-selectable-id=\"record-1\""),
                "the dragged clone keeps the row identity the reference paints: {clone}"
            );
            let skeleton = record_table_skeleton_row(state, 0).into_view().to_html();
            assert!(
                !skeleton.contains("editable-cell-display-mode"),
                "the loading skeleton must not claim an editable cell: {skeleton}"
            );
        });
    }

    fn rendered_record_table() -> String {
        let owner = Owner::default();
        owner.with(|| {
            let columns = RwSignal::new(vec![
                metadata_field("name", "FULL_NAME"),
                metadata_field("company", "RELATION"),
            ]);
            let can_merge = Memo::new(|_| true);
            let all_visible_selected = Memo::new(|_| false);
            let on_select_all = UnsyncCallback::new(|_: bool| {});
            let on_activate = UnsyncCallback::new(|_: String| {});
            let on_show = UnsyncCallback::new(|_: String| {});
            let on_toggle = UnsyncCallback::new(|_: (Value, bool)| {});
            let selected_records = RwSignal::new(Vec::<Value>::new());
            let state = RecordTableState {
                columns,
                can_merge,
                selected_records,
                label_field_id: RwSignal::new(Some(String::from("name"))),
                focused_row: RwSignal::new(None),
            };
            Memo::new(move |_| {
                let drag = column_drag_fixture(columns);
                let (column_menu, add_column) = column_controls_fixture(columns);
                let head = record_table_head(
                    state,
                    all_visible_selected,
                    on_select_all,
                    drag,
                    column_menu,
                    add_column,
                );
                let row = record_table_row(
                    0,
                    serde_json::json!({
                        "id": "person-1",
                        "name": {"firstName": "Ada", "lastName": "Lovelace"}
                    }),
                    String::from("person"),
                    state,
                    row_drag_fixture(),
                    on_activate,
                    on_show,
                    on_toggle,
                    false,
                );
                view! {
                    <div class="record-table">
                        {head}
                        <div class="record-table-body">{row}</div>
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
            emails.description = Some(String::from("Contact's Emails"));
            let columns = RwSignal::new(vec![emails]);
            let can_merge = Memo::new(|_| true);
            let all_visible_selected = Memo::new(|_| false);
            let on_select_all = UnsyncCallback::new(|_: bool| {});
            let state = RecordTableState {
                columns,
                can_merge,
                selected_records: RwSignal::new(Vec::<Value>::new()),
                label_field_id: RwSignal::new(None),
                focused_row: RwSignal::new(None),
            };
            Memo::new(move |_| {
                let drag = column_drag_fixture(columns);
                let (column_menu, add_column) = column_controls_fixture(columns);
                let head = record_table_head(
                    state,
                    all_visible_selected,
                    on_select_all,
                    drag,
                    column_menu,
                    add_column,
                );
                view! {
                    <div class="record-table">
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
            && node.has_ancestor_class("record-header-cell")));
        let icon_at = html.find("tabler-icon-mail").expect("icon markup");
        let label_at = html.find(">emails<").expect("column label");
        assert!(icon_at < label_at, "the icon must precede the column label");

        let cell = nodes
            .iter()
            .find(|node| node.has_class("record-header-cell"))
            .expect("header cell");
        assert_eq!(cell.tag, "div");
        assert_eq!(cell.role, None);
        let title = nodes
            .iter()
            .find(|node| node.has_class("record-header-title"))
            .expect("header title row");
        assert_eq!(title.tag, "div");
        assert!(title.has_ancestor_class("record-header-cell"));
        assert!(
            html.contains("t-tooltip-trigger") && html.contains("aria-describedby=\"t-tooltip-"),
            "the header label is a tooltip trigger: {html}"
        );
        let label_at = html.find(">emails<").expect("column label");
        let description_at = html.find("Contact's Emails").expect("field description");
        assert!(
            label_at < description_at,
            "the cell carries the label then the field description: {html}"
        );
    }

    #[test]
    fn header_titles_carry_the_drag_handle_and_the_head_lays_drop_slots() {
        let html = rendered_record_table();
        let nodes = rendered_nodes(&html);
        let titles = nodes
            .iter()
            .filter(|node| node.has_class("record-header-title"))
            .collect::<Vec<_>>();
        assert_eq!(titles.len(), 2, "{html}");
        assert_eq!(
            titles[0].attribute("data-dnd-sortable-handle"),
            None,
            "the label column is not a drag source"
        );
        let handle = titles[1];
        assert_eq!(
            handle.attribute("data-dnd-sortable-handle"),
            Some("true"),
            "{html}"
        );
        assert_eq!(handle.attribute("role"), Some("button"));
        assert_eq!(handle.attribute("tabindex"), Some("0"));
        assert_eq!(handle.attribute("aria-roledescription"), Some("draggable"));
        assert_eq!(handle.attribute("aria-pressed"), Some("false"));
        assert_eq!(handle.attribute("aria-grabbed"), Some("false"));
        assert_eq!(handle.attribute("aria-disabled"), Some("false"));
        assert_eq!(
            handle.attribute("aria-describedby"),
            Some("dnd-kit-description-1")
        );
        let layers = nodes
            .iter()
            .find(|node| node.has_class("record-column-drop-layers"))
            .expect("drop layer");
        assert_eq!(layers.attribute("aria-hidden"), Some("true"));
        let slots = nodes
            .iter()
            .filter(|node| node.has_class("record-column-drop-slot"))
            .count();
        assert_eq!(slots, 2, "one seam per visible column");
        let targets = nodes
            .iter()
            .filter(|node| node.has_class("record-column-drop-target"))
            .collect::<Vec<_>>();
        assert_eq!(targets.len(), 2);
        for target in targets {
            assert_eq!(target.attribute("data-orientation"), Some("vertical"));
            assert_eq!(target.attribute("data-drag-over"), None, "{html}");
        }
        assert!(
            html.contains("To pick up a draggable item, press the space bar."),
            "{html}"
        );
        let live = nodes
            .iter()
            .filter(|node| node.has_class("record-dnd-live"))
            .collect::<Vec<_>>();
        assert_eq!(live.len(), 2);
        for region in live {
            assert_eq!(region.role.as_deref(), Some("status"));
            assert_eq!(region.attribute("aria-live"), Some("polite"));
        }
        assert!(
            !html.contains("record-column-drag-clone"),
            "no feedback clone while idle: {html}"
        );
    }

    #[test]
    fn the_column_drag_stylesheet_carries_the_measured_reference_geometry() {
        let css = include_str!("../assets/record-table.css");
        let rule = |selector: &str| -> String {
            css.split(selector)
                .nth(1)
                .and_then(|rest| rest.split('}').next())
                .unwrap_or_default()
                .to_string()
        };
        let handle = rule("\n.record-header-title[data-dnd-sortable-handle] {");
        for measured in ["cursor: grab", "outline: none", "user-select: none"] {
            assert!(handle.contains(measured), "handle rule missing {measured}");
        }
        let focus = rule(".record-header-title[data-dnd-sortable-handle]:focus-visible {");
        assert!(
            focus.contains("outline: 2px solid var(--t-color-blue)")
                && focus.contains("outline-offset: -2px"),
            "{focus}"
        );
        let cell = rule(".record-table-head .record-header-cell {");
        assert!(cell.contains("will-change: transform"), "{cell}");
        let slot = rule(".record-column-drop-slot {");
        assert!(
            slot.contains("position: absolute")
                && slot.contains("width: 2px")
                && slot.contains("height: 100%"),
            "{slot}"
        );
        let line = rule(".record-column-drop-target::before {");
        for measured in [
            "background-color: var(--t-color-blue)",
            "border-radius: var(--t-border-radius-sm)",
            "width: 2px",
            "height: 100%",
            "left: 50%",
            "opacity: 0",
            "transform: translateX(-50%) scaleY(0.7)",
            "transform-origin: center",
            "transition: opacity 120ms ease-out, transform 120ms ease-out",
        ] {
            assert!(line.contains(measured), "drop line rule missing {measured}");
        }
        let over = rule(".record-column-drop-target[data-drag-over='true'] {");
        assert!(
            over.contains("background-color: var(--t-background-transparent-blue)"),
            "{over}"
        );
        let over_line = rule(".record-column-drop-target[data-drag-over='true']::before {");
        assert!(
            over_line.contains("opacity: 1")
                && over_line.contains("transform: translateX(-50%) scaleY(1)"),
            "{over_line}"
        );
        let clone = rule(".record-column-drag-clone {");
        for measured in [
            "position: fixed",
            "cursor: grabbing",
            "pointer-events: none",
            "will-change: translate",
            "z-index: 2147483647",
        ] {
            assert!(clone.contains(measured), "clone rule missing {measured}");
        }
        let feedback = rule("[data-dnd-dragging='true'] {");
        assert!(
            feedback.contains("opacity: var(--dnd-drag-feedback-opacity) !important"),
            "{feedback}"
        );
        assert!(
            css.contains("--dnd-drag-feedback-opacity: 0.6"),
            "feedback opacity token missing"
        );
        assert!(
            css.contains("body.record-column-dragging {\n  cursor: grabbing;"),
            "dragging cursor rule missing"
        );
    }

    #[test]
    fn the_focused_row_rule_family_uses_the_reference_state_hooks() {
        let css = include_str!("../assets/record-table.css");
        let rule = |selector: &str| -> String {
            css.split(selector)
                .nth(1)
                .and_then(|rest| rest.split('}').next())
                .unwrap_or_default()
                .to_string()
        };
        let cells =
            rule(r#".record-table-row[data-focused="true"] div.table-cell:not(:first-of-type),"#);
        assert!(
            cells.contains(r#".record-table-row[data-active="true"] div.table-cell"#),
            "the active hook shares the rule the way the reference declares it: {cells}"
        );
        assert!(
            cells.contains("background-color: var(--t-accent-quaternary)")
                && cells.contains("border-color: var(--t-border-color-medium)"),
            "{cells}"
        );
        let edge = rule(r#".record-table-row[data-focused="true"] div.table-cell:nth-of-type(2),"#);
        assert!(
            edge.contains("box-shadow: inset 1px 0 0 var(--t-border-color-medium)"),
            "{edge}"
        );
        let tail = rule(r#".record-table-row[data-focused="true"] div.table-cell:last-of-type,"#);
        for measured in [
            "border-radius: 0 var(--t-border-radius-sm) var(--t-border-radius-sm) 0",
            "border-right: 1px solid var(--t-border-color-medium)",
        ] {
            assert!(
                tail.contains(measured),
                "tail rule missing {measured}: {tail}"
            );
        }
        let dark = include_str!("../assets/tokens-dark.css");
        assert!(
            dark.contains("--t-accent-quaternary: color(display-p3 0.081 0.089 0.144);"),
            "the reference cell of a keyboard-focused row measured exactly this value"
        );
    }

    #[test]
    fn the_frozen_column_rules_are_live_and_carry_the_measured_ladder() {
        let css = include_str!("../assets/record-table.css");
        let opened = css.chars().filter(|character| *character == '{').count();
        let closed = css.chars().filter(|character| *character == '}').count();
        assert_eq!(opened, closed, "an unbalanced brace nests every later rule");

        let rule = |selector: &str| -> String {
            css.split(selector)
                .nth(1)
                .and_then(|rest| rest.split('}').next())
                .unwrap_or_default()
                .to_string()
        };
        let head_drag = rule("\n.record-table-head > .cell-drag {");
        for measured in [
            "inset-inline-start: 0px",
            "min-width: var(--record-table-drag-drop-width)",
            "position: sticky",
            "z-index: 14",
            "border-bottom: 1px solid var(--t-background-primary)",
            "cursor: pointer",
        ] {
            assert!(
                head_drag.contains(measured),
                "head drag rule missing {measured}"
            );
        }
        let head_checkbox = rule("\n.record-table-head > .cell-checkbox {");
        for measured in [
            "inset-inline-start: var(--record-table-drag-drop-width)",
            "min-width: var(--record-table-checkbox-width)",
            "position: sticky",
            "top: 0",
            "z-index: 14",
        ] {
            assert!(
                head_checkbox.contains(measured),
                "head checkbox rule missing {measured}"
            );
        }
        let head_cell = rule("\n.record-table-head > .record-header-cell {");
        for measured in ["display: block", "min-height: 0"] {
            assert!(
                head_cell.contains(measured),
                "head cell rule missing {measured}"
            );
        }
        let head_first_field = rule("\n.record-table-head > .record-table-column-field-0 {");
        for measured in [
            "inset-inline-start: var(--record-table-first-column-left)",
            "inset-inline-end: 0px",
            "min-height: auto",
            "position: sticky",
            "z-index: 14",
        ] {
            assert!(
                head_first_field.contains(measured),
                "head first column rule missing {measured}"
            );
        }
        let row_cell = rule("\n.record-table-row > .table-cell-0-0 {");
        for measured in [
            "inset-inline-start: var(--record-table-first-column-left)",
            "position: sticky",
            "z-index: 8",
        ] {
            assert!(
                row_cell.contains(measured),
                "row first column rule missing {measured}"
            );
        }
        let add_new = rule("\n.record-table-add-new-row {");
        for measured in [
            "align-items: center",
            "cursor: pointer",
            "display: flex",
            "min-width: 0",
        ] {
            assert!(
                add_new.contains(measured),
                "add new row rule missing {measured}"
            );
        }
        let add_new_cell = rule(".record-table-add-new-row .record-table-add-new-cell {");
        for measured in [
            "justify-content: start",
            "inset-inline-start: var(--record-table-first-column-left)",
            "position: sticky",
            "border-bottom: 1px solid var(--t-border-color-light)",
        ] {
            assert!(
                add_new_cell.contains(measured),
                "add new cell rule missing {measured}"
            );
        }
        let add_new_label =
            rule(".record-table-add-new-row .record-table-add-new > .record-table-add-new-label {");
        for measured in [
            "display: block",
            "position: absolute",
            "min-width: 0",
            "margin-left: 8px",
        ] {
            assert!(
                add_new_label.contains(measured),
                "add new label rule missing {measured}"
            );
        }
        assert!(
            !add_new_cell.contains("background"),
            "the reference add-new cell is transparent: {add_new_cell}"
        );
        let add_new_icon = rule("\n.record-table-add-new-row > .record-table-add-new-icon {");
        assert!(
            add_new_icon.contains("color: var(--t-font-color-secondary)"),
            "the reference add-new icon uses the secondary font colour: {add_new_icon}"
        );
        let head_tail_cells =
            rule("\n.record-table-head .header-cell.record-table-column-add-column-button,");
        assert!(
            head_tail_cells.contains("color: var(--t-font-color-tertiary)"),
            "the reference colours the trailing head cells tertiary: {head_tail_cells}"
        );

        let shared = include_str!("../assets/style.css");
        let shared_rule = |selector: &str| -> String {
            shared
                .split(selector)
                .nth(1)
                .and_then(|rest| rest.split('}').next())
                .unwrap_or_default()
                .to_string()
        };
        let shell = shared_rule(".record-index .record-table {");
        assert!(
            shell.contains("width: 100%"),
            "the index shell fills its track: {shell}"
        );
        assert!(
            !shell.contains("min-width"),
            "the reference's container reads min-width auto and reaches the column sum on its own: {shell}"
        );
        let rows = shared_rule(
            ".record-index .record-table:not(.record-table-skeleton) > .record-table-head,",
        );
        for measured in [
            "display: flex",
            "flex-direction: row",
            "grid-template-columns: none",
            "align-items: normal",
        ] {
            assert!(
                rows.contains(measured),
                "index row rule missing {measured}: {rows}"
            );
        }
        let aggregate = shared_rule(".record-table-aggregates .record-aggregate-content {");
        assert!(
            !aggregate.contains("display: flex"),
            "the reference aggregate content is a block: {aggregate}"
        );

        let title = shared_rule(".record-title {");
        for measured in [
            "display: flex",
            "align-items: center",
            "gap: 4px",
            "min-width: 0",
            "font-weight: 600",
        ] {
            assert!(
                title.contains(measured),
                "title wrapper rule missing the measured PageCardHeader value {measured}: {title}"
            );
        }

        let parity = include_str!("../assets/parity-cells.css");
        let parity_rule = |selector: &str| -> String {
            parity
                .split(selector)
                .nth(1)
                .and_then(|rest| rest.split('}').next())
                .unwrap_or_default()
                .to_string()
        };
        let toolbar_actions = parity_rule(".record-index-toolbar-actions {");
        assert!(
            !toolbar_actions.contains("align-items"),
            "the reference toolbar actions row leaves align-items at normal: {toolbar_actions}"
        );
        let toolbar_action = parity_rule(".record-index-toolbar-action {");
        for measured in ["height: fit-content", "width: auto"] {
            assert!(
                toolbar_action.contains(measured),
                "the toolbar action container must keep the filter and options buttons out of the \
                 flex-item blockification: {measured} ({toolbar_action})"
            );
        }
        let view_name = parity_rule(".view-picker-name {");
        for measured in [
            "margin-left: var(--t-spacing-1)",
            "min-width: 0",
            "overflow: hidden",
        ] {
            assert!(
                view_name.contains(measured),
                "view name wrapper rule missing {measured}: {view_name}"
            );
        }
        assert!(
            parity_rule(".view-picker-trigger {").contains("gap: 0"),
            "the reference view chip host carries no gap, the children carry the spacing: {}",
            parity_rule(".view-picker-trigger {")
        );
        let view_count = parity_rule(".view-picker-count {");
        for measured in [
            "align-items: center",
            "display: flex",
            "flex-shrink: 0",
            "gap: var(--t-spacing-1)",
        ] {
            assert!(
                view_count.contains(measured),
                "the adornments span must lay the count and the chevron the way the reference does: \
                 {measured} ({view_count})"
            );
        }

        let add_column = rule("\n.record-table-column-add-column-button {");
        for measured in ["max-width: 32px", "min-width: 32px", "width: 32px"] {
            assert!(
                add_column.contains(measured),
                "the add-column cell must carry the upstream 32px width in every row: {measured} ({add_column})"
            );
        }

        let footer_lead = rule("\n.record-table-aggregates > .cell-checkbox {");
        assert!(
            footer_lead.contains("width: var(--record-table-first-column-left)"),
            "the footer leading cell spans the drag and checkbox columns: {footer_lead}"
        );
        let footer_add =
            rule("\n.record-table-aggregates > .record-table-column-add-column-placeholder {");
        assert!(
            footer_add.contains("width: 32px"),
            "the footer carries the add-column placeholder width: {footer_add}"
        );
    }

    #[test]
    fn the_keyboard_drag_highlights_the_seam_the_reference_measures() {
        let keyboard = |seam: Option<usize>| ColumnDrag {
            index: 2,
            seam,
            destination: seam,
            target: seam.map(|slot| slot + 1),
            keyboard: true,
            left: 0.0,
            top: 0.0,
            width: 0.0,
            height: 0.0,
            translate_x: 0.0,
        };
        assert_eq!(keyboard(None).highlight_slot(), None);
        assert_eq!(keyboard(Some(1)).highlight_slot(), Some(2));
        assert_eq!(keyboard(Some(2)).highlight_slot(), Some(2));
        assert_eq!(keyboard(Some(3)).highlight_slot(), Some(3));
        let pointer = ColumnDrag {
            keyboard: false,
            ..keyboard(Some(1))
        };
        assert_eq!(pointer.highlight_slot(), Some(1));
        let sortable = 7;
        assert_eq!(destination_for_slot(2, 1, sortable) + 1, 2);
        assert_eq!(destination_for_slot(3, 1, sortable) + 1, 3);
        assert_eq!(destination_for_slot(0, 1, sortable) + 1, 1);
        assert_eq!(ColumnDragState::keyboard_target(2, sortable), 3);
        assert_eq!(ColumnDragState::keyboard_target(7, sortable), 7);
    }

    #[test]
    fn the_label_identifier_cell_renders_the_avatar_chip_and_the_actor_cell_falls_back() {
        let owner = Owner::default();
        let html = owner.with(|| {
            let record = serde_json::json!({
                "id": "record-1",
                "name": {"firstName": "Bob", "lastName": "Diaz"},
                "createdBy": {"source": "MANUAL", "workspaceMemberId": "member-1", "name": null}
            });
            let label =
                record_table_cell(metadata_field("name", "FULL_NAME"), record.clone(), true)
                    .into_view()
                    .to_html();
            let actor = record_table_cell(metadata_field("createdBy", "ACTOR"), record, false)
                .into_view()
                .to_html();
            (label, actor)
        });
        let nodes = rendered_nodes(&html.0);
        assert!(
            html.0.contains("t-chip") && html.0.contains("data-variant=\"soft\""),
            "{}",
            html.0
        );
        let avatar = nodes
            .iter()
            .find(|node| node.has_class("t-avatar-root"))
            .expect("label identifier avatar");
        assert_eq!(avatar.attribute("data-size"), Some("sm"));
        assert_eq!(avatar.attribute("data-shape"), Some("circle"));
        assert!(html.0.contains(">B</span>"), "{}", html.0);
        assert!(html.0.contains("Bob Diaz"), "{}", html.0);
        assert!(
            nodes
                .iter()
                .any(|node| node.has_class("record-table-cell-display")
                    && node.tag == "div"
                    && node.has_ancestor_class("record-table-cell-content")),
            "{}",
            html.0
        );
        assert!(
            html.1.contains("--tw-avatar-border: none")
                && html.1.contains("var(--t-font-color-tertiary)")
                && html.1.contains("data-variant=\"plain\""),
            "{}",
            html.1
        );
        assert!(html.1.contains(">-</span>"), "{}", html.1);
    }

    #[test]
    fn the_name_cell_carries_the_record_route_into_the_panel_query() {
        assert_eq!(
            record_show_path("person", "record-1"),
            "/object/person/record-1",
            "the reference names the object in its singular form on the record route"
        );
        assert_eq!(
            record_show_path("", "record-1"),
            "/object//record-1",
            "a missing singular still produces the reference's route shape"
        );
        // Captured byte-for-byte from the reference's address bar after a name-cell click on
        // /objects/people (parity/frontui/cc4-9/paird-reference.json): the list route stays mounted.
        assert_eq!(
            record_panel_target("people", &record_show_path("person", "record-1")),
            "/objects/people?panel=%2Fobject%2Fperson%2Frecord-1",
            "the click must open the side panel over the list, not navigate the page away"
        );
    }

    #[test]
    fn a_created_by_cell_keeps_a_whitespace_only_actor_name_raw() {
        let owner = Owner::default();
        let html = owner.with(|| {
            let blank = serde_json::json!({
                "id": "record-1",
                "createdBy": {"source": "MANUAL", "workspaceMemberId": "member-1", "name": "  "}
            });
            let named = serde_json::json!({
                "id": "record-2",
                "createdBy": {"source": "MANUAL", "workspaceMemberId": "member-2", "name": "Ada Byron"}
            });
            (
                record_table_cell(metadata_field("createdBy", "ACTOR"), blank, false)
                    .into_view()
                    .to_html(),
                record_table_cell(metadata_field("createdBy", "ACTOR"), named, false)
                    .into_view()
                    .to_html(),
            )
        });
        assert!(html.1.contains(">Ada Byron<"), "{}", html.1);
        assert!(
            html.0.contains(">  <"),
            "the reference keeps the actor name raw: {}",
            html.0
        );
        assert!(html.0.contains(">-</span>"), "{}", html.0);
        assert!(
            html.0.contains("var(--t-font-color-tertiary)")
                && html.0.contains("data-variant=\"plain\""),
            "{}",
            html.0
        );
    }

    #[test]
    fn a_created_by_cell_renders_the_dash_and_the_raw_actor_name() {
        let owner = Owner::default();
        let html = owner.with(|| {
            let blank = record_table_cell(
                metadata_field("createdBy", "ACTOR"),
                serde_json::json!({
                    "id": "record-1",
                    "createdBy": {"name": " ", "workspaceMemberId": null, "avatarUrl": null}
                }),
                false,
            )
            .into_view()
            .to_html();
            let named = record_table_cell(
                metadata_field("createdBy", "ACTOR"),
                serde_json::json!({
                    "id": "record-1",
                    "createdBy": {"name": " Parity Probe ", "workspaceMemberId": null, "avatarUrl": null}
                }),
                false,
            )
            .into_view()
            .to_html();
            (blank, named)
        });
        assert_eq!(
            rendered_text(&html.0),
            "- ",
            "the reference's cell is the dash plus the raw actor name: {}",
            html.0
        );
        assert!(
            html.1.contains("> Parity Probe <"),
            "the reference renders the actor name raw, spaces included: {}",
            html.1
        );
    }

    #[test]
    fn a_rating_cell_renders_the_reference_star_slider() {
        let owner = Owner::default();
        let html = owner.with(|| {
            let rating = record_table_cell(
                metadata_field("rating", "RATING"),
                serde_json::json!({"id": "record-1", "rating": "RATING_3"}),
                false,
            )
            .into_view()
            .to_html();
            let empty = record_table_cell(
                metadata_field("rating", "RATING"),
                serde_json::json!({"id": "record-1", "rating": null}),
                false,
            )
            .into_view()
            .to_html();
            (rating, empty)
        });
        let nodes = rendered_nodes(&html.0);
        let slider = nodes
            .iter()
            .find(|node| node.role.as_deref() == Some("slider"))
            .expect("the reference renders a rating cell as a 5-star slider");
        assert_eq!(
            slider.attribute("aria-label"),
            Some("Rating"),
            "the rating slider must expose the reference accessible name"
        );
        assert_eq!(
            slider.attribute("aria-valuemin"),
            Some("1"),
            "the reference rating slider starts at 1"
        );
        assert_eq!(
            slider.attribute("aria-valuemax"),
            Some("5"),
            "the reference rating slider ends at 5"
        );
        assert_eq!(
            slider.attribute("aria-valuenow"),
            Some("3"),
            "the rating slider must report the filled star count"
        );
        assert_eq!(
            slider.attribute("tabindex"),
            Some("0"),
            "the reference rating slider must be reachable by keyboard"
        );
        assert!(slider.has_ancestor_class("record-table-cell-content"));
        let stars: Vec<_> = nodes
            .iter()
            .filter(|node| node.has_class("record-table-rating-star"))
            .collect();
        assert_eq!(stars.len(), 5);
        assert!(stars
            .iter()
            .all(|node| node.parent_role.as_deref() == Some("slider")));
        assert_eq!(
            stars
                .iter()
                .filter(|node| node.attribute("data-active") == Some("true"))
                .count(),
            3
        );
        assert_eq!(
            stars
                .iter()
                .filter(|node| node.attribute("data-active") == Some("false"))
                .count(),
            2
        );
        assert!(
            html.0.contains("width=\"16\"") && html.0.contains("data-twenty-icon"),
            "{}",
            html.0
        );
        let empty_nodes = rendered_nodes(&html.1);
        let empty_slider = empty_nodes
            .iter()
            .find(|node| node.role.as_deref() == Some("slider"))
            .expect("a null rating still renders the slider");
        assert_eq!(
            empty_slider.attribute("aria-valuenow"),
            Some("0"),
            "a null rating reports no filled star"
        );
        assert_eq!(
            empty_nodes
                .iter()
                .filter(|node| node.has_class("record-table-rating-star"))
                .filter(|node| node.attribute("data-active") == Some("true"))
                .count(),
            0,
            "a null rating lights no star"
        );
    }

    #[test]
    fn a_numeric_cell_renders_the_reference_empty_display() {
        let owner = Owner::default();
        let html = owner.with(|| {
            let numeric = record_table_cell(
                metadata_field("credits", "NUMERIC"),
                serde_json::json!({"id": "record-1", "credits": 42}),
                false,
            )
            .into_view()
            .to_html();
            let numeric_label = record_table_cell(
                metadata_field("position", "NUMERIC"),
                serde_json::json!({"id": "record-1", "position": 7}),
                true,
            )
            .into_view()
            .to_html();
            (numeric, numeric_label)
        });
        assert!(
            html.0.contains("record-table-cell-inner") && !html.0.contains("42"),
            "the reference has no numeric display branch, so the cell must stay empty: {}",
            html.0
        );
        assert!(
            !html.0.contains("t-chip") && !html.0.contains("role=\"slider\""),
            "a numeric cell must not render a chip or a slider: {}",
            html.0
        );
        assert!(
            !html.1.contains("t-chip") && !html.1.contains(">7<"),
            "a numeric label identifier must not fall back to a chip: {}",
            html.1
        );
    }

    #[test]
    fn a_position_cell_renders_the_reference_empty_display() {
        let owner = Owner::default();
        let html = owner.with(|| {
            record_table_cell(
                metadata_field("position", "POSITION"),
                serde_json::json!({"id": "record-1", "position": 3}),
                false,
            )
            .into_view()
            .to_html()
        });
        assert!(
            html.contains("record-table-cell-inner")
                && !html.contains(">3<")
                && !html.contains("mint")
                && !html.contains("t-chip"),
            "the reference has no position display branch, so the cell must stay empty: {html}"
        );
    }

    #[test]
    fn a_ts_vector_cell_renders_the_reference_empty_display() {
        let owner = Owner::default();
        let html = owner.with(|| {
            record_table_cell(
                metadata_field("searchVector", "TS_VECTOR"),
                serde_json::json!({"id": "record-1", "searchVector": "'mint':1"}),
                false,
            )
            .into_view()
            .to_html()
        });
        assert!(
            html.contains("record-table-cell-inner")
                && !html.contains(">3<")
                && !html.contains("mint")
                && !html.contains("t-chip"),
            "the reference hides searchVector, so the cell must stay empty: {html}"
        );
    }

    #[test]
    #[ignore = "evidence generator: cargo test -p nudge-front-app --bins dump_cell_renderer -- --nocapture"]
    fn dump_cell_renderer_markup_for_the_ledger() {
        let owner = Owner::default();
        let dumps = owner.with(|| {
            let types = [
                ("ratingThree", "RATING", serde_json::json!("RATING_3")),
                ("ratingFive", "RATING", serde_json::json!("RATING_5")),
                ("ratingNull", "RATING", serde_json::Value::Null),
                ("numeric", "NUMERIC", serde_json::json!(42)),
                ("position", "POSITION", serde_json::json!(3)),
                ("tsVector", "TS_VECTOR", serde_json::json!("'mint':1")),
            ];
            types
                .iter()
                .map(|(case, field_type, value)| {
                    let html = record_table_cell(
                        metadata_field("cell", field_type),
                        serde_json::json!({"id": "record-1", "cell": value}),
                        false,
                    )
                    .into_view()
                    .to_html();
                    (*case, *field_type, html)
                })
                .collect::<Vec<_>>()
        });
        for (case, field_type, html) in &dumps {
            println!("--- {case} [{field_type}] ---\n{html}\n");
        }
    }

    #[test]
    fn the_record_index_title_names_the_view_and_the_object() {
        assert_eq!(
            record_index_document_title("All People", "People"),
            "All People - People"
        );
        assert_eq!(
            record_index_document_title("All Probes", "Probes"),
            "All Probes - Probes"
        );
        assert_eq!(record_index_document_title("", "People"), "People");
        assert_eq!(record_index_document_title("People", "People"), "People");
        let page = include_str!("record_index.rs")
            .split("fn RecordIndexPage(")
            .nth(1)
            .and_then(|rest| rest.split("\nfn ").next())
            .expect("the record index page builder");
        assert!(
            page.contains("record_index_document_title(&view_label.get(), &label)"),
            "the record index pushes the view-and-object title instead of the bare object label"
        );
    }

    #[test]
    fn a_row_click_does_not_open_the_record_panel() {
        let source = include_str!("record_index.rs");
        let row = source
            .split("fn record_table_row(")
            .nth(1)
            .and_then(|rest| rest.split("\nfn ").next())
            .expect("the record row builder");
        let click = row
            .split("on:click=")
            .nth(1)
            .and_then(|rest| rest.split("on:keydown=").next())
            .expect("the row's click handler");
        assert!(
            !click.contains("on_activate.run"),
            "the reference opens the record surface only from the name cell, so a row click must not activate it"
        );
        assert!(
            click.contains("suppress_click"),
            "the row still consumes the click a row drag leaves suppressed"
        );
        assert!(
            row.contains("on_activate.run(keyboard_show_path"),
            "keyboard activation on the row still opens the record"
        );
    }

    #[test]
    fn select_all_answers_before_the_grid_needs_a_subject_row() {
        let source = include_str!("record_index.rs");
        let handler = source
            .split("let grid_hotkeys =")
            .nth(1)
            .and_then(|rest| rest.split("add_event_listener_with_callback").next())
            .expect("the grid keydown handler");
        let select_all = handler
            .find("grid_select_all.with_value(|spec| spec.matches_event(event))")
            .expect("the select-all arm of the grid handler");
        let subject_gate = handler
            .find("let Some(active_index) = current else")
            .expect("the grid handler's subject gate");
        assert!(
            select_all < subject_gate,
            "the reference answers Ctrl/Cmd+A with no row focused, so select-all must not sit behind the subject gate"
        );
    }

    #[test]
    fn the_page_title_shows_no_record_count() {
        let owner = Owner::default();
        let html = owner.with(|| {
            record_index_title(
                view! { <span class="title-icon" /> }.into_any(),
                String::from("People"),
                UnsyncCallback::new(|_: ()| {}),
            )
            .into_view()
            .to_html()
        });
        assert!(html.contains("<h1>People</h1>"), "{html}");
        assert!(!html.contains("record-count"), "{html}");
    }

    #[test]
    fn the_table_ends_with_the_add_new_row() {
        let owner = Owner::default();
        let html = owner.with(|| {
            record_table_add_new_row(UnsyncCallback::new(|_: ()| {}))
                .into_view()
                .to_html()
        });
        let nodes = rendered_nodes(&html);
        let button = nodes
            .iter()
            .find(|node| node.has_class("record-table-add-new"))
            .expect("add new button");
        assert_eq!(button.tag, "button");
        assert!(
            nodes
                .iter()
                .any(|node| node.has_class("tabler-icon-plus") && node.tag == "svg"),
            "{html}"
        );
        assert!(html.contains(">Add New</span>"), "{html}");
        assert!(
            nodes
                .iter()
                .any(|node| node.has_class("record-table-add-new-row")
                    && node.tag == "div"
                    && node.role.is_none()),
            "{html}"
        );
    }

    #[test]
    fn rendered_record_table_uses_the_reference_div_tree() {
        let html = rendered_record_table();
        let nodes = rendered_nodes(&html);
        let table = nodes
            .iter()
            .find(|node| node.has_class("record-table"))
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
        assert_eq!(table.role, None);
        assert_eq!(table.attribute("aria-label"), None);
        assert_eq!(head.tag, "div");
        assert_eq!(head.role, None);
        assert_eq!(body.tag, "div");
        assert_eq!(body.role, None);
        assert_eq!(row.tag, "div");
        assert_eq!(row.role, None);
        assert_eq!(row.attribute("tabindex"), Some("0"));
        assert_eq!(
            nodes
                .iter()
                .filter(|node| {
                    node.has_class("record-header-cell")
                        && node.has_ancestor_class("record-table-head")
                })
                .count(),
            2
        );
        assert_eq!(
            nodes
                .iter()
                .filter(|node| {
                    node.has_class("record-table-cell")
                        && node.has_ancestor_class("record-row-link")
                })
                .count(),
            2
        );
        let add_column_cell = nodes
            .iter()
            .find(|node| node.has_class("record-table-column-add-column-button"))
            .expect("rendered add column header cell");
        let trailing_cell = nodes
            .iter()
            .find(|node| node.has_class("record-table-column-last-empty-column"))
            .expect("rendered trailing header cell");
        assert_eq!(add_column_cell.tag, "div");
        assert_eq!(add_column_cell.role, None);
        assert!(add_column_cell.has_ancestor_class("record-table-head"));
        assert_eq!(trailing_cell.tag, "div");
        assert_eq!(trailing_cell.role, None);
        assert!(trailing_cell.has_ancestor_class("record-table-head"));
        let add_column_trigger = nodes
            .iter()
            .find(|node| {
                node.tag == "button"
                    && node.has_class("t-popover-trigger")
                    && node.attribute("aria-haspopup") == Some("dialog")
            })
            .expect("rendered add column popover trigger");
        assert!(add_column_trigger.has_ancestor_class("record-table-column-add-column-button"));
        assert_eq!(add_column_trigger.attribute("aria-expanded"), Some("false"));
        assert!(
            nodes
                .iter()
                .any(|node| node.attribute("aria-label") == Some(ADD_COLUMN_ARIA_LABEL)),
            "{html}"
        );
        assert!(nodes.iter().all(|node| {
            !matches!(
                node.role.as_deref(),
                Some("table")
                    | Some("row")
                    | Some("rowgroup")
                    | Some("columnheader")
                    | Some("cell")
            )
        }));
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
            .find(|checkbox| checkbox.attribute("aria-label") == Some("Select all rows"))
            .expect("rendered header checkbox");
        let row_checkbox = checkboxes
            .iter()
            .find(|checkbox| checkbox.attribute("aria-label") == Some("Select record person-1"))
            .expect("rendered row checkbox");

        assert_eq!(checkboxes.len(), 2);
        assert_eq!(header_checkbox.tag, "input");
        assert!(header_checkbox.has_ancestor_class("record-table-head"));
        assert_eq!(row_checkbox.tag, "input");
        assert!(row_checkbox.has_ancestor_class("record-row-link"));
    }

    #[test]
    fn the_record_table_emits_the_measured_handles_row_grip_and_seam() {
        fn cell_markup(html: &str, index: usize) -> String {
            let open = format!(
                r#"class="record-header-cell header-cell record-table-column-field-{index}""#
            );
            let start = html.find(&open).expect("rendered header cell");
            let boundary = if index == 0 {
                "record-table-column-field-1"
            } else {
                "record-table-column-add-column-button"
            };
            let rest = &html[start..];
            let end = rest[open.len()..]
                .find(boundary)
                .map(|offset| offset + open.len())
                .expect("next header cell boundary");
            rest[..end].chars().collect()
        }

        let html = rendered_record_table();
        let frozen = cell_markup(&html, 0);
        assert!(
            !frozen.contains("record-column-resize-leading")
                && frozen.contains("record-column-resize-trailing"),
            "the frozen column carries only the handle on its trailing edge: {frozen}"
        );
        let next = cell_markup(&html, 1);
        for measured in [
            "record-column-resize record-column-resize-leading",
            "role=\"separator\"",
            "aria-orientation=\"vertical\"",
            "data-dnd-drag-disable=\"true\"",
        ] {
            assert!(
                next.contains(measured),
                "the scrolling column handle is missing {measured}: {next}"
            );
        }
        assert!(
            next.find("record-column-resize-leading") < next.find("record-header-title"),
            "the leading handle precedes the label: {next}"
        );
        assert!(
            next.find("record-header-title") < next.find("record-column-resize-trailing"),
            "the trailing handle follows the label: {next}"
        );
        let add_column: String = html[html
            .find("record-table-column-add-column-button")
            .expect("add column cell")..]
            .chars()
            .take(700)
            .collect();
        assert!(
            add_column.contains("record-column-resize-leading"),
            "the add-column cell opens with the handle that resolves against the table box: {add_column}"
        );
        let grip_at = html.find("record-row-grip\"").expect("row grip");
        let tag_start = html[..grip_at].rfind('<').expect("grip tag");
        let tag_end = tag_start + html[tag_start..].find('>').expect("grip tag end") + 1;
        let grip: String = html[tag_start..tag_end].chars().collect();
        for measured in [
            "class=\"record-row-grip\"",
            "tabindex=\"0\"",
            "role=\"button\"",
            "aria-roledescription=\"draggable\"",
            "aria-describedby=\"dnd-kit-description-2\"",
            "aria-pressed=\"false\"",
            "aria-grabbed=\"false\"",
            "aria-disabled=\"false\"",
        ] {
            assert!(
                grip.contains(measured),
                "the grip tag is missing {measured}: {grip}"
            );
        }
        let svg: String = html[html.find("record-row-grip-icon").expect("grip icon")..]
            .chars()
            .take(420)
            .collect();
        for measured in [
            "width=\"8\"",
            "height=\"32\"",
            "fill=\"none\"",
            "xmlns=\"http://www.w3.org/2000/svg\"",
        ] {
            assert!(
                svg.contains(measured),
                "the grip svg is missing {measured}: {svg}"
            );
        }
        assert!(
            html.find("cell-drag table-cell record-table-column-drag-and-drop")
                < html.find("record-row-grip"),
            "the grip lives inside the row's drag cell"
        );
        let seam: String = html[html.find("record-row-seam").expect("row seam layer")..]
            .chars()
            .take(240)
            .collect();
        assert!(
            seam.contains("data-orientation=\"horizontal\"")
                && seam.contains("data-leading=\"true\""),
            "the seam track carries the reference's orientation hooks: {seam}"
        );
        let css = include_str!("../assets/record-table.css");
        for measured in [
            ".record-column-resize-leading {\n  left: -1px;\n}",
            ".record-column-resize-trailing {\n  right: -1px;\n}",
            ".record-row-seam {\n  height: 0;\n  left: 0;\n  position: absolute;\n  right: 0;\n  top: -1px;\n  z-index: 9;\n}",
            ".record-row-grip-icon {\n  display: block;\n  height: 32px;\n  width: 8px;\n}",
        ] {
            assert!(
                css.contains(measured),
                "the rule the capture measured is not in the bundle: {measured}"
            );
        }
    }

    #[test]
    fn the_closed_column_menu_unmounts_and_the_open_one_mounts_in_its_cell() {
        let html = rendered_record_table();
        let nodes = rendered_nodes(&html);
        let titles = nodes
            .iter()
            .filter(|node| node.has_class("record-header-title"))
            .collect::<Vec<_>>();
        assert_eq!(titles.len(), 2);
        for title in &titles {
            assert_eq!(title.attribute("aria-haspopup"), Some("menu"));
            assert_eq!(title.attribute("aria-expanded"), Some("false"));
            assert_eq!(title.attribute("data-base-ui-click-trigger"), Some(""));
        }
        assert_eq!(titles[0].attribute("data-dnd-sortable-handle"), None);
        assert_eq!(
            titles[1].attribute("data-dnd-sortable-handle"),
            Some("true")
        );
        assert!(
            !nodes
                .iter()
                .any(|node| node.has_class("record-column-menu")),
            "the reference renders no menu node while the column menu is closed: {html}"
        );
        let open = rendered_record_head_with_menu("name");
        let open_nodes = rendered_nodes(&open);
        let menus = open_nodes
            .iter()
            .filter(|node| {
                node.has_class("record-column-menu")
                    && node.attribute("aria-label") == Some(COLUMN_MENU_ARIA_LABEL)
            })
            .collect::<Vec<_>>();
        assert_eq!(menus.len(), 1, "{open}");
        assert!(
            menus[0].has_ancestor_class("record-table-column-field-0"),
            "the open menu must stay anchored inside its own header cell"
        );
        let cell = open_nodes
            .iter()
            .find(|node| {
                node.has_class("record-header-title")
                    && node.has_ancestor_class("record-table-column-field-0")
            })
            .expect("open column header title");
        assert_eq!(cell.attribute("aria-expanded"), Some("true"));
    }

    fn rendered_record_head_with_menu(open_field: &str) -> String {
        let owner = Owner::default();
        let open_field = open_field.to_string();
        owner.with(|| {
            let columns = RwSignal::new(vec![
                metadata_field("name", "FULL_NAME"),
                metadata_field("company", "RELATION"),
            ]);
            let can_merge = Memo::new(|_| true);
            let all_visible_selected = Memo::new(|_| false);
            let on_select_all = UnsyncCallback::new(|_: bool| {});
            let state = RecordTableState {
                columns,
                can_merge,
                selected_records: RwSignal::new(Vec::<Value>::new()),
                label_field_id: RwSignal::new(Some(String::from("name"))),
                focused_row: RwSignal::new(None),
            };
            Memo::new(move |_| {
                let drag = column_drag_fixture(columns);
                let (column_menu, add_column) = column_controls_fixture(columns);
                column_menu.open.set(Some(open_field.clone()));
                record_table_head(
                    state,
                    all_visible_selected,
                    on_select_all,
                    drag,
                    column_menu,
                    add_column,
                )
                .into_view()
                .to_html()
            })
            .get_untracked()
        })
    }

    #[test]
    fn the_column_menu_lists_only_the_actions_a_field_and_slot_allow() {
        let name = metadata_field("name", "FULL_NAME");
        let city = metadata_field("city", "VARCHAR");
        let emails = metadata_field("emails", "EMAILS");
        let address = metadata_field("address", "ADDRESS");
        let columns = vec![name.clone(), city.clone(), emails.clone(), address.clone()];
        let middle = column_menu_items(&emails, 2, &columns, true);
        assert_eq!(
            middle
                .iter()
                .map(|item| item.label.as_str())
                .collect::<Vec<_>>(),
            vec!["Filter", "Sort", "Move left", "Move right", "Hide"]
        );
        assert_eq!(middle[0].value, "filter:emails");
        assert_eq!(middle[1].value, "sort:emails");
        assert_eq!(middle[2].value, "move-left:2");
        assert_eq!(middle[3].value, "move-right:2");
        assert_eq!(middle[4].value, "hide:emails");
        assert_eq!(
            middle.iter().map(|item| item.accent).collect::<Vec<_>>(),
            vec!["default", "default", "separated", "default", "default"]
        );
        let second = column_menu_items(&city, 1, &columns, true);
        assert_eq!(
            second
                .iter()
                .map(|item| item.label.as_str())
                .collect::<Vec<_>>(),
            vec!["Filter", "Move right", "Hide"]
        );
        assert_eq!(second[1].accent, "separated");
        let last = column_menu_items(&address, 3, &columns, true);
        assert_eq!(
            last.iter()
                .map(|item| item.label.as_str())
                .collect::<Vec<_>>(),
            vec!["Filter", "Sort", "Move left", "Hide"]
        );
        let label_column = column_menu_items(&name, 0, &columns, false);
        assert_eq!(
            label_column
                .iter()
                .map(|item| item.label.as_str())
                .collect::<Vec<_>>(),
            vec!["Filter", "Sort"]
        );
        let single = column_menu_items(&city, 0, std::slice::from_ref(&city), true);
        assert_eq!(
            single
                .iter()
                .map(|item| item.label.as_str())
                .collect::<Vec<_>>(),
            vec!["Filter", "Hide"]
        );
        let not_movable = column_menu_items(&emails, 2, &columns, false);
        assert_eq!(
            not_movable
                .iter()
                .map(|item| item.label.as_str())
                .collect::<Vec<_>>(),
            vec!["Filter", "Sort"]
        );
    }

    #[test]
    fn the_column_menu_gates_filter_and_sort_on_their_own_field_rules() {
        let rich_text = metadata_field("raw", "RICH_TEXT");
        let tags = metadata_field("tagIds", "MULTI_SELECT");
        let relation = metadata_field("company", "RELATION");
        let mut linked = metadata_field("workspace", "RELATION");
        linked.relation = Some(RelationMetadata {
            relation_type: String::from("MANY_TO_ONE"),
            target_object_metadata: Box::new(company_metadata()),
        });
        let columns = vec![
            metadata_field("name", "FULL_NAME"),
            metadata_field("city", "VARCHAR"),
            rich_text.clone(),
            tags.clone(),
            linked.clone(),
        ];
        let unlisted = column_menu_items(&rich_text, 2, &columns, true);
        assert_eq!(
            unlisted
                .iter()
                .map(|item| item.label.as_str())
                .collect::<Vec<_>>(),
            vec!["Move left", "Move right", "Hide"]
        );
        assert_eq!(unlisted[0].accent, "default");
        let multi_select = column_menu_items(&tags, 3, &columns, true);
        assert_eq!(
            multi_select
                .iter()
                .map(|item| item.label.as_str())
                .collect::<Vec<_>>(),
            vec!["Filter", "Move left", "Move right", "Hide"]
        );
        assert_eq!(multi_select[1].accent, "separated");
        let relation_without_target = column_menu_items(&relation, 0, &columns, true);
        assert!(relation_without_target.is_empty());
        let many_to_one = column_menu_items(&linked, 4, &columns, true);
        assert_eq!(
            many_to_one
                .iter()
                .map(|item| item.label.as_str())
                .collect::<Vec<_>>(),
            vec!["Filter", "Sort", "Move left", "Hide"]
        );
        let mut inactive = metadata_field("archived", "TEXT");
        inactive.is_active = false;
        let mut hidden_system = metadata_field("position", "TEXT");
        hidden_system.is_system = true;
        let mut id_field = metadata_field("id", "UUID");
        id_field.is_system = true;
        for field in [inactive, hidden_system] {
            let probe = vec![
                metadata_field("name", "FULL_NAME"),
                field.clone(),
                metadata_field("city", "VARCHAR"),
            ];
            let labels = column_menu_items(&field, 1, &probe, true)
                .iter()
                .map(|item| item.label.clone())
                .collect::<Vec<_>>();
            assert_eq!(labels, vec!["Move right", "Hide"], "{}", field.name);
        }
        let id_probe = vec![
            metadata_field("name", "FULL_NAME"),
            id_field.clone(),
            metadata_field("city", "VARCHAR"),
        ];
        let id_labels = column_menu_items(&id_field, 1, &id_probe, true)
            .iter()
            .map(|item| item.label.clone())
            .collect::<Vec<_>>();
        assert_eq!(id_labels, vec!["Filter", "Move right", "Hide"]);
    }

    fn column_menu_recorder(
        columns: Vec<FieldMetadata>,
    ) -> (ColumnMenuState, RwSignal<Vec<String>>) {
        let events = RwSignal::new(Vec::<String>::new());
        let menu = ColumnMenuState {
            open: RwSignal::new(None::<String>),
            columns: RwSignal::new(columns),
            on_filter: Callback::new(move |field: FieldMetadata| {
                events.update(|seen| seen.push(format!("filter:{}", field.id)));
            }),
            on_sort: Callback::new(move |field: FieldMetadata| {
                events.update(|seen| seen.push(format!("sort:{}", field.id)));
            }),
            on_hide: Callback::new(move |id: String| {
                events.update(|seen| seen.push(format!("hide:{id}")));
            }),
            on_move: Callback::new(move |(index, offset): (usize, i32)| {
                events.update(|seen| seen.push(format!("move:({index},{offset})")));
            }),
        };
        (menu, events)
    }

    #[test]
    fn the_column_menu_routes_actions_and_keeps_the_menu_open_while_reordering() {
        let owner = Owner::default();
        owner.with(|| {
            let columns = vec![
                metadata_field("name", "FULL_NAME"),
                metadata_field("company", "RELATION"),
            ];
            let (menu, events) = column_menu_recorder(columns.clone());
            let field = columns[1].clone();
            run_column_menu_action("filter:company", &field, menu);
            run_column_menu_action("move-left:1", &field, menu);
            run_column_menu_action("hide:company", &field, menu);
            run_column_menu_action("unknown:company", &field, menu);
            assert_eq!(
                events.get_untracked(),
                vec!["filter:company", "move:(1,-1)", "hide:company"]
            );
            let select = column_menu_select(menu, field.clone());
            menu.open.set(Some(String::from("company")));
            select.run(String::from("move-right:1"));
            assert_eq!(menu.open.get_untracked().as_deref(), Some("company"));
            assert_eq!(
                events.get_untracked().last(),
                Some(&String::from("move:(1,1)"))
            );
            select.run(String::from("sort:company"));
            assert_eq!(menu.open.get_untracked(), None);
            assert_eq!(
                events.get_untracked().last(),
                Some(&String::from("sort:company"))
            );
        });
    }

    fn add_column_fixture(
        columns: Vec<FieldMetadata>,
    ) -> (AddColumnState, RwSignal<Vec<String>>, RwSignal<usize>) {
        let added = RwSignal::new(Vec::<String>::new());
        let customized = RwSignal::new(0_usize);
        let state = AddColumnState {
            open: RwSignal::new(false),
            query: RwSignal::new(String::new()),
            focused: RwSignal::new(0),
            options: Memo::new(move |_| columns.clone()),
            on_add: Callback::new(move |id: String| added.update(|seen| seen.push(id))),
            on_customize: Callback::new(move |_: ()| customized.update(|count| *count += 1)),
        };
        (state, added, customized)
    }

    #[test]
    fn the_add_column_picker_lists_fields_that_are_not_visible_yet() {
        let owner = Owner::default();
        owner.with(|| {
            let columns = vec![
                metadata_field("name", "FULL_NAME"),
                metadata_field("city", "VARCHAR"),
                metadata_field("tags", "RICH_TEXT"),
            ];
            let (state, _, _) = add_column_fixture(columns.clone());
            let html = Memo::new(move |_| add_column_picker(state).to_html()).get_untracked();
            let nodes = rendered_nodes(&html);
            let labels = nodes
                .iter()
                .filter(|node| node.has_class("record-column-add-option-label"))
                .count();
            assert_eq!(labels, 4);
            assert!(html.contains(">name</span>"), "{html}");
            assert!(html.contains(">city</span>"), "{html}");
            assert!(html.contains(">tags</span>"), "{html}");
            assert!(html.contains("Search fields"), "{html}");
            assert!(html.contains("Customize fields"), "{html}");
            assert!(!html.contains("record-column-add-empty"), "{html}");
            state.query.set("cit".to_string());
            let filtered = Memo::new(move |_| add_column_picker(state).to_html()).get_untracked();
            assert!(filtered.contains(">city</span>"), "{filtered}");
            assert!(!filtered.contains(">tags</span>"), "{filtered}");
            state.query.set("nothing".to_string());
            let empty = Memo::new(move |_| add_column_picker(state).to_html()).get_untracked();
            assert!(empty.contains("No results"), "{empty}");
            let (all_visible, _, _) = add_column_fixture(Vec::new());
            all_visible.query.set("nothing".to_string());
            let none_left =
                Memo::new(move |_| add_column_picker(all_visible).to_html()).get_untracked();
            assert!(
                none_left.contains("All fields are already visible"),
                "{none_left}"
            );
        });
    }

    fn add_column_tabindex_order(html: &str) -> Vec<String> {
        rendered_nodes(html)
            .iter()
            .filter(|node| node.has_class("record-column-add-option"))
            .map(|node| node.attribute("tabindex").unwrap_or("none").to_string())
            .collect()
    }

    #[test]
    fn the_add_column_popup_moves_the_focus_into_its_option_list() {
        let owner = Owner::default();
        owner.with(|| {
            let columns = vec![
                metadata_field("name", "FULL_NAME"),
                metadata_field("company", "RELATION"),
            ];
            let (state, _, _) = add_column_fixture(columns);
            let html = Memo::new(move |_| add_column_picker(state).to_html()).get_untracked();
            assert_eq!(
                add_column_tabindex_order(&html),
                vec!["0", "-1", "-1"],
                "the reference keeps exactly one tabbable row, the first option, and the rest at -1: {html}"
            );
            state.focused.set(2);
            let roved = Memo::new(move |_| add_column_picker(state).to_html()).get_untracked();
            assert_eq!(
                add_column_tabindex_order(&roved),
                vec!["-1", "-1", "0"],
                "the tabbable row follows the roving index onto the footer row: {roved}"
            );
            assert_eq!(
                add_column_next(0, 17, "ArrowDown"),
                Some(AddColumnStep::Item(1))
            );
            assert_eq!(
                add_column_next(16, 17, "ArrowDown"),
                Some(AddColumnStep::Item(0))
            );
            assert_eq!(
                add_column_next(0, 17, "ArrowUp"),
                Some(AddColumnStep::SearchField),
                "the reference steps from the first row up into the search field, not to the footer"
            );
            assert_eq!(
                add_column_next(1, 17, "ArrowUp"),
                Some(AddColumnStep::Item(0))
            );
            assert_eq!(
                add_column_next(16, 17, "ArrowUp"),
                Some(AddColumnStep::Item(15)),
                "the footer walks to the last row, it does not re-enter the field"
            );
            assert_eq!(
                add_column_entry(17, "ArrowDown"),
                Some(AddColumnStep::Item(0))
            );
            assert_eq!(
                add_column_entry(17, "ArrowUp"),
                Some(AddColumnStep::Item(16))
            );
        });
    }

    #[test]
    fn the_add_column_picker_adds_a_field_and_leaves_on_customize() {
        let owner = Owner::default();
        owner.with(|| {
            let columns = vec![metadata_field("city", "VARCHAR")];
            let (state, added, customized) = add_column_fixture(columns);
            state.on_add.run(String::from("city"));
            assert_eq!(added.get_untracked(), vec![String::from("city")]);
            state.open.set(true);
            state.on_customize.run(());
            state.open.set(false);
            assert_eq!(customized.get_untracked(), 1);
            assert!(!state.open.get_untracked());
        });
    }

    fn sort_picker_fixture(
        visible: Vec<FieldMetadata>,
        hidden: Vec<FieldMetadata>,
    ) -> (SortPickerState, RwSignal<Vec<(String, &'static str)>>) {
        let picked = RwSignal::new(Vec::<(String, &'static str)>::new());
        let state = SortPickerState {
            open: RwSignal::new(false),
            query: RwSignal::new(String::new()),
            direction: RwSignal::new(SORT_DIRECTION_ASC),
            direction_open: RwSignal::new(false),
            visible: Memo::new(move |_| visible.clone()),
            hidden: Memo::new(move |_| hidden.clone()),
            on_pick: Callback::new(move |pick: (String, &'static str)| {
                picked.update(|seen| seen.push(pick));
            }),
        };
        (state, picked)
    }

    #[test]
    fn only_the_sortable_field_types_reach_the_sort_popup() {
        let mut relation = metadata_field("company", "RELATION");
        relation.relation = Some(RelationMetadata {
            relation_type: String::from("MANY_TO_ONE"),
            target_object_metadata: Box::new(company_metadata()),
        });
        let mut position = metadata_field("position", "NUMBER");
        position.is_system = true;
        let sortable = vec![
            metadata_field("name", "FULL_NAME"),
            metadata_field("city", "TEXT"),
            metadata_field("createdAt", "DATE_TIME"),
            relation.clone(),
        ];
        for field in &sortable {
            assert!(field_is_sortable(field), "{} must sort", field.name);
        }
        let unsortable = vec![
            metadata_field("tags", "RICH_TEXT"),
            metadata_field("score", "VARCHAR"),
            metadata_field("id", "UUID"),
            position,
        ];
        for field in &unsortable {
            assert!(!field_is_sortable(field), "{} must not sort", field.name);
        }
        assert_eq!(sort_direction_label(SORT_DIRECTION_ASC), "Ascending");
        assert_eq!(sort_direction_label(SORT_DIRECTION_DESC), "Descending");
    }

    #[test]
    fn the_sort_popup_groups_visible_fields_before_hidden_ones() {
        let owner = Owner::default();
        owner.with(|| {
            let visible = vec![
                metadata_field("name", "FULL_NAME"),
                metadata_field("city", "TEXT"),
            ];
            let hidden = vec![
                metadata_field("createdAt", "DATE_TIME"),
                metadata_field("salary", "NUMBER"),
            ];
            let (state, _) = sort_picker_fixture(visible, hidden);
            let html = Memo::new(move |_| record_sort_picker(state).to_html()).get_untracked();
            let nodes = rendered_nodes(&html);
            let options = nodes
                .iter()
                .filter(|node| node.has_class("record-sort-option"))
                .count();
            assert_eq!(options, 4);
            assert!(html.contains("aria-label=\"Close\""), "{html}");
            assert!(html.contains("Ascending"), "{html}");
            assert!(html.contains("Search fields"), "{html}");
            assert!(html.contains("Visible fields"), "{html}");
            assert!(html.contains("Hidden fields"), "{html}");
            assert!(html.contains("visible-select-sort-0"), "{html}");
            assert!(html.contains("hidden-select-sort-1"), "{html}");
            let direction = nodes
                .iter()
                .find(|node| node.has_class("record-sort-direction"))
                .expect("direction control");
            assert_eq!(direction.tag, "button");
            assert_eq!(direction.attribute("aria-haspopup"), Some("dialog"));
            assert_eq!(direction.attribute("aria-expanded"), Some("false"));
            state.query.set("cit".to_string());
            let filtered = Memo::new(move |_| record_sort_picker(state).to_html()).get_untracked();
            assert!(filtered.contains(">city</span>"), "{filtered}");
            assert!(!filtered.contains(">name</span>"), "{filtered}");
            assert!(!filtered.contains("Hidden fields"), "{filtered}");
            state.query.set("nothing".to_string());
            let empty = Memo::new(move |_| record_sort_picker(state).to_html()).get_untracked();
            assert!(empty.contains("No results"), "{empty}");
        });
    }

    #[test]
    fn the_sort_popup_picks_the_field_with_the_selected_direction() {
        let owner = Owner::default();
        owner.with(|| {
            let (state, picked) = sort_picker_fixture(
                vec![metadata_field("name", "FULL_NAME")],
                vec![metadata_field("createdAt", "DATE_TIME")],
            );
            state
                .on_pick
                .run((String::from("name"), state.direction.get_untracked()));
            state.direction.set(SORT_DIRECTION_DESC);
            state
                .on_pick
                .run((String::from("createdAt"), state.direction.get_untracked()));
            assert_eq!(
                picked.get_untracked(),
                vec![
                    (String::from("name"), SORT_DIRECTION_ASC),
                    (String::from("createdAt"), SORT_DIRECTION_DESC),
                ]
            );
            state.open.set(true);
            state.query.set(String::from("creat"));
            let html = Memo::new(move |_| record_sort_picker(state).to_html()).get_untracked();
            assert!(html.contains("Descending"), "{html}");
            assert!(html.contains(">createdAt</span>"), "{html}");
            assert!(!html.contains("Visible fields"), "{html}");
        });
    }

    #[test]
    fn the_sort_trigger_label_sits_inside_the_popover_button() {
        let owner = Owner::default();
        owner.with(|| {
            let html = Memo::new(move |_| record_sort_trigger().to_html()).get_untracked();
            let nodes = rendered_nodes(&html);
            let label = nodes
                .iter()
                .find(|node| node.has_class("record-sort-trigger-label"))
                .expect("trigger label");
            assert_eq!(label.tag, "span");
            assert!(html.contains(">Sort</span>"), "{html}");
        });
    }

    fn filter_panel_fixture() -> FilterPanelState {
        FilterPanelState {
            open: RwSignal::new(false),
            search: RwSignal::new(String::new()),
            rules: RwSignal::new(vec![FilterRule {
                field: String::from("name"),
                operator: FilterOperator::Eq,
                value: String::new(),
            }]),
            fields: RwSignal::new(vec![metadata_field("name", "FULL_NAME")]),
            label: Callback::new(move |_: ()| String::from("Name")),
            on_apply: Callback::new(move |_: ()| {}),
            on_add_rule: Callback::new(move |_: ()| {}),
            on_change_rule: Callback::new(move |_: (usize, FilterRule)| {}),
            on_remove_rule: Callback::new(move |_: usize| {}),
        }
    }

    #[test]
    fn the_sort_popup_autofocuses_its_search_field() {
        let owner = Owner::default();
        owner.with(|| {
            let (state, _) = sort_picker_fixture(
                vec![metadata_field("name", "FULL_NAME")],
                vec![metadata_field("createdAt", "DATE_TIME")],
            );
            let html = Memo::new(move |_| record_sort_picker(state).to_html()).get_untracked();
            let input = html
                .split("<input")
                .nth(1)
                .and_then(|rest| rest.split('>').next())
                .unwrap_or("");
            assert!(
                input.contains("record-sort-search-input"),
                "the sort popup must expose the reference search field: {html}"
            );
            assert!(
                input.contains("autofocus"),
                "the reference focuses the sort search field when the popup opens: {html}"
            );
        });
    }

    #[test]
    fn the_empty_grid_keeps_the_column_header_row() {
        let owner = Owner::default();
        owner.with(|| {
            provide_context(RwSignal::new(front_ui::tokens::Scheme::Light));
            let table_state = RecordTableState {
                columns: RwSignal::new(vec![metadata_field("name", "FULL_NAME")]),
                can_merge: Memo::new(|_| false),
                selected_records: RwSignal::new(Vec::new()),
                label_field_id: RwSignal::new(None),
                focused_row: RwSignal::new(None),
            };
            let column_drag_state = ColumnDragState {
                head: NodeRef::new(),
                columns: RwSignal::new(Vec::new()),
                pending: RwSignal::new(None),
                drag: RwSignal::new(None),
                clone_slot: RwSignal::new(None),
                announcement: RwSignal::new(None),
                suppress_click: RwSignal::new(false),
                on_commit: Callback::new(|_: (usize, usize)| {}),
            };
            let column_menu = ColumnMenuState {
                open: RwSignal::new(None),
                columns: RwSignal::new(Vec::new()),
                on_filter: Callback::new(|_: FieldMetadata| {}),
                on_sort: Callback::new(|_: FieldMetadata| {}),
                on_hide: Callback::new(|_: String| {}),
                on_move: Callback::new(|_: (usize, i32)| {}),
            };
            let add_column = AddColumnState {
                open: RwSignal::new(false),
                query: RwSignal::new(String::new()),
                focused: RwSignal::new(0),
                options: Memo::new(|_| Vec::new()),
                on_add: Callback::new(|_: String| {}),
                on_customize: Callback::new(|_: ()| {}),
            };
            let empty = GridEmptyState {
                title: String::from("Add your first person"),
                subtitle: String::from("Use our API or add your first person manually"),
                placeholder: crate::record_empty_state::PlaceholderType::NoRecord,
                button: None,
            };
            let actions = GridEmptyStateActions {
                add_record: Callback::new(|_: ()| {}),
                go_to_settings: Callback::new(|_: ()| {}),
                remove_deleted_filter: Callback::new(|_: ()| {}),
            };
            let empty_for_table = empty.clone();
            let table = Memo::new(move |_| {
                record_grid_empty_body(
                    RecordViewType::Table,
                    table_state,
                    Memo::new(|_| false),
                    UnsyncCallback::new(|_: bool| {}),
                    column_drag_state,
                    column_menu,
                    add_column,
                    empty_for_table.clone(),
                    actions,
                )
                .to_html()
            })
            .get_untracked();
            assert!(
                table.contains("record-header-cell"),
                "the reference keeps the column header row above the empty state: {table}"
            );
            assert!(
                table.contains("Add your first person"),
                "the empty state must still render its title: {table}"
            );
            let board = Memo::new(move |_| {
                record_grid_empty_body(
                    RecordViewType::Kanban,
                    table_state,
                    Memo::new(|_| false),
                    UnsyncCallback::new(|_: bool| {}),
                    column_drag_state,
                    column_menu,
                    add_column,
                    empty.clone(),
                    actions,
                )
                .to_html()
            })
            .get_untracked();
            assert!(
                !board.contains("record-header-cell"),
                "only the table view carries a column header row: {board}"
            );
        });
    }

    #[test]
    fn the_filter_panel_renders_the_reference_header() {
        let owner = Owner::default();
        owner.with(|| {
            let state = filter_panel_fixture();
            let html =
                Memo::new(move |_| record_filter_panel(state.clone()).to_html()).get_untracked();
            let nodes = rendered_nodes(&html);
            let header = nodes
                .iter()
                .find(|node| node.has_class("record-filter-header"))
                .expect("the filter popover must open with the reference header row");
            assert_eq!(header.tag, "div");
            let close = nodes
                .iter()
                .find(|node| node.has_class("record-filter-close"))
                .expect("the filter header must carry the close control");
            assert_eq!(close.tag, "button");
            assert_eq!(
                close.attribute("aria-label"),
                Some("Close"),
                "the filter close control must expose the reference accessible name"
            );
            assert!(
                html.contains(">Filter</div>"),
                "the filter header must carry the reference title: {html}"
            );
            assert!(
                html.contains("stroke-width=\"2\""),
                "the reference close icon draws a 2px stroke: {html}"
            );
        });
    }

    #[test]
    fn the_filter_panel_autofocuses_the_search_field() {
        let owner = Owner::default();
        owner.with(|| {
            let state = filter_panel_fixture();
            let html =
                Memo::new(move |_| record_filter_panel(state.clone()).to_html()).get_untracked();
            let nodes = rendered_nodes(&html);
            let search = nodes
                .iter()
                .find(|node| node.has_class("t-input"))
                .expect("the filter panel must expose the search field");
            assert!(
                html.contains("<input autofocus"),
                "the reference focuses the filter search field when the dropdown opens: {html}"
            );
            assert!(
                search
                    .attribute("placeholder")
                    .is_some_and(|value| value.contains("Name")),
                "the filter search field must be labelled by the record label identifier"
            );
            assert!(html.contains("Add filter"), "{html}");
            assert!(html.contains(">Apply</button>"), "{html}");
        });
    }

    #[test]
    fn the_filter_cta_css_carries_the_reference_geometry() {
        let css = include_str!("../assets/record-filters.css");
        assert!(
            css.contains("\n  width: 322px;\n"),
            "the reference filter dropdown measures 322px wide: {css}"
        );
        assert!(
            css.contains("\n  min-width: 322px;\n"),
            "the reference filter dropdown never shrinks below 322px: {css}"
        );
        assert!(
            css.contains("border-radius: 16px;"),
            "the reference filter panel rounds its corners at 16px: {css}"
        );
        assert!(
            css.contains("background: var(--t-background-transparent-medium);"),
            "the open filter trigger must carry the reference active background: {css}"
        );
        assert!(
            css.contains("color: var(--t-font-color-tertiary);"),
            "the reference close icon draws in the tertiary font colour: {css}"
        );
    }

    #[test]
    fn the_filter_cta_css_does_not_fade_the_panel() {
        let css = include_str!("../assets/record-filters.css");
        assert!(
            css.contains("transition: none;"),
            "the reference filter dropdown does not fade its panel: {css}"
        );
    }

    #[test]
    fn the_filter_cta_capture_matches_the_reference() {
        let reference: serde_json::Value = serde_json::from_str(include_str!(
            "../../../parity/ui-parity-2026-12-04/filter-cta-reference.json"
        ))
        .expect("the reference filter capture");
        let port: serde_json::Value = serde_json::from_str(include_str!(
            "../../../parity/ui-parity-2026-12-04/filter-cta-port.json"
        ))
        .expect("the port filter capture");

        assert_eq!(
            port["closed"]["triggerButton"]["rect"], reference["closed"]["triggerButton"]["rect"],
            "the filter trigger must keep the reference geometry"
        );
        for key in [
            "height",
            "padding",
            "borderRadius",
            "color",
            "backgroundColor",
            "fontSize",
            "fontWeight",
            "whiteSpace",
            "textAlign",
            "cursor",
            "transitionProperty",
            "transitionDuration",
            "transitionTimingFunction",
        ] {
            assert_eq!(
                port["closed"]["triggerButton"]["style"][key],
                reference["closed"]["triggerButton"]["style"][key],
                "the filter trigger {key} must match the reference"
            );
        }
        assert_eq!(
            port["openState"]["triggerButton"]["style"]["backgroundColor"],
            reference["openState"]["triggerButton"]["style"]["backgroundColor"],
            "the open filter trigger must carry the reference active background"
        );

        assert_eq!(
            port["openState"]["content"]["rect"]["w"],
            reference["openState"]["content"]["rect"]["w"],
            "the filter popover must be as wide as the reference dropdown"
        );
        assert_eq!(
            port["openState"]["content"]["rect"]["w"], 322.0,
            "the reference filter dropdown measures 322px wide"
        );
        assert_eq!(
            port["openState"]["content"]["rect"]["y"],
            reference["openState"]["content"]["rect"]["y"],
            "the filter popover must open at the reference offset below the trigger"
        );
        assert_eq!(
            port["openState"]["content"]["rect"]["y"], 87.5,
            "the reference filter dropdown opens 8px below the trigger"
        );
        for key in [
            "backgroundColor",
            "borderRadius",
            "boxShadow",
            "backdropFilter",
        ] {
            assert_eq!(
                port["openState"]["visual"]["style"][key],
                reference["openState"]["visual"]["style"][key],
                "the filter popover surface {key} must match the reference"
            );
        }
        assert_eq!(
            port["openState"]["visual"]["style"]["transition"], "none",
            "the reference filter dropdown does not fade its panel"
        );
        assert!(
            port["openingAnimations"]
                .as_array()
                .expect("opening animations")
                .is_empty(),
            "the filter popover must not animate on open"
        );
        assert_eq!(
            port["openState"]["focus"]["tag"], "input",
            "the filter popover must focus its search field on open"
        );
        assert_eq!(
            port["openState"]["focus"]["tag"], reference["openState"]["focus"]["tag"],
            "the filter popover focus entry must match the reference"
        );
        assert_eq!(
            port["openState"]["headerIcons"], reference["openState"]["headerIcons"],
            "the filter popover close icon must match the reference icon set"
        );
    }

    #[test]
    fn virtual_table_clamps_the_last_window_to_the_record_count() {
        let (start, end) = virtual_range(9_999 * ROW_HEIGHT, 600, 10_000);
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
            order_by(&object, Some(RecordSort::NameAsc)),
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
        let ascending = order_by(&person_metadata(), Some(RecordSort::NameAsc)).unwrap();
        assert_eq!(
            ascending,
            serde_json::json!([
                { "name": { "firstName": "AscNullsLast" } },
                { "name": { "lastName": "AscNullsLast" } },
                { "position": "AscNullsFirst" }
            ])
        );
        let descending = order_by(&person_metadata(), Some(RecordSort::NameDesc)).unwrap();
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
            order_by(&company_metadata(), Some(RecordSort::NameAsc)).unwrap(),
            serde_json::json!([{"name": "AscNullsLast"}, {"position": "AscNullsFirst"}])
        );
        assert_eq!(
            order_by(&company_metadata(), Some(RecordSort::NameDesc)).unwrap(),
            serde_json::json!([{"name": "DescNullsLast"}, {"position": "AscNullsFirst"}])
        );
    }

    #[test]
    fn a_sortless_view_orders_by_position_only() {
        assert_eq!(
            order_by(&company_metadata(), None).unwrap(),
            serde_json::json!([{"position": "AscNullsFirst"}])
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
            order_by(&note, Some(RecordSort::Newest)).unwrap(),
            serde_json::json!([{"createdAt": "DescNullsLast"}])
        );
        assert_eq!(
            order_by(&note, Some(RecordSort::Oldest)).unwrap(),
            serde_json::json!([{"createdAt": "AscNullsLast"}])
        );
    }

    #[test]
    fn event_registration_reuses_the_loading_filter_and_order() {
        let person = person_metadata();
        let order_by = order_by(&person, Some(RecordSort::NameDesc));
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
            order_by(&person_metadata(), Some(RecordSort::NameAsc)).unwrap(),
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
            order_by(&company_metadata(), Some(RecordSort::NameDesc)).unwrap(),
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
            order_by(&company, Some(RecordSort::Newest)).unwrap(),
            serde_json::json!([
                {"createdAt": "DescNullsLast"},
                {"position": "AscNullsFirst"}
            ])
        );
        assert_eq!(
            order_by(&company, Some(RecordSort::Oldest)).unwrap(),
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
            order_by(&note, Some(RecordSort::NameAsc)).unwrap(),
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
            order_by(&application, Some(RecordSort::NameAsc)).unwrap(),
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

    #[test]
    fn the_loading_state_renders_skeleton_rows_instead_of_a_text_label() {
        let owner = Owner::default();
        let html = owner.with(|| {
            let columns = RwSignal::new(vec![
                metadata_field("name", "FULL_NAME"),
                metadata_field("company", "RELATION"),
            ]);
            let state = RecordTableState {
                columns,
                can_merge: Memo::new(|_| true),
                selected_records: RwSignal::new(Vec::<Value>::new()),
                label_field_id: RwSignal::new(Some(String::from("name"))),
                focused_row: RwSignal::new(None),
            };
            Memo::new(move |_| {
                view! {
                    <div class="record-loading record-table-skeleton-host">
                        <div
                            class="record-table record-table-skeleton"
                            aria-busy="true"
                        >
                            <div class="record-table-body record-table-skeleton-body">
                                {(0..RECORD_TABLE_SKELETON_ROW_COUNT)
                                    .map(|index| record_table_skeleton_row(state, index))
                                    .collect_view()}
                            </div>
                        </div>
                    </div>
                }
                .into_view()
                .to_html()
            })
            .get_untracked()
        });
        let nodes = rendered_nodes(&html);
        let skeleton_rows: Vec<_> = nodes
            .iter()
            .filter(|node| node.has_class("record-table-skeleton-row"))
            .collect();
        assert_eq!(
            skeleton_rows.len(),
            RECORD_TABLE_SKELETON_ROW_COUNT,
            "the loading state fills a full virtual viewport of row slots"
        );
        assert!(
            nodes
                .iter()
                .all(|node| !node.has_class("record-table-skeleton-row")
                    || node.attribute("aria-hidden") == Some("true")),
            "skeleton rows are hidden from assistive technology"
        );
        assert!(
            nodes
                .iter()
                .any(|node| node.has_class("record-skeleton-block")),
            "each skeleton cell shows a shimmer block placeholder"
        );
        let table = nodes
            .iter()
            .find(|node| node.has_class("record-table-skeleton"))
            .expect("skeleton table");
        assert_eq!(
            table.attribute("aria-busy"),
            Some("true"),
            "the loading table announces itself as busy"
        );
        assert!(
            !html.contains("Loading records"),
            "the loading state shows row slots, not a text label"
        );
    }

    #[test]
    fn load_signature_only_moves_when_a_query_input_moves() {
        let rule = FilterRule {
            field: String::from("name"),
            operator: FilterOperator::Eq,
            value: String::from("Ada"),
        };
        let edited = FilterRule {
            value: String::from("Grace"),
            ..rule.clone()
        };
        let base = load_signature(
            "people",
            "",
            Some(RecordSort::NameAsc),
            std::slice::from_ref(&rule),
        );
        assert_eq!(
            base,
            load_signature(
                "people",
                "",
                Some(RecordSort::NameAsc),
                std::slice::from_ref(&rule)
            )
        );
        assert_ne!(
            base,
            load_signature(
                "companies",
                "",
                Some(RecordSort::NameAsc),
                std::slice::from_ref(&rule)
            )
        );
        assert_ne!(
            base,
            load_signature(
                "people",
                "ada",
                Some(RecordSort::NameAsc),
                std::slice::from_ref(&rule)
            )
        );
        assert_ne!(
            base,
            load_signature(
                "people",
                "",
                Some(RecordSort::NameDesc),
                std::slice::from_ref(&rule)
            )
        );
        assert_ne!(
            base,
            load_signature("people", "", Some(RecordSort::NameAsc), &[])
        );
        assert_ne!(
            base,
            load_signature("people", "", Some(RecordSort::NameAsc), &[edited])
        );
    }
}
