use axum::extract::{Path, Query, State};
use axum::http::header::CONTENT_TYPE;
use axum::response::{IntoResponse, Response};
use axum::Form;
use base64::engine::general_purpose::{STANDARD, STANDARD_NO_PAD};
use base64::Engine;
use chrono::{DateTime, Utc};
use flate2::write::DeflateEncoder;
use flate2::Compression;
use oxixml_c14n::CanonicalizationAlgorithm;
use oxixml_dom::Document;
use oxixml_dom::NodeId;
use oxixml_dsig::Certificate;
use oxixml_dsig::DigestAlgorithm;
use oxixml_dsig::FixedKey;
use oxixml_dsig::Signature;
use oxixml_dsig::SignatureAlgorithm;
use oxixml_dsig::TransformAlgorithm;
use oxixml_dsig::Verifier;
use quick_xml::events::BytesRef;
use quick_xml::events::Event;
use quick_xml::Reader;
use rand::RngCore;
use std::collections::HashMap;
use std::io::Write;
use uuid::Uuid;

#[cfg(test)]
use flate2::read::DeflateDecoder;

#[cfg(test)]
use oxixml_dsig::ReferenceSpec;
#[cfg(test)]
use oxixml_dsig::SignatureBuilder;
#[cfg(test)]
use oxixml_dsig::SigningKey;
#[cfg(test)]
use oxixml_dsig::TransformSpec;
#[cfg(test)]
use std::io::Read;

use super::super::error::{AuthError, AuthResult};
use super::flow::{self, idp_not_found_error};
use super::state_store::{save_state, take_state, SamlRelayStatePayload};
use super::{optional_query_string, redirect_response};
use crate::state::AppState;

const SAML_BEARER_CONFIRMATION_METHOD: &str = "urn:oasis:names:tc:SAML:2.0:cm:bearer";
const SAML_ASSERTION_NAMESPACE: &str = "urn:oasis:names:tc:SAML:2.0:assertion";
const SAML_PROTOCOL_NAMESPACE: &str = "urn:oasis:names:tc:SAML:2.0:protocol";
const XMLDSIG_NAMESPACE: &str = "http://www.w3.org/2000/09/xmldsig#";
const SAML_SUCCESS_STATUS: &str = "urn:oasis:names:tc:SAML:2.0:status:Success";
const METADATA_CONTENT_TYPE: &str = "application/samlmetadata+xml";

fn saml_parse_error(message: String) -> AuthError {
    AuthError::invalid_input(format!("Invalid SAML response: {message}"))
}

fn sso_auth_failed_error(message: &str) -> AuthError {
    AuthError::new(403, "SSO_AUTH_FAILED", message.to_string())
}

fn invalid_signature_error() -> AuthError {
    sso_auth_failed_error("Authentication error: Invalid signature")
}

fn invalid_audience_error() -> AuthError {
    sso_auth_failed_error("Authentication error: SAML assertion audience mismatch")
}

#[derive(Debug)]
pub struct ParsedAssertion {
    pub assertion_id: String,
    pub valid_until: DateTime<Utc>,
    pub email: Option<String>,
}

pub fn decode_saml_response(raw: &str) -> AuthResult<String> {
    let trimmed = raw.trim();

    if trimmed.is_empty() {
        return Err(saml_parse_error(
            "the SAMLResponse is not valid base64".to_string(),
        ));
    }

    let bytes = STANDARD
        .decode(trimmed)
        .or_else(|_| STANDARD_NO_PAD.decode(trimmed))
        .map_err(|_| saml_parse_error("the SAMLResponse is not valid base64".to_string()))?;

    String::from_utf8(bytes)
        .map_err(|_| saml_parse_error("the SAMLResponse is not valid UTF-8".to_string()))
}

fn parse_xml(raw: &str) -> AuthResult<Document> {
    reject_unsafe_xml(raw)?;
    oxixml_dom::build::parse_str(raw).map_err(|error| saml_parse_error(error.to_string()))
}

fn reject_unsafe_xml(raw: &str) -> AuthResult<()> {
    let mut reader = Reader::from_str(raw);

    loop {
        match reader.read_event() {
            Ok(Event::DocType(_)) => {
                return Err(saml_parse_error(
                    "document types are not allowed".to_string(),
                ));
            }
            Ok(Event::GeneralRef(reference)) => {
                reject_unknown_entity(&reference)?;
            }
            Ok(Event::Start(start)) | Ok(Event::Empty(start)) => {
                for attribute in start.attributes() {
                    let attribute =
                        attribute.map_err(|error| saml_parse_error(error.to_string()))?;
                    attribute
                        .decoded_and_normalized_value(
                            quick_xml::XmlVersion::Implicit1_0,
                            start.decoder(),
                        )
                        .map_err(xml_parse_error)?;
                }
            }
            Ok(Event::Eof) => break,
            Ok(_) => {}
            Err(error) => return Err(xml_parse_error(error)),
        }
    }

    Ok(())
}

fn xml_parse_error(error: quick_xml::Error) -> AuthError {
    match error {
        quick_xml::Error::Escape(quick_xml::escape::EscapeError::UnrecognizedEntity(_, name)) => {
            saml_parse_error(format!("the entity `{name}` is not declared"))
        }
        other => saml_parse_error(other.to_string()),
    }
}

fn reject_unknown_entity(reference: &BytesRef<'_>) -> AuthResult<()> {
    if reference
        .resolve_char_ref()
        .map_err(|error| saml_parse_error(error.to_string()))?
        .is_some()
    {
        return Ok(());
    }

    let name = reference
        .decode()
        .map_err(|error| saml_parse_error(error.to_string()))?;

    if quick_xml::escape::resolve_predefined_entity(&name).is_none() {
        return Err(saml_parse_error(format!(
            "the entity `{name}` is not declared"
        )));
    }

    Ok(())
}

fn is_element(document: &Document, node: NodeId, namespace: &str, local_name: &str) -> bool {
    document.element(node).is_some_and(|element| {
        element.namespace_uri() == Some(namespace) && element.local_name() == local_name
    })
}

fn child_elements(
    document: &Document,
    parent: NodeId,
    namespace: &str,
    local_name: &str,
) -> Vec<NodeId> {
    document
        .children(parent)
        .filter(|node| is_element(document, *node, namespace, local_name))
        .collect()
}

