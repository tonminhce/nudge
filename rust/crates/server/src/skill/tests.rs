use chrono::TimeZone;
use chrono::Utc;
use serde_json::json;
use serde_json::Map;
use serde_json::Value;
use sqlx::PgPool;
use uuid::Uuid;

use crate::metadata::api::service::resolve_applications;

use super::entity::SkillRow;
use super::errors;
use super::inputs;
use super::overrides;
use super::service;
use super::validators;

fn row(overrides: Option<Value>, application_universal_identifier: Uuid) -> SkillRow {
    SkillRow {
        id: Uuid::new_v4(),
        universal_identifier: Uuid::new_v4(),
        application_id: Uuid::new_v4(),
        workspace_id: Uuid::new_v4(),
        name: "deep-diver".to_string(),
        label: "Deep Diver".to_string(),
        icon: None,
        description: None,
        content: "body".to_string(),
        is_active: true,
        is_system: false,
        overrides,
        created_at: Utc.with_ymd_and_hms(2026, 1, 2, 3, 4, 5).unwrap(),
        updated_at: Utc.with_ymd_and_hms(2026, 1, 2, 3, 4, 5).unwrap(),
        application_universal_identifier: Some(application_universal_identifier),
    }
}

fn map(json: &str) -> Map<String, Value> {
    serde_json::from_str::<Value>(json)
        .expect("json object")
        .as_object()
        .expect("object")
        .clone()
}

#[test]
fn the_sanitiser_turns_every_whitespace_run_into_one_space() {
    assert_eq!(
        inputs::collapse_whitespace("  Deep\u{a0} Diver  "),
        "Deep Diver"
    );
    assert_eq!(inputs::collapse_whitespace("a\n\t b"), "a b");
    assert_eq!(inputs::collapse_whitespace("keep  inner"), "keep inner");
}

#[test]
fn create_input_collapses_labels_but_only_trims_markdown_content() {
    let parsed = inputs::parse_create(&map(
        r#"{"name":"  Deep   Diver ","label":" L1  ","content":"  # head\n\n  body  "}"#,
    ))
    .expect("create input");

    assert_eq!(parsed.id, None);
    assert_eq!(parsed.name, "Deep Diver");
    assert_eq!(parsed.label, "L1");
    assert_eq!(parsed.icon, None);
    assert_eq!(parsed.content, "# head\n\n  body");
}

