#!/usr/bin/env python3
"""Apply or undo one named mutation of the metadata payload-framing code in `metadata/api.rs`.

Every mutant removes one mechanism the pin `a_metadata_payload_is_refused_by_the_layer_that_reads_it`
depends on: which media type each layer parses, the parameter names the reference accepts, the type
word it prints, which layer's refusal declares the supported methods, and which status each refusal
carries. A mutant that no leg notices means that mechanism is unproven, so the group also records
the sites it deliberately does NOT flip and why.

Prints `ANCHOR_HITS=<n>` and exits 3 when an anchor is not unique, so a renamed or duplicated site
cannot silently skip a flip leg.
"""

import sys

API = "crates/server/src/metadata/api.rs"

# The pin mirrors this frame as its own expectation, so the anchors carry the function head and the
# trailing comma that only the product's `json!` argument has.
PARSER_HEAD = (
    "fn payload_parser_refusal(headers: &HeaderMap) -> Response {\n"
    "    graphql_json_response(\n"
    "        StatusCode::BAD_REQUEST,\n"
    "        headers,\n"
    '        json!({\n            "errors": [{\n'
)

FRAMING_MUTANTS = {
    "media-case-and-parameters-unnormalized": (
        API,
        "        .split(';')\n"
        "        .next()\n"
        "        .unwrap_or_default()\n"
        "        .trim()\n"
        "        .to_lowercase()\n}",
        "        .split(';')\n"
        "        .next()\n"
        "        .unwrap_or_default()\n"
        "        .to_string()\n}",
        "leg media type with parameters and mixed case",
    ),
    "form-media-arm-narrowed": (
        API,
        '        FORM_MEDIA_TYPE | "" => form_payload(bytes, headers),',
        "        FORM_MEDIA_TYPE => form_payload(bytes, headers),",
        "leg body with no declared media type",
    ),
    "graphql-media-arm-dropped": (
        API,
        "        GRAPHQL_MEDIA_TYPE => RequestPayload::Parsed(GraphqlRequestBody {\n"
        "            query: Some(String::from_utf8_lossy(bytes).to_string()),\n"
        "            operation_name: None,\n"
        "            variables: None,\n"
        "            extensions: None,\n"
        "        }),\n",
        "",
        "leg raw document media type",
    ),
    "json-media-arm-parsed-as-form": (
        API,
        "        JSON_CONTENT_TYPE => json_payload(bytes, headers),",
        "        JSON_CONTENT_TYPE => form_payload(bytes, headers),",
        "leg json object with no document parameter",
    ),
    "plus-sign-not-a-space": (
        API,
        "    percent_encoding::percent_decode_str(&raw.replace('+', \" \"))",
        "    percent_encoding::percent_decode_str(raw)",
        "leg form document whose spacing came from a plus sign",
    ),
    "percent-decoding-dropped": (
        API,
        "    percent_encoding::percent_decode_str(&raw.replace('+', \" \"))\n"
        "        .decode_utf8_lossy()\n"
        "        .into_owned()",
        "    raw.to_string()",
        "leg form document with a bracketed variables value",
    ),
    "repeated-form-name-not-a-list": (
        API,
        "                *repeated = true;",
        "                let _ = repeated;",
        "leg form document repeated so the reference sees a list",
    ),
    "bracketed-name-suffix-kept": (
        API,
        '        let name = decoded.strip_suffix("[]").unwrap_or(&decoded).to_string();',
        "        let name = decoded;",
        "leg form document with a bracketed variables value",
    ),
    "bracketed-name-not-a-list": (
        API,
        "            None => fields.push((name, vec![value], bracketed)),",
        "            None => fields.push((name, vec![value], false)),",
        "leg form document with a bracketed variables value",
    ),
    "null-parameter-refused": (
        API,
        "        Value::Null | Value::Object(_) => None,",
        '        Value::Object(_) => None,\n        Value::Null => Some("object"),',
        "leg body with a null variables value",
    ),
    "array-word-is-object": (
        API,
        '        Value::Array(_) => Some("array"),',
        '        Value::Array(_) => Some("object"),',
        # the pin is one #[test] looping a table, so it aborts on the FIRST mismatched leg: the bracketed
        # row precedes the array row in the table and asserts the same word.
        "leg form document with a bracketed variables value",
    ),
    "boolean-word-is-object": (
        API,
        '        Value::Bool(_) => Some("boolean"),',
        '        Value::Bool(_) => Some("object"),',
        "leg body with a boolean extensions value",
    ),
    "number-word-is-string": (
        API,
        '        Value::Number(_) => Some("number"),',
        '        Value::Number(_) => Some("string"),',
        # same table-abort as array-word-is-object: the document-word row comes first and asserts "number".
        "leg document parameter that is not a string",
    ),
    "empty-form-variables-exempt": (
        API,
        '            "variables" => body.variables = Some(value),',
        '            "variables" => {\n'
        "                if !matches!(&value, Value::String(text) if text.is_empty()) {\n"
        "                    body.variables = Some(value);\n"
        "                }\n"
        "            }",
        "leg form document with an empty variables value",
    ),
    "unknown-form-name-accepted": (
        API,
        "        if !REQUEST_PARAMETERS.contains(&name.as_str()) {\n"
        "            return RequestPayload::Refusal(unexpected_parameter_refusal(&name, headers));\n"
        "        }",
        "",
        "leg form body that is not a parameter pair",
    ),
    "null-document-refused": (
        API,
        "        Some(Value::String(_)) | Some(Value::Null) => RequestPayload::Parsed(",
        "        Some(Value::String(_)) => RequestPayload::Parsed(",
        "leg document parameter that is null",
    ),
    "parameter-order-flipped": (
        API,
        '        ("variables", body.variables.as_ref()),\n'
        '        ("extensions", body.extensions.as_ref()),',
        '        ("extensions", body.extensions.as_ref()),\n'
        '        ("variables", body.variables.as_ref()),',
        "leg body with two unusable parameters",
    ),
    "unexpected-parameter-declares-methods": (
        API,
        '        format!("Unexpected parameter \\"{name}\\" in the request body."),\n'
        "        headers,\n"
        "        false,",
        '        format!("Unexpected parameter \\"{name}\\" in the request body."),\n'
        "        headers,\n"
        "        true,",
        "leg form body that is not a parameter pair",
    ),
    "method-declaration-flag-ignored": (
        API,
        "    if declares_methods {\n"
        "        declare_supported_methods(response)\n"
        "    } else {\n"
        "        response\n"
        "    }",
        "    response",
        # the first leg whose frame is built through the declaring helper is the array/batching refusal;
        # the rows before it answer through query_less_refusal, which declares on its own line.
        "leg json array body",
    ),
    "unknown-json-key-accepted": (
        API,
        "    if let Some(key) = fields\n"
        "        .keys()\n"
        "        .find(|key| !REQUEST_PARAMETERS.contains(&key.as_str()))\n"
        "    {\n"
        "        return RequestPayload::Refusal(unexpected_parameter_refusal(key, headers));\n"
        "    }",
        "",
        "leg json body with an unknown parameter",
    ),
    # Re-anchored: the strict `from_value::<GraphqlRequestBody>` arm this mutant used to remove is
    # gone, so the missing-key refusal is now reached through `query_less_refusal` in `json_payload`.
    # The mutant replaces that call with the parameter-layer refusal the pre-fix server actually
    # answered (400, content-length 116) instead of the reference's 200 "Must provide query string.".
    "missing-query-key-parsed": (
        API,
        "        None => RequestPayload::Refusal(query_less_refusal(headers)),",
        "        None => RequestPayload::Refusal(unexpected_parameter_refusal(\"\", headers)),",
        "leg json object with no document parameter",
    ),
    "parser-refusal-loses-original-error": (
        API,
        '                        "name": "SyntaxError",\n'
        '                        "message": "Unexpected end of JSON input, \\"\\" is not valid JSON",',
        '                        "name": "TypeError",\n'
        '                        "message": "Unexpected end of JSON input, \\"\\" is not valid JSON",',
        "leg json body that does not parse",
    ),
    "parser-refusal-message-swapped": (
        API,
        PARSER_HEAD + '                "message": POST_BODY_INVALID_JSON,',
        PARSER_HEAD + '                "message": "Must provide query string.",',
        # the only witness of this frame is the empty-body leg; before it was added both parser mutants
        # sat on the query-less leg, which asserts a different frame, and the flip read RC=0.
        "leg json body that does not parse",
    ),
    "media-refusal-status-400": (
        API,
        "        StatusCode::UNSUPPORTED_MEDIA_TYPE,",
        "        StatusCode::BAD_REQUEST,",
        "leg media type neither layer parses",
    ),
    "media-refusal-carries-a-body": (
        API,
        "        axum::body::Body::empty(),",
        '        axum::body::Body::from("nope"),',
        "leg media type neither layer parses",
    ),
    "query-less-refusal-status-400": (
        API,
        "fn query_less_refusal(headers: &HeaderMap) -> Response {\n"
        "    declare_supported_methods(graphql_json_response(\n"
        "        StatusCode::OK,",
        "fn query_less_refusal(headers: &HeaderMap) -> Response {\n"
        "    declare_supported_methods(graphql_json_response(\n"
        "        StatusCode::BAD_REQUEST,",
        # the status of this refusal has a second, name-free witness: the direct pin in api.rs.
        "leg a query-less frame",
    ),
    "query-less-gate-removed": (
        API,
        "    if body.query.is_none() {\n"
        "        return Some(query_less_refusal(headers));\n"
        "    }\n",
        "",
        # Measured, not predicted: with the gate gone the null-document row is the first leg that
        # aborts the table (api.rs:2926, "leg document parameter that is null: no frame answered"),
        # because a body whose `query` is absent now parses instead of answering the query-less frame.
        "leg document parameter that is null",
    ),
    "non-string-operation-name-dropped": (
        API,
        "        Some(other) => Some(other.to_string()),",
        "        Some(other) => other.as_str().map(str::to_string),",
        "leg a number operation name",
    ),
    "resolution-status-is-ok": (
        API,
        "    if error.code == OPERATION_RESOLUTION_FAILURE {\n"
        "        StatusCode::BAD_REQUEST",
        "    if error.code == OPERATION_RESOLUTION_FAILURE {\n"
        "        StatusCode::OK",
        # the assert interpolates the leg name in front of this text, and the word is HTTP status.
        "resolution failures leave the HTTP status at 400",
    ),
    "multiple-operations-take-the-first": (
        "crates/server/src/metadata/api/graphql.rs",
        "        None if document.operations.len() == 1 => document.operations.iter().collect(),\n"
        "        None => return Err(GraphQlError::operation_resolution()),",
        "        None => document.operations.iter().collect(),",
        # the owning pin is an_unresolvable_operation_is_refused_with_the_reference_status_and_frame,
        # a different #[test] from the payload-framing pin, and its first table row is this one.
        "leg two anonymous operations",
    ),
}

