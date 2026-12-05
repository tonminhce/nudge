use serde_json::json;
use serde_json::Value;

use super::path::eval_from_context;
use super::path::parse_path_segments;
use super::resolve::find_variable_tokens;
use super::resolve::is_variable_reference;
use super::resolve::resolve_input;
use super::resolve::resolve_string_template;
use super::template::find_malformed_template_variable;
use super::template::format_template_variable_with_fallback;
use super::template::parse_template_variable_with_fallback;
use super::template::replace_template_variables;
use super::template::TemplateVariableWithFallback;
use super::value::VariableValue;

type PathSegmentFixtures = Option<Vec<(&'static str, bool)>>;
type TemplateVariableFixtures = Option<(&'static str, Option<&'static str>)>;

fn core_context() -> Value {
    json!({
        "user": { "name": "John Doe", "age": 30 },
        "step": {
            "key with space": "spaced",
            "key.with.dots": "dotted",
            "0": "zero"
        },
        "list": ["a", { "x": "x1" }],
        "nullValue": null,
        "nested": { "child": null },
        "date": "2020-01-02T03:04:05.000Z",
        "notANumber": null,
        "text": "hi"
    })
}

fn prefix_context() -> Value {
    json!({
        "zero": 0,
        "emptyString": "",
        "truthy": "hi",
        "obj": { "p": 1 }
    })
}

fn keyword_context() -> Value {
    json!({
        "obj": { "true": "T", "null": "N" },
        "null": { "x": 1 }
    })
}

fn resolver_context() -> Value {
    json!({
        "user": { "name": "John Doe", "age": 30 },
        "settings": { "theme": "dark", "notifications": true },
        "specialValues": {
            "nullValue": null,
            "emptyString": "",
            "zero": 0,
            "booleanFalse": false,
            "booleanTrue": true
        }
    })
}

enum Expected {
    Undefined,
    Json(Value),
}

fn expected_json(value: Value) -> Expected {
    Expected::Json(value)
}

fn assert_eval(context: &Value, input: &str, expected: Expected) {
    let actual = eval_from_context(input, context);

    match expected {
        Expected::Undefined => assert!(
            actual.is_undefined(),
            "eval {input} => {actual:?}, expected undefined"
        ),
        Expected::Json(value) => {
            assert_eq!(actual.as_json(), Some(&value), "eval {input} => {actual:?}")
        }
    }
}

#[test]
fn eval_from_context_matches_the_upstream_fixture_table() {
    let context = core_context();
    let rows: Vec<(&str, Expected)> = vec![
        ("{{user.name}}", expected_json(json!("John Doe"))),
        ("{{user.age}}", expected_json(json!(30))),
        ("{{nullValue}}", expected_json(json!(null))),
        ("{{user.email}}", Expected::Undefined),
        ("{{missing.deep.path}}", Expected::Undefined),
        ("{{step.[key with space]}}", expected_json(json!("spaced"))),
        ("{{step.[key.with.dots]}}", expected_json(json!("dotted"))),
        ("{{list.[0]}}", expected_json(json!("a"))),
        ("{{list.[1].x}}", expected_json(json!("x1"))),
        ("{{list.0}}", Expected::Undefined),
        ("{{list.1.x}}", expected_json(json!("x1"))),
        ("{{list.0.length}}", expected_json(json!(1))),
        ("{{nested.child.whatever}}", expected_json(json!(null))),
        ("{{text.toString}}", Expected::Undefined),
        ("{{text.constructor}}", Expected::Undefined),
        ("{{user.__proto__}}", Expected::Undefined),
        ("{{user.hasOwnProperty}}", Expected::Undefined),
        ("{{text.length}}", expected_json(json!(2))),
        ("{{list.length}}", expected_json(json!(2))),
        ("{{date}}", expected_json(json!("2020-01-02T03:04:05.000Z"))),
        ("{{notANumber}}", expected_json(json!(null))),
        ("{{fn}}", Expected::Undefined),
        ("{{this}}", expected_json(core_context())),
        ("{{.}}", expected_json(core_context())),
        ("{{user.name ignored}}", expected_json(json!("John Doe"))),
        (
            "{{step.[key with space] ignored}}",
            expected_json(json!("spaced")),
        ),
        ("{{}}", Expected::Undefined),
        ("{{ }}", Expected::Undefined),
        ("{{step.[unclosed}}", Expected::Undefined),
        ("not a token", Expected::Undefined),
    ];

    for (input, expected) in rows {
        assert_eval(&context, input, expected);
    }
}

#[test]
fn eval_from_context_matches_the_context_prefix_fixtures() {
    let context = prefix_context();
    let rows: Vec<(&str, Expected)> = vec![
        ("{{@root.obj.p}}", expected_json(json!(1))),
        ("{{./obj.p}}", expected_json(json!(1))),
        ("{{this.obj.p}}", expected_json(json!(1))),
        ("{{@root.zero.missing}}", expected_json(json!(0))),
        ("{{@root.emptyString.missing}}", expected_json(json!(""))),
        ("{{@root.truthy.missing}}", Expected::Undefined),
        ("{{zero.missing}}", Expected::Undefined),
        ("{{this.zero.missing}}", Expected::Undefined),
    ];

    for (input, expected) in rows {
        assert_eval(&context, input, expected);
    }

    assert_eval(
        &json!({ "notANumber": null }),
        "{{@root.notANumber.missing}}",
        expected_json(json!(null)),
    );
}

#[test]
fn eval_from_context_matches_the_keyword_and_literal_fixtures() {
    let context = keyword_context();
    let rows: Vec<(&str, Expected)> = vec![
        ("{{obj.true}}", Expected::Undefined),
        ("{{obj.null}}", Expected::Undefined),
        ("{{obj.[true]}}", expected_json(json!("T"))),
        ("{{obj.[null]}}", expected_json(json!("N"))),
        ("{{obj.true.length}}", expected_json(json!(1))),
        ("{{null.x}}", expected_json(json!(1))),
        ("{{@root.null.x}}", expected_json(json!(1))),
    ];

    for (input, expected) in rows {
        assert_eval(&context, input, expected);
    }

    let literals = core_context();

    assert_eval(&literals, "{{true}}", expected_json(json!(true)));
    assert_eval(&literals, "{{false}}", expected_json(json!(false)));
    assert_eval(&literals, "{{null}}", expected_json(json!(null)));
    assert_eval(&literals, "{{undefined}}", Expected::Undefined);
    assert_eval(&literals, "{{42}}", expected_json(json!(42)));
    assert_eval(&literals, "{{-1.5}}", expected_json(json!(-1.5)));
    assert_eval(&literals, r#"{{"quoted"}}"#, expected_json(json!("quoted")));
    assert_eval(&literals, "{{'single'}}", expected_json(json!("single")));
    assert_eval(&literals, "{{@index}}", Expected::Undefined);
    assert_eval(&literals, "{{this..foo}}", expected_json(core_context()));
    assert_eval(&literals, "{{.[unclosed]}}", Expected::Undefined);
    assert_eval(&literals, "{{../user.name}}", Expected::Undefined);
}

#[test]
fn path_segments_keep_the_upstream_literal_split() {
    let rows: Vec<(&str, PathSegmentFixtures)> = vec![
        ("user.name", Some(vec![("user", false), ("name", false)])),
        (
            "step.[key with space]",
            Some(vec![("step", false), ("key with space", true)]),
        ),
        (
            "step.[first].[second].leaf",
            Some(vec![
                ("step", false),
                ("first", true),
                ("second", true),
                ("leaf", false),
            ]),
        ),
        (".a", None),
        ("a..b", Some(vec![("a", false)])),
        ("a[b]", None),
        ("a[b", None),
        ("[", None),
    ];

    for (path, expected) in rows {
        let actual = parse_path_segments(path);

        match expected {
            Some(segments) => {
                let actual = actual.unwrap_or_else(|| panic!("segments for {path}"));

                let pairs: Vec<(&str, bool)> = actual
                    .iter()
                    .map(|segment| (segment.value.as_str(), segment.is_literal_segment))
                    .collect();

                assert_eq!(pairs, segments, "segments for {path}");
            }
            None => assert!(actual.is_none(), "segments for {path} => {actual:?}"),
        }
    }
}

#[test]
fn resolve_input_matches_the_upstream_fixture_table() {
    let context = resolver_context();
    let rows: Vec<(&str, Expected)> = vec![
        ("{{specialValues.nullValue}}", expected_json(json!(null))),
        ("{{specialValues.undefinedValue}}", Expected::Undefined),
        ("{{specialValues.emptyString}}", expected_json(json!(""))),
        ("{{specialValues.zero}}", expected_json(json!(0))),
        (
            "{{specialValues.booleanFalse}}",
            expected_json(json!(false)),
        ),
        ("{{specialValues.booleanTrue}}", expected_json(json!(true))),
        ("{{user.name}}", expected_json(json!("John Doe"))),
        (
            "Name: {{user.name}}, Age: {{user.age}}",
            expected_json(json!("Name: John Doe, Age: 30")),
        ),
        ("{{user.email}}", Expected::Undefined),
        (
            "{{user}}",
            expected_json(json!({ "name": "John Doe", "age": 30 })),
        ),
    ];

    for (input, expected) in rows {
        let actual = resolve_input(&json!(input), &context);

        match expected {
            Expected::Undefined => {
                assert!(actual.is_undefined(), "resolve {input} => {actual:?}")
            }
            Expected::Json(value) => {
                assert_eq!(actual.as_json(), Some(&value), "resolve {input}")
            }
        }
    }

    assert_eq!(
        resolve_input(&json!(null), &context).as_json(),
        Some(&json!(null))
    );

    let array_input = json!(["{{user.name}}", "{{settings.theme}}", "static"]);

    assert_eq!(
        resolve_input(&array_input, &context).as_json(),
        Some(&json!(["John Doe", "dark", "static"]))
    );

    let object_input =
        json!({ "name": "{{user.name}}", "theme": "{{settings.theme}}", "static": "value" });

    assert_eq!(
        resolve_input(&object_input, &context).as_json(),
        Some(&json!({
            "name": "John Doe",
            "theme": "dark",
            "static": "value"
        }))
    );

    let nested_input = json!({
        "user": {
            "displayName": "{{user.name}}",
            "preferences": ["{{settings.theme}}", "{{settings.notifications}}"]
        },
        "staticData": [1, 2, 3]
    });

    assert_eq!(
        resolve_input(&nested_input, &context).as_json(),
        Some(&json!({
            "user": {
                "displayName": "John Doe",
                "preferences": ["dark", true]
            },
            "staticData": [1, 2, 3]
        }))
    );

    let unresolved_member = json!({ "kept": "yes", "dropped": "{{user.email}}" });

    assert_eq!(
        resolve_input(&unresolved_member, &context).as_json(),
        Some(&json!({ "kept": "yes" }))
    );

    let unresolved_element = json!(["{{user.email}}", "kept"]);

    assert_eq!(
        resolve_input(&unresolved_element, &context).as_json(),
        Some(&json!([null, "kept"]))
    );

    let json_key_input = json!({ "{{test}}": 2 });

    assert_eq!(
        resolve_input(&json_key_input, &json!({ "test": "prop" })).as_json(),
        Some(&json!({ "prop": 2 }))
    );

    let bracket_input = json!("{{step.[key with space]}}");

    assert_eq!(
        resolve_input(
            &bracket_input,
            &json!({ "step": { "key with space": "value from space key" } })
        )
        .as_json(),
        Some(&json!("value from space key"))
    );

    let nested_bracket_input = json!("{{step.[first key].[nested key]}}");

    assert_eq!(
        resolve_input(
            &nested_bracket_input,
            &json!({ "step": { "first key": { "nested key": "nested value" } } })
        )
        .as_json(),
        Some(&json!("nested value"))
    );

    let mixed_input = json!("{{step.normal.[key with space]}}");

    assert_eq!(
        resolve_input(
            &mixed_input,
            &json!({ "step": { "normal": { "key with space": 42 } } })
        )
        .as_json(),
        Some(&json!(42))
    );

    let dotted_input = json!("{{step.[key.with.dots]}}");

    assert_eq!(
        resolve_input(
            &dotted_input,
            &json!({ "step": { "key.with.dots": "dotted value" } })
        )
        .as_json(),
        Some(&json!("dotted value"))
    );
}

#[test]
fn resolve_string_template_matches_the_upstream_fixture_table() {
    let context = json!({ "trigger": { "amount": 42, "meta": { "source": "form" } } });

    assert_eq!(
        resolve_string_template("{{trigger.amount}}", &context),
        "42"
    );
    assert_eq!(
        resolve_string_template("Amount: {{trigger.amount}} EUR", &context),
        "Amount: 42 EUR"
    );
    assert_eq!(
        resolve_string_template("{{trigger.meta}}", &context),
        r#"{"source":"form"}"#
    );
    assert_eq!(
        resolve_string_template(
            "IDs: {{trigger.ids}}",
            &json!({ "trigger": { "ids": [1, 2, 3] } })
        ),
        "IDs: [1,2,3]"
    );
    assert_eq!(
        resolve_string_template(
            "Log this message: {{user}}",
            &json!({ "user": { "name": "John Doe", "age": 30 } })
        ),
        r#"Log this message: {"name":"John Doe","age":30}"#
    );
    assert_eq!(
        resolve_string_template(
            "Themes: {{preferences}}",
            &json!({ "preferences": ["dark", "light"] })
        ),
        r#"Themes: ["dark","light"]"#
    );
    assert_eq!(
        resolve_string_template("{ {{test}}: 2 }", &json!({ "test": "prop" })),
        "{ prop: 2 }"
    );
    assert_eq!(
        resolve_string_template(r#"{ "a": 2 }"#, &json!({})),
        r#"{ "a": 2 }"#
    );
    assert_eq!(
        resolve_string_template(r#"{ "{{test}}": 2 }"#, &json!({ "test": "prop" })),
        r#"{ "prop": 2 }"#
    );
    assert_eq!(
        resolve_string_template(r#"{ "a": {{test}} }"#, &json!({ "test": 2 })),
        r#"{ "a": 2 }"#
    );
    assert_eq!(
        resolve_string_template(r#"{ "a": "{{test}}" }"#, &json!({ "test": "str" })),
        r#"{ "a": "str" }"#
    );
    assert_eq!(
        resolve_string_template("Missing: {{nope}}", &json!({})),
        "Missing: undefined"
    );
    assert_eq!(
        resolve_string_template("{{user}}", &json!({ "user": Value::Null })),
        "null"
    );
    assert_eq!(
        resolve_string_template("{{flag}}", &json!({ "flag": false })),
        "false"
    );
    assert_eq!(
        resolve_string_template("{{ratio}}", &json!({ "ratio": 1.5 })),
        "1.5"
    );
}

#[test]
fn is_variable_reference_matches_the_upstream_pattern() {
    assert!(is_variable_reference(&json!("{{user.name}}")));
    assert!(is_variable_reference(&json!("Hi {{name}}!")));
    assert!(!is_variable_reference(&json!("plain")));
    assert!(!is_variable_reference(&json!("{{}}")));
    assert!(!is_variable_reference(&json!(42)));
    assert!(!is_variable_reference(&json!(null)));
    assert!(!is_variable_reference(&json!("{{unclosed")));
}

#[test]
fn parse_template_variable_matches_the_upstream_fixture_table() {
    let rows: Vec<(&str, TemplateVariableFixtures)> = vec![
        ("{{ name.firstName }}", Some(("name.firstName", None))),
        (
            r#"{{jobTitle | default: "there"}}"#,
            Some(("jobTitle", Some("there"))),
        ),
        (
            r#"{{ name.firstName|default:"Note: x | y" }}"#,
            Some(("name.firstName", Some("Note: x | y"))),
        ),
        (
            r#"{{jobTitle | default: "the \"boss\" \\o/"}}"#,
            Some(("jobTitle", Some("the \"boss\" \\o/"))),
        ),
        ("{{jobTitle | there}}", None),
        (r#"{{jobTitle | "there"}}"#, None),
        ("{{jobTitle | default: there}}", None),
        ("{{jobTitle | default: 'there'}}", None),
        ("{{jobTitle | default: \u{201c}there\u{201d}}}", None),
        ("{{jobTitle | default: {there}}}", None),
        ("Hi {{jobTitle}}", None),
        ("{{job-title}}", None),
        ("{{1st}}", None),
        ("{{user.[key with space]}}", None),
    ];

    for (raw, expected) in rows {
        let actual = parse_template_variable_with_fallback(raw);

        let rendered = actual
            .as_ref()
            .map(|variable| (variable.name.as_str(), variable.fallback.as_deref()));

        assert_eq!(rendered, expected, "parse {raw} => {rendered:?}");
    }
}

#[test]
fn format_template_variable_matches_the_upstream_fixture_table() {
    let bare = TemplateVariableWithFallback {
        name: String::from("jobTitle"),
        fallback: Some(String::new()),
    };

    assert_eq!(
        format_template_variable_with_fallback(&bare),
        "{{jobTitle}}"
    );

    let absent = TemplateVariableWithFallback {
        name: String::from("jobTitle"),
        fallback: None,
    };

    assert_eq!(
        format_template_variable_with_fallback(&absent),
        "{{jobTitle}}"
    );

    let with_fallback = TemplateVariableWithFallback {
        name: String::from("name.firstName"),
        fallback: Some(String::from("there")),
    };

    assert_eq!(
        format_template_variable_with_fallback(&with_fallback),
        r#"{{name.firstName | default: "there"}}"#
    );

    let awkward = TemplateVariableWithFallback {
        name: String::from("jobTitle"),
        fallback: Some(String::from(r#"the "boss" C:\temp\ | <b>"#)),
    };

    assert_eq!(
        parse_template_variable_with_fallback(
            format_template_variable_with_fallback(&awkward).as_str()
        ),
        Some(awkward)
    );
}

#[test]
fn malformed_template_variables_match_the_upstream_fixture_table() {
    assert_eq!(
        find_malformed_template_variable(
            r#"Hi {{name.firstName | default: "there"}}, {{jobTitle}} at {company}"#
        ),
        None
    );
    assert_eq!(
        find_malformed_template_variable(
            "Hi {{name.firstName}}, {{jobTitle | there}} and {{oops!}}"
        ),
        Some(String::from("{{jobTitle | there}}"))
    );
    assert_eq!(
        find_malformed_template_variable("Hi {{jobTitle | default: {there}}}"),
        Some(String::from("{{jobTitle | default: {there}}"))
    );
    assert_eq!(
        find_malformed_template_variable("Hi {{jobTitle there"),
        Some(String::from("{{jobTitle there"))
    );
}

#[test]
fn replace_template_variables_keeps_unparsable_tokens() {
    let rendered = replace_template_variables(
        "Hi {{name.firstName | default: \"there\"}}, {{jobTitle | there}}",
        &|variable| match variable.fallback.as_deref() {
            Some(fallback) => format!("[{}~{}]", variable.name, fallback),
            None => format!("[{}]", variable.name),
        },
    );

    assert_eq!(rendered, "Hi [name.firstName~there], {{jobTitle | there}}");
}

#[test]
fn token_scanning_matches_the_reference_regex_on_nested_braces() {
    let rows: Vec<(&str, Vec<&str>)> = vec![
        ("{{{trigger.name}}}", vec!["{{trigger.name}}"]),
        ("{{{{trigger.name}}}", vec!["{{trigger.name}}"]),
        ("{{}}", vec![]),
        ("{{}a}}", vec![]),
        ("{{a}}}}", vec!["{{a}}"]),
        ("{{a{b}}", vec![]),
        ("{{a{{b}}", vec!["{{b}}"]),
        ("Hi {{name}} and {{{other}}}", vec!["{{name}}", "{{other}}"]),
    ];

    for (input, expected) in rows {
        let found = find_variable_tokens(input);
        let actual = found
            .iter()
            .map(|(_, _, token)| token.as_str())
            .collect::<Vec<&str>>();

        assert_eq!(actual, expected, "tokens for {input}");
    }
}

#[test]
fn nested_braces_render_like_the_reference_template() {
    let context = json!({ "trigger": { "name": "Acme" } });

    assert_eq!(
        resolve_string_template("{{{trigger.name}}}", &context),
        "{Acme}"
    );
    assert_eq!(
        resolve_string_template("{{{{trigger.name}}}", &context),
        "{{Acme}"
    );
    assert_eq!(
        resolve_input(&json!("{{{trigger.name}}}"), &context).as_json(),
        Some(&json!("{Acme}"))
    );
    assert_eq!(
        resolve_input(&json!("{{}}"), &context).as_json(),
        Some(&json!("{{}}"))
    );
}

#[test]
fn pattern_scanning_matches_the_reference_regex_on_nested_braces() {
    assert_eq!(
        find_malformed_template_variable("Hi {{{trigger.name}}}"),
        None
    );
    assert_eq!(
        find_malformed_template_variable("Hi {{{trigger.name | there}}}"),
        Some(String::from("{{{trigger.name | there}}")),
        "the reference keeps an unparsable token and slices from the OUTER brace: handlebars/malformed-template-variable.ref-2026-12-05.json"
    );
    assert_eq!(
        find_malformed_template_variable("Hi {{a}} {{{b}}}"),
        None,
        "the reference replaces both parsable tokens, so the leftover braces are not malformed"
    );
}

#[test]
fn undefined_and_null_stay_distinct_end_to_end() {
    let context = json!({ "trigger": { "name": "Ana" } });

    assert!(matches!(
        resolve_input(&json!("{{trigger.missing}}"), &context),
        VariableValue::Undefined
    ));
    assert!(matches!(
        resolve_input(&json!("{{trigger.name}}"), &context),
        VariableValue::Json(Value::String(_))
    ));
    assert!(resolve_input(&json!("{{trigger}}"), &context).is_object_like());
}
