use axum::extract::State;
use axum::http::HeaderMap;
use axum::http::StatusCode;
use axum::response::Response;
use serde_json::json;
use serde_json::Value;

use super::cached_json_response;
use super::env_optional;
use super::json_response;
use super::pretty_json_response;
use super::request_origin;
use super::MCP_PROTOCOL_VERSION;
use super::OAUTH_SCOPES;
use super::SOFTWARE_VERSION;
use crate::state::AppState;

const API_DOCS_URL: &str = "https://docs.twenty.com/developers/extend/api";
const MCP_DOCS_URL: &str = "https://docs.twenty.com/user-guide/ai/capabilities/mcp";
const FALLBACK_CLI_CLIENT_ID: &str = "00000000-0000-0000-0000-000000000000";
const OAUTH_PROTECTED_RESOURCE_PATHS_ROOT: &str = "";
const OAUTH_PROTECTED_RESOURCE_PATHS_MCP: &str = "/mcp";

fn cli_client_id() -> String {
    env_optional("OAUTH_CLI_CLIENT_ID").unwrap_or_else(|| FALLBACK_CLI_CLIENT_ID.to_string())
}

fn authorization_server_document(issuer: &str) -> Value {
    json!({
        "issuer": issuer,
        "authorization_endpoint": format!("{issuer}/authorize"),
        "token_endpoint": format!("{issuer}/oauth/token"),
        "registration_endpoint": format!("{issuer}/oauth/register"),
        "revocation_endpoint": format!("{issuer}/oauth/revoke"),
        "introspection_endpoint": format!("{issuer}/oauth/introspect"),
        "scopes_supported": OAUTH_SCOPES,
        "response_types_supported": ["code"],
        "response_modes_supported": ["query"],
        "grant_types_supported": ["authorization_code", "client_credentials", "refresh_token"],
        "code_challenge_methods_supported": ["S256"],
        "client_id_metadata_document_supported": true,
        "token_endpoint_auth_methods_supported": ["client_secret_post", "none"],
        "revocation_endpoint_auth_methods_supported": ["client_secret_post"],
        "introspection_endpoint_auth_methods_supported": ["client_secret_post"],
        "authorization_response_iss_parameter_supported": true,
        "cli_client_id": cli_client_id(),
    })
}

fn protected_resource_document(base: &str, resource: &str) -> Value {
    json!({
        "resource": resource,
        "authorization_servers": [base],
        "scopes_supported": OAUTH_SCOPES,
        "bearer_methods_supported": ["header"],
    })
}

fn api_catalog_document(origin: &str) -> Value {
    json!({
        "linkset": [
            {
                "anchor": format!("{origin}/rest"),
                "service-desc": [
                    { "href": format!("{origin}/rest/open-api/core"), "type": "application/json" }
                ],
                "service-doc": [{ "href": API_DOCS_URL, "type": "text/html" }],
                "service-meta": [
                    { "href": format!("{origin}/.well-known/oauth-protected-resource"), "type": "application/json" }
                ],
            },
            {
                "anchor": format!("{origin}/rest/metadata"),
                "service-desc": [
                    { "href": format!("{origin}/rest/open-api/metadata"), "type": "application/json" }
                ],
                "service-doc": [{ "href": API_DOCS_URL, "type": "text/html" }],
            },
            {
                "anchor": format!("{origin}/graphql"),
                "service-doc": [{ "href": API_DOCS_URL, "type": "text/html" }],
            },
            {
                "anchor": format!("{origin}/mcp"),
                "service-desc": [
                    { "href": format!("{origin}/.well-known/mcp/server-card.json"), "type": "application/json" }
                ],
                "service-doc": [{ "href": MCP_DOCS_URL, "type": "text/html" }],
            },
        ]
    })
}

fn server_card_document(origin: &str) -> Value {
    json!({
        "$schema": "https://static.modelcontextprotocol.io/schemas/v1/server-card.schema.json",
        "name": "com.twenty/twenty",
        "version": SOFTWARE_VERSION,
        "title": "Twenty CRM",
        "description": "Read and write your Twenty CRM data - companies, people, opportunities, tasks, notes and any custom objects - from AI assistants. Tools are discovered at runtime and scoped to the authenticated workspace.",
        "websiteUrl": "https://twenty.com",
        "repository": {
            "url": "https://github.com/twentyhq/twenty",
            "source": "github",
        },
        "remotes": [
            {
                "type": "streamable-http",
                "url": format!("{origin}/mcp"),
                "supportedProtocolVersions": [MCP_PROTOCOL_VERSION],
                "headers": [
                    {
                        "name": "Authorization",
                        "description": "Optional. Bearer <api-key> for static API-key auth. Omit to use OAuth 2.1, auto-discovered from this host's /.well-known/oauth-protected-resource and /.well-known/oauth-authorization-server.",
                        "isRequired": false,
                        "isSecret": true,
                    }
                ],
            }
        ]
    })
}

