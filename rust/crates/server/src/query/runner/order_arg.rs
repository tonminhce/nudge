use std::collections::HashSet;

use serde_json::Map;
use serde_json::Value;

use crate::metadata::flat::FieldMetadataType;
use crate::metadata::flat::RelationType;
use crate::metadata::names::compute_composite_column_name;
use crate::query::cursor::OrderByLeafSpec;
use crate::query::order::convert_order_by_to_find_options_order;
use crate::query::order::OrderByDirection;
use crate::query::runner::base::order_expression;
use crate::query::runner::base::ObjectModel;
use crate::query::runner::base::ResolvedOrder;
use crate::query::runner::base::RunnerSchema;
use crate::query::runner::find_many::add_to_one_join;
use crate::query::runner::find_many::RelationJoins;
use crate::query::runner::RunnerError;
use crate::workspace_migrations::column_defs::composite_types::composite_properties;
use crate::workspace_migrations::column_defs::composite_types::is_composite_field_metadata_type;
use crate::workspace_migrations::runner::ddl_field_type;

pub fn parse_order_by(
    schema: &RunnerSchema,
    object_name: &str,
    alias: &str,
    order_by: Option<&Value>,
    joins: &mut RelationJoins,
) -> Result<Vec<ResolvedOrder>, RunnerError> {
    let mut orders = Vec::new();
    let mut seen_paths = HashSet::new();

    for entry in order_by_entries(order_by)? {
        let Some(fields) = entry.as_object() else {
            return Err(RunnerError::invalid_query("orderBy must be an object"));
        };

        for (field_name, value) in fields {
            parse_root_field(
                schema,
                object_name,
                alias,
                field_name,
                value,
                joins,
                &mut orders,
                &mut seen_paths,
            )?;
        }
    }

    Ok(orders)
}

fn order_by_entries(order_by: Option<&Value>) -> Result<Vec<&Value>, RunnerError> {
    match order_by {
        None | Some(Value::Null) => Ok(Vec::new()),
        Some(Value::Array(entries)) => Ok(entries.iter().collect()),
        Some(value @ Value::Object(_)) => Ok(vec![value]),
        Some(_) => Err(RunnerError::invalid_query(
            "Invalid argument: \"orderBy\" must be an array",
        )),
    }
}

#[allow(clippy::too_many_arguments)]
fn parse_root_field(
    schema: &RunnerSchema,
    object_name: &str,
    alias: &str,
    field_name: &str,
    value: &Value,
    joins: &mut RelationJoins,
    orders: &mut Vec<ResolvedOrder>,
    seen_paths: &mut HashSet<String>,
) -> Result<(), RunnerError> {
    let model = schema.object(object_name)?;

    if let Some(field) = model.fields_by_name.get(field_name) {
        if matches!(
            field.field_type,
            FieldMetadataType::Relation | FieldMetadataType::MorphRelation
        ) {
            let to_many = model
                .shape
                .relation(field_name)
                .is_some_and(|relation| relation.relation_type != RelationType::ManyToOne);

            if to_many {
                return Err(RunnerError::invalid_query(
                    "only to-one relations are supported in orderBy",
                ));
            }

            return parse_relation_field(
                schema,
                object_name,
                alias,
                field_name,
                value,
                joins,
                orders,
                seen_paths,
            );
        }

        if is_composite_field_metadata_type(ddl_field_type(field.field_type)) {
            return parse_composite_field(
                model,
                field_name,
                value,
                field.field_type,
                alias,
                orders,
                seen_paths,
            );
        }

        return parse_scalar_field(model, field_name, value, alias, orders, seen_paths);
    }

    if model
        .shape
        .column(field_name)
        .is_some_and(|column| column.composite_parent_field_name.is_none())
    {
        return parse_scalar_field(model, field_name, value, alias, orders, seen_paths);
    }

    Err(RunnerError::field_not_found(format!(
        "Field \"{field_name}\" does not exist or is not sortable"
    )))
}

