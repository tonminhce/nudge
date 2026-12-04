#!/usr/bin/env python3
"""Apply or undo one named mutation of the metadata error-location code paths.

Each mutant removes one mechanism that a pin on this block depends on: the eight that make a
`/metadata` validation error carry the reference's `locations` entry, the four that keep the
reference's root fields declared, the seven that build an introspected `type` reference, the two
that make `checkUserExists` answer `exists:false` instead of erroring, the four that shape the two
planes' JSON content types, and the four that make `renewToken` rotate a real token pair. A mutant
that no pin notices means that mechanism is unproven. `anchors` counts the matches for every anchor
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
    "fn invite_hash_argument("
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
    '        return Err(GraphQlError::user_input("email should not be empty"));\n'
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
        "        name => match anonymous_stub_answer(name) {",
        "        name => match anonymous_stub_answer(name) {",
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