pub(crate) async fn api_catalog(State(state): State<AppState>, headers: HeaderMap) -> Response {
    let origin = request_origin(&headers, &state.config.server_url);
    pretty_json_response(StatusCode::OK, &api_catalog_document(&origin))
}

pub(crate) async fn server_card(State(state): State<AppState>, headers: HeaderMap) -> Response {
    let origin = request_origin(&headers, &state.config.server_url);
    cached_json_response(StatusCode::OK, &server_card_document(&origin))
}

pub(crate) async fn authorization_server(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Response {
    let issuer = request_origin(&headers, &state.config.server_url);
    json_response(StatusCode::OK, &authorization_server_document(&issuer))
}

pub(crate) async fn protected_resource(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Response {
    let base = request_origin(&headers, &state.config.server_url);
    json_response(
        StatusCode::OK,
        &protected_resource_document(
            &base,
            &format!("{base}{OAUTH_PROTECTED_RESOURCE_PATHS_ROOT}"),
        ),
    )
}

pub(crate) async fn protected_resource_mcp(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Response {
    let base = request_origin(&headers, &state.config.server_url);
    json_response(
        StatusCode::OK,
        &protected_resource_document(
            &base,
            &format!("{base}{OAUTH_PROTECTED_RESOURCE_PATHS_MCP}"),
        ),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    const HOST: &str = "http://ws-17jjf9u2w16ju9hkk0noxopgi.localhost";

    #[test]
    fn api_catalog_orders_four_anchors_and_only_rest_carries_service_meta() {
        let doc = api_catalog_document(HOST);
        let links = doc["linkset"].as_array().unwrap();
        assert_eq!(links.len(), 4);
        assert_eq!(links[0]["anchor"], format!("{HOST}/rest"));
        assert_eq!(links[1]["anchor"], format!("{HOST}/rest/metadata"));
        assert_eq!(links[2]["anchor"], format!("{HOST}/graphql"));
        assert_eq!(links[3]["anchor"], format!("{HOST}/mcp"));
        assert!(links[0].get("service-meta").is_some());
        assert!(links[1].get("service-meta").is_none());
        assert!(links[2].get("service-desc").is_none());
        assert_eq!(links[2]["service-doc"][0]["href"], API_DOCS_URL);
        assert_eq!(links[3]["service-doc"][0]["href"], MCP_DOCS_URL);
        assert_eq!(
            links[3]["service-desc"][0]["href"],
            format!("{HOST}/.well-known/mcp/server-card.json")
        );
    }

    #[test]
    fn server_card_pins_version_and_protocol() {
        let doc = server_card_document(HOST);
        assert_eq!(doc["name"], "com.twenty/twenty");
        assert_eq!(doc["version"], SOFTWARE_VERSION);
        assert_eq!(doc["version"], "2.61.0");
        assert_eq!(doc["remotes"][0]["url"], format!("{HOST}/mcp"));
        assert_eq!(
            doc["remotes"][0]["supportedProtocolVersions"][0],
            "2025-06-18"
        );
        assert_eq!(
            doc["remotes"][0]["supportedProtocolVersions"][0],
            MCP_PROTOCOL_VERSION
        );
        assert_eq!(doc["remotes"][0]["headers"][0]["isSecret"], true);
    }

    #[test]
    fn authorization_server_endpoints_are_origin_scoped() {
        let doc = authorization_server_document(HOST);
        assert_eq!(doc["issuer"], HOST);
        assert_eq!(doc["token_endpoint"], format!("{HOST}/oauth/token"));
        assert_eq!(doc["authorization_endpoint"], format!("{HOST}/authorize"));
        assert_eq!(doc["scopes_supported"][0], "api");
        assert_eq!(doc["scopes_supported"][1], "profile");
        assert_eq!(doc["client_id_metadata_document_supported"], true);
        assert!(doc.get("cli_client_id").is_some());
    }

    #[test]
    fn protected_resource_root_and_mcp_variant_differ_only_by_resource() {
        assert_eq!(OAUTH_PROTECTED_RESOURCE_PATHS_ROOT, "");
        assert_eq!(OAUTH_PROTECTED_RESOURCE_PATHS_MCP, "/mcp");
        let root = protected_resource_document(
            HOST,
            &format!("{HOST}{OAUTH_PROTECTED_RESOURCE_PATHS_ROOT}"),
        );
        let mcp = protected_resource_document(
            HOST,
            &format!("{HOST}{OAUTH_PROTECTED_RESOURCE_PATHS_MCP}"),
        );
        assert_eq!(root["resource"], HOST);
        assert_eq!(mcp["resource"], format!("{HOST}/mcp"));
        assert_eq!(root["authorization_servers"][0], HOST);
        assert_eq!(root["bearer_methods_supported"][0], "header");
    }
}
