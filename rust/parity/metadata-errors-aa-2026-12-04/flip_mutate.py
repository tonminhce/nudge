#!/usr/bin/env python3
"""Apply or undo one named mutation of the metadata error-location code paths.

Each mutant removes one mechanism that a pin on this block depends on: the eight that make a
`/metadata` validation error carry the reference's `locations` entry, the four that keep the
reference's root fields declared, the seven that build an introspected `type` reference, the two
that make `checkUserExists` answer `exists:false` instead of erroring, the four that shape the two
planes' JSON content types, the four that make `renewToken` rotate a real token pair, and the six
that route a public auth root into its `auth::` handler instead of the stub node. A mutant that no
pin notices means that mechanism is unproven. `anchors` counts the matches for every anchor
without writing anything.

Prints `ANCHOR_HITS=<n>` and exits 3 when an anchor is not unique, so a renamed or duplicated
site cannot silently skip a flip leg.
"""

import sys

SEL = "crates/server/src/metadata/api/selection.rs"
GQL = "crates/server/src/metadata/api/graphql.rs"
HDL = "crates/server/src/metadata/api/handlers.rs"
API = "crates/server/src/metadata/api.rs"
CHS = "crates/server/src/routes/json_charset.rs"

RENEW_PAIR = (
    "    Ok(json!({\n"
    '        "tokens": token_pair_node(\n'
    "            issued.access_token,\n"
    "            issued.refresh_token,\n"
    "            state.config.access_token_expires_in_secs,\n"
    "            state.config.refresh_token_expires_in_secs,\n"
    "        ),\n"
    "    }))\n"
    "}\n"
    "\n"
    "fn public_argument_json<'a>(\n"
)

TYPE_ARM = (
    '            "type" => declared_type\n'
    "                .map(|text| introspected_type_ref_answer(text, &selection.selection))\n"
    "                .unwrap_or(Value::Null),\n"
)
OBJECT_LOOKUP = (
    "                    object_field_type(type_name, name)\n"
    "                        .or_else(|| scalar_field_type(type_name, name))\n"
)
ROOT_TEXTS = (
    "                    ROOT_TYPE_TEXTS\n"
    "                        .iter()\n"
    "                        .find(|(root, _)| *root == name)\n"
    "                        .map(|(_, text)| *text)\n"
)
INPUT_TYPE = (
    "                    input_field_deprecation(type_name, name),\n"
    "                    None,\n"
    "                    Some(type_text),\n"
)
ARG_TYPE = (
    "                    argument_deprecation(root_name, field_name, arg),\n"
    "                    None,\n"
    "                    Some(type_text),\n"
)
MALFORMED_OK = "    Ok(crate::auth::service::normalize_email(email).ok())\n"
EMPTY_GUARD = (
    '    if email.trim().is_empty() {\n'
    '        return Err(argument_should_not_be_empty("email"));\n'
    "    }\n"
    "\n" + MALFORMED_OK
)
EXISTS_LEAF = "the reference declares CheckUserExist.exists as Boolean!"

OBJECT_SPREAD = (
    "        if let Some(condition) = field.type_condition.as_deref() {\n"
    "            if !known_type(condition) {\n"
    "                errors.push(unknown_type_error(\n"
    "                    condition,\n"
    "                    type_condition_position(raw, condition, field),\n"
)
UNION_SPREAD = (
    "        let Some((_, member_fields)) = members.iter().find(|(name, _)| *name == condition)"
    " else {\n"
    "            if !known_type(condition) {\n"
    "                errors.push(unknown_type_error(\n"
    "                    condition,\n"
    "                    type_condition_position(raw, condition, field),\n"
)

