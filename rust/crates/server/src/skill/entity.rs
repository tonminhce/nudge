use chrono::{DateTime, Utc};
use serde_json::json;
use serde_json::Map;
use serde_json::Value;
use sqlx::FromRow;
use uuid::Uuid;

use crate::metadata::api::service::format_timestamp;

use super::overrides;

#[derive(Debug, Clone, FromRow)]
pub struct SkillRow {
    pub id: Uuid,
    #[sqlx(rename = "universalIdentifier")]
    pub universal_identifier: Uuid,
    #[sqlx(rename = "applicationId")]
    pub application_id: Uuid,
    #[sqlx(rename = "workspaceId")]
    pub workspace_id: Uuid,
    pub name: String,
    pub label: String,
    pub icon: Option<String>,
    pub description: Option<String>,
    pub content: String,
    #[sqlx(rename = "isActive")]
    pub is_active: bool,
    #[sqlx(rename = "isSystem")]
    pub is_system: bool,
    pub overrides: Option<Value>,
    #[sqlx(rename = "createdAt")]
    pub created_at: DateTime<Utc>,
    #[sqlx(rename = "updatedAt")]
    pub updated_at: DateTime<Utc>,
    #[sqlx(rename = "applicationUniversalIdentifier")]
    pub application_universal_identifier: Option<Uuid>,
}

impl SkillRow {
    pub fn owner_universal_identifier(&self) -> Option<String> {
        self.application_universal_identifier
            .map(|identifier| identifier.to_string())
    }

    pub fn column_values(&self) -> Map<String, Value> {
        let mut columns = Map::new();

        columns.insert("label".to_string(), json!(self.label));
        columns.insert(
            "icon".to_string(),
            self.icon.clone().map_or(Value::Null, |value| json!(value)),
        );
        columns.insert(
            "description".to_string(),
            self.description
                .clone()
                .map_or(Value::Null, |value| json!(value)),
        );
        columns.insert("content".to_string(), json!(self.content));
        columns.insert("isActive".to_string(), json!(self.is_active));

        columns
    }

    fn effective(&self, property: &str) -> Value {
        let column = self
            .column_values()
            .get(property)
            .cloned()
            .unwrap_or(Value::Null);

        overrides::effective_property(
            self.overrides.as_ref(),
            self.owner_universal_identifier().as_deref(),
            property,
            &column,
        )
    }

    pub fn effective_label(&self) -> String {
        self.effective("label")
            .as_str()
            .map(str::to_string)
            .unwrap_or_else(|| self.label.clone())
    }

    pub fn effective_content(&self) -> String {
        self.effective("content")
            .as_str()
            .map(str::to_string)
            .unwrap_or_else(|| self.content.clone())
    }

    pub fn effective_icon(&self) -> Option<String> {
        self.effective("icon").as_str().map(str::to_string)
    }

    pub fn effective_description(&self) -> Option<String> {
        self.effective("description").as_str().map(str::to_string)
    }

    pub fn effective_is_active(&self) -> bool {
        self.effective("isActive")
            .as_bool()
            .unwrap_or(self.is_active)
    }

    pub fn dto(&self, workspace_custom_application_id: Uuid) -> Value {
        let mut dto = Map::new();

        dto.insert("id".to_string(), json!(self.id));
        dto.insert("name".to_string(), json!(self.name));
        dto.insert("label".to_string(), json!(self.effective_label()));
        dto.insert(
            "icon".to_string(),
            self.effective_icon()
                .map_or(Value::Null, |icon| json!(icon)),
        );
        dto.insert(
            "description".to_string(),
            self.effective_description()
                .map_or(Value::Null, |description| json!(description)),
        );
        dto.insert("content".to_string(), json!(self.effective_content()));
        dto.insert("isSystem".to_string(), json!(self.is_system));
        dto.insert("isActive".to_string(), json!(self.effective_is_active()));
        dto.insert("applicationId".to_string(), json!(self.application_id));
        dto.insert(
            "createdAt".to_string(),
            json!(format_timestamp(self.created_at)),
        );
        dto.insert(
            "updatedAt".to_string(),
            json!(format_timestamp(self.updated_at)),
        );
        dto.insert(
            "isCustom".to_string(),
            json!(self.application_id == workspace_custom_application_id),
        );

        Value::Object(dto)
    }
}
