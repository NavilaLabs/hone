//! The JSON that devices and the server exchange. It belongs to this implementation, not to the
//! protocol (`spec/history.md`, rule 25).

use std::str::FromStr;

use hone_protocol::{Event, Hash, Id, canonical_json};
use serde_json::{Value, json};

use crate::port::{Batch, Condition, Outcome, Page, Record, Refusal, Selected, Selection};

/// What a device signs to log in. It names the server and the tenant, so that a server cannot use
/// the answer at another one, and it can never be an event.
#[must_use]
pub fn login_message(server: &str, tenant: Id, device: Id, challenge: &str) -> Vec<u8> {
    let message = json!({
        "purpose": "hone login",
        "server": server,
        "tenant": tenant.to_string(),
        "device": device.to_string(),
        "challenge": challenge,
    });
    canonical_json(&message).into_bytes()
}

/// What a device signs for every request after the login. `path` starts behind the address of the
/// server, and `number` is one the session did not use before.
#[must_use]
pub fn request_message(
    server: &str,
    session: &str,
    number: u64,
    method: &str,
    path: &str,
    body: &[u8],
) -> Vec<u8> {
    let message = json!({
        "purpose": "hone request",
        "server": server,
        "session": session,
        "number": number,
        "method": method,
        "path": path,
        "body": Hash::of(body).to_string(),
    });
    canonical_json(&message).into_bytes()
}

/// What an SSH key signs to hand over a history: the server, the tenant, and the hash of every
/// part of the history, in order. Whoever holds only the events of a history, or a part of it,
/// cannot place it on a server.
#[must_use]
pub fn history_message(server: &str, tenant: Id, parts: &[Hash]) -> Vec<u8> {
    let message = json!({
        "purpose": "hone history",
        "server": server,
        "tenant": tenant.to_string(),
        "parts": texts(parts),
    });
    canonical_json(&message).into_bytes()
}

/// The announcement of a history, with the signature of an SSH key over [`history_message`] in
/// the form of the member `account` of an event's signatures.
#[must_use]
pub fn from_announcement(parts: &[Hash], signature: &Value) -> Value {
    json!({ "parts": texts(parts), "signature": signature })
}

/// Reads the parts of an announcement.
///
/// # Errors
///
/// Fails with a message where the JSON is no announcement.
pub fn to_parts(value: &Value) -> Result<Vec<Hash>, String> {
    let parts = list(value, "parts")?.iter();
    parts
        .map(|part| part.as_str()?.parse().ok())
        .collect::<Option<_>>()
        .ok_or_else(|| "a part is no hash".into())
}

fn texts(parts: &[Hash]) -> Vec<String> {
    parts.iter().map(ToString::to_string).collect()
}

/// A batch as JSON.
#[must_use]
pub fn from_batch(batch: &Batch) -> Value {
    let events: Vec<&Value> = batch.events.iter().map(Event::document).collect();
    let mut value = json!({ "events": events });
    if let Some(condition) = &batch.condition {
        value["condition"] = json!({
            "unchanged": from_selection(&condition.unchanged),
            "after": condition.after,
        });
    }
    value
}

/// Reads a batch.
///
/// # Errors
///
/// Fails with a message where the JSON is no batch or an event has an invalid envelope.
pub fn to_batch(value: &Value) -> Result<Batch, String> {
    let events = list(value, "events")?
        .iter()
        .map(|event| Event::from_value(event.clone()).map_err(|error| error.message))
        .collect::<Result<_, _>>()?;
    let condition = value
        .get("condition")
        .map(|condition| {
            Ok::<_, String>(Condition {
                unchanged: to_selection(&condition["unchanged"])?,
                after: number(condition, "after")?,
            })
        })
        .transpose()?;
    Ok(Batch { events, condition })
}

/// A selection as JSON: `null` for every scope, otherwise a list.
#[must_use]
pub fn from_selection(selection: &Selection) -> Value {
    let Selection::Of(entries) = selection else {
        return Value::Null;
    };
    let entry = |entry: &Selected| match entry {
        Selected::Only(scope) => json!({ "scope": scope.to_string() }),
        Selected::Within(scope) => json!({ "scope": scope.to_string(), "below": true }),
    };
    entries.iter().map(entry).collect()
}

/// Reads a selection.
///
/// # Errors
///
/// Fails with a message where the JSON is no selection.
pub fn to_selection(value: &Value) -> Result<Selection, String> {
    if value.is_null() {
        return Ok(Selection::All);
    }
    let entries = value.as_array().ok_or("a selection is a list")?;
    let entry = |entry: &Value| {
        let scope = parsed(entry, "scope")?;
        Ok(match entry.get("below") {
            None => Selected::Only(scope),
            Some(Value::Bool(true)) => Selected::Within(scope),
            Some(_) => return Err("`below` is `true` or absent".to_owned()),
        })
    };
    entries
        .iter()
        .map(entry)
        .collect::<Result<_, _>>()
        .map(Selection::Of)
}

/// An outcome as JSON.
#[must_use]
pub fn from_outcome(outcome: &Outcome) -> Value {
    match outcome {
        Outcome::Waiting => json!({}),
        Outcome::Positioned(positions) => json!({ "positions": positions }),
        Outcome::Refused(refusal) => {
            let (code, event) = match refusal {
                Refusal::IdTaken(event) => ("id-taken", Some(event)),
                Refusal::ConditionFailed => ("condition-failed", None),
                Refusal::NotAllowed(event) => ("not-allowed", Some(event)),
                Refusal::TooLarge(event) => ("too-large", Some(event)),
            };
            let mut refused = json!({ "code": code });
            if let Some(event) = event {
                refused["event"] = json!(event.to_string());
            }
            json!({ "refused": refused })
        }
    }
}