MUTANTS = {
    "object-spread-position": (
        SEL,
        OBJECT_SPREAD,
        OBJECT_SPREAD.replace("type_condition_position(raw, condition, field)", "None"),
        "edges { node { ... on Nope",
    ),
    "union-spread-position": (
        SEL,
        UNION_SPREAD,
        UNION_SPREAD.replace("type_condition_position(raw, condition, field)", "None"),
        "getPageLayoutWidget",
    ),
    "input-object-key-position": (
        SEL,
        "                child.and_then(|(_, lit)| lit.key_position()),",
        "                None,",
        "bogusZzz",
    ),
    "input-value-position": (
        SEL,
        "                lit.position(),",
        "                None,",
        "first: \"one\"",
    ),
    "subscription-locations": (
        SEL,
        "        let mut errors = vec![\n"
        "            GraphQlError::validation(ANONYMOUS_SUBSCRIPTION_INTROSPECTION)\n"
        "                .with_locations(&[(field.line, field.column)]),\n"
        "        ];\n",
        "        let mut errors = vec![GraphQlError::validation(\n"
        "            ANONYMOUS_SUBSCRIPTION_INTROSPECTION,\n"
        "        )];\n",
        "the introspection refusal locates the top level field",
    ),
    "condition-offset": (
        SEL,
        "    Some(source_position(raw, found + 3))",
        "    Some(source_position(raw, found))",
        "getPageLayoutWidget",
    ),
    "parser-key-stamp": (
        GQL,
        "                    value.key_line = key_line;",
        "                    value.key_line = 0;",
        "bogusZzz",
    ),
    "parser-value-stamp": (
        GQL,
        "                    value.line = value_line;",
        "                    value.line = 0;",
        "first: \"one\"",
    ),
    "root-fields-current-workspace": (
        SEL,
        '    ("currentUserSessions", "UserSession"),\n    ("currentWorkspace", "Workspace"),\n',
        '    ("currentUserSessions", "UserSession"),\n',
        "currentWorkspace is declared by the live reference",
    ),
    "root-fields-record-permissions": (
        SEL,
        '    ("recordPermissions", "RecordPermissionsResult"),\n',
        "",
        "recordPermissions is declared by the live reference",
    ),
    "root-fields-complete-file-upload": (
        SEL,
        '    ("completeFileUpload", "FileWithSignedUrl"),\n',
        "",
        "completeFileUpload is declared by the live reference",
    ),
    "root-fields-create-file-upload": (
        SEL,
        '    ("createFileUpload", "FileUploadTarget"),\n',
        "",
        "createFileUpload is declared by the live reference",
    ),
    "type-arm-removed": (
        SEL,
        TYPE_ARM,
        '            "type" => Value::Null,\n',
        EXISTS_LEAF,
    ),
    "type-scalar-table-fallback": (
        SEL,
        OBJECT_LOOKUP,
        "                    object_field_type(type_name, name)\n",
        EXISTS_LEAF,
    ),
    "type-non-null-wrapper": (
        SEL,
        '        ("NON_NULL", None, stripped)\n',
        '        ("NON_NULL", Some(stripped), "")\n',
        EXISTS_LEAF,
    ),
    "type-list-wrapper": (
        SEL,
        '        ("LIST", None, rest)\n',
        '        ("LIST", Some(rest), "")\n',
        "a list member keeps its own NON_NULL wrapper",
    ),
    "type-root-texts": (
        SEL,
        ROOT_TEXTS,
        "                    None\n",
        "a root field resolves through ROOT_TYPE_TEXTS",
    ),
    "type-input-field": (
        SEL,
        INPUT_TYPE,
        "                    input_field_deprecation(type_name, name),\n"
        "                    None,\n"
        "                    None,\n",
        "an input object field carries its type reference too",
    ),
    "type-argument": (
        SEL,
        ARG_TYPE,
        "                    argument_deprecation(root_name, field_name, arg),\n"
        "                    None,\n"
        "                    None,\n",
        "an introspected argument carries the same wrapper chain as a field",
    ),
    "check-user-malformed-refused": (
        HDL,
        MALFORMED_OK,
        "    crate::auth::service::normalize_email(email)\n"
        "        .map(Some)\n"
        '        .map_err(|_| GraphQlError::user_input("Email is not a valid email address"))\n',
        "so the root must not error",
    ),
    "check-user-empty-allowed": (
        HDL,
        EMPTY_GUARD,
        MALFORMED_OK,
        "an empty email must be refused rather than answered as absent",
    ),
    "rejection-marker-removed": (
        API,
        "    if credential_less {\n        response\n    } else {\n"
        "        mark_bare_content_type(response)\n    }\n",
        "    response\n",
        "must carry the marker that keeps it bare",
    ),
    "rejection-marks-the-credential-less-leg": (
        API,
        "    if credential_less {\n        response\n    } else {\n"
        "        mark_bare_content_type(response)\n    }\n",
        "    mark_bare_content_type(response)\n",
        "must reach the charset layer unmarked",
    ),
    "charset-layer-ignores-marker": (
        CHS,
        "    if keeps_bare_content_type(&path, response.status())\n"
        "        || response.extensions().get::<BareContentType>().is_some()\n"
        "    {\n",
        "    if keeps_bare_content_type(&path, response.status()) {\n",
        "must not be rewritten here",
    ),
    "core-plane-bare-downgrade-added": (
        CHS,
        "    if keeps_bare_content_type(&path, response.status())\n"
        "        || response.extensions().get::<BareContentType>().is_some()\n"
        "    {\n"
        "        return response;\n"
        "    }\n",
        "    if keeps_bare_content_type(&path, response.status())\n"
        "        || response.extensions().get::<BareContentType>().is_some()\n"
        "    {\n"
        '        let core_stamped = (path == "/graphql" || path.starts_with("/graphql/"))\n'
        "            && response\n"
        "                .headers()\n"
        "                .get(CONTENT_TYPE)\n"
        "                .and_then(|value| value.to_str().ok())\n"
        "                .is_some_and(|value| value == CHARSET_JSON);\n"
        "        if core_stamped {\n"
        "            response\n"
        "                .headers_mut()\n"
        "                .insert(CONTENT_TYPE, HeaderValue::from_static(BARE_JSON));\n"
        "        }\n"
        "        return response;\n"
        "    }\n",
        "the reference answers ten of the fifteen measured core error legs with the utf-8 charset",
    ),
    "renew-arm-removed": (
        HDL,
        "        RENEW_TOKEN_FIELD => renew_token(state, selection, variables).await,\n"
        "        SIGN_UP_FIELD => sign_up(state, selection, variables).await,\n",
        "        SIGN_UP_FIELD => sign_up(state, selection, variables).await,\n",
        "Cannot query field",
    ),
    "renew-argument-renamed": (
        HDL,
        'let app_token = public_argument_text(selection, variables, "appToken")',
        'let app_token = public_argument_text(selection, variables, "refreshToken")',
        "appToken is required",
    ),
    "renew-error-mapped-to-internal": (
        HDL,
        "    let issued = crate::auth::service::renew_token(state, &app_token)\n"
        "        .await\n"
        "        .map_err(|error| auth_graphql_error(&error))?;",
        "    let issued = crate::auth::service::renew_token(state, &app_token)\n"
        "        .await\n"
        "        .map_err(|error| GraphQlError::internal(error.to_string()))?;",
        "INTERNAL_SERVER_ERROR",
    ),
    "renew-token-echoed-not-rotated": (
        HDL,
        RENEW_PAIR,
        RENEW_PAIR.replace("issued.refresh_token,", "app_token,"),
        "rotates the refresh token instead of echoing",
    ),
    "sign-up-arm-removed": (
        HDL,
        "        SIGN_UP_FIELD => sign_up(state, selection, variables).await,\n"
        "        EMAIL_PASSWORD_RESET_LINK_FIELD => {",
        "        EMAIL_PASSWORD_RESET_LINK_FIELD => {",
        "the reference validates the signUp email through the same DTO rule",
    ),
    "email-password-reset-link-arm-removed": (
        HDL,
        "        EMAIL_PASSWORD_RESET_LINK_FIELD => {\n"
        "            email_password_reset_link(state, selection, variables).await\n"
        "        }\n"
        "        VALIDATE_PASSWORD_RESET_TOKEN_FIELD => {",
        "        VALIDATE_PASSWORD_RESET_TOKEN_FIELD => {",
        "the reference refuses a malformed address with the class-validator email rule",
    ),
    "validate-password-reset-token-arm-removed": (
        HDL,
        "        VALIDATE_PASSWORD_RESET_TOKEN_FIELD => {\n"
        "            validate_password_reset_token(state, selection, variables).await\n"
        "        }\n"
        "        UPDATE_PASSWORD_VIA_RESET_TOKEN_FIELD => {",
        "        UPDATE_PASSWORD_VIA_RESET_TOKEN_FIELD => {",
        "the reference refuses an unknown token with FORBIDDEN Token is invalid",
    ),
    "update-password-via-reset-token-arm-removed": (
        HDL,
        "        UPDATE_PASSWORD_VIA_RESET_TOKEN_FIELD => {\n"
        "            update_password_via_reset_token(state, selection, variables).await\n"
        "        }\n"
        "        RESEND_EMAIL_VERIFICATION_TOKEN_FIELD => {",
        "        RESEND_EMAIL_VERIFICATION_TOKEN_FIELD => {",
        "the reference refuses the write with the same FORBIDDEN Token is invalid",
    ),
    "resend-email-verification-token-arm-removed": (
        HDL,
        "        RESEND_EMAIL_VERIFICATION_TOKEN_FIELD => {\n"
        "            resend_email_verification_token(state, selection, variables).await\n"
        "        }\n"
        "        VERIFY_EMAIL_AND_GET_LOGIN_TOKEN_FIELD => {",
        "        VERIFY_EMAIL_AND_GET_LOGIN_TOKEN_FIELD => {",
        "so an empty value is a validation refusal",
    ),
    "verify-email-and-get-login-token-arm-removed": (
        HDL,
        "        VERIFY_EMAIL_AND_GET_LOGIN_TOKEN_FIELD => {\n"
        "            verify_email_and_get_login_token(state, selection, variables).await\n"
        "        }\n"
        "        name => match anonymous_stub_answer(name) {",
        "        name => match anonymous_stub_answer(name) {",
        "maps onto that envelope rather than INTERNAL_SERVER_ERROR",
    ),
    "invalid-token-friendly-message-removed": (
        HDL,
        "        return GraphQlError::forbidden(error.messages.first().cloned().unwrap_or_default())\n"
        "            .with_sub_code(error.code)\n"
        "            .with_user_friendly_message(auth_friendly_message(error.code));\n",
        "        return GraphQlError::forbidden(error.messages.first().cloned().unwrap_or_default())\n"
        "            .with_sub_code(error.code);\n",
        "the reference stamps INVALID_TOKEN with its own descriptor",
    ),
    "verification-not-required-friendly-message-removed": (
        HDL,
        "        return GraphQlError::user_input(error.messages.first().cloned().unwrap_or_default())\n"
        "            .with_sub_code(error.code)\n"
        "            .with_user_friendly_message(auth_friendly_message(error.code));\n",
        "        return GraphQlError::user_input(error.messages.first().cloned().unwrap_or_default())\n"
        "            .with_sub_code(error.code);\n",
        "the refusal carries its own subCode and descriptor",
    ),
    "two-factor-arm-removed": (
        API,
        '            "TWO_FACTOR_AUTHENTICATION_VERIFICATION_REQUIRED"\n'
        "            | \"TWO_FACTOR_AUTHENTICATION_PROVISION_REQUIRED\" => "
        "Self::unauthenticated(message),\n"
        "            _ => Self::internal(message),",
        "            _ => Self::internal(message),",
        "is raised with status 401 by the auth layer, so the metadata plane may not",
    ),
    "invitation-friendly-message-removed": (
        HDL,
        '        "INVALID_INVITATION" => "There is an issue with your invitation. Please try '
        'again.",\n        "USER_NOT_FOUND"',
        '        "USER_NOT_FOUND"',
        "the invitation refusal carries its own descriptor, not the catalogue's fallback",
    ),
    "resend-workspace-invitation-arm-removed": (
        HDL,
        '        "resendWorkspaceInvitation" if !ctx.is_query => '
        "resend_workspace_invitation_root(ctx).await,\n"
        "        name if super::service::stub_root(name).is_some() => stub_root(ctx).await,",
        "        name if super::service::stub_root(name).is_some() => stub_root(ctx).await,",
        "a dead app token must be refused by the invitation lookup rather than answered with the",
    ),
    "invitation-uuid-cast-friendly-removed": (
        HDL,
        '        ))\n        .with_user_friendly_message("An error occurred."));',
        '        ));',
        "the cast refusal has no descriptor of its own",
    ),
}


