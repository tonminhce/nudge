use front_core::client::BrowserGraphQLClient;
use front_core::client::ClientError;
use front_core::client::Endpoint;
use front_core::client::GraphQLClient;
use front_core::client::RequestOptions;
use front_core::page_title::record_show_title;
use front_core::projection::FieldMetadata;
use front_core::projection::ObjectMetadata;
use front_ui::components::join_classes;
use front_ui::components::Button;
use front_ui::components::ButtonColor;
use front_ui::components::ButtonSize;
use front_ui::components::ButtonVariant;
use front_ui::components::Popover;
use front_ui::components::PopoverPlacement;
use front_ui::components::Skeleton;
use front_ui::components::Tooltip;
use front_ui::components::TooltipSide;
use front_ui::components::BUTTON_CLASS;
use front_ui::components::BUTTON_CONTENT_CLASS;
use front_ui::components::BUTTON_LABEL_CLASS;
use front_ui::components::ICON_BUTTON_CLASS;
use front_ui::components::ICON_BUTTON_ICON_CLASS;
use front_ui::icons::Icon;
use front_ui::icons::IconStroke;
use leptos::prelude::*;
use leptos_router::components::A;
use leptos_router::hooks::use_location;
use leptos_router::hooks::use_navigate;
use leptos_router::hooks::use_params_map;
use leptos_router::NavigateOptions;
use serde_json::json;
use serde_json::Value;
use std::collections::HashMap;
use std::collections::HashSet;

use crate::app::server_url;
use crate::app::spawn_scoped;
use crate::app::AuthState;
use crate::dashboard_settings::DashboardSettingsPanel;
use crate::dashboard_widget_body::FrontComponentWidgetBody;
use crate::dashboard_widget_body::RecordTableWidgetBody;
use crate::head::PageTitle;
#[cfg(target_arch = "wasm32")]
use crate::record_empty_state::bind_dom_listener;
use crate::record_empty_state::AnimatedPlaceholder;
use crate::record_empty_state::PlaceholderType;
use crate::records::WorkspaceMetadata;

const OPPORTUNITY_OBJECT: &str = "opportunity";
const DASHBOARD_OBJECT: &str = "dashboard";
const DASHBOARDS_QUERY: &str = "query FindManyDashboards($filter: DashboardFilterInput, $paging: CursorPaging) { dashboards(filter: $filter, paging: $paging) { edges { node { id title pageLayoutId } } } }";
const PAGE_LAYOUT_QUERY: &str = "query FindOnePageLayout($id: String!) { getPageLayout(id: $id) { id name type tabs { id title position layoutMode isActive widgets { id title type objectMetadataId gridPosition { column columnSpan row rowSpan } position { __typename ... on PageLayoutWidgetGridPosition { layoutMode row column rowSpan columnSpan } ... on PageLayoutWidgetVerticalListPosition { layoutMode index heightBehavior } ... on PageLayoutWidgetCanvasPosition { layoutMode } } configuration { __typename ... on BarChartConfiguration { configurationType layout aggregateFieldMetadataId aggregateOperation primaryAxisGroupByFieldMetadataId primaryAxisOrderBy axisNameDisplay timezone firstDayOfTheWeek color displayDataLabel displayLegend isCumulative } ... on LineChartConfiguration { configurationType aggregateFieldMetadataId aggregateOperation primaryAxisGroupByFieldMetadataId primaryAxisOrderBy axisNameDisplay timezone firstDayOfTheWeek color displayDataLabel displayLegend isStacked isCumulative primaryAxisDateGranularity } ... on PieChartConfiguration { configurationType aggregateFieldMetadataId aggregateOperation groupByFieldMetadataId timezone firstDayOfTheWeek color displayDataLabel displayLegend showCenterMetric orderBy } ... on AggregateChartConfiguration { configurationType aggregateFieldMetadataId aggregateOperation timezone firstDayOfTheWeek label prefix suffix } ... on IframeConfiguration { configurationType url } ... on StandaloneRichTextConfiguration { configurationType body { tiptap markdown } } ... on FrontComponentConfiguration { configurationType frontComponentId headerCommandMenuItemUniversalIdentifiers } ... on RecordTableConfiguration { configurationType viewId recordLimit isUIEditable } ... on FieldsConfiguration { configurationType viewId newFieldDefaultVisibility shouldAllowUserToSeeHiddenFields } ... on ViewConfiguration { configurationType } } } } } }";
const DASHBOARD_TYPE: &str = "DASHBOARD";
const GRID_TYPE: &str = "GRID";
const GRAPH_TYPE: &str = "GRAPH";
const IFRAME_TYPE: &str = "IFRAME";
const RICH_TEXT_TYPE: &str = "STANDALONE_RICH_TEXT";
const CHART_CONFIGURATIONS: &[&str] = &["PIE_CHART", "BAR_CHART", "LINE_CHART", "AGGREGATE_CHART"];
const HEADER_HIDDEN_TYPES: &[&str] = &[
    "STANDALONE_RICH_TEXT",
    "EMAIL_THREAD",
    "MESSAGE_CAMPAIGN_BODY",
    "MESSAGE_CAMPAIGN_DETAILS",
    "WORKFLOW",
    "WORKFLOW_VERSION",
    "WORKFLOW_RUN",
    "CHAT",
];
const IFRAME_SANDBOX: &str = "allow-scripts allow-forms allow-popups allow-same-origin";
const NO_DATA_LABEL: &str = "No Data";
const NO_DATA_TOOLTIP: &str = "No data available. Click edit to configure this widget.";
const INVALID_URL_LABEL: &str = "Invalid URL";
const INVALID_URL_TOOLTIP: &str = "Invalid URL. Click edit to configure this widget.";
const PLACEHOLDER_GEOMETRY: WidgetGeometry = WidgetGeometry {
    column: 0,
    column_span: 4,
    row: 0,
    row_span: 4,
};
const GRID_COLUMNS: i64 = 12;
const GRID_MIN_ROWS: i64 = 25;
const GRID_BUFFER_ROWS: i64 = 10;
const GRID_MARGIN_PX: f64 = 8.0;
const GRID_ROW_HEIGHT_PX: f64 = 55.0;
const GRID_PADDING_PX: f64 = 8.0;
const DRAFT_UUID_PREFIX: &str = "7da77a7a-0000-4000-8000-";
const CELL_ID_PREFIX: &str = "cell-";
const ACTION_EDIT_LABEL: &str = "Edit";
const ACTION_EDIT_TOOLTIP: &str = "Edit Dashboard";
const ACTION_SAVE_LABEL: &str = "Save";
const ACTION_SAVE_TOOLTIP: &str = "Save Dashboard";
const ACTION_CANCEL_LABEL: &str = "Cancel";
const ACTION_CANCEL_TOOLTIP: &str = "Cancel Edition";
const REMOVE_WIDGET_LABEL: &str = "Remove widget";
const NEW_TAB_LABEL: &str = "New Tab";
const MORE_TAB_LABEL: &str = "More";
const TAB_LIST_GAP_PX: f64 = 4.0;
const TAB_LIST_HORIZONTAL_PADDING_PX: f64 = 8.0;
const UNTITLED_TAB_LABEL: &str = "Untitled";
const PICKER_TITLE: &str = "New widget";
const PICKER_CHARTS_GROUP: &str = "Charts";
const PICKER_VIEWS_GROUP: &str = "Views";
const PICKER_OTHER_GROUP: &str = "Other";
const PICKER_FRONT_COMPONENTS_GROUP: &str = "Front Components";
const RECORD_TABLE_TYPE: &str = "RECORD_TABLE";
const FRONT_COMPONENT_TYPE: &str = "FRONT_COMPONENT";
const VIEW_TABLE_WIDGET: &str = "TABLE_WIDGET";
const VIEW_KANBAN_WIDGET: &str = "KANBAN_WIDGET";
const VIEW_LIST_WIDGET: &str = "LIST_WIDGET";
const VIEW_CALENDAR_WIDGET: &str = "CALENDAR_WIDGET";
const FRONT_COMPONENTS_QUERY: &str = "query FindManyFrontComponents { frontComponents { id name isHeadless widgetAvailability { pageLayoutType objectMetadataId } } }";
const CREATE_VIEW_MUTATION: &str =
    "mutation CreateView($input: CreateViewInput!) { createView(input: $input) { id } }";
const DESTROY_VIEW_MUTATION: &str = "mutation DestroyView($id: String!) { destroyView(id: $id) }";
const GET_VIEW_FIELDS_QUERY: &str = "query GetViewFields($viewId: String!) { getViewFields(viewId: $viewId) { id fieldMetadataId isVisible position size isActive } }";
const CREATE_VIEW_FIELDS_MUTATION: &str = "mutation CreateManyViewFields($inputs: [CreateViewFieldInput!]!) { createManyViewFields(inputs: $inputs) { id fieldMetadataId viewId isVisible position size isActive } }";
const FRONT_COMPONENT_TILE_ICON: &str = "apps";
const DASHBOARD_LAYOUT_TYPE: &str = "DASHBOARD";
const SAVE_ERROR_LABEL: &str = "Could not save the dashboard layout.";
const IFRAME_PICKER_LABEL: &str = "iFrame";
const IFRAME_PICKER_TITLE: &str = "Untitled iFrame";
const RICH_TEXT_PICKER_LABEL: &str = "Rich Text";
const RICH_TEXT_PICKER_TITLE: &str = "Untitled Rich Text";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WidgetSize {
    pub columns: i64,
    pub rows: i64,
}

#[derive(Clone, Copy, Debug)]
pub struct WidgetPickerItem {
    pub label: &'static str,
    pub title: &'static str,
    pub group: &'static str,
    pub widget_type: &'static str,
    pub configuration_type: &'static str,
    pub graph_key: &'static str,
    pub bar_layout: &'static str,
    pub icon: &'static str,
    pub rotate_icon: bool,
    pub view_type: &'static str,
}

const WIDGET_PICKER_ITEMS: &[WidgetPickerItem] = &[
    WidgetPickerItem {
        label: "Vertical Bar Chart",
        title: "Vertical Bar Chart",
        group: PICKER_CHARTS_GROUP,
        widget_type: GRAPH_TYPE,
        configuration_type: "BAR_CHART",
        graph_key: "VERTICAL_BAR",
        bar_layout: "VERTICAL",
        icon: "chart-bar",
        rotate_icon: false,
        view_type: "",
    },
    WidgetPickerItem {
        label: "Horizontal Bar Chart",
        title: "Horizontal Bar Chart",
        group: PICKER_CHARTS_GROUP,
        widget_type: GRAPH_TYPE,
        configuration_type: "BAR_CHART",
        graph_key: "HORIZONTAL_BAR",
        bar_layout: "HORIZONTAL",
        icon: "chart-bar",
        rotate_icon: true,
        view_type: "",
    },
    WidgetPickerItem {
        label: "Line Chart",
        title: "Line Chart",
        group: PICKER_CHARTS_GROUP,
        widget_type: GRAPH_TYPE,
        configuration_type: "LINE_CHART",
        graph_key: "LINE_CHART",
        bar_layout: "VERTICAL",
        icon: "chart-line",
        rotate_icon: false,
        view_type: "",
    },
    WidgetPickerItem {
        label: "Pie Chart",
        title: "Pie Chart",
        group: PICKER_CHARTS_GROUP,
        widget_type: GRAPH_TYPE,
        configuration_type: "PIE_CHART",
        graph_key: "PIE_CHART",
        bar_layout: "VERTICAL",
        icon: "chart-pie",
        rotate_icon: false,
        view_type: "",
    },
    WidgetPickerItem {
        label: "Aggregate Chart",
        title: "Aggregate Chart",
        group: PICKER_CHARTS_GROUP,
        widget_type: GRAPH_TYPE,
        configuration_type: "AGGREGATE_CHART",
        graph_key: "AGGREGATE_CHART",
        bar_layout: "VERTICAL",
        icon: "sum",
        rotate_icon: false,
        view_type: "",
    },
    WidgetPickerItem {
        label: "Table",
        title: "",
        group: PICKER_VIEWS_GROUP,
        widget_type: RECORD_TABLE_TYPE,
        configuration_type: RECORD_TABLE_TYPE,
        graph_key: "",
        bar_layout: "",
        icon: "table",
        rotate_icon: false,
        view_type: VIEW_TABLE_WIDGET,
    },
    WidgetPickerItem {
        label: "Kanban",
        title: "",
        group: PICKER_VIEWS_GROUP,
        widget_type: RECORD_TABLE_TYPE,
        configuration_type: RECORD_TABLE_TYPE,
        graph_key: "",
        bar_layout: "",
        icon: "layout-kanban",
        rotate_icon: false,
        view_type: VIEW_KANBAN_WIDGET,
    },
    WidgetPickerItem {
        label: "List",
        title: "",
        group: PICKER_VIEWS_GROUP,
        widget_type: RECORD_TABLE_TYPE,
        configuration_type: RECORD_TABLE_TYPE,
        graph_key: "",
        bar_layout: "",
        icon: "list",
        rotate_icon: false,
        view_type: VIEW_LIST_WIDGET,
    },
    WidgetPickerItem {
        label: "Calendar",
        title: "",
        group: PICKER_VIEWS_GROUP,
        widget_type: RECORD_TABLE_TYPE,
        configuration_type: RECORD_TABLE_TYPE,
        graph_key: "",
        bar_layout: "",
        icon: "calendar",
        rotate_icon: false,
        view_type: VIEW_CALENDAR_WIDGET,
    },
    WidgetPickerItem {
        label: IFRAME_PICKER_LABEL,
        title: IFRAME_PICKER_TITLE,
        group: PICKER_OTHER_GROUP,
        widget_type: IFRAME_TYPE,
        configuration_type: "IFRAME",
        graph_key: "",
        bar_layout: "",
        icon: "frame",
        rotate_icon: false,
        view_type: "",
    },
    WidgetPickerItem {
        label: RICH_TEXT_PICKER_LABEL,
        title: RICH_TEXT_PICKER_TITLE,
        group: PICKER_OTHER_GROUP,
        widget_type: RICH_TEXT_TYPE,
        configuration_type: RICH_TEXT_TYPE,
        graph_key: "",
        bar_layout: "",
        icon: "align-box-left-top",
        rotate_icon: false,
        view_type: "",
    },
];