fn descendants_including(
    document: &Document,
    parent: NodeId,
    namespace: &str,
    local_name: &str,
) -> Vec<NodeId> {
    std::iter::once(parent)
        .chain(document.descendants(parent))
        .filter(|node| is_element(document, *node, namespace, local_name))
        .collect()
}

fn first_child(
    document: &Document,
    parent: NodeId,
    namespace: &str,
    local_name: &str,
) -> Option<NodeId> {
    child_elements(document, parent, namespace, local_name)
        .into_iter()
        .next()
}

fn parse_saml_date(raw: Option<&str>) -> Option<DateTime<Utc>> {
    raw.and_then(|raw| DateTime::parse_from_rfc3339(raw).ok())
        .map(|parsed| parsed.with_timezone(&Utc))
}

pub fn extract_assertion(document: &Document, assertion: NodeId) -> AuthResult<ParsedAssertion> {
    let assertion_id = document
        .get_attribute(assertion, "ID")
        .filter(|id| !id.is_empty())
        .ok_or_else(|| sso_auth_failed_error("SAML assertion has no ID or bearer NotOnOrAfter"))?
        .to_string();

    let mut bearer_not_on_or_after: Vec<DateTime<Utc>> = Vec::new();

    for subject in child_elements(document, assertion, SAML_ASSERTION_NAMESPACE, "Subject") {
        for confirmation in child_elements(
            document,
            subject,
            SAML_ASSERTION_NAMESPACE,
            "SubjectConfirmation",
        ) {
            if document.get_attribute(confirmation, "Method")
                != Some(SAML_BEARER_CONFIRMATION_METHOD)
            {
                continue;
            }

            for data in child_elements(
                document,
                confirmation,
                SAML_ASSERTION_NAMESPACE,
                "SubjectConfirmationData",
            ) {
                if let Some(not_on_or_after) =
                    parse_saml_date(document.get_attribute(data, "NotOnOrAfter"))
                {
                    bearer_not_on_or_after.push(not_on_or_after);
                }
            }
        }
    }

    let valid_until = bearer_not_on_or_after
        .into_iter()
        .max()
        .ok_or_else(|| sso_auth_failed_error("SAML assertion has no ID or bearer NotOnOrAfter"))?;

    if let Some(conditions) =
        first_child(document, assertion, SAML_ASSERTION_NAMESPACE, "Conditions")
    {
        if let Some(not_before) = parse_saml_date(document.get_attribute(conditions, "NotBefore")) {
            if Utc::now() < not_before {
                return Err(sso_auth_failed_error("SAML assertion is not yet valid"));
            }
        }

        if let Some(not_on_or_after) =
            parse_saml_date(document.get_attribute(conditions, "NotOnOrAfter"))
        {
            if Utc::now() >= not_on_or_after {
                return Err(sso_auth_failed_error("SAML assertion has expired"));
            }
        }
    }

    let email = extract_assertion_email(document, assertion);

    Ok(ParsedAssertion {
        assertion_id,
        valid_until,
        email,
    })
}

fn extract_assertion_email(document: &Document, assertion: NodeId) -> Option<String> {
    find_assertion_attribute(document, assertion, "email")
        .or_else(|| find_assertion_attribute(document, assertion, "mail"))
        .or_else(|| {
            descendants_including(document, assertion, SAML_ASSERTION_NAMESPACE, "NameID")
                .into_iter()
                .next()
                .and_then(|element| document.text_content(element))
                .map(|text| text.trim().to_string())
        })
}

fn find_assertion_attribute(document: &Document, assertion: NodeId, name: &str) -> Option<String> {
    descendants_including(document, assertion, SAML_ASSERTION_NAMESPACE, "Attribute")
        .into_iter()
        .find(|attribute| document.get_attribute(*attribute, "Name") == Some(name))
        .and_then(|attribute| {
            first_child(
                document,
                attribute,
                SAML_ASSERTION_NAMESPACE,
                "AttributeValue",
            )
        })
        .and_then(|value| document.text_content(value))
        .map(|text| text.trim().to_string())
}

fn verify_assertion_with_key(
    document: &Document,
    assertion: NodeId,
    key: &dyn oxixml_dsig::KeySelector,
) -> AuthResult<()> {
    let signatures = descendants_including(document, assertion, XMLDSIG_NAMESPACE, "Signature");
    if signatures.len() != 1 || document.parent(signatures[0]) != Some(assertion) {
        return Err(invalid_signature_error());
    }

    let signature =
        Signature::parse(document, signatures[0]).map_err(|_| invalid_signature_error())?;
    let signed_info = signature.signed_info();
    if signed_info.signature_method().algorithm() != SignatureAlgorithm::RsaSha256
        || signed_info.canonicalization_method().algorithm()
            != CanonicalizationAlgorithm::Exclusive1_0
    {
        return Err(invalid_signature_error());
    }

    let assertion_id = document
        .get_attribute(assertion, "ID")
        .filter(|id| !id.is_empty())
        .ok_or_else(invalid_signature_error)?;
    let references = signed_info.references().collect::<Vec<_>>();
    if references.len() != 1
        || references[0].uri() != Some(format!("#{assertion_id}").as_str())
        || references[0].digest_algorithm() != DigestAlgorithm::Sha256
    {
        return Err(invalid_signature_error());
    }

    let transforms = references[0]
        .transforms()
        .map(|transform| transform.algorithm())
        .collect::<Vec<_>>();
    if transforms
        != [
            TransformAlgorithm::EnvelopedSignature,
            TransformAlgorithm::Canonicalization(CanonicalizationAlgorithm::Exclusive1_0),
        ]
    {
        return Err(invalid_signature_error());
    }

    let verified = Verifier::new()
        .verify(document, &signature, key)
        .map_err(|_| invalid_signature_error())?;
    if !verified.core_valid() {
        return Err(invalid_signature_error());
    }

    Ok(())
}

fn decode_idp_certificate(certificate: &str) -> AuthResult<Certificate> {
    let body = certificate
        .replace("-----BEGIN CERTIFICATE-----", "")
        .replace("-----END CERTIFICATE-----", "")
        .chars()
        .filter(|character| !character.is_whitespace())
        .collect::<String>();
    let der = STANDARD
        .decode(&body)
        .or_else(|_| STANDARD_NO_PAD.decode(&body))
        .map_err(|_| invalid_signature_error())?;
    Certificate::parse(&der).map_err(|_| invalid_signature_error())
}

