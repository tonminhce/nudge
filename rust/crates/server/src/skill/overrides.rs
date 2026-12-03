use serde_json::Map;
use serde_json::Value;

pub const OVERRIDABLE_PROPERTIES: &[&str] =
    &["label", "icon", "description", "content", "isActive"];

pub const ENTRY_PROPERTY_NAMES: &[&str] = &[
    "translations",
    "label",
    "icon",
    "description",
    "content",
    "isActive",
];

pub fn is_record(value: &Value) -> bool {
    value.is_object()
}

pub fn is_legacy_non_authored(overrides: &Value) -> bool {
    overrides.as_object().is_some_and(|object| {
        object
            .keys()
            .any(|key| ENTRY_PROPERTY_NAMES.contains(&key.as_str()))
    })
}

pub fn normalize_authored(overrides: Option<&Value>, custom: &str) -> Map<String, Value> {
    let Some(overrides) = overrides.filter(|value| is_record(value)) else {
        return Map::new();
    };

    if !is_legacy_non_authored(overrides) {
        return overrides.as_object().cloned().unwrap_or_default();
    }

    let mut authored = Map::new();

    authored.insert(custom.to_string(), overrides.clone());
    authored
}

pub fn author_order(custom: &str, owner: Option<&str>) -> Vec<String> {
    let mut order = vec![custom.to_string()];

    if let Some(owner) = owner {
        if owner != custom && !order.iter().any(|author| author == owner) {
            order.push(owner.to_string());
        }
    }

    order
}

pub fn read_authored(
    authored: &Map<String, Value>,
    custom: &str,
    owner: Option<&str>,
    property: &str,
) -> Option<Value> {
    author_order(custom, owner)
        .iter()
        .filter_map(|author| authored.get(author))
        .find_map(|entry| entry.get(property).cloned())
}

pub fn effective_property(
    overrides: Option<&Value>,
    owner: Option<&str>,
    property: &str,
    column: &Value,
) -> Value {
    let Some(overrides) = overrides.filter(|value| is_record(value)) else {
        return column.clone();
    };

    let entries: Vec<&Value> = if is_legacy_non_authored(overrides) {
        vec![overrides]
    } else {
        let mut entries: Vec<&Value> = overrides
            .as_object()
            .map(|object| {
                object
                    .iter()
                    .filter(|(author, _)| owner != Some(author.as_str()))
                    .map(|(_, entry)| entry)
                    .collect()
            })
            .unwrap_or_default();

        if let Some(owner) = owner {
            if let Some(entry) = overrides.as_object().and_then(|object| object.get(owner)) {
                entries.push(entry);
            }
        }

        entries
    };

    entries
        .into_iter()
        .filter_map(|entry| entry.get(property).cloned())
        .next()
        .unwrap_or_else(|| column.clone())
}

pub struct OverrideDispatch {
    pub overrides: Option<Value>,
    pub columns: Map<String, Value>,
}

pub fn dispatch_update(
    existing_columns: &Map<String, Value>,
    overrides: Option<&Value>,
    author: &str,
    custom: &str,
    owner: Option<&str>,
    updates: &Map<String, Value>,
) -> OverrideDispatch {
    let authored = normalize_authored(overrides, custom);
    let order = author_order(custom, owner);
    let author_index = order.iter().position(|candidate| candidate == author);

    let beneath: Map<String, Value> = authored
        .iter()
        .filter(|(author, _)| {
            author_index.is_some_and(|index| {
                order
                    .iter()
                    .position(|candidate| candidate == *author)
                    .is_some_and(|position| position > index)
            })
        })
        .map(|(author, entry)| (author.clone(), entry.clone()))
        .collect();

    let mut columns: Map<String, Value> = updates.clone();
    let mut entry = authored
        .get(author)
        .and_then(Value::as_object)
        .cloned()
        .unwrap_or_default();

    for property in OVERRIDABLE_PROPERTIES {
        let Some(value) = columns.get(*property) else {
            continue;
        };

        let value = value.clone();

        columns.remove(*property);

        let beneath_value = read_authored(&beneath, custom, owner, property)
            .or_else(|| existing_columns.get(*property).cloned());

        if beneath_value.as_ref() == Some(&value) {
            entry.remove(*property);
        } else {
            entry.insert((*property).to_string(), value);
        }
    }

    let mut next: Map<String, Value> = authored
        .iter()
        .filter(|(candidate, _)| candidate.as_str() != author)
        .map(|(candidate, entry)| (candidate.clone(), entry.clone()))
        .collect();

    if !entry.is_empty() {
        next.insert(author.to_string(), Value::Object(entry));
    }

    OverrideDispatch {
        overrides: if next.is_empty() {
            None
        } else {
            Some(Value::Object(next))
        },
        columns,
    }
}
