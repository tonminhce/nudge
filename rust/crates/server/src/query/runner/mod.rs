use serde_json::Value;

use crate::query::cursor::CursorError;
use crate::query::filter::model::FilterError;
use crate::query::order::OrderError;
use crate::query::repository::table_shape::ColumnShape;
use crate::query::repository::table_shape::TableShape;

pub mod actors;
pub mod aggregate;
pub mod base;
pub mod create;
pub mod duplicates;
pub(crate) mod files_field_sync;
pub mod find_many;
pub mod find_one;
pub mod group_by;
pub mod merge;
pub mod mutation;
pub mod nested;
pub mod order_arg;
pub mod permissions;
pub mod position;
pub mod relation_nested;
pub mod rls;
pub mod search;
pub(crate) mod snapshots;
#[cfg(test)]
pub(crate) mod test_support;

pub use actors::ActorContext;
pub use actors::ActorSource;
pub use aggregate::aggregate;
pub use aggregate::aggregate_result_name;
pub use aggregate::Aggregate;
pub use aggregate::AggregateOperation;
pub use aggregate::AggregateValue;
pub use base::RunnerSchema;
pub use base::RunnerValidationMetadata;
pub use base::COMMON_QUERY_COMPLEXITY_LIMIT;
pub use base::DEFAULT_PAGE_SIZE;
pub use base::NESTED_RELATION_QUERY_MAX_CONCURRENCY;
pub use base::QUERY_MAX_RECORDS;
pub use base::QUERY_MAX_RECORDS_FROM_RELATION;
pub use create::create_many;
pub use create::create_many_with_event_snapshots;
pub use create::create_many_with_snapshots;
pub use create::create_one;
pub use create::create_one_with_snapshot;
pub use create::CreateArgs;
pub use create::CreateManyEventSnapshots;
pub use duplicates::find_duplicates;
pub use find_many::find_many;
pub use find_many::FindManyArgs;
pub use find_many::FindManyResult;
pub use find_many::NestedRelationSelection;
pub use find_one::find_one;
pub use group_by::group_by;
pub use group_by::group_by_with_options;
pub use group_by::group_expression;
pub use group_by::merge_group_by_view_filter;
pub use group_by::Granularity;
pub use group_by::GroupByDefinition;
pub use group_by::GroupByOrder;
pub use group_by::GroupByOrderTarget;
pub use group_by::GroupByRow;
pub use group_by::DEFAULT_NUMBER_OF_GROUPS_LIMIT;
pub use group_by::DEFAULT_RECORDS_PER_GROUP_LIMIT;
pub use merge::merge_many;
pub use merge::MergeManyArgs;
pub use mutation::require_filtered_mutation;
pub use mutation::require_filtered_mutation_execution;
pub use mutation::require_filtered_mutation_with_snapshots;
pub use mutation::run_mutation;
pub use mutation::run_mutation_execution;
pub use mutation::run_mutation_one;
pub use mutation::run_mutation_one_execution;
pub use mutation::run_mutation_one_snapshot_with_outbox;
pub use mutation::run_mutation_one_with_snapshot;
pub use mutation::run_mutation_with_snapshots;
pub use mutation::FilteredMutationKind;
pub use mutation::MutationExecution;
pub use mutation::MutationSnapshot;
pub use permissions::accessible_record_ids;
pub use search::search;
pub use search::SearchArgs;
pub use search::SearchRecord;

#[derive(Debug, Clone, PartialEq)]
pub enum RunnerError {
    Code {
        code: &'static str,
        message: String,
        user_friendly_message: Option<String>,
        extensions: Option<Box<serde_json::Value>>,
    },
    Database(String),
}

impl RunnerError {
    pub fn new(code: &'static str, message: impl Into<String>) -> Self {
        Self::Code {
            code,
            message: message.into(),
            user_friendly_message: None,
            extensions: None,
        }
    }

