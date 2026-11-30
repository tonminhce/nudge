pub mod definitions;

use std::collections::HashMap;
use std::collections::HashSet;

use uuid::Uuid;

use crate::standard_objects::seeded_metadata_id;
use crate::standard_objects::SeedError;
use crate::state::AppState;
use definitions::StandardApplicationRow;
use definitions::StandardApplicationTable;
use definitions::StandardApplicationValue;
use definitions::NESTED_REFERENCE_TABLES;
use definitions::STANDARD_APPLICATION_TABLES;

pub const STANDARD_ADMIN_ROLE_UNIVERSAL_IDENTIFIER: &str = "20202020-02c2-43f2-b94d-cab1f2b532eb";

const NESTED_MARKER_PREFIX: &str = "@@nudge:";
const NESTED_MARKER_SUFFIX: &str = "@@";

pub const CATALOGUE_TABLES_OWNED_BY_WORKSPACE_ACTIVATION: &[&str] = &["role"];

fn seeded_tables() -> impl DoubleEndedIterator<Item = &'static StandardApplicationTable> {
    STANDARD_APPLICATION_TABLES.iter().filter(|table| {
        !CATALOGUE_TABLES_OWNED_BY_WORKSPACE_ACTIVATION.contains(&table.metadata_name)
    })
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct StandardApplicationSeedOutcome {
    pub rows: usize,
    pub existing: usize,
    pub deferred: usize,
    pub role_linked: bool,
}

enum RowPlan {
    Insert {
        sql: String,
        binds: Vec<Bind>,
    },
    MissingTarget {
        metadata_name: &'static str,
        universal_identifier: &'static str,
        column: &'static str,
    },
}

enum Bind {
    Text(&'static str),
    Resolved(String),
    Uuid(Uuid),
    Boolean(bool),
    Float(f64),
    Integer(i32),
    TextList(Vec<String>),
    UuidList(Vec<Uuid>),
}

fn failed(message: impl Into<String>) -> SeedError {
    SeedError::new("STANDARD_APPLICATION_CONTENT_SEED_FAILED", message)
}

fn parse_identifier(column: &str, raw: &str) -> Result<Uuid, SeedError> {
    Uuid::parse_str(raw).map_err(|error| failed(format!("{column} is not a uuid: {error}")))
}

const SOFT_DELETE_TABLES: &[&str] = &[
    "pageLayout",
    "pageLayoutTab",
    "pageLayoutWidget",
    "view",
    "viewField",
    "viewFieldGroup",
    "viewFilter",
    "viewFilterGroup",
    "viewGroup",
];

async fn resolve_row_id(
    transaction: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    workspace_id: Uuid,
    application_id: Uuid,
    metadata_name: &'static str,
    universal_identifier: &'static str,
    cache: &mut HashMap<(&'static str, &'static str), Option<Uuid>>,
) -> Result<Option<Uuid>, SeedError> {
    let key = (metadata_name, universal_identifier);
    if let Some(cached) = cache.get(&key) {
        return Ok(*cached);
    }

    let identifier = parse_identifier(universal_identifier, universal_identifier)?;
    let deleted_filter = if SOFT_DELETE_TABLES.contains(&metadata_name) {
        " AND \"deletedAt\" IS NULL"
    } else {
        ""
    };
    let row: Option<(Uuid,)> = sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "SELECT id FROM core.\"{metadata_name}\" WHERE \"workspaceId\" = $1 \
         AND \"universalIdentifier\" = $2 AND \"applicationId\" = $3{deleted_filter} LIMIT 1"
    )))
    .bind(workspace_id)
    .bind(identifier)
    .bind(application_id)
    .fetch_optional(&mut **transaction)
    .await?;

    let resolved = row.map(|(id,)| id);
    cache.insert(key, resolved);
    Ok(resolved)
}

struct NestedMarker<'a> {
    start: usize,
    end: usize,
    metadata_name: &'static str,
    universal_identifier: &'a str,
}

fn nested_markers(text: &str) -> Result<Vec<NestedMarker<'_>>, SeedError> {
    let mut markers = Vec::new();
    let mut cursor = 0_usize;

    while let Some(relative) = text[cursor..].find(NESTED_MARKER_PREFIX) {
        let body_start = cursor + relative + NESTED_MARKER_PREFIX.len();
        let Some(end_relative) = text[body_start..].find(NESTED_MARKER_SUFFIX) else {
            return Err(failed(
                "a nested identifier marker in the catalogue is never closed",
            ));
        };
        let body = &text[body_start..body_start + end_relative];
        let Some((raw_metadata, identifier)) = body.split_once(':') else {
            return Err(failed(format!(
                "nested identifier marker {body} carries no target table"
            )));
        };
        let valid_identifier = identifier.len() == 36
            && identifier
                .bytes()
                .all(|byte| byte.is_ascii_hexdigit() || byte == b'-');
        if !valid_identifier {
            return Err(failed(format!(
                "nested identifier {identifier} is not a universal identifier"
            )));
        }
        let Some(metadata_name) = NESTED_REFERENCE_TABLES
            .iter()
            .copied()
            .find(|table| *table == raw_metadata)
        else {
            return Err(failed(format!(
                "core.{raw_metadata} is not a declared nested reference table"
            )));
        };

        markers.push(NestedMarker {
            start: cursor + relative,
            end: body_start + end_relative + NESTED_MARKER_SUFFIX.len(),
            metadata_name,
            universal_identifier: identifier,
        });
        cursor = body_start + end_relative + NESTED_MARKER_SUFFIX.len();
    }

    Ok(markers)
}

enum NestedText {
    Literal(&'static str),
    Resolved(String),
    Unresolved {
        metadata_name: &'static str,
        universal_identifier: &'static str,
    },
}

async fn resolve_nested_text(
    transaction: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    workspace_id: Uuid,
    application_id: Uuid,
    text: &'static str,
    cache: &mut HashMap<(&'static str, &'static str), Option<Uuid>>,
) -> Result<NestedText, SeedError> {
    let markers = nested_markers(text)?;
    if markers.is_empty() {
        return Ok(NestedText::Literal(text));
    }

    let mut resolved = String::with_capacity(text.len());
    let mut cursor = 0_usize;

    for marker in markers {
        let Some(row_id) = resolve_row_id(
            transaction,
            workspace_id,
            application_id,
            marker.metadata_name,
            marker.universal_identifier,
            cache,
        )
        .await?
        else {
            return Ok(NestedText::Unresolved {
                metadata_name: marker.metadata_name,
                universal_identifier: marker.universal_identifier,
            });
        };

        resolved.push_str(&text[cursor..marker.start]);
        resolved.push_str(&row_id.to_string());
        cursor = marker.end;
    }

    resolved.push_str(&text[cursor..]);
    Ok(NestedText::Resolved(resolved))
}

async fn row_binds(
    transaction: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    workspace_id: Uuid,
    application_id: Uuid,
    metadata_name: &'static str,
    row: &StandardApplicationRow,
    cache: &mut HashMap<(&'static str, &'static str), Option<Uuid>>,
) -> Result<RowPlan, SeedError> {
    let mut columns =
        String::from("\"id\", \"universalIdentifier\", \"workspaceId\", \"applicationId\"");
    let mut placeholders = String::from("$1, $2, $3, $4");
    let mut binds: Vec<Bind> = Vec::with_capacity(row.columns.len());

    for (next, column) in (5_usize..).zip(row.columns.iter()) {
        let value = match &column.value {
            StandardApplicationValue::Reference(target) => {
                let Some(resolved) = resolve_row_id(
                    transaction,
                    workspace_id,
                    application_id,
                    target.metadata_name,
                    target.universal_identifier,
                    cache,
                )
                .await?
                else {
                    return Ok(RowPlan::MissingTarget {
                        metadata_name: target.metadata_name,
                        universal_identifier: target.universal_identifier,
                        column: column.name,
                    });
                };
                Bind::Uuid(resolved)
            }
            StandardApplicationValue::Text(value) | StandardApplicationValue::Json(value) => {
                match resolve_nested_text(transaction, workspace_id, application_id, value, cache)
                    .await?
                {
                    NestedText::Literal(text) => Bind::Text(text),
                    NestedText::Resolved(text) => Bind::Resolved(text),
                    NestedText::Unresolved {
                        metadata_name,
                        universal_identifier,
                    } => {
                        return Ok(RowPlan::MissingTarget {
                            metadata_name,
                            universal_identifier,
                            column: column.name,
                        });
                    }
                }
            }
            StandardApplicationValue::Uuid(value) => {
                Bind::Uuid(parse_identifier(column.name, value)?)
            }
            StandardApplicationValue::Boolean(value) => Bind::Boolean(*value),
            StandardApplicationValue::Float(value) => Bind::Float(*value),
            StandardApplicationValue::Integer(value) => Bind::Integer(*value),
            StandardApplicationValue::TextList(values) => {
                Bind::TextList(values.iter().map(|value| (*value).to_string()).collect())
            }
            StandardApplicationValue::UuidList(values) => {
                let mut parsed = Vec::with_capacity(values.len());
                for value in *values {
                    parsed.push(parse_identifier(column.name, value)?);
                }
                Bind::UuidList(parsed)
            }
        };

        columns.push_str(&format!(", \"{}\"", column.name));
        placeholders.push_str(&format!(", ${}{}", next, column.cast));
        binds.push(value);
    }

    let sql = format!(
        "INSERT INTO core.\"{metadata_name}\" ({columns}) VALUES ({placeholders}) \
         ON CONFLICT DO NOTHING"
    );

    Ok(RowPlan::Insert { sql, binds })
}

async fn stored_row_id(
    transaction: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    workspace_id: Uuid,
    application_id: Uuid,
    metadata_name: &'static str,
    universal_identifier: Uuid,
    generated_id: Uuid,
) -> Result<Uuid, SeedError> {
    let existing: Option<(Uuid,)> = sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "SELECT id FROM core.\"{metadata_name}\" WHERE \"workspaceId\" = $1 \
         AND \"universalIdentifier\" = $2 AND \"applicationId\" = $3"
    )))
    .bind(workspace_id)
    .bind(universal_identifier)
    .bind(application_id)
    .fetch_optional(&mut **transaction)
    .await?;

    if let Some((id,)) = existing {
        return Ok(id);
    }

    let occupant: Option<(Uuid, Uuid)> = sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "SELECT id, \"applicationId\" FROM core.\"{metadata_name}\" \
         WHERE \"workspaceId\" = $1 AND \"universalIdentifier\" = $2"
    )))
    .bind(workspace_id)
    .bind(universal_identifier)
    .fetch_optional(&mut **transaction)
    .await?;

    if let Some((_, owner)) = occupant {
        return Err(failed(format!(
            "core.{metadata_name} row {universal_identifier} belongs to application {owner} \
             instead of the standard application {application_id}"
        )));
    }

    let taken: Option<(Uuid,)> = sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "SELECT id FROM core.\"{metadata_name}\" WHERE id = $1"
    )))
    .bind(generated_id)
    .fetch_optional(&mut **transaction)
    .await?;

    taken.map(|(id,)| id).ok_or_else(|| {
        failed(format!(
            "core.{metadata_name} rejected the row {universal_identifier} \
             without an existing row to reuse"
        ))
    })
}

