use hone_protocol::{Hash, Id, canonical_json, parse_json};
use rusqlite::{OptionalExtension, Transaction, params};
use serde_json::Value;

use crate::file::{File, Stage, changed, check, damaged, replica};
use crate::port::{Batch, Outcome, StoreError, Unsettled};
use crate::wire;

/// What a device wants to hand to the server.
impl File {
    /// Keeps a batch for the server, unless the records of this file already settle it.
    pub(crate) fn enqueue(&self, batch: &Batch) -> Result<Outcome, StoreError> {
        self.write(|transaction| {
            if replica(transaction)?.is_none_or(|copy| copy.stage == Stage::Leaving) {
                return Err(StoreError::HandedOver);
            }
            let checked = match check(transaction, batch)? {
                Ok(checked) => checked,
                Err(refusal) => return Ok(Outcome::Refused(refusal)),
            };
            let positions = checked.iter().map(|event| event.earlier);
            if let Some(positions) = positions.collect::<Option<Vec<_>>>() {
                return Ok(Outcome::Positioned(positions));
            }
            let text = canonical_json(&wire::from_batch(batch));
            transaction.execute(
                "DELETE FROM outbox WHERE batch = ?1 AND refusal IS NOT NULL",
                [&text],
            )?;
            let new =
                transaction.execute("INSERT OR IGNORE INTO outbox (batch) VALUES (?1)", [&text])?;
            if new > 0 {
                changed(transaction)?;
            }
            Ok(Outcome::Waiting)
        })
    }

    /// The oldest batch the server has not answered, with a number to answer it by.
    pub(crate) fn next_batch(&self) -> Result<Option<(i64, Batch)>, StoreError> {
        self.look(|transaction| {
            transaction
                .query_row(
                    "SELECT number, batch FROM outbox
                     WHERE positioned IS NULL AND refusal IS NULL ORDER BY number LIMIT 1",
                    [],
                    |row| Ok((row.get(0)?, row.get::<_, String>(1)?)),
                )
                .optional()?
                .map(|(number, text)| Ok((number, batch(&text)?)))
                .transpose()
        })
    }

    /// Takes the server's answer to a batch. A batch with positions leaves once the copy reaches
    /// them, so that it is always either unsettled or readable.
    pub(crate) fn settle(&self, number: i64, outcome: &Outcome) -> Result<(), StoreError> {
        self.write(|transaction| {
            let changes = match outcome {
                Outcome::Waiting => 0,
                Outcome::Positioned(positions) => {
                    let last = positions.iter().max().copied().unwrap_or_default();
                    transaction.execute(
                        "UPDATE outbox SET positioned = ?1 WHERE number = ?2",
                        params![last.cast_signed(), number],
                    )?;
                    transaction.execute(
                        "DELETE FROM outbox
                         WHERE positioned <= (SELECT through FROM replica)",
                        [],
                    )?
                }
                Outcome::Refused(_) => transaction.execute(
                    "UPDATE outbox SET refusal = ?1 WHERE number = ?2",
                    params![canonical_json(&wire::from_outcome(outcome)), number],
                )?,
            };
            if changes > 0 {
                changed(transaction)?;
            }
            Ok(())
        })
    }

    pub(crate) fn unsettled(&self) -> Result<Vec<Unsettled>, StoreError> {
        self.look(|transaction| {
            let entries = outbox(transaction)?;
            Ok(entries
                .into_iter()
                .map(|(_, unsettled)| unsettled)
                .collect())
        })
    }

    pub(crate) fn dismiss(&self, event: Id) -> Result<(), StoreError> {
        self.write(|transaction| {
            for (number, unsettled) in outbox(transaction)? {
                let holds = unsettled.batch.events.iter().any(|own| own.id() == event);
                if holds && unsettled.refusal.is_some() {
                    transaction.execute("DELETE FROM outbox WHERE number = ?1", [number])?;
                    changed(transaction)?;
                }
            }
            Ok(())
        })
    }

    /// Content the server may lack.
    pub(crate) fn next_content(&self) -> Result<Option<Vec<u8>>, StoreError> {
        self.look(|transaction| {
            let query = "SELECT bytes FROM contents WHERE outgoing = 1 LIMIT 1";
            Ok(transaction
                .query_row(query, [], |row| row.get(0))
                .optional()?)
        })
    }

    /// Notes that the server has some content, keeping it here too.
    pub(crate) fn settle_content(&self, content: &[u8]) -> Result<(), StoreError> {
        self.write(|transaction| {
            transaction.execute(
                "INSERT INTO contents VALUES (?1, ?2, 0)
                 ON CONFLICT (hash) DO UPDATE SET outgoing = 0",
                params![Hash::of(content).to_string(), content],
            )?;
            Ok(())
        })
    }
}

fn batch(text: &str) -> Result<Batch, StoreError> {
    wire::to_batch(&json(text)?).map_err(damaged)
}

fn json(text: &str) -> Result<Value, StoreError> {
    parse_json(text.as_bytes()).map_err(damaged)
}

fn outbox(transaction: &Transaction<'_>) -> Result<Vec<(i64, Unsettled)>, StoreError> {
    let mut statement =
        transaction.prepare_cached("SELECT number, batch, refusal FROM outbox ORDER BY number")?;
    let mut rows = statement.query([])?;
    let mut found = Vec::new();
    while let Some(row) = rows.next()? {
        let refusal = match row.get::<_, Option<String>>(2)? {
            None => None,
            Some(text) => match wire::to_outcome(&json(&text)?).map_err(damaged)? {
                Outcome::Refused(refusal) => Some(refusal),
                _ => return Err(damaged("a refusal is none")),
            },
        };
        let batch = batch(&row.get::<_, String>(1)?)?;
        found.push((row.get(0)?, Unsettled { batch, refusal }));
    }
    Ok(found)
}