    pub fn new_with_user_friendly(
        code: &'static str,
        message: impl Into<String>,
        user_friendly_message: impl Into<String>,
    ) -> Self {
        Self::Code {
            code,
            message: message.into(),
            user_friendly_message: Some(user_friendly_message.into()),
            extensions: None,
        }
    }

    pub fn new_with_user_friendly_and_extensions(
        code: &'static str,
        message: impl Into<String>,
        user_friendly_message: impl Into<String>,
        extensions: serde_json::Value,
    ) -> Self {
        Self::Code {
            code,
            message: message.into(),
            user_friendly_message: Some(user_friendly_message.into()),
            extensions: Some(Box::new(extensions)),
        }
    }

    pub fn code(&self) -> &'static str {
        match self {
            Self::Code { code, .. } => code,
            Self::Database(_) => "INTERNAL_SERVER_ERROR",
        }
    }

    pub fn message(&self) -> &str {
        match self {
            Self::Code { message, .. } => message,
            Self::Database(message) => message,
        }
    }

    pub fn user_friendly_message(&self) -> Option<&str> {
        match self {
            Self::Code {
                user_friendly_message,
                ..
            } => user_friendly_message.as_deref(),
            Self::Database(_) => None,
        }
    }

    pub fn extensions(&self) -> Option<&serde_json::Value> {
        match self {
            Self::Code { extensions, .. } => extensions.as_deref(),
            Self::Database(_) => None,
        }
    }

    pub fn unknown_object(name_singular: &str) -> Self {
        Self::new(
            "UNKNOWN_OBJECT",
            format!("Object \"{name_singular}\" does not exist in this workspace"),
        )
    }

    pub fn unknown_relation(field_name: &str) -> Self {
        Self::new(
            "UNKNOWN_RELATION",
            format!("Unknown relation \"{field_name}\""),
        )
    }

    pub fn unknown_column(column_name: &str, object_name: &str) -> Self {
        Self::new(
            "UNKNOWN_COLUMN",
            format!("Column \"{column_name}\" does not exist on \"{object_name}\""),
        )
    }

    pub fn morph_head_column(field_name: &str, object_name: &str) -> Self {
        Self::new_with_user_friendly(
            "BAD_USER_INPUT",
            format!("Column \"{field_name}\" does not exist on \"{object_name}\""),
            "An error occurred.",
        )
    }

    pub fn field_not_found(message: impl Into<String>) -> Self {
        Self::new("FIELD_NOT_FOUND", message)
    }

    pub fn unknown_sub_field(field_name: &str, sub_field: &str, available: Vec<String>) -> Self {
        Self::new(
            "UNKNOWN_SUB_FIELD",
            format!(
                "Sub field \"{sub_field}\" not found for composite field \"{field_name}\". Available sub fields: {}.",
                available.join(", ")
            ),
        )
    }

    pub fn invalid_query(message: impl Into<String>) -> Self {
        Self::new("INVALID_QUERY_INPUT", message)
    }

    pub fn invalid_direction(direction: &str) -> Self {
        Self::new(
            "INVALID_DIRECTION",
            format!("Invalid direction: {direction}"),
        )
    }

    pub fn invalid_parameter() -> Self {
        Self::new("INVALID_PARAMETER", "A query parameter could not be bound")
    }

    pub fn args_conflict(left: &str, right: &str) -> Self {
        Self::new(
            "ARGS_CONFLICT",
            format!("You can either use {left} or {right}, but not both at the same time"),
        )
    }

    pub fn invalid_page_argument() -> Self {
        Self::new(
            "INVALID_ARGS",
            "first and last must be non-negative integers below the query limit",
        )
    }

    pub fn too_complex() -> Self {
        Self::new(
            "TOO_COMPLEX_QUERY",
            format!("The query exceeds the maximum complexity of {COMMON_QUERY_COMPLEXITY_LIMIT}"),
        )
    }

    pub fn record_not_found() -> Self {
        Self::new("RECORD_NOT_FOUND", "Record was not found")
    }

    pub fn permission_denied(message: impl Into<String>) -> Self {
        Self::new("PERMISSION_DENIED", message)
    }

    pub fn record_not_editable() -> Self {
        Self::new("RECORD_NOT_EDITABLE", "Record is not editable")
    }

    pub fn too_many_records_to_update() -> Self {
        Self::new(
            "TOO_MANY_RECORDS_TO_UPDATE",
            format!("Cannot update more than {QUERY_MAX_RECORDS} records at once"),
        )
    }

    pub fn missing_filter() -> Self {
        Self::new("INVALID_QUERY_INPUT", "Missing filter argument")
    }

    pub fn from_filter(error: FilterError) -> Self {
        Self::new(error.code(), error.message())
    }

    pub fn from_repository(error: crate::query::repository::RepositoryError) -> Self {
        Self::new(error.code(), error.message())
    }

    pub fn from_cursor(error: CursorError) -> Self {
        Self::new(error.code(), error.message())
    }

    pub fn from_order(error: OrderError) -> Self {
        Self::new(error.code(), error.message())
    }

    pub fn database(error: sqlx::Error) -> Self {
        match &error {
            sqlx::Error::Database(database) => Self::from_database_fields(
                database.code().as_deref(),
                database.constraint(),
                database.table(),
                error.to_string(),
            ),
            _ => Self::Database(error.to_string()),
        }
    }

    fn from_database_fields(
        code: Option<&str>,
        constraint: Option<&str>,
        table: Option<&str>,
        raw: String,
    ) -> Self {
        match code {
            Some("23505") => {
                let constraint = constraint.unwrap_or_default();
                let table = table.unwrap_or_default();
                let qualified = if table.is_empty() {
                    constraint.to_string()
                } else {
                    format!("{table}.{constraint}")
                };
                let message = if constraint.is_empty() {
                    String::from("A duplicate entry was detected")
                } else {
                    format!(
                        "A duplicate entry was detected: unique constraint {qualified} was violated"
                    )
                };

                Self::new_with_user_friendly(
                    "BAD_USER_INPUT",
                    message,
                    "This record already exists. Please check your data and try again.",
                )
            }
            Some("22P02") => Self::new_with_user_friendly(
                "BAD_USER_INPUT",
                raw,
                "Invalid input provided.",
            ),
            Some("23502") => Self::new_with_user_friendly(
                "BAD_USER_INPUT",
                raw,
                "A required field is missing. Please provide all required values and try again.",
            ),
            Some("23503") => Self::new_with_user_friendly(
                "BAD_USER_INPUT",
                raw,
                "This operation references a record that does not exist or cannot be modified due to existing relationships.",
            ),
            Some("23001") => Self::new_with_user_friendly(
                "BAD_USER_INPUT",
                raw,
                "This record cannot be deleted because it is still referenced by other records.",
            ),
            _ => Self::Database(raw),
        }
    }
}

