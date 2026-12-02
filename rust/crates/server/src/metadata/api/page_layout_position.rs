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

#[cfg(test)]
mod tests {
    use super::position_node;
    use serde_json::json;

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
}
