use axum::extract::State;
use axum::http::StatusCode;
use axum::response::Response;
use serde_json::json;
use serde_json::Value;

use super::json_response;
use crate::state::AppState;

const DESCRIPTION: &str = r#"Use this page to explore and call the **REST API**.

## Authentication

Send a Bearer token with each request:

```http
Authorization: Bearer <token>
```

Example cURL:

```bash
curl -H 'Authorization: Bearer <token>' <server>/rest/core/companies
```

Tokens can be generated in Settings → Playground and are workspace-scoped.

> **Never put your token in a URL.** Tokens passed as query parameters end up in
> server access logs, browser history, and `Referer` headers, which is why the
> API only accepts tokens from the `Authorization` header.


## Filters

Use the `filter` query parameter to narrow results.

- Format: `field[COMPARATOR]:value`
- Multiple conditions: `field1[eq]:1,field2[gte]:10` (root conjunction is AND)
- Composite fields: `field.subField[COMPARATOR]:value`
- Common comparators: `eq`, `neq`, `in`, `containsAny`, `is`, `gt`, `gte`, `lt`, `lte`, `startsWith`, `like`, `ilike`
- Wildcards: For `like`/`ilike`, use `%` as a wildcard (e.g. `%value%` for substring match)

Examples:

```text
filter=status[eq]:"open"
filter=createdAt[gte]:"2024-01-01"
filter=owner.name[ilike]:"%smith%"
filter=id[in]:["id-1","id-2"]
filter=deletedAt[is]:NULL
filter=isActive[eq]:true
```

Advanced (optional): `and(...)`, `or(...)`, `not(...)` (`not` wraps one condition)

```text
filter=or(status[eq]:"open",assigneeId[is]:NULL)
```

Notes: Strings and dates are quoted; numbers are not.

## Pagination and ordering

All list endpoints use cursor-based pagination.

- Use **limit** to cap page size (default: 60, max: 200).
- Use **starting_after** to fetch the next page (forward).
- Use **ending_before** to fetch the previous page (backward).
- Responses include **pageInfo** with `hasNextPage`, `hasPreviousPage`, `startCursor`, and `endCursor`.

Examples:

```bash
# First page
curl -H 'Authorization: Bearer <token>' \
  '<server>/rest/core/companies?limit=60'

# Next page
curl -H 'Authorization: Bearer <token>' \
  '<server>/rest/core/companies?limit=60&starting_after=<endCursorFromPreviousPage>'

# Previous page
curl -H 'Authorization: Bearer <token>' \
  '<server>/rest/core/companies?limit=60&ending_before=<startCursorFromCurrentPage>'
```

You can combine pagination with filters and ordering.

Ordering with `order_by`:
- Shape: `field1,field2[DIRECTION2]`
- Directions: AscNullsFirst, AscNullsLast, DescNullsFirst, DescNullsLast
- Default per-field direction: AscNullsFirst

Examples:
```text
order_by=createdAt
order_by=id[AscNullsFirst],createdAt[DescNullsLast]
```

## Usage with LLMs

The recommended way to give an LLM agent (Claude Desktop, Cursor, Windsurf, …)
access to your workspace is the **Twenty MCP server**, not this OpenAPI schema.
The MCP server exposes typed tools the agent can call directly with proper
header-based auth (OAuth or API key), no tokens in URLs.

Configure it from **Settings → AI → MCP** in your workspace. The endpoint is:

```text
{server_url}/mcp
```

If you specifically need the raw OpenAPI document (for code generation, type
generation, etc.), download it locally with a header-authenticated request and
hand the file to your tool — never paste a tokenized URL into a chat:

```bash
curl -H 'Authorization: Bearer <token>' \
  {server_url}/rest/open-api/{schema_name} > twenty-{schema_name}.json
```
"#;

fn open_api_path(server_url: &str) -> Value {
    json!({
        "get": {
            "tags": ["General"],
            "summary": "Get Open Api Schema",
            "operationId": "GetOpenApiSchema",
            "servers": [{ "url": server_url }],
            "responses": {
                "200": {
                    "description": "Successful operation",
                    "content": {
                        "application/json": {
                            "schema": {
                                "type": "object",
                                "properties": {
                                    "openapi": { "type": "string" },
                                    "info": {
                                        "type": "object",
                                        "properties": {
                                            "title": { "type": "string" },
                                            "description": { "type": "string" },
                                            "termsOfService": { "type": "string" },
                                            "contact": {
                                                "type": "object",
                                                "properties": { "email": { "type": "string" } },
                                            },
                                            "license": {
                                                "type": "object",
                                                "properties": {
                                                    "name": { "type": "string" },
                                                    "url": { "type": "string" },
                                                },
                                            },
                                        },
                                    },
                                    "servers": {
                                        "type": "array",
                                        "items": {
                                            "type": "object",
                                            "properties": {
                                                "url": { "type": "string" },
                                                "description": { "type": "string" },
                                            },
                                        },
                                    },
                                    "components": {
                                        "type": "object",
                                        "properties": {
                                            "schemas": { "type": "object" },
                                            "parameters": { "type": "object" },
                                            "responses": { "type": "object" },
                                        },
                                    },
                                    "paths": { "type": "object" },
                                    "tags": { "type": "object" },
                                },
                            },
                        },
                    },
                },
            },
        }
    })
}