impl From<crate::query::repository::RepositoryError> for RunnerError {
    fn from(error: crate::query::repository::RepositoryError) -> Self {
        Self::new(error.code(), error.message())
    }
}

impl std::fmt::Display for RunnerError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(formatter, "{}: {}", self.code(), self.message())
    }
}

impl std::error::Error for RunnerError {}

pub fn format_result_rows(
    model: &base::ObjectModel,
    columns: &[(ColumnShape, String, String)],
    rows: &[serde_json::Map<String, Value>],
) -> Result<Vec<Value>, RunnerError> {
    let mut records = Vec::with_capacity(rows.len());

    for row in rows {
        let mut record = serde_json::Map::new();
        let mut composites = serde_json::Map::new();

        for (column, result_alias, _) in columns {
            let value = row.get(result_alias).cloned().ok_or_else(|| {
                RunnerError::unknown_column(result_alias, &model.object.name_singular)
            })?;
            let value = normalize_null_equivalent(column, &model.shape, value);

            if let Some(parent) = column.composite_parent_field_name.as_deref() {
                let suffix = column
                    .column_name
                    .strip_prefix(parent)
                    .unwrap_or(&column.column_name);
                let value = if value.is_null() && column.is_array {
                    Value::Array(Vec::new())
                } else {
                    value
                };
                let entry = composites
                    .entry(parent.to_string())
                    .or_insert_with(|| Value::Object(serde_json::Map::new()));
                let object = entry.as_object_mut().expect("composite container");
                object.insert(base::lowercase_first(suffix), value);
            } else {
                record.insert(column.field_name.clone(), value);
            }
        }

        for (field_name, value) in composites {
            record.insert(field_name, value);
        }

        records.push(Value::Object(record));
    }

    Ok(records)
}

