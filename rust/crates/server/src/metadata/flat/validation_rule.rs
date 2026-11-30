use chrono::DateTime;
use chrono::Utc;
use serde::Deserialize;
use serde::Serialize;
use uuid::Uuid;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FlatValidationRule {
    pub id: Uuid,
    pub universal_identifier: Uuid,
    pub application_id: Uuid,
    pub workspace_id: Uuid,
    pub object_metadata_id: Uuid,
    pub error_field_metadata_id: Option<Uuid>,
    pub name: String,
    pub description: Option<String>,
    pub icon: Option<String>,
    pub expression: String,
    #[serde(default = "empty_bindings")]
    pub bindings: serde_json::Value,
    pub message: String,
    pub is_active: bool,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

impl Default for FlatValidationRule {
    fn default() -> Self {
        Self {
            id: Uuid::nil(),
            universal_identifier: Uuid::nil(),
            application_id: Uuid::nil(),
            workspace_id: Uuid::nil(),
            object_metadata_id: Uuid::nil(),
            error_field_metadata_id: None,
            name: String::new(),
            description: None,
            icon: None,
            expression: String::new(),
            bindings: empty_bindings(),
            message: String::new(),
            is_active: true,
            created_at: Utc::now(),
            updated_at: Utc::now(),
        }
    }
}

fn empty_bindings() -> serde_json::Value {
    serde_json::json!({})
}