#[test]
fn create_input_reports_a_missing_or_null_required_field() {
    let missing =
        inputs::parse_create(&map(r#"{"name":"n","content":"c"}"#)).expect_err("label is required");

    assert!(missing.message.contains("CreateSkillInput.label"));

    let nulled = inputs::parse_create(&map(r#"{"name":"n","label":null,"content":"c"}"#))
        .expect_err("null is not a string");

    assert_eq!(
        nulled.message,
        "Expected value of type \"String!\", found null."
    );
}

#[test]
fn update_input_keeps_explicit_nulls_and_only_carries_declared_fields() {
    let id = Uuid::new_v4();
    let parsed = inputs::parse_update(&map(&format!(
        r#"{{"id":"{id}","label":null,"icon":"Icon","isActive":false,"name":"renamed","unknown":"x"}}"#
    )))
    .expect("update input");

    assert_eq!(parsed.id, id);
    assert_eq!(parsed.name.as_deref(), Some("renamed"));
    assert_eq!(parsed.editable.get("label"), Some(&Value::Null));
    assert_eq!(parsed.editable.get("icon"), Some(&json!("Icon")));
    assert_eq!(parsed.editable.get("isActive"), Some(&json!(false)));
    assert!(!parsed.editable.contains_key("content"));
    assert!(!parsed.editable.contains_key("unknown"));
}

#[test]
fn update_input_requires_the_id() {
    let error = inputs::parse_update(&map(r#"{"label":"x"}"#)).expect_err("id is required");

    assert!(error.message.contains("UpdateSkillInput.id"));
}

#[test]
fn a_legacy_override_map_is_detected_by_its_entry_property_names() {
    assert!(overrides::is_legacy_non_authored(&json!({ "label": "x" })));
    assert!(overrides::is_legacy_non_authored(
        &json!({ "translations": {} })
    ));
    assert!(!overrides::is_legacy_non_authored(
        &json!({ "0a9": { "label": "x" } })
    ));
}

#[test]
fn a_legacy_override_map_is_wrapped_under_the_workspace_custom_application() {
    let wrapped = overrides::normalize_authored(Some(&json!({ "label": "x" })), "custom");

    assert_eq!(
        wrapped.keys().map(String::as_str).collect::<Vec<&str>>(),
        vec!["custom"]
    );

    let authored = overrides::normalize_authored(Some(&json!({ "other": {} })), "custom");

    assert_eq!(
        authored.keys().map(String::as_str).collect::<Vec<&str>>(),
        vec!["other"]
    );
}

#[test]
fn the_author_order_places_the_workspace_custom_application_first() {
    assert_eq!(
        overrides::author_order("custom", Some("owner")),
        vec!["custom", "owner"]
    );
    assert_eq!(
        overrides::author_order("custom", Some("custom")),
        vec!["custom"]
    );
}

#[test]
fn an_authored_read_prefers_the_workspace_custom_application_over_the_owner() {
    let authored = map(r#"{"custom":{"label":"mine"},"owner":{"label":"theirs"}}"#);

    assert_eq!(
        overrides::read_authored(&authored, "custom", Some("owner"), "label"),
        Some(json!("mine"))
    );
    assert_eq!(
        overrides::read_authored(&authored, "other", Some("owner"), "label"),
        Some(json!("theirs"))
    );
    assert_eq!(
        overrides::read_authored(&authored, "custom", Some("owner"), "icon"),
        None
    );
}

#[test]
fn a_read_without_a_custom_application_context_orders_the_owner_last() {
    let overrides = json!({"owner": {"label": "theirs"}, "other": {"label": "mine"}});

    assert_eq!(
        overrides::effective_property(Some(&overrides), Some("owner"), "label", &json!("column")),
        json!("mine")
    );
    assert_eq!(
        overrides::effective_property(
            Some(&json!({"label": "legacy"})),
            None,
            "label",
            &json!("column")
        ),
        json!("legacy")
    );
    assert_eq!(
        overrides::effective_property(None, Some("owner"), "label", &json!("column")),
        json!("column")
    );
}

#[test]
fn an_override_update_moves_the_property_out_of_the_column_record() {
    let columns = map(r#"{"label":"Deep Diver","content":"body","isActive":true}"#);
    let mut updates = Map::new();

    updates.insert("label".to_string(), json!("Renamed"));

    let dispatch =
        overrides::dispatch_update(&columns, None, "custom", "custom", Some("owner"), &updates);

    assert!(dispatch.columns.is_empty());
    assert_eq!(
        dispatch.overrides,
        Some(json!({ "custom": { "label": "Renamed" } }))
    );
}

#[test]
fn a_value_that_matches_the_entry_beneath_drops_the_override() {
    let columns = map(r#"{"label":"Deep Diver","content":"body","isActive":true}"#);
    let existing = json!({ "custom": { "label": "Renamed" } });
    let mut updates = Map::new();

    updates.insert("label".to_string(), json!("Deep Diver"));

    let dispatch = overrides::dispatch_update(
        &columns,
        Some(&existing),
        "custom",
        "custom",
        None,
        &updates,
    );

    assert!(dispatch.columns.is_empty());
    assert_eq!(dispatch.overrides, None);
}

#[test]
fn an_override_reverting_to_the_owner_entry_keeps_the_owner_entry() {
    let columns = map(r#"{"label":"Deep Diver","content":"body","isActive":true}"#);
    let existing = json!({ "owner": { "label": "Owned" } });
    let mut updates = Map::new();

    updates.insert("label".to_string(), json!("Owned"));

    let dispatch = overrides::dispatch_update(
        &columns,
        Some(&existing),
        "custom",
        "custom",
        Some("owner"),
        &updates,
    );

    assert_eq!(dispatch.overrides, Some(existing));
    assert!(dispatch.columns.is_empty());
}

#[test]
fn a_property_that_is_not_overridable_stays_in_the_column_record() {
    let columns = map(r#"{"label":"Deep Diver","content":"body","isActive":true}"#);
    let updates = map(r#"{"name":"renamed","label":"Renamed"}"#);
    let dispatch =
        overrides::dispatch_update(&columns, None, "custom", "custom", Some("owner"), &updates);

    assert_eq!(dispatch.columns, map(r#"{"name":"renamed"}"#));
}

#[test]
fn the_required_property_validator_names_the_failing_property() {
    let label_only = validators::required_property_errors("", "body");
    let both = validators::required_property_errors("", "");

    assert_eq!(label_only[0].message, "Label cannot be empty");
    assert_eq!(both.len(), 2);
    assert_eq!(both[1].message, "Content cannot be empty");
    assert!(validators::required_property_errors("l", "b").is_empty());
    assert_eq!(label_only[0].code, errors::INVALID_SKILL_INPUT.to_string());
}

#[test]
fn a_taken_name_reports_the_skill_already_exists_code() {
    let errors = validators::name_uniqueness_errors("deep-diver", vec!["deep-diver".to_string()]);

    assert_eq!(errors[0].code, "SKILL_ALREADY_EXISTS");
    assert_eq!(
        errors[0].message,
        "Skill with name \"deep-diver\" already exists"
    );
    assert!(validators::name_uniqueness_errors("other", vec!["deep-diver"]).is_empty());
}

#[test]
fn a_failed_validation_carries_the_skill_metadata_name() {
    let identifier = Uuid::new_v4();
    let create = validators::create_failure(identifier, "deep-diver", Vec::new());
    let update = validators::update_failure(identifier, Vec::new());

    assert_eq!(create.validation_type, "create");
    assert_eq!(
        create.flat_entity_minimal_information,
        json!({ "universalIdentifier": identifier.to_string(), "name": "deep-diver" })
    );
    assert_eq!(
        update.flat_entity_minimal_information,
        json!({ "universalIdentifier": identifier.to_string() })
    );
}

#[test]
fn the_skill_mapper_orders_case_insensitively() {
    assert_eq!(
        service::locale_compare("apple", "Banana"),
        std::cmp::Ordering::Less
    );
    assert_eq!(
        service::locale_compare("B", "a"),
        std::cmp::Ordering::Greater
    );
    assert_eq!(
        service::locale_compare("same", "SAME"),
        std::cmp::Ordering::Equal
    );
}

#[test]
fn the_dto_reports_effective_values_and_the_custom_application_flag() {
    let custom = Uuid::new_v4();
    let mut authored = row(
        Some(json!({ (custom.to_string()): { "label": "Over", "isActive": false } })),
        custom,
    );
    authored.application_id = custom;
    let dto = authored.dto(custom);

    assert_eq!(dto["label"], json!("Over"));
    assert_eq!(dto["isActive"], json!(false));
    assert_eq!(dto["isCustom"], json!(true));
    assert_eq!(dto["content"], json!("body"));
    assert_eq!(dto.as_object().expect("dto object").keys().len(), 12);

    let other = Uuid::new_v4();
    let owned = row(None, other);

    assert_eq!(owned.dto(custom)["isCustom"], json!(false));
    assert_eq!(owned.effective_label(), "Deep Diver");
    assert_eq!(owned.effective_icon(), None);
}

async fn seeded() -> Option<(crate::state::AppState, Uuid)> {
    let Some(url) = std::env::var("NUDGE_TEST_DATABASE_URL").ok() else {
        eprintln!("skipping skill db tests: NUDGE_TEST_DATABASE_URL is not set");
        return None;
    };
    let seeded = crate::query::runner::test_support::seeded_workspace(&url)
        .await
        .expect("seeded skill workspace");

    Some((seeded.state, seeded.workspace_id))
}

async fn foreign_application(pool: &PgPool, workspace_id: Uuid) -> (Uuid, Uuid) {
    let application_id = Uuid::new_v4();
    let universal_identifier = Uuid::new_v4();

    sqlx::query(
        "INSERT INTO core.application \
         (id, \"universalIdentifier\", name, \"sourceType\", state, \"sourcePath\", \"workspaceId\") \
         VALUES ($1, $2, 'Skill Owner', 'LOCAL', 'INSTALLED', '', $3)",
    )
    .bind(application_id)
    .bind(universal_identifier)
    .bind(workspace_id)
    .execute(pool)
    .await
    .expect("inserting the owning application");

    (application_id, universal_identifier)
}

#[tokio::test]
async fn a_persisted_skill_reads_back_with_the_column_defaults() {
    let Some((state, workspace_id)) = seeded().await else {
        return;
    };
    let _guard = crate::query::runner::test_support::DB_TEST_LOCK
        .lock()
        .await;
    let pool = &state.core_pool;
    let applications = resolve_applications(&state, workspace_id)
        .await
        .expect("resolved applications");
    let id = Uuid::new_v4();
    let universal_identifier = Uuid::new_v4();
    let input = inputs::CreateSkillInput {
        id: Some(id),
        name: "deep-diver".to_string(),
        label: "Deep Diver".to_string(),
        icon: None,
        description: None,
        content: "# body".to_string(),
    };

    service::insert_row(
        pool,
        workspace_id,
        applications.custom_id,
        id,
        universal_identifier,
        &input,
    )
    .await
    .expect("inserting the skill");

    let stored = service::row_by_id(pool, workspace_id, id)
        .await
        .expect("reading the skill")
        .expect("stored skill");

    assert_eq!(stored.name, "deep-diver");
    assert!(stored.is_active);
    assert!(!stored.is_system);
    assert_eq!(stored.overrides, None);
    assert_eq!(
        stored.owner_universal_identifier().as_deref(),
        Some(applications.custom_universal_identifier.as_str())
    );
    assert_eq!(stored.dto(applications.custom_id)["isCustom"], json!(true));
    assert!(stored.dto(applications.custom_id)["createdAt"]
        .as_str()
        .is_some());
    assert!(
        service::taken_names(pool, workspace_id, Some(universal_identifier))
            .await
            .expect("taken names")
            .is_empty()
    );

    service::delete_row(pool, workspace_id, id)
        .await
        .expect("deleting the skill");

    assert!(service::row_by_id(pool, workspace_id, id)
        .await
        .expect("reading after delete")
        .is_none());
}

#[tokio::test]
async fn an_override_update_persists_jsonb_without_touching_the_owner_columns() {
    let Some((state, workspace_id)) = seeded().await else {
        return;
    };
    let _guard = crate::query::runner::test_support::DB_TEST_LOCK
        .lock()
        .await;
    let pool = &state.core_pool;
    let applications = resolve_applications(&state, workspace_id)
        .await
        .expect("resolved applications");
    let (owner_id, owner_universal_identifier) = foreign_application(pool, workspace_id).await;
    let owner = owner_universal_identifier.to_string();
    let custom = applications.custom_universal_identifier.clone();
    let id = Uuid::new_v4();
    let input = inputs::CreateSkillInput {
        id: Some(id),
        name: "deep-diver".to_string(),
        label: "Deep Diver".to_string(),
        icon: None,
        description: None,
        content: "# body".to_string(),
    };

    service::insert_row(pool, workspace_id, owner_id, id, Uuid::new_v4(), &input)
        .await
        .expect("inserting the owned skill");

    let existing = service::row_by_id(pool, workspace_id, id)
        .await
        .expect("reading the owned skill")
        .expect("owned skill");
    let mut updates = Map::new();

    updates.insert("label".to_string(), json!("Overridden"));
    updates.insert("isActive".to_string(), json!(false));

    let dispatch = overrides::dispatch_update(
        &existing.column_values(),
        existing.overrides.as_ref(),
        &custom,
        &custom,
        Some(owner.as_str()),
        &updates,
    );
    let updated = service::apply_update(
        pool,
        workspace_id,
        &existing,
        &dispatch.columns,
        dispatch.overrides.as_ref(),
    )
    .await
    .expect("applying the override update");

    assert_eq!(updated.label, "Deep Diver");
    assert!(updated.is_active);
    assert_eq!(
        updated.overrides,
        Some(json!({ (custom.clone()): { "label": "Overridden", "isActive": false } }))
    );

    let dto = updated.dto(applications.custom_id);

    assert_eq!(dto["label"], json!("Overridden"));
    assert_eq!(dto["isActive"], json!(false));
    assert_eq!(dto["isCustom"], json!(false));
    assert_eq!(
        service::taken_names(pool, workspace_id, Some(existing.universal_identifier))
            .await
            .expect("taken names"),
        Vec::<String>::new()
    );
}
