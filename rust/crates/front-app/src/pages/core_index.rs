use chrono::Utc;
use front_core::client::BrowserGraphQLClient;
use front_core::client::Endpoint;
use front_core::client::GraphQLClient;
use front_core::client::RequestOptions;
use front_core::date_format::relative_distance;
use front_core::date_format::GridTimezone;
use front_ui::components::Breadcrumb;
use front_ui::components::BreadcrumbItem;
use front_ui::components::Skeleton;
use front_ui::icons::IconDotsVertical;
use front_ui::icons::IconFilter;
use front_ui::icons::IconPlus;
use front_ui::icons::IconSettingsAutomation;
use leptos::prelude::*;
use leptos_router::hooks::use_navigate;
use leptos_router::hooks::use_params_map;
use serde_json::json;
use serde_json::Value;

use crate::app::server_url;
use crate::app::spawn_scoped;
use crate::app::AuthState;
use crate::app::WorkspaceAccess;
use crate::dashboard::browser_uuid;
use crate::head::PageTitle;
use crate::record_empty_state::EmptyStateAction;
use crate::record_empty_state::EmptyStateButton;
use crate::record_empty_state::GridEmptyState;
use crate::record_empty_state::GridEmptyStateActions;
use crate::record_empty_state::GridEmptyStateView;
use crate::record_empty_state::PlaceholderType;

pub const CORE_WORKFLOWS_QUERY: &str = r#"query GetCoreWorkflows($first: Int, $after: String, $orderBy: CoreWorkflowOrderByField, $orderByDirection: CoreWorkflowOrderByDirection, $filter: CoreWorkflowFilterInput) {
  coreWorkflows(
    first: $first
    after: $after
    orderBy: $orderBy
    orderByDirection: $orderByDirection
    filter: $filter
  ) {
    edges {
      node {
        id
        name
        statuses
        workspaceWorkflowId
        isSystem
        visibility
        canChangeVisibility
        updatedAt
        __typename
      }
      cursor
      __typename
    }
    pageInfo {
      endCursor
      hasNextPage
      __typename
    }
    totalCount
    runSummaries {
      coreWorkflowId
      runCountLast14Days
      isRunCountLowerBound
      recentRuns {
        id
        status
        createdAt
        __typename
      }
      __typename
    }
    __typename
  }
}"#;

pub const CORE_WORKFLOWS_VARIABLES: &str = r#"{"first":60,"orderBy":"UPDATED_AT","orderByDirection":"DESC","filter":{"logicalOperator":"AND","rules":[{"fieldKey":"IS_SYSTEM","operand":"IS","value":"false","timezone":null}]}}"#;

pub const CORE_WORKFLOW_QUERY: &str = r#"query GetCoreWorkflow($coreWorkflowId: UUID!) {
  coreWorkflow: coreWorkflowById(coreWorkflowId: $coreWorkflowId) {
    id
    name
    statuses
    lastPublishedCoreWorkflowVersionId
    applicationId
    workspaceWorkflowId
    visibility
    canChangeVisibility
    createdAt
    updatedAt
    __typename
  }
}"#;

pub const CORE_WORKFLOW_VERSIONS_QUERY: &str = r#"query GetCoreWorkflowVersions($coreWorkflowId: UUID!) {
  coreWorkflowVersions: coreWorkflowVersionsByCoreWorkflowId(
    coreWorkflowId: $coreWorkflowId
  ) {
    id
    label
    status
    coreWorkflowId
    createdAt
    __typename
  }
}"#;

pub const CORE_WORKFLOW_RUN_INSIGHTS_QUERY: &str = r#"query GetCoreWorkflowRunInsights($coreWorkflowId: UUID!, $timeZone: String!) {
  coreWorkflowRunInsights(coreWorkflowId: $coreWorkflowId, timeZone: $timeZone) {
    coreWorkflowId
    runCount
    failedRunCount
    isRunCountLowerBound
    averageDurationInMs
    dailyRunCounts {
      day
      completedRunCount
      failedRunCount
      otherRunCount
      __typename
    }
    recentFailedRuns {
      id
      name
      createdAt
      errorMessage
      __typename
    }
    __typename
  }
}"#;

pub const CREATE_CORE_WORKFLOW_MUTATION: &str = r#"mutation CreateCoreWorkflow($input: CreateCoreWorkflowInput!) {
  createCoreWorkflow(input: $input) {
    id
    __typename
  }
}"#;

pub const FIND_MANY_AGENTS_QUERY: &str = r#"query FindManyAgents {
  findManyAgents {
    ...AgentFields
    __typename
  }
}

fragment AgentFields on Agent {
  id
  name
  label
  description
  icon
  avatarColor
  avatarShape
  prompt
  modelId
  responseFormat
  roleId
  isSystem
  isActive
  modelConfiguration
  triggers
  applicationId
  createdAt
  updatedAt
  __typename
}"#;

pub const FIND_ONE_AGENT_QUERY: &str = r#"query FindOneAgent($id: UUID!) {
  findOneAgent(input: {id: $id}) {
    ...AgentFields
    __typename
  }
}

fragment AgentFields on Agent {
  id
  name
  label
  description
  icon
  avatarColor
  avatarShape
  prompt
  modelId
  responseFormat
  roleId
  isSystem
  isActive
  modelConfiguration
  triggers
  applicationId
  createdAt
  updatedAt
  __typename
}"#;

#[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
const CORE_INDEX_CSS: &str = r#"
.core-index-root {
  display: flex;
  flex: 1;
  flex-direction: row;
  height: 100%;
  min-height: 0;
  min-width: 0;
}

.core-index-main-card {
  box-sizing: border-box;
  display: flex;
  flex: 1 1 0;
  min-width: 0;
  width: 0;
}

.core-index-card {
  background: var(--t-background-primary);
  border-left: 1px solid var(--t-border-color-medium);
  border-radius: 0;
  box-shadow: var(--t-box-shadow-sidebar);
  box-sizing: border-box;
  display: flex;
  flex: 1;
  flex-direction: column;
  min-height: 0;
  overflow: hidden;
  width: 100%;
}

@media (max-width: 768px) {
  .core-index-card {
    border-left: none;
    box-shadow: none;
  }
}

.core-index-body {
  display: flex;
  flex: 1;
  flex-direction: column;
  min-height: 0;
  width: 100%;
}

.core-index-skeleton-line {
  display: flex;
  flex-direction: column;
  gap: 0;
}

.core-index-header {
  align-items: center;
  background-color: var(--t-background-secondary);
  border-bottom: 1px solid var(--t-border-color-medium);
  box-sizing: border-box;
  column-gap: var(--t-spacing-2);
  display: grid;
  grid-template-columns: minmax(0, auto) minmax(min-content, 1fr);
  min-height: var(--t-app-header-height);
  padding: 0 var(--t-spacing-3);
  width: 100%;
}

.core-index-header-left {
  align-items: center;
  display: flex;
  gap: var(--t-spacing-2);
  grid-column: 1;
  min-width: 0;
  overflow: hidden;
  width: 100%;
}

.core-index-header-title {
  align-items: center;
  color: var(--t-font-color-primary);
  display: flex;
  font-size: var(--t-font-size-md);
  font-weight: var(--t-font-weight-semi-bold);
  gap: var(--t-spacing-1);
  min-width: 0;
}

.core-index-header-actions {
  align-items: center;
  display: flex;
  gap: var(--t-spacing-2);
  grid-column: 2;
  justify-content: flex-end;
  justify-self: end;
  width: 100%;
}