fn verify_assertion_with_certificate(
    document: &Document,
    assertion: NodeId,
    certificate: &str,
) -> AuthResult<()> {
    let certificate = decode_idp_certificate(certificate)?;
    let key = certificate
        .public_key()
        .cloned()
        .ok_or_else(invalid_signature_error)?;
    verify_assertion_with_key(document, assertion, &FixedKey::new(key))
}

fn response_and_assertion(document: &Document) -> AuthResult<(NodeId, NodeId)> {
    let response = document
        .document_element()
        .filter(|root| is_element(document, *root, SAML_PROTOCOL_NAMESPACE, "Response"))
        .ok_or_else(|| saml_parse_error("no SAML response found".to_string()))?;
    let assertions = child_elements(document, response, SAML_ASSERTION_NAMESPACE, "Assertion");
    if assertions.len() != 1 {
        return Err(saml_parse_error(
            "the response must contain one assertion".to_string(),
        ));
    }

    Ok((response, assertions[0]))
}

fn validate_response_status(document: &Document, response: NodeId) -> AuthResult<()> {
    let status = first_child(document, response, SAML_PROTOCOL_NAMESPACE, "Status")
        .and_then(|status| first_child(document, status, SAML_PROTOCOL_NAMESPACE, "StatusCode"));
    let status_value = status.and_then(|node| document.get_attribute(node, "Value"));
    if status_value != Some(SAML_SUCCESS_STATUS) {
        return Err(sso_auth_failed_error("SAML response status is not success"));
    }

    Ok(())
}

fn validate_assertion_audience(
    document: &Document,
    assertion: NodeId,
    expected_entity_id: &str,
) -> AuthResult<()> {
    let conditions = first_child(document, assertion, SAML_ASSERTION_NAMESPACE, "Conditions")
        .ok_or_else(invalid_audience_error)?;
    let restrictions = child_elements(
        document,
        conditions,
        SAML_ASSERTION_NAMESPACE,
        "AudienceRestriction",
    );
    if restrictions.is_empty()
        || restrictions.iter().any(|restriction| {
            child_elements(document, *restriction, SAML_ASSERTION_NAMESPACE, "Audience")
                .into_iter()
                .filter_map(|audience| document.text_content(audience))
                .all(|audience| audience.trim() != expected_entity_id)
        })
    {
        return Err(invalid_audience_error());
    }

    Ok(())
}

fn validate_response_destination_and_recipient(
    document: &Document,
    response: NodeId,
    assertion: NodeId,
    callback_url: &str,
) -> AuthResult<()> {
    if document.get_attribute(response, "Destination") != Some(callback_url) {
        return Err(sso_auth_failed_error(
            "Authentication error: SAML response destination mismatch",
        ));
    }

    let has_matching_recipient =
        child_elements(document, assertion, SAML_ASSERTION_NAMESPACE, "Subject")
            .into_iter()
            .flat_map(|subject| {
                child_elements(
                    document,
                    subject,
                    SAML_ASSERTION_NAMESPACE,
                    "SubjectConfirmation",
                )
            })
            .filter(|confirmation| {
                document.get_attribute(*confirmation, "Method")
                    == Some(SAML_BEARER_CONFIRMATION_METHOD)
            })
            .flat_map(|confirmation| {
                child_elements(
                    document,
                    confirmation,
                    SAML_ASSERTION_NAMESPACE,
                    "SubjectConfirmationData",
                )
            })
            .any(|data| document.get_attribute(data, "Recipient") == Some(callback_url));

    if !has_matching_recipient {
        return Err(sso_auth_failed_error(
            "Authentication error: SAML assertion recipient mismatch",
        ));
    }

    Ok(())
}

pub fn build_sp_metadata_xml(identity_provider_id: &str, server_url: &str) -> String {
    let issuer = build_entity_id(server_url, identity_provider_id);
    let callback_url = build_callback_url(server_url, identity_provider_id);

    format!(
        "<md:EntityDescriptor xmlns:md=\"urn:oasis:names:tc:SAML:2.0:metadata\" entityID=\"{}\">\
<md:SPSSODescriptor WantAssertionsSigned=\"true\" protocolSupportEnumeration=\"urn:oasis:names:tc:SAML:2.0:protocol\">\
<md:NameIDFormat Format=\"urn:oasis:names:tc:SAML:1.1:nameid-format:emailAddress\"/>\
<md:AssertionConsumerService Binding=\"urn:oasis:names:tc:SAML:2.0:bindings:HTTP-POST\" Location=\"{}\" index=\"0\"/>\
</md:SPSSODescriptor>\
</md:EntityDescriptor>",
        super::xml_escape(&issuer),
        super::xml_escape(&callback_url),
    )
}

fn build_entity_id(server_url: &str, identity_provider_id: &str) -> String {
    format!(
        "{}/auth/saml/login/{}",
        server_url.trim_end_matches('/'),
        identity_provider_id
    )
}

fn build_callback_url(server_url: &str, identity_provider_id: &str) -> String {
    format!(
        "{}/auth/saml/callback/{}",
        server_url.trim_end_matches('/'),
        identity_provider_id
    )
}

pub fn deflate_and_encode(raw: &str) -> AuthResult<String> {
    let mut encoder = DeflateEncoder::new(Vec::new(), Compression::default());

    encoder
        .write_all(raw.as_bytes())
        .map_err(|error| AuthError::internal(error.to_string()))?;

    let deflated = encoder
        .finish()
        .map_err(|error| AuthError::internal(error.to_string()))?;

    Ok(STANDARD.encode(deflated))
}

#[cfg(test)]
pub fn decode_and_inflate(raw: &str) -> AuthResult<String> {
    let bytes = STANDARD
        .decode(raw.trim())
        .map_err(|error| AuthError::internal(error.to_string()))?;

    let mut decoder = DeflateDecoder::new(&bytes[..]);

    let mut inflated = String::new();

    decoder
        .read_to_string(&mut inflated)
        .map_err(|error| AuthError::internal(error.to_string()))?;

    Ok(inflated)
}

