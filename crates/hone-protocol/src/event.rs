use std::fmt::{Display, Formatter, Result as Written};

use serde_json::Value;

use crate::{Id, Scope, canonical_json, check_schema, parse_json, schema};

/// An event with a valid envelope. Its type and payload may still be invalid, see
/// [`Event::check`].
#[derive(Debug, Clone, PartialEq)]
pub struct Event {
    document: Value,
    id: Id,
    scope: Scope,
    account: Id,
    device: Id,
}

/// Why an event is invalid.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InvalidEvent {
    /// The code of the specification.
    pub code: &'static str,
    /// The violations in words.
    pub message: String,
}

impl Display for InvalidEvent {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> Written {
        write!(formatter, "{}: {}", self.code, self.message)
    }
}

impl std::error::Error for InvalidEvent {}

impl Event {
    /// Reads an event from its data.
    ///
    /// # Errors
    ///
    /// Fails with `invalid-envelope` where the envelope does not match its schema or any part of
    /// the event lies outside the data model, such as a number with a fraction.
    pub fn from_value(document: Value) -> Result<Self, InvalidEvent> {
        let invalid = |message| InvalidEvent {
            code: "invalid-envelope",
            message,
        };
        check_schema("event.schema.json", &document)
            .map_err(|violations| invalid(violations.join("; ")))?;
        // Data built in memory never went through `parse_json`. What it would refuse could be
        // signed and stored, but never read again.
        let read_back = parse_json(canonical_json(&document).as_bytes())
            .map_err(|error| invalid(error.to_string()))?;
        if read_back != document {
            return Err(invalid("a number has a fraction or an exponent".into()));
        }
        let id = |member: &str| {
            text(&document, member)
                .parse::<Id>()
                .map_err(|error| invalid(error.to_string()))
        };
        Ok(Self {
            id: id("id")?,
            account: id("account")?,
            device: id("device")?,
            scope: text(&document, "scope")
                .parse()
                .map_err(|error: crate::Malformed| invalid(error.to_string()))?,
            document,
        })
    }

    /// Checks that the type is known and the payload matches its schema. Extensions pass.
    ///
    /// # Errors
    ///
    /// Fails with `type-unknown` or `invalid-payload`.
    pub fn check(&self) -> Result<(), InvalidEvent> {
        let event_type = self.event_type();
        if event_type.starts_with("x-") {
            return Ok(());
        }
        let name = format!("events/{event_type}.schema.json");
        if !schema::exists(&name) {
            return Err(InvalidEvent {
                code: "type-unknown",
                message: format!("`{event_type}` is no type of the protocol"),
            });
        }
        check_schema(&name, self.payload()).map_err(|violations| InvalidEvent {
            code: "invalid-payload",
            message: violations.join("; "),
        })
    }

    /// The event's ID.
    #[must_use]
    pub fn id(&self) -> Id {
        self.id
    }

    /// The scope the event names.
    #[must_use]
    pub fn scope(&self) -> Scope {
        self.scope
    }

    /// The event type.
    #[must_use]
    pub fn event_type(&self) -> &str {
        text(&self.document, "type")
    }

    /// The account responsible.
    #[must_use]
    pub fn account(&self) -> Id {
        self.account
    }

    /// The device that wrote and signed the event.
    #[must_use]
    pub fn device(&self) -> Id {
        self.device
    }

    /// The payload, an object.
    #[must_use]
    pub fn payload(&self) -> &Value {
        &self.document["payload"]
    }

    /// The whole event, extensions included.
    #[must_use]
    pub fn document(&self) -> &Value {
        &self.document
    }

    /// The bytes its signatures sign: the canonical form of the event without them.
    #[must_use]
    pub fn signed_message(&self) -> Vec<u8> {
        let mut unsigned = self.document.clone();
        if let Value::Object(members) = &mut unsigned {
            members.remove("signatures");
        }
        canonical_json(&unsigned).into_bytes()
    }
}

fn text<'a>(document: &'a Value, member: &str) -> &'a str {
    document[member].as_str().unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::Event;

    #[test]
    fn data_outside_the_model_makes_no_event() {
        let deep = (0..200).fold(json!(1), |inner, _| json!([inner]));
        for (value, valid) in [
            (json!(1), true),
            (json!(1.5), false),
            (json!(1.0), false),
            (json!(-0.0), false),
            (json!(9_007_199_254_740_992_u64), false),
            (deep, false),
        ] {
            let event = json!({
                "type": "x-measured",
                "scope": "tenant",
                "payload": { "value": value },
                "id": "019b2c70-0000-7000-8000-000000000001",
                "device": "019b2c4f-0b44-7c01-8e6a-2f9d3c1b7a55",
                "account": "019b2c4e-7a10-7d3e-9f21-5c8a0b6e4d12",
                "signatures": { "device": { "algorithm": "ed25519", "value": format!("{}==", "A".repeat(86)) } }
            });
            let code = Event::from_value(event).err().map(|error| error.code);
            assert_eq!(code, (!valid).then_some("invalid-envelope"), "{value}");
        }
    }

    #[test]
    fn signs_everything_but_the_signatures() {
        let event = json!({
            "x-note": "kept",
            "type": "x-measured",
            "scope": "tenant",
            "payload": { "b": 1, "a": 2 },
            "id": "019b2c70-0000-7000-8000-000000000001",
            "device": "019b2c4f-0b44-7c01-8e6a-2f9d3c1b7a55",
            "account": "019b2c4e-7a10-7d3e-9f21-5c8a0b6e4d12",
            "signatures": { "device": { "algorithm": "ed25519", "value": format!("{}==", "A".repeat(86)) } }
        });
        let event = Event::from_value(event).expect("a valid envelope");
        assert_eq!(
            String::from_utf8(event.signed_message()).expect("UTF-8"),
            concat!(
                r#"{"account":"019b2c4e-7a10-7d3e-9f21-5c8a0b6e4d12","#,
                r#""device":"019b2c4f-0b44-7c01-8e6a-2f9d3c1b7a55","#,
                r#""id":"019b2c70-0000-7000-8000-000000000001","payload":{"a":2,"b":1},"#,
                r#""scope":"tenant","type":"x-measured","x-note":"kept"}"#
            )
        );
    }
}
