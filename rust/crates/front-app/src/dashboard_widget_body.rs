use std::collections::HashMap;

use front_core::metadata_store::RecordViewMetadata;
use front_core::projection::FieldMetadata;
use front_core::projection::ObjectMetadata;
use front_core::record_fields::field_label;
use front_core::record_fields::view_table_fields;
use front_ui::components::Skeleton;
use front_ui::icons::icon_def;
use front_ui::icons::render_icon;
use front_ui::icons::IconStroke;
use leptos::prelude::*;
use serde_json::Value;

use crate::app::spawn_scoped;
use crate::app::AuthState;
use crate::record_index::record_table_cell;
use crate::record_views::is_many_to_one_group_field;
use crate::record_views::kanban_group_field;
use crate::record_views::kanban_group_values;
use crate::record_views::RecordCalendarView;
use crate::record_views::RecordKanbanView;
use crate::record_views::RecordListView;
use crate::records::load_kanban_group_pages;
use crate::records::load_record_group_counts;
use crate::records::load_records_cancellable;
use crate::records::load_relation_group_labels;
use crate::records::records_from_response;
use crate::records::KanbanGroupPage;
use crate::records::KanbanGroupQuery;
use crate::records::RecordPageArgs;
use crate::records::RecordScanCancellation;
use crate::records::WorkspaceMetadata;
use crate::view_query::view_filter;
use crate::view_query::view_order_by;

const WIDGET_ROW_HEIGHT: usize = 33;
const WIDGET_RECORD_LIMIT: usize = 20;
const WIDGET_SKELETON_ROWS: usize = 6;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum WidgetLayout {
    Table,
    Kanban,
    List,
    Calendar,
}

fn widget_layout_for_view_type(view_type: &str) -> WidgetLayout {
    match view_type.to_uppercase().as_str() {
        "KANBAN_WIDGET" | "KANBAN" => WidgetLayout::Kanban,
        "LIST_WIDGET" | "LIST" => WidgetLayout::List,
        "CALENDAR_WIDGET" | "CALENDAR" => WidgetLayout::Calendar,
        _ => WidgetLayout::Table,
    }
}

#[derive(Clone, Debug, PartialEq)]
struct WidgetContent {
    layout: WidgetLayout,
    object: ObjectMetadata,
    view_metadata: RecordViewMetadata,
    view_id: String,
    columns: Vec<FieldMetadata>,
    widths: Vec<usize>,
    label_field_id: Option<String>,
    records: Vec<Value>,
    group_counts: Vec<(Option<String>, usize)>,
    group_pages: Vec<KanbanGroupPage>,
    relation_group_labels: HashMap<String, String>,
}

fn field_icon(field: &FieldMetadata) -> Option<String> {
    let name = field.icon.as_deref()?;
    let definition = icon_def(name)?;
    Some(render_icon(definition, 16, IconStroke::Md, "currentColor"))
}

fn header_cell(field: &FieldMetadata) -> AnyView {
    let label = field_label(field).to_string();
    view! {
        <span role="columnheader" class="record-header-cell">
            <div class="record-header-title">
                {field_icon(field).map(|icon| view! { <span class="record-column-icon" inner_html=icon /> })}
                <span class="record-header-label">{label}</span>
            </div>
        </span>
    }
    .into_any()
}

fn widget_table_style(widths: &[usize]) -> String {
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
        "--record-columns: {tracks} minmax(0, 1fr); \
         --record-field-tracks: {tracks}; \
         --record-add-new-width: {first}px; \
         --record-min-width: {}px; \
         --record-field-widths-rest: {rest}; \
         --record-fields-sum: {rest_sum}px;",
        total + widths.len()
    )
}

