use serde_json::{Map, Value};
use uuid::Uuid;

pub const DEFAULT_LIMIT: usize = 60;

pub const MAX_LIMIT: usize = 200;

pub enum PageOrder {
    IdDescending,
    Identity,
}

#[derive(Debug)]
pub struct Pagination {
    pub limit: usize,
    pub backward: bool,
    pub after: Option<String>,
    pub before: Option<String>,
}

pub struct Page {
    pub items: Vec<Value>,
    pub total: usize,
    pub has_next: bool,
    pub has_previous: bool,
}

#[derive(Debug)]
pub struct BadRequest {
    pub message: String,
}

fn item_id(item: &Value) -> String {
    item.get("id")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_ascii_lowercase()
}

pub fn parse(query: &str) -> Result<Pagination, BadRequest> {
    let mut limit: Option<String> = None;
    let mut after: Option<String> = None;
    let mut before: Option<String> = None;

    for pair in query.split('&') {
        let Some((key, raw)) = pair.split_once('=') else {
            continue;
        };
        match key {
            "limit" => limit = Some(raw.to_string()),
            "starting_after" => after = Some(raw.to_string()),
            "ending_before" => before = Some(raw.to_string()),
            _ => {}
        }
    }

    if after.is_some() && before.is_some() {
        return Err(BadRequest {
            message: "'starting_after' and 'ending_before' cannot be used together.".to_string(),
        });
    }

    for cursor in [after.as_deref(), before.as_deref()].into_iter().flatten() {
        if Uuid::parse_str(cursor).is_err() {
            return Err(BadRequest {
                message: format!("Invalid cursor: {cursor}"),
            });
        }
    }

    let parsed_limit = match limit.as_deref() {
        None => DEFAULT_LIMIT,
        Some("") => DEFAULT_LIMIT,
        Some(raw) => {
            let Ok(value) = raw.parse::<f64>() else {
                return Err(BadRequest {
                    message: format!("limit '{raw}' is invalid. Should be an integer"),
                });
            };

            if value.is_nan() || value.is_infinite() || value.fract() != 0.0 || value < 0.0 {
                return Err(BadRequest {
                    message: format!("limit '{raw}' is invalid. Should be an integer"),
                });
            }

            (value as usize).min(MAX_LIMIT)
        }
    };

    Ok(Pagination {
        limit: parsed_limit,
        backward: before.is_some(),
        after,
        before,
    })
}

fn finish(fetched: Vec<Value>, total: usize, pagination: &Pagination) -> Page {
    let has_more = fetched.len() > pagination.limit;
    let mut items = fetched
        .into_iter()
        .take(pagination.limit)
        .collect::<Vec<_>>();

    if pagination.backward {
        items.reverse();
    }

    Page {
        items,
        total,
        has_next: if pagination.backward {
            pagination.before.is_some()
        } else {
            has_more
        },
        has_previous: if pagination.backward {
            has_more
        } else {
            pagination.after.is_some()
        },
    }
}

pub fn page(items: Vec<Value>, pagination: &Pagination, order: &PageOrder) -> Page {
    let total = items.len();

    match order {
        PageOrder::IdDescending => {
            let mut sorted = items;
            sorted.sort_by_key(|item| std::cmp::Reverse(item_id(item)));
            let window = if pagination.backward {
                let cursor = pagination
                    .before
                    .as_deref()
                    .map(str::to_ascii_lowercase)
                    .unwrap_or_default();
                sorted
                    .into_iter()
                    .filter(|item| item_id(item) > cursor)
                    .take(pagination.limit + 1)
                    .collect()
            } else {
                match pagination.after.as_deref() {
                    Some(raw) => {
                        let cursor = raw.to_ascii_lowercase();
                        sorted
                            .into_iter()
                            .filter(|item| item_id(item) < cursor)
                            .take(pagination.limit + 1)
                            .collect()
                    }
                    None => sorted.into_iter().take(pagination.limit + 1).collect(),
                }
            };

            finish(window, total, pagination)
        }
        PageOrder::Identity => {
            let cursor = (pagination.after.as_ref().or(pagination.before.as_ref()))
                .map(|value| value.to_ascii_lowercase());
            let cursor_index = match cursor.as_deref() {
                Some(value) => match items.iter().position(|item| item_id(item) == value) {
                    Some(index) => Some(index),
                    None => return finish(Vec::new(), total, pagination),
                },
                None => None,
            };

            let window = if pagination.backward {
                let end = cursor_index.unwrap_or(items.len());
                let mut head = items.into_iter().take(end).collect::<Vec<_>>();
                head.reverse();
                head.into_iter().take(pagination.limit + 1).collect()
            } else {
                let start = cursor_index.map_or(0, |index| index + 1);
                items
                    .into_iter()
                    .skip(start)
                    .take(pagination.limit + 2)
                    .collect()
            };

            finish(window, total, pagination)
        }
    }
}

pub fn page_info(page: &Page) -> Value {
    let mut info = Map::new();

    info.insert("hasNextPage".to_string(), Value::Bool(page.has_next));
    info.insert(
        "hasPreviousPage".to_string(),
        Value::Bool(page.has_previous),
    );
    info.insert(
        "startCursor".to_string(),
        page.items
            .first()
            .map(|item| Value::String(item_id(item)))
            .unwrap_or(Value::Null),
    );
    info.insert(
        "endCursor".to_string(),
        page.items
            .last()
            .map(|item| Value::String(item_id(item)))
            .unwrap_or(Value::Null),
    );

    Value::Object(info)
}
