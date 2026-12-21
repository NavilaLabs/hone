use std::collections::BTreeSet;
use std::path::Path;

use hone_protocol::{Hash, Id, Time, canonical_json, parse_json};
use rusqlite::{OptionalExtension, params};

use crate::file::{File, head, parsed, position_of, scope_now};
use crate::port::{Record, StoreError};
use crate::wire;

/// A history on its way from another machine into a file of this one, taken part by part.
/// Dropping it closes the file, which [`Local`](crate::Local) then opens.
pub struct Arrival {
    file: File,
    tenant: Id,
}

impl Arrival {
    /// Starts with an empty file that remembers what announced the history.
    ///
    /// # Errors
    ///
    /// Fails when the file cannot be used or is not empty.
    pub fn begin(path: &Path, tenant: Id, announcement: Hash) -> Result<Self, StoreError> {
        let file = File::open(path)?;
        file.write(|transaction| {
            let new = transaction.execute(
                "INSERT INTO origin SELECT ?1
                 WHERE NOT EXISTS (SELECT 1 FROM records) AND NOT EXISTS (SELECT 1 FROM origin)",
                [announcement.to_string()],
            )?;
            if new == 0 {
                return Err(StoreError::Unreadable("the file is in use".into()));
            }
            Ok(())
        })?;
        Ok(Self { file, tenant })
    }

    /// Adds the next records, with their positions and times. The inner result says why the part
    /// does not continue the history; nothing of it is added then.
    ///
    /// # Errors
    ///
    /// Fails when the file cannot be used.
    pub fn take(&self, part: &[u8]) -> Result<Result<(), String>, StoreError> {
        let page = parse_json(part).map_err(|error| error.to_string());
        let records = match page.and_then(|page| wire::to_page(&page)) {
            Ok(page) => page.records,
            Err(message) => return Ok(Err(message)),
        };
        self.file.write(|transaction| {
            let (mut last, mut time) = head(transaction)?;
            // Everything is checked before the first record is written.
            let mut ids = BTreeSet::new();
            for record in &records {
                if let Err(message) = self.follows(record, last, time) {
                    return Ok(Err(message));
                }
                if !ids.insert(record.id) || position_of(transaction, record.id)?.is_some() {
                    return Ok(Err(format!("the ID {} comes twice", record.id)));
                }
                (last, time) = (record.position, Some(record.time));
            }
            for record in &records {
                let scope = record
                    .event
                    .as_ref()
                    .map_or(record.scope, |event| event.scope());
                let event = record
                    .event
                    .as_ref()
                    .map(|event| canonical_json(event.document()));
                transaction.execute(
                    "INSERT INTO records (position, time, id, hash, scope, event)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                    params![
                        record.position.cast_signed(),
                        record.time.to_string(),
                        record.id.to_string(),
                        record.hash.to_string(),
                        scope_now(transaction, scope)?,
                        event
                    ],
                )?;
            }
            Ok(Ok(()))
        })
    }

    fn follows(&self, record: &Record, last: u64, time: Option<Time>) -> Result<(), String> {
        let position = record.position;
        if position != last + 1 {
            return Err(format!("position {position} follows {last}"));
        }
        if time.is_some_and(|time| record.time < time) {
            return Err(format!("the time goes back at position {position}"));
        }
        if position == 1 && record.id != self.tenant {
            return Err("the history belongs to another tenant".into());
        }
        Ok(())
    }

    /// What announced the history in a file, or `None` where it did not arrive from elsewhere.
    ///
    /// # Errors
    ///
    /// Fails when the file cannot be used.
    pub fn origin(path: &Path) -> Result<Option<Hash>, StoreError> {
        File::open(path)?.look(|transaction| {
            let query = "SELECT announcement FROM origin";
            let found: Option<String> = transaction
                .query_row(query, [], |row| row.get(0))
                .optional()?;
            found.map(|text| parsed(&text)).transpose()
        })
    }
}