async fn load_widget_content(
    token: &str,
    cache: &WorkspaceMetadata,
    object_metadata_id: &str,
    view_id: &str,
) -> Result<WidgetContent, String> {
    let metadata = cache.load(token).await?;
    let object = metadata
        .objects
        .iter()
        .find(|object| object.id == object_metadata_id)
        .cloned()
        .ok_or_else(|| format!("Object \"{object_metadata_id}\" was not found"))?;
    let layout = widget_layout_for_view_type(
        metadata
            .view_metadata
            .views
            .iter()
            .find(|view| view.id == view_id)
            .map(|view| view.view_type.as_str())
            .unwrap_or_default(),
    );
    let columns = view_table_fields(&object, &metadata.view_metadata, view_id);
    let widths = columns
        .iter()
        .map(|column| column.width)
        .collect::<Vec<_>>();
    let depth = usize::from(
        columns
            .iter()
            .any(|column| column.has_many_to_one_relation()),
    );
    let filter = view_filter(&object, &metadata.view_metadata, view_id);
    let order_by = view_order_by(&object, &metadata.view_metadata, view_id);
    let cancellation = RecordScanCancellation::new();
    let mut group_counts = Vec::new();
    let mut group_pages = Vec::new();
    let mut relation_group_labels = HashMap::new();
    let records = if layout == WidgetLayout::Kanban {
        let group_field = kanban_group_field(&object, &metadata.view_metadata, Some(view_id));
        let group_values =
            kanban_group_values(&group_field, &metadata.view_metadata, Some(view_id));
        let group_query = KanbanGroupQuery {
            object: object.clone(),
            field: group_field.clone(),
            filter: filter.clone(),
            order_by: order_by.clone(),
            depth,
        };
        group_pages =
            load_kanban_group_pages(token, &group_query, group_values.clone(), &cancellation)
                .await?;
        group_counts = load_record_group_counts(
            token,
            &object,
            &group_field,
            group_values.clone(),
            filter,
            &cancellation,
        )
        .await?;
        if let Some(relation) = group_field
            .relation
            .as_ref()
            .filter(|_| is_many_to_one_group_field(&group_field))
        {
            relation_group_labels = load_relation_group_labels(
                token,
                &relation.target_object_metadata,
                &group_values,
                &cancellation,
            )
            .await?;
        }
        group_pages
            .iter()
            .flat_map(|page| page.records.clone())
            .collect::<Vec<_>>()
    } else {
        let response = load_records_cancellable(
            token,
            &object,
            RecordPageArgs {
                filter,
                order_by,
                depth,
                limit: Some(WIDGET_RECORD_LIMIT),
                ..Default::default()
            },
            &cancellation,
        )
        .await?;
        records_from_response(&response, &object.name_plural)
    };
    let label_field_id = object
        .label_identifier_field()
        .map(|field| field.id.clone());
    Ok(WidgetContent {
        layout,
        object,
        view_metadata: metadata.view_metadata.clone(),
        view_id: view_id.to_string(),
        columns: columns
            .into_iter()
            .map(|column| column.field)
            .collect::<Vec<_>>(),
        widths,
        label_field_id,
        records,
        group_counts,
        group_pages,
        relation_group_labels,
    })
}

fn widget_table_grid(content: &WidgetContent) -> AnyView {
    let style = widget_table_style(&content.widths);
    let columns = content.columns.clone();
    let label_field_id = content.label_field_id.clone();
    let records = content.records.clone();
    view! {
        <div class="record-table" role="table" aria-label="Records" style=style>
            <div class="record-table-head" role="row">
                {columns
                    .iter()
                    .map(header_cell)
                    .collect::<Vec<AnyView>>()}
                <div class="header-cell record-table-column-last-empty-column"></div>
            </div>
            <div class="record-table-body" role="rowgroup"
                style=format!("height: {}px", records.len() * WIDGET_ROW_HEIGHT)>
                {records
                    .iter()
                    .enumerate()
                    .map(|(index, record)| {
                        let label = label_field_id.as_deref();
                        view! {
                            <div
                                class="record-table-row"
                                role="row"
                                data-row-index=index
                                style=format!("top: {}px", index * WIDGET_ROW_HEIGHT)
                            >
                                {columns
                                    .iter()
                                    .map(|field| {
                                        record_table_cell(
                                            field.clone(),
                                            record.clone(),
                                            label == Some(field.id.as_str()),
                                        )
                                    })
                                    .collect::<Vec<AnyView>>()}
                            </div>
                        }
                            .into_any()
                    })
                    .collect::<Vec<AnyView>>()}
            </div>
        </div>
    }
    .into_any()
}

fn widget_layout_body(content: &WidgetContent, token: Option<String>) -> AnyView {
    match content.layout {
        WidgetLayout::Table => widget_table_grid(content),
        WidgetLayout::List => view! {
            <RecordListView
                records=content.records.clone()
                object=content.object.clone()
                view_metadata=content.view_metadata.clone()
                view_id=Some(content.view_id.clone())
            />
        }
        .into_any(),
        WidgetLayout::Calendar => view! {
            <RecordCalendarView
                records=content.records.clone()
                object=content.object.clone()
                view_metadata=content.view_metadata.clone()
                view_id=Some(content.view_id.clone())
            />
        }
        .into_any(),
        WidgetLayout::Kanban => view! {
            <RecordKanbanView
                records=content.records.clone()
                object=content.object.clone()
                view_metadata=content.view_metadata.clone()
                view_id=Some(content.view_id.clone())
                group_counts=content.group_counts.clone()
                group_pages=content.group_pages.clone()
                loading_group=None
                on_load_more=Callback::new(move |_| {})
                relation_group_labels=content.relation_group_labels.clone()
                on_drop_success=Callback::new(move |_| {})
                token=token
            />
        }
        .into_any(),
    }
}