pub fn build_authn_request_xml(issuer_entity_id: &str, destination: &str) -> AuthResult<String> {
    let mut id_bytes = [0u8; 16];
    rand::thread_rng().fill_bytes(&mut id_bytes);

    let request_id = format!("_{}", hex::encode(id_bytes));
    let issue_instant = Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Millis, true);

    Ok(format!(
        "<samlp:AuthnRequest xmlns:samlp=\"urn:oasis:names:tc:SAML:2.0:protocol\" xmlns:saml=\"urn:oasis:names:tc:SAML:2.0:assertion\" ID=\"{}\" Version=\"2.0\" IssueInstant=\"{}\" Destination=\"{}\">\
<saml:Issuer>{}</saml:Issuer>\
</samlp:AuthnRequest>",
        request_id,
        issue_instant,
        super::xml_escape(destination),
        super::xml_escape(issuer_entity_id),
    ))
}

struct SamlIdentityProviderRow {
    sso_url: String,
    certificate: String,
}

async fn load_saml_identity_provider(
    state: &AppState,
    identity_provider_id: &str,
) -> AuthResult<SamlIdentityProviderRow> {
    let id = Uuid::parse_str(identity_provider_id).map_err(|_| idp_not_found_error())?;

    let row: Option<(Option<String>, Option<String>, String)> = sqlx::query_as(
        "SELECT \"ssoURL\", certificate, type::text \
         FROM core.\"workspaceSSOIdentityProvider\" WHERE id = $1",
    )
    .bind(id)
    .fetch_optional(&state.core_pool)
    .await?;

    let (sso_url, certificate, idp_type) = row.ok_or_else(idp_not_found_error)?;

    if idp_type != "SAML" {
        return Err(idp_not_found_error());
    }

    Ok(SamlIdentityProviderRow {
        sso_url: sso_url.ok_or_else(idp_not_found_error)?,
        certificate: certificate
            .filter(|certificate| !certificate.trim().is_empty())
            .ok_or_else(invalid_signature_error)?,
    })
}

#[derive(serde::Deserialize)]
pub struct SamlCallbackForm {
    #[serde(rename = "SAMLResponse")]
    pub saml_response: Option<String>,
    #[serde(rename = "RelayState")]
    pub relay_state: Option<String>,
}

pub async fn metadata(
    State(state): State<AppState>,
    Path(identity_provider_id): Path<String>,
) -> AuthResult<Response> {
    let xml = build_sp_metadata_xml(
        &identity_provider_id,
        state.config.server_url.trim_end_matches('/'),
    );

    let mut response = (axum::http::StatusCode::OK, xml).into_response();

    response.headers_mut().insert(
        CONTENT_TYPE,
        axum::http::HeaderValue::from_static(METADATA_CONTENT_TYPE),
    );

    Ok(response)
}

pub async fn login(
    State(state): State<AppState>,
    Path(identity_provider_id): Path<String>,
    Query(query): Query<HashMap<String, String>>,
) -> AuthResult<Response> {
    let result = login_redirect(&state, &identity_provider_id, &query).await;

    match result {
        Ok(redirect) => Ok(redirect),
        Err(error) => Ok(redirect_response(&flow::error_redirect_url(
            &state.config,
            &error.messages.join(", "),
        ))),
    }
}

async fn login_redirect(
    state: &AppState,
    identity_provider_id: &str,
    query: &HashMap<String, String>,
) -> AuthResult<Response> {
    let identity_provider = load_saml_identity_provider(state, identity_provider_id).await?;

    let entity_id = build_entity_id(
        state.config.server_url.trim_end_matches('/'),
        identity_provider_id,
    );

    let request_xml = build_authn_request_xml(&entity_id, &identity_provider.sso_url)?;

    let saml_request = deflate_and_encode(&request_xml)?;

    let mut redirect_url = format!(
        "{}?SAMLRequest={}",
        identity_provider.sso_url,
        super::percent_encode(&saml_request)
    );

    let relay_state = SamlRelayStatePayload {
        identity_provider_id: identity_provider_id.to_string(),
        workspace_invite_hash: optional_query_string(
            query.get("workspaceInviteHash").map(String::as_str),
        ),
        workspace_personal_invite_token: optional_query_string(
            query
                .get("workspacePersonalInviteToken")
                .map(String::as_str),
        ),
    };

    let has_relay_payload = relay_state.workspace_invite_hash.is_some()
        || relay_state.workspace_personal_invite_token.is_some();

    if has_relay_payload {
        let relay_key = save_state(state, &relay_state).await?;

        redirect_url.push_str(&format!(
            "&RelayState={}",
            super::percent_encode(&relay_key)
        ));
    }

    Ok(redirect_response(&redirect_url))
}

pub async fn callback(
    State(state): State<AppState>,
    Path(identity_provider_id): Path<String>,
    Form(form): Form<SamlCallbackForm>,
) -> AuthResult<Response> {
    let result = callback_redirect(&state, &identity_provider_id, &form).await;

    match result {
        Ok(redirect) => Ok(redirect),
        Err(error) => Ok(redirect_response(&flow::error_redirect_url(
            &state.config,
            &error.messages.join(", "),
        ))),
    }
}

