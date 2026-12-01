use front_core::metadata_store::RecordViewMetadata;
use front_core::projection::FieldMetadata;
use front_core::projection::ObjectMetadata;
use front_ui::icons::Icon;
use front_ui::icons::IconPlus;
use front_ui::icons::IconSettings;
use front_ui::tokens::Scheme;
use leptos::prelude::*;
use serde_json::Value;

use crate::record_filters::FilterOperator;
use crate::record_filters::FilterRule;

pub const SOFT_DELETE_FILTER_FIELD_NAME: &str = "deletedAt";
const WORKFLOW_RUN_OBJECT_NAME: &str = "workflowRun";

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum EmptyStateAction {
    AddRecord,
    GoToSettings,
    RemoveDeletedFilter,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum PlaceholderType {
    NoRecord,
    NoMatchRecord,
    NoDeletedRecord,
    NoWidgets,
    ErrorIndex,
}

impl PlaceholderType {
    pub fn slug(self) -> &'static str {
        match self {
            Self::NoRecord => "no_record",
            Self::NoMatchRecord => "no_match_record",
            Self::NoDeletedRecord => "no_deleted_record",
            Self::NoWidgets => "no_widgets",
            Self::ErrorIndex => "error_index",
        }
    }
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct EmptyStateButton {
    pub action: EmptyStateAction,
    pub label: String,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct GridEmptyState {
    pub title: String,
    pub subtitle: String,
    pub placeholder: PlaceholderType,
    pub button: Option<EmptyStateButton>,
}

#[derive(Clone, Debug)]
pub struct GridEmptyStateInput {
    pub load_failed: bool,
    pub can_create: bool,
    pub can_add_record: bool,
    pub is_remote: bool,
    pub is_soft_delete_active: bool,
    pub total_count: i64,
    pub object_name_singular: String,
    pub label_singular: String,
    pub label_plural: String,
}

pub fn resolve_grid_empty_state(input: &GridEmptyStateInput) -> GridEmptyState {
    if input.load_failed {
        return GridEmptyState {
            title: String::from("Something went wrong"),
            subtitle: format!(
                "We could not load your {}. Please try again later.",
                input.label_plural
            ),
            placeholder: PlaceholderType::ErrorIndex,
            button: None,
        };
    }
    if !input.can_create {
        return GridEmptyState {
            title: String::from("No records found"),
            subtitle: String::from("You are not allowed to create records for this object"),
            placeholder: PlaceholderType::NoRecord,
            button: None,
        };
    }
    if input.is_remote {
        return GridEmptyState {
            title: String::from("No Data Available for Remote Table"),
            subtitle: String::from("If this is unexpected, please verify your settings."),
            placeholder: PlaceholderType::NoRecord,
            button: Some(EmptyStateButton {
                action: EmptyStateAction::GoToSettings,
                label: String::from("Go to Settings"),
            }),
        };
    }
    if input.is_soft_delete_active {
        return GridEmptyState {
            title: format!("No Deleted {} found", input.label_singular),
            subtitle: String::from("No deleted records matching the filter criteria were found."),
            placeholder: PlaceholderType::NoDeletedRecord,
            button: Some(EmptyStateButton {
                action: EmptyStateAction::RemoveDeletedFilter,
                label: String::from("Remove Deleted filter"),
            }),
        };
    }
    if input.total_count == 0 {
        let (title, subtitle) = if input.object_name_singular == WORKFLOW_RUN_OBJECT_NAME {
            (
                String::from("No workflow runs yet"),
                String::from("Run a workflow and return here to view its executions"),
            )
        } else {
            (
                format!("Add your first {}", input.label_singular),
                format!(
                    "Use our API or add your first {} manually",
                    input.label_singular
                ),
            )
        };
        return GridEmptyState {
            title,
            subtitle,
            placeholder: PlaceholderType::NoRecord,
            button: add_record_button(input),
        };
    }
    GridEmptyState {
        title: format!("No {} found", input.label_singular),
        subtitle: String::from("No records matching the filter criteria were found."),
        placeholder: PlaceholderType::NoMatchRecord,
        button: add_record_button(input),
    }
}

fn add_record_button(input: &GridEmptyStateInput) -> Option<EmptyStateButton> {
    input.can_add_record.then(|| EmptyStateButton {
        action: EmptyStateAction::AddRecord,
        label: format!("Add a {}", input.label_singular),
    })
}

pub fn object_soft_delete_field(object: &ObjectMetadata) -> Option<&FieldMetadata> {
    object
        .fields_list
        .iter()
        .find(|field| field.name == SOFT_DELETE_FILTER_FIELD_NAME)
}

fn soft_delete_operand_matches(operand: &str, value: &Value) -> bool {
    match operand {
        "IS_NOT_EMPTY" => true,
        "IS" => !is_empty_operand(value),
        _ => false,
    }
}

fn is_empty_operand(value: &Value) -> bool {
    match value {
        Value::Null => true,
        Value::String(value) => value.trim().is_empty(),
        Value::Array(values) => values.is_empty(),
        Value::Object(values) => values.is_empty(),
        _ => false,
    }
}

pub fn view_has_soft_delete_filter(
    object: &ObjectMetadata,
    metadata: &RecordViewMetadata,
    view_id: Option<&str>,
) -> bool {
    let Some(view_id) = view_id else {
        return false;
    };
    let Some(field) = object_soft_delete_field(object) else {
        return false;
    };
    metadata.filters_for_view(view_id).iter().any(|filter| {
        filter.field_metadata_id == field.id
            && filter.relation_target_field_metadata_id.is_none()
            && soft_delete_operand_matches(&filter.operand, &filter.value)
    })
}

pub fn is_soft_delete_rule(object: &ObjectMetadata, rule: &FilterRule) -> bool {
    let deleted_at_id = object_soft_delete_field(object).map(|field| field.id.clone());
    let references_deleted_at = rule.field == SOFT_DELETE_FILTER_FIELD_NAME
        || deleted_at_id.as_deref().is_some_and(|id| rule.field == id);
    references_deleted_at
        && (rule.operator == FilterOperator::IsNotEmpty
            || (rule.operator == FilterOperator::Eq && !rule.value.trim().is_empty()))
}

pub fn rules_have_soft_delete_filter(object: &ObjectMetadata, rules: &[FilterRule]) -> bool {
    rules.iter().any(|rule| is_soft_delete_rule(object, rule))
}

fn background_url(slug: &str, scheme: Scheme) -> String {
    match scheme {
        Scheme::Dark => format!("/images/placeholders/dark-background/{slug}_bg.png"),
        Scheme::Light => format!("/images/placeholders/background/{slug}_bg.png"),
    }
}

fn moving_url(slug: &str, scheme: Scheme) -> String {
    match scheme {
        Scheme::Dark => format!("/images/placeholders/dark-moving-image/{slug}.png"),
        Scheme::Light => format!("/images/placeholders/moving-image/{slug}.png"),
    }
}

#[component]
pub fn AnimatedPlaceholder(placeholder: PlaceholderType) -> impl IntoView {
    let slug = placeholder.slug();
    let theme = expect_context::<RwSignal<Scheme>>();
    let background = move || background_url(slug, theme.get());
    let moving = move || moving_url(slug, theme.get());
    let moving_image_ref = NodeRef::<leptos::html::Img>::new();

    let render = view! {
        <div class="record-grid-empty-placeholder">
            <img class="record-grid-empty-placeholder-bg" src=background alt="" />
            <img
                class="record-grid-empty-placeholder-moving"
                src=moving
                alt=""
                node_ref=moving_image_ref
            />
        </div>
    };

    #[cfg(target_arch = "wasm32")]
    bind_placeholder_parallax(moving_image_ref);

    render
}

#[cfg(target_arch = "wasm32")]
pub(crate) fn bind_dom_listener(
    target: &web_sys::EventTarget,
    event_name: &'static str,
    callback: Box<dyn FnMut(web_sys::Event)>,
) {
    use wasm_bindgen::JsCast;

    let callback = wasm_bindgen::closure::Closure::wrap(callback).into_js_value();
    let _ = target.add_event_listener_with_callback(event_name, callback.unchecked_ref());
    let callback = send_wrapper::SendWrapper::new(callback);
    let target = target.clone();
    on_cleanup(move || {
        let _ = target.remove_event_listener_with_callback(event_name, callback.unchecked_ref());
    });
}

#[cfg(target_arch = "wasm32")]
const PARALLAX_OFFSET_IN_PX: f64 = 2.0;

#[cfg(target_arch = "wasm32")]
fn bind_placeholder_parallax(moving_image_ref: NodeRef<leptos::html::Img>) {
    use wasm_bindgen::JsCast;

    moving_image_ref.on_load(move |moving_image| {
        let image = moving_image.clone();
        let set_parallax = move |offset_x: f64, offset_y: f64| {
            let _ = web_sys::HtmlElement::style(&image)
                .set_property("--parallax-x", &format!("{offset_x}px"));
            let _ = web_sys::HtmlElement::style(&image)
                .set_property("--parallax-y", &format!("{offset_y}px"));
        };

        let make_move_handler = || {
            let set_parallax = set_parallax.clone();
            Box::new(move |event: web_sys::Event| {
                let (client_x, client_y) = {
                    if let Some(mouse) = event.dyn_ref::<web_sys::MouseEvent>() {
                        (mouse.client_x() as f64, mouse.client_y() as f64)
                    } else if let Some(touch) = event.dyn_ref::<web_sys::TouchEvent>() {
                        let Some(first) = touch.touches().item(0) else {
                            return;
                        };
                        (first.client_x() as f64, first.client_y() as f64)
                    } else {
                        return;
                    }
                };
                let Some(window) = web_sys::window() else {
                    return;
                };
                let Some(inner_width) = window.inner_width().ok().and_then(|v| v.as_f64()) else {
                    return;
                };
                let Some(inner_height) = window.inner_height().ok().and_then(|v| v.as_f64()) else {
                    return;
                };
                set_parallax(
                    (client_x / inner_width) * 2.0 * 2.0 - PARALLAX_OFFSET_IN_PX,
                    (client_y / inner_height) * 2.0 * 2.0 - PARALLAX_OFFSET_IN_PX,
                );
            }) as Box<dyn FnMut(web_sys::Event)>
        };
        let make_leave_handler = || {
            let set_parallax = set_parallax.clone();
            Box::new(move |_: web_sys::Event| {
                set_parallax(0.0, 0.0);
            }) as Box<dyn FnMut(web_sys::Event)>
        };

        if let Some(window) = web_sys::window() {
            bind_dom_listener(&window, "mousemove", make_move_handler());
            bind_dom_listener(&window, "touchmove", make_move_handler());
        }
        if let Some(document) = web_sys::window().and_then(|window| window.document()) {
            let target = document.unchecked_ref::<web_sys::EventTarget>();
            bind_dom_listener(target, "mouseleave", make_leave_handler());
        }
    });
}

#[derive(Clone, Copy)]
pub struct GridEmptyStateActions {
    pub add_record: Callback<()>,
    pub go_to_settings: Callback<()>,
    pub remove_deleted_filter: Callback<()>,
}

#[component]
pub fn GridEmptyStateView(state: GridEmptyState, actions: GridEmptyStateActions) -> impl IntoView {
    let title = state.title;
    let subtitle = state.subtitle;
    let placeholder = state.placeholder;
    let root_ref = NodeRef::<leptos::html::Div>::new();
    let button = state.button.map(|button| {
        let action = button.action;
        let label = button.label;
        let icon = match action {
            EmptyStateAction::AddRecord => view! { <IconPlus size=24 /> }.into_any(),
            EmptyStateAction::GoToSettings => view! { <IconSettings size=24 /> }.into_any(),
            EmptyStateAction::RemoveDeletedFilter => {
                view! { <Icon name="filter-off" size=24 /> }.into_any()
            }
        };
        view! {
            <button
                class="t-button record-grid-empty-action"
                type="button"
                tabindex="0"
                data-variant="outline"
                data-color="neutral"
                data-size="md"
                on:click=move |_| match action {
                    EmptyStateAction::AddRecord => actions.add_record.run(()),
                    EmptyStateAction::GoToSettings => actions.go_to_settings.run(()),
                    EmptyStateAction::RemoveDeletedFilter => actions.remove_deleted_filter.run(()),
                }
            >
                <span class="t-button-content">
                    <span class="t-button-icon" aria-hidden="true">
                        {icon}
                    </span>
                    <span class="t-button-label">{label}</span>
                </span>
            </button>
        }
    });

    let render = view! {
        <div class="record-grid-empty" data-animation="empty-state" data-empty-state="" node_ref=root_ref>
            <AnimatedPlaceholder placeholder=placeholder />
            <div class="record-grid-empty-content">
                <div class="record-grid-empty-title">{title}</div>
                <div class="record-grid-empty-description">{subtitle}</div>
            </div>
            {button}
        </div>
    };

    #[cfg(target_arch = "wasm32")]
    bind_empty_state_width(root_ref);

    render
}

#[cfg(target_arch = "wasm32")]
fn apply_empty_state_width(root: &web_sys::HtmlDivElement) {
    let width = root
        .parent_element()
        .map(|parent| parent.client_width())
        .filter(|width| *width > 0)
        .unwrap_or_else(|| root.client_width());
    if width <= 0 {
        return;
    }
    let value = width.to_string();
    let _ = root.set_attribute("width", &value);
    let _ = web_sys::HtmlElement::style(root).set_property("width", &format!("{value}px"));
}

#[cfg(target_arch = "wasm32")]
fn bind_empty_state_width(root_ref: NodeRef<leptos::html::Div>) {
    root_ref.on_load(move |root| {
        apply_empty_state_width(&root);
        if let Some(window) = web_sys::window() {
            bind_dom_listener(
                &window,
                "resize",
                Box::new(move |_: web_sys::Event| {
                    apply_empty_state_width(&root);
                }),
            );
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use front_core::metadata_store::RecordViewFilter;
    use serde_json::json;

    fn input() -> GridEmptyStateInput {
        GridEmptyStateInput {
            load_failed: false,
            can_create: true,
            can_add_record: true,
            is_remote: false,
            is_soft_delete_active: false,
            total_count: 0,
            object_name_singular: String::from("person"),
            label_singular: String::from("Person"),
            label_plural: String::from("People"),
        }
    }

    #[test]
    fn load_failure_wins_over_every_other_state() {
        let mut value = input();
        value.load_failed = true;
        value.can_create = false;
        value.is_remote = true;
        let state = resolve_grid_empty_state(&value);
        assert_eq!(state.title, "Something went wrong");
        assert_eq!(
            state.subtitle,
            "We could not load your People. Please try again later."
        );
        assert_eq!(state.button, None);
    }

    #[test]
    fn permission_denied_keeps_plain_title_and_has_no_action() {
        let mut value = input();
        value.can_create = false;
        let state = resolve_grid_empty_state(&value);
        assert_eq!(state.title, "No records found");
        assert_eq!(
            state.subtitle,
            "You are not allowed to create records for this object"
        );
        assert_eq!(state.button, None);
    }

    #[test]
    fn remote_table_offers_go_to_settings() {
        let mut value = input();
        value.is_remote = true;
        let state = resolve_grid_empty_state(&value);
        assert_eq!(state.title, "No Data Available for Remote Table");
        assert_eq!(
            state.subtitle,
            "If this is unexpected, please verify your settings."
        );
        let button = state.button.expect("settings button");
        assert_eq!(button.action, EmptyStateAction::GoToSettings);
        assert_eq!(button.label, "Go to Settings");
    }

    #[test]
    fn deleted_view_offers_remove_filter() {
        let mut value = input();
        value.is_soft_delete_active = true;
        let state = resolve_grid_empty_state(&value);
        assert_eq!(state.title, "No Deleted Person found");
        assert_eq!(
            state.subtitle,
            "No deleted records matching the filter criteria were found."
        );
        let button = state.button.expect("remove button");
        assert_eq!(button.action, EmptyStateAction::RemoveDeletedFilter);
        assert_eq!(button.label, "Remove Deleted filter");
    }

    #[test]
    fn plain_empty_prompts_first_record_but_hides_action_without_create_right() {
        let state = resolve_grid_empty_state(&input());
        assert_eq!(state.title, "Add your first Person");
        assert_eq!(
            state.subtitle,
            "Use our API or add your first Person manually"
        );
        assert_eq!(
            state.button.as_ref().map(|button| button.action),
            Some(EmptyStateAction::AddRecord)
        );

        let mut restricted = input();
        restricted.can_add_record = false;
        let state = resolve_grid_empty_state(&restricted);
        assert_eq!(state.button, None);
    }

    #[test]
    fn workflow_run_plain_empty_uses_dedicated_copy() {
        let mut value = input();
        value.object_name_singular = String::from("workflowRun");
        value.label_singular = String::from("Workflow run");
        let state = resolve_grid_empty_state(&value);
        assert_eq!(state.title, "No workflow runs yet");
        assert_eq!(
            state.subtitle,
            "Run a workflow and return here to view its executions"
        );
    }

    #[test]
    fn workflow_object_keeps_the_generic_first_record_copy() {
        let mut value = input();
        value.object_name_singular = String::from("workflow");
        value.label_singular = String::from("Workflow");
        let state = resolve_grid_empty_state(&value);
        assert_eq!(state.title, "Add your first Workflow");
        assert_eq!(
            state.subtitle,
            "Use our API or add your first Workflow manually"
        );
    }

    #[test]
    fn an_object_with_records_switches_to_no_match_copy() {
        let mut value = input();
        value.total_count = 7;
        let state = resolve_grid_empty_state(&value);
        assert_eq!(state.title, "No Person found");
        assert_eq!(
            state.subtitle,
            "No records matching the filter criteria were found."
        );
    }

    #[test]
    fn a_filter_over_an_empty_object_still_prompts_the_first_record() {
        let mut value = input();
        value.total_count = 0;
        let state = resolve_grid_empty_state(&value);
        assert_eq!(state.title, "Add your first Person");
        assert_eq!(
            state.subtitle,
            "Use our API or add your first Person manually"
        );
    }

    fn person_object() -> ObjectMetadata {
        serde_json::from_value(json!({
            "id": "person-object",
            "nameSingular": "person",
            "namePlural": "people",
            "fieldsList": [
                {"id": "name-id", "name": "name", "label": "Name", "type": "FULL_NAME", "isActive": true},
                {"id": "deleted-id", "name": "deletedAt", "label": "Deleted at", "type": "DATE_TIME", "isActive": true}
            ]
        }))
        .unwrap()
    }

    #[test]
    fn view_soft_delete_filter_is_detected_by_is_not_empty_and_negative_is() {
        let object = person_object();
        let metadata = RecordViewMetadata {
            view_filters: vec![RecordViewFilter {
                id: "filter-1".to_string(),
                field_metadata_id: "deleted-id".to_string(),
                operand: "IS_NOT_EMPTY".to_string(),
                value: json!(null),
                view_id: "deleted-view".to_string(),
                ..Default::default()
            }],
            ..Default::default()
        };
        assert!(view_has_soft_delete_filter(
            &object,
            &metadata,
            Some("deleted-view")
        ));

        let empty_is = RecordViewMetadata {
            view_filters: vec![RecordViewFilter {
                id: "filter-2".to_string(),
                field_metadata_id: "deleted-id".to_string(),
                operand: "IS".to_string(),
                value: json!(""),
                view_id: "other-view".to_string(),
                ..Default::default()
            }],
            ..Default::default()
        };
        assert!(!view_has_soft_delete_filter(
            &object,
            &empty_is,
            Some("other-view")
        ));
        assert!(!view_has_soft_delete_filter(&object, &metadata, None));
    }

    #[test]
    fn ad_hoc_rules_detect_deleted_at_only_for_matching_operators() {
        let object = person_object();
        let is_not_empty = [FilterRule {
            field: "deletedAt".to_string(),
            operator: FilterOperator::IsNotEmpty,
            value: String::new(),
        }];
        assert!(rules_have_soft_delete_filter(&object, &is_not_empty));

        let blank_eq = [FilterRule {
            field: "deletedAt".to_string(),
            operator: FilterOperator::Eq,
            value: "   ".to_string(),
        }];
        assert!(!rules_have_soft_delete_filter(&object, &blank_eq));

        let other_field = [FilterRule {
            field: "name".to_string(),
            operator: FilterOperator::IsNotEmpty,
            value: String::new(),
        }];
        assert!(!rules_have_soft_delete_filter(&object, &other_field));
    }

    fn render_empty_state(input: &GridEmptyStateInput, scheme: Scheme) -> String {
        let owner = Owner::default();
        owner.with(|| {
            provide_context(RwSignal::new(scheme));
            let state = resolve_grid_empty_state(input);
            let actions = GridEmptyStateActions {
                add_record: Callback::new(|_: ()| {}),
                go_to_settings: Callback::new(|_: ()| {}),
                remove_deleted_filter: Callback::new(|_: ()| {}),
            };
            Memo::new(move |_| {
                let state = state.clone();
                view! { <GridEmptyStateView state=state actions=actions /> }
                    .into_view()
                    .to_html()
            })
            .get_untracked()
        })
    }

    #[test]
    fn the_plain_empty_state_renders_the_reference_structure() {
        let html = render_empty_state(&input(), Scheme::Light);
        let nodes = crate::rendered_dom::rendered_nodes(&html);
        let root = nodes
            .iter()
            .find(|node| node.has_class("record-grid-empty"))
            .expect("rendered empty state root");
        assert_eq!(root.tag, "div");
        assert_eq!(root.attribute("data-animation"), Some("empty-state"));
        assert!(root.attributes.contains_key("data-empty-state"));
        assert_eq!(
            nodes
                .iter()
                .filter(|node| node.has_class("record-grid-empty-placeholder-bg"))
                .count(),
            1
        );
        assert_eq!(
            nodes
                .iter()
                .filter(|node| node.has_class("record-grid-empty-placeholder-moving"))
                .count(),
            1
        );
        assert!(html.contains("Add your first Person"));
        assert!(html.contains("Use our API or add your first Person manually"));
        let button = nodes
            .iter()
            .find(|node| node.has_class("record-grid-empty-action"))
            .expect("rendered action button");
        assert_eq!(button.tag, "button");
        assert_eq!(button.attribute("data-variant"), Some("outline"));
        assert_eq!(button.attribute("tabindex"), Some("0"));
        assert!(html.contains("Add a Person"));
        assert_eq!(
            nodes
                .iter()
                .filter(|node| node.has_class("t-button-content"))
                .count(),
            1
        );
        let icon = nodes
            .iter()
            .find(|node| node.has_class("t-button-icon"))
            .expect("rendered button icon");
        assert_eq!(icon.attribute("aria-hidden"), Some("true"));
        let svg = nodes
            .iter()
            .find(|node| node.tag == "svg")
            .expect("rendered icon svg");
        assert_eq!(svg.attribute("width"), Some("24"));
        assert_eq!(svg.attribute("height"), Some("24"));
        let label = nodes
            .iter()
            .find(|node| node.has_class("t-button-label"))
            .expect("rendered button label");
        assert_eq!(label.tag, "span");
    }

    #[test]
    fn the_placeholder_swaps_both_images_with_the_active_scheme() {
        let light = render_empty_state(&input(), Scheme::Light);
        assert!(light.contains("/images/placeholders/background/no_record_bg.png"));
        assert!(light.contains("/images/placeholders/moving-image/no_record.png"));
        assert!(!light.contains("dark-background"));

        let dark = render_empty_state(&input(), Scheme::Dark);
        assert!(dark.contains("/images/placeholders/dark-background/no_record_bg.png"));
        assert!(dark.contains("/images/placeholders/dark-moving-image/no_record.png"));
    }

    #[test]
    fn every_placeholder_url_has_a_bundled_asset_under_the_images_mount() {
        let manifest = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
        let index = std::fs::read_to_string(manifest.join("index.html")).expect("index.html");
        assert!(
            index.contains(r#"<link data-trunk rel="copy-dir" href="assets/images" />"#),
            "the /images mount is not bundled by trunk"
        );
        let assets = manifest.join("assets");
        for placeholder in [
            PlaceholderType::NoRecord,
            PlaceholderType::NoMatchRecord,
            PlaceholderType::NoDeletedRecord,
            PlaceholderType::NoWidgets,
            PlaceholderType::ErrorIndex,
        ] {
            let slug = placeholder.slug();
            for scheme in [Scheme::Light, Scheme::Dark] {
                for url in [background_url(slug, scheme), moving_url(slug, scheme)] {
                    let file = assets.join(url.trim_start_matches('/'));
                    assert!(file.is_file(), "no bundled asset answers {url}");
                }
            }
        }
    }

    #[test]
    fn a_filtered_empty_state_keeps_the_no_match_placeholder() {
        let mut filtered = input();
        filtered.total_count = 5;
        let html = render_empty_state(&filtered, Scheme::Light);
        assert!(html.contains("No Person found"));
        assert!(html.contains("/images/placeholders/background/no_match_record_bg.png"));
    }
}
