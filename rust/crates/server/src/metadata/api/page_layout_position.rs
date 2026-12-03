use serde_json::{json, Value};

pub fn position_node(position: &Option<Value>) -> Option<Value> {
    let Some(object) = position.as_ref().and_then(Value::as_object) else {
        return position.clone();
    };
    let type_name = match object.get("layoutMode").and_then(Value::as_str) {
        Some("GRID") => "PageLayoutWidgetGridPosition",
        Some("VERTICAL_LIST") => "PageLayoutWidgetVerticalListPosition",
        Some("CANVAS") => "PageLayoutWidgetCanvasPosition",
        _ => return position.clone(),
    };
    let mut resolved = serde_json::Map::new();
    resolved.insert("__typename".to_string(), json!(type_name));
    for (key, value) in object {
        resolved.insert(key.clone(), value.clone());
    }
    Some(Value::Object(resolved))
}

pub fn configuration_typename(configuration: &Value) -> Option<&str> {
    configuration
        .get("configurationType")
        .and_then(Value::as_str)
        .and_then(super::selection::widget_configuration_typename)
}
#[cfg(test)]
mod tests {
    use super::{configuration_typename, position_node};
    use serde_json::{json, Value};

    #[test]
    fn position_node_names_the_union_member_the_layout_mode_selects() {
        assert_eq!(
            position_node(&Some(json!({ "layoutMode": "GRID", "row": 2 }))),
            Some(json!({
                "__typename": "PageLayoutWidgetGridPosition",
                "layoutMode": "GRID",
                "row": 2
            }))
        );
        assert_eq!(
            position_node(&Some(json!({ "layoutMode": "VERTICAL_LIST", "index": 1 }))),
            Some(json!({
                "__typename": "PageLayoutWidgetVerticalListPosition",
                "layoutMode": "VERTICAL_LIST",
                "index": 1
            }))
        );
        assert_eq!(
            position_node(&Some(json!({ "layoutMode": "CANVAS" }))),
            Some(json!({ "__typename": "PageLayoutWidgetCanvasPosition", "layoutMode": "CANVAS" }))
        );
        assert_eq!(
            position_node(&Some(json!({ "row": 1 }))),
            Some(json!({ "row": 1 })),
            "a position the reference has no union member for is served unchanged"
        );
        assert_eq!(position_node(&Some(json!(4.0))), Some(json!(4.0)));
        assert_eq!(position_node(&None), None);
    }

    #[test]
    fn configuration_typename_names_the_member_without_touching_the_node() {
        assert_eq!(
            configuration_typename(&json!({
                "configurationType": "BAR_CHART",
                "layout": "VERTICAL",
                "url": "https://leaked.invalid"
            })),
            Some("BarChartConfiguration")
        );
        assert_eq!(
            configuration_typename(&json!({ "configurationType": "VIEW" })),
            Some("ViewConfiguration")
        );
        assert_eq!(configuration_typename(&json!({ "body": "text" })), None);
        assert_eq!(
            configuration_typename(&json!({ "configurationType": "NOPE" })),
            None,
            "a discriminator with no registered member invents no __typename"
        );
        assert_eq!(configuration_typename(&Value::Null), None);
        assert_eq!(configuration_typename(&json!(4.0)), None);
    }
}