SIZE_MUTANTS = {
    "wall-lower-than-the-reference": (
        API,
        "const MAX_BODY_BYTES: usize = 25_000_000;",
        "const MAX_BODY_BYTES: usize = 1024 * 1024;",
        "the reference accepts a body of exactly this length and refuses one byte more",
    ),
    "wall-read-stops-one-byte-early": (
        API,
        "    axum::body::to_bytes(body, MAX_BODY_BYTES)\n"
        "        .await\n"
        "        .map_err(|_| Box::new(body_too_large_refusal(headers)))",
        "    axum::body::to_bytes(body, MAX_BODY_BYTES - 1)\n"
        "        .await\n"
        "        .map_err(|_| Box::new(body_too_large_refusal(headers)))",
        "a body of exactly the wall is read",
    ),
    "oversize-read-answers-an-empty-success": (
        API,
        "    axum::body::to_bytes(body, MAX_BODY_BYTES)\n"
        "        .await\n"
        "        .map_err(|_| Box::new(body_too_large_refusal(headers)))",
        "    Ok(axum::body::to_bytes(body, MAX_BODY_BYTES)\n"
        "        .await\n"
        "        .unwrap_or_default())",
        "one byte past the wall is refused",
    ),
    "oversize-frame-status-is-ok": (
        API,
        "fn body_too_large_refusal(headers: &HeaderMap) -> Response {\n    graphql_json_response(\n        StatusCode::PAYLOAD_TOO_LARGE,",
        "fn body_too_large_refusal(headers: &HeaderMap) -> Response {\n    graphql_json_response(\n        StatusCode::OK,",
        "the reader answers the size refusal, not the handler",
    ),
    "oversize-code-is-validation": (
        API,
        '            "Request body too large",\n            "REQUEST_ENTITY_TOO_LARGE",',
        '            "Request body too large",\n            "GRAPHQL_VALIDATION_FAILED",',
        "the size refusal names the code the reference prints",
    ),
    "oversize-frame-declares-methods": (
        API,
        "fn body_too_large_refusal(headers: &HeaderMap) -> Response {\n"
        "    graphql_json_response(\n"
        "        StatusCode::PAYLOAD_TOO_LARGE,\n"
        "        headers,\n"
        '        json!({"errors": [GraphQlError::new(\n'
        '            "Request body too large",\n'
        '            "REQUEST_ENTITY_TOO_LARGE",\n'
        "        )\n"
        "        .to_json()]}),\n"
        "    )\n"
        "}",
        "fn body_too_large_refusal(headers: &HeaderMap) -> Response {\n"
        "    declare_supported_methods(graphql_json_response(\n"
        "        StatusCode::PAYLOAD_TOO_LARGE,\n"
        "        headers,\n"
        '        json!({"errors": [GraphQlError::new(\n'
        '            "Request body too large",\n'
        '            "REQUEST_ENTITY_TOO_LARGE",\n'
        "        )\n"
        "        .to_json()]}),\n"
        "    ))\n"
        "}",
        "the size wall belongs to the reader, so it declares no verbs",
    ),
}

MUTANTS = {**FRAMING_MUTANTS, **SIZE_MUTANTS}
GROUPS = {
    "parse-framing": tuple(sorted(FRAMING_MUTANTS)),
    "size-wall": tuple(sorted(SIZE_MUTANTS)),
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
