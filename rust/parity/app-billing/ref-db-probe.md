# Reference-side database probe, read-only, 2026-12-03

Captured with `docker exec -i twenty-ref sh -c 'psql "$PG_DATABASE_URL" -X -q -v ON_ERROR_STOP=0 -f -'`
against the running reference container (`http://127.0.0.1:3001`). Every statement is a `SELECT`;
nothing here writes, and no token was minted against this instance.

Purpose: decide what the reference actually stores and reads for the four answer-changing gaps
(G4 `resourceType = 'ALL'`, G5 the subscription store, G8 the soft-deleted attribution row, G9 the
stored `IS_BILLING_ENABLED` config variable) without a write to the container.

## Statements

```sql
select table_name from information_schema.tables where table_schema = 'core' and (table_name ilike '%usage%' or table_name ilike '%billing%' or table_name in ('keyValuePair','application','userWorkspace')) order by table_name;
select 'usage_limit_rows' as probe, count(*) from core."usageLimit";
select 'usage_limit_resource_types' as probe, coalesce(string_agg(distinct "resourceType", ','), '<none>') from core."usageLimit";
select 'config_variable_rows' as probe, count(*) from core."keyValuePair" where type = 'CONFIG_VARIABLE';
select 'keyValuePair_type_labels' as probe, coalesce(string_agg(distinct type::text, ',' order by type::text), '<none>') from core."keyValuePair";
select 'user_workspace_rows' as probe, count(*) from core."userWorkspace";
select 'user_workspace_soft_deleted' as probe, count(*) from core."userWorkspace" where "deletedAt" is not null;
select 'usage_limit_columns' as probe, string_agg(column_name, ',' order by ordinal_position) from information_schema.columns where table_schema = 'core' and table_name = 'usageLimit';
select 'is_billing_enabled_rows' as probe, count(*) from core."keyValuePair" where key = 'IS_BILLING_ENABLED';
select 'keyValuePair_columns' as probe, string_agg(column_name || ' ' || data_type || case when is_nullable = 'NO' then ' NOT NULL' else ' NULL' end, ' | ' order by ordinal_position) from information_schema.columns where table_schema = 'core' and table_name = 'keyValuePair';
```

## Output, verbatim

```
  table_name
---------------
 application
 keyValuePair
 usageLimit
 userWorkspace
(4 rows)

      probe       | count
------------------+-------
 usage_limit_rows |     0
(1 row)

           probe            | coalesce
----------------------------+----------
 usage_limit_resource_types | <none>
(1 row)

        probe         | count
----------------------+-------
 config_variable_rows |     0
(1 row)

          probe           |   coalesce
--------------------------+---------------
 keyValuePair_type_labels | USER_VARIABLE
(1 row)

        probe        | count
---------------------+-------
 user_workspace_rows |    69
(1 row)

            probe            | count
-----------------------------+-------
 user_workspace_soft_deleted |     0
(1 row)

        probe        |                                                                             string_agg
---------------------+--------------------------------------------------------------------------------------------------------------------------------------------------------------------
 usage_limit_columns | workspaceId,id,resourceType,operationType,spenderType,spenderId,limitKind,periodCount,limitValue,burstValue,createdAt,updatedAt,periodUnit,isInstanceOverride,unit
(1 row)

          probe          | count
-------------------------+-------
 is_billing_enabled_rows |     0
(1 row)

        probe         | string_agg
----------------------+-------------
 keyValuePair_columns | id uuid NOT NULL | userId uuid NULL | workspaceId uuid NULL | key text NOT NULL | value jsonb NULL | textValueDeprecated text NULL | type USER-DEFINED NOT NULL | createdAt timestamp with time zone NOT NULL | updatedAt timestamp with time zone NOT NULL | deletedAt timestamp with time zone NULL | applicationId uuid NULL
```

## What this settles

- `core` exposes no `%billing%` relation on the reference: `usageLimit`, `keyValuePair`,
  `application`, `userWorkspace` are the only matches. The subscription the `no-subscription` stage
  reads is not in this schema, so the port has no row to model it from. That is the G5 ceiling,
  measured on the reference side.
- The reference's `core.usageLimit` column list is identical to the port baseline's 15 columns
  (`workspaceId,id,resourceType,operationType,spenderType,spenderId,limitKind,periodCount,limitValue,`
  `burstValue,createdAt,updatedAt,periodUnit,isInstanceOverride,unit`), so the widened SELECT reads a
  shape both sides have.
- `core.keyValuePair` carries a nullable `value jsonb` and a nullable `deletedAt`, and the `type`
  enum exists. The port baseline declares the `CONFIG_VARIABLE` label
  (`rust/baseline/core-2.61.0.sql:212-215`); the live reference workspace has only `USER_VARIABLE`
  rows because no config variable has ever been stored on it.
- `core.usageLimit` holds **0 rows** and `core.keyValuePair` holds **0 `CONFIG_VARIABLE` rows**, so
  G4 and G9 cannot be captured two-sided on this container without a write: there is no `ALL`-bucket
  limit and no stored `IS_BILLING_ENABLED` to read back.
- `core.userWorkspace` holds 69 rows with **0 soft-deleted**, so the G8 exclusion cannot be captured
  two-sided either — producing a soft-deleted member is a write.

What a two-sided capture of these four legs needs: a writable reference copy of this workspace with
an installed application (so an `APPLICATION_ACCESS` token can be minted), plus one
`usageLimit(resourceType='ALL')` row, one `keyValuePair(type='CONFIG_VARIABLE', key='IS_BILLING_ENABLED')`
row, and one soft-deleted `userWorkspace` row.