.core-index-button {
  --tw-button-background: var(--t-background-transparent-lighter);
  --tw-button-border: var(--t-background-transparent-light);
  --tw-button-color: var(--t-font-color-secondary);
  --tw-button-hover: var(--t-background-tertiary);
  --tw-button-active: var(--t-background-quaternary);
  align-items: center;
  background: var(--tw-button-background);
  block-size: var(--tw-button-size, var(--t-spacing-8));
  border: 1px solid var(--tw-button-border);
  border-radius: var(--t-border-radius-md);
  box-sizing: border-box;
  color: var(--tw-button-color);
  cursor: pointer;
  display: inline-flex;
  flex-shrink: 0;
  font-family: var(--t-font-family);
  font-size: var(--t-font-size-md);
  font-weight: var(--t-font-weight-medium);
  justify-content: center;
  max-inline-size: 100%;
  min-inline-size: 0;
  padding: 0 var(--tw-button-padding-inline, var(--t-spacing-2));
  position: relative;
  text-decoration: none;
  transition: background 0.1s ease;
  vertical-align: middle;
  white-space: nowrap;
}

.core-index-button[data-size="sm"] {
  block-size: var(--tw-button-size, var(--t-spacing-6));
}

.core-index-button[data-shape="square"] {
  --tw-button-padding-inline: 0;
  inline-size: var(--tw-button-size, var(--t-spacing-8));
  max-inline-size: none;
}

.core-index-button[data-shape="square"][data-size="sm"] {
  inline-size: var(--tw-button-size, var(--t-spacing-6));
}

.core-index-button[data-icon-size="sm"] {
  --tw-button-size: var(--t-spacing-6);
}

.core-index-button[data-variant="solid"][data-color="accent"] {
  --tw-button-background: var(--t-color-blue);
  --tw-button-border: var(--t-background-transparent-light);
  --tw-button-color: color(display-p3 1 1 1);
  --tw-button-hover: var(--t-color-blue10);
  --tw-button-active: var(--t-color-blue12);
}

.core-index-button:hover {
  background: var(--tw-button-hover);
}

.core-index-button:active {
  background: var(--tw-button-active);
}

.core-index-button:disabled {
  cursor: not-allowed;
  opacity: 0.5;
}

.core-index-button[data-loading] {
  cursor: progress;
}

@media (prefers-reduced-motion: reduce) {
  .core-index-button {
    transition: none;
  }
}

.core-index-button:focus-visible {
  outline: 2px solid var(--t-color-blue);
  outline-offset: 1px;
}

.core-index-button-content {
  align-items: center;
  display: inline-flex;
  gap: var(--t-spacing-1);
  justify-content: inherit;
  max-inline-size: 100%;
  min-inline-size: 0;
}

.core-index-button-icon {
  align-items: center;
  display: inline-flex;
  flex-shrink: 0;
}

.core-index-button[data-icon-size="sm"] .core-index-button-icon {
  display: flex;
  justify-content: center;
}

.core-index-button-icon > svg {
  block-size: calc(var(--t-icon-size-sm) * 1px);
  inline-size: calc(var(--t-icon-size-sm) * 1px);
}

.core-index-button[data-icon-size="sm"] .core-index-button-icon > svg {
  block-size: calc(var(--t-icon-size-md) * 1px);
  inline-size: calc(var(--t-icon-size-md) * 1px);
}

