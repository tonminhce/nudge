use serde_json::Map;
use serde_json::Number;
use serde_json::Value;

#[derive(Debug, Clone, PartialEq)]
pub enum VariableValue {
    Undefined,
    Json(Value),
}

impl VariableValue {
    pub fn from_json(value: Value) -> VariableValue {
        VariableValue::Json(value)
    }

    pub fn is_undefined(&self) -> bool {
        matches!(self, VariableValue::Undefined)
    }

    pub fn is_nullish(&self) -> bool {
        match self {
            VariableValue::Undefined => true,
            VariableValue::Json(Value::Null) => true,
            _ => false,
        }
    }

    pub fn is_falsy(&self) -> bool {
        match self {
            VariableValue::Undefined => true,
            VariableValue::Json(value) => match value {
                Value::Null => true,
                Value::Bool(flag) => !flag,
                Value::Number(number) => !is_non_zero_number(number),
                Value::String(text) => text.is_empty(),
                _ => false,
            },
        }
    }

    pub fn as_json(&self) -> Option<&Value> {
        match self {
            VariableValue::Json(value) => Some(value),
            VariableValue::Undefined => None,
        }
    }

    pub fn unwrap_or_null(self) -> Value {
        match self {
            VariableValue::Json(value) => value,
            VariableValue::Undefined => Value::Null,
        }
    }

    pub fn as_string(&self) -> Option<&str> {
        self.as_json().and_then(Value::as_str)
    }

    pub fn as_bool(&self) -> Option<bool> {
        self.as_json().and_then(Value::as_bool)
    }

    pub fn is_object_like(&self) -> bool {
        matches!(
            self.as_json(),
            Some(Value::Object(_)) | Some(Value::Array(_))
        )
    }

    pub fn to_json_value(&self) -> VariableValue {
        let Some(value) = self.as_json() else {
            return VariableValue::Undefined;
        };

        match json_round_trip(value) {
            Some(round_tripped) => VariableValue::Json(round_tripped),
            None => VariableValue::Undefined,
        }
    }

    pub fn to_display_string(&self) -> String {
        match self {
            VariableValue::Undefined => String::from("undefined"),
            VariableValue::Json(value) => json_to_display_string(value),
        }
    }
}

fn is_non_zero_number(number: &Number) -> bool {
    match number.as_f64() {
        Some(value) => value != 0.0 && !value.is_nan(),
        None => true,
    }
}

pub fn json_round_trip(value: &Value) -> Option<Value> {
    match value {
        Value::Number(number) => {
            let Some(as_f64) = number.as_f64() else {
                return Some(Value::Number(number.clone()));
            };

            if !as_f64.is_finite() {
                return Some(Value::Null);
            }

            Some(Value::Number(number.clone()))
        }
        Value::Array(values) => Some(Value::Array(
            values
                .iter()
                .filter_map(json_round_trip)
                .collect::<Vec<_>>(),
        )),
        Value::Object(fields) => {
            let mut out = Map::new();

            for (key, entry) in fields {
                match json_round_trip(entry) {
                    Some(round_tripped) => {
                        out.insert(key.clone(), round_tripped);
                    }
                    None => {
                        out.insert(key.clone(), Value::Null);
                    }
                }
            }

            Some(Value::Object(out))
        }
        other => Some(other.clone()),
    }
}

pub fn json_to_display_string(value: &Value) -> String {
    match value {
        Value::Null => String::from("null"),
        Value::Bool(flag) => if *flag { "true" } else { "false" }.to_string(),
        Value::Number(number) => number_to_display_string(number),
        Value::String(text) => text.clone(),
        Value::Array(_) | Value::Object(_) => json_to_compact_string(value),
    }
}

pub fn js_to_string(value: &Value) -> String {
    match value {
        Value::Null => String::from("null"),
        Value::Bool(flag) => if *flag { "true" } else { "false" }.to_string(),
        Value::Number(number) => number_to_display_string(number),
        Value::String(text) => text.clone(),
        Value::Array(values) => values
            .iter()
            .map(|entry| match entry {
                Value::Null => String::new(),
                other => js_to_string(other),
            })
            .collect::<Vec<_>>()
            .join(","),
        Value::Object(_) => String::from("[object Object]"),
    }
}

pub fn json_to_compact_string(value: &Value) -> String {
    match serde_json::to_string(value) {
        Ok(serialized) => serialized,
        Err(_) => String::from("null"),
    }
}

pub fn number_to_display_string(number: &Number) -> String {
    if let Some(integer) = number.as_i64() {
        return integer.to_string();
    }

    if let Some(unsigned) = number.as_u64() {
        return unsigned.to_string();
    }

    let Some(value) = number.as_f64() else {
        return number.to_string();
    };

    if !value.is_finite() {
        return String::from("null");
    }

    f64_to_display_string(value)
}

pub fn f64_to_display_string(value: f64) -> String {
    if value.is_nan() {
        return String::from("NaN");
    }

    if value == 0.0 {
        return String::from("0");
    }

    let magnitude = value.abs();

    if value.fract() == 0.0 {
        if magnitude >= 1e21 {
            return exponential_display_string(value);
        }

        if magnitude < 9.0e18 {
            return (value as i64).to_string();
        }

        return format!("{value:.0}");
    }

    if magnitude >= 1e21 || magnitude < 1e-6 {
        return exponential_display_string(value);
    }

    trim_redundant_exponent(&value.to_string())
}

fn trim_redundant_exponent(raw: &str) -> String {
    let Some((mantissa, exponent)) = raw.split_once(['e', 'E']) else {
        return raw.to_string();
    };

    let parsed: i32 = exponent.trim_start_matches('+').parse().unwrap_or(0);

    if parsed == 0 {
        return mantissa.to_string();
    }

    format!("{raw}e{parsed}")
}

fn exponential_display_string(value: f64) -> String {
    let exponent = value.abs().log10().floor() as i32;
    let scaled = value / 10_f64.powi(exponent);
    let mantissa = trim_redundant_exponent(&format!("{scaled}"));
    let sign = if exponent < 0 { '-' } else { '+' };

    format!("{mantissa}e{sign}{}", exponent.abs())
}