fn parse_scalar_field(
    model: &ObjectModel,
    field_name: &str,
    value: &Value,
    alias: &str,
    orders: &mut Vec<ResolvedOrder>,
    seen_paths: &mut HashSet<String>,
) -> Result<(), RunnerError> {
    let Some(direction) = parse_direction(value) else {
        return Err(RunnerError::invalid_query(format!(
            "Scalar field \"{field_name}\" requires a direction value (AscNullsFirst, AscNullsLast, DescNullsFirst, DescNullsLast)"
        )));
    };

    let mut column_name = field_name.to_string();
    let mut field_type = FieldMetadataType::Text;
    let mut nullable = true;

    if let Some(column) = model
        .shape
        .column(field_name)
        .filter(|column| column.composite_parent_field_name.is_none())
    {
        column_name = column.column_name.clone();
        field_type = column.field_metadata_type;
        nullable = model
            .fields_by_name
            .get(&column.field_name)
            .map(|field| field.is_nullable)
            .unwrap_or(true);
    }

    let expression = order_expression(model, alias, &column_name, field_type)?;

    push_order(
        orders,
        seen_paths,
        OrderByLeafSpec::scalar(&[field_name], direction, nullable),
        expression,
        direction,
    )
}

fn parse_composite_field(
    model: &ObjectModel,
    field_name: &str,
    value: &Value,
    field_type: FieldMetadataType,
    alias: &str,
    orders: &mut Vec<ResolvedOrder>,
    seen_paths: &mut HashSet<String>,
) -> Result<(), RunnerError> {
    let Some(fields) = value.as_object() else {
        return Err(RunnerError::invalid_query(format!(
            "Composite field \"{field_name}\" requires subfield ordering (e.g., {{ {field_name}: {{ subFieldName: 'AscNullsFirst' }} }})"
        )));
    };

    let nullable = model
        .fields_by_name
        .get(field_name)
        .map(|field| field.is_nullable)
        .unwrap_or(true);
    let properties = composite_properties(ddl_field_type(field_type));

    for (property_name, direction_value) in fields {
        let Some(_property) = properties
            .iter()
            .find(|property| property.name == property_name)
        else {
            return Err(RunnerError::invalid_query(format!(
                "Sub field \"{property_name}\" not found for composite field \"{field_name}\""
            )));
        };
        let Some(direction) = parse_direction(direction_value) else {
            return Err(RunnerError::invalid_query(format!(
                "Composite sub field \"{field_name}.{property_name}\" requires a direction value (AscNullsFirst, AscNullsLast, DescNullsFirst, DescNullsLast)"
            )));
        };

        let column_name = compute_composite_column_name(field_name, property_name);
        let column_type = model
            .shape
            .column(&column_name)
            .map(|column| column.field_metadata_type)
            .unwrap_or(FieldMetadataType::Text);
        let expression = order_expression(model, alias, &column_name, column_type)?;

        push_order(
            orders,
            seen_paths,
            OrderByLeafSpec::composite(&[field_name, property_name], direction, nullable),
            expression,
            direction,
        )?;
    }

    Ok(())
}

#[allow(clippy::too_many_arguments)]
fn parse_relation_field(
    schema: &RunnerSchema,
    object_name: &str,
    alias: &str,
    field_name: &str,
    value: &Value,
    joins: &mut RelationJoins,
    orders: &mut Vec<ResolvedOrder>,
    seen_paths: &mut HashSet<String>,
) -> Result<(), RunnerError> {
    let Some(fields) = value.as_object() else {
        return Err(relation_requires_nested_ordering(field_name));
    };

    let mut flattened = Vec::new();
    flatten_relation_value(fields, &mut Vec::new(), &mut flattened);

    if flattened.is_empty() {
        return Err(relation_requires_nested_ordering(field_name));
    }

    let (_, _, target_model) = schema.relation(object_name, field_name)?;
    add_to_one_join(schema, object_name, alias, field_name, joins)?;

    let join_alias = format!("{alias}_{field_name}");

    for (path, direction) in flattened {
        build_relation_leaf(
            target_model,
            &join_alias,
            field_name,
            &path,
            direction,
            orders,
            seen_paths,
        )?;
    }

    Ok(())
}