#[component]
pub fn RecordTableWidgetBody(object_metadata_id: String, view_id: String) -> impl IntoView {
    let auth = use_context::<AuthState>();
    let cache = use_context::<WorkspaceMetadata>();
    let content = RwSignal::new(None::<WidgetContent>);
    let loading = RwSignal::new(true);
    let error = RwSignal::new(None::<String>);
    let token_signal = RwSignal::new(None::<String>);

    Effect::new(move |_| {
        let Some(auth) = auth.clone() else {
            return;
        };
        let Some(cache) = cache.clone() else {
            return;
        };
        let Some(token) = auth.token.get() else {
            return;
        };
        let object_metadata_id = object_metadata_id.clone();
        let view_id = view_id.clone();
        loading.set(true);
        error.set(None);
        let stored_token = token_signal;
        spawn_scoped(async move {
            let result = load_widget_content(&token, &cache, &object_metadata_id, &view_id).await;
            match result {
                Ok(loaded) => {
                    content.set(Some(loaded));
                    stored_token.set(Some(token));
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
        <div class="dashboard-record-table">
            <Show
                when=move || !loading.get()
                fallback=move || {
                    view! {
                        <div class="record-loading record-table-skeleton-host">
                            <div class="record-table record-table-skeleton" role="table" aria-label="Records" aria-busy="true">
                                <div class="record-table-body record-table-skeleton-body" role="rowgroup"
                                    style=format!("height: {}px", WIDGET_SKELETON_ROWS * WIDGET_ROW_HEIGHT)>
                                    {(0..WIDGET_SKELETON_ROWS)
                                        .map(|index| {
                                            view! {
                                                <div
                                                    class="record-table-row record-table-skeleton-row"
                                                    role="row"
                                                    aria-hidden="true"
                                                    style=format!("top: {}px", index * WIDGET_ROW_HEIGHT)
                                                >
                                                    <span role="cell"></span>
                                                </div>
                                            }
                                        })
                                        .collect_view()}
                                </div>
                            </div>
                        </div>
                    }
                }
            >
                {move || {
                    if let Some(message) = error.get() {
                        return view! { <div class="record-error" role="alert">{message}</div> }.into_any();
                    }
                    let Some(content) = content.get() else {
                        return view! { <span /> }.into_any();
                    };
                    let token = token_signal.get_untracked();
                    widget_layout_body(&content, token)
                }}
            </Show>
        </div>
    }
}

#[component]
pub fn FrontComponentWidgetBody(name: String) -> impl IntoView {
    let attribute = name.clone();
    view! {
        <div class="dashboard-front-component" data-front-component=attribute>
            <Skeleton
                class="dashboard-front-component-skeleton"
                height="100%"
                border_radius="var(--t-border-radius-md-round)"
            />
            <div class="dashboard-front-component-label">{name}</div>
        </div>
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use front_core::record_fields::TableField;
    use serde_json::json;

    fn field(id: &str, name: &str) -> FieldMetadata {
        serde_json::from_value(json!({
            "id": id,
            "name": name,
            "label": name,
            "type": "TEXT",
            "isActive": true
        }))
        .unwrap()
    }

    #[test]
    fn the_widget_table_style_lays_the_columns_out_without_the_record_page_chrome() {
        let style = widget_table_style(&[210, 150, 150]);
        assert!(
            style.contains("--record-columns: 210px 150px 150px minmax(0, 1fr);"),
            "{style}"
        );
        assert!(
            style.contains("--record-field-tracks: 210px 150px 150px;"),
            "{style}"
        );
        assert!(style.contains("--record-fields-sum: 300px;"), "{style}");
        assert!(style.contains("--record-add-new-width: 210px;"), "{style}");
    }

    #[test]
    fn a_relation_column_raises_the_query_depth() {
        let mut relation = field("company-id", "company");
        relation.field_type = "RELATION".to_owned();
        relation.relation = Some(front_core::projection::RelationMetadata {
            relation_type: "MANY_TO_ONE".to_owned(),
            target_object_metadata: Box::new(ObjectMetadata::default()),
        });
        let columns = [
            TableField {
                field: field("name-id", "name"),
                width: 210,
                aggregate_operation: None,
            },
            TableField {
                field: relation,
                width: 150,
                aggregate_operation: None,
            },
        ];
        assert!(columns
            .iter()
            .any(|column| column.has_many_to_one_relation()));
    }

    #[test]
    fn the_widget_view_types_pick_the_reference_layouts() {
        assert_eq!(
            widget_layout_for_view_type("TABLE_WIDGET"),
            WidgetLayout::Table
        );
        assert_eq!(
            widget_layout_for_view_type("KANBAN_WIDGET"),
            WidgetLayout::Kanban
        );
        assert_eq!(
            widget_layout_for_view_type("LIST_WIDGET"),
            WidgetLayout::List
        );
        assert_eq!(
            widget_layout_for_view_type("CALENDAR_WIDGET"),
            WidgetLayout::Calendar
        );
        assert_eq!(widget_layout_for_view_type("TABLE"), WidgetLayout::Table);
        assert_eq!(widget_layout_for_view_type(""), WidgetLayout::Table);
    }
}