.core-index-button-label {
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.core-index-assistant-avatar {
  --assistant-avatar-body-color: var(--t-color-blue4);
  --assistant-avatar-face-color: var(--t-color-blue10);
  display: inline-flex;
  flex-shrink: 0;
  height: calc(var(--t-icon-size-md) * 1px);
  position: relative;
  vertical-align: middle;
  width: calc(var(--t-icon-size-md) * 1px);
}

.core-index-assistant-avatar[data-size="24"] {
  height: calc(var(--t-icon-size-xl) * 1px);
  width: calc(var(--t-icon-size-xl) * 1px);
}

.core-index-assistant-avatar-body,
.core-index-assistant-avatar-face {
  inset: 0;
  mask-mode: alpha;
  mask-position: center;
  mask-repeat: no-repeat;
  mask-size: contain;
  pointer-events: none;
  position: absolute;
}

.core-index-assistant-avatar-body {
  background-color: var(--assistant-avatar-body-color);
  mask-image: url("data:image/svg+xml,%3Csvg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 24 24'%3E%3Cpath d='M12 0C18.6274 0 24 5.37258 24 12C24 18.6274 18.6274 24 12 24C5.37258 24 0 18.6274 0 12C0 5.37258 5.37258 0 12 0Z' fill='black'/%3E%3C/svg%3E");
}

.core-index-assistant-avatar-face {
  background-color: var(--assistant-avatar-face-color);
  mask-image: url("data:image/svg+xml,%3Csvg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 24 24'%3E%3Cpath d='M9 8.88C9.20486 8.88 9.40772 8.92035 9.59699 8.99875C9.78625 9.07714 9.95823 9.19205 10.1031 9.33691C10.2479 9.48177 10.3629 9.65375 10.4413 9.84301C10.5196 10.0323 10.56 10.2351 10.56 10.44V13.56C10.56 13.7649 10.5196 13.9677 10.4413 14.157C10.3629 14.3463 10.2479 14.5182 10.1031 14.6631C9.95823 14.8079 9.78625 14.9229 9.59699 15.0013C9.40772 15.0796 9.20486 15.12 9 15.12C8.58626 15.12 8.18947 14.9556 7.89691 14.6631C7.60436 14.3705 7.44 13.9737 7.44 13.56V10.44C7.44 10.0263 7.60436 9.62947 7.89691 9.33691C8.18947 9.04436 8.58626 8.88 9 8.88Z' fill='black'/%3E%3Cpath d='M15 8.88C15.4137 8.88 15.8105 9.04436 16.1031 9.33691C16.3956 9.62947 16.56 10.0263 16.56 10.44V13.56C16.56 13.9737 16.3956 14.3705 16.1031 14.6631C15.8105 14.9556 15.4137 15.12 15 15.12C14.5863 15.12 14.1895 14.9556 13.8969 14.6631C13.6044 14.3705 13.44 13.9737 13.44 13.56V10.44C13.44 10.0263 13.6044 9.62947 13.8969 9.33691C14.1895 9.04436 14.5863 8.88 15 8.88Z' fill='black'/%3E%3C/svg%3E");
}

.core-index-table {
  height: 100%;
  overflow: auto;
  width: 100%;
}

.core-index-side-panel-toggle {
  display: block;
  position: static;
}

.core-index-breadcrumb.t-breadcrumb {
  margin-block: 0;
}

.core-index-untitled {
  color: var(--t-font-color-tertiary);
}

.core-index-identifier-bar {
  align-items: center;
  background: var(--t-background-secondary);
  box-shadow: inset 0 -1px 0 var(--t-border-color-light);
  box-sizing: border-box;
  column-gap: var(--t-spacing-2);
  display: grid;
  flex-shrink: 0;
  grid-template-columns: minmax(0, 1fr) auto;
  height: var(--t-spacing-10);
  padding: 0 var(--t-spacing-3);
  width: 100%;
}

.core-index-identifier {
  align-items: center;
  display: flex;
  gap: var(--t-spacing-1);
  min-width: 0;
}

.core-index-created-at {
  display: flex;
  justify-content: flex-end;
  min-width: 0;
}

.core-index-created-at-label {
  color: var(--t-font-color-tertiary);
  cursor: pointer;
  flex-shrink: 0;
  font-size: var(--t-font-size-md);
  white-space: nowrap;
}

.core-index-header-identifier {
  align-items: center;
  display: flex;
  gap: var(--t-spacing-1);
  min-width: 0;
}

.core-index-header-text {
  align-items: center;
  display: flex;
  flex: 1;
  gap: var(--t-spacing-2);
  min-width: 0;
}

.core-index-title {
  align-items: center;
  background: inherit;
  border: none;
  border-radius: var(--t-border-radius-md);
  box-sizing: border-box;
  color: var(--t-font-color-primary);
  cursor: pointer;
  display: flex;
  font-size: var(--t-font-size-lg);
  font-weight: var(--t-font-weight-semi-bold);
  height: var(--t-spacing-6);
  margin: 0;
  min-width: 0;
  overflow: hidden;
  padding: 0 5px;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.core-index-title[data-untitled] {
  color: var(--t-font-color-tertiary);
}

.core-index-title:hover {
  background: var(--t-background-transparent-light);
}

@media (prefers-reduced-motion: reduce) {
  .core-index-title:hover {
    background: inherit;
  }
}

.core-index-header .t-breadcrumb {
  align-items: center;
  block-size: var(--t-spacing-8);
  color: var(--t-font-color-tertiary);
  display: flex;
  font-family: var(--t-font-family);
  font-size: var(--t-font-size-md);
  font-weight: var(--t-font-weight-medium);
  margin-block: 0;
  max-inline-size: 100%;
  min-inline-size: 0;
  overflow: hidden;
}

.core-index-header .t-breadcrumb-list {
  align-items: center;
  display: flex;
  flex-wrap: nowrap;
  gap: var(--t-spacing-1);
  list-style: none;
  margin: 0;
  max-inline-size: 100%;
  min-inline-size: 0;
  padding: 0;
}

.core-index-header .t-breadcrumb-item {
  align-items: center;
  display: flex;
  flex: 0 0 auto;
  gap: var(--t-spacing-1);
  min-inline-size: 0;
}

.core-index-header .t-breadcrumb-item:last-child {
  flex: 0 1 auto;
}

.core-index-header .t-breadcrumb-link {
  color: inherit;
  display: block;
  min-inline-size: 0;
  overflow: hidden;
  text-decoration: none;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.core-index-header .t-breadcrumb-link:hover {
  color: inherit;
}

.core-index-header .t-breadcrumb-current {
  color: var(--t-font-color-primary);
  font-weight: var(--t-font-weight-medium);
}

.core-index-header .t-breadcrumb-separator {
  flex: 0 0 var(--t-spacing-2);
  order: -1;
}

.core-index-breadcrumb-untitled .t-breadcrumb-current {
  color: var(--t-font-color-tertiary);
}

.core-index-container {
  display: flex;
  flex-direction: column;
  height: 100%;
  min-height: 0;
}

.core-index-show-container {
  display: flex;
  flex: 1;
  flex-direction: column;
  min-height: 0;
}

.core-route-unavailable-host {
  display: flex;
  flex-direction: row;
  height: 100%;
  width: 100%;
}

.core-route-unavailable {
  align-items: center;
  color: var(--t-font-color-light);
  display: flex;
  flex: 0 0 auto;
  gap: var(--t-spacing-2);
  height: 100%;
  justify-content: center;
  padding: var(--t-spacing-6);
  text-align: center;
}
"#;

#[cfg(target_arch = "wasm32")]
const STYLE_HOST_ATTRIBUTE: &str = "data-core-index-styles";

#[cfg(target_arch = "wasm32")]
fn ensure_core_index_css() {
    let Some(document) = web_sys::window().and_then(|window| window.document()) else {
        return;
    };
    if document
        .query_selector(&format!("style[{STYLE_HOST_ATTRIBUTE}]"))
        .ok()
        .flatten()
        .is_some()
    {
        return;
    }
    let Some(head) = document.head() else { return };
    let Ok(style) = document.create_element("style") else {
        return;
    };
    let _ = style.set_attribute(STYLE_HOST_ATTRIBUTE, "");
    style.set_text_content(Some(CORE_INDEX_CSS));
    let _ = head.append_child(&style);
}

#[cfg(not(target_arch = "wasm32"))]
fn ensure_core_index_css() {}

pub(crate) async fn query_graph_data(
    document: &str,
    operation: &str,
    endpoint: Endpoint,
    variables: Value,
    token: &str,
) -> Result<Value, String> {
    BrowserGraphQLClient::new()
        .execute_data(
            &server_url(),
            document,
            RequestOptions::new(endpoint)
                .operation_name(operation)
                .variables(variables)
                .bearer_token(token),
        )
        .await
        .map_err(|error| error.to_string())
}

pub(crate) fn core_workflow_rows(data: &Value) -> Vec<Value> {
    data.get("coreWorkflows")
        .and_then(|connection| connection.get("edges"))
        .and_then(Value::as_array)
        .map(|edges| {
            edges
                .iter()
                .filter_map(|edge| edge.get("node").cloned())
                .collect()
        })
        .unwrap_or_default()
}

pub(crate) fn core_workflow_has_next_page(data: &Value) -> bool {
    data.get("coreWorkflows")
        .and_then(|connection| connection.get("pageInfo"))
        .and_then(|page_info| page_info.get("hasNextPage"))
        .and_then(Value::as_bool)
        .unwrap_or(false)
}

pub(crate) fn agent_rows(data: &Value, key: &str) -> Vec<Value> {
    match data.get(key) {
        Some(Value::Array(agents)) => agents.clone(),
        Some(agent @ Value::Object(_)) if agent.get("id").and_then(Value::as_str).is_some() => {
            vec![agent.clone()]
        }
        _ => Vec::new(),
    }
}

pub(crate) fn viewer_time_zone() -> String {
    match front_core::date_format::GridTimezone::viewer() {
        front_core::date_format::GridTimezone::Iana(zone) => zone,
        front_core::date_format::GridTimezone::Utc => String::from("UTC"),
        front_core::date_format::GridTimezone::OffsetMinutes(_) => {
            front_core::date_format::user_timezone().unwrap_or_else(|| String::from("UTC"))
        }
    }
}

#[derive(Clone, Copy)]
struct CoreIndexState {
    loading: RwSignal<bool>,
    error: RwSignal<Option<String>>,
    rows: RwSignal<Vec<Value>>,
    has_next_page: RwSignal<bool>,
    creating: RwSignal<bool>,
}

impl CoreIndexState {
    fn new() -> Self {
        Self {
            loading: RwSignal::new(true),
            error: RwSignal::new(None),
            rows: RwSignal::new(Vec::new()),
            has_next_page: RwSignal::new(false),
            creating: RwSignal::new(false),
        }
    }
}

#[component]
fn CoreIndexHeader(icon: AnyView, title: AnyView, actions: AnyView) -> impl IntoView {
    view! {
        <div class="core-index-header">
            <div class="core-index-header-left">
                <div class="core-index-header-title">{icon}{title}</div>
            </div>
            <div
                class="core-index-header-actions"
                data-click-outside-id="page-action-container"
            >
                {actions}
            </div>
        </div>
    }
}

#[component]
fn CoreIndexShell(children: Children) -> impl IntoView {
    view! {
        <div class="core-index-root" data-page-surface="main">
            <div class="core-index-main-card">
                <div class="core-index-card">{children()}</div>
            </div>
        </div>
    }
}

#[component]
fn CoreIndexSidePanelButton() -> impl IntoView {
    view! {
        <div class="core-index-side-panel-toggle">
            <div
                id="toggle-side-panel-button"
                data-click-outside-id="page-header-side-panel-button"
            >
                <button
                    class="core-index-button"
                    type="button"
                    aria-label="Command Menu"
                    data-testid="page-header-side-panel-button"
                    data-icon-size="sm"
                    data-shape="square"
                    data-variant="outline"
                    data-color="neutral"
                    data-size="sm"
                >
                    <span class="core-index-button-icon" aria-hidden="true">
                        <IconDotsVertical size=24 />
                    </span>
                </button>
            </div>
        </div>
    }
}

#[component]
fn CoreIndexFilterButton() -> impl IntoView {
    view! {
        <button
            class="core-index-button"
            type="button"
            aria-label="Filter"
            data-icon-size="sm"
            data-shape="square"
            data-variant="outline"
            data-color="neutral"
            data-size="sm"
        >
            <span class="core-index-button-icon" aria-hidden="true">
                <IconFilter size=24 />
            </span>
        </button>
    }
}

#[component]
fn CoreIndexPrimaryButton(
    command_menu_item_id: &'static str,
    aria_label: &'static str,
    label: &'static str,
    loading: Signal<bool>,
    on_click: Callback<()>,
) -> impl IntoView {
    view! {
        <div data-command-menu-item-id=command_menu_item_id>
            <button
                class="core-index-button"
                type="button"
                aria-label=aria_label
                data-variant="solid"
                data-color="accent"
                data-size="sm"
                data-loading=move || loading.get().then_some("")
                aria-busy=move || loading.get().then_some("true")
                disabled=move || loading.get()
                on:click=move |_| on_click.run(())
            >
                <span class="core-index-button-content">
                    <span class="core-index-button-icon" aria-hidden="true">
                        <IconPlus size=24 />
                    </span>
                    <span class="core-index-button-label">{label}</span>
                </span>
            </button>
        </div>
    }
}

fn grid_actions(on_add: Callback<()>) -> GridEmptyStateActions {
    GridEmptyStateActions {
        add_record: on_add,
        go_to_settings: Callback::new(move |_| {}),
        remove_deleted_filter: Callback::new(move |_| {}),
    }
}

#[component]
pub fn WorkflowIndexPage() -> impl IntoView {
    let auth = expect_context::<AuthState>();
    let permissions = expect_context::<WorkspaceAccess>().permissions;
    let state = CoreIndexState::new();
    let can_manage = Memo::new(move |_| {
        permissions
            .get()
            .allows(front_core::access_context::PermissionFlag::Workflows)
    });

    let generation = RwSignal::new(0_usize);
    Effect::new(move |_| ensure_core_index_css());
    Effect::new(move |_| {
        let Some(token) = auth.token.get() else {
            state.loading.set(true);
            return;
        };
        let Ok(variables) = serde_json::from_str::<Value>(CORE_WORKFLOWS_VARIABLES) else {
            state
                .error
                .set(Some(String::from("Invalid workflows query variables")));
            state.loading.set(false);
            return;
        };
        generation.update(|value| *value += 1);
        let current = generation.get_untracked();
        state.loading.set(true);
        state.error.set(None);
        spawn_scoped(async move {
            let result = query_graph_data(
                CORE_WORKFLOWS_QUERY,
                "GetCoreWorkflows",
                Endpoint::Core,
                variables,
                &token,
            )
            .await;
            if generation.get_untracked() != current {
                return;
            }
            match result {
                Ok(data) => {
                    state.rows.set(core_workflow_rows(&data));
                    state.has_next_page.set(core_workflow_has_next_page(&data));
                    state.error.set(None);
                }
                Err(message) => state.error.set(Some(message)),
            }
            state.loading.set(false);
        });
    });

    let navigate = use_navigate();
    let create = Callback::new(move |_: ()| {
        let Some(token) = auth.token.get_untracked() else {
            return;
        };
        if state.creating.get_untracked() || !can_manage.get_untracked() {
            return;
        }
        state.creating.set(true);
        let navigate = navigate.clone();
        spawn_scoped(async move {
            let result = query_graph_data(
                CREATE_CORE_WORKFLOW_MUTATION,
                "CreateCoreWorkflow",
                Endpoint::Core,
                json!({ "input": {} }),
                &token,
            )
            .await;
            state.creating.set(false);
            if let Ok(created) = result {
                if let Some(id) = created
                    .get("createCoreWorkflow")
                    .and_then(|workflow| workflow.get("id"))
                    .and_then(Value::as_str)
                {
                    navigate(&format!("/workflow/{id}"), Default::default());
                }
            }
        });
    });

    let icon = view! {
        <IconSettingsAutomation size=16 color="var(--t-color-gray10)" />
    }
    .into_any();
    let title = view! { "Workflows" }.into_any();
    let actions = view! {
        <>
            <CoreIndexFilterButton />
            <CoreIndexSidePanelButton />
        </>
    }
    .into_any();

    view! {
        <PageTitle title="Workflows" />
        <CoreIndexShell>
            <CoreIndexHeader icon=icon title=title actions=actions />
            <div class="core-index-body">
                <div class="core-index-table">
                    {move || {
                        let state = state;
                        let create = create;
                        view! {
                            <Show when=move || state.error.get().is_some()>
                                <GridEmptyStateView
                                    state=GridEmptyState {
                                        title: String::from("Something went wrong"),
                                        subtitle: String::from(
                                            "We could not load your Workflows. Please try again later.",
                                        ),
                                        placeholder: PlaceholderType::ErrorIndex,
                                        button: None,
                                    }
                                    actions=grid_actions(create)
                                />
                            </Show>
                            <Show
                                when=move || {
                                    !state.loading.get()
                                        && state.error.get().is_none()
                                        && state.rows.get().is_empty()
                                        && !state.has_next_page.get()
                                }
                            >
                                <GridEmptyStateView
                                    state=GridEmptyState {
                                        title: String::from("Add your first Workflow"),
                                        subtitle: String::from(
                                            "Create a Workflow to automate your work.",
                                        ),
                                        placeholder: PlaceholderType::NoRecord,
                                        button: Some(EmptyStateButton {
                                            action: EmptyStateAction::AddRecord,
                                            label: String::from("Add a Workflow"),
                                        }),
                                    }
                                    actions=grid_actions(create)
                                />
                            </Show>
                        }
                    }}
                </div>
            </div>
        </CoreIndexShell>
    }
}

#[component]
pub fn AgentIndexPage() -> impl IntoView {
    let auth = expect_context::<AuthState>();
    let permissions = expect_context::<WorkspaceAccess>().permissions;
    let state = CoreIndexState::new();
    let can_manage = Memo::new(move |_| {
        permissions
            .get()
            .allows(front_core::access_context::PermissionFlag::AiSettings)
    });

    let generation = RwSignal::new(0_usize);
    Effect::new(move |_| ensure_core_index_css());
    Effect::new(move |_| {
        let Some(token) = auth.token.get() else {
            state.loading.set(true);
            return;
        };
        generation.update(|value| *value += 1);
        let current = generation.get_untracked();
        state.loading.set(true);
        state.error.set(None);
        spawn_scoped(async move {
            let result = query_graph_data(
                FIND_MANY_AGENTS_QUERY,
                "FindManyAgents",
                Endpoint::Metadata,
                json!({}),
                &token,
            )
            .await;
            if generation.get_untracked() != current {
                return;
            }
            match result {
                Ok(data) => {
                    state.rows.set(agent_rows(&data, "findManyAgents"));
                    state.error.set(None);
                }
                Err(message) => state.error.set(Some(message)),
            }
            state.loading.set(false);
        });
    });

    let navigate = use_navigate();
    let create = Callback::new(move |_: ()| {
        let Some(token) = auth.token.get_untracked() else {
            return;
        };
        if state.creating.get_untracked() || !can_manage.get_untracked() {
            return;
        }
        state.creating.set(true);
        let navigate = navigate.clone();
        spawn_scoped(async move {
            let result = query_graph_data(
                CREATE_ONE_AGENT_MUTATION,
                "CreateOneAgent",
                Endpoint::Metadata,
                json!({
                    "input": {
                        "name": format!("untitledAgent{}", untitled_agent_suffix()),
                        "label": "Untitled agent",
                        "icon": "IconLego",
                        "prompt": "You are a helpful AI assistant.",
                        "modelId": "workspace-default-model",
                    }
                }),
                &token,
            )
            .await;
            state.creating.set(false);
            if let Ok(created) = result {
                if let Some(id) = created
                    .get("createOneAgent")
                    .and_then(|agent| agent.get("id"))
                    .and_then(Value::as_str)
                {
                    navigate(&format!("/agent/{id}"), Default::default());
                }
            }
        });
    });

    let icon = view! { <AgentIndexIcon /> }.into_any();
    let title = view! { "Agents" }.into_any();
    let actions = view! {
        <>
            <Show when=move || can_manage.get()>
                <CoreIndexPrimaryButton
                    command_menu_item_id="core-agent-create-command"
                    aria_label="Create Agent"
                    label="Create"
                    loading=state.creating.into()
                    on_click=create
                />
            </Show>
            <CoreIndexFilterButton />
            <CoreIndexSidePanelButton />
        </>
    }
    .into_any();

    view! {
        <PageTitle title="Agents" />
        <CoreIndexShell>
            <CoreIndexHeader icon=icon title=title actions=actions />
            <div class="core-index-body">
                <div class="core-index-table">
                {move || {
                    let state = state;
                    let create = create;
                    view! {
                        <Show
                            when=move || state.error.get().is_some()
                            fallback=move || {
                                view! {
                                    <Show
                                        when=move || {
                                            !state.loading.get() && state.rows.get().is_empty()
                                        }
                                        fallback=move || view! { <div class="core-index-rows" /> }
                                    >
                                        <GridEmptyStateView
                                            state=GridEmptyState {
                                                title: String::from("Add your first Agent"),
                                                subtitle: String::from(
                                                    "Create an Agent to automate your work.",
                                                ),
                                                placeholder: PlaceholderType::NoRecord,
                                                button: Some(EmptyStateButton {
                                                    action: EmptyStateAction::AddRecord,
                                                    label: String::from("Add an Agent"),
                                                }),
                                            }
                                            actions=grid_actions(create)
                                        />
                                    </Show>
                                }
                            }
                        >
                            <GridEmptyStateView
                                state=GridEmptyState {
                                    title: String::from("Something went wrong"),
                                    subtitle: String::from(
                                        "We could not load your Agents. Please try again later.",
                                    ),
                                    placeholder: PlaceholderType::ErrorIndex,
                                    button: None,
                                }
                                actions=grid_actions(create)
                            />
                        </Show>
                    }
                }}
                </div>
            </div>
        </CoreIndexShell>
    }
}

#[component]
fn AgentIndexIcon(#[prop(optional)] size: u16) -> impl IntoView {
    let size = if size == 0 { 16 } else { size };
    let data_size = size.to_string();
    view! {
        <span
            class="core-index-assistant-avatar"
            data-shape="circle"
            data-color="blue"
            data-face="default"
            data-size=data_size
            data-animated="false"
            aria-hidden="true"
        >
            <span class="core-index-assistant-avatar-body" />
            <span class="core-index-assistant-avatar-face" />
        </span>
    }
}

#[derive(Clone, Copy)]
struct CoreShowState {
    loading: RwSignal<bool>,
    error: RwSignal<Option<String>>,
    record: RwSignal<Option<Value>>,
}

#[component]
pub fn WorkflowShowPage() -> impl IntoView {
    let auth = expect_context::<AuthState>();
    let permissions = expect_context::<WorkspaceAccess>().permissions;
    let params = use_params_map();
    let state = CoreShowState {
        loading: RwSignal::new(true),
        error: RwSignal::new(None),
        record: RwSignal::new(None),
    };
    let can_manage = Memo::new(move |_| {
        permissions
            .get()
            .allows(front_core::access_context::PermissionFlag::Workflows)
    });

    let generation = RwSignal::new(0_usize);

    Effect::new(move |_| {
        ensure_core_index_css();
    });

    Effect::new(move |_| {
        let workflow_id = params
            .get()
            .get("id")
            .filter(|id| !id.is_empty())
            .unwrap_or_default();
        let Some(token) = auth.token.get() else {
            state.loading.set(true);
            return;
        };
        generation.update(|value| *value += 1);
        let current = generation.get_untracked();
        state.loading.set(true);
        state.error.set(None);
        state.record.set(None);
        if workflow_id.is_empty() {
            state.error.set(Some(String::from("missing workflow id")));
            state.loading.set(false);
            return;
        }
        let variables = json!({ "coreWorkflowId": workflow_id });
        let insights_variables = json!({
            "coreWorkflowId": workflow_id,
            "timeZone": viewer_time_zone(),
        });
        let loading = state.loading;
        let error = state.error;
        let record = state.record;
        spawn_scoped(async move {
            let workflow = query_graph_data(
                CORE_WORKFLOW_QUERY,
                "GetCoreWorkflow",
                Endpoint::Core,
                variables.clone(),
                &token,
            )
            .await;
            let versions = query_graph_data(
                CORE_WORKFLOW_VERSIONS_QUERY,
                "GetCoreWorkflowVersions",
                Endpoint::Core,
                variables,
                &token,
            )
            .await;
            let insights = query_graph_data(
                CORE_WORKFLOW_RUN_INSIGHTS_QUERY,
                "GetCoreWorkflowRunInsights",
                Endpoint::Core,
                insights_variables,
                &token,
            )
            .await;
            if generation.get_untracked() != current {
                return;
            }
            let failure = workflow
                .as_ref()
                .err()
                .cloned()
                .or_else(|| versions.as_ref().err().cloned());
            error.set(failure);
            record.set(workflow.ok().and_then(|data| {
                data.get("coreWorkflow")
                    .filter(|value| !value.is_null())
                    .cloned()
            }));
            let _ = insights;
            loading.set(false);
        });
    });

    let show_title = move || {
        state
            .record
            .get()
            .and_then(|record| {
                record
                    .get("name")
                    .and_then(Value::as_str)
                    .map(str::to_string)
            })
            .filter(|name| !name.is_empty())
            .unwrap_or_else(|| String::from("Workflow"))
    };

    view! {
        <Show
            when=move || can_manage.get()
            fallback=move || {
                view! {
                    <div class="core-route-unavailable-host">
                        <div class="core-route-unavailable">
                            {"You do not have permission to access workflows."}
                        </div>
                    </div>
                }
            }
        >
            {move || {
                let state = state;
                view! {
                    <Show when=move || state.loading.get() && state.record.get().is_none()>
                        <CoreShowSkeleton />
                    </Show>
                    <Show
                        when=move || !state.loading.get() && state.error.get().is_some()
                    >
                        <div class="core-route-unavailable-host">
                            <div class="core-route-unavailable">
                                {"Could not load this workflow."}
                            </div>
                        </div>
                    </Show>
                    <Show
                        when=move || {
                            !state.loading.get()
                                && state.error.get().is_none()
                                && state.record.get().is_none()
                        }
                    >
                        <div class="core-route-unavailable-host">
                            <div class="core-route-unavailable">
                                {"Workflow not found."}
                            </div>
                        </div>
                    </Show>
                    <Show when=move || state.record.get().is_some()>
                        <>
                            <PageTitle title=show_title />
                            <WorkflowShowEditor record=state.record.read_only().into() />
                        </>
                    </Show>
                }
            }}
        </Show>
    }
}

#[component]
fn CoreShowSkeleton() -> impl IntoView {
    let icon = view! {
        <span class="core-index-skeleton-line" aria-live="polite" aria-busy="true">
            <Skeleton width="20px" height="20px" />
        </span>
    }
    .into_any();
    let title = view! {
        <span class="core-index-skeleton-line" aria-live="polite" aria-busy="true">
            <Skeleton width="120px" height="16px" />
        </span>
    }
    .into_any();
    let actions = view! {
        <span class="core-index-skeleton-line" aria-live="polite" aria-busy="true">
            <Skeleton width="80px" height="16px" />
        </span>
    }
    .into_any();
    view! {
        <CoreIndexShell>
            <CoreIndexHeader icon=icon title=title actions=actions />
            <div class="core-index-body" />
        </CoreIndexShell>
    }
}

#[component]
fn WorkflowShowEditor(record: Signal<Option<Value>>) -> impl IntoView {
    let named = move || {
        record
            .get()
            .and_then(|record| record.get("name").and_then(Value::as_str).map(String::from))
            .filter(|name| !name.is_empty())
    };
    let created_label = move || {
        let Some(created) = record.get().and_then(|record| {
            record
                .get("createdAt")
                .and_then(Value::as_str)
                .map(String::from)
        }) else {
            return String::new();
        };
        let Ok(created) = chrono::DateTime::parse_from_rfc3339(&created) else {
            return String::new();
        };
        let created = created.with_timezone(&Utc);
        let now = Utc::now();
        if (now - created).num_seconds() < 30 {
            return String::from("now");
        }
        relative_distance(created, now, &GridTimezone::viewer())
    };
    view! {
        <CoreIndexShell>
            <div class="core-index-header">
                <div class="core-index-header-left">
                    {move || {
                        let untitled = named().is_none();
                        let label = named().unwrap_or_else(|| String::from("Untitled"));
                        let items = vec![
                            BreadcrumbItem::new("Workflows", "/workflows"),
                            BreadcrumbItem::current(&label),
                        ];
                        if untitled {
                            view! {
                                <Breadcrumb
                                    items=items
                                    class="core-index-breadcrumb core-index-breadcrumb-untitled"
                                />
                            }
                            .into_any()
                        } else {
                            view! { <Breadcrumb items=items class="core-index-breadcrumb" /> }
                                .into_any()
                        }
                    }}
                </div>
                <div
                    class="core-index-header-actions"
                    data-click-outside-id="page-action-container"
                >
                    <CoreIndexSidePanelButton />
                </div>
            </div>
            <div class="core-index-body">
                <div class="core-index-container">
                    <div class="core-index-identifier-bar">
                        <div class="core-index-identifier">
                            <div class="core-index-header-identifier">
                                <div class="core-index-header-text">
                                    <h3
                                        class="core-index-title"
                                        data-untitled=move || named().is_none().then_some("")
                                    >
                                        {move || named().unwrap_or_else(|| String::from("Untitled"))}
                                    </h3>
                                </div>
                            </div>
                        </div>
                        <div class="core-index-created-at">
                            <span class="core-index-created-at-label">
                                {move || {
                                    let label = created_label();
                                    if label.is_empty() {
                                        None
                                    } else {
                                        Some(format!("Created {label}"))
                                    }
                                }}
                            </span>
                        </div>
                    </div>
                </div>
            </div>
        </CoreIndexShell>
    }
}

#[component]
pub fn AgentShowPage() -> impl IntoView {
    let auth = expect_context::<AuthState>();
    let params = use_params_map();
    let navigate = use_navigate();
    let state = CoreShowState {
        loading: RwSignal::new(true),
        error: RwSignal::new(None),
        record: RwSignal::new(None),
    };

    Effect::new(move |_| {
        ensure_core_index_css();
    });

    let navigate_for_param = navigate.clone();
    Effect::new(move |_| {
        let agent_id = params
            .get()
            .get("id")
            .filter(|id| !id.is_empty())
            .unwrap_or_default();
        let Some(token) = auth.token.get() else {
            state.loading.set(true);
            return;
        };
        state.loading.set(true);
        state.error.set(None);
        state.record.set(None);
        if agent_id.is_empty() {
            navigate_for_param("/not-found", Default::default());
            return;
        }
        let loading = state.loading;
        let error = state.error;
        let record = state.record;
        spawn_scoped(async move {
            let result = query_graph_data(
                FIND_ONE_AGENT_QUERY,
                "FindOneAgent",
                Endpoint::Metadata,
                json!({ "id": agent_id }),
                &token,
            )
            .await;
            match result {
                Ok(data) => {
                    let found = agent_rows(&data, "findOneAgent").into_iter().next();
                    record.set(found);
                    error.set(None);
                }
                Err(message) => error.set(Some(message)),
            }
            loading.set(false);
        });
    });

    let failed_to_load = move || {
        !state.loading.get()
            && (state.record.get().is_none() || agent_error_is_not_found(state.error.get()))
    };

    Effect::new(move |_| {
        if failed_to_load() {
            navigate("/not-found", Default::default());
        }
    });

    view! {
        {move || {
            let title = state
                .record
                .get()
                .and_then(|agent| {
                    agent
                        .get("label")
                        .and_then(Value::as_str)
                        .map(String::from)
                        .filter(|label| !label.is_empty())
                })
                .unwrap_or_else(|| String::from("Untitled"));
            view! { <PageTitle title=title /> }
        }}
        <Show when=move || !state.loading.get() && state.record.get().is_none()>
            <div class="core-index-root" data-page-surface="main" />
        </Show>
        <Show
            when=move || state.loading.get() && state.record.get().is_none()
            fallback=move || {
                view! { <AgentFormContent record=state.record.read_only().into() /> }
            }
        >
            <CoreShowSkeleton />
        </Show>
    }
}

fn agent_error_is_not_found(error: Option<String>) -> bool {
    error
        .map(|error| error.contains("NOT_FOUND"))
        .unwrap_or(false)
}

#[component]
fn AgentFormContent(record: Signal<Option<Value>>) -> impl IntoView {
    let named = move || {
        record
            .get()
            .and_then(|agent| agent.get("label").and_then(Value::as_str).map(String::from))
            .filter(|label| !label.is_empty())
    };
    let created_label = move || {
        let Some(created) = record.get().and_then(|agent| {
            agent
                .get("createdAt")
                .and_then(Value::as_str)
                .map(String::from)
        }) else {
            return String::new();
        };
        let Ok(created) = chrono::DateTime::parse_from_rfc3339(&created) else {
            return String::new();
        };
        let created = created.with_timezone(&Utc);
        let now = Utc::now();
        if (now - created).num_seconds() < 30 {
            return String::from("now");
        }
        relative_distance(created, now, &GridTimezone::viewer())
    };
    view! {
        <CoreIndexShell>
            <div class="core-index-header">
                <div class="core-index-header-left">
                    {move || {
                        let untitled = named().is_none();
                        let label = named().unwrap_or_else(|| String::from("Untitled"));
                        let items = vec![
                            BreadcrumbItem::new("Agents", "/agents"),
                            BreadcrumbItem::current(&label),
                        ];
                        if untitled {
                            view! {
                                <Breadcrumb
                                    items=items
                                    class="core-index-breadcrumb core-index-breadcrumb-untitled"
                                />
                            }
                            .into_any()
                        } else {
                            view! { <Breadcrumb items=items class="core-index-breadcrumb" /> }
                                .into_any()
                        }
                    }}
                </div>
                <div
                    class="core-index-header-actions"
                    data-click-outside-id="page-action-container"
                >
                    <CoreIndexSidePanelButton />
                </div>
            </div>
            <div class="core-index-body">
                <div class="core-index-container">
                    <div class="core-index-identifier-bar">
                        <div class="core-index-identifier">
                            <AgentIndexIcon size=24 />
                            <div class="core-index-header-identifier">
                                <div class="core-index-header-text">
                                    <h3
                                        class="core-index-title"
                                        data-untitled=move || named().is_none().then_some("")
                                    >
                                        {move || named().unwrap_or_else(|| String::from("Untitled"))}
                                    </h3>
                                </div>
                            </div>
                        </div>
                        <div class="core-index-created-at">
                            <span class="core-index-created-at-label">
                                {move || {
                                    let label = created_label();
                                    if label.is_empty() {
                                        None
                                    } else {
                                        Some(format!("Created {label}"))
                                    }
                                }}
                            </span>
                        </div>
                    </div>
                </div>
            </div>
        </CoreIndexShell>
    }
}

const CREATE_ONE_AGENT_MUTATION: &str = r#"mutation CreateOneAgent($input: CreateAgentInput!) {
  createOneAgent(input: $input) {
    ...AgentFields
    __typename
  }
}

fragment AgentFields on Agent {
  id
  name
  label
  description
  icon
  avatarColor
  avatarShape
  prompt
  modelId
  responseFormat
  roleId
  isSystem
  isActive
  modelConfiguration
  triggers
  applicationId
  createdAt
  updatedAt
  __typename
}"#;

fn untitled_agent_suffix() -> String {
    browser_uuid()
        .unwrap_or_default()
        .split('-')
        .next()
        .unwrap_or_default()
        .to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn captured_workflows() -> Value {
        json!({
            "coreWorkflows": {
                "edges": [
                    {
                        "node": {
                            "id": "0f0e1d6a-2b3f-4f97-9c0e-6f2b4a4f2f10",
                            "name": "Send welcome email",
                            "statuses": ["ACTIVE"],
                            "workspaceWorkflowId": "0f0e1d6a-2b3f-4f97-9c0e-6f2b4a4f2f10",
                            "isSystem": false,
                            "visibility": "WORKSPACE_MEMBERS",
                            "canChangeVisibility": true,
                            "updatedAt": "2026-12-01T09:12:33.000Z",
                            "__typename": "CoreWorkflow"
                        },
                        "cursor": "0f0e1d6a-2b3f-4f97-9c0e-6f2b4a4f2f10",
                        "__typename": "CoreWorkflowEdge"
                    }
                ],
                "pageInfo": {
                    "endCursor": "0f0e1d6a-2b3f-4f97-9c0e-6f2b4a4f2f10",
                    "hasNextPage": false,
                    "__typename": "PageInfo"
                },
                "totalCount": 1,
                "runSummaries": [
                    {
                        "coreWorkflowId": "0f0e1d6a-2b3f-4f97-9c0e-6f2b4a4f2f10",
                        "runCountLast14Days": 3,
                        "isRunCountLowerBound": false,
                        "recentRuns": [],
                        "__typename": "CoreWorkflowRunSummary"
                    }
                ],
                "__typename": "CoreWorkflowConnection"
            }
        })
    }

    #[test]
    fn the_workflow_connection_projects_edges_and_page_state() {
        let data = captured_workflows();
        let rows = core_workflow_rows(&data);
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0]["name"], "Send welcome email");
        assert!(!core_workflow_has_next_page(&data));
    }

    #[test]
    fn an_empty_connection_and_a_missing_root_both_parse_as_no_rows() {
        let empty = json!({
            "coreWorkflows": {
                "edges": [],
                "pageInfo": { "endCursor": null, "hasNextPage": false },
                "totalCount": 0,
                "runSummaries": []
            }
        });
        assert!(core_workflow_rows(&empty).is_empty());
        assert!(!core_workflow_has_next_page(&empty));
        assert!(core_workflow_rows(&json!({})).is_empty());
        assert!(agent_rows(&json!({ "findManyAgents": [] }), "findManyAgents").is_empty());
        assert_eq!(
            agent_rows(&json!({ "findOneAgent": { "id": "a" } }), "findOneAgent").len(),
            1
        );
        assert!(agent_rows(&json!({ "findOneAgent": null }), "findOneAgent").is_empty());
        assert!(
            agent_rows(
                &json!({ "findOneAgent": { "__typename": "Agent", "id": null, "name": null } }),
                "findOneAgent"
            )
            .is_empty(),
            "a projection where every field is null is a missing record, not an unnamed one"
        );
        assert!(agent_rows(
            &json!({ "findOneAgent": { "__typename": "Agent", "id": null, "name": "Nudgy" } }),
            "findOneAgent"
        )
        .is_empty());
    }

    #[test]
    fn the_show_editor_renders_the_breadcrumb_and_the_identifier_bar() {
        let html = Owner::default().with(|| {
            crate::head::PageHead::new().provide();
            let record = RwSignal::new(Some(json!({
                "id": "0f0e1d6a-2b3f-4f97-9c0e-6f2b4a4f2f10",
                "name": "Send welcome email",
                "createdAt": "2026-12-01T09:12:33.000Z"
            })));
            Memo::new(move |_| {
                view! { <WorkflowShowEditor record=record.read_only().into() /> }
                    .into_view()
                    .to_html()
            })
            .get_untracked()
        });
        assert!(html.contains("core-index-identifier-bar"));
        assert!(html.contains(">Send welcome email<"));
        assert!(html.contains("href=\"/workflows\""));
        assert!(html.contains("Created "));
        assert!(!html.contains("data-untitled"));
    }

    #[test]
    fn the_index_filter_control_is_emitted_as_a_header_action_not_gated_by_state() {
        Owner::default().with(|| {
            crate::head::PageHead::new().provide();
            let actions = view! {
                <>
                    <CoreIndexFilterButton />
                    <CoreIndexSidePanelButton />
                </>
            }
            .into_view()
            .to_html();
            assert!(actions.contains("aria-label=\"Filter\""), "{actions}");
            assert!(actions.contains("core-index-button"), "{actions}");
        });
    }

    #[test]
    fn an_unnamed_workflow_renders_the_untitled_crumb_in_the_tertiary_colour() {
        let html = Owner::default().with(|| {
            crate::head::PageHead::new().provide();
            let record = RwSignal::new(Some(json!({
                "id": "0f0e1d6a-2b3f-4f97-9c0e-6f2b4a4f2f10",
                "name": "",
                "createdAt": "2026-12-01T09:12:33.000Z"
            })));
            Memo::new(move |_| {
                view! { <WorkflowShowEditor record=record.read_only().into() /> }
                    .into_view()
                    .to_html()
            })
            .get_untracked()
        });
        assert!(html.contains("core-index-breadcrumb-untitled"));
        assert!(html.contains("data-untitled=\"\""));
        assert_eq!(html.matches(">Untitled<").count(), 2);
    }

    #[test]
    fn the_agent_form_renders_the_avatar_token_and_the_created_label() {
        let html = Owner::default().with(|| {
            crate::head::PageHead::new().provide();
            let record = RwSignal::new(Some(json!({
                "id": "5c1a4f3e-9d2b-4a17-8f0e-1b6c2d9a4e73",
                "label": "Outbound assistant",
                "createdAt": "2026-12-01T09:12:33.000Z"
            })));
            Memo::new(move |_| {
                view! { <AgentFormContent record=record.read_only().into() /> }
                    .into_view()
                    .to_html()
            })
            .get_untracked()
        });
        assert!(html.contains("href=\"/agents\""), "{html}");
        assert!(html.contains(">Outbound assistant<"), "{html}");
        assert!(
            html.contains("class=\"core-index-assistant-avatar\""),
            "{html}"
        );
        assert!(html.contains("data-size=\"24\""), "{html}");
        assert!(html.contains("Created "), "{html}");
        assert!(!html.contains("data-untitled"), "{html}");
    }

    #[test]
    fn an_unnamed_agent_renders_the_untitled_label_after_the_avatar() {
        let html = Owner::default().with(|| {
            crate::head::PageHead::new().provide();
            let record = RwSignal::new(Some(json!({
                "id": "5c1a4f3e-9d2b-4a17-8f0e-1b6c2d9a4e73",
                "label": "",
                "createdAt": "2026-12-01T09:12:33.000Z"
            })));
            Memo::new(move |_| {
                view! { <AgentFormContent record=record.read_only().into() /> }
                    .into_view()
                    .to_html()
            })
            .get_untracked()
        });
        assert!(html.contains("core-index-breadcrumb-untitled"), "{html}");
        assert_eq!(html.matches(">Untitled<").count(), 2, "{html}");
        let avatar = html
            .find("core-index-assistant-avatar")
            .expect("avatar before the title");
        let title = html
            .find("core-index-title")
            .expect("title after the avatar");
        assert!(avatar < title, "{html}");
    }

    fn rule_block(selector: &str) -> String {
        let start = CORE_INDEX_CSS
            .find(selector)
            .unwrap_or_else(|| panic!("missing rule {selector}"));
        let end = CORE_INDEX_CSS[start..]
            .find('}')
            .map(|offset| start + offset)
            .unwrap_or_else(|| panic!("unterminated rule {selector}"));
        CORE_INDEX_CSS[start..end].to_string()
    }

    #[test]
    fn the_identifier_bar_keeps_the_reference_height_and_grid() {
        let bar = rule_block(".core-index-identifier-bar {");
        assert!(bar.contains("grid-template-columns: minmax(0, 1fr) auto"));
        assert!(bar.contains("height: var(--t-spacing-10)"));
        assert!(bar.contains("padding: 0 var(--t-spacing-3)"));
        assert!(bar.contains("box-shadow: inset 0 -1px 0 var(--t-border-color-light)"));
    }

    #[test]
    fn the_record_title_keeps_the_reference_typography_and_resting_box() {
        let title = rule_block(".core-index-title {");
        assert!(title.contains("font-size: var(--t-font-size-lg)"));
        assert!(title.contains("font-weight: var(--t-font-weight-semi-bold)"));
        assert!(title.contains("height: var(--t-spacing-6)"));
        assert!(title.contains("padding: 0 5px"));
        assert!(title.contains("border-radius: var(--t-border-radius-md)"));
        assert!(rule_block(".core-index-title[data-untitled] {")
            .contains("color: var(--t-font-color-tertiary)"));
    }

    #[test]
    fn the_header_breadcrumb_overrides_the_global_styles_for_the_card_header() {
        let crumb = rule_block(".core-index-header .t-breadcrumb {");
        assert!(crumb.contains("block-size: var(--t-spacing-8)"));
        assert!(crumb.contains("font-size: var(--t-font-size-md)"));
        assert!(crumb.contains("margin-block: 0"));
        assert!(rule_block(".core-index-header .t-breadcrumb-list {")
            .contains("gap: var(--t-spacing-1)"));
        assert!(rule_block(".core-index-header .t-breadcrumb-separator {")
            .contains("flex: 0 0 var(--t-spacing-2)"));
        assert!(rule_block(".core-index-header .t-breadcrumb-separator {").contains("order: -1"));
    }

    #[test]
    fn the_accent_button_keeps_the_measured_label_colour_and_border() {
        let accent =
            rule_block(".core-index-button[data-variant=\"solid\"][data-color=\"accent\"] {");
        assert!(accent.contains("--tw-button-background: var(--t-color-blue)"));
        assert!(accent.contains("--tw-button-border: var(--t-background-transparent-light)"));
        assert!(accent.contains("--tw-button-color: color(display-p3 1 1 1)"));
    }

    #[test]
    fn the_assistant_avatar_sizes_come_from_the_icon_tokens() {
        let base = rule_block(".core-index-assistant-avatar {");
        assert!(base.contains("height: calc(var(--t-icon-size-md) * 1px)"));
        let large = rule_block(".core-index-assistant-avatar[data-size=\"24\"] {");
        assert!(large.contains("height: calc(var(--t-icon-size-xl) * 1px)"));
        assert!(large.contains("width: calc(var(--t-icon-size-xl) * 1px)"));
    }

    fn reference_document(operation: &str) -> Value {
        let captured: Value = serde_json::from_str(include_str!(
            "../../../../parity/frontend/reference-graphql-documents.json"
        ))
        .expect("captured reference documents");
        captured
            .get(operation)
            .unwrap_or_else(|| panic!("reference never issued {operation}"))
            .clone()
    }

    #[test]
    fn the_wire_documents_match_the_operations_captured_from_the_reference() {
        for (operation, mine) in [
            ("GetCoreWorkflows", CORE_WORKFLOWS_QUERY),
            ("GetCoreWorkflow", CORE_WORKFLOW_QUERY),
            ("GetCoreWorkflowVersions", CORE_WORKFLOW_VERSIONS_QUERY),
            (
                "GetCoreWorkflowRunInsights",
                CORE_WORKFLOW_RUN_INSIGHTS_QUERY,
            ),
            ("FindManyAgents", FIND_MANY_AGENTS_QUERY),
            ("FindOneAgent", FIND_ONE_AGENT_QUERY),
        ] {
            let document = reference_document(operation);
            let theirs = document["query"].as_str().unwrap_or("");
            assert_eq!(mine.trim(), theirs.trim(), "{operation} document drift");
        }
    }

    #[test]
    fn the_workflows_list_sends_the_captured_reference_arguments() {
        let variables = reference_document("GetCoreWorkflows")["variables"].clone();
        let mine: Value = serde_json::from_str(CORE_WORKFLOWS_VARIABLES).expect("list variables");
        assert_eq!(mine, variables);
    }

    #[test]
    fn the_card_region_fills_the_shell_so_the_reference_centres_the_empty_state() {
        let root = rule_block(".core-index-root {");
        assert!(root.contains("height: 100%"), "{root}");
        assert!(root.contains("min-height: 0"), "{root}");
        let table = rule_block(".core-index-table {");
        assert!(table.contains("height: 100%"), "{table}");
    }
}