const RESIZE_HANDLE_AXES: [ResizeAxis; 8] = [
    ResizeAxis::N,
    ResizeAxis::S,
    ResizeAxis::E,
    ResizeAxis::W,
    ResizeAxis::NE,
    ResizeAxis::NW,
    ResizeAxis::SE,
    ResizeAxis::SW,
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WidgetGeometry {
    pub column: i64,
    pub column_span: i64,
    pub row: i64,
    pub row_span: i64,
}

impl WidgetGeometry {
    fn placement(&self) -> String {
        format!(
            "--widget-column-start: {};--widget-column-span: {};--widget-row-start: {};--widget-row-span: {}",
            self.column + 1,
            self.column_span.max(1),
            self.row + 1,
            self.row_span.max(1)
        )
    }

    pub fn clamped_to_grid(self) -> WidgetGeometry {
        let columns = self.column_span.clamp(1, GRID_COLUMNS);
        WidgetGeometry {
            column: self.column.clamp(0, GRID_COLUMNS - columns),
            column_span: columns,
            row: self.row.max(0),
            row_span: self.row_span.max(1),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ResizeAxis {
    N,
    S,
    E,
    W,
    NE,
    NW,
    SE,
    SW,
}

impl ResizeAxis {
    pub fn as_str(self) -> &'static str {
        match self {
            ResizeAxis::N => "n",
            ResizeAxis::S => "s",
            ResizeAxis::E => "e",
            ResizeAxis::W => "w",
            ResizeAxis::NE => "ne",
            ResizeAxis::NW => "nw",
            ResizeAxis::SE => "se",
            ResizeAxis::SW => "sw",
        }
    }

    fn moves_west(self) -> bool {
        matches!(self, ResizeAxis::W | ResizeAxis::NW | ResizeAxis::SW)
    }

    fn moves_east(self) -> bool {
        matches!(self, ResizeAxis::E | ResizeAxis::NE | ResizeAxis::SE)
    }

    fn moves_north(self) -> bool {
        matches!(self, ResizeAxis::N | ResizeAxis::NW | ResizeAxis::NE)
    }

    fn moves_south(self) -> bool {
        matches!(self, ResizeAxis::S | ResizeAxis::SW | ResizeAxis::SE)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct GridInteraction {
    pub widget_id: String,
    pub axis: Option<ResizeAxis>,
    pub origin: WidgetGeometry,
    pub pointer_x: f64,
    pub pointer_y: f64,
    pub column_step: f64,
    pub row_step: f64,
    pub minimum: WidgetSize,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GridStep {
    pub column_step: f64,
    pub row_step: f64,
}

pub fn grid_step(container_width: f64) -> GridStep {
    let inner = (container_width - 2.0 * GRID_PADDING_PX).max(0.0);
    let columns = GRID_COLUMNS as f64;
    GridStep {
        column_step: (inner - GRID_MARGIN_PX * (columns + 1.0)) / columns,
        row_step: GRID_ROW_HEIGHT_PX + GRID_MARGIN_PX,
    }
}

pub fn configuration_type_of(configuration: &Value) -> &str {
    configuration["configurationType"]
        .as_str()
        .unwrap_or_default()
}

pub fn widget_size(widget_type: &str, configuration_type: &str) -> (WidgetSize, WidgetSize) {
    let by_type = match widget_type {
        IFRAME_TYPE => Some(((6, 6), (4, 5))),
        RICH_TEXT_TYPE => Some(((4, 4), (2, 2))),
        RECORD_TABLE_TYPE => Some(((6, 6), (4, 3))),
        FRONT_COMPONENT_TYPE => Some(((8, 8), (4, 4))),
        _ => None,
    };
    let by_configuration = match configuration_type {
        "PIE_CHART" => Some(((4, 4), (3, 4))),
        "LINE_CHART" => Some(((6, 10), (4, 4))),
        "AGGREGATE_CHART" => Some(((2, 2), (2, 2))),
        "BAR_CHART" => Some(((6, 6), (4, 4))),
        _ => None,
    };
    let ((default_columns, default_rows), (minimum_columns, minimum_rows)) =
        by_type.or(by_configuration).unwrap_or(((4, 4), (2, 2)));
    (
        WidgetSize {
            columns: default_columns,
            rows: default_rows,
        },
        WidgetSize {
            columns: minimum_columns,
            rows: minimum_rows,
        },
    )
}

pub fn default_widget_position(
    dragged_area: Option<WidgetGeometry>,
    default: WidgetSize,
    minimum: WidgetSize,
) -> WidgetGeometry {
    match dragged_area {
        Some(area) => WidgetGeometry {
            column: area.column,
            row: area.row.max(0),
            column_span: area.column_span.max(minimum.columns),
            row_span: area.row_span.max(minimum.rows),
        }
        .clamped_to_grid(),
        None => WidgetGeometry {
            column: 0,
            row: 0,
            column_span: default.columns,
            row_span: default.rows,
        },
    }
}

pub fn pending_placeholder_geometry(area: WidgetGeometry) -> WidgetGeometry {
    let (default, _) = widget_size("", "");
    WidgetGeometry {
        column: area.column,
        row: area.row,
        column_span: area.column_span.max(default.columns),
        row_span: area.row_span.max(default.rows),
    }
}

pub fn total_grid_rows(widgets: &[DashboardWidget]) -> i64 {
    let content_rows = widgets
        .iter()
        .map(|widget| widget.geometry.row + widget.geometry.row_span.max(1))
        .max()
        .unwrap_or(0);
    GRID_MIN_ROWS.max(content_rows + GRID_BUFFER_ROWS)
}

pub fn overlay_cell_count(rows: i64, columns: i64) -> usize {
    (rows.max(0) * columns.max(1)) as usize
}

pub fn cell_geometry(index: usize, columns: i64) -> WidgetGeometry {
    let index = index as i64;
    let columns = columns.max(1);
    WidgetGeometry {
        column: index % columns,
        row: index / columns,
        column_span: 1,
        row_span: 1,
    }
}

pub fn cell_id(column: i64, row: i64) -> String {
    format!("{CELL_ID_PREFIX}{column}-{row}")
}

#[derive(Clone, Debug, PartialEq)]
pub struct GridItem {
    pub id: String,
    pub column: i64,
    pub column_span: i64,
    pub row: i64,
    pub row_span: i64,
    pub moved: bool,
}

impl GridItem {
    pub fn of(id: &str, geometry: WidgetGeometry) -> Self {
        Self {
            id: id.to_string(),
            column: geometry.column,
            column_span: geometry.column_span,
            row: geometry.row,
            row_span: geometry.row_span,
            moved: false,
        }
    }

    pub fn geometry(&self) -> WidgetGeometry {
        WidgetGeometry {
            column: self.column,
            column_span: self.column_span,
            row: self.row,
            row_span: self.row_span,
        }
    }
}

fn grid_collides(a: &GridItem, b: &GridItem) -> bool {
    if a.id == b.id {
        return false;
    }
    if a.column + a.column_span <= b.column {
        return false;
    }
    if a.column >= b.column + b.column_span {
        return false;
    }
    if a.row + a.row_span <= b.row {
        return false;
    }
    if a.row >= b.row + b.row_span {
        return false;
    }
    true
}

fn first_collision(items: &[GridItem], item: &GridItem) -> Option<usize> {
    items.iter().position(|other| grid_collides(other, item))
}

fn sort_indices_by_row_col(items: &[GridItem]) -> Vec<usize> {
    let mut order: Vec<usize> = (0..items.len()).collect();
    order.sort_by(|&a, &b| {
        items[a]
            .row
            .cmp(&items[b].row)
            .then(items[a].column.cmp(&items[b].column))
    });
    order
}

fn resolve_compaction_collision(items: &mut [GridItem], index: usize, move_to_row: i64) {
    items[index].row += 1;
    let height = items[index].row_span;
    let bumped_row = items[index].row;
    for other in index + 1..items.len() {
        if items[other].row > bumped_row + height {
            break;
        }
        let collides = grid_collides(&items[other], &items[index]);
        if collides {
            resolve_compaction_collision(items, other, move_to_row + height);
        }
    }
    items[index].row = move_to_row;
}

fn compact_item_vertical(
    sorted: &mut [GridItem],
    compare_with: &[GridItem],
    position: usize,
    max_y: i64,
) -> GridItem {
    let mut item = sorted[position].clone();
    item.column = item.column.max(0);
    item.row = item.row.max(0).min(max_y);
    while item.row > 0 && first_collision(compare_with, &item).is_none() {
        item.row -= 1;
    }
    while let Some(collision) = first_collision(compare_with, &item) {
        let move_to = compare_with[collision].row + compare_with[collision].row_span;
        if let Some(index) = sorted.iter().position(|candidate| candidate.id == item.id) {
            resolve_compaction_collision(sorted, index, move_to);
        }
        item.row = move_to;
    }
    item.row = item.row.max(0);
    item
}

pub fn compact_layout(items: &mut [GridItem]) {
    let order = sort_indices_by_row_col(items);
    let mut sorted: Vec<GridItem> = order.iter().map(|&index| items[index].clone()).collect();
    let mut compare_with: Vec<GridItem> = Vec::new();
    let mut placed: Vec<Option<GridItem>> = vec![None; items.len()];
    let mut max_y: i64 = 0;
    for position in 0..sorted.len() {
        let mut item = compact_item_vertical(&mut sorted, &compare_with, position, max_y);
        max_y = max_y.max(item.row + item.row_span);
        item.moved = false;
        placed[order[position]] = Some(item.clone());
        compare_with.push(item);
    }
    for (index, item) in placed.into_iter().enumerate() {
        if let Some(item) = item {
            items[index] = item;
        }
    }
}

#[cfg(any(target_arch = "wasm32", test))]
fn move_element(
    items: &mut Vec<GridItem>,
    index: usize,
    column: Option<i64>,
    row: Option<i64>,
    is_user_action: bool,
) {
    if let (Some(column), Some(row)) = (column, row) {
        if items[index].column == column && items[index].row == row {
            return;
        }
    }
    let old_row = items[index].row;
    if let Some(column) = column {
        items[index].column = column;
    }
    if let Some(row) = row {
        items[index].row = row;
    }
    items[index].moved = true;

    let moving_up = row.is_some_and(|row| old_row >= row);
    let mut order = sort_indices_by_row_col(items);
    if moving_up {
        order.reverse();
    }
    let dragged = items[index].clone();
    let collisions: Vec<usize> = order
        .into_iter()
        .filter(|&other| grid_collides(&items[other], &dragged))
        .collect();
    for other in collisions {
        if items[other].moved {
            continue;
        }
        move_element_away_from_collision(items, index, other, is_user_action);
    }
}

#[cfg(any(target_arch = "wasm32", test))]
fn move_element_away_from_collision(
    items: &mut Vec<GridItem>,
    collides_with: usize,
    item_to_move: usize,
    is_user_action: bool,
) {
    if is_user_action {
        let fake = GridItem {
            id: String::new(),
            column: items[item_to_move].column,
            column_span: items[item_to_move].column_span,
            row: (items[collides_with].row - items[item_to_move].row_span).max(0),
            row_span: items[item_to_move].row_span,
            moved: false,
        };
        match first_collision(items, &fake) {
            None => {
                move_element(items, item_to_move, None, Some(fake.row), false);
                return;
            }
            Some(first_index) => {
                let collision_north =
                    items[first_index].row + items[first_index].row_span > items[collides_with].row;
                if collision_north {
                    let row = items[item_to_move].row + 1;
                    move_element(items, item_to_move, None, Some(row), false);
                    return;
                }
            }
        }
    }
    let row = items[item_to_move].row + 1;
    move_element(items, item_to_move, None, Some(row), false);
}

pub fn correct_bounds(items: &mut [GridItem], columns: i64) {
    for item in items.iter_mut() {
        if item.column + item.column_span > columns {
            item.column = columns - item.column_span;
        }
        if item.column < 0 {
            item.column = 0;
            item.column_span = columns;
        }
        item.column = item.column.max(0);
        item.column_span = item.column_span.max(1);
    }
}

pub fn layout_items_of(widgets: &[DashboardWidget]) -> Vec<GridItem> {
    widgets
        .iter()
        .map(|widget| GridItem::of(&widget.id, widget.geometry))
        .collect()
}

pub fn apply_grid_items(widgets: &mut [DashboardWidget], items: &[GridItem]) {
    for (widget, item) in widgets.iter_mut().zip(items) {
        widget.geometry = item.geometry();
    }
}

#[cfg(any(target_arch = "wasm32", test))]
pub fn drag_widget_layout(
    widgets: &mut [DashboardWidget],
    dragged_id: &str,
    target: WidgetGeometry,
) {
    let Some(index) = widgets.iter().position(|widget| widget.id == dragged_id) else {
        return;
    };
    let mut items = layout_items_of(widgets);
    move_element(
        &mut items,
        index,
        Some(target.column),
        Some(target.row),
        true,
    );
    correct_bounds(&mut items, GRID_COLUMNS);
    compact_layout(&mut items);
    apply_grid_items(widgets, &items);
}

#[cfg(any(target_arch = "wasm32", test))]
pub fn resize_widget_layout(
    widgets: &mut [DashboardWidget],
    resized_id: &str,
    target: WidgetGeometry,
) {
    let mut items = layout_items_of(widgets);
    if let Some(index) = items.iter().position(|item| item.id == resized_id) {
        items[index] = GridItem::of(resized_id, target);
    }
    correct_bounds(&mut items, GRID_COLUMNS);
    compact_layout(&mut items);
    apply_grid_items(widgets, &items);
}

pub fn compact_widget_layout(widgets: &mut [DashboardWidget]) {
    let mut items = layout_items_of(widgets);
    correct_bounds(&mut items, GRID_COLUMNS);
    compact_layout(&mut items);
    apply_grid_items(widgets, &items);
}

fn clamp_span(value: i64, minimum: i64, maximum: i64) -> i64 {
    value.clamp(minimum, minimum.max(maximum))
}

pub fn interacted_geometry(
    interaction: &GridInteraction,
    pointer_x: f64,
    pointer_y: f64,
) -> WidgetGeometry {
    let origin = interaction.origin;
    let width = origin.column_span.max(1);
    let height = origin.row_span.max(1);
    let minimum = interaction.minimum;
    let delta_column =
        ((pointer_x - interaction.pointer_x) / interaction.column_step.max(1.0)).round() as i64;
    let delta_row =
        ((pointer_y - interaction.pointer_y) / interaction.row_step.max(1.0)).round() as i64;
    if interaction.axis.is_none() {
        return WidgetGeometry {
            column: clamp_span(origin.column + delta_column, 0, GRID_COLUMNS - width),
            row: (origin.row + delta_row).max(0),
            column_span: width,
            row_span: height,
        };
    }
    let axis = interaction.axis.unwrap_or(ResizeAxis::SE);
    let mut column = origin.column;
    let mut row = origin.row;
    let mut columns = width;
    let mut rows = height;
    if axis.moves_west() {
        let moved = clamp_span(
            origin.column + delta_column,
            0,
            origin.column + width - minimum.columns.max(1),
        );
        columns = width + (origin.column - moved);
        column = moved;
    }
    if axis.moves_east() {
        columns = clamp_span(
            width + delta_column,
            minimum.columns.max(1),
            GRID_COLUMNS - column,
        );
    }
    if axis.moves_north() {
        let moved = clamp_span(
            origin.row + delta_row,
            0,
            origin.row + height - minimum.rows.max(1),
        );
        rows = height + (origin.row - moved);
        row = moved;
    }
    if axis.moves_south() {
        rows = (height + delta_row).max(minimum.rows.max(1));
    }
    WidgetGeometry {
        column,
        row,
        column_span: columns,
        row_span: rows,
    }
}

pub fn browser_uuid() -> Option<String> {
    #[cfg(target_arch = "wasm32")]
    {
        web_sys::window()
            .and_then(|window| window.crypto().ok())
            .map(|crypto| crypto.random_uuid())
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        None
    }
}

pub fn draft_uuid(counter: i64) -> String {
    browser_uuid().unwrap_or_else(|| {
        format!(
            "{DRAFT_UUID_PREFIX}{:0>12}",
            counter.max(0).to_string().as_str()
        )
    })
}

pub fn apply_geometries(
    mut tabs: Vec<DashboardTab>,
    overrides: &HashMap<String, WidgetGeometry>,
) -> Vec<DashboardTab> {
    if overrides.is_empty() {
        return tabs;
    }
    for tab in &mut tabs {
        for widget in &mut tab.widgets {
            if let Some(geometry) = overrides.get(&widget.id) {
                widget.geometry = *geometry;
            }
        }
    }
    tabs
}

pub fn widget_title_for_item(item: &WidgetPickerItem, tabs: &[DashboardTab]) -> String {
    if item.graph_key.is_empty() {
        return item.title.to_string();
    }
    let existing = tabs
        .iter()
        .flat_map(|tab| tab.widgets.iter())
        .filter(|widget| current_graph_key(&widget.configuration) == Some(item.graph_key))
        .count();
    format!("{} {}", item.label, existing + 1)
}

pub fn current_graph_key(configuration: &Value) -> Option<&str> {
    let kind = configuration_type_of(configuration);
    match kind {
        "PIE_CHART" | "LINE_CHART" | "AGGREGATE_CHART" => Some(kind),
        "BAR_CHART" if configuration["layout"].as_str() == Some("HORIZONTAL") => {
            Some("HORIZONTAL_BAR")
        }
        "BAR_CHART" => Some("VERTICAL_BAR"),
        _ => None,
    }
}

pub fn widget_view_candidates(objects: &[ObjectMetadata]) -> Vec<&ObjectMetadata> {
    let mut candidates: Vec<&ObjectMetadata> = Vec::new();
    for name in ["company", OPPORTUNITY_OBJECT] {
        if let Some(object) = objects.iter().find(|object| object.name_singular == name) {
            candidates.push(object);
        }
    }
    let mut rest: Vec<&ObjectMetadata> =
        objects.iter().filter(|object| !object.is_system).collect();
    rest.sort_by(|first, second| first.label_plural.cmp(&second.label_plural));
    candidates.extend(rest);
    candidates
}

fn is_widget_group_by_field(field: &FieldMetadata) -> bool {
    field.is_active && field.field_type == "SELECT"
}

fn is_widget_calendar_field(field: &FieldMetadata) -> bool {
    if !field.is_active || (field.field_type != "DATE" && field.field_type != "DATE_TIME") {
        return false;
    }
    !(field.is_system && field.name != "createdAt" && field.name != "updatedAt")
}

fn default_group_by_field(object: &ObjectMetadata) -> Option<&FieldMetadata> {
    object
        .fields_list
        .iter()
        .find(|field| is_widget_group_by_field(field))
}

fn default_calendar_field(object: &ObjectMetadata) -> Option<&FieldMetadata> {
    object
        .fields_list
        .iter()
        .find(|field| is_widget_calendar_field(field))
}

pub fn record_table_layout_available(view_type: &str, object: &ObjectMetadata) -> bool {
    match view_type {
        VIEW_KANBAN_WIDGET => default_group_by_field(object).is_some(),
        VIEW_CALENDAR_WIDGET => default_calendar_field(object).is_some(),
        _ => true,
    }
}

pub fn view_layout_items(
    objects: &[ObjectMetadata],
) -> Vec<(&'static WidgetPickerItem, ObjectMetadata)> {
    let candidates = widget_view_candidates(objects);
    let mut items: Vec<(&'static WidgetPickerItem, ObjectMetadata)> = Vec::new();
    for item in WIDGET_PICKER_ITEMS
        .iter()
        .filter(|item| !item.view_type.is_empty())
    {
        if let Some(object) = candidates
            .iter()
            .copied()
            .find(|object| record_table_layout_available(item.view_type, object))
        {
            items.push((item, object.clone()));
        }
    }
    items
}

pub fn view_draft_input(view_id: &str, view_type: &str, object: &ObjectMetadata) -> Value {
    let mut input = json!({
        "id": view_id,
        "name": format!("{} Table", object.label_plural),
        "icon": object.icon.clone().unwrap_or_else(|| "IconTable".to_string()),
        "objectMetadataId": object.id,
        "type": view_type,
        "position": 0,
        "isCompact": false,
        "visibility": "WORKSPACE",
        "shouldHideEmptyGroups": false
    });
    let body = input.as_object_mut();
    let Some(body) = body else {
        return input;
    };
    if view_type == VIEW_KANBAN_WIDGET {
        if let Some(field) = default_group_by_field(object) {
            body.insert("mainGroupByFieldMetadataId".to_string(), json!(field.id));
        }
    }
    if view_type == VIEW_CALENDAR_WIDGET {
        body.insert("calendarLayout".to_string(), json!("MONTH"));
        if let Some(field) = default_calendar_field(object) {
            body.insert("calendarFieldMetadataId".to_string(), json!(field.id));
        }
    }
    input
}

#[derive(Clone, Debug, PartialEq)]
pub struct ViewDraft {
    pub input: Value,
    pub fields: Vec<Value>,
}

fn compare_widget_view_fields(
    first: &FieldMetadata,
    second: &FieldMetadata,
    label_identifier_field_id: &str,
) -> std::cmp::Ordering {
    use std::cmp::Ordering;

    if first.id == second.id {
        return Ordering::Equal;
    }
    if first.id == label_identifier_field_id {
        return Ordering::Less;
    }
    if second.id == label_identifier_field_id {
        return Ordering::Greater;
    }
    let first_reverse_relation = first.field_type == "RELATION"
        && first
            .relation
            .as_ref()
            .is_some_and(|relation| relation.relation_type == "ONE_TO_MANY");
    let second_reverse_relation = second.field_type == "RELATION"
        && second
            .relation
            .as_ref()
            .is_some_and(|relation| relation.relation_type == "ONE_TO_MANY");
    match first_reverse_relation.cmp(&second_reverse_relation) {
        Ordering::Equal => {}
        ordering => return ordering,
    }
    let first_relation = first.field_type == "RELATION";
    let second_relation = second.field_type == "RELATION";
    first_relation.cmp(&second_relation)
}

pub fn view_field_inputs(view_id: &str, object: &ObjectMetadata) -> Vec<Value> {
    let label_identifier_field_id = object
        .label_identifier_field()
        .map(|field| field.id.as_str())
        .unwrap_or_default();
    let mut fields: Vec<&FieldMetadata> = object
        .fields_list
        .iter()
        .filter(|field| {
            field.is_active && (field.id == label_identifier_field_id || !field.is_system)
        })
        .collect();
    fields.sort_by(|first, second| {
        compare_widget_view_fields(first, second, label_identifier_field_id)
    });
    fields
        .into_iter()
        .enumerate()
        .map(|(index, field)| {
            let id = browser_uuid().unwrap_or_else(|| draft_uuid(index as i64 + 1));
            json!({
                "id": id,
                "viewId": view_id,
                "fieldMetadataId": field.id,
                "isVisible": index < 6,
                "position": index,
                "size": 180,
                "isCanonical": true,
                "aggregateOperation": null
            })
        })
        .collect()
}

pub fn widget_view_id(widget: &DashboardWidget) -> Option<&str> {
    if widget.widget_type != RECORD_TABLE_TYPE {
        return None;
    }
    widget
        .configuration
        .get("viewId")
        .and_then(Value::as_str)
        .filter(|view_id| !view_id.is_empty())
}

pub fn pending_view_creations(
    draft: &[DashboardTab],
    persisted: &[DashboardTab],
) -> Vec<ViewDraft> {
    let mut views = Vec::new();
    for widget in draft.iter().flat_map(|tab| tab.widgets.iter()) {
        let Some(view_id) = widget_view_id(widget) else {
            continue;
        };
        let Some(view_draft) = widget.view_draft.as_ref() else {
            continue;
        };
        let unchanged = persisted
            .iter()
            .flat_map(|tab| tab.widgets.iter())
            .any(|other| other.id == widget.id && widget_view_id(other) == Some(view_id));
        if unchanged {
            continue;
        }
        views.push(view_draft.clone());
    }
    views
}

pub fn pending_view_destroys(draft: &[DashboardTab], persisted: &[DashboardTab]) -> Vec<String> {
    let mut destroys = Vec::new();
    let mut push = |view_id: &str| {
        if !view_id.is_empty() && !destroys.iter().any(|existing| existing == view_id) {
            destroys.push(view_id.to_string());
        }
    };
    for widget in draft.iter().flat_map(|tab| tab.widgets.iter()) {
        let Some(view_id) = widget_view_id(widget) else {
            continue;
        };
        let persisted_view_id = persisted
            .iter()
            .flat_map(|tab| tab.widgets.iter())
            .find(|other| other.id == widget.id)
            .and_then(widget_view_id);
        if let Some(persisted_view_id) = persisted_view_id {
            if persisted_view_id != view_id {
                push(persisted_view_id);
            }
        }
    }
    let draft_widget_ids: HashSet<&str> = draft
        .iter()
        .flat_map(|tab| tab.widgets.iter())
        .map(|widget| widget.id.as_str())
        .collect();
    for widget in persisted.iter().flat_map(|tab| tab.widgets.iter()) {
        if draft_widget_ids.contains(widget.id.as_str()) {
            continue;
        }
        if let Some(view_id) = widget_view_id(widget) {
            push(view_id);
        }
    }
    destroys
}

pub fn front_components_in_picker(data: &Value) -> Vec<(String, String)> {
    data.get("frontComponents")
        .and_then(Value::as_array)
        .map(|entries| {
            entries
                .iter()
                .filter(|component| {
                    component.get("isHeadless").and_then(Value::as_bool) != Some(true)
                })
                .filter(|component| {
                    component
                        .get("widgetAvailability")
                        .and_then(Value::as_array)
                        .is_some_and(|entries| {
                            entries.iter().any(|entry| {
                                entry.get("pageLayoutType").and_then(Value::as_str)
                                    == Some(DASHBOARD_LAYOUT_TYPE)
                                    && entry
                                        .get("objectMetadataId")
                                        .and_then(Value::as_str)
                                        .is_none()
                            })
                        })
                })
                .filter_map(|component| {
                    let id = component.get("id").and_then(Value::as_str)?;
                    let name = component.get("name").and_then(Value::as_str)?;
                    Some((id.to_string(), name.to_string()))
                })
                .collect()
        })
        .unwrap_or_default()
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct ChartDefaults {
    pub object_metadata_id: String,
    pub aggregate_field_metadata_id: String,
    pub group_by_field_metadata_id: String,
    pub timezone: Option<String>,
    pub first_day_of_the_week: Option<i64>,
}

pub fn chart_defaults_from_objects(objects: &[ObjectMetadata]) -> ChartDefaults {
    let Some(opportunity) = objects
        .iter()
        .find(|object| object.name_singular == OPPORTUNITY_OBJECT)
    else {
        return ChartDefaults::default();
    };
    let field_id = |name: &str| {
        opportunity
            .fields_list
            .iter()
            .find(|field| field.name == name)
            .map(|field| field.id.clone())
            .unwrap_or_default()
    };
    ChartDefaults {
        object_metadata_id: opportunity.id.clone(),
        aggregate_field_metadata_id: field_id("amount"),
        group_by_field_metadata_id: field_id("stage"),
        timezone: None,
        first_day_of_the_week: None,
    }
}

pub fn chart_user_preferences(user: &Value) -> (Option<String>, Option<i64>) {
    let member = &user["workspaceMember"];
    let timezone = member
        .get("timeZone")
        .and_then(Value::as_str)
        .map(str::to_string);
    let first_day_of_the_week = member
        .get("calendarStartDay")
        .and_then(Value::as_f64)
        .map(|day| day as i64);
    (timezone, first_day_of_the_week)
}

pub fn default_widget_configuration(item: &WidgetPickerItem, defaults: &ChartDefaults) -> Value {
    if item.widget_type == IFRAME_TYPE {
        return json!({
            "__typename": "IframeConfiguration",
            "configurationType": "IFRAME",
            "url": null
        });
    }
    if item.widget_type == RICH_TEXT_TYPE {
        return json!({
            "__typename": "StandaloneRichTextConfiguration",
            "configurationType": RICH_TEXT_TYPE,
            "body": { "tiptap": "", "markdown": null }
        });
    }
    let mut configuration = json!({
        "__typename": "BarChartConfiguration",
        "configurationType": "BAR_CHART",
        "layout": item.bar_layout,
        "displayDataLabel": true,
        "displayLegend": true,
        "color": "auto",
        "primaryAxisGroupByFieldMetadataId": defaults.group_by_field_metadata_id,
        "aggregateFieldMetadataId": defaults.aggregate_field_metadata_id,
        "aggregateOperation": "SUM",
        "primaryAxisOrderBy": "FIELD_POSITION_ASC",
        "axisNameDisplay": "NONE",
        "timezone": defaults.timezone,
        "firstDayOfTheWeek": defaults.first_day_of_the_week
    });
    let typename = match item.configuration_type {
        "PIE_CHART" => "PieChartConfiguration",
        "LINE_CHART" => "LineChartConfiguration",
        "AGGREGATE_CHART" => "AggregateChartConfiguration",
        _ => "BarChartConfiguration",
    };
    let body = configuration.as_object_mut();
    let Some(body) = body else {
        return configuration;
    };
    body.insert("__typename".to_string(), json!(typename));
    body.insert(
        "configurationType".to_string(),
        json!(item.configuration_type),
    );
    if item.configuration_type == "PIE_CHART" {
        body.insert(
            "groupByFieldMetadataId".to_string(),
            json!(defaults.group_by_field_metadata_id),
        );
        body.insert("orderBy".to_string(), json!("FIELD_POSITION_ASC"));
    }
    configuration
}

pub fn widget_position_input(geometry: WidgetGeometry) -> Value {
    json!({
        "layoutMode": GRID_TYPE,
        "row": geometry.row,
        "column": geometry.column,
        "rowSpan": geometry.row_span,
        "columnSpan": geometry.column_span
    })
}

pub fn widget_input_body(widget: &DashboardWidget, tab_id: &str) -> Value {
    let mut body = json!({
        "id": widget.id,
        "pageLayoutTabId": tab_id,
        "title": widget.title,
        "type": widget.widget_type,
        "configuration": widget.configuration,
        "position": widget_position_input(widget.geometry)
    });
    if !widget.object_metadata_id.is_empty() {
        body["objectMetadataId"] = json!(widget.object_metadata_id);
    }
    body
}

pub fn widget_from_picker(
    item: &WidgetPickerItem,
    tabs: &[DashboardTab],
    dragged_area: Option<WidgetGeometry>,
    id: String,
    defaults: &ChartDefaults,
) -> DashboardWidget {
    let (default_size, minimum) = widget_size(item.widget_type, item.configuration_type);
    DashboardWidget {
        id,
        title: widget_title_for_item(item, tabs),
        widget_type: item.widget_type.to_string(),
        object_metadata_id: String::new(),
        configuration: default_widget_configuration(item, defaults),
        geometry: default_widget_position(dragged_area, default_size, minimum),
        view_draft: None,
    }
}

pub fn view_widget_from_picker(
    item: &WidgetPickerItem,
    object: &ObjectMetadata,
    dragged_area: Option<WidgetGeometry>,
    id: String,
    view_id: String,
) -> DashboardWidget {
    let (default_size, minimum) = widget_size(item.widget_type, item.configuration_type);
    let view_draft = ViewDraft {
        input: view_draft_input(&view_id, item.view_type, object),
        fields: view_field_inputs(&view_id, object),
    };
    DashboardWidget {
        id,
        title: object.label_plural.clone(),
        widget_type: item.widget_type.to_string(),
        object_metadata_id: object.id.clone(),
        configuration: json!({
            "configurationType": RECORD_TABLE_TYPE,
            "isUIEditable": false,
            "viewId": view_id
        }),
        geometry: default_widget_position(dragged_area, default_size, minimum),
        view_draft: Some(view_draft),
    }
}

pub fn front_component_widget(
    id: String,
    component_id: &str,
    name: &str,
    dragged_area: Option<WidgetGeometry>,
) -> DashboardWidget {
    let (default_size, minimum) = widget_size(FRONT_COMPONENT_TYPE, "");
    DashboardWidget {
        id,
        title: name.to_string(),
        widget_type: FRONT_COMPONENT_TYPE.to_string(),
        object_metadata_id: String::new(),
        configuration: json!({
            "__typename": "FrontComponentConfiguration",
            "configurationType": FRONT_COMPONENT_TYPE,
            "frontComponentId": component_id
        }),
        geometry: default_widget_position(dragged_area, default_size, minimum),
        view_draft: None,
    }
}

pub fn parse_cell_id(id: &str) -> Option<WidgetGeometry> {
    let (column, row) = id.strip_prefix(CELL_ID_PREFIX)?.split_once('-')?;
    Some(WidgetGeometry {
        column: column.parse().ok()?,
        row: row.parse().ok()?,
        column_span: 1,
        row_span: 1,
    })
}

const BULK_SAVE_MUTATION: &str = "mutation UpdatePageLayoutWithTabsAndWidgets($id: String!, $input: UpdatePageLayoutWithTabsInput!) { updatePageLayoutWithTabsAndWidgets(id: $id, input: $input) { id } }";

pub fn route_tab_id(hash: &str) -> String {
    hash.replacen('#', "", 1)
        .split('/')
        .next()
        .unwrap_or_default()
        .to_string()
}

pub fn view_tab_id(viewed: &str, active: &str) -> String {
    if viewed.is_empty() {
        active.to_string()
    } else {
        viewed.to_string()
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum SettingsPage {
    Tab { tab_id: String },
    Widget { widget_id: String },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TabSettingsFlags {
    pub index: usize,
    pub can_move_left: bool,
    pub can_move_right: bool,
    pub can_delete: bool,
    pub is_reset_disabled: bool,
    pub can_set_as_pinned: bool,
    pub can_unpin: bool,
}

pub fn tab_settings_flags(tabs: &[DashboardTab], tab_id: &str) -> Option<TabSettingsFlags> {
    let index = tabs.iter().position(|tab| tab.id == tab_id)?;
    let count = tabs.len();
    Some(TabSettingsFlags {
        index,
        can_move_left: index > 0,
        can_move_right: index < count.saturating_sub(1),
        can_delete: count > 1,
        is_reset_disabled: true,
        can_set_as_pinned: false,
        can_unpin: false,
    })
}

pub fn copy_suffix(title: &str) -> String {
    if title.is_empty() || title.to_lowercase().ends_with("(copy)") {
        return title.to_string();
    }
    format!("{title} (Copy)")
}

#[derive(Clone, Copy)]
pub struct DashboardEditState {
    tabs: RwSignal<Vec<DashboardTab>>,
    persisted: RwSignal<Vec<DashboardTab>>,
    active_tab_id: RwSignal<String>,
    editing: RwSignal<bool>,
    geometries: RwSignal<HashMap<String, WidgetGeometry>>,
    dragging_id: RwSignal<Option<String>>,
    resizing_id: RwSignal<Option<String>>,
    hovered_id: RwSignal<Option<String>>,
    interaction: RwSignal<Option<GridInteraction>>,
    dragged_area: RwSignal<Option<WidgetGeometry>>,
    selected_cell: RwSignal<Option<String>>,
    picker_open: RwSignal<bool>,
    saving: RwSignal<bool>,
    message: RwSignal<Option<String>>,
    counter: RwSignal<i64>,
    layout_id: RwSignal<String>,
    layout_name: RwSignal<String>,
    layout_type: RwSignal<String>,
    token: RwSignal<String>,
    viewed_tab: RwSignal<String>,
    route_tab: RwSignal<String>,
    focused_tab: RwSignal<Option<usize>>,
    tab_widths: RwSignal<Vec<f64>>,
    list_width: RwSignal<f64>,
    more_width: RwSignal<f64>,
    add_width: RwSignal<f64>,
    overflow_open: RwSignal<bool>,
    route_sink: RwSignal<Option<Callback<(String, bool)>>>,
    chart_defaults: RwSignal<ChartDefaults>,
    view_items: RwSignal<Vec<(&'static WidgetPickerItem, ObjectMetadata)>>,
    front_components: RwSignal<Vec<(String, String)>>,
    grid_ref: NodeRef<leptos::html::Div>,
    settings_page: RwSignal<Option<SettingsPage>>,
    focus_settings_title: RwSignal<bool>,
    replace_target: RwSignal<Option<String>>,
}

impl Default for DashboardEditState {
    fn default() -> Self {
        Self::new()
    }
}

impl DashboardEditState {
    pub fn new() -> Self {
        Self {
            tabs: RwSignal::new(Vec::new()),
            persisted: RwSignal::new(Vec::new()),
            active_tab_id: RwSignal::new(String::new()),
            editing: RwSignal::new(false),
            geometries: RwSignal::new(HashMap::new()),
            dragging_id: RwSignal::new(None),
            resizing_id: RwSignal::new(None),
            hovered_id: RwSignal::new(None),
            interaction: RwSignal::new(None),
            dragged_area: RwSignal::new(None),
            selected_cell: RwSignal::new(None),
            picker_open: RwSignal::new(false),
            saving: RwSignal::new(false),
            message: RwSignal::new(None),
            counter: RwSignal::new(0),
            layout_id: RwSignal::new(String::new()),
            layout_name: RwSignal::new(String::new()),
            layout_type: RwSignal::new(String::new()),
            token: RwSignal::new(String::new()),
            viewed_tab: RwSignal::new(String::new()),
            route_tab: RwSignal::new(String::new()),
            focused_tab: RwSignal::new(None),
            tab_widths: RwSignal::new(Vec::new()),
            list_width: RwSignal::new(0.0),
            more_width: RwSignal::new(0.0),
            add_width: RwSignal::new(0.0),
            overflow_open: RwSignal::new(false),
            route_sink: RwSignal::new(None),
            chart_defaults: RwSignal::new(ChartDefaults::default()),
            view_items: RwSignal::new(Vec::new()),
            front_components: RwSignal::new(Vec::new()),
            grid_ref: NodeRef::new(),
            settings_page: RwSignal::new(None),
            focus_settings_title: RwSignal::new(false),
            replace_target: RwSignal::new(None),
        }
    }

    pub fn set_credentials(self, token: &str, layout_id: &str) {
        self.token.set(token.to_string());
        self.layout_id.set(layout_id.to_string());
    }

    pub fn sync(self, layout: &DashboardLayout) {
        let mut tabs = layout.tabs.clone();
        for tab in &mut tabs {
            if tab.layout_mode == GRID_TYPE {
                compact_widget_layout(&mut tab.widgets);
            }
        }
        self.layout_name.set(layout.name.clone());
        self.layout_type.set(layout.layout_type.clone());
        let route = self.route_tab.get_untracked();
        let initial = tabs
            .iter()
            .find(|tab| tab.layout_mode == GRID_TYPE)
            .or_else(|| tabs.first())
            .map(|tab| tab.id.clone())
            .unwrap_or_default();
        let active = if tabs.iter().any(|tab| tab.id == route) {
            route
        } else {
            initial
        };
        self.editing.set(false);
        self.picker_open.set(false);
        self.viewed_tab.set(String::new());
        self.dragged_area.set(None);
        self.selected_cell.set(None);
        self.interaction.set(None);
        self.dragging_id.set(None);
        self.resizing_id.set(None);
        self.hovered_id.set(None);
        self.geometries.set(HashMap::new());
        self.counter.set(0);
        self.message.set(None);
        self.active_tab_id.set(active);
        self.persisted.set(layout.tabs.clone());
        self.settings_page.set(None);
        self.focus_settings_title.set(false);
        self.replace_target.set(None);
        self.tabs.set(tabs);
    }

    fn next_id(self) -> String {
        self.counter.update(|value| *value += 1);
        draft_uuid(self.counter.get_untracked())
    }

    pub fn active_tab(self) -> Option<DashboardTab> {
        let id = self.active_tab_id.get();
        self.tabs
            .get()
            .into_iter()
            .find(|tab| tab.id == id)
            .or_else(|| self.tabs.get().first().cloned())
    }

    fn update_active_tab<F>(self, mutate: F)
    where
        F: FnOnce(&mut DashboardTab),
    {
        let active = self.active_tab_id.get_untracked();
        self.tabs.update(|tabs| {
            if let Some(tab) = tabs.iter_mut().find(|tab| tab.id == active) {
                mutate(tab);
            } else if let Some(tab) = tabs.first_mut() {
                mutate(tab);
            }
        });
    }

    pub fn enter(self) {
        let viewed = self.viewed_tab.get_untracked();
        if !viewed.is_empty() {
            self.active_tab_id.set(viewed);
        }
        self.viewed_tab.set(String::new());
        self.persisted.set(self.tabs.get_untracked());
        self.dragged_area.set(None);
        self.selected_cell.set(None);
        self.editing.set(true);
    }

    pub fn cancel(self) {
        let stale = self.active_tab_id.get_untracked();
        let route = self.route_tab.get_untracked();
        let restored = self.persisted.get_untracked();
        let initial = restored
            .iter()
            .find(|tab| tab.id == stale)
            .or_else(|| restored.first())
            .map(|tab| tab.id.clone())
            .unwrap_or_default();
        let active = if restored.iter().any(|tab| tab.id == route) {
            route.clone()
        } else {
            initial.clone()
        };
        self.editing.set(false);
        self.picker_open.set(false);
        self.viewed_tab.set(String::new());
        self.dragged_area.set(None);
        self.selected_cell.set(None);
        self.interaction.set(None);
        self.dragging_id.set(None);
        self.resizing_id.set(None);
        self.hovered_id.set(None);
        self.geometries.set(HashMap::new());
        self.counter.set(0);
        self.message.set(None);
        self.active_tab_id.set(active.clone());
        self.settings_page.set(None);
        self.focus_settings_title.set(false);
        self.replace_target.set(None);
        self.tabs.set(restored);
        if route == stale && stale != initial {
            self.route_tab.set(active.clone());
            if let Some(sink) = self.route_sink.get_untracked() {
                sink.run((active, true));
            }
        }
    }

    pub fn select_tab(self, id: &str) {
        self.overflow_open.set(false);
        if self.editing.get_untracked() {
            if self.active_tab_id.get_untracked() == id {
                self.open_tab_settings(id, false);
                return;
            }
            if matches!(
                self.settings_page.get_untracked(),
                Some(SettingsPage::Tab { .. })
            ) {
                self.open_tab_settings(id, false);
            }
            self.set_active_tab(id);
            return;
        }
        self.set_active_tab(id);
        self.route_tab.set(id.to_string());
        if let Some(sink) = self.route_sink.get_untracked() {
            sink.run((id.to_string(), false));
        }
    }

    pub fn move_tab_focus(self, key: &str, enabled: &[bool]) -> Option<usize> {
        let tabs = self.tabs.get_untracked();
        let len = match enabled.len() {
            0 => tabs.len(),
            rendered => tabs.len().min(rendered),
        };
        if len == 0 {
            return None;
        }
        let active_index = tabs
            .iter()
            .position(|tab| tab.id == self.active_tab_id.get_untracked())
            .unwrap_or(0)
            .min(len - 1);
        let from = tab_stop_index(self.focused_tab.get_untracked(), active_index, len);
        let next = next_tab_highlight(len, from, key, enabled, true)?;
        self.focused_tab.set(Some(next));
        Some(next)
    }

    pub fn visible_count(self) -> Signal<usize> {
        let tabs = self.tabs;
        let widths = self.tab_widths;
        let list = self.list_width;
        let more = self.more_width;
        let add = self.add_width;
        let editing = self.editing;
        Signal::derive(move || {
            let items = tabs.get();
            let add_button = if editing.get() { add.get() } else { 0.0 };
            visible_tab_count(
                items.len(),
                &widths.get(),
                list.get(),
                more.get(),
                add_button,
                if editing.get() { TAB_LIST_GAP_PX } else { 0.0 },
            )
        })
    }

    pub fn hidden_tabs(self) -> Signal<Vec<DashboardTab>> {
        let tabs = self.tabs;
        let visible = self.visible_count();
        Signal::derive(move || {
            let list = tabs.get();
            let count = visible.get().min(list.len());
            list.iter().skip(count).cloned().collect()
        })
    }

    pub fn active_tab_hidden(self) -> Signal<bool> {
        let hidden = self.hidden_tabs();
        let active = self.active_tab_id;
        Signal::derive(move || {
            let id = active.get();
            hidden.get().iter().any(|tab| tab.id == id)
        })
    }

    fn set_active_tab(self, id: &str) {
        self.active_tab_id.set(id.to_string());
        self.focused_tab.set(tab_stop_after_selection(
            self.focused_tab.get_untracked(),
            focus_is_on_a_tab(),
        ));
        if !self.editing.get_untracked() {
            self.viewed_tab.set(id.to_string());
        }
        self.dragged_area.set(None);
        self.selected_cell.set(None);
    }

    pub fn set_chart_defaults(self, defaults: ChartDefaults) {
        self.chart_defaults.set(defaults);
    }

    pub fn set_view_items(self, items: Vec<(&'static WidgetPickerItem, ObjectMetadata)>) {
        self.view_items.set(items);
    }

    pub fn set_front_components(self, components: Vec<(String, String)>) {
        self.front_components.set(components);
    }

    pub fn set_route_sink(self, sink: Callback<(String, bool)>) {
        self.route_sink.set(Some(sink));
    }

    pub fn follow_route(self, hash: &str) {
        let id = route_tab_id(hash);
        self.route_tab.set(id.clone());
        if self.editing.get_untracked() {
            return;
        }
        let known = self.tabs.get_untracked().iter().any(|tab| tab.id == id);
        if known && self.active_tab_id.get_untracked() != id {
            self.set_active_tab(&id);
        }
    }

    pub fn show_picker(self) {
        self.picker_open.set(true);
    }

    pub fn start_editing(self) {
        if !self.editing.get_untracked() {
            self.enter();
        }
        self.picker_open.set(true);
    }

    pub fn add_tab(self) {
        let id = self.next_id();
        self.tabs.update(|tabs| {
            tabs.push(DashboardTab {
                id: id.clone(),
                title: UNTITLED_TAB_LABEL.to_string(),
                layout_mode: GRID_TYPE.to_string(),
                widgets: Vec::new(),
            })
        });
        self.active_tab_id.set(id.clone());
        self.route_tab.set(id.clone());
        if let Some(sink) = self.route_sink.get_untracked() {
            sink.run((id.clone(), false));
        }
        self.open_tab_settings(&id, true);
    }

    pub fn open_tab_settings(self, tab_id: &str, focus_title: bool) {
        self.settings_page.set(Some(SettingsPage::Tab {
            tab_id: tab_id.to_string(),
        }));
        self.focus_settings_title.set(focus_title);
    }

    pub fn open_widget_settings(self, widget_id: &str) {
        self.settings_page.set(Some(SettingsPage::Widget {
            widget_id: widget_id.to_string(),
        }));
        self.focus_settings_title.set(false);
    }

    pub fn close_settings(self) {
        self.settings_page.set(None);
        self.focus_settings_title.set(false);
        self.replace_target.set(None);
    }

    pub fn settings_page(self) -> Signal<Option<SettingsPage>> {
        self.settings_page.into()
    }

    pub fn focus_settings_title(self) -> Signal<bool> {
        self.focus_settings_title.into()
    }

    pub fn clear_settings_focus(self) {
        self.focus_settings_title.set(false);
    }

    pub fn tab_settings_flags(self, tab_id: &str) -> Option<TabSettingsFlags> {
        tab_settings_flags(&self.tabs.get_untracked(), tab_id)
    }

    pub fn tab_title(self, tab_id: &str) -> Option<String> {
        self.tabs
            .get_untracked()
            .into_iter()
            .find(|tab| tab.id == tab_id)
            .map(|tab| tab.title)
    }

    pub fn widget_by_id_in_any_tab(self, widget_id: &str) -> Option<DashboardWidget> {
        self.tabs
            .get_untracked()
            .into_iter()
            .flat_map(|tab| tab.widgets)
            .find(|widget| widget.id == widget_id)
    }

    pub fn rename_tab(self, tab_id: &str, title: &str) {
        self.tabs.update(|tabs| {
            if let Some(tab) = tabs.iter_mut().find(|tab| tab.id == tab_id) {
                tab.title = title.to_string();
            }
        });
    }

    pub fn duplicate_tab(self, tab_id: &str) -> Option<String> {
        let source_index = self
            .tabs
            .get_untracked()
            .iter()
            .position(|tab| tab.id == tab_id)?;
        let source = self.tabs.get_untracked()[source_index].clone();
        let new_tab_id = self.next_id();
        let new_widgets: Vec<DashboardWidget> = source
            .widgets
            .iter()
            .map(|widget| {
                let new_widget_id = self.next_id();
                let mut clone = widget.clone();
                clone.id = new_widget_id;
                clone.title = copy_suffix(&widget.title);
                clone
            })
            .collect();
        let new_tab = DashboardTab {
            id: new_tab_id.clone(),
            title: copy_suffix(&source.title),
            layout_mode: source.layout_mode.clone(),
            widgets: new_widgets,
        };
        self.tabs.update(|tabs| {
            let insert_at = tabs
                .iter()
                .position(|tab| tab.id == tab_id)
                .unwrap_or(tabs.len())
                + 1;
            tabs.insert(insert_at, new_tab);
        });
        self.active_tab_id.set(new_tab_id.clone());
        self.route_tab.set(new_tab_id.clone());
        if let Some(sink) = self.route_sink.get_untracked() {
            sink.run((new_tab_id.clone(), false));
        }
        self.open_tab_settings(&new_tab_id, true);
        Some(new_tab_id)
    }

    pub fn delete_tab(self, tab_id: &str) {
        let tabs = self.tabs.get_untracked();
        let active_count = tabs.len();
        if active_count <= 1 {
            return;
        }
        let index = match tabs.iter().position(|tab| tab.id == tab_id) {
            Some(index) => index,
            None => return,
        };
        let was_active = self.active_tab_id.get_untracked() == tab_id;
        let fallback = if index > 0 {
            tabs.get(index - 1)
        } else {
            tabs.get(index + 1)
        }
        .map(|tab| tab.id.clone())
        .unwrap_or_default();
        self.tabs.update(|tabs| tabs.retain(|tab| tab.id != tab_id));
        self.close_settings();
        if was_active {
            self.select_tab(&fallback);
        }
    }

    pub fn move_tab(self, tab_id: &str, offset: i64) {
        self.tabs.update(|tabs| {
            let index = match tabs.iter().position(|tab| tab.id == tab_id) {
                Some(index) => index as i64,
                None => return,
            };
            let target = index + offset;
            if target < 0 || target as usize >= tabs.len() {
                return;
            }
            tabs.swap(index as usize, target as usize);
        });
    }

    pub fn pin_tab(self, tab_id: &str) {
        self.tabs.update(|tabs| {
            let index = match tabs.iter().position(|tab| tab.id == tab_id) {
                Some(index) => index,
                None => return,
            };
            if index == 0 {
                return;
            }
            let tab = tabs.remove(index);
            tabs.insert(0, tab);
        });
    }

    pub fn unpin_tab(self, tab_id: &str) {
        self.tabs.update(|tabs| {
            let index = match tabs.iter().position(|tab| tab.id == tab_id) {
                Some(index) => index,
                None => return,
            };
            if index != 0 || tabs.len() < 2 {
                return;
            }
            let tab = tabs.remove(0);
            tabs.insert(1, tab);
        });
    }

    pub fn begin_replace_widget(self, widget_id: &str) {
        self.replace_target.set(Some(widget_id.to_string()));
        self.picker_open.set(true);
    }

    pub fn delete_open_widget(self) {
        if let Some(SettingsPage::Widget { widget_id }) = self.settings_page.get_untracked() {
            self.remove_widget(&widget_id);
            self.close_settings();
        }
    }

    fn add_or_replace_widget(self, widget: DashboardWidget) {
        let target_id = self.replace_target.get_untracked();
        let existing = target_id
            .as_deref()
            .and_then(|id| self.widget_by_id_in_any_tab(id));
        let Some(existing) = existing else {
            self.replace_target.set(None);
            self.add_widget(widget);
            return;
        };
        let mut replacement = widget;
        let keep_id = existing.id.clone();
        let keep_geometry = existing.geometry;
        replacement.id = keep_id.clone();
        replacement.geometry = keep_geometry;
        self.update_active_tab(|tab| {
            if let Some(slot) = tab.widgets.iter_mut().find(|w| w.id == keep_id) {
                *slot = replacement;
            }
        });
        self.geometries.update(|map| {
            map.insert(keep_id.clone(), keep_geometry);
        });
        self.replace_target.set(None);
        self.picker_open.set(false);
        self.dragged_area.set(None);
        self.selected_cell.set(None);
        self.open_widget_settings(&keep_id);
    }

    pub fn pick(self, item: &'static WidgetPickerItem) {
        let id = self.next_id();
        let dragged = self.dragged_area.get_untracked();
        let defaults = self.chart_defaults.get_untracked();
        let widget = widget_from_picker(item, &self.tabs.get_untracked(), dragged, id, &defaults);
        self.add_or_replace_widget(widget);
    }

    pub fn pick_view(self, item: &'static WidgetPickerItem, object: &ObjectMetadata) {
        let id = self.next_id();
        let view_id = self.next_id();
        let dragged = self.dragged_area.get_untracked();
        let widget = view_widget_from_picker(item, object, dragged, id, view_id);
        self.add_or_replace_widget(widget);
    }

    pub fn pick_front_component(self, component_id: &str, name: &str) {
        let id = self.next_id();
        let dragged = self.dragged_area.get_untracked();
        let widget = front_component_widget(id, component_id, name, dragged);
        self.add_or_replace_widget(widget);
    }

    fn add_widget(self, widget: DashboardWidget) {
        self.update_active_tab(|tab| tab.widgets.push(widget));
        let mut widgets = self.tab_widgets();
        compact_widget_layout(&mut widgets);
        let geometries: HashMap<String, WidgetGeometry> = widgets
            .iter()
            .map(|widget| (widget.id.clone(), widget.geometry))
            .collect();
        self.update_active_tab(|tab| tab.widgets = widgets);
        self.geometries.set(geometries);
        self.picker_open.set(false);
        self.dragged_area.set(None);
        self.selected_cell.set(None);
    }

    pub fn remove_widget(self, id: &str) {
        let mut widgets = self.tab_widgets();
        widgets.retain(|widget| widget.id != id);
        compact_widget_layout(&mut widgets);
        let geometries: HashMap<String, WidgetGeometry> = widgets
            .iter()
            .map(|widget| (widget.id.clone(), widget.geometry))
            .collect();
        self.update_active_tab(|tab| tab.widgets = widgets);
        self.geometries.set(geometries);
        if self.dragging_id.get_untracked().as_deref() == Some(id) {
            self.dragging_id.set(None);
        }
        if self.resizing_id.get_untracked().as_deref() == Some(id) {
            self.resizing_id.set(None);
        }
        if self.hovered_id.get_untracked().as_deref() == Some(id) {
            self.hovered_id.set(None);
        }
    }

    pub fn open_picker_at(self, cell_id: &str) {
        let area = parse_cell_id(cell_id);
        self.selected_cell.set(Some(cell_id.to_string()));
        self.dragged_area.set(area);
        self.picker_open.set(true);
    }

    pub fn close_picker(self) {
        self.picker_open.set(false);
        self.dragged_area.set(None);
        self.selected_cell.set(None);
    }

    pub fn geometry_of(self, widget: &DashboardWidget) -> WidgetGeometry {
        self.geometries
            .get()
            .get(&widget.id)
            .copied()
            .unwrap_or(widget.geometry)
    }

    pub fn begin_interaction(
        self,
        widget: &DashboardWidget,
        axis: Option<ResizeAxis>,
        pointer_x: f64,
        pointer_y: f64,
        container_width: f64,
    ) {
        let step = grid_step(container_width);
        let origin = self.geometry_of(widget);
        let (_, minimum) = widget_size(
            &widget.widget_type,
            configuration_type_of(&widget.configuration),
        );
        let interaction = GridInteraction {
            widget_id: widget.id.clone(),
            axis,
            origin,
            pointer_x,
            pointer_y,
            column_step: step.column_step,
            row_step: step.row_step,
            minimum,
        };
        let start = interacted_geometry(&interaction, pointer_x, pointer_y);
        self.geometries.update(|map| {
            map.insert(widget.id.clone(), start);
        });
        self.interaction.set(Some(interaction));
        match axis {
            None => self.dragging_id.set(Some(widget.id.clone())),
            Some(_) => self.resizing_id.set(Some(widget.id.clone())),
        }
    }

    #[cfg(any(target_arch = "wasm32", test))]
    pub fn move_interaction(self, pointer_x: f64, pointer_y: f64) {
        let Some(interaction) = self.interaction.get_untracked() else {
            return;
        };
        let geometry = interacted_geometry(&interaction, pointer_x, pointer_y);
        self.apply_interaction_layout(&interaction, geometry);
    }

    #[cfg(any(target_arch = "wasm32", test))]
    fn apply_interaction_layout(self, interaction: &GridInteraction, geometry: WidgetGeometry) {
        let id = interaction.widget_id.clone();
        let mut widgets = self.tab_widgets();
        if interaction.axis.is_none() {
            drag_widget_layout(&mut widgets, &id, geometry);
        } else {
            resize_widget_layout(&mut widgets, &id, geometry);
        }
        let geometries: HashMap<String, WidgetGeometry> = widgets
            .iter()
            .map(|widget| (widget.id.clone(), widget.geometry))
            .collect();
        self.update_active_tab(|tab| tab.widgets = widgets);
        self.geometries.set(geometries);
    }

    #[cfg(any(target_arch = "wasm32", test))]
    pub fn end_interaction(self) {
        let Some(interaction) = self.interaction.get_untracked() else {
            return;
        };
        let geometry = self
            .geometries
            .get_untracked()
            .get(&interaction.widget_id)
            .copied()
            .unwrap_or(interaction.origin);
        self.apply_interaction_layout(&interaction, geometry);
        self.interaction.set(None);
        self.dragging_id.set(None);
        self.resizing_id.set(None);
    }

    pub fn hover_widget(self, id: &str) {
        self.hovered_id.set(Some(id.to_string()));
    }

    pub fn leave_widget(self, id: &str) {
        if self.hovered_id.get_untracked().as_deref() == Some(id) {
            self.hovered_id.set(None);
        }
    }

    pub fn widget_by_id(self, id: &str) -> Option<DashboardWidget> {
        self.tab_widgets()
            .into_iter()
            .find(|widget| widget.id == id)
    }

    pub fn tab_widgets(self) -> Vec<DashboardWidget> {
        self.active_tab().map(|tab| tab.widgets).unwrap_or_default()
    }

    pub fn has_widgets(self) -> Signal<bool> {
        let tabs = self.tabs;
        let active = self.active_tab_id;
        Signal::derive(move || {
            let all = tabs.get();
            let active_id = active.get();
            let tab = all
                .iter()
                .find(|tab| tab.id == active_id)
                .or_else(|| all.first());
            tab.is_some_and(|tab| !tab.widgets.is_empty())
        })
    }

    pub fn tabs_count(self) -> Signal<usize> {
        let tabs = self.tabs;
        Signal::derive(move || tabs.get().len())
    }

    fn flag_signal(self, id: &str, flag: WidgetFlag) -> Signal<bool> {
        let key = id.to_string();
        let dragging = self.dragging_id;
        let resizing = self.resizing_id;
        let hovered = self.hovered_id;
        Signal::derive(move || match flag {
            WidgetFlag::Dragging => dragging.get().as_deref() == Some(key.as_str()),
            WidgetFlag::Resizing => resizing.get().as_deref() == Some(key.as_str()),
            WidgetFlag::Hovered => hovered.get().as_deref() == Some(key.as_str()),
        })
    }

    pub fn is_dragging(self, id: &str) -> Signal<bool> {
        self.flag_signal(id, WidgetFlag::Dragging)
    }

    pub fn is_resizing(self, id: &str) -> Signal<bool> {
        self.flag_signal(id, WidgetFlag::Resizing)
    }

    pub fn is_hovered(self, id: &str) -> Signal<bool> {
        self.flag_signal(id, WidgetFlag::Hovered)
    }

    pub fn live_geometry(self, widget: &DashboardWidget) -> Signal<WidgetGeometry> {
        let stored = widget.geometry;
        let key = widget.id.clone();
        let geometries = self.geometries;
        let resizing = self.resizing_id;
        Signal::derive(move || {
            if resizing.get().as_deref() == Some(key.as_str()) {
                return stored;
            }
            geometries.get().get(&key).copied().unwrap_or(stored)
        })
    }

    pub fn pending_geometry(self, widget: &DashboardWidget) -> Signal<WidgetGeometry> {
        let stored = widget.geometry;
        let key = widget.id.clone();
        let geometries = self.geometries;
        Signal::derive(move || geometries.get().get(&key).copied().unwrap_or(stored))
    }

    pub fn overlay_rows(self) -> Signal<i64> {
        let tabs = self.tabs;
        let active = self.active_tab_id;
        Signal::derive(move || {
            let active = active.get();
            let widgets = tabs
                .get()
                .into_iter()
                .find(|tab| tab.id == active)
                .or_else(|| tabs.get().first().cloned())
                .map(|tab| tab.widgets)
                .unwrap_or_default();
            total_grid_rows(&widgets)
        })
    }

    pub fn draft_layout(self) -> Vec<DashboardTab> {
        apply_geometries(self.tabs.get_untracked(), &self.geometries.get_untracked())
    }

    pub fn is_dirty(self) -> bool {
        self.draft_layout() != self.persisted.get_untracked()
    }

    pub fn save(self) {
        let token = self.token.get_untracked();
        let layout_id = self.layout_id.get_untracked();
        if self.saving.get_untracked() || token.is_empty() || layout_id.is_empty() {
            return;
        }
        if !self.is_dirty() {
            self.cancel();
            return;
        }
        let draft = self.draft_layout();
        let input = bulk_layout_input(
            &self.layout_name.get_untracked(),
            &self.layout_type.get_untracked(),
            &draft,
        );
        let pending_views = pending_view_creations(&draft, &self.persisted.get_untracked());
        let orphan_views = pending_view_destroys(&draft, &self.persisted.get_untracked());
        self.picker_open.set(false);
        self.dragged_area.set(None);
        self.selected_cell.set(None);
        self.settings_page.set(None);
        self.focus_settings_title.set(false);
        self.replace_target.set(None);
        self.saving.set(true);
        self.message.set(None);
        let state = self;
        let dispatch = async move {
            let mut outcome = Ok(());
            for view_id in &orphan_views {
                if let Err(error) = run_destroy_view(&token, view_id).await {
                    outcome = Err(error);
                    break;
                }
            }
            for view_draft in &pending_views {
                if let Err(error) = run_create_view(&token, view_draft).await {
                    outcome = Err(error);
                    break;
                }
            }
            if outcome.is_ok() {
                outcome = run_bulk_save(&token, &layout_id, &input).await;
            }
            match outcome {
                Ok(()) => {
                    state.persisted.set(draft.clone());
                    state.tabs.set(draft);
                    state.geometries.set(HashMap::new());
                    state.editing.set(false);
                    state.saving.set(false);
                    let active = state.active_tab_id.get_untracked();
                    if state.route_tab.get_untracked() != active {
                        state.route_tab.set(active.clone());
                        if let Some(sink) = state.route_sink.get_untracked() {
                            sink.run((active, true));
                        }
                    }
                }
                Err(message) => {
                    state.message.set(Some(message));
                    state.saving.set(false);
                }
            }
        };
        #[cfg(target_arch = "wasm32")]
        crate::app::spawn_detached(dispatch);
        #[cfg(not(target_arch = "wasm32"))]
        spawn_scoped(dispatch);
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum WidgetFlag {
    Dragging,
    Resizing,
    Hovered,
}

#[derive(Clone)]
pub struct WidgetCardContext {
    pub state: DashboardEditState,
    pub widget: DashboardWidget,
}

impl WidgetCardContext {
    fn begin(&self, axis: Option<ResizeAxis>, event: &leptos::web_sys::PointerEvent) {
        event.prevent_default();
        let width = self
            .state
            .grid_ref
            .get_untracked()
            .map(|grid| grid.offset_width() as f64)
            .unwrap_or_default();
        self.state.begin_interaction(
            &self.widget,
            axis,
            event.client_x() as f64,
            event.client_y() as f64,
            width,
        );
    }

    fn remove(&self) {
        self.state.remove_widget(&self.widget.id);
    }
}

pub fn bulk_layout_input(name: &str, layout_type: &str, tabs: &[DashboardTab]) -> Value {
    json!({
        "name": name,
        "type": layout_type,
        "tabs": tabs
            .iter()
            .enumerate()
            .map(|(index, tab)| {
                json!({
                    "id": tab.id,
                    "title": tab.title,
                    "position": index,
                    "layoutMode": tab.layout_mode,
                    "widgets": tab
                        .widgets
                        .iter()
                        .map(|widget| widget_input_body(widget, &tab.id))
                        .collect::<Vec<Value>>()
                })
            })
            .collect::<Vec<Value>>()
    })
}

pub async fn run_bulk_save(token: &str, layout_id: &str, input: &Value) -> Result<(), String> {
    let client = BrowserGraphQLClient::new();
    let response = client
        .execute_data(
            &server_url(),
            BULK_SAVE_MUTATION,
            RequestOptions::new(Endpoint::Metadata)
                .operation_name(operation_name(BULK_SAVE_MUTATION))
                .variables(json!({ "id": layout_id, "input": input }))
                .bearer_token(token.to_string()),
        )
        .await
        .map_err(|_| SAVE_ERROR_LABEL.to_string())?;
    if response["updatePageLayoutWithTabsAndWidgets"]["id"].as_str() != Some(layout_id) {
        return Err(SAVE_ERROR_LABEL.to_string());
    }
    Ok(())
}

pub async fn run_front_components_query(token: &str) -> Result<Value, String> {
    let client = BrowserGraphQLClient::new();
    client
        .execute_data(
            &server_url(),
            FRONT_COMPONENTS_QUERY,
            RequestOptions::new(Endpoint::Metadata)
                .operation_name("FindManyFrontComponents")
                .bearer_token(token.to_string()),
        )
        .await
        .map_err(|_| SAVE_ERROR_LABEL.to_string())
}

fn is_missing_view_error(error: &ClientError) -> bool {
    match error {
        ClientError::GraphQl(errors) => errors.iter().any(|error| {
            error
                .extensions
                .as_ref()
                .and_then(|extensions| extensions.get("code"))
                .and_then(Value::as_str)
                == Some("NOT_FOUND")
        }),
        _ => false,
    }
}

async fn run_destroy_view(token: &str, view_id: &str) -> Result<(), String> {
    let client = BrowserGraphQLClient::new();
    match client
        .execute_data(
            &server_url(),
            DESTROY_VIEW_MUTATION,
            RequestOptions::new(Endpoint::Metadata)
                .operation_name("DestroyView")
                .variables(json!({ "id": view_id }))
                .bearer_token(token.to_string()),
        )
        .await
    {
        Ok(_) => Ok(()),
        Err(error) if is_missing_view_error(&error) => Ok(()),
        Err(error) => Err(error.to_string()),
    }
}

async fn run_create_view(token: &str, draft: &ViewDraft) -> Result<(), String> {
    let client = BrowserGraphQLClient::new();
    let input = &draft.input;
    let view_id = input.get("id").and_then(Value::as_str).unwrap_or_default();
    let created = client
        .execute_data(
            &server_url(),
            CREATE_VIEW_MUTATION,
            RequestOptions::new(Endpoint::Metadata)
                .operation_name("CreateView")
                .variables(json!({ "input": input }))
                .bearer_token(token.to_string()),
        )
        .await;
    let created = created
        .map(|response| response["createView"]["id"].as_str() == Some(view_id))
        .unwrap_or(false);
    if !created {
        let existing = client
            .execute_data(
                &server_url(),
                "query GetView($id: String!) { getView(id: $id) { id } }",
                RequestOptions::new(Endpoint::Metadata)
                    .operation_name("GetView")
                    .variables(json!({ "id": view_id }))
                    .bearer_token(token.to_string()),
            )
            .await;
        if !existing
            .map(|response| response["getView"]["id"].as_str() == Some(view_id))
            .unwrap_or(false)
        {
            return Err(SAVE_ERROR_LABEL.to_string());
        }
    }
    ensure_view_fields(&client, token, view_id, &draft.fields).await
}

async fn ensure_view_fields(
    client: &BrowserGraphQLClient,
    token: &str,
    view_id: &str,
    fields: &[Value],
) -> Result<(), String> {
    if fields.is_empty() {
        return Ok(());
    }
    let existing = client
        .execute_data(
            &server_url(),
            GET_VIEW_FIELDS_QUERY,
            RequestOptions::new(Endpoint::Metadata)
                .operation_name("GetViewFields")
                .variables(json!({ "viewId": view_id }))
                .bearer_token(token.to_string()),
        )
        .await
        .map_err(|_| SAVE_ERROR_LABEL.to_string())?;
    let existing_ids: HashSet<&str> = existing["getViewFields"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|field| field.get("fieldMetadataId").and_then(Value::as_str))
        .collect();
    let missing: Vec<Value> = fields
        .iter()
        .filter(|field| {
            field
                .get("fieldMetadataId")
                .and_then(Value::as_str)
                .is_some_and(|field_id| !existing_ids.contains(field_id))
        })
        .cloned()
        .collect();
    if missing.is_empty() {
        return Ok(());
    }
    let response = client
        .execute_data(
            &server_url(),
            CREATE_VIEW_FIELDS_MUTATION,
            RequestOptions::new(Endpoint::Metadata)
                .operation_name("CreateManyViewFields")
                .variables(json!({ "inputs": missing }))
                .bearer_token(token.to_string()),
        )
        .await
        .map_err(|_| SAVE_ERROR_LABEL.to_string())?;
    if response["createManyViewFields"]
        .as_array()
        .is_none_or(|created| created.is_empty())
    {
        return Err(SAVE_ERROR_LABEL.to_string());
    }
    Ok(())
}

fn operation_name(query: &str) -> String {
    query
        .split_whitespace()
        .nth(1)
        .unwrap_or_default()
        .chars()
        .take_while(|character| character.is_alphanumeric() || *character == '_')
        .collect()
}

#[derive(Clone, Debug, PartialEq)]
pub struct DashboardWidget {
    pub id: String,
    pub title: String,
    pub widget_type: String,
    pub object_metadata_id: String,
    pub configuration: Value,
    pub geometry: WidgetGeometry,
    pub view_draft: Option<ViewDraft>,
}

impl DashboardWidget {
    fn shows_header(&self) -> bool {
        !HEADER_HIDDEN_TYPES.contains(&self.widget_type.as_str())
    }

    fn rich_text_document(&self) -> Option<Value> {
        let raw = self.configuration["body"]["tiptap"].as_str()?;
        serde_json::from_str::<Value>(raw).ok()
    }

    fn iframe_url(&self) -> Option<&str> {
        self.configuration["url"]
            .as_str()
            .filter(|url| is_http_url(url))
    }

    fn has_chart_configuration(&self) -> bool {
        self.configuration["configurationType"]
            .as_str()
            .is_some_and(|kind| CHART_CONFIGURATIONS.contains(&kind))
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct DashboardTab {
    pub id: String,
    pub title: String,
    pub layout_mode: String,
    pub widgets: Vec<DashboardWidget>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct DashboardLayout {
    pub id: String,
    pub name: String,
    pub layout_type: String,
    pub tabs: Vec<DashboardTab>,
}

impl DashboardLayout {
    pub fn active_tab(&self) -> Option<&DashboardTab> {
        self.tabs.first()
    }
}

fn number_field(value: &Value, key: &str) -> i64 {
    value
        .get(key)
        .and_then(Value::as_f64)
        .map(|number| number as i64)
        .unwrap_or_default()
}

fn text_field(value: &Value, key: &str) -> String {
    value
        .get(key)
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_string()
}

fn geometry_of(value: &Value) -> WidgetGeometry {
    let position = &value["position"];
    let grid: &Value = if position.get("__typename").and_then(Value::as_str)
        == Some("PageLayoutWidgetGridPosition")
    {
        position
    } else {
        &value["gridPosition"]
    };
    WidgetGeometry {
        column: number_field(grid, "column"),
        column_span: number_field(grid, "columnSpan"),
        row: number_field(grid, "row"),
        row_span: number_field(grid, "rowSpan"),
    }
}

pub fn parse_widget(value: &Value) -> DashboardWidget {
    DashboardWidget {
        id: text_field(value, "id"),
        title: text_field(value, "title"),
        widget_type: text_field(value, "type"),
        object_metadata_id: text_field(value, "objectMetadataId"),
        configuration: value["configuration"].clone(),
        geometry: geometry_of(value),
        view_draft: None,
    }
}

fn parse_tab(value: &Value) -> (i64, DashboardTab) {
    let mut widgets: Vec<DashboardWidget> = value["widgets"]
        .as_array()
        .map(|entries| entries.iter().map(parse_widget).collect())
        .unwrap_or_default();
    widgets.sort_by_key(|widget| (widget.geometry.row, widget.geometry.column));
    (
        number_field(value, "position"),
        DashboardTab {
            id: text_field(value, "id"),
            title: text_field(value, "title"),
            layout_mode: text_field(value, "layoutMode"),
            widgets,
        },
    )
}

pub fn parse_layout(value: &Value) -> DashboardLayout {
    let mut tabs: Vec<(i64, DashboardTab)> = value["tabs"]
        .as_array()
        .map(|entries| entries.iter().map(parse_tab).collect())
        .unwrap_or_default();
    tabs.sort_by_key(|(position, _)| *position);
    DashboardLayout {
        id: text_field(value, "id"),
        name: text_field(value, "name"),
        layout_type: text_field(value, "type"),
        tabs: tabs.into_iter().map(|(_, tab)| tab).collect(),
    }
}

fn is_http_url(url: &str) -> bool {
    url.starts_with("http://") || url.starts_with("https://")
}

const PICKER_CLOSE_LABEL: &str = "Close side panel";

fn flag_attr(value: bool) -> Option<&'static str> {
    if value {
        Some("true")
    } else {
        None
    }
}

fn corner_icon(axis: ResizeAxis) -> &'static str {
    match axis {
        ResizeAxis::NE => "radius-top-right",
        ResizeAxis::NW => "radius-top-left",
        ResizeAxis::SE => "radius-bottom-right",
        ResizeAxis::SW => "radius-bottom-left",
        ResizeAxis::N | ResizeAxis::S | ResizeAxis::E | ResizeAxis::W => "radius-bottom-right",
    }
}

#[derive(Clone, Debug)]
pub enum PickerEntry {
    Static(&'static WidgetPickerItem),
    View(&'static WidgetPickerItem, Box<ObjectMetadata>),
    FrontComponent(String, String),
}

impl PickerEntry {
    fn icon(&self) -> &'static str {
        match self {
            PickerEntry::Static(item) => item.icon,
            PickerEntry::View(item, _) => item.icon,
            PickerEntry::FrontComponent(..) => FRONT_COMPONENT_TILE_ICON,
        }
    }

    fn label(&self) -> String {
        match self {
            PickerEntry::Static(item) => item.label.to_string(),
            PickerEntry::View(item, _) => item.label.to_string(),
            PickerEntry::FrontComponent(_, name) => name.clone(),
        }
    }

    fn rotate_icon(&self) -> bool {
        matches!(self, PickerEntry::Static(item) if item.rotate_icon)
    }
}

pub fn picker_entries(state: &DashboardEditState) -> Vec<(&'static str, Vec<PickerEntry>)> {
    let view_items = state.view_items.get();
    let mut groups: Vec<(&'static str, Vec<PickerEntry>)> = Vec::new();
    for item in WIDGET_PICKER_ITEMS.iter() {
        let entry = if item.view_type.is_empty() {
            PickerEntry::Static(item)
        } else {
            let Some((_, object)) = view_items
                .iter()
                .find(|(view_item, _)| view_item.view_type == item.view_type)
            else {
                continue;
            };
            PickerEntry::View(item, Box::new(object.clone()))
        };
        match groups.iter_mut().find(|(name, _)| *name == item.group) {
            Some((_, entries)) => entries.push(entry),
            None => groups.push((item.group, vec![entry])),
        }
    }
    let front = state.front_components.get();
    if !front.is_empty() {
        groups.push((
            PICKER_FRONT_COMPONENTS_GROUP,
            front
                .into_iter()
                .map(|(id, name)| PickerEntry::FrontComponent(id, name))
                .collect(),
        ));
    }
    groups
}

fn resize_handles(context: WidgetCardContext) -> Vec<AnyView> {
    RESIZE_HANDLE_AXES
        .iter()
        .map(|axis| {
            let axis = *axis;
            let start = context.clone();
            let inner = match axis {
                ResizeAxis::N | ResizeAxis::S | ResizeAxis::E | ResizeAxis::W => {
                    view! { <div class="widget-card-resize-handle-bar"></div> }.into_any()
                }
                _ => view! {
                    <div class="widget-card-resize-handle-corner">
                        <Icon
                            name=corner_icon(axis)
                            size=20
                            stroke=IconStroke::Lg
                            aria_hidden=true
                        />
                    </div>
                }
                .into_any(),
            };
            view! {
                <div
                    class="widget-card-resize-handle"
                    data-axis=axis.as_str()
                    on:pointerdown=move |event| start.begin(Some(axis), &event)
                >
                    {inner}
                </div>
            }
            .into_any()
        })
        .collect()
}

#[component]
fn WidgetGrip(context: WidgetCardContext) -> impl IntoView {
    let expanded = RwSignal::new(false);
    let start = context.clone();
    let render = view! {
        <div
            class="drag-handle"
            data-state=move || if expanded.get() { "expanded" } else { "collapsed" }
            on:pointerdown=move |event| start.begin(None, &event)
        >
            <Icon name="grip-vertical" size=14 color="var(--t-font-color-extra-light)" />
        </div>
    };

    #[cfg(target_arch = "wasm32")]
    request_animation_frame(move || expanded.set(true));

    render
}

#[component]
fn WidgetCardRemove(context: WidgetCardContext) -> impl IntoView {
    let hovered = context.state.is_hovered(&context.widget.id);
    let resizing = context.state.is_resizing(&context.widget.id);
    let remove = context.clone();
    view! {
        <div
            class="widget-card-remove"
            data-visible=move || (hovered.get() && !resizing.get()).then_some("true")
        >
            <button
                type="button"
                class=join_classes(&[Some(BUTTON_CLASS), Some(ICON_BUTTON_CLASS)])
                data-variant="ghost"
                data-color="neutral"
                data-size="sm"
                data-icon-size="sm"
                data-shape="square"
                aria-label=REMOVE_WIDGET_LABEL
                on:click=move |_| remove.remove()
            >
                <span class=BUTTON_CONTENT_CLASS>
                    <span class=ICON_BUTTON_ICON_CLASS aria-hidden="true">
                        <Icon name="trash" size=16 />
                    </span>
                    <span class=BUTTON_LABEL_CLASS>{""}</span>
                </span>
            </button>
        </div>
    }
}

#[component]
fn WidgetCardSettings(context: WidgetCardContext) -> impl IntoView {
    let hovered = context.state.is_hovered(&context.widget.id);
    let resizing = context.state.is_resizing(&context.widget.id);
    let open = context.clone();
    view! {
        <div
            class="widget-card-settings"
            data-visible=move || (hovered.get() && !resizing.get()).then_some("true")
        >
            <button
                type="button"
                class=join_classes(&[Some(BUTTON_CLASS), Some(ICON_BUTTON_CLASS)])
                data-variant="ghost"
                data-color="neutral"
                data-size="sm"
                data-icon-size="sm"
                data-shape="square"
                aria-label="Widget settings"
                on:click=move |_| open.state.open_widget_settings(&open.widget.id)
            >
                <span class=BUTTON_CONTENT_CLASS>
                    <span class=ICON_BUTTON_ICON_CLASS aria-hidden="true">
                        <Icon name="dots-vertical" size=16 />
                    </span>
                    <span class=BUTTON_LABEL_CLASS>{""}</span>
                </span>
            </button>
        </div>
    }
}

#[component]
fn EditGridItem(context: WidgetCardContext) -> impl IntoView {
    let dragging = context.state.is_dragging(&context.widget.id);
    let geometry = context.state.live_geometry(&context.widget);
    let card_widget = context.widget.clone();
    let card_context = context.clone();
    let handles = context;
    view! {
        <div
            class=move || {
                if dragging.get() {
                    "react-grid-item react-draggable-dragging"
                } else {
                    "react-grid-item"
                }
            }
            data-select-disable="true"
            style=move || geometry.get().placement()
        >
            <WidgetCard widget=card_widget context=card_context />
            {resize_handles(handles)}
        </div>
    }
}

fn pending_placeholder_item(state: DashboardEditState) -> AnyView {
    let Some(area) = state.dragged_area.get_untracked() else {
        return view! { <span /> }.into_any();
    };
    let geometry = pending_placeholder_geometry(area);
    let show = state;
    view! {
        <div
            class="react-grid-item dashboard-placeholder-item"
            data-select-disable="true"
            style=geometry.placement()
        >
            <DashboardWidgetPlaceholder on_click=Callback::new(move |_: ()| show.show_picker()) />
        </div>
    }
    .into_any()
}

fn empty_placeholder_item(state: DashboardEditState) -> AnyView {
    let start = state;
    view! {
        <div
            class="react-grid-item dashboard-placeholder-item"
            data-select-disable="true"
            style=PLACEHOLDER_GEOMETRY.placement()
        >
            <DashboardWidgetPlaceholder on_click=Callback::new(move |_: ()| start.start_editing()) />
        </div>
    }
    .into_any()
}

fn resize_placeholder(state: DashboardEditState) -> AnyView {
    let Some(id) = state.resizing_id.get_untracked() else {
        return view! { <span /> }.into_any();
    };
    let Some(widget) = state.widget_by_id(&id) else {
        return view! { <span /> }.into_any();
    };
    let geometry = state.pending_geometry(&widget);
    view! {
        <div class="react-grid-placeholder" style=move || geometry.get().placement()></div>
    }
    .into_any()
}

fn edit_overlay(state: DashboardEditState) -> AnyView {
    let rows = state.overlay_rows();
    let selected = state.selected_cell;
    let cells = move || {
        let active_cell = selected.get();
        (0..overlay_cell_count(rows.get(), GRID_COLUMNS))
            .map(|index| {
                let geometry = cell_geometry(index, GRID_COLUMNS);
                let id = cell_id(geometry.column, geometry.row);
                let open = state;
                let click_id = id.clone();
                view! {
                    <div
                        class="page-layout-grid-cell"
                        data-selectable-id=id
                        data-selected=if active_cell.as_deref() == Some(click_id.as_str()) {
                            Some("true")
                        } else {
                            None
                        }
                        on:click=move |_| open.open_picker_at(&click_id)
                    ></div>
                }
                .into_any()
            })
            .collect::<Vec<AnyView>>()
    };
    view! { <div class="page-layout-grid-overlay">{cells}</div> }.into_any()
}

#[component]
fn EditGridBody(state: DashboardEditState) -> impl IntoView {
    let grid_ref = state.grid_ref;
    let has_widgets = state.has_widgets();
    let dragging_area = state.dragged_area;
    let empty_source = state;
    let pending_source = state;
    let resize_source = state;
    view! {
        <div class="page-layout-grid" data-editing="true" node_ref=grid_ref>
            <For
                each=move || state.tab_widgets()
                key=|widget| widget.id.clone()
                let(widget)
            >
                <EditGridItem context=WidgetCardContext { state, widget } />
            </For>
            {move || {
                dragging_area
                    .get()
                    .map(|_| pending_placeholder_item(pending_source))
                    .unwrap_or_else(|| view! { <span /> }.into_any())
            }}
            {move || {
                if !has_widgets.get() && dragging_area.get().is_none() {
                    empty_placeholder_item(empty_source)
                } else {
                    view! { <span /> }.into_any()
                }
            }}
            {move || {
                resize_source
                    .resizing_id
                    .get()
                    .map(|_| resize_placeholder(resize_source))
                    .unwrap_or_else(|| view! { <span /> }.into_any())
            }}
            {edit_overlay(state)}
        </div>
    }
}

pub fn tab_stop_index(highlight: Option<usize>, active_index: usize, len: usize) -> usize {
    if len == 0 {
        return 0;
    }
    highlight
        .filter(|index| *index < len)
        .unwrap_or(active_index.min(len - 1))
}

pub fn tab_stop_after_selection(highlight: Option<usize>, focus_on_tab: bool) -> Option<usize> {
    if focus_on_tab {
        highlight
    } else {
        None
    }
}

pub fn next_tab_highlight(
    len: usize,
    from: usize,
    key: &str,
    enabled: &[bool],
    loop_focus: bool,
) -> Option<usize> {
    let is_enabled = |index: usize| enabled.get(index).copied().unwrap_or(true);
    let min = (0..len).find(|index| is_enabled(*index))?;
    let max = (0..len).rev().find(|index| is_enabled(*index))?;
    let forward = key == "ArrowRight";
    let backward = key == "ArrowLeft";
    if key == "Home" || key == "End" {
        let target = if key == "Home" { min } else { max };
        return (target != from && target < len).then_some(target);
    }
    if !(forward || backward) {
        return None;
    }
    if loop_focus && from == max && forward {
        return Some(min);
    }
    if loop_focus && from == min && backward {
        return Some(max);
    }
    let mut step = from as isize;
    loop {
        step += if backward { -1 } else { 1 };
        if step < 0 || step as usize >= len {
            break;
        }
        if is_enabled(step as usize) {
            break;
        }
    }
    let candidate = usize::try_from(step).ok().filter(|index| *index < len)?;
    (candidate != from).then_some(candidate)
}

pub fn visible_tab_count(
    tab_count: usize,
    widths: &[f64],
    container: f64,
    more: f64,
    add: f64,
    right_padding: f64,
) -> usize {
    let measured: Vec<f64> = widths
        .iter()
        .copied()
        .filter(|width| *width > 0.0)
        .collect();
    if measured.is_empty() || container <= 0.0 {
        return tab_count;
    }
    let unmeasured = measured.into_iter().fold(0.0, f64::max);
    let available = container
        - TAB_LIST_HORIZONTAL_PADDING_PX
        - right_padding
        - if add > 0.0 {
            add + TAB_LIST_GAP_PX
        } else {
            0.0
        };
    let mut total = 0.0;
    for index in 0..tab_count {
        let width = widths
            .get(index)
            .copied()
            .filter(|width| *width > 0.0)
            .unwrap_or(unmeasured);
        total = if index > 0 {
            total + TAB_LIST_GAP_PX + width
        } else {
            width
        };
        let overflow = if index + 1 < tab_count {
            TAB_LIST_GAP_PX + more
        } else {
            0.0
        };
        if total + overflow > available {
            return index;
        }
    }
    tab_count
}

#[cfg(target_arch = "wasm32")]
fn child_widths(row: &web_sys::HtmlElement) -> Vec<f64> {
    use wasm_bindgen::JsCast;

    let children = row.children();
    (0..children.length())
        .filter_map(|index| children.item(index))
        .filter_map(|child| child.dyn_into::<web_sys::HtmlElement>().ok())
        .map(|child| child.offset_width() as f64)
        .collect()
}

#[cfg(target_arch = "wasm32")]
fn mounted_width(node: NodeRef<leptos::html::Div>, client: bool) -> f64 {
    let Some(element) = node.get_untracked() else {
        return 0.0;
    };
    if client {
        element.client_width() as f64
    } else {
        element.offset_width() as f64
    }
}

#[cfg(target_arch = "wasm32")]
fn measure_strip(
    list: NodeRef<leptos::html::Div>,
    row: NodeRef<leptos::html::Div>,
    more: NodeRef<leptos::html::Div>,
    add: NodeRef<leptos::html::Div>,
    state: DashboardEditState,
) {
    let widths = match row.get_untracked() {
        Some(element) => child_widths(&element),
        None => Vec::new(),
    };
    state.tab_widths.set(widths);
    state.list_width.set(mounted_width(list, true));
    state.more_width.set(mounted_width(more, false));
    state.add_width.set(mounted_width(add, false));
}

#[cfg(target_arch = "wasm32")]
fn bind_strip_listener(
    state: DashboardEditState,
    list: NodeRef<leptos::html::Div>,
    row: NodeRef<leptos::html::Div>,
    more: NodeRef<leptos::html::Div>,
    add: NodeRef<leptos::html::Div>,
) {
    let Some(window) = web_sys::window() else {
        return;
    };
    bind_dom_listener(
        &window,
        "resize",
        Box::new(move |_: web_sys::Event| {
            measure_strip(list, row, more, add, state);
        }),
    );
}

#[cfg(target_arch = "wasm32")]
fn tab_elements(list: &web_sys::Element) -> Vec<web_sys::Element> {
    use wasm_bindgen::JsCast;

    let Ok(nodes) = list.query_selector_all("[role=tab]") else {
        return Vec::new();
    };
    (0..nodes.length())
        .filter_map(|index| nodes.item(index))
        .filter(|tab| {
            tab.parent_element()
                .is_some_and(|parent| parent.is_same_node(Some(&*list)))
        })
        .map(|tab| tab.unchecked_into::<web_sys::Element>())
        .collect()
}

#[cfg(target_arch = "wasm32")]
fn tab_is_available(tab: &web_sys::Element) -> bool {
    use wasm_bindgen::JsCast;

    if tab.has_attribute("disabled")
        || tab.get_attribute("aria-disabled").as_deref() == Some("true")
        || tab.has_attribute("hidden")
        || tab.closest("[hidden], [inert]").ok().flatten().is_some()
    {
        return false;
    }
    let box_size = tab
        .unchecked_ref::<web_sys::HtmlElement>()
        .get_bounding_client_rect();
    box_size.width() > 0.0 || box_size.height() > 0.0
}

fn tab_availability(list: NodeRef<leptos::html::Div>) -> Vec<bool> {
    #[cfg(target_arch = "wasm32")]
    {
        let Some(element) = list.get_untracked() else {
            return Vec::new();
        };
        tab_elements(&element)
            .iter()
            .map(tab_is_available)
            .collect()
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        let _ = list;
        Vec::new()
    }
}

fn focus_tab(list: NodeRef<leptos::html::Div>, index: usize) {
    #[cfg(target_arch = "wasm32")]
    {
        use wasm_bindgen::JsCast;

        let Some(element) = list.get_untracked() else {
            return;
        };
        if let Some(tab) = tab_elements(&element).get(index) {
            let _ = tab.unchecked_ref::<web_sys::HtmlElement>().focus();
        }
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        let _ = (list, index);
    }
}

fn rove_tab(
    list: NodeRef<leptos::html::Div>,
    state: DashboardEditState,
    ev: &web_sys::KeyboardEvent,
) {
    if ev.alt_key() || ev.ctrl_key() || ev.meta_key() || ev.shift_key() {
        return;
    }
    let Some(next) = state.move_tab_focus(&ev.key(), &tab_availability(list)) else {
        return;
    };
    ev.prevent_default();
    ev.stop_propagation();
    focus_tab(list, next);
}

fn focus_is_on_a_tab() -> bool {
    #[cfg(target_arch = "wasm32")]
    {
        web_sys::window()
            .and_then(|window| window.document())
            .and_then(|document| document.active_element())
            .is_some_and(|node| node.closest("[role=tab]").ok().flatten().is_some())
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        false
    }
}

#[component]
fn DashboardTabBar(state: DashboardEditState) -> impl IntoView {
    let tabs = state.tabs;
    let active = state.active_tab_id;
    let editing = state.editing;
    let list_ref: NodeRef<leptos::html::Div> = NodeRef::new();
    let row_ref: NodeRef<leptos::html::Div> = NodeRef::new();
    let more_ref: NodeRef<leptos::html::Div> = NodeRef::new();
    let add_ref: NodeRef<leptos::html::Div> = NodeRef::new();
    let select_state = state;
    let key_state = state;
    let new_tab_state = state;
    let overflow_state = state;
    let overflow_open = state.overflow_open;
    let overflow_sink = state.overflow_open;
    let visible = state.visible_count();
    let hidden = state.hidden_tabs();
    let hidden_active = state.active_tab_hidden();
    let widest_more = Signal::derive(move || format!("+{} {}", tabs.get().len(), MORE_TAB_LABEL));
    let measurable = Signal::derive(move || tabs.get().len() > 1);
    let more_label = Signal::derive(move || format!("+{} {}", hidden.get().len(), MORE_TAB_LABEL));
    #[cfg(target_arch = "wasm32")]
    Effect::new(move |_| {
        tabs.get();
        editing.get();
        request_animation_frame(move || {
            measure_strip(list_ref, row_ref, more_ref, add_ref, state);
        });
    });
    #[cfg(target_arch = "wasm32")]
    bind_strip_listener(state, list_ref, row_ref, more_ref, add_ref);
    let stop = Signal::derive(move || {
        let list = tabs.get();
        let shown = visible.get().min(list.len());
        let active_id = active.get();
        let active_index = list
            .iter()
            .position(|tab| tab.id == active_id)
            .unwrap_or(0)
            .min(shown.saturating_sub(1));
        tab_stop_index(state.focused_tab.get(), active_index, shown)
    });
    view! {
        <Show when=move || measurable.get() fallback=|| view! { <span /> }>
            <div class="page-layout-tab-measure" aria-hidden="true" inert="">
                <div class="page-layout-tab-measure-row" node_ref=row_ref>
                    {move || {
                        tabs.get()
                            .into_iter()
                            .map(|tab| {
                                view! {
                                    <button type="button" class="page-layout-tab" tabindex="-1">
                                        <span class="page-layout-tab-content">{tab.title.clone()}</span>
                                    </button>
                                }
                                .into_any()
                            })
                            .collect::<Vec<AnyView>>()
                    }}
                </div>
                <div class="page-layout-tab-measure-node" node_ref=more_ref>
                    <span class="page-layout-tab">
                        <span class="page-layout-tab-content">
                            {move || widest_more.get()}
                            <Icon name="chevron-down" size=16 stroke=IconStroke::Sm />
                        </span>
                    </span>
                </div>
                <Show when=move || editing.get() fallback=|| view! { <span /> }>
                    <div class="page-layout-tab-measure-node" node_ref=add_ref>
                        <div class="page-layout-tab-measure-new">
                            <button type="button" class="page-layout-tab" tabindex="-1">
                                <span class="page-layout-tab-content">
                                    <Icon name="plus" size=16 stroke=IconStroke::Sm />
                                    {NEW_TAB_LABEL}
                                </span>
                            </button>
                        </div>
                    </div>
                </Show>
            </div>
        </Show>
        <div
            class="page-layout-tab-list"
            role="tablist"
            node_ref=list_ref
            on:keydown=move |ev| rove_tab(list_ref, key_state, &ev)
        >
            {move || {
                let shown = visible.get().min(tabs.get().len());
                tabs.get()
                    .into_iter()
                    .take(shown)
                    .enumerate()
                    .map(|(index, tab)| {
                        let id = tab.id.clone();
                        let select = select_state;
                        let title = tab.title.clone();
                        let selected_attr = {
                            let id = id.clone();
                            move || if active.get() == id { "true" } else { "false" }
                        };
                        let active_attr = {
                            let id = id.clone();
                            move || (active.get() == id).then_some("")
                        };
                        view! {
                            <button
                                type="button"
                                class="page-layout-tab"
                                role="tab"
                                data-testid=format!("tab-{id}")
                                aria-selected=selected_attr
                                data-active=active_attr
                                tabindex=move || if stop.get() == index { "0" } else { "-1" }
                                on:click=move |_| select.select_tab(&id)
                            >
                                <span class="page-layout-tab-content">{title.clone()}</span>
                            </button>
                        }
                        .into_any()
                    })
                    .collect::<Vec<AnyView>>()
            }}
            {move || {
                if hidden.get().is_empty() {
                    return view! { <span /> }.into_any();
                }
                view! {
                    <div class="page-layout-tab-more" data-testid="tab-tab-more-button">
                        <Popover
                            class="page-layout-tab-more-list"
                            id="tab-overflow"
                            open=move || overflow_open.get()
                            on_open_change=Callback::new(move |next: bool| {
                                overflow_sink.set(next);
                            })
                            placement=PopoverPlacement::BottomEnd
                            trigger=view! {
                                <span class="page-layout-tab" data-active=move || hidden_active.get().then_some("")>
                                    <span class="page-layout-tab-content">
                                        {move || more_label.get()}
                                        <Icon name="chevron-down" size=16 stroke=IconStroke::Sm />
                                    </span>
                                </span>
                            }
                            .into_any()
                            content=ChildrenFn::to_children(move || {
                                let items = overflow_state
                                    .hidden_tabs()
                                    .get()
                                    .into_iter()
                                    .map(|tab| {
                                        let id = tab.id.clone();
                                        let select = overflow_state;
                                        let selected_attr = {
                                            let id = id.clone();
                                            move || if active.get() == id { "true" } else { "false" }
                                        };
                                        let active_attr = {
                                            let id = id.clone();
                                            move || (active.get() == id).then_some("")
                                        };
                                        view! {
                                            <button
                                                type="button"
                                                class="command-menu-item"
                                                data-testid=format!("tab-{id}")
                                                aria-selected=selected_attr
                                                data-active=active_attr
                                                on:click=move |_| select.select_tab(&id)
                                            >
                                                <span class="command-menu-item-label">
                                                    <span class="command-menu-item-text">{tab.title.clone()}</span>
                                                </span>
                                            </button>
                                        }
                                        .into_any()
                                    })
                                    .collect::<Vec<AnyView>>();
                                view! {
                                    <div class="page-layout-tab-more-items" role="menu">{items}</div>
                                }
                                .into_any()
                            })
                        />
                    </div>
                }
                .into_any()
            }}
            <Show when=move || editing.get() fallback=|| view! { <span /> }>
                <div class="page-layout-tab-new">
                    <button
                        type="button"
                        class="page-layout-tab"
                        on:click=move |_| new_tab_state.add_tab()
                    >
                        <span class="page-layout-tab-content">
                            <Icon name="plus" size=16 stroke=IconStroke::Sm />
                            {NEW_TAB_LABEL}
                        </span>
                    </button>
                </div>
            </Show>
        </div>
    }
}

#[component]
fn DashboardEditActions(state: DashboardEditState) -> impl IntoView {
    let editing = state.editing;
    let saving = state.saving;
    let enter = state;
    let save = state;
    let cancel = state;
    view! {
        <div class="dashboard-layout-actions">
            <Show
                when=move || !editing.get()
                fallback=move || {
                    let disabled = saving.get();
                    view! {
                        <Tooltip
                            trigger=view! {
                                <Button
                                    variant=ButtonVariant::Ghost
                                    color=ButtonColor::Neutral
                                    size=ButtonSize::Sm
                                    disabled=disabled
                                    start_icon=view! {
                                        <Icon name="device-floppy" size=16 />
                                    }
                                    .into_any()
                                    on_click=move |_: leptos::web_sys::MouseEvent| {
                                        save.save();
                                    }
                                >
                                    {ACTION_SAVE_LABEL}
                                </Button>
                            }
                            .into_any()
                            content=ACTION_SAVE_TOOLTIP
                            side=TooltipSide::Bottom
                        />
                        <Tooltip
                            trigger=view! {
                                <Button
                                    variant=ButtonVariant::Ghost
                                    color=ButtonColor::Neutral
                                    size=ButtonSize::Sm
                                    disabled=disabled
                                    start_icon=view! {
                                        <Icon name="circle-x" size=16 />
                                    }
                                    .into_any()
                                    on_click=move |_: leptos::web_sys::MouseEvent| {
                                        cancel.cancel();
                                    }
                                >
                                    {ACTION_CANCEL_LABEL}
                                </Button>
                            }
                            .into_any()
                            content=ACTION_CANCEL_TOOLTIP
                            side=TooltipSide::Bottom
                        />
                    }
                }
            >
                {move || {
                    view! {
                        <Tooltip
                            trigger=view! {
                                <Button
                                    variant=ButtonVariant::Ghost
                                    color=ButtonColor::Neutral
                                    size=ButtonSize::Sm
                                    start_icon=view! { <Icon name="pencil" size=16 /> }.into_any()
                                    on_click=move |_: leptos::web_sys::MouseEvent| {
                                        enter.enter();
                                    }
                                >
                                    {ACTION_EDIT_LABEL}
                                </Button>
                            }
                            .into_any()
                            content=ACTION_EDIT_TOOLTIP
                            side=TooltipSide::Bottom
                        />
                    }
                }}
            </Show>
        </div>
    }
}

#[component]
fn DashboardWidgetPicker(state: DashboardEditState) -> impl IntoView {
    let close = state;
    let groups = move || picker_entries(&state);
    view! {
        <div class="dashboard-widget-picker">
            <div class="dashboard-widget-picker-header">
                <div class="dashboard-widget-picker-header-content">
                    <div class="dashboard-widget-picker-tile">
                        <Icon name="plus" size=16 stroke=IconStroke::Sm />
                    </div>
                    <h3 class="dashboard-widget-picker-title">{PICKER_TITLE}</h3>
                </div>
                <div class="dashboard-widget-picker-header-actions">
                    <Tooltip
                        trigger=view! {
                            <button
                                type="button"
                                class=join_classes(&[
                                    Some(BUTTON_CLASS),
                                    Some(ICON_BUTTON_CLASS),
                                ])
                                data-variant="outline"
                                data-color="neutral"
                                data-size="sm"
                                data-icon-size="sm"
                                data-shape="square"
                                aria-label=PICKER_CLOSE_LABEL
                                on:click=move |_| close.close_picker()
                            >
                                <span class=BUTTON_CONTENT_CLASS>
                                    <span class=ICON_BUTTON_ICON_CLASS aria-hidden="true">
                                        <Icon name="x" size=16 />
                                    </span>
                                    <span class=BUTTON_LABEL_CLASS>{""}</span>
                                </span>
                            </button>
                        }
                        .into_any()
                        content=PICKER_CLOSE_LABEL
                        side=TooltipSide::Bottom
                    />
                </div>
            </div>
            <div class="dashboard-widget-picker-body">
                <div class="dashboard-widget-picker-list">
                    {groups()
                        .into_iter()
                        .map(|(heading, entries)| view! {
                            <div class="dashboard-widget-picker-heading">{heading}</div>
                            <div class="dashboard-widget-picker-group">
                                {entries
                                    .into_iter()
                                    .map(|entry| picker_item(state, entry))
                                    .collect::<Vec<AnyView>>()}
                            </div>
                        }
                        .into_any())
                        .collect::<Vec<AnyView>>()}
                </div>
            </div>
        </div>
    }
}

fn picker_item(state: DashboardEditState, entry: PickerEntry) -> AnyView {
    let pick_state = state;
    let icon = entry.icon();
    let label = entry.label();
    let start = if entry.rotate_icon() {
        view! {
            <span class="dashboard-widget-picker-icon">
                <Icon name=icon size=16 stroke=IconStroke::Sm />
            </span>
        }
        .into_any()
    } else {
        view! { <Icon name=icon size=16 stroke=IconStroke::Sm /> }.into_any()
    };
    view! {
        <button type="button" class="command-menu-item" on:click=move |_| {
            match &entry {
                PickerEntry::Static(item) => pick_state.pick(item),
                PickerEntry::View(item, object) => pick_state.pick_view(item, object),
                PickerEntry::FrontComponent(id, name) => pick_state.pick_front_component(id, name),
            }
        }>
            <span class="command-menu-item-start">{start}</span>
            <span class="command-menu-item-label">
                <span class="command-menu-item-text">{label}</span>
            </span>
        </button>
    }
    .into_any()
}

#[component]
pub fn DashboardSurface(state: DashboardEditState, layout: DashboardLayout) -> impl IntoView {
    #[cfg(target_arch = "wasm32")]
    bind_grid_listeners(state);
    let editing = state.editing;
    let picker_open = state.picker_open;
    let tab_count = state.tabs_count();
    let message = state.message;
    let body_state = state;
    let picker_state = state;
    let view_layout = Signal::derive({
        let state = body_state;
        move || {
            let mut saved = layout.clone();
            saved.tabs = state.tabs.get();
            saved
        }
    });
    let show_tabs = Signal::derive(move || tab_count.get() > 0);
    let viewed = state.viewed_tab;
    let active = state.active_tab_id;
    let view_tab = Signal::derive(move || view_tab_id(&viewed.get(), &active.get()));
    let placeholder_click = {
        let start = state;
        Callback::new(move |_: ()| start.start_editing())
    };
    view! {
        <Show when=move || show_tabs.get() fallback=|| view! { <span /> }>
            <DashboardTabBar state=body_state />
        </Show>
        <Show
            when=move || editing.get()
            fallback=move || {
                let layout = view_layout.get();
                render_dashboard(
                    &layout,
                    Some(view_tab.get().as_str()),
                    Some(placeholder_click),
                )
            }
        >
            <div class="page-layout-scroll-wrapper">
                <div class="dashboard-tab-panel" role="tabpanel">
                    <EditGridBody state=body_state />
                </div>
            </div>
        </Show>
        {move || {
            message
                .get()
                .map(|text| view! { <div class="record-error" role="alert">{text}</div> }.into_any())
                .unwrap_or_else(|| view! { <span /> }.into_any())
        }}
        {move || {
            if picker_open.get() {
                view! { <DashboardWidgetPicker state=picker_state /> }.into_any()
            } else {
                view! { <span /> }.into_any()
            }
        }}
        <DashboardSettingsPanel state=body_state />
    }
}

#[cfg(target_arch = "wasm32")]
fn bind_grid_listeners(state: DashboardEditState) {
    use wasm_bindgen::JsCast;

    let Some(window) = web_sys::window() else {
        return;
    };
    let move_state = state;
    let end_state = state;
    let cancel_state = state;
    bind_dom_listener(
        &window,
        "pointermove",
        Box::new(move |event: web_sys::Event| {
            let Some(pointer) = event.dyn_ref::<web_sys::PointerEvent>() else {
                return;
            };
            move_state.move_interaction(pointer.client_x() as f64, pointer.client_y() as f64);
        }),
    );
    bind_dom_listener(
        &window,
        "pointerup",
        Box::new(move |_: web_sys::Event| {
            end_state.end_interaction();
        }),
    );
    bind_dom_listener(
        &window,
        "pointercancel",
        Box::new(move |_: web_sys::Event| {
            cancel_state.end_interaction();
        }),
    );
}

#[component]
pub fn DashboardPage() -> impl IntoView {
    let params = use_params_map();
    let auth = expect_context::<AuthState>();
    let metadata_cache = expect_context::<WorkspaceMetadata>();
    let title = RwSignal::new(String::new());
    let breadcrumb = RwSignal::new("Dashboards".to_string());
    let page_title = RwSignal::new(LOADING_LABEL.to_string());
    let layout = RwSignal::new(None::<DashboardLayout>);
    let loading = RwSignal::new(true);
    let error = RwSignal::new(None::<String>);
    let generation = RwSignal::new(0_usize);
    let edit_state = DashboardEditState::new();
    let location = use_location();
    let navigate = StoredValue::new_local(use_navigate());
    edit_state.set_route_sink(Callback::new(move |(tab_id, replace): (String, bool)| {
        let destination = format!(
            "{}{}#{}",
            location.pathname.get_untracked(),
            location.search.get_untracked(),
            tab_id
        );
        let options = NavigateOptions {
            replace,
            ..Default::default()
        };
        navigate.with_value(|navigate| navigate(&destination, options));
    }));

    Effect::new(move |_| {
        let hash = location.hash.get();
        edit_state.follow_route(&hash);
    });

    Effect::new(move |_| {
        let Some(token) = auth.token.get() else {
            return;
        };
        let record_id = params.with(|params| params.get("id").unwrap_or_default());
        if record_id.is_empty() {
            return;
        }
        generation.update(|value| *value += 1);
        let current = generation.get_untracked();
        loading.set(true);
        error.set(None);
        let cache = metadata_cache.clone();
        let state = edit_state;
        let user = auth.user.get_untracked();
        spawn_scoped(async move {
            let result = fetch_dashboard(&token, &record_id, &cache).await;
            if generation.get_untracked() != current {
                return;
            }
            match result {
                Ok((dashboard, object, parsed, mut defaults)) => {
                    let (timezone, first_day_of_the_week) =
                        chart_user_preferences(user.as_ref().unwrap_or(&Value::Null));
                    defaults.timezone = timezone;
                    defaults.first_day_of_the_week = first_day_of_the_week;
                    state.set_chart_defaults(defaults);
                    let record_title = dashboard["title"].as_str().unwrap_or_default().to_string();
                    breadcrumb.set(object.label_plural.clone());
                    title.set(record_title.clone());
                    page_title.set(record_show_title(&record_title, &object.label_singular));
                    state.set_credentials(&token, &parsed.id);
                    state.sync(&parsed);
                    layout.set(Some(parsed));
                    loading.set(false);
                    if let Ok(metadata) = cache.load(&token).await {
                        state.set_view_items(view_layout_items(&metadata.objects));
                    }
                    if let Ok(data) = run_front_components_query(&token).await {
                        state.set_front_components(front_components_in_picker(&data));
                    }
                }
                Err(message) => {
                    error.set(Some(message));
                    loading.set(false);
                }
            }
        });
    });

    view! {
        <div class="record-show dashboard-page">
            <PageTitle title=move || page_title.get() />
            <header class="record-show-header">
                <A href="/objects/dashboards" attr:class="breadcrumb">
                    {move || breadcrumb.get()}
                </A>
                <span>" / "</span>
                <h1>{move || title.get()}</h1>
                {move || {
                    let editable = layout
                        .get()
                        .is_some_and(|layout| layout.layout_type == DASHBOARD_TYPE);
                    editable.then(|| view! { <DashboardEditActions state=edit_state /> }.into_any())
                }}
            </header>
            {move || {
                error
                    .get()
                    .map(|message| view! { <div class="record-error" role="alert">{message}</div> })
            }}
            <Show
                when=move || !loading.get() && layout.get().is_some()
                fallback=move || {
                    view! {
                        <div class="record-loading">
                            {move || if loading.get() { LOADING_LABEL } else { MISSING_LABEL }}
                        </div>
                    }
                }
            >
                {move || {
                    layout
                        .get()
                        .map(|layout| view! { <DashboardSurface state=edit_state layout=layout /> }.into_any())
                }}
            </Show>
        </div>
    }
}

const LOADING_LABEL: &str = "Loading dashboard...";
const MISSING_LABEL: &str = "Dashboard not found";

async fn fetch_dashboard(
    token: &str,
    record_id: &str,
    metadata_cache: &WorkspaceMetadata,
) -> Result<(Value, ObjectMetadata, DashboardLayout, ChartDefaults), String> {
    let client = BrowserGraphQLClient::new();
    let metadata = metadata_cache.load(token).await?;
    let object = metadata
        .objects
        .iter()
        .find(|object| object.name_singular == DASHBOARD_OBJECT)
        .cloned()
        .ok_or_else(|| format!("Object \"{DASHBOARD_OBJECT}\" is not available"))?;
    let records = client
        .execute_data(
            &server_url(),
            DASHBOARDS_QUERY,
            RequestOptions::new(Endpoint::Core)
                .operation_name("FindManyDashboards")
                .variables(json!({
                    "filter": { "id": { "eq": record_id } },
                    "paging": { "first": 1 }
                }))
                .bearer_token(token.to_string()),
        )
        .await
        .map_err(|error| error.to_string())?;
    let dashboard = records["dashboards"]["edges"]
        .as_array()
        .and_then(|edges| edges.first())
        .and_then(|edge| edge.get("node"))
        .cloned()
        .filter(|node| !node["id"].as_str().unwrap_or_default().is_empty())
        .ok_or_else(|| MISSING_LABEL.to_string())?;
    let layout_id = dashboard["pageLayoutId"]
        .as_str()
        .filter(|value| !value.is_empty())
        .ok_or_else(|| MISSING_LABEL.to_string())?;
    let layout_response = client
        .execute_data(
            &server_url(),
            PAGE_LAYOUT_QUERY,
            RequestOptions::new(Endpoint::Metadata)
                .operation_name("FindOnePageLayout")
                .variables(json!({ "id": layout_id }))
                .bearer_token(token.to_string()),
        )
        .await
        .map_err(|error| error.to_string())?;
    Ok((
        dashboard,
        object,
        parse_layout(&layout_response["getPageLayout"]),
        chart_defaults_from_objects(&metadata.objects),
    ))
}

pub fn render_dashboard(
    layout: &DashboardLayout,
    preferred_tab_id: Option<&str>,
    on_placeholder_click: Option<Callback<()>>,
) -> AnyView {
    let preferred = preferred_tab_id
        .filter(|id| !id.is_empty())
        .and_then(|id| layout.tabs.iter().find(|tab| tab.id == id));
    let Some(tab) = preferred.or_else(|| {
        layout
            .tabs
            .iter()
            .find(|tab| tab.layout_mode == GRID_TYPE && !tab.widgets.is_empty())
            .or_else(|| layout.active_tab())
    }) else {
        return view! { <span /> }.into_any();
    };
    if layout.layout_type != DASHBOARD_TYPE || tab.layout_mode != GRID_TYPE {
        return view! { <span /> }.into_any();
    }
    let items = if tab.widgets.is_empty() {
        vec![placeholder_item(on_placeholder_click)]
    } else {
        tab.widgets.iter().map(grid_item).collect::<Vec<AnyView>>()
    };
    view! {
        <div class="page-layout-scroll-wrapper">
            <div class="dashboard-tab-panel" role="tabpanel">
                <div class="page-layout-grid">{items}</div>
            </div>
        </div>
    }
    .into_any()
}

fn grid_item(widget: &DashboardWidget) -> AnyView {
    view! {
        <div class="react-grid-item" data-select-disable="true" style=widget.geometry.placement()>
            <WidgetCard widget=widget.clone() />
        </div>
    }
    .into_any()
}

fn placeholder_item(on_click: Option<Callback<()>>) -> AnyView {
    let placeholder = match on_click {
        Some(callback) => view! { <DashboardWidgetPlaceholder on_click=callback /> }.into_any(),
        None => view! { <DashboardWidgetPlaceholder /> }.into_any(),
    };
    view! {
        <div
            class="react-grid-item dashboard-placeholder-item"
            data-select-disable="true"
            style=PLACEHOLDER_GEOMETRY.placement()
        >
            {placeholder}
        </div>
    }
    .into_any()
}

#[component]
pub fn WidgetCard(
    widget: DashboardWidget,
    #[prop(optional)] context: Option<WidgetCardContext>,
) -> impl IntoView {
    let class = if widget.shows_header() {
        "widget"
    } else {
        "widget widget-header-less"
    };
    let hover_in = context.clone();
    let hover_out = context.clone();
    let header_context = context;
    let dragging = header_context
        .as_ref()
        .map(|card| card.state.is_dragging(&card.widget.id));
    let resizing = header_context
        .as_ref()
        .map(|card| card.state.is_resizing(&card.widget.id));
    let header = widget.shows_header().then(|| match header_context.clone() {
        Some(card) => {
            view! { <WidgetCardHeader title=widget.title.clone() context=card /> }.into_any()
        }
        None => view! { <WidgetCardHeader title=widget.title.clone() /> }.into_any(),
    });
    let content = widget_content(&widget);
    view! {
        <div
            class=class
            data-widget-id=widget.id
            data-secondary-background="true"
            data-dragging=move || dragging.map(|flag| flag_attr(flag.get()))
            data-resizing=move || resizing.map(|flag| flag_attr(flag.get()))
            on:mouseenter=move |_| {
                if let Some(card) = hover_in.clone() {
                    card.state.hover_widget(&card.widget.id);
                }
            }
            on:mouseleave=move |_| {
                if let Some(card) = hover_out.clone() {
                    card.state.leave_widget(&card.widget.id);
                }
            }
        >
            {header}
            <div class="widget-card-content">{content}</div>
        </div>
    }
}

#[component]
pub fn WidgetCardHeader(
    title: String,
    #[prop(optional)] context: Option<WidgetCardContext>,
    #[prop(optional)] empty: bool,
) -> impl IntoView {
    let grip = context
        .clone()
        .filter(|_| !empty)
        .map(|card| view! { <WidgetGrip context=card /> }.into_any());
    let remove = context.clone().filter(|_| !empty);
    let settings = context
        .filter(|_| !empty)
        .map(|card| view! { <WidgetCardSettings context=card /> }.into_any());
    let remove = remove.map(|card| view! { <WidgetCardRemove context=card /> }.into_any());
    view! {
        <div class="widget-card-header">
            {grip}
            <div class="widget-card-title">
                <div class="widget-card-title-text">{title}</div>
            </div>
            <div class="widget-card-header-actions">
                {settings}
                {remove}
            </div>
        </div>
    }
}

fn widget_content(widget: &DashboardWidget) -> AnyView {
    match widget.widget_type.as_str() {
        RICH_TEXT_TYPE => rich_text_content(widget),
        GRAPH_TYPE => graph_content(widget),
        IFRAME_TYPE => iframe_content(widget),
        RECORD_TABLE_TYPE => record_table_content(widget),
        FRONT_COMPONENT_TYPE => front_component_content(widget),
        _ => view! { <span /> }.into_any(),
    }
}

fn record_table_content(widget: &DashboardWidget) -> AnyView {
    let Some(view_id) = widget_view_id(widget) else {
        return view! { <span /> }.into_any();
    };
    if widget.object_metadata_id.is_empty() {
        return view! { <span /> }.into_any();
    }
    view! {
        <RecordTableWidgetBody
            object_metadata_id=widget.object_metadata_id.clone()
            view_id=view_id.to_string()
        />
    }
    .into_any()
}

fn front_component_content(widget: &DashboardWidget) -> AnyView {
    let component_id = widget.configuration["frontComponentId"]
        .as_str()
        .unwrap_or_default();
    if component_id.is_empty() {
        return view! { <span /> }.into_any();
    }
    view! { <FrontComponentWidgetBody name=widget.title.clone() /> }.into_any()
}

fn rich_text_content(widget: &DashboardWidget) -> AnyView {
    let Some(document) = widget.rich_text_document() else {
        return view! { <span /> }.into_any();
    };
    let blocks = document["content"]
        .as_array()
        .map(|nodes| nodes.iter().map(block_view).collect::<Vec<AnyView>>())
        .unwrap_or_default();
    view! { <div class="dashboard-rich-text">{blocks}</div> }.into_any()
}

fn block_view(node: &Value) -> AnyView {
    match node["type"].as_str().unwrap_or_default() {
        "heading" => {
            let inline = inline_nodes(node);
            heading_view(number_field(&node["attrs"], "level"), inline)
        }
        "paragraph" => view! { <p>{inline_nodes(node)}</p> }.into_any(),
        "bulletList" => view! { <ul>{list_items(node)}</ul> }.into_any(),
        "orderedList" => view! { <ol>{list_items(node)}</ol> }.into_any(),
        "blockquote" => view! { <blockquote>{inline_nodes(node)}</blockquote> }.into_any(),
        "codeBlock" => view! {
            <pre class="dashboard-rich-text-code"><code>{inline_nodes(node)}</code></pre>
        }
        .into_any(),
        "horizontalRule" => view! { <hr /> }.into_any(),
        _ => view! { <span /> }.into_any(),
    }
}

fn heading_view(level: i64, inline: Vec<AnyView>) -> AnyView {
    match level.clamp(1, 6) {
        1 => view! { <h1>{inline}</h1> }.into_any(),
        2 => view! { <h2>{inline}</h2> }.into_any(),
        4 => view! { <h4>{inline}</h4> }.into_any(),
        5 => view! { <h5>{inline}</h5> }.into_any(),
        6 => view! { <h6>{inline}</h6> }.into_any(),
        _ => view! { <h3>{inline}</h3> }.into_any(),
    }
}

fn list_items(node: &Value) -> Vec<AnyView> {
    node["content"]
        .as_array()
        .map(|items| {
            items
                .iter()
                .map(|item| view! { <li>{block_children(item)}</li> }.into_any())
                .collect()
        })
        .unwrap_or_default()
}

fn block_children(node: &Value) -> Vec<AnyView> {
    node["content"]
        .as_array()
        .map(|children| children.iter().map(block_view).collect())
        .unwrap_or_default()
}

fn inline_nodes(node: &Value) -> Vec<AnyView> {
    node["content"]
        .as_array()
        .map(|entries| entries.iter().map(inline_view).collect())
        .unwrap_or_default()
}

fn inline_view(node: &Value) -> AnyView {
    if node["type"].as_str() != Some("text") {
        return view! { <span /> }.into_any();
    }
    let text = node["text"].as_str().unwrap_or_default().to_string();
    let marks = node["marks"].as_array().cloned().unwrap_or_default();
    let has_mark = |name: &str| marks.iter().any(|mark| mark["type"].as_str() == Some(name));
    let link = marks.iter().find_map(|mark| {
        (mark["type"].as_str() == Some("link"))
            .then(|| {
                mark["attrs"]["href"]
                    .as_str()
                    .unwrap_or_default()
                    .to_string()
            })
            .filter(|href| is_http_url(href))
    });
    let base: AnyView = if has_mark("code") {
        view! { <code>{text.clone()}</code> }.into_any()
    } else {
        view! { <span>{text.clone()}</span> }.into_any()
    };
    let italic: AnyView = if has_mark("italic") {
        view! { <em>{base}</em> }.into_any()
    } else {
        base
    };
    let bold: AnyView = if has_mark("bold") {
        view! { <strong>{italic}</strong> }.into_any()
    } else {
        italic
    };
    match link {
        Some(href) => view! {
            <a href=href target="_blank" rel="noreferrer noopener">{bold}</a>
        }
        .into_any(),
        None => bold,
    }
}

fn graph_content(widget: &DashboardWidget) -> AnyView {
    if !widget.has_chart_configuration() || widget.object_metadata_id.is_empty() {
        return no_data_display(widget).into_any();
    }
    view! {
        <div class="graph-widget-chart-container">
            <svg class="graph-widget-surface" width="100%" height="100%">
                <text
                    class="graph-widget-no-data"
                    x="50%"
                    y="50%"
                    text-anchor="middle"
                    dominant-baseline="middle"
                >
                    "No data"
                </text>
            </svg>
        </div>
    }
    .into_any()
}

fn no_data_display(widget: &DashboardWidget) -> impl IntoView {
    let is_iframe = widget.widget_type == IFRAME_TYPE;
    let text = if is_iframe {
        INVALID_URL_LABEL
    } else {
        NO_DATA_LABEL
    };
    let tooltip = if is_iframe {
        INVALID_URL_TOOLTIP
    } else {
        NO_DATA_TOOLTIP
    };
    let status = view! {
        <div id=format!("widget-incomplete-tooltip-{}", widget.id)>
            <span class="dashboard-status" data-color="red">
                <span class="dashboard-status-content">{text}</span>
            </span>
        </div>
    }
    .into_any();
    view! {
        <div class="dashboard-status-container">
            <Tooltip trigger=status content=tooltip.to_string() side=TooltipSide::Top />
        </div>
    }
}

fn iframe_content(widget: &DashboardWidget) -> AnyView {
    let Some(url) = widget.iframe_url().map(str::to_string) else {
        return view! {
            <div class="dashboard-iframe-container">
                <div class="dashboard-iframe-error">{no_data_display(widget)}</div>
            </div>
        }
        .into_any();
    };
    let loaded = RwSignal::new(false);
    view! {
        <div class="dashboard-iframe-container">
            <Show when=move || !loaded.get() fallback=|| view! { <span /> }>
                <div class="dashboard-iframe-loading">
                    <Skeleton width="120px" height="24px" />
                </div>
            </Show>
            <iframe
                src=url
                title=widget.title.clone()
                sandbox=IFRAME_SANDBOX
                allow="encrypted-media"
                allowfullscreen=""
                on:load=move |_| loaded.set(true)
            ></iframe>
        </div>
    }
    .into_any()
}

#[component]
pub fn DashboardWidgetPlaceholder(
    #[prop(optional)] on_click: Option<Callback<()>>,
) -> impl IntoView {
    let click = on_click;
    view! {
        <div
            class="widget dashboard-widget-placeholder"
            data-secondary-background="true"
            on:click=move |_| {
                if let Some(callback) = &click {
                    callback.run(());
                }
            }
        >
            <WidgetCardHeader title=String::from("Add Widget") empty=true />
            <div class="record-grid-empty">
                <AnimatedPlaceholder placeholder=PlaceholderType::NoWidgets />
                <div class="record-grid-empty-content">
                    <div class="record-grid-empty-title">"Add widget"</div>
                    <div class="record-grid-empty-description">
                        "Click to add your first widget"
                    </div>
                </div>
            </div>
        </div>
    }
}

#[cfg(test)]
mod tests {
    use front_ui::tokens::Scheme;

    use super::*;
    use front_core::projection::FieldMetadata;

    fn render(view: impl IntoView) -> String {
        Owner::default().with(|| {
            provide_context(RwSignal::new(Scheme::Light));
            view.into_view().to_html()
        })
    }

    fn render_themed(make: impl FnOnce() -> AnyView, scheme: Scheme) -> String {
        Owner::default().with(|| {
            provide_context(RwSignal::new(scheme));
            make().into_view().to_html()
        })
    }

    fn graph_widget(id: &str, title: &str, configuration: Value) -> Value {
        json!({
            "id": id,
            "title": title,
            "type": "GRAPH",
            "objectMetadataId": "object-1",
            "gridPosition": { "column": 6, "columnSpan": 6, "row": 0, "rowSpan": 6 },
            "configuration": configuration
        })
    }

    #[test]
    fn grid_placement_uses_one_based_grid_lines() {
        let widget = parse_widget(&graph_widget("w1", "Deals", json!({})));
        assert_eq!(
            widget.geometry.placement(),
            "--widget-column-start: 7;--widget-column-span: 6;--widget-row-start: 1;--widget-row-span: 6"
        );
    }

    #[test]
    fn the_page_layout_query_reads_the_position_union_with_inline_fragments() {
        assert!(PAGE_LAYOUT_QUERY.contains(
            "... on PageLayoutWidgetGridPosition { layoutMode row column rowSpan columnSpan }"
        ));
        assert!(PAGE_LAYOUT_QUERY.contains(
            "... on PageLayoutWidgetVerticalListPosition { layoutMode index heightBehavior }"
        ));
        assert!(PAGE_LAYOUT_QUERY.contains("... on PageLayoutWidgetCanvasPosition { layoutMode }"));
        assert!(
            !PAGE_LAYOUT_QUERY.contains("position { __typename layoutMode"),
            "the reference rejects a member field read straight off the union"
        );
    }

    #[test]
    fn the_widget_geometry_survives_the_union_response_with_the_other_members_null() {
        let widget = parse_widget(&json!({
            "id": "w1",
            "title": "Deals",
            "type": "GRAPH",
            "gridPosition": { "column": 0, "columnSpan": 12, "row": 0, "rowSpan": 1 },
            "position": {
                "__typename": "PageLayoutWidgetGridPosition",
                "layoutMode": "GRID",
                "row": 4,
                "column": 2,
                "rowSpan": 3,
                "columnSpan": 5,
                "index": null,
                "heightBehavior": null
            },
            "configuration": {}
        }));

        assert_eq!(
            widget.geometry,
            WidgetGeometry {
                column: 2,
                column_span: 5,
                row: 4,
                row_span: 3
            }
        );
    }

    #[test]
    fn geometry_reads_the_grid_union_first_and_the_legacy_column_as_fallback() {
        let moved = parse_widget(&json!({
            "id": "w1",
            "title": "Deals",
            "type": "GRAPH",
            "gridPosition": { "column": 0, "columnSpan": 12, "row": 0, "rowSpan": 1 },
            "position": {
                "__typename": "PageLayoutWidgetGridPosition",
                "layoutMode": "GRID",
                "column": 2,
                "columnSpan": 5,
                "row": 4,
                "rowSpan": 3
            },
            "configuration": {}
        }));
        assert_eq!(
            moved.geometry,
            WidgetGeometry {
                column: 2,
                column_span: 5,
                row: 4,
                row_span: 3
            }
        );

        let stacked = parse_widget(&json!({
            "id": "w2",
            "title": "Timeline",
            "type": "TIMELINE",
            "gridPosition": { "column": 1, "columnSpan": 6, "row": 7, "rowSpan": 2 },
            "position": {
                "__typename": "PageLayoutWidgetVerticalListPosition",
                "layoutMode": "VERTICAL_LIST",
                "index": 0
            },
            "configuration": {}
        }));
        assert_eq!(
            stacked.geometry,
            WidgetGeometry {
                column: 1,
                column_span: 6,
                row: 7,
                row_span: 2
            }
        );
    }

    #[test]
    fn the_grid_renders_one_item_per_widget_in_reading_order() {
        let layout = parse_layout(&json!({
            "type": "DASHBOARD",
            "tabs": [{
                "id": "tab-1",
                "title": "Tab 1",
                "position": 0,
                "layoutMode": "GRID",
                "widgets": [
                    graph_widget("second", "Revenue Timeline", json!({ "configurationType": "LINE_CHART" })),
                    {
                        "id": "first",
                        "title": "Untitled Rich Text",
                        "type": "STANDALONE_RICH_TEXT",
                        "gridPosition": { "column": 0, "columnSpan": 6, "row": 0, "rowSpan": 6 },
                        "configuration": {
                            "configurationType": "STANDALONE_RICH_TEXT",
                            "body": { "tiptap": "{\"type\":\"doc\",\"content\":[{\"type\":\"paragraph\",\"content\":[{\"type\":\"text\",\"text\":\"Welcome\"}]}]}" }
                        }
                    }
                ]
            }]
        }));
        let html = render(render_dashboard(&layout, None, None));
        let nodes = crate::rendered_dom::rendered_nodes(&html);
        assert_eq!(
            nodes
                .iter()
                .filter(|node| node.has_class("react-grid-item"))
                .count(),
            2
        );
        assert!(
            html.find("Untitled Rich Text") < html.find("Revenue Timeline"),
            "{html}"
        );
        assert!(
            nodes
                .iter()
                .any(|node| node.has_class("page-layout-grid") && node.tag == "div"),
            "{html}"
        );
    }

    #[test]
    fn a_rich_text_card_drops_the_header_and_renders_the_document() {
        let widget = parse_widget(&json!({
            "id": "rich-1",
            "title": "Untitled Rich Text",
            "type": "STANDALONE_RICH_TEXT",
            "gridPosition": { "column": 0, "columnSpan": 6, "row": 0, "rowSpan": 6 },
            "configuration": {
                "configurationType": "STANDALONE_RICH_TEXT",
                "body": {
                    "tiptap": "{\"type\":\"doc\",\"content\":[{\"type\":\"heading\",\"attrs\":{\"level\":3},\"content\":[{\"type\":\"text\",\"text\":\"Welcome\"}]},{\"type\":\"paragraph\",\"content\":[{\"type\":\"text\",\"text\":\"click \"},{\"type\":\"text\",\"text\":\"Edit\",\"marks\":[{\"type\":\"code\"}]},{\"type\":\"text\",\"text\":\" here \"},{\"type\":\"text\",\"text\":\"docs\",\"marks\":[{\"type\":\"link\",\"attrs\":{\"href\":\"https://docs.twenty.com/x\"}}]}]}]}"
                }
            }
        }));
        let html = render(view! { <WidgetCard widget=widget /> });
        let nodes = crate::rendered_dom::rendered_nodes(&html);
        let card = nodes
            .iter()
            .find(|node| node.has_class("widget"))
            .expect("card");
        assert_eq!(
            card.attribute("data-secondary-background"),
            Some("true"),
            "{html}"
        );
        assert!(card.has_class("widget-header-less"), "{html}");
        assert_eq!(
            nodes
                .iter()
                .filter(|node| node.has_class("widget-card-header"))
                .count(),
            0,
            "{html}"
        );
        assert!(html.contains(">Welcome<"), "{html}");
        assert!(html.contains("<code>Edit</code>"), "{html}");
        assert!(html.contains("https://docs.twenty.com/x"), "{html}");
        assert!(html.contains("<span>click </span>"), "{html}");
    }

    #[test]
    fn a_graph_card_keeps_the_header_and_renders_the_empty_chart_layer() {
        let widget = parse_widget(&graph_widget(
            "w1",
            "Deals by Company",
            json!({ "configurationType": "PIE_CHART" }),
        ));
        let html = render(view! { <WidgetCard widget=widget /> });
        let nodes = crate::rendered_dom::rendered_nodes(&html);
        assert_eq!(
            nodes
                .iter()
                .filter(|node| node.has_class("widget-card-header"))
                .count(),
            1
        );
        assert!(html.contains("Deals by Company"), "{html}");
        let surface = nodes
            .iter()
            .find(|node| node.tag == "svg")
            .expect("surface");
        assert_eq!(surface.attribute("width"), Some("100%"));
        assert!(html.contains("No data"), "{html}");
        assert!(!html.contains("dashboard-status"), "{html}");
    }

    #[test]
    fn a_graph_without_chart_configuration_falls_back_to_the_status_pill() {
        let widget = parse_widget(&graph_widget("w1", "Broken chart", json!({})));
        let html = render(view! { <WidgetCard widget=widget /> });
        let nodes = crate::rendered_dom::rendered_nodes(&html);
        let pill = nodes
            .iter()
            .find(|node| node.has_class("dashboard-status"))
            .expect("pill");
        assert_eq!(pill.attribute("data-color"), Some("red"));
        assert_eq!(
            nodes
                .iter()
                .find(|node| node
                    .attribute("id")
                    .unwrap_or_default()
                    .starts_with("widget-incomplete-tooltip-"))
                .map(|node| node.attribute("id")),
            Some(Some("widget-incomplete-tooltip-w1")),
            "{html}"
        );
        assert!(html.contains(NO_DATA_LABEL), "{html}");
        assert!(
            nodes.iter().any(|node| {
                node.has_class("t-tooltip-trigger")
                    && node
                        .attribute("aria-describedby")
                        .is_some_and(|id| id.ends_with("-popup"))
            }),
            "{html}"
        );
    }

    #[test]
    fn an_iframe_card_renders_the_frame_and_its_loading_overlay() {
        let widget = parse_widget(&json!({
            "id": "iframe-1",
            "title": "Stock market (Iframe)",
            "type": "IFRAME",
            "gridPosition": { "column": 6, "columnSpan": 6, "row": 12, "rowSpan": 8 },
            "configuration": { "configurationType": "IFRAME", "url": "https://www.tradingview.com/embed-widget/hotlists/?locale=en" }
        }));
        let html = render(view! { <WidgetCard widget=widget /> });
        let nodes = crate::rendered_dom::rendered_nodes(&html);
        let frame = nodes
            .iter()
            .find(|node| node.tag == "iframe")
            .expect("frame");
        assert_eq!(
            frame.attribute("src"),
            Some("https://www.tradingview.com/embed-widget/hotlists/?locale=en")
        );
        assert_eq!(frame.attribute("title"), Some("Stock market (Iframe)"));
        assert_eq!(
            frame.attribute("sandbox"),
            Some("allow-scripts allow-forms allow-popups allow-same-origin")
        );
        assert!(
            nodes
                .iter()
                .any(|node| node.has_class("dashboard-iframe-loading")),
            "{html}"
        );
    }

    #[test]
    fn an_iframe_without_an_http_target_shows_the_invalid_url_status() {
        let widget = parse_widget(&json!({
            "id": "iframe-2",
            "title": "Broken",
            "type": "IFRAME",
            "gridPosition": { "column": 0, "columnSpan": 6, "row": 0, "rowSpan": 4 },
            "configuration": { "configurationType": "IFRAME", "url": "file:///etc/passwd" }
        }));
        let html = render(view! { <WidgetCard widget=widget /> });
        let nodes = crate::rendered_dom::rendered_nodes(&html);
        assert!(html.contains(INVALID_URL_LABEL), "{html}");
        assert!(
            nodes.iter().any(|node| {
                node.has_class("t-tooltip-trigger")
                    && node
                        .attribute("aria-describedby")
                        .is_some_and(|id| id.ends_with("-popup"))
            }),
            "{html}"
        );
        assert!(!html.contains("<iframe"), "{html}");
    }

    #[test]
    fn the_status_tooltip_renders_the_reference_copy_once_open() {
        let open = Signal::from(RwSignal::new(true));
        let no_data = render(view! {
            <Tooltip
                trigger=view! { <span class="dashboard-status">"x"</span> }.into_any()
                content=NO_DATA_TOOLTIP.to_string()
                side=TooltipSide::Top
                open=open
            />
        });
        assert!(no_data.contains(NO_DATA_TOOLTIP), "{no_data}");
        assert!(no_data.contains("role=\"tooltip\""), "{no_data}");
        let invalid = render(view! {
            <Tooltip
                trigger=view! { <span class="dashboard-status">"x"</span> }.into_any()
                content=INVALID_URL_TOOLTIP.to_string()
                side=TooltipSide::Top
                open=open
            />
        });
        assert!(invalid.contains(INVALID_URL_TOOLTIP), "{invalid}");
    }

    #[test]
    fn an_empty_dashboard_renders_the_reference_placeholder() {
        let layout = parse_layout(&json!({
            "type": "DASHBOARD",
            "tabs": [{ "id": "tab-1", "title": "Tab 1", "position": 0, "layoutMode": "GRID", "widgets": [] }]
        }));
        let html = render_themed(|| render_dashboard(&layout, None, None), Scheme::Light);
        let nodes = crate::rendered_dom::rendered_nodes(&html);
        let item = nodes
            .iter()
            .find(|node| node.has_class("react-grid-item"))
            .expect("placeholder item");
        assert_eq!(item.attribute("data-select-disable"), Some("true"));
        assert_eq!(
            item.attribute("style"),
            Some("--widget-column-start: 1;--widget-column-span: 4;--widget-row-start: 1;--widget-row-span: 4;")
        );
        assert!(html.contains("Add Widget"), "{html}");
        assert!(html.contains("Add widget"), "{html}");
        assert!(html.contains("Click to add your first widget"), "{html}");
        assert!(
            html.find("Add Widget") < html.find("Click to add your first widget"),
            "{html}"
        );
        let card = nodes
            .iter()
            .find(|node| node.has_class("dashboard-widget-placeholder"))
            .expect("placeholder card");
        assert_eq!(card.attribute("data-secondary-background"), Some("true"));
        assert!(
            nodes.iter().any(|node| node.has_class("record-grid-empty")),
            "{html}"
        );
        assert!(html.contains("/images/placeholders/background/no_widgets_bg.png"));
        assert!(html.contains("/images/placeholders/moving-image/no_widgets.png"));
        assert!(!html.contains("dark-"), "{html}");
    }

    #[test]
    fn the_placeholder_art_follows_the_scheme_and_ships_with_the_bundle() {
        let dark = render_themed(
            || view! { <DashboardWidgetPlaceholder /> }.into_any(),
            Scheme::Dark,
        );
        assert!(dark.contains("/images/placeholders/dark-background/no_widgets_bg.png"));
        assert!(dark.contains("/images/placeholders/dark-moving-image/no_widgets.png"));
        let light = render_themed(
            || view! { <DashboardWidgetPlaceholder /> }.into_any(),
            Scheme::Light,
        );
        assert!(light.contains("/images/placeholders/background/no_widgets_bg.png"));
        assert!(!light.contains("dark-"), "{light}");
        assert_eq!(
            crate::rendered_dom::rendered_nodes(&light)
                .iter()
                .filter(|node| node.has_class("record-grid-empty-placeholder"))
                .count(),
            1,
            "the placeholder images must come from the shared AnimatedPlaceholder"
        );
    }

    #[test]
    fn a_layout_without_dashboard_widgets_renders_no_grid() {
        let layout = parse_layout(&json!({
            "type": "RECORD_PAGE",
            "tabs": [{ "id": "tab-1", "title": "About", "position": 0, "layoutMode": "VERTICAL_LIST", "widgets": [] }]
        }));
        let html = render(render_dashboard(&layout, None, None));
        assert!(!html.contains("page-layout-grid"), "{html}");
        assert!(!html.contains("widget-card"), "{html}");
    }

    #[test]
    fn tabs_order_by_position_before_the_first_one_renders() {
        let layout = parse_layout(&json!({
            "type": "DASHBOARD",
            "tabs": [
                { "id": "tab-2", "title": "Second", "position": 1, "layoutMode": "GRID", "widgets": [
                    graph_widget("w2", "Later", json!({ "configurationType": "BAR_CHART" }))
                ] },
                { "id": "tab-1", "title": "First", "position": 0, "layoutMode": "GRID", "widgets": [
                    graph_widget("w1", "Earlier", json!({ "configurationType": "BAR_CHART" }))
                ] }
            ]
        }));
        assert_eq!(
            layout.active_tab().map(|tab| tab.id.as_str()),
            Some("tab-1")
        );
        let html = render(render_dashboard(&layout, None, None));
        assert!(html.contains("Earlier"), "{html}");
        assert!(!html.contains("Later"), "{html}");
    }

    #[test]
    fn the_capture_layout_renders_every_measured_widget() {
        let captured = include_str!("../../../parity/dashboards/port-layout-2026-12-01.json");
        let payload: Value = serde_json::from_str(captured).expect("captured layout");
        let layout = parse_layout(&payload["data"]["getPageLayout"]);
        assert_eq!(layout.layout_type, "DASHBOARD");
        let tab = layout.active_tab().expect("first tab");
        assert_eq!(tab.widgets.len(), 8);
        let html = render_themed(|| render_dashboard(&layout, None, None), Scheme::Light);
        assert_eq!(
            crate::rendered_dom::rendered_nodes(&html)
                .iter()
                .filter(|node| node.has_class("react-grid-item"))
                .count(),
            8
        );
        assert_eq!(
            crate::rendered_dom::rendered_nodes(&html)
                .iter()
                .filter(|node| node.tag == "iframe")
                .count(),
            1
        );
        assert_eq!(
            crate::rendered_dom::rendered_nodes(&html)
                .iter()
                .filter(|node| node.has_class("graph-widget-chart-container"))
                .count(),
            6
        );
        assert!(html.contains("Welcome to your workspace"), "{html}");
    }

    fn widget(id: &str, title: &str, geometry: WidgetGeometry) -> DashboardWidget {
        DashboardWidget {
            id: id.to_string(),
            title: title.to_string(),
            widget_type: GRAPH_TYPE.to_string(),
            object_metadata_id: "object-1".to_string(),
            configuration: json!({ "configurationType": "BAR_CHART" }),
            geometry,
            view_draft: None,
        }
    }

    fn tab(id: &str, title: &str, widgets: Vec<DashboardWidget>) -> DashboardTab {
        DashboardTab {
            id: id.to_string(),
            title: title.to_string(),
            layout_mode: GRID_TYPE.to_string(),
            widgets,
        }
    }

    fn cell(column: i64, row: i64) -> WidgetGeometry {
        WidgetGeometry {
            column,
            column_span: 1,
            row,
            row_span: 1,
        }
    }

    #[test]
    fn the_bulk_input_carries_the_whole_desired_layout() {
        let persisted = vec![
            tab("tab-1", "One", vec![widget("w1", "Chart", cell(0, 0))]),
            tab("tab-2", "Two", Vec::new()),
        ];
        let mut draft = persisted.clone();
        draft[0].title = "Renamed".to_string();
        draft[0].widgets[0].geometry.row = 4;
        draft.remove(1);
        draft.push(tab(
            "7da77a7a-0000-4000-8000-000000000001",
            "Untitled",
            vec![widget(
                "7da77a7a-0000-4000-8000-000000000002",
                "New",
                cell(6, 0),
            )],
        ));
        let input = bulk_layout_input("Parity Board", "DASHBOARD", &draft);
        assert_eq!(input["name"], "Parity Board");
        assert_eq!(input["type"], "DASHBOARD");
        assert_eq!(input["tabs"].as_array().map(Vec::len), Some(2));
        assert_eq!(input["tabs"][0]["id"], "tab-1");
        assert_eq!(input["tabs"][0]["title"], "Renamed");
        assert_eq!(input["tabs"][0]["position"], 0);
        assert_eq!(input["tabs"][0]["layoutMode"], GRID_TYPE);
        assert_eq!(input["tabs"][0]["widgets"][0]["id"], "w1");
        assert_eq!(input["tabs"][0]["widgets"][0]["pageLayoutTabId"], "tab-1");
        assert_eq!(input["tabs"][0]["widgets"][0]["position"]["row"], 4);
        assert!(
            !input["tabs"]
                .as_array()
                .unwrap()
                .iter()
                .any(|entry| entry["id"] == "tab-2"),
            "the removed tab is absent from the input so the server diff deletes it"
        );
        assert_eq!(
            input["tabs"][1]["id"],
            "7da77a7a-0000-4000-8000-000000000001"
        );
        assert_eq!(input["tabs"][1]["position"], 1);
        assert_eq!(
            input["tabs"][1]["widgets"][0]["id"],
            "7da77a7a-0000-4000-8000-000000000002"
        );
    }

    #[test]
    fn an_emptied_tab_is_submitted_without_the_widget_it_lost() {
        let persisted = vec![tab("tab-1", "One", vec![widget("w1", "Chart", cell(0, 0))])];
        let draft = vec![tab("tab-1", "One", Vec::new())];
        let input = bulk_layout_input("Parity Board", "DASHBOARD", &draft);
        assert_eq!(
            input["tabs"][0]["widgets"].as_array().map(Vec::len),
            Some(0)
        );
        assert!(persisted != draft, "emptying a tab is a change");
    }

    #[test]
    fn the_overlay_rows_keep_the_minimum_and_follow_the_content() {
        let layout = parse_layout(&json!({
            "type": "DASHBOARD",
            "tabs": [{
                "id": "tab-1",
                "title": "Tab 1",
                "position": 0,
                "layoutMode": "GRID",
                "widgets": [graph_widget("w1", "Chart", json!({ "configurationType": "BAR_CHART" }))]
            }]
        }));
        let widgets = layout.active_tab().expect("tab").widgets.clone();
        assert_eq!(total_grid_rows(&widgets), GRID_MIN_ROWS);
        assert_eq!(
            overlay_cell_count(GRID_MIN_ROWS, GRID_COLUMNS),
            (GRID_MIN_ROWS * GRID_COLUMNS) as usize
        );
        let mut taller = widgets.clone();
        taller[0].geometry.row = 40;
        assert_eq!(total_grid_rows(&taller), 40 + 6 + GRID_BUFFER_ROWS);
        assert_eq!(total_grid_rows(&[]), GRID_MIN_ROWS);
    }

    #[test]
    fn overlay_cells_map_onto_grid_positions() {
        assert_eq!(cell_geometry(0, GRID_COLUMNS), cell(0, 0));
        assert_eq!(cell_geometry(13, GRID_COLUMNS), cell(1, 1));
        let id = cell_id(3, 7);
        assert_eq!(id, "cell-3-7");
        assert_eq!(parse_cell_id(&id), Some(cell(3, 7)));
        assert_eq!(parse_cell_id("widget-3"), None);
        assert_eq!(parse_cell_id("cell-x-7"), None);
    }

    #[test]
    fn the_grid_step_follows_the_reference_grid_metrics() {
        let step = grid_step(1000.0);
        assert_eq!(step.row_step, GRID_ROW_HEIGHT_PX + GRID_MARGIN_PX);
        let inner = 1000.0 - 2.0 * GRID_PADDING_PX;
        let expected = (inner - GRID_MARGIN_PX * (GRID_COLUMNS as f64 + 1.0)) / GRID_COLUMNS as f64;
        assert!(
            (step.column_step - expected).abs() < 0.001,
            "{} vs {}",
            step.column_step,
            expected
        );
        assert!(grid_step(0.0).column_step < 0.0);
    }

    #[test]
    fn the_widget_size_prefers_the_type_then_the_chart() {
        let (default, minimum) = widget_size(IFRAME_TYPE, "");
        assert_eq!((default.columns, default.rows), (6, 6));
        assert_eq!((minimum.columns, minimum.rows), (4, 5));
        let (default, minimum) = widget_size(GRAPH_TYPE, "PIE_CHART");
        assert_eq!((default.columns, default.rows), (4, 4));
        assert_eq!((minimum.columns, minimum.rows), (3, 4));
        let (default, minimum) = widget_size(GRAPH_TYPE, "");
        assert_eq!((default.columns, default.rows), (4, 4));
        assert_eq!((minimum.columns, minimum.rows), (2, 2));
    }

    #[test]
    fn a_picked_widget_lands_on_the_selected_cell() {
        let (default, minimum) = widget_size(GRAPH_TYPE, "PIE_CHART");
        assert_eq!(
            default_widget_position(Some(cell(9, 20)), default, minimum),
            WidgetGeometry {
                column: 9,
                column_span: 3,
                row: 20,
                row_span: 4
            }
        );
        let (iframe_default, iframe_minimum) = widget_size(IFRAME_TYPE, "");
        assert_eq!(
            default_widget_position(Some(cell(9, 20)), iframe_default, iframe_minimum),
            WidgetGeometry {
                column: 8,
                column_span: 4,
                row: 20,
                row_span: 5
            }
        );
        assert_eq!(
            default_widget_position(None, default, minimum),
            WidgetGeometry {
                column: 0,
                column_span: 4,
                row: 0,
                row_span: 4
            }
        );
    }

    #[test]
    fn dragging_snaps_to_the_grid_and_stays_inside_it() {
        let interaction = GridInteraction {
            widget_id: "w1".to_string(),
            axis: None,
            origin: WidgetGeometry {
                column: 4,
                column_span: 6,
                row: 0,
                row_span: 6,
            },
            pointer_x: 0.0,
            pointer_y: 0.0,
            column_step: 73.333_333_333_333_33,
            row_step: 63.0,
            minimum: WidgetSize {
                columns: 2,
                rows: 2,
            },
        };
        assert_eq!(
            interacted_geometry(&interaction, 73.4, 126.0),
            WidgetGeometry {
                column: 5,
                column_span: 6,
                row: 2,
                row_span: 6
            }
        );
        assert_eq!(
            interacted_geometry(&interaction, 733.4, -100.0).column,
            GRID_COLUMNS - 6
        );
        assert_eq!(interacted_geometry(&interaction, -733.4, 0.0).column, 0);
        assert_eq!(interacted_geometry(&interaction, 0.0, -100.0).row, 0);
        assert_eq!(
            interacted_geometry(&interaction, 0.0, 0.0),
            interaction.origin
        );
    }

    #[test]
    fn each_resize_axis_moves_its_own_edges() {
        let origin = WidgetGeometry {
            column: 2,
            column_span: 6,
            row: 3,
            row_span: 4,
        };
        let minimum = WidgetSize {
            columns: 2,
            rows: 2,
        };
        let for_axis = |axis: ResizeAxis| GridInteraction {
            widget_id: "w1".to_string(),
            axis: Some(axis),
            origin,
            pointer_x: 0.0,
            pointer_y: 0.0,
            column_step: 73.333_333_333_333_33,
            row_step: 63.0,
            minimum,
        };
        let west = interacted_geometry(&for_axis(ResizeAxis::W), -73.34, 0.0);
        assert_eq!(
            west,
            WidgetGeometry {
                column: 1,
                column_span: 7,
                row: 3,
                row_span: 4
            }
        );
        let east = interacted_geometry(&for_axis(ResizeAxis::E), 73.34, 0.0);
        assert_eq!(east.column, 2);
        assert_eq!(east.column_span, 7);
        let north = interacted_geometry(&for_axis(ResizeAxis::N), 0.0, -63.0);
        assert_eq!(
            north,
            WidgetGeometry {
                column: 2,
                column_span: 6,
                row: 2,
                row_span: 5
            }
        );
        let south = interacted_geometry(&for_axis(ResizeAxis::S), 0.0, 63.0);
        assert_eq!(south.row, 3);
        assert_eq!(south.row_span, 5);
        let corner = interacted_geometry(&for_axis(ResizeAxis::SW), -73.34, 63.0);
        assert_eq!(
            corner,
            WidgetGeometry {
                column: 1,
                column_span: 7,
                row: 3,
                row_span: 5
            }
        );
        let shrunk = interacted_geometry(&for_axis(ResizeAxis::E), -366.67, 0.0);
        assert_eq!(shrunk.column_span, minimum.columns);
        let clamped = interacted_geometry(&for_axis(ResizeAxis::SE), 733.34, 0.0);
        assert_eq!(clamped.column, origin.column);
        assert_eq!(clamped.column + clamped.column_span, GRID_COLUMNS);
        let above = interacted_geometry(&for_axis(ResizeAxis::NW), -1000.0, -1000.0);
        assert_eq!(above.column, 0);
        assert_eq!(above.row, 0);
    }

    #[test]
    fn the_picker_titles_number_repeated_charts() {
        let item = WIDGET_PICKER_ITEMS
            .iter()
            .find(|item| item.configuration_type == "BAR_CHART" && item.bar_layout != "HORIZONTAL")
            .expect("vertical bar picker item");
        let tabs = vec![tab(
            "tab-1",
            "One",
            vec![widget("w1", "Vertical Bar Chart 1", cell(0, 0))],
        )];
        assert_eq!(widget_title_for_item(item, &tabs), "Vertical Bar Chart 2");
        assert_eq!(widget_title_for_item(item, &[]), "Vertical Bar Chart 1");
        let rich_text = WIDGET_PICKER_ITEMS
            .iter()
            .find(|item| item.widget_type == RICH_TEXT_TYPE)
            .expect("rich text picker item");
        assert_eq!(
            widget_title_for_item(rich_text, &tabs),
            "Untitled Rich Text"
        );
    }

    #[test]
    fn the_default_configurations_match_the_reference_shapes() {
        let iframe = WIDGET_PICKER_ITEMS
            .iter()
            .find(|item| item.widget_type == IFRAME_TYPE)
            .expect("iframe picker item");
        assert_eq!(
            default_widget_configuration(iframe, &ChartDefaults::default()),
            json!({
                "__typename": "IframeConfiguration",
                "configurationType": "IFRAME",
                "url": null
            })
        );
        let bar = WIDGET_PICKER_ITEMS
            .iter()
            .find(|item| item.configuration_type == "BAR_CHART" && item.bar_layout == "HORIZONTAL")
            .expect("horizontal bar picker item");
        let configuration = default_widget_configuration(bar, &ChartDefaults::default());
        assert_eq!(configuration["configurationType"], "BAR_CHART");
        assert_eq!(configuration["layout"], "HORIZONTAL");
        assert_eq!(current_graph_key(&configuration), Some("HORIZONTAL_BAR"));
        assert_eq!(current_graph_key(&json!({})), None);
    }

    #[test]
    fn the_chart_defaults_come_from_the_opportunity_fields() {
        let objects = vec![ObjectMetadata {
            id: "opportunity-1".to_string(),
            name_singular: "opportunity".to_string(),
            name_plural: "opportunities".to_string(),
            fields_list: vec![
                FieldMetadata {
                    id: "amount-1".to_string(),
                    name: "amount".to_string(),
                    ..FieldMetadata::default()
                },
                FieldMetadata {
                    id: "stage-1".to_string(),
                    name: "stage".to_string(),
                    ..FieldMetadata::default()
                },
            ],
            ..ObjectMetadata::default()
        }];
        let defaults = chart_defaults_from_objects(&objects);
        assert_eq!(defaults.object_metadata_id, "opportunity-1");
        assert_eq!(defaults.aggregate_field_metadata_id, "amount-1");
        assert_eq!(defaults.group_by_field_metadata_id, "stage-1");

        let bar = WIDGET_PICKER_ITEMS
            .iter()
            .find(|item| item.configuration_type == "BAR_CHART")
            .expect("bar picker item");
        let configuration = default_widget_configuration(bar, &defaults);
        assert_eq!(configuration["aggregateFieldMetadataId"], "amount-1");
        assert_eq!(
            configuration["primaryAxisGroupByFieldMetadataId"],
            "stage-1"
        );
        assert_eq!(configuration["aggregateOperation"], "SUM");
        assert_eq!(configuration["primaryAxisOrderBy"], "FIELD_POSITION_ASC");
        assert_eq!(configuration["axisNameDisplay"], "NONE");
        assert_eq!(configuration["timezone"], Value::Null);
        assert_eq!(configuration["firstDayOfTheWeek"], Value::Null);

        let pie = WIDGET_PICKER_ITEMS
            .iter()
            .find(|item| item.configuration_type == "PIE_CHART")
            .expect("pie picker item");
        let pie_configuration = default_widget_configuration(pie, &defaults);
        assert_eq!(pie_configuration["groupByFieldMetadataId"], "stage-1");
    }

    #[test]
    fn the_user_preferences_feed_the_chart_defaults() {
        let user = json!({
            "workspaceMember": { "timeZone": "system", "calendarStartDay": 7 }
        });
        let (timezone, first_day_of_the_week) = chart_user_preferences(&user);
        assert_eq!(timezone.as_deref(), Some("system"));
        assert_eq!(first_day_of_the_week, Some(7));
    }

    #[test]
    fn a_picked_card_carries_the_reference_defaults() {
        let item = WIDGET_PICKER_ITEMS
            .iter()
            .find(|item| item.widget_type == IFRAME_TYPE)
            .expect("iframe picker item");
        let widget = widget_from_picker(
            item,
            &[],
            Some(cell(4, 12)),
            "7da77a7a-0000-4000-8000-000000000001".to_string(),
            &ChartDefaults::default(),
        );
        assert_eq!(widget.id, "7da77a7a-0000-4000-8000-000000000001");
        assert_eq!(widget.widget_type, IFRAME_TYPE);
        assert_eq!(widget.title, "Untitled iFrame");
        assert_eq!(widget.geometry.column, 4);
        assert_eq!(widget.geometry.row, 12);
        assert_eq!(widget.geometry.column_span, 4);
        assert_eq!(widget.geometry.row_span, 5);
    }

    #[test]
    fn a_draft_id_is_a_uuid_the_bulk_root_accepts() {
        let state = DashboardEditState::new();
        Owner::default().with(|| {
            let first = state.next_id();
            let second = state.next_id();
            assert_ne!(first, second);
            let widths: Vec<usize> = first.split('-').map(str::len).collect();
            assert_eq!(widths, vec![8, 4, 4, 4, 12], "{first} is not uuid-shaped");
            assert!(
                first.chars().all(|c| c.is_ascii_hexdigit() || c == '-'),
                "{first} is not uuid-shaped"
            );
        });
    }

    #[test]
    fn the_draft_ids_are_the_ids_the_saved_layout_keeps() {
        let tabs = vec![tab(
            "7da77a7a-0000-4000-8000-000000000001",
            "Untitled",
            vec![widget(
                "7da77a7a-0000-4000-8000-000000000002",
                "Chart",
                cell(0, 0),
            )],
        )];
        let input = bulk_layout_input("Parity Board", "DASHBOARD", &tabs);
        assert_eq!(input["tabs"][0]["id"], tabs[0].id);
        assert_eq!(input["tabs"][0]["widgets"][0]["id"], tabs[0].widgets[0].id);
    }

    #[test]
    fn the_widget_positions_serialize_as_the_reference_input() {
        let widget = widget(
            "w1",
            "Chart",
            WidgetGeometry {
                column: 3,
                column_span: 4,
                row: 6,
                row_span: 5,
            },
        );
        assert_eq!(
            widget_position_input(widget.geometry),
            json!({
                "layoutMode": "GRID",
                "row": 6,
                "column": 3,
                "rowSpan": 5,
                "columnSpan": 4
            })
        );
        let body = widget_input_body(&widget, "tab-1");
        assert_eq!(body["pageLayoutTabId"], "tab-1");
        assert_eq!(body["type"], GRAPH_TYPE);
        assert_eq!(body["objectMetadataId"], "object-1");
        assert_eq!(body["position"]["columnSpan"], 4);
    }

    #[test]
    fn the_bulk_save_documents_its_own_operation() {
        assert_eq!(
            operation_name(BULK_SAVE_MUTATION),
            "UpdatePageLayoutWithTabsAndWidgets"
        );
    }

    #[test]
    fn the_rendered_grid_prefers_the_viewed_tab() {
        let layout = parse_layout(&json!({
            "type": "DASHBOARD",
            "tabs": [
                { "id": "tab-1", "title": "First", "position": 0, "layoutMode": "GRID", "widgets": [
                    graph_widget("w1", "Alpha", json!({ "configurationType": "BAR_CHART" }))
                ] },
                { "id": "tab-2", "title": "Second", "position": 1, "layoutMode": "GRID", "widgets": [
                    graph_widget("w2", "Beta", json!({ "configurationType": "PIE_CHART" }))
                ] }
            ]
        }));
        let html = render(render_dashboard(&layout, Some("tab-2"), None));
        assert!(html.contains("Beta"), "{html}");
        assert!(!html.contains("Alpha"), "{html}");
        let fallback = render(render_dashboard(&layout, Some(""), None));
        assert!(fallback.contains("Alpha"), "{fallback}");
    }

    #[test]
    fn edit_mode_renders_the_drag_and_resize_affordances() {
        let layout = parse_layout(&json!({
            "type": "DASHBOARD",
            "tabs": [{
                "id": "tab-1",
                "title": "Tab 1",
                "position": 0,
                "layoutMode": "GRID",
                "widgets": [graph_widget("w1", "Chart", json!({ "configurationType": "BAR_CHART" }))]
            }]
        }));
        let html = render_themed(
            || {
                let state = DashboardEditState::new();
                state.sync(&layout);
                state.enter();
                view! { <DashboardSurface state=state layout=layout.clone() /> }.into_any()
            },
            Scheme::Light,
        );
        let nodes = crate::rendered_dom::rendered_nodes(&html);
        assert!(
            nodes.iter().any(|node| node.has_class("page-layout-grid")
                && node.attribute("data-editing") == Some("true")),
            "{html}"
        );
        assert!(
            nodes.iter().any(|node| node.has_class("drag-handle")),
            "{html}"
        );
        assert_eq!(
            nodes
                .iter()
                .filter(|node| node.has_class("widget-card-resize-handle"))
                .count(),
            RESIZE_HANDLE_AXES.len()
        );
        assert_eq!(
            nodes
                .iter()
                .filter(|node| node.has_class("page-layout-grid-cell"))
                .count(),
            overlay_cell_count(GRID_MIN_ROWS, GRID_COLUMNS)
        );
        assert_eq!(
            nodes
                .iter()
                .filter(|node| node.attribute("aria-label") == Some(REMOVE_WIDGET_LABEL))
                .count(),
            1
        );
        let card = nodes
            .iter()
            .find(|node| node.attribute("data-widget-id") == Some("w1"))
            .expect("widget card");
        assert_eq!(card.attribute("data-dragging"), None, "{html}");
        assert_eq!(card.attribute("data-resizing"), None, "{html}");
    }

    #[test]
    fn the_header_actions_follow_the_editing_flag() {
        let idle = render_themed(
            || {
                let state = DashboardEditState::new();
                view! { <DashboardEditActions state=state /> }.into_any()
            },
            Scheme::Light,
        );
        assert!(idle.contains(ACTION_EDIT_LABEL), "{idle}");
        assert_eq!(idle.matches("t-tooltip-trigger").count(), 1, "{idle}");
        assert!(!idle.contains(ACTION_SAVE_LABEL), "{idle}");
        let editing = render_themed(
            || {
                let state = DashboardEditState::new();
                state.enter();
                view! { <DashboardEditActions state=state /> }.into_any()
            },
            Scheme::Light,
        );
        assert!(editing.contains(ACTION_SAVE_LABEL), "{editing}");
        assert_eq!(editing.matches("t-tooltip-trigger").count(), 2, "{editing}");
        assert!(editing.contains(ACTION_CANCEL_LABEL), "{editing}");
        let saving = render_themed(
            || {
                let state = DashboardEditState::new();
                state.enter();
                state.saving.set(true);
                view! { <DashboardEditActions state=state /> }.into_any()
            },
            Scheme::Light,
        );
        assert!(saving.contains("disabled"), "{saving}");
    }

    #[test]
    fn view_mode_hides_the_editing_affordances() {
        let layout = parse_layout(&json!({
            "type": "DASHBOARD",
            "tabs": [{
                "id": "tab-1",
                "title": "Tab 1",
                "position": 0,
                "layoutMode": "GRID",
                "widgets": [graph_widget("w1", "Chart", json!({ "configurationType": "BAR_CHART" }))]
            }]
        }));
        let html = render_themed(
            || {
                let state = DashboardEditState::new();
                state.sync(&layout);
                view! { <DashboardSurface state=state layout=layout.clone() /> }.into_any()
            },
            Scheme::Light,
        );
        let nodes = crate::rendered_dom::rendered_nodes(&html);
        assert!(
            !nodes.iter().any(|node| node.has_class("drag-handle")),
            "{html}"
        );
        assert!(
            !nodes
                .iter()
                .any(|node| node.has_class("widget-card-resize-handle")),
            "{html}"
        );
        assert!(
            nodes
                .iter()
                .any(|node| node.has_class("page-layout-tab-list")),
            "{html}"
        );
        assert!(
            !nodes
                .iter()
                .any(|node| node.has_class("page-layout-tab-new")),
            "{html}"
        );
    }

    #[test]
    fn the_tab_strip_lists_every_tab_and_the_new_tab_action() {
        let layout = parse_layout(&json!({
            "type": "DASHBOARD",
            "tabs": [
                { "id": "tab-1", "title": "Overview", "position": 0, "layoutMode": "GRID", "widgets": [] },
                { "id": "tab-2", "title": "Pipeline", "position": 1, "layoutMode": "GRID", "widgets": [] }
            ]
        }));
        let html = render_themed(
            || {
                let state = DashboardEditState::new();
                state.sync(&layout);
                state.enter();
                view! { <DashboardSurface state=state layout=layout.clone() /> }.into_any()
            },
            Scheme::Light,
        );
        let nodes = crate::rendered_dom::rendered_nodes(&html);
        let tabs = nodes
            .iter()
            .filter(|node| node.attribute("role") == Some("tab"))
            .collect::<Vec<_>>();
        assert_eq!(tabs.len(), 2, "{html}");
        assert_eq!(
            nodes
                .iter()
                .filter(|node| {
                    node.has_class("page-layout-tab")
                        && node.parent_role.as_deref() == Some("tablist")
                })
                .count(),
            3,
            "{html}"
        );
        assert_eq!(
            nodes
                .iter()
                .filter(|node| node.has_class("page-layout-tab-measure-row"))
                .count(),
            1,
            "{html}"
        );
        assert_eq!(
            nodes
                .iter()
                .filter(|node| node.has_class("page-layout-tab-measure")
                    && node.attribute("inert").is_some()
                    && node.attribute("aria-hidden") == Some("true"))
                .count(),
            1,
            "the measurement mirror stays out of the accessibility tree"
        );
        assert_eq!(
            nodes
                .iter()
                .filter(|node| node.has_class("page-layout-tab-new"))
                .count(),
            1,
            "the add control is rendered once, the measurement mirror uses its own class"
        );
        assert_eq!(
            tabs.iter()
                .filter(|node| node.attribute("aria-selected") == Some("true"))
                .count(),
            1
        );
        assert!(html.contains("Overview"), "{html}");
        assert!(html.contains("Pipeline"), "{html}");
        assert!(html.contains(NEW_TAB_LABEL), "{html}");
    }

    fn two_tab_layout() -> DashboardLayout {
        parse_layout(&json!({
            "type": "DASHBOARD",
            "tabs": [
                { "id": "tab-1", "title": "Overview", "position": 0, "layoutMode": "GRID", "widgets": [] },
                { "id": "tab-2", "title": "Pipeline", "position": 1, "layoutMode": "VERTICAL_LIST", "widgets": [] }
            ]
        }))
    }

    fn route_recorder() -> (DashboardEditState, RwSignal<Vec<(String, bool)>>) {
        let state = DashboardEditState::new();
        let navigated = RwSignal::new(Vec::<(String, bool)>::new());
        state.set_route_sink(Callback::new(move |(id, replace): (String, bool)| {
            navigated.update(|calls| calls.push((id, replace)));
        }));
        (state, navigated)
    }

    #[test]
    fn a_dashboard_adds_a_tab_directly_like_the_reference() {
        Owner::default().with(|| {
            let layout = two_tab_layout();
            let (state, navigated) = route_recorder();
            state.sync(&layout);
            state.enter();
            state.add_tab();
            let draft = state.draft_layout();
            assert_eq!(draft.len(), 3, "{draft:?}");
            assert_eq!(draft[2].title, UNTITLED_TAB_LABEL);
            assert_eq!(
                navigated.get_untracked().last(),
                Some(&(draft[2].id.clone(), false)),
                "the reference creates the tab directly and pushes its id"
            );
            assert_eq!(
                state.active_tab_id.get_untracked(),
                draft[2].id,
                "the new tab becomes the active one"
            );
        });
    }

    #[test]
    fn the_route_hash_keeps_only_the_tab_segment() {
        assert_eq!(route_tab_id("#0f9d6b1c"), "0f9d6b1c");
        assert_eq!(route_tab_id("#0f9d6b1c/deals"), "0f9d6b1c");
        assert_eq!(route_tab_id(""), "");
        assert_eq!(route_tab_id("#"), "");
    }

    #[test]
    fn a_view_mode_tab_click_writes_the_tab_into_the_url() {
        Owner::default().with(|| {
            let layout = two_tab_layout();
            let (state, navigated) = route_recorder();
            state.sync(&layout);
            state.select_tab("tab-2");
            assert_eq!(state.active_tab_id.get_untracked(), "tab-2");
            assert_eq!(
                navigated.get_untracked(),
                vec![("tab-2".to_string(), false)],
                "the reference pushes #tabId so the tab survives a reload"
            );
            state.enter();
            state.select_tab("tab-1");
            assert_eq!(
                navigated.get_untracked(),
                vec![("tab-2".to_string(), false)],
                "the reference never rewrites the url while the layout is being edited"
            );
        });
    }

    #[test]
    fn a_route_hash_selects_the_tab_the_layout_arrives_under() {
        Owner::default().with(|| {
            let layout = two_tab_layout();
            let state = DashboardEditState::new();
            state.follow_route("#tab-2/widgets");
            state.sync(&layout);
            assert_eq!(state.active_tab_id.get_untracked(), "tab-2");
            state.follow_route("#tab-9");
            assert_eq!(
                state.active_tab_id.get_untracked(),
                "tab-2",
                "an unknown tab id leaves the rendered tab in place"
            );
        });
    }

    #[test]
    fn a_route_hash_absent_from_the_layout_falls_back_to_the_grid_tab() {
        Owner::default().with(|| {
            let layout = two_tab_layout();
            let state = DashboardEditState::new();
            state.follow_route("#tab-2");
            state.sync(&two_tab_layout());
            assert_eq!(
                state.active_tab_id.get_untracked(),
                "tab-2",
                "a tab that exists in the reloaded layout keeps its hash"
            );
            state.follow_route("#removed");
            state.sync(&layout);
            assert_eq!(
                state.active_tab_id.get_untracked(),
                "tab-1",
                "a hash that names no tab yields to the first grid tab"
            );
        });
    }

    #[test]
    fn the_view_body_renders_the_tab_the_url_names() {
        assert_eq!(view_tab_id("tab-2", "tab-1"), "tab-2");
        assert_eq!(view_tab_id("", "tab-2"), "tab-2");
        let layout = parse_layout(&json!({
            "type": "DASHBOARD",
            "tabs": [
                { "id": "tab-1", "title": "First", "position": 0, "layoutMode": "GRID", "widgets": [
                    graph_widget("w1", "Alpha", json!({ "configurationType": "BAR_CHART" }))
                ] },
                { "id": "tab-2", "title": "Second", "position": 1, "layoutMode": "GRID", "widgets": [
                    graph_widget("w2", "Beta", json!({ "configurationType": "PIE_CHART" }))
                ] }
            ]
        }));
        let html = render_themed(
            || {
                let state = DashboardEditState::new();
                state.follow_route("#tab-2");
                state.sync(&layout);
                view! { <DashboardSurface state=state layout=layout.clone() /> }.into_any()
            },
            Scheme::Light,
        );
        assert!(html.contains("Beta"), "{html}");
        assert!(!html.contains("Alpha"), "{html}");
    }

    #[test]
    fn cancelling_replaces_the_hash_of_a_discarded_tab() {
        Owner::default().with(|| {
            let layout = two_tab_layout();
            let (state, navigated) = route_recorder();
            state.sync(&layout);
            state.enter();
            state.add_tab();
            let draft = state.active_tab_id.get_untracked();
            assert_eq!(
                navigated.get_untracked().last(),
                Some(&(draft.clone(), false)),
                "the reference navigates to the tab it just created"
            );
            state.cancel();
            assert_eq!(state.active_tab_id.get_untracked(), "tab-1");
            assert_eq!(
                navigated.get_untracked().last(),
                Some(&("tab-1".to_string(), true)),
                "cancelling re-pins the stale hash without adding a history entry"
            );
        });
    }

    #[test]
    fn the_widget_picker_lists_the_reference_groups() {
        let layout = parse_layout(&json!({
            "type": "DASHBOARD",
            "tabs": [{ "id": "tab-1", "title": "Tab 1", "position": 0, "layoutMode": "GRID", "widgets": [] }]
        }));
        let objects = vec![ObjectMetadata {
            id: "object-1".to_string(),
            name_singular: "company".to_string(),
            label_plural: "Companies".to_string(),
            fields_list: vec![
                FieldMetadata {
                    id: "stage".to_string(),
                    name: "stage".to_string(),
                    field_type: "SELECT".to_string(),
                    is_active: true,
                    ..FieldMetadata::default()
                },
                FieldMetadata {
                    id: "created-at".to_string(),
                    name: "createdAt".to_string(),
                    field_type: "DATE_TIME".to_string(),
                    is_active: true,
                    is_system: true,
                    ..FieldMetadata::default()
                },
            ],
            ..ObjectMetadata::default()
        }];
        let html = render_themed(
            || {
                let state = DashboardEditState::new();
                state.sync(&layout);
                state.set_view_items(view_layout_items(&objects));
                state.set_front_components(vec![(
                    "component-1".to_string(),
                    "Status Card".to_string(),
                )]);
                state.start_editing();
                view! { <DashboardSurface state=state layout=layout.clone() /> }.into_any()
            },
            Scheme::Light,
        );
        assert!(html.contains(PICKER_TITLE), "{html}");
        assert!(html.contains(PICKER_CHARTS_GROUP), "{html}");
        assert!(html.contains(PICKER_VIEWS_GROUP), "{html}");
        assert!(html.contains(PICKER_OTHER_GROUP), "{html}");
        assert!(html.contains(PICKER_FRONT_COMPONENTS_GROUP), "{html}");
        assert!(html.contains("Status Card"), "{html}");
        for item in WIDGET_PICKER_ITEMS {
            assert!(
                html.contains(item.label),
                "{} missing from {html}",
                item.label
            );
        }
        assert!(html.contains("Close side panel"), "{html}");
    }

    #[test]
    fn the_empty_dashboard_offers_the_reference_placeholder() {
        let layout = parse_layout(&json!({
            "type": "DASHBOARD",
            "tabs": [{ "id": "tab-1", "title": "Tab 1", "position": 0, "layoutMode": "GRID", "widgets": [] }]
        }));
        let html = render_themed(
            || {
                let state = DashboardEditState::new();
                state.sync(&layout);
                state.enter();
                view! { <DashboardSurface state=state layout=layout.clone() /> }.into_any()
            },
            Scheme::Light,
        );
        assert!(html.contains("dashboard-widget-placeholder"), "{html}");
        assert!(html.contains("Add widget"), "{html}");
        assert!(html.contains("Click to add your first widget"), "{html}");
    }

    #[test]
    fn the_remove_action_only_shows_for_the_hovered_widget() {
        Owner::default().with(|| {
            let layout = parse_layout(&json!({
                "type": "DASHBOARD",
                "tabs": [{
                    "id": "tab-1",
                    "title": "Tab 1",
                    "position": 0,
                    "layoutMode": "GRID",
                    "widgets": [
                        graph_widget("w1", "First", json!({ "configurationType": "BAR_CHART" })),
                        graph_widget("w2", "Second", json!({ "configurationType": "PIE_CHART" }))
                    ]
                }]
            }));
            let state = DashboardEditState::new();
            state.sync(&layout);
            state.enter();
            assert!(!state.is_hovered("w1").get());
            state.hover_widget("w1");
            assert!(state.is_hovered("w1").get());
            assert!(!state.is_hovered("w2").get());
            state.leave_widget("w1");
            assert!(!state.is_hovered("w1").get());
            state.hover_widget("w2");
            state.remove_widget("w2");
            assert_eq!(state.tab_widgets().len(), 1);
            assert!(!state.is_hovered("w2").get());
            state.leave_widget("w1");
            assert!(state.has_widgets().get());
            state.remove_widget("w1");
            assert!(!state.has_widgets().get());
        });
    }

    #[test]
    fn a_drag_updates_the_draft_before_it_is_committed() {
        Owner::default().with(|| {
            let layout = parse_layout(&json!({
                "type": "DASHBOARD",
                "tabs": [{
                    "id": "tab-1",
                    "title": "Tab 1",
                    "position": 0,
                    "layoutMode": "GRID",
                    "widgets": [graph_widget("w1", "Chart", json!({ "configurationType": "BAR_CHART" }))]
                }]
            }));
            let state = DashboardEditState::new();
            state.sync(&layout);
            state.enter();
            let widget = state.tab_widgets().remove(0);
            state.begin_interaction(&widget, None, 0.0, 0.0, 1000.0);
            assert!(state.is_dragging("w1").get());
            assert_eq!(state.geometry_of(&widget), widget.geometry);
            state.geometries.update(|map| {
                map.insert(
                    "w1".to_string(),
                    WidgetGeometry {
                        column: 4,
                        column_span: 6,
                        row: 8,
                        row_span: 6,
                    },
                );
            });
            let draft = state.draft_layout();
            assert_eq!(draft.len(), 1, "{draft:?}");
            assert_eq!(draft[0].id, "tab-1");
            assert_eq!(draft[0].widgets[0].geometry.row, 8);
            assert!(state.is_dirty());
            let input = bulk_layout_input("Parity Board", "DASHBOARD", &draft);
            assert_eq!(input["tabs"][0]["widgets"][0]["position"]["row"], 8);
            state.cancel();
            assert!(!state.is_dirty());
        });
    }

    #[test]
    fn a_released_drag_compacts_like_the_reference() {
        Owner::default().with(|| {
            let layout = parse_layout(&json!({
                "type": "DASHBOARD",
                "tabs": [{
                    "id": "tab-1",
                    "title": "Tab 1",
                    "position": 0,
                    "layoutMode": "GRID",
                    "widgets": [graph_widget("w1", "Chart", json!({ "configurationType": "BAR_CHART" }))]
                }]
            }));
            let state = DashboardEditState::new();
            state.sync(&layout);
            state.enter();
            let widget = state.tab_widgets().remove(0);
            state.begin_interaction(&widget, None, 0.0, 0.0, 1000.0);
            state.move_interaction(-2.0 * 73.333_4, 3.0 * 63.0);
            assert!(state.is_dragging("w1").get());
            state.end_interaction();
            assert!(!state.is_dragging("w1").get());
            let committed = state.tab_widgets().remove(0);
            assert_eq!(
                committed.geometry,
                WidgetGeometry {
                    column: widget.geometry.column - 2,
                    column_span: widget.geometry.column_span,
                    row: widget.geometry.row,
                    row_span: widget.geometry.row_span,
                },
                "{committed:?}"
            );
            assert_eq!(state.geometry_of(&committed), committed.geometry);
            assert_eq!(state.live_geometry(&widget).get(), committed.geometry);
            let draft = state.draft_layout();
            assert_eq!(draft[0].widgets[0].geometry, committed.geometry);
            assert!(state.is_dirty());
            state.begin_interaction(&committed, None, 0.0, 0.0, 1000.0);
            assert_eq!(
                state.geometries.get_untracked().get("w1").copied(),
                Some(committed.geometry)
            );
            state.end_interaction();
            assert_eq!(
                state.tab_widgets().remove(0).geometry,
                committed.geometry
            );
            state.cancel();
            assert!(!state.is_dirty());
            assert_eq!(state.tab_widgets().remove(0).geometry, widget.geometry);
        });
    }

    #[test]
    fn the_header_edit_action_leaves_the_picker_closed() {
        Owner::default().with(|| {
            let layout = parse_layout(&json!({
                "type": "DASHBOARD",
                "tabs": [{ "id": "tab-1", "title": "Tab 1", "position": 0, "layoutMode": "GRID", "widgets": [] }]
            }));
            let state = DashboardEditState::new();
            state.sync(&layout);
            state.dragged_area.set(Some(WidgetGeometry {
                column: 3,
                column_span: 4,
                row: 3,
                row_span: 4,
            }));
            state.selected_cell.set(Some(cell_id(3, 3)));
            state.enter();
            assert!(state.editing.get());
            assert!(!state.picker_open.get(), "the header button only edits");
            assert_eq!(state.dragged_area.get(), None);
            assert_eq!(state.selected_cell.get(), None);
            state.cancel();
            state.start_editing();
            assert!(state.editing.get());
            assert!(state.picker_open.get(), "the placeholder picks a widget type");
        });
    }

    #[test]
    fn the_tab_stop_starts_at_the_active_tab() {
        assert_eq!(tab_stop_index(None, 2, 4), 2);
        assert_eq!(tab_stop_index(None, 9, 4), 3);
        assert_eq!(tab_stop_index(Some(1), 3, 4), 1);
        assert_eq!(
            tab_stop_index(Some(7), 0, 4),
            0,
            "a stale highlight after a shrink falls back to the active tab"
        );
        assert_eq!(tab_stop_index(None, 0, 0), 0);
    }

    #[test]
    fn the_arrows_move_only_the_focus() {
        let enabled = [true, true, true, true];
        assert_eq!(
            next_tab_highlight(4, 0, "ArrowRight", &enabled, true),
            Some(1)
        );
        assert_eq!(
            next_tab_highlight(4, 2, "ArrowLeft", &enabled, true),
            Some(1)
        );
        assert_eq!(
            next_tab_highlight(4, 3, "ArrowRight", &enabled, true),
            Some(0),
            "loopFocus defaults to true"
        );
        assert_eq!(
            next_tab_highlight(4, 0, "ArrowLeft", &enabled, true),
            Some(3)
        );
        assert_eq!(next_tab_highlight(4, 1, "Home", &enabled, true), Some(0));
        assert_eq!(next_tab_highlight(4, 1, "End", &enabled, true), Some(3));
        assert_eq!(next_tab_highlight(4, 0, "Home", &enabled, true), None);
        assert_eq!(
            next_tab_highlight(4, 1, "ArrowUp", &enabled, true),
            None,
            "a horizontal list ignores the vertical keys"
        );
        assert_eq!(next_tab_highlight(4, 1, "a", &enabled, true), None);
    }

    #[test]
    fn the_tab_stop_skips_unavailable_tabs() {
        let enabled = [true, false, false, true];
        assert_eq!(
            next_tab_highlight(4, 0, "ArrowRight", &enabled, true),
            Some(3),
            "the step walks past both disabled neighbours"
        );
        assert_eq!(
            next_tab_highlight(4, 3, "ArrowLeft", &enabled, true),
            Some(0)
        );
        assert_eq!(next_tab_highlight(4, 0, "End", &enabled, true), Some(3));
        assert_eq!(next_tab_highlight(4, 0, "Home", &enabled, true), None);
        let all_off = [false, false];
        assert_eq!(next_tab_highlight(2, 0, "ArrowRight", &all_off, true), None);
        assert_eq!(next_tab_highlight(2, 0, "End", &all_off, true), None);
    }

    #[test]
    fn the_tab_stop_stops_at_the_bounds_without_looping() {
        let enabled = [true, true, true];
        assert_eq!(
            next_tab_highlight(3, 2, "ArrowRight", &enabled, false),
            None,
            "loopFocus=false leaves the last tab holding the tab stop"
        );
        assert_eq!(next_tab_highlight(3, 0, "ArrowLeft", &enabled, false), None);
        assert_eq!(
            next_tab_highlight(3, 1, "ArrowRight", &enabled, false),
            Some(2)
        );
    }

    #[test]
    fn the_tab_stop_follows_an_external_selection_but_not_a_click() {
        assert_eq!(tab_stop_after_selection(Some(2), true), Some(2));
        assert_eq!(tab_stop_after_selection(Some(2), false), None);
        assert_eq!(
            tab_stop_index(tab_stop_after_selection(Some(2), true), 1, 3),
            2,
            "keyboard focus is inside the list, so navigation resumes from the focused tab"
        );
        assert_eq!(
            tab_stop_index(tab_stop_after_selection(Some(2), false), 1, 3),
            1,
            "an async selection change moves the single tab stop to the active tab"
        );
    }

    #[test]
    fn move_tab_focus_commits_the_highlight_without_selecting() {
        let layout = parse_layout(&json!({
            "type": "DASHBOARD",
            "tabs": [
                { "id": "tab-1", "title": "One", "position": 0, "layoutMode": "GRID", "widgets": [] },
                { "id": "tab-2", "title": "Two", "position": 1, "layoutMode": "GRID", "widgets": [] },
                { "id": "tab-3", "title": "Three", "position": 2, "layoutMode": "GRID", "widgets": [] }
            ]
        }));
        let state = DashboardEditState::new();
        Owner::default().with(|| {
            state.sync(&layout);
            let all = [true, true, true];
            assert_eq!(state.move_tab_focus("ArrowRight", &all), Some(1));
            assert_eq!(state.focused_tab.get(), Some(1));
            assert_eq!(
                state.active_tab_id.get(),
                "tab-1",
                "arrow keys move focus without selecting"
            );
            assert_eq!(state.move_tab_focus("ArrowUp", &all), None);
            assert_eq!(
                state.focused_tab.get(),
                Some(1),
                "a key the list ignores leaves the highlight alone"
            );
            assert_eq!(state.move_tab_focus("End", &all), Some(2));
            assert_eq!(
                state.move_tab_focus("ArrowRight", &all),
                Some(0),
                "loopFocus wraps from the last enabled tab"
            );
        });
    }

    #[test]
    fn the_strip_shows_every_tab_until_the_row_is_measured() {
        assert_eq!(visible_tab_count(3, &[], 0.0, 0.0, 0.0, 0.0), 3);
        assert_eq!(
            visible_tab_count(3, &[0.0, 0.0, 0.0], 300.0, 80.0, 0.0, 0.0),
            3,
            "an unmeasured row must not hide the tabs it cannot size"
        );
    }

    #[test]
    fn the_tabs_that_overflow_the_row_move_to_the_menu() {
        let widths = [100.0, 100.0, 100.0, 100.0];
        assert_eq!(visible_tab_count(4, &widths, 300.0, 80.0, 0.0, 0.0), 2);
        assert_eq!(visible_tab_count(4, &widths, 700.0, 80.0, 0.0, 0.0), 4);
    }

    #[test]
    fn the_last_tab_in_the_row_does_not_reserve_the_menu_button() {
        let widths = [140.0, 140.0];
        assert_eq!(visible_tab_count(2, &widths, 300.0, 80.0, 0.0, 0.0), 2);
    }

    #[test]
    fn a_tab_touching_the_menu_button_still_overflows() {
        let widths = [200.0, 200.0];
        assert_eq!(
            visible_tab_count(2, &widths, 210.0, 80.0, 0.0, 0.0),
            0,
            "a tab that fits only by clipping the menu button goes to the menu too"
        );
    }

    #[test]
    fn an_unmeasured_tab_counts_as_the_widest_known_one() {
        let widths = [0.0, 120.0, 0.0];
        assert_eq!(visible_tab_count(3, &widths, 300.0, 80.0, 0.0, 0.0), 1);
    }

    #[test]
    fn the_add_button_is_reserved_before_the_tabs() {
        let widths = [100.0, 100.0, 100.0];
        assert_eq!(visible_tab_count(3, &widths, 300.0, 80.0, 0.0, 0.0), 2);
        assert_eq!(visible_tab_count(3, &widths, 300.0, 80.0, 100.0, 0.0), 1);
    }

    #[test]
    fn the_reference_overflow_table_decides_the_visible_count() {
        let widths = [100.0, 100.0];
        let cases = [
            (212.0, 0.0, 0.0, 2),
            (212.0, 8.0, 0.0, 1),
            (220.0, 8.0, 0.0, 2),
            (296.0, 8.0, 80.0, 1),
            (304.0, 8.0, 80.0, 2),
            (181.0, 0.0, 0.0, 0),
            (182.0, 0.0, 0.0, 1),
            (40.0, 0.0, 0.0, 0),
            (200.0, 8.0, 80.0, 0),
            (0.0, 0.0, 0.0, 2),
        ];
        for (container, right_padding, add, expected) in cases {
            assert_eq!(
                visible_tab_count(2, &widths, container, 70.0, add, right_padding),
                expected,
                "container {container} right_padding {right_padding} add {add}"
            );
        }
        assert_eq!(
            visible_tab_count(2, &[0.0, 0.0], 40.0, 70.0, 0.0, 0.0),
            2,
            "tabs stay visible until a tab is measured"
        );
        assert_eq!(
            visible_tab_count(3, &[0.0, 100.0, 100.0], 212.0, 70.0, 0.0, 0.0),
            1,
            "a newly added tab stands in for the widest known tab"
        );
        assert_eq!(
            visible_tab_count(2, &widths, 204.0, 70.0, 0.0, 0.0),
            1,
            "the default horizontal padding is reserved"
        );
        assert_eq!(
            visible_tab_count(0, &widths, 212.0, 70.0, 0.0, 0.0),
            0,
            "an empty list has no visible tabs"
        );
    }

    #[test]
    fn the_overflow_reserves_the_add_button_only_while_editing() {
        let layout = parse_layout(&json!({
            "type": "DASHBOARD",
            "tabs": [
                { "id": "tab-1", "title": "One", "position": 0, "layoutMode": "GRID", "widgets": [] },
                { "id": "tab-2", "title": "Two", "position": 1, "layoutMode": "GRID", "widgets": [] }
            ]
        }));
        let state = DashboardEditState::new();
        Owner::default().with(|| {
            state.sync(&layout);
            state.tab_widths.set(vec![100.0, 100.0]);
            state.list_width.set(300.0);
            state.more_width.set(80.0);
            state.add_width.set(100.0);
            assert_eq!(state.visible_count().get(), 2);
            state.editing.set(true);
            assert_eq!(
                state.visible_count().get(),
                1,
                "the add button and the reorder drop zone take room the tabs lose"
            );
        });
    }

    #[test]
    fn the_menu_holds_every_tab_beyond_the_visible_prefix() {
        let layout = parse_layout(&json!({
            "type": "DASHBOARD",
            "tabs": [
                { "id": "tab-1", "title": "One", "position": 0, "layoutMode": "GRID", "widgets": [] },
                { "id": "tab-2", "title": "Two", "position": 1, "layoutMode": "GRID", "widgets": [] },
                { "id": "tab-3", "title": "Three", "position": 2, "layoutMode": "GRID", "widgets": [] },
                { "id": "tab-4", "title": "Four", "position": 3, "layoutMode": "GRID", "widgets": [] }
            ]
        }));
        let state = DashboardEditState::new();
        Owner::default().with(|| {
            state.sync(&layout);
            state.tab_widths.set(vec![100.0, 100.0, 100.0, 100.0]);
            state.list_width.set(300.0);
            state.more_width.set(80.0);
            assert_eq!(state.visible_count().get(), 2);
            let hidden = state.hidden_tabs().get();
            assert_eq!(
                hidden
                    .iter()
                    .map(|tab| tab.id.as_str())
                    .collect::<Vec<&str>>(),
                vec!["tab-3", "tab-4"]
            );
            assert!(!state.active_tab_hidden().get());
            state.overflow_open.set(true);
            state.select_tab("tab-3");
            assert!(state.active_tab_hidden().get());
            assert!(
                !state.overflow_open.get(),
                "selecting a tab closes the menu"
            );
        });
    }

    #[test]
    fn the_focus_stop_stays_within_the_rendered_tabs() {
        let layout = parse_layout(&json!({
            "type": "DASHBOARD",
            "tabs": [
                { "id": "tab-1", "title": "One", "position": 0, "layoutMode": "GRID", "widgets": [] },
                { "id": "tab-2", "title": "Two", "position": 1, "layoutMode": "GRID", "widgets": [] },
                { "id": "tab-3", "title": "Three", "position": 2, "layoutMode": "GRID", "widgets": [] },
                { "id": "tab-4", "title": "Four", "position": 3, "layoutMode": "GRID", "widgets": [] }
            ]
        }));
        let state = DashboardEditState::new();
        Owner::default().with(|| {
            state.sync(&layout);
            let rendered = [true, true];
            assert_eq!(state.move_tab_focus("ArrowRight", &rendered), Some(1));
            assert_eq!(
                state.move_tab_focus("ArrowRight", &rendered),
                Some(0),
                "the wrap stays inside the rendered prefix"
            );
            assert_eq!(state.focused_tab.get(), Some(0));
        });
    }

    fn grid_item(id: &str, column: i64, row: i64, column_span: i64, row_span: i64) -> GridItem {
        GridItem {
            id: id.to_string(),
            column,
            column_span,
            row,
            row_span,
            moved: false,
        }
    }

    #[test]
    fn the_grid_compactor_matches_the_reference_gap_and_stack_cases() {
        let mut items = vec![grid_item("a", 0, 5, 2, 2), grid_item("b", 2, 1, 2, 3)];
        compact_layout(&mut items);
        assert_eq!(
            items
                .iter()
                .map(|item| (item.id.as_str(), item.column, item.row))
                .collect::<Vec<_>>(),
            vec![("a", 0, 0), ("b", 2, 0)]
        );

        let mut items = vec![grid_item("a", 0, 0, 2, 2), grid_item("b", 0, 5, 2, 2)];
        compact_layout(&mut items);
        assert_eq!(items[1].row, 2);
    }

    #[test]
    fn the_grid_compactor_pushes_later_items_out_of_the_way() {
        let mut items = vec![
            grid_item("a", 0, 0, 4, 2),
            grid_item("b", 0, 2, 4, 2),
            grid_item("c", 0, 1, 4, 2),
        ];
        compact_layout(&mut items);
        assert_eq!(
            items
                .iter()
                .map(|item| (item.id.as_str(), item.row))
                .collect::<Vec<_>>(),
            vec![("a", 0), ("b", 4), ("c", 2)]
        );
    }

    #[test]
    fn dragging_uses_the_reference_collision_order() {
        let mut items = vec![grid_item("a", 0, 0, 4, 2), grid_item("b", 0, 2, 4, 2)];
        move_element(&mut items, 0, Some(0), Some(2), true);
        compact_layout(&mut items);
        assert_eq!(
            items
                .iter()
                .map(|item| (item.id.as_str(), item.row))
                .collect::<Vec<_>>(),
            vec![("a", 2), ("b", 0)]
        );

        let mut items = vec![
            grid_item("a", 0, 0, 4, 2),
            grid_item("b", 0, 2, 4, 2),
            grid_item("c", 4, 0, 4, 2),
        ];
        move_element(&mut items, 2, Some(0), Some(0), true);
        compact_layout(&mut items);
        assert_eq!(
            items
                .iter()
                .map(|item| (item.id.as_str(), item.column, item.row))
                .collect::<Vec<_>>(),
            vec![("a", 0, 2), ("b", 0, 4), ("c", 0, 0)]
        );
    }

    #[test]
    fn a_view_widget_creates_the_reference_default_fields() {
        let field = |id: &str, name: &str, field_type: &str, is_system: bool| FieldMetadata {
            id: id.to_string(),
            name: name.to_string(),
            field_type: field_type.to_string(),
            is_system,
            is_active: true,
            ..FieldMetadata::default()
        };
        let object = ObjectMetadata {
            id: "object-1".to_string(),
            label_plural: "People".to_string(),
            label_identifier_field_metadata_id: Some("label".to_string()),
            fields_list: vec![
                field("label", "name", "TEXT", true),
                field("created", "createdAt", "DATE_TIME", true),
                field("email", "email", "TEXT", false),
                field("f1", "f1", "TEXT", false),
                field("f2", "f2", "TEXT", false),
                field("f3", "f3", "TEXT", false),
                field("f4", "f4", "TEXT", false),
                field("f5", "f5", "TEXT", false),
                field("f6", "f6", "TEXT", false),
                FieldMetadata {
                    id: "company".to_string(),
                    name: "company".to_string(),
                    field_type: "RELATION".to_string(),
                    is_active: true,
                    relation: Some(front_core::projection::RelationMetadata {
                        relation_type: "MANY_TO_ONE".to_string(),
                        target_object_metadata: Box::new(ObjectMetadata::default()),
                    }),
                    ..FieldMetadata::default()
                },
                FieldMetadata {
                    id: "people".to_string(),
                    name: "people".to_string(),
                    field_type: "RELATION".to_string(),
                    is_active: true,
                    relation: Some(front_core::projection::RelationMetadata {
                        relation_type: "ONE_TO_MANY".to_string(),
                        target_object_metadata: Box::new(ObjectMetadata::default()),
                    }),
                    ..FieldMetadata::default()
                },
                FieldMetadata {
                    id: "inactive".to_string(),
                    name: "inactive".to_string(),
                    field_type: "TEXT".to_string(),
                    is_active: false,
                    ..FieldMetadata::default()
                },
            ],
            ..ObjectMetadata::default()
        };
        let fields = view_field_inputs("view-1", &object);
        assert_eq!(
            fields
                .iter()
                .map(|field| field["fieldMetadataId"].as_str().unwrap())
                .collect::<Vec<_>>(),
            vec!["label", "email", "f1", "f2", "f3", "f4", "f5", "f6", "company", "people",]
        );
        assert_eq!(fields[0]["position"], 0);
        assert_eq!(fields[0]["size"], 180);
        assert_eq!(fields[0]["isCanonical"], true);
        assert_eq!(fields[5]["isVisible"], true);
        assert_eq!(fields[6]["isVisible"], false);
        assert_eq!(fields[9]["position"], 9);
    }

    #[test]
    fn the_front_components_query_names_its_operation() {
        assert_eq!(
            operation_name(FRONT_COMPONENTS_QUERY),
            "FindManyFrontComponents"
        );
        assert!(FRONT_COMPONENTS_QUERY.starts_with("query FindManyFrontComponents"));
    }

    #[test]
    fn front_components_require_unscoped_dashboard_availability() {
        let data = json!({
            "frontComponents": [
                {
                    "id": "global",
                    "name": "Global",
                    "isHeadless": false,
                    "widgetAvailability": [{ "pageLayoutType": "DASHBOARD", "objectMetadataId": null }]
                },
                {
                    "id": "missing",
                    "name": "Missing",
                    "isHeadless": false,
                    "widgetAvailability": [{ "pageLayoutType": "DASHBOARD" }]
                },
                {
                    "id": "scoped",
                    "name": "Scoped",
                    "isHeadless": false,
                    "widgetAvailability": [{ "pageLayoutType": "DASHBOARD", "objectMetadataId": "object-1" }]
                },
                {
                    "id": "empty-scope",
                    "name": "Empty scope",
                    "isHeadless": false,
                    "widgetAvailability": [{ "pageLayoutType": "DASHBOARD", "objectMetadataId": "" }]
                },
                {
                    "id": "headless",
                    "name": "Headless",
                    "isHeadless": true,
                    "widgetAvailability": [{ "pageLayoutType": "DASHBOARD", "objectMetadataId": null }]
                }
            ]
        });
        assert_eq!(
            front_components_in_picker(&data),
            vec![
                ("global".to_string(), "Global".to_string()),
                ("missing".to_string(), "Missing".to_string()),
            ]
        );
    }

    #[test]
    fn each_view_layout_uses_the_first_object_that_supports_it() {
        let objects = vec![
            ObjectMetadata {
                id: "company".to_string(),
                name_singular: "company".to_string(),
                label_plural: "Companies".to_string(),
                fields_list: vec![FieldMetadata {
                    id: "name".to_string(),
                    name: "name".to_string(),
                    field_type: "TEXT".to_string(),
                    is_active: true,
                    ..FieldMetadata::default()
                }],
                ..ObjectMetadata::default()
            },
            ObjectMetadata {
                id: "opportunity".to_string(),
                name_singular: "opportunity".to_string(),
                label_plural: "Opportunities".to_string(),
                fields_list: vec![
                    FieldMetadata {
                        id: "stage".to_string(),
                        name: "stage".to_string(),
                        field_type: "SELECT".to_string(),
                        is_active: true,
                        ..FieldMetadata::default()
                    },
                    FieldMetadata {
                        id: "close-date".to_string(),
                        name: "closeDate".to_string(),
                        field_type: "DATE".to_string(),
                        is_active: true,
                        ..FieldMetadata::default()
                    },
                ],
                ..ObjectMetadata::default()
            },
        ];
        let items = view_layout_items(&objects);
        assert_eq!(
            items
                .iter()
                .map(|(item, object)| (item.view_type, object.id.as_str()))
                .collect::<Vec<_>>(),
            vec![
                (VIEW_TABLE_WIDGET, "company"),
                (VIEW_KANBAN_WIDGET, "opportunity"),
                (VIEW_LIST_WIDGET, "company"),
                (VIEW_CALENDAR_WIDGET, "opportunity"),
            ]
        );
    }

    #[test]
    fn only_new_or_replaced_views_are_created() {
        let mut draft_widget = widget(
            "widget-1",
            "People",
            WidgetGeometry {
                column: 0,
                column_span: 6,
                row: 0,
                row_span: 6,
            },
        );
        draft_widget.widget_type = RECORD_TABLE_TYPE.to_string();
        draft_widget.configuration = json!({ "viewId": "view-1" });
        draft_widget.view_draft = Some(ViewDraft {
            input: json!({ "id": "view-1" }),
            fields: vec![json!({ "fieldMetadataId": "field-1" })],
        });
        let draft = vec![DashboardTab {
            id: "tab-1".to_string(),
            title: "One".to_string(),
            layout_mode: GRID_TYPE.to_string(),
            widgets: vec![draft_widget.clone()],
        }];
        assert!(pending_view_creations(&draft, &draft).is_empty());

        let mut persisted_widget = draft_widget;
        persisted_widget.configuration = json!({ "viewId": "view-old" });
        let persisted = vec![DashboardTab {
            id: "tab-1".to_string(),
            title: "One".to_string(),
            layout_mode: GRID_TYPE.to_string(),
            widgets: vec![persisted_widget],
        }];
        let pending = pending_view_creations(&draft, &persisted);
        assert_eq!(pending.len(), 1);
        assert_eq!(pending[0].input["id"], "view-1");
        assert_eq!(pending[0].fields.len(), 1);
    }

    #[test]
    fn the_view_of_a_removed_widget_is_destroyed() {
        let mut removed = widget(
            "widget-1",
            "People",
            WidgetGeometry {
                column: 0,
                column_span: 6,
                row: 0,
                row_span: 6,
            },
        );
        removed.widget_type = RECORD_TABLE_TYPE.to_string();
        removed.configuration = json!({ "viewId": "view-1" });
        let persisted = vec![tab("tab-1", "One", vec![removed.clone()])];
        let draft = vec![tab("tab-1", "One", vec![])];
        assert_eq!(pending_view_destroys(&draft, &persisted), vec!["view-1"]);
    }

    #[test]
    fn the_previous_view_is_destroyed_when_the_widget_points_at_another_one() {
        let mut changed = widget(
            "widget-1",
            "People",
            WidgetGeometry {
                column: 0,
                column_span: 6,
                row: 0,
                row_span: 6,
            },
        );
        changed.widget_type = RECORD_TABLE_TYPE.to_string();
        changed.configuration = json!({ "viewId": "view-old" });
        let persisted = vec![tab("tab-1", "One", vec![changed.clone()])];
        changed.configuration = json!({ "viewId": "view-new" });
        let draft = vec![tab("tab-1", "One", vec![changed])];
        assert_eq!(pending_view_destroys(&draft, &persisted), vec!["view-old"]);
    }

    #[test]
    fn an_unchanged_widget_keeps_its_view() {
        let mut kept = widget(
            "widget-1",
            "People",
            WidgetGeometry {
                column: 0,
                column_span: 6,
                row: 0,
                row_span: 6,
            },
        );
        kept.widget_type = RECORD_TABLE_TYPE.to_string();
        kept.configuration = json!({ "viewId": "view-1" });
        let persisted = vec![tab("tab-1", "One", vec![kept.clone()])];
        let draft = vec![tab("tab-1", "One", vec![kept])];
        assert!(pending_view_destroys(&draft, &persisted).is_empty());
    }

    #[test]
    fn a_widget_that_is_not_view_backed_never_destroys_a_view() {
        let mut chart = widget(
            "widget-1",
            "Revenue",
            WidgetGeometry {
                column: 0,
                column_span: 6,
                row: 0,
                row_span: 6,
            },
        );
        chart.configuration = json!({ "configurationType": "BAR_CHART", "viewId": "view-1" });
        let persisted = vec![tab("tab-1", "One", vec![chart])];
        let draft = vec![tab("tab-1", "One", vec![])];
        assert!(pending_view_destroys(&draft, &persisted).is_empty());
    }
}