/// Reads the outcome of a batch that no longer waits.
///
/// # Errors
///
/// Fails with a message where the JSON is no such outcome.
pub fn to_outcome(value: &Value) -> Result<Outcome, String> {
    let Some(refused) = value.get("refused") else {
        let positions = list(value, "positions")?.iter().map(Value::as_u64);
        return positions
            .collect::<Option<_>>()
            .map(Outcome::Positioned)
            .ok_or_else(|| "a position is no number".into());
    };
    Ok(Outcome::Refused(match text(refused, "code")? {
        "id-taken" => Refusal::IdTaken(parsed(refused, "event")?),
        "condition-failed" => Refusal::ConditionFailed,
        "not-allowed" => Refusal::NotAllowed(parsed(refused, "event")?),
        "too-large" => Refusal::TooLarge(parsed(refused, "event")?),
        other => return Err(format!("the refusal `{other}` is unknown")),
    }))
}

/// A page as JSON, without what an erasure left on this machine.
#[must_use]
pub fn from_page(page: &Page) -> Value {
    let record = |record: &Record| {
        let mut value = json!({
            "position": record.position,
            "time": record.time.to_string(),
            "id": record.id.to_string(),
            "hash": record.hash.to_string(),
            "scope": record.scope.to_string(),
        });
        if let Some(event) = &record.event {
            value["event"] = event.document().clone();
        }
        value
    };
    let records: Vec<Value> = page.records.iter().map(record).collect();
    json!({ "records": records, "through": page.through })
}

/// Reads a page.
///
/// # Errors
///
/// Fails with a message where the JSON is no page, its positions do not rise up to `through`, or
/// an event has another ID or hash than its record names.
pub fn to_page(value: &Value) -> Result<Page, String> {
    let through = number(value, "through")?;
    let mut last = 0;
    let mut records = Vec::new();
    for entry in list(value, "records")? {
        let record = Record {
            position: number(entry, "position")?,
            time: parsed(entry, "time")?,
            id: parsed(entry, "id")?,
            hash: parsed(entry, "hash")?,
            scope: parsed(entry, "scope")?,
            event: entry
                .get("event")
                .map(|event| Event::from_value(event.clone()).map_err(|error| error.message))
                .transpose()?,
            remains: None,
        };
        if record.position <= last || record.position > through {
            return Err("the positions are out of order".into());
        }
        last = record.position;
        if let Some(event) = &record.event
            && (event.id() != record.id
                || Hash::of(canonical_json(event.document()).as_bytes()) != record.hash)
        {
            return Err(format!("the event at {last} is not the one named"));
        }
        records.push(record);
    }
    Ok(Page { records, through })
}

fn text<'a>(value: &'a Value, member: &str) -> Result<&'a str, String> {
    let found = value.get(member).and_then(Value::as_str);
    found.ok_or_else(|| format!("`{member}` is missing or no text"))
}

fn number(value: &Value, member: &str) -> Result<u64, String> {
    let found = value.get(member).and_then(Value::as_u64);
    found.ok_or_else(|| format!("`{member}` is missing or no number"))
}

fn list<'a>(value: &'a Value, member: &str) -> Result<&'a Vec<Value>, String> {
    let found = value.get(member).and_then(Value::as_array);
    found.ok_or_else(|| format!("`{member}` is missing or no list"))
}

fn parsed<T: FromStr>(value: &Value, member: &str) -> Result<T, String> {
    let text = text(value, member)?;
    text.parse()
        .map_err(|_| format!("`{member}` has no valid value"))
}

#[cfg(test)]
mod tests {
    use hone_protocol::Id;
    use serde_json::json;

    use super::{from_outcome, from_selection, to_outcome, to_page, to_selection};
    use crate::port::{Outcome, Refusal, Selected, Selection};

    #[test]
    fn outcomes_and_selections_survive_the_wire() {
        let id = Id::generate();
        for outcome in [
            Outcome::Positioned(vec![3, 4]),
            Outcome::Refused(Refusal::IdTaken(id)),
            Outcome::Refused(Refusal::ConditionFailed),
            Outcome::Refused(Refusal::NotAllowed(id)),
            Outcome::Refused(Refusal::TooLarge(id)),
        ] {
            assert_eq!(to_outcome(&from_outcome(&outcome)), Ok(outcome));
        }
        let project = format!("project/{id}").parse().expect("a scope");
        for selection in [
            Selection::All,
            Selection::Of(vec![Selected::Only(project), Selected::Within(project)]),
        ] {
            assert_eq!(to_selection(&from_selection(&selection)), Ok(selection));
        }
    }

    #[test]
    fn a_page_out_of_order_is_refused() {
        let record = |position| {
            json!({
                "position": position,
                "time": "2026-12-21T12:00:00.000Z",
                "id": Id::generate().to_string(),
                "hash": hone_protocol::Hash::of(b"x").to_string(),
                "scope": "tenant",
            })
        };
        let page = |positions: [u64; 2], through| {
            to_page(&json!({ "records": positions.map(record), "through": through }))
        };
        assert!(page([1, 2], 2).is_ok());
        for (positions, through) in [([2, 1], 2), ([1, 1], 2), ([1, 3], 2)] {
            assert_eq!(
                page(positions, through),
                Err("the positions are out of order".into())
            );
        }
    }
}