fn bind_values<'a>(
    mut query: sqlx::query::Query<
        'a,
        sqlx::Postgres,
        <sqlx::Postgres as sqlx::Database>::Arguments,
    >,
    binds: Vec<Bind>,
) -> sqlx::query::Query<'a, sqlx::Postgres, <sqlx::Postgres as sqlx::Database>::Arguments> {
    for bind in binds {
        query = match bind {
            Bind::Text(value) => query.bind(value),
            Bind::Resolved(value) => query.bind(value),
            Bind::Uuid(value) => query.bind(value),
            Bind::Boolean(value) => query.bind(value),
            Bind::Float(value) => query.bind(value),
            Bind::Integer(value) => query.bind(value),
            Bind::TextList(values) => query.bind(values),
            Bind::UuidList(values) => query.bind(values),
        };
    }
    query
}

pub async fn seed_standard_application_content(
    state: &AppState,
    workspace_id: Uuid,
) -> Result<StandardApplicationSeedOutcome, SeedError> {
    let application_identifier = parse_identifier(
        "applicationUniversalIdentifier",
        crate::standard_objects::STANDARD_APPLICATION_UNIVERSAL_IDENTIFIER,
    )?;

    let mut outcome = StandardApplicationSeedOutcome::default();
    let mut transaction = state.core_pool.begin().await?;

    let locked_workspace: Option<(Uuid,)> = sqlx::query_as(
        "SELECT id FROM core.\"workspace\" WHERE id = $1 AND \"deletedAt\" IS NULL FOR UPDATE",
    )
    .bind(workspace_id)
    .fetch_optional(&mut *transaction)
    .await?;

    if locked_workspace.is_none() {
        return Err(failed(format!("workspace {workspace_id} not found")));
    }

    let application_id: Uuid = sqlx::query_scalar(
        "SELECT id FROM core.\"application\" \
         WHERE \"workspaceId\" = $1 AND \"universalIdentifier\" = $2",
    )
    .bind(workspace_id)
    .bind(application_identifier)
    .fetch_one(&mut *transaction)
    .await?;

    let mut cache: HashMap<(&'static str, &'static str), Option<Uuid>> = HashMap::new();
    let mut skipped: HashSet<(&'static str, &'static str)> = HashSet::new();
    let mut missing: Vec<String> = Vec::new();

    for table in seeded_tables() {
        for row in table.rows {
            let universal_identifier =
                parse_identifier("universalIdentifier", row.universal_identifier)?;
            let row_id =
                seeded_metadata_id(workspace_id, table.metadata_name, universal_identifier);

            let stored_id = match row_binds(
                &mut transaction,
                workspace_id,
                application_id,
                table.metadata_name,
                row,
                &mut cache,
            )
            .await?
            {
                RowPlan::MissingTarget {
                    metadata_name,
                    universal_identifier: target_identifier,
                    column,
                } => {
                    if !skipped.contains(&(metadata_name, target_identifier)) {
                        missing.push(format!(
                            "core.{} row {} needs a core.{} row {target_identifier} for {column}",
                            table.metadata_name, row.universal_identifier, metadata_name,
                        ));
                    }
                    skipped.insert((table.metadata_name, row.universal_identifier));
                    cache.insert((table.metadata_name, row.universal_identifier), None);
                    continue;
                }
                RowPlan::Insert { sql, binds } => {
                    let result = bind_values(
                        sqlx::query(sqlx::AssertSqlSafe(sql))
                            .bind(row_id)
                            .bind(universal_identifier)
                            .bind(workspace_id)
                            .bind(application_id),
                        binds,
                    )
                    .execute(&mut *transaction)
                    .await?;

                    if result.rows_affected() > 0 {
                        outcome.rows += 1;
                        row_id
                    } else {
                        outcome.existing += 1;
                        stored_row_id(
                            &mut transaction,
                            workspace_id,
                            application_id,
                            table.metadata_name,
                            universal_identifier,
                            row_id,
                        )
                        .await?
                    }
                }
            };

            cache.insert(
                (table.metadata_name, row.universal_identifier),
                Some(stored_id),
            );
        }
    }

    for table in seeded_tables() {
        for deferred in table.deferred {
            let Some(target_id) = resolve_row_id(
                &mut transaction,
                workspace_id,
                application_id,
                deferred.target_metadata_name,
                deferred.target_universal_identifier,
                &mut cache,
            )
            .await?
            else {
                missing.push(format!(
                    "core.{} row {} needs a core.{} row {} for {}",
                    table.metadata_name,
                    deferred.row_universal_identifier,
                    deferred.target_metadata_name,
                    deferred.target_universal_identifier,
                    deferred.name,
                ));
                continue;
            };

            let deleted_filter = if SOFT_DELETE_TABLES.contains(&table.metadata_name) {
                " AND \"deletedAt\" IS NULL"
            } else {
                ""
            };
            let sql = sqlx::AssertSqlSafe(format!(
                "UPDATE core.\"{}\" SET \"{}\" = $3 WHERE \"workspaceId\" = $1 \
                 AND \"universalIdentifier\" = $2 AND \"applicationId\" = $4 \
                 AND \"{}\" IS DISTINCT FROM $3{deleted_filter}",
                table.metadata_name, deferred.name, deferred.name
            ));
            let result = sqlx::query(sql)
                .bind(workspace_id)
                .bind(parse_identifier(
                    "rowUniversalIdentifier",
                    deferred.row_universal_identifier,
                )?)
                .bind(target_id)
                .bind(application_id)
                .execute(&mut *transaction)
                .await?;

            if result.rows_affected() > 0 {
                outcome.deferred += 1;
            }
        }
    }

    if !missing.is_empty() {
        let shown = missing
            .iter()
            .take(10)
            .cloned()
            .collect::<Vec<_>>()
            .join("; ");
        let hidden = missing.len().saturating_sub(10);

        return Err(failed(format!(
            "the standard application catalogue cannot resolve {} rows: {shown}{}",
            missing.len(),
            if hidden > 0 {
                format!("; {hidden} more")
            } else {
                String::new()
            }
        )));
    }

    let admin_role: Option<(Uuid,)> = sqlx::query_as(
        "SELECT id FROM core.\"role\" WHERE \"workspaceId\" = $1 AND \"universalIdentifier\" = $2 \
         ORDER BY (\"applicationId\" = $3) DESC LIMIT 1",
    )
    .bind(workspace_id)
    .bind(parse_identifier(
        "roleUniversalIdentifier",
        STANDARD_ADMIN_ROLE_UNIVERSAL_IDENTIFIER,
    )?)
    .bind(application_id)
    .fetch_optional(&mut *transaction)
    .await?;

    let (role_id,) = admin_role.ok_or_else(|| {
        failed(format!(
            "workspace {workspace_id} has no core.role row {STANDARD_ADMIN_ROLE_UNIVERSAL_IDENTIFIER} \
             for the standard application to take as its default role"
        ))
    })?;

    let linked = sqlx::query(
        "UPDATE core.\"application\" SET \"defaultRoleId\" = COALESCE(\"defaultRoleId\", $3), \
         \"requestedRoleId\" = COALESCE(\"requestedRoleId\", $3), \"updatedAt\" = now() \
         WHERE id = $1 AND \"workspaceId\" = $2 \
         AND (\"defaultRoleId\" IS DISTINCT FROM $3 OR \"requestedRoleId\" IS DISTINCT FROM $3)",
    )
    .bind(application_id)
    .bind(workspace_id)
    .bind(role_id)
    .execute(&mut *transaction)
    .await?;

    outcome.role_linked = linked.rows_affected() > 0;

    if outcome.rows > 0 || outcome.deferred > 0 || outcome.role_linked {
        sqlx::query(
            "UPDATE core.\"workspace\" SET \"metadataVersion\" = \"metadataVersion\" + 1, \
             \"updatedAt\" = now() WHERE id = $1",
        )
        .bind(workspace_id)
        .execute(&mut *transaction)
        .await?;
    }

    transaction.commit().await?;

    if outcome.rows > 0 || outcome.deferred > 0 || outcome.role_linked {
        crate::metadata::cache::invalidate_workspace_maps(state, workspace_id).await;
    }

    tracing::info!(
        workspace_id = %workspace_id,
        inserted = outcome.rows,
        existing = outcome.existing,
        deferred = outcome.deferred,
        role_linked = outcome.role_linked,
        "standard application content seeded"
    );

    Ok(outcome)
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use super::*;
    use crate::query::runner::test_support::drop_workspace;
    use crate::query::runner::test_support::seeded_workspace;
    use crate::query::runner::test_support::DB_TEST_LOCK;

    fn standard_application_identifier() -> Uuid {
        Uuid::parse_str(crate::standard_objects::STANDARD_APPLICATION_UNIVERSAL_IDENTIFIER)
            .expect("standard application identifier")
    }

    async fn standard_application_id(state: &AppState, workspace_id: Uuid) -> Uuid {
        let (application_id,): (Uuid,) = sqlx::query_as(
            "SELECT id FROM core.\"application\" WHERE \"workspaceId\" = $1 \
             AND \"universalIdentifier\" = $2",
        )
        .bind(workspace_id)
        .bind(standard_application_identifier())
        .fetch_one(&state.core_pool)
        .await
        .expect("the standard application row");

        application_id
    }

    fn catalogue_identifiers(table: &definitions::StandardApplicationTable) -> Vec<Uuid> {
        table
            .rows
            .iter()
            .map(|row| {
                parse_identifier("universalIdentifier", row.universal_identifier)
                    .expect("catalogue identifier")
            })
            .collect()
    }

    async fn table_rows(
        state: &AppState,
        workspace_id: Uuid,
        application_id: Uuid,
        table: &definitions::StandardApplicationTable,
    ) -> Vec<(Uuid, Uuid)> {
        let sql = format!(
            "SELECT \"universalIdentifier\", id FROM core.\"{}\" \
             WHERE \"workspaceId\" = $1 AND \"applicationId\" = $2 \
             AND \"universalIdentifier\" = ANY($3::uuid[])",
            table.metadata_name
        );

        sqlx::query_as(sqlx::AssertSqlSafe(sql))
            .bind(workspace_id)
            .bind(application_id)
            .bind(catalogue_identifiers(table))
            .fetch_all(&state.core_pool)
            .await
            .unwrap_or_else(|error| panic!("reading core.{}: {error}", table.metadata_name))
    }

    async fn catalogue_total() -> usize {
        seeded_tables().map(|table| table.rows.len()).sum()
    }

    fn definitions_for(metadata_name: &str) -> &'static StandardApplicationTable {
        STANDARD_APPLICATION_TABLES
            .iter()
            .find(|table| table.metadata_name == metadata_name)
            .unwrap_or_else(|| panic!("core.{metadata_name} is not a catalogue table"))
    }

    fn row_references(row: &StandardApplicationRow, column: &str, target: &str) -> bool {
        row.columns.iter().any(|candidate| {
            matches!((candidate.name == column, &candidate.value),
                (true, StandardApplicationValue::Reference(reference))
                    if reference.universal_identifier == target)
        })
    }

    fn referenced_identifier(row: &StandardApplicationRow, column: &str) -> Option<&'static str> {
        row.columns.iter().find_map(|candidate| {
            match (candidate.name == column, &candidate.value) {
                (true, StandardApplicationValue::Reference(reference)) => {
                    Some(reference.universal_identifier)
                }
                _ => None,
            }
        })
    }

    #[tokio::test]
    async fn the_standard_application_catalogue_seeds_every_captured_row() {
        let Ok(url) = std::env::var("NUDGE_TEST_DATABASE_URL") else {
            return;
        };
        let _guard = DB_TEST_LOCK.lock().await;
        let seeded = seeded_workspace(&url)
            .await
            .expect("seeded catalogue workspace");
        let application_id = standard_application_id(&seeded.state, seeded.workspace_id).await;

        let mut total = 0_usize;
        for table in seeded_tables() {
            let rows = table_rows(&seeded.state, seeded.workspace_id, application_id, table).await;
            assert_eq!(
                rows.len(),
                table.rows.len(),
                "core.{} should hold the captured catalogue",
                table.metadata_name
            );
            for row in table.rows {
                let identifier =
                    parse_identifier("universalIdentifier", row.universal_identifier).expect("uid");
                assert!(
                    rows.iter().any(|(stored, _)| *stored == identifier),
                    "core.{} is missing {}",
                    table.metadata_name,
                    row.universal_identifier
                );
            }
            total += rows.len();
        }
        assert_eq!(
            total,
            catalogue_total().await,
            "the whole catalogue is seeded"
        );

        let (index_views,): (i64,) = sqlx::query_as(
            "SELECT count(*) FROM core.view WHERE \"workspaceId\" = $1 AND \"applicationId\" = $2 \
             AND key = 'INDEX'",
        )
        .bind(seeded.workspace_id)
        .bind(application_id)
        .fetch_one(&seeded.state.core_pool)
        .await
        .expect("counting index views");
        assert_eq!(index_views, 25, "the index views survive content seeding");

        let (linked,): (i64,) = sqlx::query_as(
            "SELECT count(*) FROM core.\"pageLayout\" WHERE \"workspaceId\" = $1 \
             AND \"applicationId\" = $2 AND \"defaultTabToFocusOnMobileAndSidePanelId\" IS NOT NULL",
        )
        .bind(seeded.workspace_id)
        .bind(application_id)
        .fetch_one(&seeded.state.core_pool)
        .await
        .expect("counting deferred page layout links");
        assert_eq!(
            linked as usize,
            STANDARD_APPLICATION_TABLES
                .iter()
                .find(|table| table.metadata_name == "pageLayout")
                .map(|table| table.deferred.len())
                .unwrap_or_default(),
            "forward page layout tab links are applied"
        );

        let admin_role_identifier = Uuid::parse_str(STANDARD_ADMIN_ROLE_UNIVERSAL_IDENTIFIER)
            .expect("standard admin role identifier");
        let (activation_roles,): (i64,) = sqlx::query_as(
            "SELECT count(*) FROM core.\"role\" WHERE \"workspaceId\" = $1 \
             AND \"universalIdentifier\" = $2",
        )
        .bind(seeded.workspace_id)
        .bind(admin_role_identifier)
        .fetch_one(&seeded.state.core_pool)
        .await
        .expect("counting admin role rows");
        assert_eq!(
            activation_roles, 1,
            "the catalogue links the admin role that workspace activation owns"
        );

        let role_link: (Uuid, Uuid) = sqlx::query_as(
            "SELECT a.\"defaultRoleId\", r.id FROM core.\"application\" a \
             JOIN core.\"role\" r ON r.id = a.\"defaultRoleId\" \
             WHERE a.id = $1 AND a.\"workspaceId\" = $2 \
             AND a.\"requestedRoleId\" = a.\"defaultRoleId\" \
             AND r.\"universalIdentifier\" = $3",
        )
        .bind(application_id)
        .bind(seeded.workspace_id)
        .bind(admin_role_identifier)
        .fetch_one(&seeded.state.core_pool)
        .await
        .expect("the standard application admin role link");
        assert_eq!(
            role_link.0, role_link.1,
            "the admin role is the default role"
        );

        let version_before: (i32,) =
            sqlx::query_as("SELECT \"metadataVersion\" FROM core.\"workspace\" WHERE id = $1")
                .bind(seeded.workspace_id)
                .fetch_one(&seeded.state.core_pool)
                .await
                .expect("reading the metadata version before the re-seed");

        let outcome = seed_standard_application_content(&seeded.state, seeded.workspace_id)
            .await
            .expect("re-seeding the catalogue");
        assert_eq!(outcome.rows, 0, "a seeded catalogue inserts nothing new");
        assert_eq!(
            outcome.deferred, 0,
            "a seeded catalogue changes no deferred link"
        );
        assert_eq!(
            outcome.existing,
            catalogue_total().await,
            "every catalogue row is recognised as already present"
        );
        assert!(
            !outcome.role_linked,
            "an already linked application role is left alone"
        );

        let version_after: (i32,) =
            sqlx::query_as("SELECT \"metadataVersion\" FROM core.\"workspace\" WHERE id = $1")
                .bind(seeded.workspace_id)
                .fetch_one(&seeded.state.core_pool)
                .await
                .expect("reading the metadata version after the re-seed");
        assert_eq!(
            version_after.0, version_before.0,
            "a re-seed that changes nothing leaves the metadata version alone"
        );

        drop_workspace(&seeded).await;
    }

    #[tokio::test]
    async fn catalogue_seeding_aborts_when_the_admin_role_is_absent() {
        let Ok(url) = std::env::var("NUDGE_TEST_DATABASE_URL") else {
            return;
        };
        let _guard = DB_TEST_LOCK.lock().await;
        let seeded = seeded_workspace(&url)
            .await
            .expect("seeded admin role workspace");
        let application_id = standard_application_id(&seeded.state, seeded.workspace_id).await;
        let admin_role_identifier = Uuid::parse_str(STANDARD_ADMIN_ROLE_UNIVERSAL_IDENTIFIER)
            .expect("standard admin role identifier");

        let views_before: (i64,) = sqlx::query_as(
            "SELECT count(*) FROM core.\"view\" WHERE \"workspaceId\" = $1 AND \"applicationId\" = $2",
        )
        .bind(seeded.workspace_id)
        .bind(application_id)
        .fetch_one(&seeded.state.core_pool)
        .await
        .expect("counting seeded views");
        let version_before: (i32,) =
            sqlx::query_as("SELECT \"metadataVersion\" FROM core.\"workspace\" WHERE id = $1")
                .bind(seeded.workspace_id)
                .fetch_one(&seeded.state.core_pool)
                .await
                .expect("reading the metadata version");

        let mut cleanup = seeded
            .state
            .core_pool
            .begin()
            .await
            .expect("clearing the admin role");
        let (role_id,): (Uuid,) = sqlx::query_as(
            "SELECT id FROM core.\"role\" WHERE \"workspaceId\" = $1 \
             AND \"universalIdentifier\" = $2",
        )
        .bind(seeded.workspace_id)
        .bind(admin_role_identifier)
        .fetch_one(&mut *cleanup)
        .await
        .expect("the admin role row");
        sqlx::query(
            "UPDATE core.\"application\" SET \"defaultRoleId\" = NULL, \"requestedRoleId\" = NULL \
             WHERE \"workspaceId\" = $1",
        )
        .bind(seeded.workspace_id)
        .execute(&mut *cleanup)
        .await
        .expect("clearing the application role links");
        sqlx::query("DELETE FROM core.\"roleTarget\" WHERE \"roleId\" = $1")
            .bind(role_id)
            .execute(&mut *cleanup)
            .await
            .expect("clearing the admin role targets");
        let removed = sqlx::query("DELETE FROM core.\"role\" WHERE id = $1")
            .bind(role_id)
            .execute(&mut *cleanup)
            .await
            .expect("removing the admin role");
        cleanup
            .commit()
            .await
            .expect("committed admin role removal");
        assert_eq!(
            removed.rows_affected(),
            1,
            "the seeded workspace held exactly one admin role"
        );

        let error = seed_standard_application_content(&seeded.state, seeded.workspace_id)
            .await
            .expect_err("seeding without the admin role must fail closed");
        assert_eq!(
            error.code, "STANDARD_APPLICATION_CONTENT_SEED_FAILED",
            "the abort carries the catalogue seeding error code"
        );
        assert!(
            error.message.contains("core.role")
                && error
                    .message
                    .contains(STANDARD_ADMIN_ROLE_UNIVERSAL_IDENTIFIER),
            "the abort names the missing admin role: {}",
            error.message
        );

        let views_after: (i64,) = sqlx::query_as(
            "SELECT count(*) FROM core.\"view\" WHERE \"workspaceId\" = $1 AND \"applicationId\" = $2",
        )
        .bind(seeded.workspace_id)
        .bind(application_id)
        .fetch_one(&seeded.state.core_pool)
        .await
        .expect("counting views after the abort");
        assert_eq!(
            views_after.0, views_before.0,
            "an aborted seed leaves the catalogue untouched"
        );

        let version_after: (i32,) =
            sqlx::query_as("SELECT \"metadataVersion\" FROM core.\"workspace\" WHERE id = $1")
                .bind(seeded.workspace_id)
                .fetch_one(&seeded.state.core_pool)
                .await
                .expect("reading the metadata version after the abort");
        assert_eq!(
            version_after.0, version_before.0,
            "an aborted seed leaves the metadata version alone"
        );

        let unlinked: (i64,) = sqlx::query_as(
            "SELECT count(*) FROM core.\"application\" WHERE \"workspaceId\" = $1 \
             AND \"defaultRoleId\" IS NOT NULL",
        )
        .bind(seeded.workspace_id)
        .fetch_one(&seeded.state.core_pool)
        .await
        .expect("counting relinked applications");
        assert_eq!(
            unlinked.0, 0,
            "an aborted seed never links a role that is not there"
        );

        drop_workspace(&seeded).await;
    }

    #[tokio::test]
    async fn catalogue_seeding_refuses_a_row_owned_by_another_application() {
        let Ok(url) = std::env::var("NUDGE_TEST_DATABASE_URL") else {
            return;
        };
        let _guard = DB_TEST_LOCK.lock().await;
        let seeded = seeded_workspace(&url)
            .await
            .expect("seeded ownership workspace");
        let application_id = standard_application_id(&seeded.state, seeded.workspace_id).await;
        let (custom_application_id,): (Uuid,) = sqlx::query_as(
            "SELECT \"workspaceCustomApplicationId\" FROM core.\"workspace\" WHERE id = $1",
        )
        .bind(seeded.workspace_id)
        .fetch_one(&seeded.state.core_pool)
        .await
        .expect("the workspace custom application");
        let row = definitions_for("view")
            .rows
            .first()
            .expect("the catalogue holds views");
        let identifier =
            parse_identifier("universalIdentifier", row.universal_identifier).expect("view uid");

        let moved = sqlx::query(
            "UPDATE core.\"view\" SET \"applicationId\" = $3 WHERE \"workspaceId\" = $1 \
             AND \"universalIdentifier\" = $2",
        )
        .bind(seeded.workspace_id)
        .bind(identifier)
        .bind(custom_application_id)
        .execute(&seeded.state.core_pool)
        .await
        .expect("handing a catalogue view to the custom application");
        assert_eq!(moved.rows_affected(), 1, "the view row is present");

        let error = seed_standard_application_content(&seeded.state, seeded.workspace_id)
            .await
            .expect_err("a foreign application must not satisfy a catalogue row");
        assert!(
            error.message.contains("belongs to application")
                && error.message.contains(&custom_application_id.to_string()),
            "the abort names the occupying application: {}",
            error.message
        );

        let still_standard: (Uuid,) = sqlx::query_as(
            "SELECT \"applicationId\" FROM core.\"view\" WHERE \"workspaceId\" = $1 \
             AND \"universalIdentifier\" = $2",
        )
        .bind(seeded.workspace_id)
        .bind(identifier)
        .fetch_one(&seeded.state.core_pool)
        .await
        .expect("the view row after the abort");
        assert_eq!(
            still_standard.0, custom_application_id,
            "the aborted seed leaves the disputed row with its owner"
        );

        let restored = sqlx::query(
            "UPDATE core.\"view\" SET \"applicationId\" = $3 WHERE \"workspaceId\" = $1 \
             AND \"universalIdentifier\" = $2",
        )
        .bind(seeded.workspace_id)
        .bind(identifier)
        .bind(application_id)
        .execute(&seeded.state.core_pool)
        .await
        .expect("returning the catalogue view");
        assert_eq!(
            restored.rows_affected(),
            1,
            "the view returns to the catalogue"
        );

        let outcome = seed_standard_application_content(&seeded.state, seeded.workspace_id)
            .await
            .expect("seeding once the row is standard again");
        assert_eq!(
            outcome.rows, 0,
            "the restored row counts as already present"
        );

        drop_workspace(&seeded).await;
    }

    #[tokio::test]
    async fn catalogue_row_identifiers_follow_the_workspace_seeded_scheme() {
        let Ok(url) = std::env::var("NUDGE_TEST_DATABASE_URL") else {
            return;
        };
        let _guard = DB_TEST_LOCK.lock().await;
        let seeded = seeded_workspace(&url)
            .await
            .expect("seeded identifier workspace");
        let application_id = standard_application_id(&seeded.state, seeded.workspace_id).await;

        for table in seeded_tables() {
            let stored =
                table_rows(&seeded.state, seeded.workspace_id, application_id, table).await;

            for row in table.rows {
                let identifier =
                    parse_identifier("universalIdentifier", row.universal_identifier).expect("uid");
                let expected =
                    seeded_metadata_id(seeded.workspace_id, table.metadata_name, identifier);
                assert!(
                    stored
                        .iter()
                        .any(|(stored_uid, stored_id)| *stored_uid == identifier
                            && *stored_id == expected),
                    "core.{} row {} keeps the derived identifier",
                    table.metadata_name,
                    row.universal_identifier
                );
            }
        }

        drop_workspace(&seeded).await;
    }

    #[tokio::test]
    async fn catalogue_seeding_preserves_custom_rows_and_recovers_after_a_retry() {
        let Ok(url) = std::env::var("NUDGE_TEST_DATABASE_URL") else {
            return;
        };
        let _guard = DB_TEST_LOCK.lock().await;
        let seeded = seeded_workspace(&url)
            .await
            .expect("seeded custom row workspace");
        let pool = seeded.state.core_pool.clone();
        let application_id = standard_application_id(&seeded.state, seeded.workspace_id).await;
        let custom_application_id: (Uuid,) = sqlx::query_as(
            "SELECT \"workspaceCustomApplicationId\" FROM core.\"workspace\" WHERE id = $1",
        )
        .bind(seeded.workspace_id)
        .fetch_one(&pool)
        .await
        .expect("the custom application row");

        let custom_role = Uuid::new_v4();
        let custom_role_uid = Uuid::new_v4();
        let custom_view = Uuid::new_v4();
        let custom_view_uid = Uuid::new_v4();
        let object_id: (Uuid,) = sqlx::query_as(
            "SELECT id FROM core.\"objectMetadata\" WHERE \"workspaceId\" = $1 \
             AND \"universalIdentifier\" = '20202020-bd3d-4c60-8dca-571c71d4447a'",
        )
        .bind(seeded.workspace_id)
        .fetch_one(&pool)
        .await
        .expect("the company object row");

        let mut fixture = pool.begin().await.expect("custom row fixture");
        sqlx::query(
            "INSERT INTO core.\"role\" (id, \"universalIdentifier\", label, \"applicationId\", \
             \"workspaceId\") VALUES ($1, $2, 'Custom Reviewer', $3, $4)",
        )
        .bind(custom_role)
        .bind(custom_role_uid)
        .bind(custom_application_id.0)
        .bind(seeded.workspace_id)
        .execute(&mut *fixture)
        .await
        .expect("inserting the custom role");
        sqlx::query(
            "INSERT INTO core.view (id, \"universalIdentifier\", name, \"objectMetadataId\", icon, \
             \"workspaceId\", \"applicationId\") VALUES ($1, $2, 'Custom Shortlist', $3, \
             'IconStar', $4, $5)",
        )
        .bind(custom_view)
        .bind(custom_view_uid)
        .bind(object_id.0)
        .bind(seeded.workspace_id)
        .bind(application_id)
        .execute(&mut *fixture)
        .await
        .expect("inserting the custom view");
        fixture.commit().await.expect("committing custom rows");

        for _ in 0..2 {
            let outcome = seed_standard_application_content(&seeded.state, seeded.workspace_id)
                .await
                .expect("re-running catalogue seeding");
            assert_eq!(outcome.rows, 0, "seeding is idempotent");
        }

        let preserved: (i64, i64) = sqlx::query_as(
            "SELECT (SELECT count(*) FROM core.\"role\" WHERE id = $1 AND label = 'Custom Reviewer'), \
                    (SELECT count(*) FROM core.view WHERE id = $2 AND name = 'Custom Shortlist')",
        )
        .bind(custom_role)
        .bind(custom_view)
        .fetch_one(&pool)
        .await
        .expect("checking the custom rows");
        assert_eq!(preserved, (1, 1), "custom rows survive catalogue seeding");

        let mut sweep = pool.begin().await.expect("content sweep");
        for table in seeded_tables().rev() {
            let catalogue = catalogue_identifiers(table);
            let sql = format!(
                "DELETE FROM core.\"{}\" WHERE \"workspaceId\" = $1 AND \"applicationId\" = $2 \
                 AND \"universalIdentifier\" = ANY($3::uuid[])",
                table.metadata_name
            );
            sqlx::query(sqlx::AssertSqlSafe(sql))
                .bind(seeded.workspace_id)
                .bind(application_id)
                .bind(catalogue)
                .execute(&mut *sweep)
                .await
                .unwrap_or_else(|error| panic!("clearing core.{}: {error}", table.metadata_name));
        }
        sweep.commit().await.expect("committing the sweep");

        let outcome =
            crate::standard_objects::seed_standard_objects(&seeded.state, seeded.workspace_id)
                .await
                .expect("the retry path re-seeds content");
        assert!(!outcome.seeded, "the workspace is already object-seeded");
        assert!(
            outcome.content.rows > 0,
            "the retry re-creates catalogue rows"
        );

        let mut restored = 0_usize;
        for table in seeded_tables() {
            let rows = table_rows(&seeded.state, seeded.workspace_id, application_id, table).await;
            assert_eq!(
                rows.len(),
                table.rows.len(),
                "core.{} is restored by the retry",
                table.metadata_name
            );
            restored += rows.len();
        }
        assert_eq!(
            restored,
            catalogue_total().await,
            "the retry restores all rows"
        );

        let preserved: (i64, i64) = sqlx::query_as(
            "SELECT (SELECT count(*) FROM core.\"role\" WHERE id = $1), \
                    (SELECT count(*) FROM core.view WHERE id = $2)",
        )
        .bind(custom_role)
        .bind(custom_view)
        .fetch_one(&pool)
        .await
        .expect("rechecking the custom rows");
        assert_eq!(preserved, (1, 1), "the retry keeps custom rows");

        drop_workspace(&seeded).await;
    }

    #[tokio::test]
    async fn a_catalogue_row_stored_under_another_identifier_keeps_that_identifier() {
        let Ok(url) = std::env::var("NUDGE_TEST_DATABASE_URL") else {
            return;
        };
        let _guard = DB_TEST_LOCK.lock().await;
        let seeded = seeded_workspace(&url)
            .await
            .expect("seeded re-keyed workspace");
        let pool = seeded.state.core_pool.clone();
        let views = definitions_for("view");
        let fields = definitions_for("viewField");
        let view = views
            .rows
            .iter()
            .find(|candidate| {
                fields
                    .rows
                    .iter()
                    .any(|field| row_references(field, "viewId", candidate.universal_identifier))
            })
            .expect("a catalogue view that owns fields");
        let expected_fields: Vec<Uuid> = fields
            .rows
            .iter()
            .filter(|field| row_references(field, "viewId", view.universal_identifier))
            .map(|field| {
                parse_identifier("universalIdentifier", field.universal_identifier).expect("uid")
            })
            .collect();
        let derived = seeded_metadata_id(
            seeded.workspace_id,
            "view",
            parse_identifier("universalIdentifier", view.universal_identifier).expect("uid"),
        );
        let stored = Uuid::new_v4();

        let mut fixture = pool.begin().await.expect("re-keying fixture");
        let cascaded = sqlx::query(
            "WITH removed AS (DELETE FROM core.view WHERE \"workspaceId\" = $1 AND id = $2 \
             RETURNING *) INSERT INTO core.view SELECT * FROM removed",
        )
        .bind(seeded.workspace_id)
        .bind(derived)
        .execute(&mut *fixture)
        .await
        .expect("moving the catalogue view out and back so its fields cascade away");
        assert_eq!(
            cascaded.rows_affected(),
            1,
            "the catalogue view is replaced"
        );
        let rekeyed =
            sqlx::query("UPDATE core.view SET id = $3 WHERE \"workspaceId\" = $1 AND id = $2")
                .bind(seeded.workspace_id)
                .bind(derived)
                .bind(stored)
                .execute(&mut *fixture)
                .await
                .expect("re-keying the catalogue view");
        assert_eq!(
            rekeyed.rows_affected(),
            1,
            "the catalogue view takes a new key"
        );
        fixture.commit().await.expect("committing the re-key");

        let outcome = seed_standard_application_content(&seeded.state, seeded.workspace_id)
            .await
            .expect("seeding against a re-keyed catalogue row");
        assert!(
            outcome.rows > 0 && outcome.existing > 0,
            "the re-keyed row is reused while its cascade is rebuilt: {outcome:?}"
        );

        let links: (Option<Uuid>, i64, i64) = sqlx::query_as(
            "SELECT (SELECT id FROM core.view WHERE \"workspaceId\" = $1 AND \"universalIdentifier\" = $2), \
                   (SELECT count(*) FROM core.\"viewField\" \
                    WHERE \"workspaceId\" = $1 AND \"viewId\" = $3 \
                    AND \"universalIdentifier\" = ANY($5::uuid[])), \
                   (SELECT count(*) FROM core.\"viewField\" \
                    WHERE \"workspaceId\" = $1 AND \"viewId\" = $4)",
        )
        .bind(seeded.workspace_id)
        .bind(parse_identifier("universalIdentifier", view.universal_identifier).expect("uid"))
        .bind(stored)
        .bind(derived)
        .bind(expected_fields.clone())
        .fetch_one(&pool)
        .await
        .expect("checking the re-keyed links");

        assert_eq!(
            links.0,
            Some(stored),
            "the stored identifier is never overwritten"
        );
        assert_eq!(
            links.1,
            expected_fields.len() as i64,
            "the catalogue fields are linked to the stored row"
        );
        assert_eq!(
            links.2, 0,
            "no row is linked to the derived identifier that was never stored"
        );

        let again = seed_standard_application_content(&seeded.state, seeded.workspace_id)
            .await
            .expect("seeding a second time after the re-key");
        assert_eq!(again.rows, 0, "the re-keyed catalogue is complete");

        drop_workspace(&seeded).await;
    }

    #[tokio::test]
    async fn catalogue_seeding_aborts_when_a_reference_cannot_be_resolved() {
        let Ok(url) = std::env::var("NUDGE_TEST_DATABASE_URL") else {
            return;
        };
        let _guard = DB_TEST_LOCK.lock().await;
        let seeded = seeded_workspace(&url)
            .await
            .expect("seeded abort workspace");
        let pool = seeded.state.core_pool.clone();
        let views = definitions_for("view");
        let menus = definitions_for("navigationMenuItem");
        let view = views.rows.first().expect("a catalogue view");
        let object_uid =
            referenced_identifier(view, "objectMetadataId").expect("a catalogue object reference");
        let object_identifier =
            parse_identifier("objectMetadataUniversalIdentifier", object_uid).expect("uid");
        let unrelated = Uuid::new_v4();

        let mut fixture = pool.begin().await.expect("reference removal fixture");
        let renamed = sqlx::query(
            "UPDATE core.\"objectMetadata\" SET \"universalIdentifier\" = $3 \
             WHERE \"workspaceId\" = $1 AND \"universalIdentifier\" = $2",
        )
        .bind(seeded.workspace_id)
        .bind(object_identifier)
        .bind(unrelated)
        .execute(&mut *fixture)
        .await
        .expect("hiding the referenced object row");
        assert_eq!(renamed.rows_affected(), 1, "the object row leaves the uid");
        let wiped =
            sqlx::query("DELETE FROM core.\"navigationMenuItem\" WHERE \"workspaceId\" = $1")
                .bind(seeded.workspace_id)
                .execute(&mut *fixture)
                .await
                .expect("clearing the menu catalogue");
        assert_eq!(
            wiped.rows_affected(),
            menus.rows.len() as u64,
            "the menu catalogue is cleared so a committed partial seed would be visible"
        );
        fixture.commit().await.expect("committing the removal");

        let error = seed_standard_application_content(&seeded.state, seeded.workspace_id)
            .await
            .expect_err("an unresolved reference must fail the seed");

        assert_eq!(
            error.code, "STANDARD_APPLICATION_CONTENT_SEED_FAILED",
            "{}",
            error.message
        );
        assert!(
            error.message.contains("core.objectMetadata"),
            "the error names the missing table: {}",
            error.message
        );
        assert!(
            error.message.contains(object_uid),
            "the error names the missing row: {}",
            error.message
        );
        assert!(
            error.message.contains(&format!(
                "core.view row {} needs a core.objectMetadata row",
                view.universal_identifier
            )),
            "the error names the blocked row: {}",
            error.message
        );

        let (leftover_menus,): (i64,) = sqlx::query_as(
            "SELECT count(*) FROM core.\"navigationMenuItem\" WHERE \"workspaceId\" = $1",
        )
        .bind(seeded.workspace_id)
        .fetch_one(&pool)
        .await
        .expect("checking the aborted seed");
        assert_eq!(
            leftover_menus, 0,
            "the aborted seed commits no rows for the tables it reached after the blocked one"
        );

        drop_workspace(&seeded).await;
    }

    const BASELINE_MANAGED_COLUMNS: &[&str] = &[
        "universalIdentifier",
        "workspaceId",
        "applicationId",
        "createdAt",
        "updatedAt",
    ];

    fn baseline_catalogue() -> serde_json::Map<String, serde_json::Value> {
        let path = format!(
            "{}/../../baseline/standard-application-content-2.61.0.json",
            env!("CARGO_MANIFEST_DIR")
        );
        let text = std::fs::read_to_string(path).expect("the committed catalogue baseline");
        let document: serde_json::Value =
            serde_json::from_str(&text).expect("the catalogue baseline is json");

        document["tables"]
            .as_object()
            .expect("the baseline tables map")
            .clone()
    }

    fn baseline_rows<'a>(
        tables: &'a serde_json::Map<String, serde_json::Value>,
        metadata_name: &str,
    ) -> &'a Vec<serde_json::Value> {
        tables
            .get(metadata_name)
            .and_then(serde_json::Value::as_array)
            .unwrap_or_else(|| panic!("the baseline has no core.{metadata_name} rows"))
    }

    fn baseline_row(
        tables: &serde_json::Map<String, serde_json::Value>,
        metadata_name: &str,
        universal_identifier: &str,
    ) -> serde_json::Map<String, serde_json::Value> {
        baseline_rows(tables, metadata_name)
            .iter()
            .filter_map(serde_json::Value::as_object)
            .find(|row| row["universalIdentifier"].as_str() == Some(universal_identifier))
            .unwrap_or_else(|| {
                panic!("the baseline has no core.{metadata_name} row {universal_identifier}")
            })
            .clone()
    }

    fn baseline_key(column_name: &str, is_reference: bool) -> String {
        if is_reference {
            let prefix = column_name
                .strip_suffix("Id")
                .unwrap_or_else(|| panic!("{} is not a reference column", column_name));

            return format!("{prefix}UniversalIdentifier");
        }

        column_name.to_string()
    }

    fn string_list(value: &serde_json::Value) -> Option<Vec<String>> {
        value.as_array().map(|items| {
            items
                .iter()
                .filter_map(serde_json::Value::as_str)
                .map(str::to_string)
                .collect()
        })
    }

    fn baseline_holds(stored: &serde_json::Value, value: &StandardApplicationValue) -> bool {
        match value {
            StandardApplicationValue::Text(expected) | StandardApplicationValue::Uuid(expected) => {
                stored.as_str() == Some(expected)
            }
            StandardApplicationValue::Boolean(expected) => stored.as_bool() == Some(*expected),
            StandardApplicationValue::Float(expected) => stored.as_f64() == Some(*expected),
            StandardApplicationValue::Integer(expected) => {
                stored.as_i64() == Some(i64::from(*expected))
            }
            StandardApplicationValue::Json(expected) => {
                serde_json::from_str::<serde_json::Value>(expected)
                    .map(|parsed| parsed == *stored)
                    .unwrap_or(false)
            }
            StandardApplicationValue::TextList(items)
            | StandardApplicationValue::UuidList(items) => {
                string_list(stored) == Some(items.iter().map(|item| item.to_string()).collect())
            }
            StandardApplicationValue::Reference(_) => false,
        }
    }

    fn array_literal(items: &[serde_json::Value]) -> String {
        let rendered = items
            .iter()
            .map(|item| {
                let value = item
                    .as_str()
                    .unwrap_or_else(|| panic!("{} is not a text array item", item));

                format!("\"{}\"", value.replace('\\', "\\\\").replace('"', "\\\""))
            })
            .collect::<Vec<_>>()
            .join(",");

        format!("{{{rendered}}}")
    }

    type ColumnGroups<'a> = BTreeMap<&'a str, (Compare, Vec<(Uuid, String)>)>;

    fn want_text(stored: &serde_json::Value) -> String {
        match stored {
            serde_json::Value::Array(items) => array_literal(items),
            serde_json::Value::String(value) => value.clone(),
            other => other.to_string(),
        }
    }

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    enum Compare {
        Scalar,
        Number,
        Boolean,
        Json,
        JsonText,
        Array(&'static str),
        Reference(&'static str),
    }

    fn value_kind(value: &StandardApplicationValue) -> &'static str {
        match value {
            StandardApplicationValue::Text(_) => "text",
            StandardApplicationValue::Uuid(_) => "uuid",
            StandardApplicationValue::Boolean(_) => "boolean",
            StandardApplicationValue::Float(_) => "float",
            StandardApplicationValue::Integer(_) => "integer",
            StandardApplicationValue::Json(_) => "json",
            StandardApplicationValue::TextList(_) => "text list",
            StandardApplicationValue::UuidList(_) => "uuid list",
            StandardApplicationValue::Reference(_) => "reference",
        }
    }

    fn compare_for(
        cast: &'static str,
        stored: &serde_json::Value,
        value: &StandardApplicationValue,
    ) -> Compare {
        if let StandardApplicationValue::Reference(target) = value {
            return Compare::Reference(target.metadata_name);
        }
        if cast.ends_with("[]") {
            return Compare::Array(cast);
        }
        if cast == "::jsonb" {
            if stored.is_string() {
                return Compare::JsonText;
            }

            return Compare::Json;
        }
        if stored.is_number() {
            return Compare::Number;
        }
        if stored.is_boolean() {
            return Compare::Boolean;
        }

        Compare::Scalar
    }

    fn predicate(compare: &Compare, column: &str) -> String {
        match compare {
            Compare::Scalar => format!("v.\"{column}\"::text IS DISTINCT FROM e.want"),
            Compare::Number => format!("v.\"{column}\"::float8 IS DISTINCT FROM e.want::float8"),
            Compare::Boolean => format!("v.\"{column}\" IS DISTINCT FROM e.want::boolean"),
            Compare::Json => format!("v.\"{column}\"::text IS DISTINCT FROM e.want::jsonb::text"),
            Compare::JsonText => {
                format!("v.\"{column}\" IS DISTINCT FROM to_jsonb(e.want::text)")
            }
            Compare::Array(cast) => {
                format!("v.\"{column}\"::text IS DISTINCT FROM e.want{cast}::text")
            }
            Compare::Reference(target) => format!(
                "v.\"{column}\" IS DISTINCT FROM (SELECT t.id FROM core.\"{target}\" t \
                 WHERE t.\"workspaceId\" = $1 AND t.\"universalIdentifier\" = e.want::uuid)"
            ),
        }
    }

    async fn workspace_resolved(
        state: &AppState,
        workspace_id: Uuid,
        text: &str,
    ) -> Result<String, sqlx::Error> {
        let markers = nested_markers(text).expect("baseline nested markers");
        if markers.is_empty() {
            return Ok(text.to_string());
        }

        let mut resolved = String::with_capacity(text.len());
        let mut cursor = 0_usize;

        for marker in markers {
            let rows: Vec<(Uuid,)> = sqlx::query_as(sqlx::AssertSqlSafe(format!(
                "SELECT id FROM core.\"{}\" WHERE \"workspaceId\" = $1 \
                 AND \"universalIdentifier\" = $2",
                marker.metadata_name
            )))
            .bind(workspace_id)
            .bind(
                Uuid::parse_str(marker.universal_identifier)
                    .expect("nested marker universal identifier"),
            )
            .fetch_all(&state.core_pool)
            .await?;

            let (row_id,) = rows.first().copied().unwrap_or_else(|| {
                panic!(
                    "core.{} row {} is absent from the seeded workspace",
                    marker.metadata_name, marker.universal_identifier
                )
            });

            resolved.push_str(&text[cursor..marker.start]);
            resolved.push_str(&row_id.to_string());
            cursor = marker.end;
        }

        resolved.push_str(&text[cursor..]);
        Ok(resolved)
    }

    fn is_catalogue_table(metadata_name: &str) -> bool {
        STANDARD_APPLICATION_TABLES
            .iter()
            .any(|table| table.metadata_name == metadata_name)
    }

    fn definition_column_total() -> usize {
        STANDARD_APPLICATION_TABLES
            .iter()
            .map(|table| {
                table
                    .rows
                    .iter()
                    .map(|row| row.columns.len())
                    .sum::<usize>()
                    + table.deferred.len()
            })
            .sum()
    }

    fn seeded_column_total() -> usize {
        seeded_tables()
            .map(|table| {
                table
                    .rows
                    .iter()
                    .map(|row| row.columns.len())
                    .sum::<usize>()
                    + table.deferred.len()
            })
            .sum()
    }

    fn baseline_column_total(tables: &serde_json::Map<String, serde_json::Value>) -> usize {
        tables
            .values()
            .filter_map(serde_json::Value::as_array)
            .flat_map(|rows| rows.iter())
            .filter_map(serde_json::Value::as_object)
            .map(|row| {
                row.iter()
                    .filter(|(key, value)| {
                        !BASELINE_MANAGED_COLUMNS.contains(&key.as_str()) && !value.is_null()
                    })
                    .count()
            })
            .sum()
    }

    #[test]
    fn the_generated_definitions_match_the_baseline_catalogue() {
        let tables = baseline_catalogue();
        let mut emitted_total = 0_usize;

        for table in STANDARD_APPLICATION_TABLES {
            assert_eq!(
                baseline_rows(&tables, table.metadata_name).len(),
                table.rows.len(),
                "core.{} holds a different number of rows than the baseline",
                table.metadata_name
            );

            let mut deferred_keys: HashMap<&str, Vec<String>> = HashMap::new();
            for deferred in table.deferred {
                deferred_keys
                    .entry(deferred.row_universal_identifier)
                    .or_default()
                    .push(baseline_key(deferred.name, true));
            }

            for row in table.rows {
                let baseline = baseline_row(&tables, table.metadata_name, row.universal_identifier);
                let mut emitted: Vec<String> = Vec::with_capacity(row.columns.len());

                for column in row.columns {
                    let is_reference =
                        matches!(column.value, StandardApplicationValue::Reference(_));
                    let key = baseline_key(column.name, is_reference);
                    assert!(
                        !emitted.contains(&key),
                        "core.{}.{} is emitted twice for {}",
                        table.metadata_name,
                        column.name,
                        row.universal_identifier
                    );
                    emitted.push(key.clone());

                    let stored = baseline.get(&key).unwrap_or_else(|| {
                        panic!(
                            "core.{}.{} is not part of the baseline row {}",
                            table.metadata_name, column.name, row.universal_identifier
                        )
                    });
                    match &column.value {
                        StandardApplicationValue::Reference(reference) => {
                            assert_eq!(
                                stored.as_str(),
                                Some(reference.universal_identifier),
                                "core.{}.{} should point at the baseline target",
                                table.metadata_name,
                                column.name
                            );
                            assert!(
                                !is_catalogue_table(reference.metadata_name)
                                    || baseline_rows(&tables, reference.metadata_name)
                                        .iter()
                                        .filter_map(serde_json::Value::as_object)
                                        .any(|target| target["universalIdentifier"].as_str()
                                            == Some(reference.universal_identifier)),
                                "core.{} references an unknown {} row {}",
                                table.metadata_name,
                                reference.metadata_name,
                                reference.universal_identifier
                            );
                        }
                        other => assert!(
                            baseline_holds(stored, other),
                            "core.{}.{} of {} is a {} in the definitions and {stored} in the baseline",
                            table.metadata_name,
                            column.name,
                            row.universal_identifier,
                            value_kind(other)
                        ),
                    }
                }

                let deferred = deferred_keys
                    .get(row.universal_identifier)
                    .cloned()
                    .unwrap_or_default();

                for (key, stored) in &baseline {
                    if BASELINE_MANAGED_COLUMNS.contains(&key.as_str()) || stored.is_null() {
                        continue;
                    }
                    assert!(
                        emitted.contains(key) || deferred.contains(key),
                        "core.{} row {} drops the baseline column {key}",
                        table.metadata_name,
                        row.universal_identifier
                    );
                }

                emitted_total += row.columns.len();
            }

            for deferred in table.deferred {
                let key = baseline_key(deferred.name, true);
                let baseline = baseline_row(
                    &tables,
                    table.metadata_name,
                    deferred.row_universal_identifier,
                );
                assert_eq!(
                    baseline[&key].as_str(),
                    Some(deferred.target_universal_identifier),
                    "the deferred core.{}.{} of {} should match the baseline",
                    table.metadata_name,
                    deferred.name,
                    deferred.row_universal_identifier
                );
                emitted_total += 1;
            }
        }

        assert_eq!(
            emitted_total,
            baseline_column_total(&tables),
            "the definitions emit every baseline column"
        );
        assert_eq!(
            emitted_total,
            definition_column_total(),
            "the baseline columns are the emitted columns"
        );
    }

    #[tokio::test]
    async fn the_seeded_catalogue_columns_match_the_baseline_fixture() {
        let Ok(url) = std::env::var("NUDGE_TEST_DATABASE_URL") else {
            return;
        };
        let _guard = DB_TEST_LOCK.lock().await;
        let seeded = seeded_workspace(&url)
            .await
            .expect("seeded catalogue workspace");
        let tables = baseline_catalogue();
        let mut compared = 0_usize;
        let mut drift: Vec<String> = Vec::new();

        for table in seeded_tables() {
            let mut groups: ColumnGroups = BTreeMap::new();

            for row in table.rows {
                let identifier =
                    parse_identifier("universalIdentifier", row.universal_identifier).expect("uid");
                let baseline = baseline_row(&tables, table.metadata_name, row.universal_identifier);

                for column in row.columns {
                    let is_reference =
                        matches!(column.value, StandardApplicationValue::Reference(_));
                    let key = baseline_key(column.name, is_reference);
                    let stored = &baseline[&key];
                    let compare = compare_for(column.cast, stored, &column.value);
                    let want = want_text(stored);
                    let want = workspace_resolved(&seeded.state, seeded.workspace_id, &want)
                        .await
                        .unwrap_or_else(|error| {
                            panic!(
                                "resolving nested identifiers for core {}.{}: {error}",
                                table.metadata_name, column.name
                            )
                        });

                    groups
                        .entry(column.name)
                        .or_insert_with(|| (compare, Vec::new()))
                        .1
                        .push((identifier, want));
                }
            }

            for deferred in table.deferred {
                let identifier =
                    parse_identifier("universalIdentifier", deferred.row_universal_identifier)
                        .expect("deferred row identifier");
                let baseline = baseline_row(
                    &tables,
                    table.metadata_name,
                    deferred.row_universal_identifier,
                );
                let stored = &baseline[&baseline_key(deferred.name, true)];

                groups
                    .entry(deferred.name)
                    .or_insert_with(|| {
                        (
                            Compare::Reference(deferred.target_metadata_name),
                            Vec::new(),
                        )
                    })
                    .1
                    .push((identifier, want_text(stored)));
            }

            for (column, (compare, pairs)) in &groups {
                let identifiers = pairs.iter().map(|(uid, _)| *uid).collect::<Vec<_>>();
                let wants = pairs
                    .iter()
                    .map(|(_, want)| want.clone())
                    .collect::<Vec<_>>();
                let sql = format!(
                    "SELECT e.uid FROM (SELECT unnest($2::uuid[]) AS uid, unnest($3::text[]) AS want) e \
                     JOIN core.\"{table}\" v ON v.\"universalIdentifier\" = e.uid AND v.\"workspaceId\" = $1 \
                     WHERE {predicate}",
                    table = table.metadata_name,
                    predicate = predicate(compare, column)
                );

                let mismatched: Vec<(Uuid,)> = sqlx::query_as(sqlx::AssertSqlSafe(sql))
                    .bind(seeded.workspace_id)
                    .bind(identifiers)
                    .bind(wants)
                    .fetch_all(&seeded.state.core_pool)
                    .await
                    .unwrap_or_else(|error| {
                        panic!(
                            "comparing core.{}.{column} with the baseline: {error}",
                            table.metadata_name
                        )
                    });

                for (uid,) in mismatched {
                    let want = pairs
                        .iter()
                        .find(|(row, _)| *row == uid)
                        .map(|(_, want)| want.clone())
                        .unwrap_or_default();
                    drift.push(format!(
                        "core.{}.{column} for {uid} should hold {want:?}",
                        table.metadata_name
                    ));
                }
                compared += pairs.len();
            }
        }

        drift.sort();
        assert!(
            drift.is_empty(),
            "the seeded catalogue drifts from the baseline fixture:\n{}",
            drift.join("\n")
        );

        assert_eq!(
            compared,
            seeded_column_total(),
            "every seeded column is compared against the baseline"
        );

        drop_workspace(&seeded).await;
    }

    #[tokio::test]
    async fn the_soft_delete_scope_matches_the_core_schema() {
        let Ok(url) = std::env::var("NUDGE_TEST_DATABASE_URL") else {
            return;
        };
        let _guard = DB_TEST_LOCK.lock().await;
        let state = AppState::connect(&crate::query::runner::test_support::test_config(url))
            .await
            .expect("connecting the core schema");

        let mut referenced: std::collections::BTreeSet<&'static str> =
            std::collections::BTreeSet::new();

        for table in STANDARD_APPLICATION_TABLES {
            for row in table.rows {
                for column in row.columns {
                    if let StandardApplicationValue::Reference(reference) = &column.value {
                        referenced.insert(reference.metadata_name);
                    }
                }
            }

            for deferred in table.deferred {
                referenced.insert(deferred.target_metadata_name);
            }
        }

        assert!(
            !referenced.is_empty(),
            "the catalogue references no metadata table to scope"
        );

        for metadata_name in referenced {
            let (has_deleted_at,): (bool,) = sqlx::query_as(
                "SELECT EXISTS (SELECT 1 FROM information_schema.columns \
                 WHERE table_schema = 'core' AND table_name = $1 \
                 AND column_name = 'deletedAt')",
            )
            .bind(metadata_name)
            .fetch_one(&state.core_pool)
            .await
            .expect("reading the core schema");

            assert_eq!(
                has_deleted_at,
                SOFT_DELETE_TABLES.contains(&metadata_name),
                "core.{metadata_name} {} a deletedAt column, so the soft delete scope is wrong",
                if has_deleted_at { "carries" } else { "lacks" }
            );
        }
    }

    #[tokio::test]
    async fn a_jsonb_string_scalar_is_seeded_as_a_string_scalar() {
        let Ok(url) = std::env::var("NUDGE_TEST_DATABASE_URL") else {
            return;
        };
        let _guard = DB_TEST_LOCK.lock().await;
        let seeded = seeded_workspace(&url)
            .await
            .expect("seeded catalogue workspace");
        let tables = baseline_catalogue();
        let table = definitions_for("viewFilter");
        let mut checked = 0_usize;
        let mut drift: Vec<String> = Vec::new();

        for row in table.rows {
            let column = row
                .columns
                .iter()
                .find(|candidate| candidate.name == "value")
                .unwrap_or_else(|| {
                    panic!(
                        "the viewFilter row {} has no value column",
                        row.universal_identifier
                    )
                });

            assert_eq!(
                column.cast, "::jsonb",
                "core.viewFilter.value is seeded through the jsonb cast"
            );

            let StandardApplicationValue::Json(payload) = column.value else {
                panic!(
                    "core.viewFilter.value for {} is seeded as {}",
                    row.universal_identifier,
                    value_kind(&column.value)
                );
            };

            let baseline = baseline_row(&tables, "viewFilter", row.universal_identifier);
            let captured = &baseline["value"];
            let captured_text = captured.as_str().unwrap_or_else(|| {
                panic!(
                    "the baseline holds core.viewFilter.value for {} as {captured}",
                    row.universal_identifier
                )
            });
            let encoded: serde_json::Value =
                serde_json::from_str(payload).expect("the seeded json payload parses");

            let (stored_kind, stored_text): (String, Option<String>) = sqlx::query_as(
                "SELECT jsonb_typeof(\"value\"), \"value\" #>> '{}' FROM core.\"viewFilter\" \
                 WHERE \"workspaceId\" = $1 AND \"universalIdentifier\" = $2",
            )
            .bind(seeded.workspace_id)
            .bind(
                parse_identifier("universalIdentifier", row.universal_identifier)
                    .expect("catalogue identifier"),
            )
            .fetch_one(&seeded.state.core_pool)
            .await
            .unwrap_or_else(|error| panic!("reading the seeded viewFilter row: {error}"));

            if encoded.is_string() != (stored_kind == "string") {
                drift.push(format!(
                    "core.viewFilter.value for {} stores {stored_kind} from the payload {payload}",
                    row.universal_identifier
                ));
            }
            if stored_text.as_deref() != Some(captured_text) {
                drift.push(format!(
                    "core.viewFilter.value for {} holds {stored_text:?} instead of {captured_text:?}",
                    row.universal_identifier
                ));
            }
            checked += 1;
        }

        assert!(
            checked >= table.rows.len(),
            "every captured viewFilter row carries a jsonb value"
        );
        drift.sort();
        assert!(
            drift.is_empty(),
            "the seeded jsonb scalars drift from the baseline:\n{}",
            drift.join("\n")
        );

        drop_workspace(&seeded).await;
    }

    #[test]
    fn no_reference_workspace_identifier_survives_the_generated_content() {
        let baseline_path = format!(
            "{}/../../baseline/standard-application-content-2.61.0.json",
            env!("CARGO_MANIFEST_DIR")
        );
        let baseline = std::fs::read_to_string(baseline_path)
            .expect("the committed catalogue baseline is readable");
        let captured: serde_json::Value =
            serde_json::from_str(&baseline).expect("the catalogue baseline is json");
        let nested = captured
            .get("nestedIdentifiers")
            .expect("the capture declares the nested identifiers it remapped");
        let reference_identifiers = nested["referenceIdentifiers"]
            .as_array()
            .expect("the capture lists the reference workspace identifiers");
        let declared_markers = nested["markers"]
            .as_array()
            .expect("the capture lists the markers it emitted");
        let counts = nested["counts"]
            .as_object()
            .expect("the capture tallies nested identifiers per column");

        assert!(
            !reference_identifiers.is_empty(),
            "the capture must declare the identifiers it remapped"
        );
        assert_eq!(
            reference_identifiers.len(),
            declared_markers.len(),
            "each reference identifier maps to exactly one marker"
        );

        let definitions = std::fs::read_to_string(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/src/standard_application/definitions.rs"
        ))
        .expect("the generated definitions are readable");

        for identifier in reference_identifiers {
            let raw = identifier.as_str().expect("a reference identifier is text");

            assert!(
                !definitions.contains(raw),
                "the reference workspace identifier {raw} survived into the generated definitions"
            );
        }

        let captured_occurrences: usize = counts
            .values()
            .filter_map(serde_json::Value::as_u64)
            .map(|count| count as usize)
            .sum();
        assert!(
            captured_occurrences > 0,
            "the capture tallied no nested ids"
        );
        assert_eq!(
            definitions.matches(NESTED_MARKER_PREFIX).count(),
            captured_occurrences,
            "every captured nested identifier reaches the definitions as a marker"
        );

        let mut found: HashSet<String> = HashSet::new();
        for table in STANDARD_APPLICATION_TABLES {
            for row in table.rows {
                for column in row.columns {
                    let text = match column.value {
                        StandardApplicationValue::Json(value)
                        | StandardApplicationValue::Text(value) => value,
                        _ => continue,
                    };

                    for marker in nested_markers(text).expect("well formed nested markers") {
                        assert!(
                            NESTED_REFERENCE_TABLES.contains(&marker.metadata_name),
                            "core.{} is not a declared nested reference table",
                            marker.metadata_name
                        );
                        found.insert(format!(
                            "{NESTED_MARKER_PREFIX}{}:{}{NESTED_MARKER_SUFFIX}",
                            marker.metadata_name, marker.universal_identifier
                        ));
                    }
                }
            }
        }

        let expected: HashSet<String> = declared_markers
            .iter()
            .filter_map(serde_json::Value::as_str)
            .map(str::to_string)
            .collect();
        assert_eq!(
            found, expected,
            "the definitions carry exactly the markers the capture declared"
        );
    }

    fn collect_reference_identifiers(value: &serde_json::Value, found: &mut Vec<Uuid>) {
        match value {
            serde_json::Value::Object(entries) => {
                for (key, item) in entries {
                    if key.ends_with("Id") {
                        if let Some(raw) = item.as_str() {
                            if let Ok(identifier) = Uuid::parse_str(raw) {
                                found.push(identifier);
                            }
                        }
                    }
                    collect_reference_identifiers(item, found);
                }
            }
            serde_json::Value::Array(items) => {
                for item in items {
                    collect_reference_identifiers(item, found);
                }
            }
            other => {
                if let Some(raw) = other.as_str() {
                    if raw.contains(NESTED_MARKER_PREFIX) {
                        panic!("a nested identifier marker reached the database: {raw}");
                    }
                }
            }
        }
    }

    #[tokio::test]
    async fn every_nested_identifier_of_a_seeded_widget_resolves_inside_the_workspace() {
        let Ok(url) = std::env::var("NUDGE_TEST_DATABASE_URL") else {
            return;
        };
        let _guard = DB_TEST_LOCK.lock().await;
        let seeded = seeded_workspace(&url)
            .await
            .expect("seeded catalogue workspace");

        let mut expected: HashMap<&'static str, usize> = HashMap::new();
        for row in definitions_for("pageLayoutWidget").rows {
            for column in row.columns {
                if let StandardApplicationValue::Json(text) = column.value {
                    for marker in nested_markers(text).expect("well formed nested markers") {
                        *expected.entry(marker.metadata_name).or_default() += 1;
                    }
                }
            }
        }
        assert!(
            !expected.is_empty(),
            "the catalogue carries nested identifiers that must be resolved"
        );

        let configurations: Vec<(Option<serde_json::Value>,)> = sqlx::query_as(
            "SELECT configuration FROM core.\"pageLayoutWidget\" WHERE \"workspaceId\" = $1",
        )
        .bind(seeded.workspace_id)
        .fetch_all(&seeded.state.core_pool)
        .await
        .expect("the seeded widget configurations");
        assert!(
            !configurations.is_empty(),
            "the standard application widgets are seeded"
        );

        let mut embedded: Vec<Uuid> = Vec::new();
        for (configuration,) in &configurations {
            if let Some(value) = configuration {
                collect_reference_identifiers(value, &mut embedded);
            }
        }
        assert!(
            !embedded.is_empty(),
            "the seeded widget configurations embed row identifiers"
        );

        let mut resolved: HashMap<&'static str, usize> = HashMap::new();
        for metadata_name in expected.keys() {
            let foreign: Vec<(Uuid,)> = sqlx::query_as(sqlx::AssertSqlSafe(format!(
                "SELECT id FROM core.\"{metadata_name}\" WHERE id = ANY($1::uuid[]) \
                 AND \"workspaceId\" <> $2"
            )))
            .bind(&embedded)
            .bind(seeded.workspace_id)
            .fetch_all(&seeded.state.core_pool)
            .await
            .expect("scanning for foreign identifiers");
            assert!(
                foreign.is_empty(),
                "core.{metadata_name} identifiers embedded in the seeded widgets \
                 belong to another workspace: {foreign:?}"
            );

            let local: HashSet<Uuid> = sqlx::query_as(sqlx::AssertSqlSafe(format!(
                "SELECT id FROM core.\"{metadata_name}\" WHERE id = ANY($1::uuid[]) \
                 AND \"workspaceId\" = $2"
            )))
            .bind(&embedded)
            .bind(seeded.workspace_id)
            .fetch_all(&seeded.state.core_pool)
            .await
            .expect("resolving embedded identifiers")
            .into_iter()
            .map(|(id,)| id)
            .collect();

            resolved.insert(
                metadata_name,
                embedded.iter().filter(|id| local.contains(id)).count(),
            );
        }

        assert_eq!(
            resolved, expected,
            "every nested marker became an identifier of a row of this workspace"
        );

        drop_workspace(&seeded).await;
    }
}