async fn callback_redirect(
    state: &AppState,
    identity_provider_id: &str,
    form: &SamlCallbackForm,
) -> AuthResult<Response> {
    let Some(raw_response) = form.saml_response.as_deref().filter(|raw| !raw.is_empty()) else {
        return Err(AuthError::invalid_input("Profile must be provided"));
    };

    let identity_provider = load_saml_identity_provider(state, identity_provider_id).await?;
    let document = parse_xml(&decode_saml_response(raw_response)?)?;
    let (response, assertion_node) = response_and_assertion(&document)?;

    verify_assertion_with_certificate(&document, assertion_node, &identity_provider.certificate)?;

    let expected_entity_id = build_entity_id(
        state.config.server_url.trim_end_matches('/'),
        identity_provider_id,
    );
    let expected_callback_url = build_callback_url(
        state.config.server_url.trim_end_matches('/'),
        identity_provider_id,
    );

    validate_assertion_audience(&document, assertion_node, &expected_entity_id)?;
    validate_response_status(&document, response)?;
    validate_response_destination_and_recipient(
        &document,
        response,
        assertion_node,
        &expected_callback_url,
    )?;

    let assertion = extract_assertion(&document, assertion_node)?;

    if Utc::now() >= assertion.valid_until {
        return Err(sso_auth_failed_error("SAML assertion has expired"));
    }

    consume_assertion_first_use(
        state,
        identity_provider_id,
        &assertion.assertion_id,
        assertion.valid_until,
    )
    .await?;

    let Some(email) = assertion.email.as_deref() else {
        return Err(AuthError::invalid_input("Invalid email"));
    };

    let normalized = super::super::service::normalize_email(email)
        .map_err(|_| AuthError::invalid_input("Invalid email"))?;

    let mut workspace_invite_hash = None;
    let mut workspace_personal_invite_token = None;

    if let Some(relay_key) = form.relay_state.as_deref().filter(|raw| !raw.is_empty()) {
        let relay: SamlRelayStatePayload = take_state(state, relay_key)
            .await?
            .ok_or_else(|| AuthError::invalid_input("Invalid state"))?;

        if relay.identity_provider_id != identity_provider_id {
            return Err(AuthError::invalid_input("Invalid state"));
        }

        workspace_invite_hash = relay.workspace_invite_hash;
        workspace_personal_invite_token = relay.workspace_personal_invite_token;
    }

    let redirect = flow::sso_idp_callback_redirect_url(
        state,
        identity_provider_id,
        &normalized,
        workspace_invite_hash.as_deref(),
        workspace_personal_invite_token.as_deref(),
    )
    .await?;

    Ok(redirect_response(&redirect))
}

async fn consume_assertion_first_use(
    state: &AppState,
    identity_provider_id: &str,
    assertion_id: &str,
    valid_until: DateTime<Utc>,
) -> AuthResult<()> {
    consume_assertion_in_redis(
        &state.redis,
        identity_provider_id,
        assertion_id,
        valid_until,
    )
    .await
}

