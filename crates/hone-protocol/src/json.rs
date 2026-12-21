use std::fmt::{Display, Formatter, Result as Written};

use serde::de::{Deserialize, Deserializer, Error, MapAccess, SeqAccess, Visitor};
use serde_json::{Map, Value};

const MAX_INTEGER: u64 = (1 << 53) - 1;

/// JSON text that is no data of the protocol.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JsonError {
    /// What is wrong and where.
    pub message: String,
}

impl Display for JsonError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> Written {
        formatter.write_str(&self.message)
    }
}

impl std::error::Error for JsonError {}

/// Reads JSON text as data of the protocol.
///
/// # Errors
///
/// Fails for text that is no JSON, and for JSON outside the data model: an object with two
/// members of the same key, a number with a fraction or an exponent, or an integer beyond
/// ±(2^53−1).
pub fn parse_json(bytes: &[u8]) -> Result<Value, JsonError> {
    let Data(value) = serde_json::from_slice(bytes).map_err(|error| JsonError {
        message: error.to_string(),
    })?;
    if has_fraction_or_exponent(bytes) {
        return Err(JsonError {
            message: "a number has a fraction or an exponent".into(),
        });
    }
    Ok(value)
}

// serde_json reads `-0` and `-0.0` as the same number, so the notation is checked in the text.
fn has_fraction_or_exponent(json: &[u8]) -> bool {
    let mut in_string = false;
    let mut escaped = false;
    let mut after_digit = false;
    for &byte in json {
        if in_string {
            in_string = escaped || byte != b'"';
            escaped = !escaped && byte == b'\\';
        } else if after_digit && matches!(byte, b'.' | b'e' | b'E') {
            return true;
        } else {
            in_string = byte == b'"';
        }
        after_digit = !in_string && byte.is_ascii_digit();
    }
    false
}

struct Data(Value);

impl<'de> Deserialize<'de> for Data {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        deserializer.deserialize_any(DataVisitor).map(Data)
    }
}

struct DataVisitor;

fn outside<E: Error>(number: impl Display) -> E {
    E::custom(format!("number {number} outside ±(2^53-1)"))
}

impl<'de> Visitor<'de> for DataVisitor {
    type Value = Value;

    fn expecting(&self, formatter: &mut Formatter<'_>) -> Written {
        formatter.write_str("data of the protocol")
    }

    fn visit_unit<E: Error>(self) -> Result<Value, E> {
        Ok(Value::Null)
    }

    fn visit_bool<E: Error>(self, value: bool) -> Result<Value, E> {
        Ok(Value::Bool(value))
    }

    fn visit_i64<E: Error>(self, value: i64) -> Result<Value, E> {
        if value.unsigned_abs() > MAX_INTEGER {
            return Err(outside(value));
        }
        Ok(Value::from(value))
    }

    fn visit_u64<E: Error>(self, value: u64) -> Result<Value, E> {
        if value > MAX_INTEGER {
            return Err(outside(value));
        }
        Ok(Value::from(value))
    }

    fn visit_f64<E: Error>(self, value: f64) -> Result<Value, E> {
        // `-0` arrives here, as do integers too large for 64 bits.
        if value == 0.0 {
            Ok(Value::from(0))
        } else {
            Err(outside(value))
        }
    }

    fn visit_str<E: Error>(self, value: &str) -> Result<Value, E> {
        Ok(Value::from(value))
    }

    fn visit_seq<A: SeqAccess<'de>>(self, mut sequence: A) -> Result<Value, A::Error> {
        let mut items = Vec::new();
        while let Some(Data(item)) = sequence.next_element()? {
            items.push(item);
        }
        Ok(Value::Array(items))
    }

    fn visit_map<A: MapAccess<'de>>(self, mut members: A) -> Result<Value, A::Error> {
        let mut object = Map::new();
        while let Some(key) = members.next_key::<String>()? {
            if object.contains_key(&key) {
                return Err(A::Error::custom(format!("duplicate key `{key}`")));
            }
            let Data(value) = members.next_value()?;
            object.insert(key, value);
        }
        Ok(Value::Object(object))
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::parse_json;

    #[test]
    fn reads_the_data_model() {
        assert_eq!(
            parse_json(br#" {"a": [1, -0, true, null], "1.5e3": "2.5 \" 1.5 \\", "b": -9007199254740991} "#),
            Ok(json!({"a": [1, 0, true, null], "1.5e3": "2.5 \" 1.5 \\", "b": -9_007_199_254_740_991_i64}))
        );
    }

    #[test]
    fn rejects_what_lies_outside() {
        for text in [
            r#"{"a": 1, "a": 1}"#,
            r#"[{"b": {"a": 1, "\u0061": 2}}]"#,
            "1.0",
            "-0.0",
            "0e0",
            r#"["\\", 1E3]"#,
            "9007199254740992",
            "-9007199254740992",
            "123456789012345678901234567890",
            "[1",
            "1 2",
            "\u{feff}1",
        ] {
            assert!(parse_json(text.as_bytes()).is_err(), "{text}");
        }
    }
}