GROUPS = {
    "locations": (
        "condition-offset",
        "input-object-key-position",
        "input-value-position",
        "object-spread-position",
        "parser-key-stamp",
        "parser-value-stamp",
        "subscription-locations",
        "union-spread-position",
    ),
    "root-fields": (
        "root-fields-current-workspace",
        "root-fields-record-permissions",
        "root-fields-complete-file-upload",
        "root-fields-create-file-upload",
    ),
    "type-ref": (
        "type-arm-removed",
        "type-input-field",
        "type-list-wrapper",
        "type-non-null-wrapper",
        "type-root-texts",
        "type-scalar-table-fallback",
        "type-argument",
    ),
    "check-user": (
        "check-user-empty-allowed",
        "check-user-malformed-refused",
    ),
    "content-type": (
        "charset-layer-ignores-marker",
        "core-plane-bare-downgrade-added",
        "rejection-marker-removed",
        "rejection-marks-the-credential-less-leg",
    ),
    "auth-renew": (
        "renew-arm-removed",
        "renew-argument-renamed",
        "renew-error-mapped-to-internal",
        "renew-token-echoed-not-rotated",
    ),
    "auth-roots": (
        "sign-up-arm-removed",
        "email-password-reset-link-arm-removed",
        "validate-password-reset-token-arm-removed",
        "update-password-via-reset-token-arm-removed",
        "resend-email-verification-token-arm-removed",
        "verify-email-and-get-login-token-arm-removed",
        "invalid-token-friendly-message-removed",
        "verification-not-required-friendly-message-removed",
    ),
    "invitation-2fa": (
        "two-factor-arm-removed",
        "invitation-friendly-message-removed",
        "resend-workspace-invitation-arm-removed",
        "invitation-uuid-cast-friendly-removed",
    ),
}