pub(crate) fn base_schema(schema_name: &str, server_url: &str) -> Value {
    let rest = if schema_name == "core" {
        format!("{server_url}/rest/")
    } else {
        format!("{server_url}/rest/{schema_name}")
    };
    json!({
        "openapi": "3.1.1",
        "info": {
            "title": "Twenty Api",
            "description": DESCRIPTION
                .replace("{server_url}", server_url)
                .replace("{schema_name}", schema_name),
            "termsOfService": "https://github.com/twentyhq/twenty?tab=coc-ov-file#readme",
            "contact": { "email": "felix@twenty.com" },
            "license": {
                "name": "AGPL-3.0",
                "url": "https://github.com/twentyhq/twenty?tab=License-1-ov-file#readme",
            },
            "version": "v0.1",
        },
        "servers": [{ "url": rest, "description": "Production Development" }],
        "components": {
            "securitySchemes": {
                "bearerAuth": {
                    "type": "http",
                    "scheme": "bearer",
                    "bearerFormat": "JWT",
                    "description": "Enter the token with the `Bearer: ` prefix, e.g. \"Bearer abcde12345\".",
                },
            },
        },
        "security": [{ "bearerAuth": [] }],
        "externalDocs": {
            "description": "Find out more about **Twenty**",
            "url": "https://twenty.com",
        },
        "paths": { (format!("/open-api/{schema_name}")): open_api_path(server_url) },
    })
}

pub(crate) async fn core(State(state): State<AppState>) -> Response {
    json_response(
        StatusCode::OK,
        &base_schema("core", state.config.server_url.as_str()),
    )
}

pub(crate) async fn metadata(State(state): State<AppState>) -> Response {
    json_response(
        StatusCode::OK,
        &base_schema("metadata", state.config.server_url.as_str()),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn servers_url(name: &str) -> String {
        base_schema(name, "http://localhost:3001")["servers"][0]["url"]
            .as_str()
            .unwrap()
            .to_string()
    }

    #[test]
    fn core_and_metadata_differ_only_in_the_document_scoped_urls() {
        assert_eq!(servers_url("core"), "http://localhost:3001/rest/");
        assert_eq!(
            servers_url("metadata"),
            "http://localhost:3001/rest/metadata"
        );

        let core = base_schema("core", "http://localhost:3001");
        let meta = base_schema("metadata", "http://localhost:3001");
        assert!(core["paths"].get("/open-api/core").is_some());
        assert!(meta["paths"].get("/open-api/metadata").is_some());
        assert_eq!(core["openapi"], "3.1.1");
        assert_eq!(core["info"]["version"], "v0.1");
        assert_eq!(core["info"]["contact"]["email"], "felix@twenty.com");
        assert_eq!(core["externalDocs"]["url"], "https://twenty.com");

        let desc = core["info"]["description"].as_str().unwrap();
        assert!(desc.contains("http://localhost:3001/mcp"));
        assert!(desc.contains("http://localhost:3001/rest/open-api/core > twenty-core.json"));
        assert!(!desc.contains("metadata.json"));

        let meta_desc = meta["info"]["description"].as_str().unwrap();
        assert!(meta_desc
            .contains("http://localhost:3001/rest/open-api/metadata > twenty-metadata.json"));
    }

    #[test]
    fn the_single_path_shadows_the_server_and_declares_the_json_schema() {
        let doc = base_schema("core", "http://localhost:3001");
        let get = &doc["paths"]["/open-api/core"]["get"];
        assert_eq!(get["operationId"], "GetOpenApiSchema");
        assert_eq!(get["servers"][0]["url"], "http://localhost:3001");
        let schema = &get["responses"]["200"]["content"]["application/json"]["schema"];
        assert_eq!(schema["type"], "object");
        let props = schema["properties"].as_object().unwrap();
        for key in ["openapi", "info", "servers", "components", "paths", "tags"] {
            assert!(props.contains_key(key), "missing schema property {key}");
        }
    }
}
