use front_core::client::BrowserGraphQLClient;
use front_core::client::Endpoint;
use front_core::client::GraphQLClient;
use front_core::client::RequestOptions;
use front_core::page_title::record_show_title;
use front_core::projection::ObjectMetadata;
use front_ui::components::Skeleton;
use front_ui::components::Tooltip;
use front_ui::components::TooltipSide;
use front_ui::tokens::Scheme;
use leptos::prelude::*;
use leptos_router::components::A;
use leptos_router::hooks::use_params_map;
use serde_json::json;
use serde_json::Value;

use crate::app::server_url;
use crate::app::spawn_scoped;
use crate::app::AuthState;
use crate::head::PageTitle;
use crate::records::WorkspaceMetadata;

const DASHBOARD_OBJECT: &str = "dashboard";
const DASHBOARDS_QUERY: &str = "query FindManyDashboards($filter: DashboardFilterInput, $paging: CursorPaging) { dashboards(filter: $filter, paging: $paging) { edges { node { id title pageLayoutId } } } }";
const PAGE_LAYOUT_QUERY: &str = "query FindOnePageLayout($id: String!) { getPageLayout(id: $id) { id name type tabs { id title position layoutMode isActive widgets { id title type objectMetadataId gridPosition { column columnSpan row rowSpan } configuration } } } }";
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
}

#[derive(Clone, Debug, PartialEq)]
pub struct DashboardWidget {
    pub id: String,
    pub title: String,
    pub widget_type: String,
    pub object_metadata_id: String,
    pub configuration: Value,
    pub geometry: WidgetGeometry,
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
    let grid = &value["gridPosition"];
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
        layout_type: text_field(value, "type"),
        tabs: tabs.into_iter().map(|(_, tab)| tab).collect(),
    }
}

fn is_http_url(url: &str) -> bool {
    url.starts_with("http://") || url.starts_with("https://")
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
        spawn_scoped(async move {
            let result = fetch_dashboard(&token, &record_id, &cache).await;
            if generation.get_untracked() != current {
                return;
            }
            match result {
                Ok((dashboard, object, parsed)) => {
                    let record_title = dashboard["title"].as_str().unwrap_or_default().to_string();
                    breadcrumb.set(object.label_plural.clone());
                    title.set(record_title.clone());
                    page_title.set(record_show_title(&record_title, &object.label_singular));
                    layout.set(Some(parsed));
                    loading.set(false);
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
                {move || layout.get().map(|layout| dashboard_content(&layout))}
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
) -> Result<(Value, ObjectMetadata, DashboardLayout), String> {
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
    ))
}

pub fn dashboard_content(layout: &DashboardLayout) -> AnyView {
    let Some(tab) = layout
        .tabs
        .iter()
        .find(|tab| tab.layout_mode == GRID_TYPE && !tab.widgets.is_empty())
        .or_else(|| layout.active_tab())
    else {
        return view! { <span /> }.into_any();
    };
    if layout.layout_type != DASHBOARD_TYPE || tab.layout_mode != GRID_TYPE {
        return view! { <span /> }.into_any();
    }
    let items = if tab.widgets.is_empty() {
        vec![placeholder_item()]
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

fn placeholder_item() -> AnyView {
    view! {
        <div
            class="react-grid-item dashboard-placeholder-item"
            data-select-disable="true"
            style=PLACEHOLDER_GEOMETRY.placement()
        >
            <DashboardWidgetPlaceholder />
        </div>
    }
    .into_any()
}

#[component]
pub fn WidgetCard(widget: DashboardWidget) -> impl IntoView {
    let class = if widget.shows_header() {
        "widget"
    } else {
        "widget widget-header-less"
    };
    let header = widget
        .shows_header()
        .then(|| view! { <WidgetCardHeader title=widget.title.clone() /> }.into_any());
    let content = widget_content(&widget);
    view! {
        <div class=class data-widget-id=widget.id data-secondary-background="true">
            {header}
            <div class="widget-card-content">{content}</div>
        </div>
    }
}

#[component]
pub fn WidgetCardHeader(title: String) -> impl IntoView {
    view! {
        <div class="widget-card-header">
            <div class="widget-card-title">
                <div class="widget-card-title-text">{title}</div>
            </div>
            <div class="widget-card-header-actions"></div>
        </div>
    }
}

fn widget_content(widget: &DashboardWidget) -> AnyView {
    match widget.widget_type.as_str() {
        RICH_TEXT_TYPE => rich_text_content(widget),
        GRAPH_TYPE => graph_content(widget),
        IFRAME_TYPE => iframe_content(widget),
        _ => view! { <span /> }.into_any(),
    }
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
pub fn DashboardWidgetPlaceholder() -> impl IntoView {
    let theme = expect_context::<RwSignal<Scheme>>();
    let background = move || placeholder_urls(theme.get()).0;
    let moving = move || placeholder_urls(theme.get()).1;
    view! {
        <div class="widget dashboard-widget-placeholder" data-secondary-background="true">
            <WidgetCardHeader title=String::from("Add Widget") />
            <div class="record-grid-empty">
                <div class="record-grid-empty-placeholder">
                    <img class="record-grid-empty-placeholder-bg" src=background alt="" />
                    <img class="record-grid-empty-placeholder-moving" src=moving alt="" />
                </div>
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

fn placeholder_urls(scheme: Scheme) -> (&'static str, &'static str) {
    match scheme {
        Scheme::Light => (
            "/images/placeholders/background/no_widgets_bg.png",
            "/images/placeholders/moving-image/no_widgets.png",
        ),
        Scheme::Dark => (
            "/images/placeholders/dark-background/no_widgets_bg.png",
            "/images/placeholders/dark-moving-image/no_widgets.png",
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
        let html = render(dashboard_content(&layout));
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
        let html = render_themed(|| dashboard_content(&layout), Scheme::Light);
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
        let assets = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("assets");
        for scheme in [Scheme::Light, Scheme::Dark] {
            for url in [placeholder_urls(scheme).0, placeholder_urls(scheme).1] {
                let file = assets.join(url.trim_start_matches('/'));
                assert!(file.is_file(), "no bundled asset answers {url}");
            }
        }
    }

    #[test]
    fn a_layout_without_dashboard_widgets_renders_no_grid() {
        let layout = parse_layout(&json!({
            "type": "RECORD_PAGE",
            "tabs": [{ "id": "tab-1", "title": "About", "position": 0, "layoutMode": "VERTICAL_LIST", "widgets": [] }]
        }));
        let html = render(dashboard_content(&layout));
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
        let html = render(dashboard_content(&layout));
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
        let html = render_themed(|| dashboard_content(&layout), Scheme::Light);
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
}