fn flatten_relation_value(
    fields: &Map<String, Value>,
    prefix: &mut Vec<String>,
    flattened: &mut Vec<(Vec<String>, OrderByDirection)>,
) {
    for (key, value) in fields {
        if let Value::Object(nested) = value {
            prefix.push(key.clone());
            flatten_relation_value(nested, prefix, flattened);
            prefix.pop();
            continue;
        }

        if let Some(direction) = parse_direction(value) {
            let mut path = prefix.clone();
            path.push(key.clone());
            flattened.push((path, direction));
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn build_relation_leaf(
    target_model: &ObjectModel,
    join_alias: &str,
    relation_name: &str,
    path: &[String],
    direction: OrderByDirection,
    orders: &mut Vec<ResolvedOrder>,
    seen_paths: &mut HashSet<String>,
) -> Result<(), RunnerError> {
    let target_field_name = &path[0];
    let Some(target_field) = target_model.fields_by_name.get(target_field_name) else {
        return Err(RunnerError::field_not_found(format!(
            "Nested field \"{target_field_name}\" not found in target object \"{}\"",
            target_model.object.name_singular
        )));
    };

    if matches!(
        target_field.field_type,
        FieldMetadataType::Relation | FieldMetadataType::MorphRelation
    ) {
        return Err(RunnerError::invalid_query(format!(
            "Field \"{relation_name}.{target_field_name}\" does not support nested ordering"
        )));
    }

    if is_composite_field_metadata_type(ddl_field_type(target_field.field_type)) {
        let property = path.get(1).and_then(|property_name| {
            composite_properties(ddl_field_type(target_field.field_type))
                .iter()
                .find(|property| property.name == *property_name)
                .map(|property| (property_name, property))
        });
        let Some((property_name, _property)) = property.filter(|_| path.len() == 2) else {
            return Err(RunnerError::invalid_query(format!(
                "Composite field \"{relation_name}.{target_field_name}\" requires one of its sub fields to be ordered"
            )));
        };

        let column_name = compute_composite_column_name(target_field_name, property_name);
        let column_type = target_model
            .shape
            .column(&column_name)
            .map(|column| column.field_metadata_type)
            .unwrap_or(FieldMetadataType::Text);
        let expression = order_expression(target_model, join_alias, &column_name, column_type)?;

        return push_order(
            orders,
            seen_paths,
            OrderByLeafSpec::relation(
                &[relation_name, target_field_name, property_name],
                direction,
                target_field.is_nullable,
            ),
            expression,
            direction,
        );
    }

    if path.len() != 1 {
        return Err(RunnerError::invalid_query(format!(
            "Field \"{relation_name}.{target_field_name}\" does not support nested ordering"
        )));
    }

    let column_name = target_model
        .shape
        .column(target_field_name)
        .filter(|column| column.composite_parent_field_name.is_none())
        .map(|column| column.column_name.clone())
        .unwrap_or_else(|| target_field_name.clone());
    let expression = order_expression(
        target_model,
        join_alias,
        &column_name,
        target_field.field_type,
    )?;

    push_order(
        orders,
        seen_paths,
        OrderByLeafSpec::relation(
            &[relation_name, target_field_name],
            direction,
            target_field.is_nullable,
        ),
        expression,
        direction,
    )
}

fn push_order(
    orders: &mut Vec<ResolvedOrder>,
    seen_paths: &mut HashSet<String>,
    spec: OrderByLeafSpec,
    expression: String,
    direction: OrderByDirection,
) -> Result<(), RunnerError> {
    if !seen_paths.insert(spec.path.join(".")) {
        return Ok(());
    }

    let order = convert_order_by_to_find_options_order(direction.as_str(), true)
        .map_err(RunnerError::from_order)?;

    orders.push(ResolvedOrder {
        spec,
        expression,
        order,
    });

    Ok(())
}

fn parse_direction(value: &Value) -> Option<OrderByDirection> {
    value.as_str().and_then(OrderByDirection::parse)
}

fn relation_requires_nested_ordering(field_name: &str) -> RunnerError {
    RunnerError::invalid_query(format!(
        "Relation field \"{field_name}\" requires nested field ordering (e.g., {{ {field_name}: {{ fieldName: 'AscNullsFirst' }} }})"
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::metadata::flat::FlatEntityMaps;
    use crate::metadata::flat::FlatFieldMetadata;
    use crate::metadata::flat::FlatIndexMetadata;
    use crate::metadata::flat::FlatObjectMetadata;
    use serde_json::json;
    use uuid::Uuid;

    fn fixture_id(byte: u8) -> Uuid {
        Uuid::from_bytes([byte; 16])
    }

    fn fixture_field(
        byte: u8,
        object_byte: u8,
        name: &str,
        field_type: FieldMetadataType,
        settings: Option<Value>,
        target_object: Option<Uuid>,
    ) -> FlatFieldMetadata {
        let id = fixture_id(byte);

        FlatFieldMetadata {
            id,
            universal_identifier: id.to_string(),
            object_metadata_id: fixture_id(object_byte),
            object_metadata_universal_identifier: format!("object-{object_byte}"),
            field_type,
            name: name.to_string(),
            label: name.to_string(),
            is_active: true,
            is_nullable: true,
            settings,
            relation_target_object_metadata_id: target_object,
            relation_target_field_metadata_id: None,
            ..Default::default()
        }
    }

    fn fixture_schema() -> RunnerSchema {
        let many_to_one = json!({ "relationType": "MANY_TO_ONE" });
        let one_to_many = json!({ "relationType": "ONE_TO_MANY" });

        let person_fields = [
            fixture_field(1, 0x10, "id", FieldMetadataType::Uuid, None, None),
            fixture_field(2, 0x10, "name", FieldMetadataType::FullName, None, None),
            fixture_field(3, 0x10, "jobTitle", FieldMetadataType::Text, None, None),
            fixture_field(
                4,
                0x10,
                "company",
                FieldMetadataType::Relation,
                Some(many_to_one),
                Some(fixture_id(0x20)),
            ),
            fixture_field(
                5,
                0x10,
                "formerCompanies",
                FieldMetadataType::Relation,
                Some(one_to_many.clone()),
                Some(fixture_id(0x20)),
            ),
        ];

        let company_fields = [
            fixture_field(6, 0x20, "id", FieldMetadataType::Uuid, None, None),
            fixture_field(7, 0x20, "name", FieldMetadataType::Text, None, None),
            fixture_field(
                8,
                0x20,
                "contactName",
                FieldMetadataType::FullName,
                None,
                None,
            ),
            fixture_field(
                9,
                0x20,
                "people",
                FieldMetadataType::Relation,
                Some(one_to_many.clone()),
                Some(fixture_id(0x10)),
            ),
        ];

        let person_field_ids = (1u8..6)
            .map(|byte| fixture_id(byte).to_string())
            .collect::<Vec<_>>();
        let company_field_ids = (6u8..10)
            .map(|byte| fixture_id(byte).to_string())
            .collect::<Vec<_>>();

        let person = FlatObjectMetadata {
            id: fixture_id(0x10),
            universal_identifier: "person-object".to_string(),
            name_singular: "person".to_string(),
            name_plural: "people".to_string(),
            label_singular: "Person".to_string(),
            label_plural: "People".to_string(),
            target_table_name: Some("person".to_string()),
            field_ids: person_field_ids,
            ..Default::default()
        };

        let company = FlatObjectMetadata {
            id: fixture_id(0x20),
            universal_identifier: "company-object".to_string(),
            name_singular: "company".to_string(),
            name_plural: "companies".to_string(),
            label_singular: "Company".to_string(),
            label_plural: "Companies".to_string(),
            target_table_name: Some("company".to_string()),
            field_ids: company_field_ids,
            ..Default::default()
        };

        let mut fields: FlatEntityMaps<FlatFieldMetadata> = FlatEntityMaps::default();

        for field in person_fields.into_iter().chain(company_fields) {
            let id = field.id.to_string();
            let universal_identifier = field.universal_identifier.clone();
            fields.add(id, field, universal_identifier, "application-id");
        }

        RunnerSchema::build(
            &Uuid::nil(),
            &[person, company],
            &fields,
            &FlatEntityMaps::<FlatIndexMetadata>::default(),
        )
        .expect("fixture runner schema")
    }

    fn parse(schema: &RunnerSchema, value: &Value) -> Result<Vec<ResolvedOrder>, RunnerError> {
        let mut joins = RelationJoins::default();

        parse_order_by(schema, "person", "person", Some(value), &mut joins)
    }

    fn fragments(orders: &[ResolvedOrder]) -> Vec<String> {
        orders
            .iter()
            .map(|order| {
                format!(
                    "{} {} {}",
                    order.expression,
                    order.order.order.as_str(),
                    order.order.nulls.as_str()
                )
            })
            .collect()
    }

    fn error_of(value: &Value) -> (String, String) {
        let schema = fixture_schema();
        let error = match parse(&schema, value) {
            Ok(_) => panic!("orderBy must fail"),
            Err(error) => error,
        };

        (error.code().to_string(), error.message().to_string())
    }

    #[test]
    fn object_and_array_forms_share_the_same_plan() {
        let schema = fixture_schema();

        let object = parse(&schema, &json!({ "jobTitle": "AscNullsLast" })).expect("object form");
        let array = parse(&schema, &json!([{ "jobTitle": "AscNullsLast" }])).expect("array form");

        assert_eq!(fragments(&object), fragments(&array));
        assert_eq!(
            fragments(&object),
            vec![String::from(
                "LOWER(\"person\".\"jobTitle\") ASC NULLS LAST"
            )]
        );

        let single_entry = parse(
            &schema,
            &json!({ "jobTitle": "AscNullsLast", "id": "DescNullsFirst" }),
        )
        .expect("multi field object");
        let multiple_entries = parse(
            &schema,
            &json!([{ "jobTitle": "AscNullsLast" }, { "id": "DescNullsFirst" }]),
        )
        .expect("multi entry array");

        assert_eq!(fragments(&single_entry), fragments(&multiple_entries));
        assert_eq!(
            fragments(&single_entry),
            vec![
                String::from("LOWER(\"person\".\"jobTitle\") ASC NULLS LAST"),
                String::from("\"person\".\"id\" DESC NULLS FIRST"),
            ]
        );
    }

    #[test]
    fn null_and_empty_forms_yield_no_orders() {
        let schema = fixture_schema();

        for value in [Value::Null, json!([]), json!({}), json!([{}])] {
            assert!(
                parse(&schema, &value).expect("empty orderBy").is_empty(),
                "{value} must not order"
            );
        }
    }

    #[test]
    fn directions_are_exactly_the_nulls_qualified_enum() {
        let schema = fixture_schema();

        for (direction, order, nulls) in [
            ("AscNullsFirst", "ASC", "NULLS FIRST"),
            ("AscNullsLast", "ASC", "NULLS LAST"),
            ("DescNullsFirst", "DESC", "NULLS FIRST"),
            ("DescNullsLast", "DESC", "NULLS LAST"),
        ] {
            let orders = parse(&schema, &json!([{ "jobTitle": direction }])).expect(direction);

            assert_eq!(
                fragments(&orders),
                vec![format!("LOWER(\"person\".\"jobTitle\") {order} {nulls}")]
            );
        }

        for direction in [
            json!("Asc"),
            json!("ascNullsLast"),
            json!("AscNullsLast "),
            json!(""),
            json!(1),
            json!(null),
            json!({ "AscNullsLast": true }),
        ] {
            let (code, message) = error_of(&json!([{ "jobTitle": direction }]));

            assert_eq!(code, "INVALID_QUERY_INPUT");
            assert_eq!(
                message,
                "Scalar field \"jobTitle\" requires a direction value (AscNullsFirst, AscNullsLast, DescNullsFirst, DescNullsLast)"
            );
        }
    }

    #[test]
    fn unknown_fields_report_field_not_found() {
        for field_name in ["nope", "nameLastName", "companyName"] {
            let value = Value::Array(vec![Value::Object(Map::from_iter([(
                field_name.to_string(),
                json!("AscNullsLast"),
            )]))]);
            let (code, message) = error_of(&value);

            assert_eq!(code, "FIELD_NOT_FOUND");
            assert_eq!(
                message,
                format!("Field \"{field_name}\" does not exist or is not sortable")
            );
        }
    }

    #[test]
    fn multiple_items_keep_input_order_and_first_duplicate_wins() {
        let schema = fixture_schema();
        let orders = parse(
            &schema,
            &json!([
                { "jobTitle": "AscNullsLast" },
                { "id": "DescNullsFirst" },
                { "jobTitle": "DescNullsFirst" }
            ]),
        )
        .expect("duplicate orderBy");

        assert_eq!(
            fragments(&orders),
            vec![
                String::from("LOWER(\"person\".\"jobTitle\") ASC NULLS LAST"),
                String::from("\"person\".\"id\" DESC NULLS FIRST"),
            ]
        );
        assert_eq!(
            orders
                .iter()
                .map(|order| order.spec.path.clone())
                .collect::<Vec<_>>(),
            vec![vec![String::from("jobTitle")], vec![String::from("id")],]
        );
    }

    #[test]
    fn composite_roots_match_twenty_validation() {
        let schema = fixture_schema();
        let orders = parse(
            &schema,
            &json!([{ "name": { "firstName": "AscNullsLast", "lastName": "DescNullsFirst" } }]),
        )
        .expect("composite orderBy");

        assert_eq!(
            fragments(&orders),
            vec![
                String::from("LOWER(\"person\".\"nameFirstName\") ASC NULLS LAST"),
                String::from("LOWER(\"person\".\"nameLastName\") DESC NULLS FIRST"),
            ]
        );

        assert!(parse(&schema, &json!([{ "name": {} }]))
            .expect("empty composite")
            .is_empty());

        assert_eq!(
            error_of(&json!([{ "name": "AscNullsLast" }])),
            (
                String::from("INVALID_QUERY_INPUT"),
                String::from(
                    "Composite field \"name\" requires subfield ordering (e.g., { name: { subFieldName: 'AscNullsFirst' } })"
                ),
            )
        );
        assert_eq!(
            error_of(&json!([{ "name": { "bogus": "AscNullsLast" } }])),
            (
                String::from("INVALID_QUERY_INPUT"),
                String::from("Sub field \"bogus\" not found for composite field \"name\""),
            )
        );
        assert_eq!(
            error_of(&json!([{ "name": { "firstName": "Asc" } }])),
            (
                String::from("INVALID_QUERY_INPUT"),
                String::from(
                    "Composite sub field \"name.firstName\" requires a direction value (AscNullsFirst, AscNullsLast, DescNullsFirst, DescNullsLast)"
                ),
            )
        );
        assert_eq!(
            error_of(&json!([{ "name": { "firstName": { "lastName": "AscNullsLast" } } }])),
            (
                String::from("INVALID_QUERY_INPUT"),
                String::from(
                    "Composite sub field \"name.firstName\" requires a direction value (AscNullsFirst, AscNullsLast, DescNullsFirst, DescNullsLast)"
                ),
            )
        );
    }

    #[test]
    fn relation_ordering_matches_twenty_validation() {
        let schema = fixture_schema();
        let orders = parse(&schema, &json!([{ "company": { "name": "AscNullsLast" } }]))
            .expect("relation orderBy");

        assert_eq!(
            fragments(&orders),
            vec![String::from(
                "LOWER(\"person_company\".\"name\") ASC NULLS LAST"
            )]
        );
        assert_eq!(
            orders[0].spec.path,
            vec![String::from("company"), String::from("name")]
        );
        assert_eq!(
            orders[0].spec.kind,
            crate::query::cursor::LeafKind::Relation
        );
        assert!(orders[0].spec.can_field_hold_null_value);

        let join_column = parse(&schema, &json!([{ "companyId": "AscNullsFirst" }]))
            .expect("join column orderBy");
        assert_eq!(
            fragments(&join_column),
            vec![String::from("\"person\".\"companyId\" ASC NULLS FIRST")]
        );

        let relation_error = (
            String::from("INVALID_QUERY_INPUT"),
            String::from(
                "Relation field \"company\" requires nested field ordering (e.g., { company: { fieldName: 'AscNullsFirst' } })",
            ),
        );

        for value in [
            json!([{ "company": "AscNullsLast" }]),
            json!([{ "company": {} }]),
            json!([{ "company": { "name": "Asc" } }]),
        ] {
            assert_eq!(error_of(&value), relation_error);
        }

        assert_eq!(
            error_of(&json!([{ "company": { "nope": "AscNullsLast" } }])),
            (
                String::from("FIELD_NOT_FOUND"),
                String::from("Nested field \"nope\" not found in target object \"company\""),
            )
        );
        assert_eq!(
            error_of(&json!([{ "company": { "name": { "firstName": "AscNullsLast" } } }])),
            (
                String::from("INVALID_QUERY_INPUT"),
                String::from("Field \"company.name\" does not support nested ordering"),
            )
        );
        assert_eq!(
            error_of(&json!([{ "company": { "contactName": "AscNullsLast" } }])),
            (
                String::from("INVALID_QUERY_INPUT"),
                String::from(
                    "Composite field \"company.contactName\" requires one of its sub fields to be ordered"
                ),
            )
        );
        assert_eq!(
            error_of(&json!([{ "company": { "contactName": { "bogus": "AscNullsLast" } } }])),
            (
                String::from("INVALID_QUERY_INPUT"),
                String::from(
                    "Composite field \"company.contactName\" requires one of its sub fields to be ordered"
                ),
            )
        );

        let composite_target = parse(
            &schema,
            &json!([{ "company": { "contactName": { "firstName": "AscNullsLast" } } }]),
        )
        .expect("relation composite orderBy");
        assert_eq!(
            fragments(&composite_target),
            vec![String::from(
                "LOWER(\"person_company\".\"contactNameFirstName\") ASC NULLS LAST"
            )]
        );
        assert_eq!(
            composite_target[0].spec.path,
            vec![
                String::from("company"),
                String::from("contactName"),
                String::from("firstName")
            ]
        );

        let invalid_sibling = parse(
            &schema,
            &json!([{ "company": { "name": "AscNullsLast", "bogus": "not-a-direction" } }]),
        )
        .expect("invalid sibling is ignored like Twenty's flatten");
        assert_eq!(
            fragments(&invalid_sibling),
            vec![String::from(
                "LOWER(\"person_company\".\"name\") ASC NULLS LAST"
            )]
        );
    }

    #[test]
    fn to_many_relations_are_rejected() {
        assert_eq!(
            error_of(&json!([{ "formerCompanies": { "name": "AscNullsLast" } }])),
            (
                String::from("INVALID_QUERY_INPUT"),
                String::from("only to-one relations are supported in orderBy"),
            )
        );
    }

    #[test]
    fn non_object_entries_are_rejected() {
        let schema = fixture_schema();

        for value in [
            json!([null]),
            json!([1]),
            json!([[{ "id": "AscNullsFirst" }]]),
        ] {
            let error = match parse(&schema, &value) {
                Ok(_) => panic!("non object orderBy must fail"),
                Err(error) => error,
            };

            assert_eq!(error.code(), "INVALID_QUERY_INPUT");
            assert_eq!(error.message(), "orderBy must be an object");
        }

        assert_eq!(
            error_of(&json!("id")),
            (
                String::from("INVALID_QUERY_INPUT"),
                String::from("Invalid argument: \"orderBy\" must be an array"),
            )
        );
    }
}