async fn consume_assertion_in_redis(
    client: &redis::Client,
    identity_provider_id: &str,
    assertion_id: &str,
    valid_until: DateTime<Utc>,
) -> AuthResult<()> {
    let ttl = (valid_until - Utc::now()).num_seconds().max(1);

    let mut connection = client
        .get_multiplexed_async_connection()
        .await
        .map_err(|error| AuthError::internal(error.to_string()))?;

    let acquired: Option<String> = redis::cmd("SET")
        .arg(format!(
            "saml-assertion:consumed:{identity_provider_id}:{assertion_id}"
        ))
        .arg("1")
        .arg("NX")
        .arg("EX")
        .arg(ttl)
        .query_async(&mut connection)
        .await
        .map_err(|error| AuthError::internal(error.to_string()))?;

    if acquired.is_none() {
        return Err(sso_auth_failed_error(
            "SAML assertion has already been used",
        ));
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use oxixml_dsig::RsaPrivateKey as XmlRsaPrivateKey;
    use rsa::pkcs1::EncodeRsaPrivateKey;
    use rsa::pkcs8::EncodePublicKey;
    use rsa::signature::SignatureEncoding;
    use rsa::signature::Signer;

    const RESPONSE_FIXTURE: &str = r#"<samlp:Response xmlns:samlp="urn:oasis:names:tc:SAML:2.0:protocol" ID="_resp" Version="2.0" Destination="https://server/auth/saml/callback/idp-1">
      <samlp:Status><samlp:StatusCode Value="urn:oasis:names:tc:SAML:2.0:status:Success"/></samlp:Status>
      <saml:Assertion xmlns:saml="urn:oasis:names:tc:SAML:2.0:assertion" ID="_assertion1" Version="2.0">
        <saml:Subject>
          <saml:NameID Format="urn:oasis:names:tc:SAML:1.1:nameid-format:emailAddress">fallback@example.com</saml:NameID>
          <saml:SubjectConfirmation Method="urn:oasis:names:tc:SAML:2.0:cm:bearer">
            <saml:SubjectConfirmationData NotOnOrAfter="2030-01-01T00:00:00Z" Recipient="https://server/auth/saml/callback/idp-1"/>
          </saml:SubjectConfirmation>
        </saml:Subject>
        <saml:Conditions NotBefore="2020-01-01T00:00:00Z" NotOnOrAfter="2030-01-01T00:00:00Z">
          <saml:AudienceRestriction><saml:Audience>https://server/auth/saml/login/idp-1</saml:Audience></saml:AudienceRestriction>
        </saml:Conditions>
        <saml:AttributeStatement>
          <saml:Attribute Name="mail"><saml:AttributeValue>jane@example.com</saml:AttributeValue></saml:Attribute>
        </saml:AttributeStatement>
      </saml:Assertion>
    </samlp:Response>"#;

    const TEST_CERTIFICATE_BASE64: &str = "MIIBpDCCAQ2gAwIBAgIFASNFZ4kwDQYJKoZIhvcNAQELBQAwFjEUMBIGA1UEAwwLT3hpWE1MIFRlc3QwHhcNMjYwMTAxMDAwMDAwWhcNMzYwMTAxMDAwMDAwWjAWMRQwEgYDVQQDDAtPeGlYTUwgVGVzdDCBnzANBgkqhkiG9w0BAQEFAAOBjQAwgYkCgYEAjkcoCslxEus5u8QIPMAYjDIpNgX12fbWalSPmhbKjlNeR5ukRjB0xBJqYvncXrPl7lHzDemgFsdEbJCvTgF1imtaMkc6yfaHkJ4+RgzPR2SBU4KEaVq69fNR5Dco0vl/VUZD54drPqBBvXhiqwpAK3ZLHcPSLxzRQi1a20l+tlUCAwEAATANBgkqhkiG9w0BAQsFAAOBgQAbgJ1S/Y0svcUZpowjNkA5BxrXfJNopeDC6Rxz77AHzTfqnwkVWkjAYxY8mfbeCQkEucKK2FxB8bv1WzDE/rlW5h8jtyxmvYA3d/imKCjC7SPcibgHh55nIkmwA9oXpLL5C4rM0fcApbudoveWWwRHWAlxDiusBrr8vbzaDOByHA==";

    fn der_element(tag: u8, content: &[u8]) -> Vec<u8> {
        let mut encoded = vec![tag];
        if content.len() < 128 {
            encoded.push(u8::try_from(content.len()).unwrap());
        } else {
            let length = content.len().to_be_bytes();
            let first = length
                .iter()
                .position(|byte| *byte != 0)
                .unwrap_or(length.len());
            let significant = &length[first..];
            encoded.push(0x80 | u8::try_from(significant.len()).unwrap());
            encoded.extend_from_slice(significant);
        }
        encoded.extend_from_slice(content);
        encoded
    }

    fn der_sequence(content: &[u8]) -> Vec<u8> {
        der_element(0x30, content)
    }

    fn rsa_sha256_algorithm_identifier() -> Vec<u8> {
        let mut content = der_element(
            0x06,
            &[0x2a, 0x86, 0x48, 0x86, 0xf7, 0x0d, 0x01, 0x01, 0x0b],
        );
        content.extend(der_element(0x05, &[]));
        der_sequence(&content)
    }

    fn test_certificate_pem(private_key: &rsa::PrivateKey) -> String {
        let name_attribute = {
            let mut content = der_element(0x06, &[0x55, 0x04, 0x03]);
            content.extend(der_element(0x0c, b"test-idp"));
            der_sequence(&content)
        };
        let issuer = {
            let set = der_element(0x31, &name_attribute);
            der_sequence(&set)
        };
        let validity = {
            let mut content = der_element(0x17, b"200101000000Z");
            content.extend(der_element(0x17, b"491231235959Z"));
            der_sequence(&content)
        };
        let subject_public_key_info = private_key
            .to_public_key()
            .to_public_key_der()
            .unwrap()
            .as_bytes()
            .to_vec();
        let algorithm = rsa_sha256_algorithm_identifier();
        let mut tbs_content = der_element(0x02, &[0x01]);
        tbs_content.extend_from_slice(&algorithm);
        tbs_content.extend_from_slice(&issuer);
        tbs_content.extend_from_slice(&validity);
        tbs_content.extend_from_slice(&issuer);
        tbs_content.extend_from_slice(&subject_public_key_info);
        let tbs_certificate = der_sequence(&tbs_content);
        let signing_key = rsa::pkcs1v15::SigningKey::<rsa::sha2::Sha256>::new(private_key.clone());
        let signature = signing_key.sign(&tbs_certificate);
        let mut signature_bits = vec![0];
        signature_bits.extend_from_slice(signature.to_bytes().as_ref());
        let mut certificate_content = tbs_certificate;
        certificate_content.extend_from_slice(&algorithm);
        certificate_content.extend(der_element(0x03, &signature_bits));
        let certificate = STANDARD.encode(der_sequence(&certificate_content));

        format!("-----BEGIN CERTIFICATE-----\n{certificate}\n-----END CERTIFICATE-----")
    }

    fn signed_test_response() -> (Document, SigningKey, NodeId, String) {
        let mut document = parse_xml(RESPONSE_FIXTURE).unwrap();
        let (_, assertion) = response_and_assertion(&document).unwrap();
        let assertion_id = document.get_attribute(assertion, "ID").unwrap();
        let mut rng = rand_10::rng();
        let private_key = rsa::PrivateKey::new(&mut rng, 1024).unwrap();
        let encoded = private_key.to_pkcs1_der().unwrap();
        let dsig_private_key = XmlRsaPrivateKey::from_der(encoded.as_bytes()).unwrap();
        let signing_key = SigningKey::rsa(dsig_private_key);
        let certificate_pem = test_certificate_pem(&private_key);
        let signature_node = SignatureBuilder::new(SignatureAlgorithm::RsaSha256)
            .canonicalization(CanonicalizationAlgorithm::Exclusive1_0)
            .prefix("ds")
            .reference(
                ReferenceSpec::new(format!("#{assertion_id}"))
                    .transform(TransformSpec::EnvelopedSignature)
                    .transform(TransformSpec::canonicalization(
                        CanonicalizationAlgorithm::Exclusive1_0,
                    )),
            )
            .build_into(&mut document, assertion)
            .unwrap();
        oxixml_dsig::sign(&mut document, signature_node, &signing_key).unwrap();
        (document, signing_key, assertion, certificate_pem)
    }

    #[test]
    fn sp_metadata_carries_the_entity_id_and_callback_locations() {
        let xml = build_sp_metadata_xml("idp-1", "http://localhost:3000");

        assert!(xml.contains("entityID=\"http://localhost:3000/auth/saml/login/idp-1\""));
        assert!(xml.contains("WantAssertionsSigned=\"true\""));
        assert!(xml.contains("Location=\"http://localhost:3000/auth/saml/callback/idp-1\""));
    }

    #[test]
    fn authn_requests_round_trip_through_the_redirect_binding() {
        let xml = build_authn_request_xml(
            "http://localhost:3000/auth/saml/login/idp-1",
            "https://idp.example.com/sso",
        )
        .unwrap();

        assert!(
            xml.contains("<saml:Issuer>http://localhost:3000/auth/saml/login/idp-1</saml:Issuer>")
        );
        assert!(xml.contains("Destination=\"https://idp.example.com/sso\""));
        assert!(xml.contains("Version=\"2.0\""));
        assert!(xml.contains("ID=\"_"));

        let encoded = deflate_and_encode(&xml).unwrap();
        let decoded = decode_and_inflate(&encoded).unwrap();

        assert_eq!(decoded, xml);
    }

    #[test]
    fn assertion_fixture_yields_id_bearer_window_and_email() {
        let document = parse_xml(RESPONSE_FIXTURE).unwrap();
        let (_, assertion_node) = response_and_assertion(&document).unwrap();
        let assertion = extract_assertion(&document, assertion_node).unwrap();

        assert_eq!(assertion.assertion_id, "_assertion1");
        assert_eq!(
            assertion.valid_until,
            DateTime::parse_from_rfc3339("2030-01-01T00:00:00Z")
                .unwrap()
                .with_timezone(&Utc)
        );
        assert_eq!(assertion.email.as_deref(), Some("jane@example.com"));
        assert!(
            validate_response_status(&document, response_and_assertion(&document).unwrap().0)
                .is_ok()
        );
        assert!(validate_assertion_audience(
            &document,
            assertion_node,
            "https://server/auth/saml/login/idp-1"
        )
        .is_ok());
        assert!(validate_response_destination_and_recipient(
            &document,
            response_and_assertion(&document).unwrap().0,
            assertion_node,
            "https://server/auth/saml/callback/idp-1"
        )
        .is_ok());
    }

    #[test]
    fn xml_parser_rejects_duplicate_attributes() {
        let error = parse_xml(r#"<Response ID="first" ID="second"/>"#).unwrap_err();

        assert!(error
            .messages
            .join(", ")
            .to_lowercase()
            .contains("duplicate"));
    }

    #[test]
    fn xml_parser_decodes_text_entities_once() {
        let document = parse_xml(
            "<Response><NameID>first&amp;middle&#x26;last@example.com</NameID></Response>",
        )
        .unwrap();
        let root = document.document_element().unwrap();
        let name_id = document
            .get_elements_by_tag_name(root, "NameID")
            .next()
            .unwrap();

        assert_eq!(
            document.text_content(name_id).as_deref(),
            Some("first&middle&last@example.com")
        );
    }

    #[test]
    fn xml_parser_rejects_document_types_and_their_entity_declarations() {
        let bare = parse_xml("<!DOCTYPE Response><Response><NameID>a@b.c</NameID></Response>")
            .unwrap_err();
        assert_eq!(
            bare.messages.join(", "),
            "Invalid SAML response: document types are not allowed"
        );

        let internal = parse_xml(
            "<!DOCTYPE Response [<!ENTITY xxe \"EXPANDED\">]><Response><NameID>&xxe;</NameID></Response>",
        )
        .unwrap_err();
        assert_eq!(
            internal.messages.join(", "),
            "Invalid SAML response: document types are not allowed"
        );

        let external = parse_xml(
            "<!DOCTYPE Response [<!ENTITY xxe SYSTEM \"file:///etc/passwd\">]><Response><NameID>&xxe;</NameID></Response>",
        )
        .unwrap_err();
        assert_eq!(
            external.messages.join(", "),
            "Invalid SAML response: document types are not allowed"
        );
    }

    #[test]
    fn xml_parser_rejects_undeclared_entity_references() {
        let in_text = parse_xml("<Response><NameID>&undeclared;</NameID></Response>").unwrap_err();
        assert_eq!(
            in_text.messages.join(", "),
            "Invalid SAML response: the entity `undeclared` is not declared"
        );

        let in_attribute =
            parse_xml("<Response ID=\"&undeclared;\"><NameID>a@b.c</NameID></Response>")
                .unwrap_err();
        assert_eq!(
            in_attribute.messages.join(", "),
            "Invalid SAML response: the entity `undeclared` is not declared"
        );
    }

    #[test]
    fn xml_parser_bounds_nested_entity_expansion() {
        let mut payload = String::from("<!DOCTYPE lolz [<!ENTITY lol \"lol\">");
        for level in 1..10 {
            let previous = format!("lol{level}");
            payload.push_str(&format!("<!ENTITY lol{level} \""));
            for _ in 0..10 {
                payload.push_str(&format!("&{previous};"));
            }
            payload.push_str("\">");
        }
        payload.push_str("]><Response><NameID>&lol9;</NameID></Response>");

        let error = parse_xml(&payload).unwrap_err();

        assert_eq!(
            error.messages.join(", "),
            "Invalid SAML response: document types are not allowed"
        );
    }

    #[test]
    fn xml_parser_never_resolves_an_external_entity() {
        let secret_path = std::env::temp_dir().join(format!(
            "nudge-saml-external-entity-{}.txt",
            Uuid::new_v4().simple()
        ));
        std::fs::write(&secret_path, "NUDGE-EXTERNAL-ENTITY-SECRET").unwrap();
        let payload = format!(
            "<!DOCTYPE Response [<!ENTITY xxe SYSTEM \"file://{}\">]><Response><NameID>&xxe;</NameID></Response>",
            secret_path.display()
        );

        let error = parse_xml(&payload).unwrap_err();

        assert_eq!(
            error.messages.join(", "),
            "Invalid SAML response: document types are not allowed"
        );
        assert!(!error
            .messages
            .join(", ")
            .contains("NUDGE-EXTERNAL-ENTITY-SECRET"));
        std::fs::remove_file(&secret_path).unwrap();
    }

    #[test]
    fn email_attributes_follow_profile_email_then_mail_then_name_id() {
        let fixture = RESPONSE_FIXTURE.replace(
            "</saml:AttributeStatement>",
            "<saml:Attribute Name=\"email\"><saml:AttributeValue>primary&#x40;example.com</saml:AttributeValue></saml:Attribute></saml:AttributeStatement>",
        );
        let document = parse_xml(&fixture).unwrap();
        let (_, assertion_node) = response_and_assertion(&document).unwrap();
        let assertion = extract_assertion(&document, assertion_node).unwrap();

        assert_eq!(assertion.email.as_deref(), Some("primary@example.com"));
    }

    #[test]
    fn email_falls_back_to_name_id_when_no_attributes_match() {
        let fixture = RESPONSE_FIXTURE
            .replace(
                r#"<saml:AttributeStatement>
          <saml:Attribute Name="mail"><saml:AttributeValue>jane@example.com</saml:AttributeValue></saml:Attribute>
        </saml:AttributeStatement>"#,
                "",
            );

        let document = parse_xml(&fixture).unwrap();
        let (_, assertion_node) = response_and_assertion(&document).unwrap();
        let assertion = extract_assertion(&document, assertion_node).unwrap();

        assert_eq!(assertion.email.as_deref(), Some("fallback@example.com"));
    }

    #[test]
    fn assertions_without_a_bearer_confirmation_are_rejected() {
        let fixture = RESPONSE_FIXTURE.replace(
            "urn:oasis:names:tc:SAML:2.0:cm:bearer",
            "urn:oasis:names:tc:SAML:2.0:cm:holder-of-key",
        );

        let document = parse_xml(&fixture).unwrap();
        let (_, assertion_node) = response_and_assertion(&document).unwrap();

        let error = extract_assertion(&document, assertion_node).unwrap_err();

        assert_eq!(error.code, "SSO_AUTH_FAILED");
        assert_eq!(
            error.messages.join(", "),
            "SAML assertion has no ID or bearer NotOnOrAfter"
        );
    }

    #[test]
    fn assertions_without_an_id_are_rejected() {
        let fixture = RESPONSE_FIXTURE.replace("ID=\"_assertion1\"", "");

        let document = parse_xml(&fixture).unwrap();
        let (_, assertion_node) = response_and_assertion(&document).unwrap();
        let error = extract_assertion(&document, assertion_node).unwrap_err();

        assert_eq!(error.code, "SSO_AUTH_FAILED");
    }

    #[test]
    fn expired_conditions_are_rejected() {
        let fixture = RESPONSE_FIXTURE.replace(
            "NotBefore=\"2020-01-01T00:00:00Z\" NotOnOrAfter=\"2030-01-01T00:00:00Z\"",
            "NotBefore=\"2020-01-01T00:00:00Z\" NotOnOrAfter=\"2021-01-01T00:00:00Z\"",
        );

        let document = parse_xml(&fixture).unwrap();
        let (_, assertion_node) = response_and_assertion(&document).unwrap();
        let error = extract_assertion(&document, assertion_node).unwrap_err();

        assert_eq!(error.messages.join(", "), "SAML assertion has expired");
    }

    #[test]
    fn future_conditions_are_rejected() {
        let fixture = RESPONSE_FIXTURE.replace(
            "NotBefore=\"2020-01-01T00:00:00Z\"",
            "NotBefore=\"2100-01-01T00:00:00Z\"",
        );

        let document = parse_xml(&fixture).unwrap();
        let (_, assertion_node) = response_and_assertion(&document).unwrap();
        let error = extract_assertion(&document, assertion_node).unwrap_err();

        assert_eq!(error.messages.join(", "), "SAML assertion is not yet valid");
    }

    #[test]
    fn signed_assertion_verifies_with_its_configured_key() {
        let (document, signing_key, assertion, _) = signed_test_response();

        verify_assertion_with_key(
            &document,
            assertion,
            &FixedKey::new(signing_key.verification_key()),
        )
        .unwrap();
    }

    #[test]
    fn signed_assertion_verifies_with_the_stored_certificate() {
        let (document, _, assertion, certificate) = signed_test_response();

        verify_assertion_with_certificate(&document, assertion, &certificate).unwrap();
    }

    #[test]
    fn signed_assertion_rejects_a_different_idp_certificate() {
        let (document, _, assertion, _) = signed_test_response();
        let certificate = format!(
            "-----BEGIN CERTIFICATE-----\n{TEST_CERTIFICATE_BASE64}\n-----END CERTIFICATE-----"
        );

        let error =
            verify_assertion_with_certificate(&document, assertion, &certificate).unwrap_err();

        assert_eq!(
            error.messages.join(", "),
            "Authentication error: Invalid signature"
        );
    }

    #[test]
    fn signed_assertion_rejects_changed_claims() {
        let (mut document, signing_key, assertion, _) = signed_test_response();
        let value = document
            .get_elements_by_tag_name_ns(
                assertion,
                Some(SAML_ASSERTION_NAMESPACE),
                "AttributeValue",
            )
            .next()
            .unwrap();
        document
            .set_text_content(value, "changed@example.com")
            .unwrap();

        let error = verify_assertion_with_key(
            &document,
            assertion,
            &FixedKey::new(signing_key.verification_key()),
        )
        .unwrap_err();

        assert_eq!(
            error.messages.join(", "),
            "Authentication error: Invalid signature"
        );
    }

    #[test]
    fn callback_rejects_an_assertion_for_another_provider() {
        let (document, _, assertion, _) = signed_test_response();

        let error = validate_assertion_audience(
            &document,
            assertion,
            "https://server/auth/saml/login/another-idp",
        )
        .unwrap_err();

        assert_eq!(
            error.messages.join(", "),
            "Authentication error: SAML assertion audience mismatch"
        );
    }

    #[test]
    fn signed_assertion_rejects_a_wrapped_duplicate_id() {
        let (document, signing_key, _, _) = signed_test_response();
        let wrapped = document.to_xml().replace(
            "</samlp:Response>",
            "<attacker ID=\"_assertion1\">decoy@example.com</attacker></samlp:Response>",
        );
        let document = parse_xml(&wrapped).unwrap();
        let (_, assertion) = response_and_assertion(&document).unwrap();

        let error = verify_assertion_with_key(
            &document,
            assertion,
            &FixedKey::new(signing_key.verification_key()),
        )
        .unwrap_err();

        assert_eq!(
            error.messages.join(", "),
            "Authentication error: Invalid signature"
        );
    }

    #[test]
    fn callback_rejects_duplicate_assertions() {
        let fixture = RESPONSE_FIXTURE.replace(
            "</samlp:Response>",
            "<saml:Assertion xmlns:saml=\"urn:oasis:names:tc:SAML:2.0:assertion\" ID=\"_assertion2\"/></samlp:Response>",
        );
        let document = parse_xml(&fixture).unwrap();

        assert!(response_and_assertion(&document).is_err());
    }

    #[test]
    fn invalid_base64_responses_are_rejected() {
        assert!(decode_saml_response("not base64!!").is_err());
        assert!(decode_saml_response("").is_err());
    }

    #[tokio::test]
    async fn redis_replay_guard_consumes_an_assertion_only_once() {
        let Some(redis_url) = crate::test_support::test_redis_url() else {
            return;
        };
        let client = redis::Client::open(redis_url).unwrap();
        let identity_provider_id = Uuid::new_v4().to_string();
        let assertion_id = format!("_{}", Uuid::new_v4().simple());
        let valid_until = Utc::now() + chrono::Duration::minutes(5);

        consume_assertion_in_redis(&client, &identity_provider_id, &assertion_id, valid_until)
            .await
            .unwrap();
        let replay =
            consume_assertion_in_redis(&client, &identity_provider_id, &assertion_id, valid_until)
                .await
                .unwrap_err();

        assert_eq!(
            replay.messages.join(", "),
            "SAML assertion has already been used"
        );

        let mut connection = client.get_multiplexed_async_connection().await.unwrap();
        let _: i64 = redis::cmd("DEL")
            .arg(format!(
                "saml-assertion:consumed:{identity_provider_id}:{assertion_id}"
            ))
            .query_async(&mut connection)
            .await
            .unwrap();
    }
}