fn normalize_null_equivalent(column: &ColumnShape, shape: &TableShape, value: Value) -> Value {
    if value != Value::String(String::new()) && !value.is_null() {
        return value;
    }

    match column.field_metadata_type {
        crate::metadata::flat::FieldMetadataType::Text if column.empty_string_default => {
            Value::String(String::new())
        }
        crate::metadata::flat::FieldMetadataType::MultiSelect => {
            let field_name = column
                .composite_parent_field_name
                .clone()
                .unwrap_or_else(|| column.field_name.clone());

            if shape.column(&field_name).is_some() {
                value
            } else {
                Value::Null
            }
        }
        _ => value,
    }
}

#[cfg(test)]
mod tests {
    use super::RunnerError;

    #[test]
    fn unique_violations_are_bad_user_input_with_the_upstream_constraint_message() {
        let error = RunnerError::from_database_fields(
            Some("23505"),
            Some("person_email_unique"),
            Some("person"),
            "duplicate key value violates unique constraint".to_string(),
        );

        assert_eq!(error.code(), "BAD_USER_INPUT");
        assert_eq!(
            error.message(),
            "A duplicate entry was detected: unique constraint person.person_email_unique was violated"
        );
        assert_eq!(
            error.user_friendly_message(),
            Some("This record already exists. Please check your data and try again.")
        );
    }

    #[test]
    fn bind_and_constraint_violations_are_bad_user_input_with_the_upstream_guidance() {
        for (code, friendly) in [
            ("22P02", "Invalid input provided."),
            (
                "23502",
                "A required field is missing. Please provide all required values and try again.",
            ),
            (
                "23503",
                "This operation references a record that does not exist or cannot be modified due to existing relationships.",
            ),
            (
                "23001",
                "This record cannot be deleted because it is still referenced by other records.",
            ),
        ] {
            let error = RunnerError::from_database_fields(
                Some(code),
                None,
                None,
                "database rejected the value".to_string(),
            );

            assert_eq!(error.code(), "BAD_USER_INPUT");
            assert_eq!(error.user_friendly_message(), Some(friendly));
            assert_eq!(error.message(), "database rejected the value");
        }
    }

    #[test]
    fn unknown_database_failures_stay_internal_errors() {
        let error = RunnerError::from_database_fields(
            Some("XX000"),
            None,
            None,
            "unexpected database failure".to_string(),
        );

        assert_eq!(error.code(), "INTERNAL_SERVER_ERROR");
        assert_eq!(error.message(), "unexpected database failure");
        assert_eq!(error.user_friendly_message(), None);
    }

    #[test]
    fn the_morph_head_column_error_is_bad_user_input_without_an_extension_payload() {
        let error = RunnerError::morph_head_column("target", "noteTarget");

        assert_eq!(error.code(), "BAD_USER_INPUT");
        assert_eq!(
            error.message(),
            "Column \"target\" does not exist on \"noteTarget\""
        );
        assert_eq!(error.user_friendly_message(), Some("An error occurred."));
        assert!(error.extensions().is_none());
    }
}
