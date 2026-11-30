#![allow(dead_code)]

pub mod definitions;

use std::collections::HashMap;

use uuid::Uuid;

use crate::standard_objects::seeded_metadata_id;
use crate::standard_objects::SeedError;
use crate::state::AppState;
use definitions::StandardApplicationRow;
use definitions::StandardApplicationValue;
use definitions::STANDARD_APPLICATION_TABLES;

pub const STANDARD_ADMIN_ROLE_UNIVERSAL_IDENTIFIER: &str = "20202020-02c2-43f2-b94d-cab1f2b532eb";

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct StandardApplicationSeedOutcome {
    pub rows: usize,
    pub existing: usize,
    pub unresolved: usize,
    pub deferred: usize,
    pub role_linked: bool,
}

enum Bind {
    Text(&'static str),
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
    let row: Option<(Uuid,)> = sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "SELECT id FROM core.\"{metadata_name}\" WHERE \"workspaceId\" = $1 \
         AND \"universalIdentifier\" = $2 ORDER BY (\"applicationId\" = $3) DESC LIMIT 1"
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

async fn row_binds(
    transaction: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    workspace_id: Uuid,
    application_id: Uuid,
    metadata_name: &'static str,
    row: &StandardApplicationRow,
    cache: &mut HashMap<(&'static str, &'static str), Option<Uuid>>,
) -> Result<Option<(String, Vec<Bind>)>, SeedError> {
    let mut columns =
        String::from("\"id\", \"universalIdentifier\", \"workspaceId\", \"applicationId\"");
    let mut placeholders = String::from("$1, $2, $3, $4");
    let mut binds: Vec<Bind> = Vec::with_capacity(row.columns.len());
    let mut next = 5_usize;

    for column in row.columns {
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
                    return Ok(None);
                };
                Bind::Uuid(resolved)
            }
            StandardApplicationValue::Text(value) => Bind::Text(value),
            StandardApplicationValue::Uuid(value) => {
                Bind::Uuid(parse_identifier(column.name, value)?)
            }
            StandardApplicationValue::Boolean(value) => Bind::Boolean(*value),
            StandardApplicationValue::Float(value) => Bind::Float(*value),
            StandardApplicationValue::Integer(value) => Bind::Integer(*value),
            StandardApplicationValue::Json(value) => Bind::Text(value),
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
            StandardApplicationValue::Null => continue,
        };

        columns.push_str(&format!(", \"{}\"", column.name));
        placeholders.push_str(&format!(", ${}{}", next, column.cast));
        next += 1;
        binds.push(value);
    }

    let sql = format!(
        "INSERT INTO core.\"{metadata_name}\" ({columns}) VALUES ({placeholders}) \
         ON CONFLICT DO NOTHING"
    );

    Ok(Some((sql, binds)))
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

    for table in STANDARD_APPLICATION_TABLES {
        for row in table.rows {
            let universal_identifier =
                parse_identifier("universalIdentifier", row.universal_identifier)?;
            let row_id =
                seeded_metadata_id(workspace_id, table.metadata_name, universal_identifier);

            let Some((sql, binds)) = row_binds(
                &mut transaction,
                workspace_id,
                application_id,
                table.metadata_name,
                row,
                &mut cache,
            )
            .await?
            else {
                outcome.unresolved += 1;
                continue;
            };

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
            } else {
                outcome.existing += 1;
            }

            cache.insert(
                (table.metadata_name, row.universal_identifier),
                Some(row_id),
            );
        }
    }

    for table in STANDARD_APPLICATION_TABLES {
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
                outcome.unresolved += 1;
                continue;
            };

            let sql = sqlx::AssertSqlSafe(format!(
                "UPDATE core.\"{}\" SET \"{}\" = $3 WHERE \"workspaceId\" = $1 \
                 AND \"universalIdentifier\" = $2",
                table.metadata_name, deferred.name
            ));
            let result = sqlx::query(sql)
                .bind(workspace_id)
                .bind(parse_identifier(
                    "rowUniversalIdentifier",
                    deferred.row_universal_identifier,
                )?)
                .bind(target_id)
                .execute(&mut *transaction)
                .await?;

            if result.rows_affected() > 0 {
                outcome.deferred += 1;
            }
        }
    }

    let admin_role: Option<(Uuid,)> = sqlx::query_as(
        "SELECT id FROM core.\"role\" WHERE \"workspaceId\" = $1 AND \"universalIdentifier\" = $2",
    )
    .bind(workspace_id)
    .bind(parse_identifier(
        "roleUniversalIdentifier",
        STANDARD_ADMIN_ROLE_UNIVERSAL_IDENTIFIER,
    )?)
    .fetch_optional(&mut *transaction)
    .await?;

    if let Some((role_id,)) = admin_role {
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
    }

    if outcome.rows > 0 || outcome.deferred > 0 {
        sqlx::query(
            "UPDATE core.\"workspace\" SET \"metadataVersion\" = \"metadataVersion\" + 1, \
             \"updatedAt\" = now() WHERE id = $1",
        )
        .bind(workspace_id)
        .execute(&mut *transaction)
        .await?;
    }

    transaction.commit().await?;

    if outcome.rows > 0 || outcome.deferred > 0 {
        crate::metadata::cache::invalidate_workspace_maps(state, workspace_id).await;
    }

    tracing::info!(
        workspace_id = %workspace_id,
        inserted = outcome.rows,
        existing = outcome.existing,
        unresolved = outcome.unresolved,
        deferred = outcome.deferred,
        role_linked = outcome.role_linked,
        "standard application content seeded"
    );

    Ok(outcome)
}

#[cfg(test)]
mod tests {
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
        STANDARD_APPLICATION_TABLES
            .iter()
            .map(|table| table.rows.len())
            .sum()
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
        for table in STANDARD_APPLICATION_TABLES {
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

        let role_link: (Uuid, Uuid) = sqlx::query_as(
            "SELECT a.\"defaultRoleId\", r.id FROM core.\"application\" a \
             JOIN core.\"role\" r ON r.id = a.\"defaultRoleId\" \
             WHERE a.id = $1 AND a.\"workspaceId\" = $2 \
             AND a.\"requestedRoleId\" = a.\"defaultRoleId\" \
             AND r.\"universalIdentifier\" = $3",
        )
        .bind(application_id)
        .bind(seeded.workspace_id)
        .bind(
            Uuid::parse_str(STANDARD_ADMIN_ROLE_UNIVERSAL_IDENTIFIER)
                .expect("standard admin role identifier"),
        )
        .fetch_one(&seeded.state.core_pool)
        .await
        .expect("the standard application admin role link");
        assert_eq!(
            role_link.0, role_link.1,
            "the admin role is the default role"
        );

        let outcome = seed_standard_application_content(&seeded.state, seeded.workspace_id)
            .await
            .expect("re-seeding the catalogue");
        assert_eq!(outcome.unresolved, 0, "every reference resolves");
        assert_eq!(outcome.rows, 0, "a seeded catalogue inserts nothing new");
        assert_eq!(
            outcome.existing,
            catalogue_total().await,
            "every catalogue row is recognised as already present"
        );
        assert!(
            !outcome.role_linked,
            "an already linked application role is left alone"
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

        for table in STANDARD_APPLICATION_TABLES {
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
            assert_eq!(outcome.unresolved, 0, "references stay resolvable");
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
        for table in STANDARD_APPLICATION_TABLES.iter().rev() {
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
        assert_eq!(
            outcome.content.unresolved, 0,
            "the retry resolves every reference"
        );

        let mut restored = 0_usize;
        for table in STANDARD_APPLICATION_TABLES {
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
}