def main():
    mode = sys.argv[1]
    if mode == "names":
        for name in GROUPS[sys.argv[2]]:
            print(name)
        return 0
    names = sys.argv[2:] or sorted(MUTANTS)
    root = "/Users/tonminh-mac/Documents/GitHub/nudge/.worktrees/meta-converge/rust/"

    drifted = []
    for name in names:
        rel, old, new, expect = MUTANTS[name]
        text = open(root + rel).read()
        if mode == "anchors":
            hits = text.count(old)
            restored = text.count(new) if new else 0
            print("ANCHOR %s hits=%d reverse_hits=%d file=%s" % (name, hits, restored, rel))
            if hits != 1:
                drifted.append(name)
            continue
        if mode == "expect":
            print("EXPECT %s %s" % (name, expect))
            continue
        source, target = (old, new) if mode == "apply" else (new, old)
        hits = text.count(source)
        if hits != 1:
            print("ANCHOR_HITS=%d for %s" % (hits, name))
            return 3
        open(root + rel, "w").write(text.replace(source, target))
        print("%s %s %s" % (mode.upper(), name, rel))
    if drifted:
        print("ANCHOR_CENSUS_FAILED=%s" % " ".join(drifted))
        return 3
    return 0


if __name__ == "__main__":
    sys.exit(main())
