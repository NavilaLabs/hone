use std::collections::BTreeSet;

use hone_protocol::{Hash, Id, Scope, canonical_json};
use rusqlite::types::Value as Column;
use rusqlite::{OptionalExtension, Transaction, params};

use crate::file::{
    File, Replica, Stage, changed, damaged, matching, parsed, position_of, replica, scope_now,
};
use crate::port::{Page, Position, Record, Selected, Selection, StoreError};

/// The copy of a history that a server keeps. All scopes in the table `scopes` without a position
/// in `arrived` are held up to the same position. A scope that became readable later is first
/// collected beside the records, so that no reader sees a part of it.
impl File {
    pub(crate) fn is_replica(&self) -> Result<bool, StoreError> {
        self.look(|transaction| Ok(replica(transaction)?.is_some()))
    }

    /// Makes an empty file the copy of a tenant, or checks that it is one already.
    pub(crate) fn follow(&self, tenant: Id) -> Result<(), StoreError> {
        self.write(|transaction| {
            match replica(transaction)? {
                Some(known) if known.tenant != tenant => {
                    return Err(StoreError::Unreadable(format!(
                        "the file belongs to the tenant {}",
                        known.tenant
                    )));
                }
                Some(known) if known.stage == Stage::Leaving => {
                    return Err(StoreError::Unreadable(
                        "handing over the history is not finished".into(),
                    ));
                }
                Some(_) => return Ok(()),
                None => {}
            }
            let used: bool =
                transaction.query_row("SELECT EXISTS (SELECT 1 FROM records)", [], |row| {
                    row.get(0)
                })?;
            if used {
                return Err(StoreError::Unreadable(
                    "the file gives its positions itself".into(),
                ));
            }
            transaction.execute(
                "INSERT INTO replica VALUES (?1, 0, ?2)",
                params![tenant.to_string(), Stage::Partial.name()],
            )?;
            Ok(())
        })
    }

    /// The position up to which the file holds its scopes.
    pub(crate) fn through(&self) -> Result<Position, StoreError> {
        self.look(|transaction| Ok(following(transaction)?.through))
    }

    /// The last record of the file. A server that has another one there has another history.
    pub(crate) fn latest(&self) -> Result<Option<(Position, Hash)>, StoreError> {
        self.look(|transaction| {
            transaction
                .query_row(
                    "SELECT position, hash FROM records ORDER BY position DESC LIMIT 1",
                    [],
                    |row| Ok((row.get::<_, i64>(0)?, row.get::<_, String>(1)?)),
                )
                .optional()?
                .map(|(position, hash)| Ok((position.cast_unsigned(), parsed(&hash)?)))
                .transpose()
        })
    }

    /// The scopes to collect next and the position they are collected up to.
    pub(crate) fn missing(&self) -> Result<Option<(Selection, Position)>, StoreError> {
        self.look(|transaction| {
            let Some(arrived) = least_arrived(transaction)? else {
                return Ok(None);
            };
            let mut statement =
                transaction.prepare("SELECT scope, below FROM scopes WHERE arrived = ?1")?;
            let mut rows = statement.query([arrived])?;
            let mut entries = Vec::new();
            while let Some(row) = rows.next()? {
                let scope = parsed(&row.get::<_, String>(0)?)?;
                entries.push(if row.get(1)? {
                    Selected::Within(scope)
                } else {
                    Selected::Only(scope)
                });
            }
            Ok(Some((Selection::Of(entries), arrived.cast_unsigned())))
        })
    }

    /// Takes what the server answered to a request for everything readable after
    /// [`File::through`]. Where the readable scopes are others than before, only they count: the
    /// file forgets what it may not hold any more, and the records are asked for again. Returns
    /// whether the records counted.
    pub(crate) fn receive(&self, readable: &Selection, page: &Page) -> Result<bool, StoreError> {
        let (taken, forgotten) = self.write(|transaction| {
            let copy = following(transaction)?;
            if copy.stage == Stage::Whole || scopes(transaction)? != entries(readable)? {
                return Ok((false, hold(transaction, &copy, readable)?));
            }
            if least_arrived(transaction)?.is_some() {
                return Err(damaged("scopes were not collected before the records"));
            }
            let mut added = false;
            for record in &page.records {
                if record.position <= copy.through {
                    return Err(another_history());
                }
                added |= insert(transaction, "records", &copy, record)?;
            }
            transaction.execute(
                "UPDATE replica SET through = ?1",
                [page.through.max(copy.through).cast_signed()],
            )?;
            let settled = transaction.execute(
                "DELETE FROM outbox WHERE positioned <= ?1",
                [page.through.cast_signed()],
            )?;
            if added || settled > 0 {
                changed(transaction)?;
            }
            Ok((true, false))
        })?;
        if forgotten {
            self.empty_write_ahead_log()?;
        }
        Ok(taken)
    }

    /// Forgets what is not readable any more and expects what became readable.
    pub(crate) fn regard(&self, readable: &Selection) -> Result<(), StoreError> {
        let forgotten = self.write(|transaction| {
            let copy = following(transaction)?;
            hold(transaction, &copy, readable)
        })?;
        if forgotten {
            self.empty_write_ahead_log()?;
        }
        Ok(())
    }

    /// Takes what the server answered to a request for the scopes that [`File::missing`] named.
    pub(crate) fn collect(
        &self,
        asked: &Selection,
        readable: &Selection,
        page: &Page,
    ) -> Result<(), StoreError> {
        let forgotten = self.write(|transaction| {
            let copy = following(transaction)?;
            if scopes(transaction)? != entries(readable)? {
                return hold(transaction, &copy, readable);
            }
            for record in &page.records {
                if record.position <= copy.through {
                    insert(transaction, "arriving", &copy, record)?;
                }
            }
            let arrived = page.through.min(copy.through).cast_signed();
            for entry in entries(asked)? {
                let (scope, below) = columns(entry);
                transaction.execute(
                    "UPDATE scopes SET arrived = ?1 WHERE scope = ?2 AND below = ?3",
                    params![arrived, scope, below],
                )?;
            }
            if least_arrived(transaction)? == Some(copy.through.cast_signed()) {
                complete(transaction)?;
            }
            Ok(false)
        })?;
        if forgotten {
            self.empty_write_ahead_log()?;
        }
        Ok(())
    }
}

/// The copy a synchronizing process works on.
fn following(transaction: &Transaction<'_>) -> Result<Replica, StoreError> {
    replica(transaction)?
        .filter(|copy| copy.stage != Stage::Leaving)
        .ok_or_else(|| damaged("it is no copy of a server's history"))
}

fn another_history() -> StoreError {
    StoreError::Unreadable("the server holds another history of this tenant".into())
}

fn columns(entry: Selected) -> (String, bool) {
    match entry {
        Selected::Only(scope) => (scope.to_string(), false),
        Selected::Within(scope) => (scope.to_string(), true),
    }
}

fn entries(selection: &Selection) -> Result<BTreeSet<Selected>, StoreError> {
    match selection {
        Selection::Of(entries) => Ok(entries.iter().copied().collect()),
        Selection::All => Err(StoreError::Unreadable(
            "the server does not name the readable scopes".into(),
        )),
    }
}

fn scopes(transaction: &Transaction<'_>) -> Result<BTreeSet<Selected>, StoreError> {
    let mut statement = transaction.prepare_cached("SELECT scope, below FROM scopes")?;
    let mut rows = statement.query([])?;
    let mut found = BTreeSet::new();
    while let Some(row) = rows.next()? {
        let scope: Scope = parsed(&row.get::<_, String>(0)?)?;
        found.insert(if row.get(1)? {
            Selected::Within(scope)
        } else {
            Selected::Only(scope)
        });
    }
    Ok(found)
}

fn least_arrived(transaction: &Transaction<'_>) -> Result<Option<i64>, StoreError> {
    Ok(transaction.query_row("SELECT min(arrived) FROM scopes", [], |row| row.get(0))?)
}

/// Holds exactly the readable scopes from now on. Returns whether content was removed.
fn hold(
    transaction: &Transaction<'_>,
    copy: &Replica,
    readable: &Selection,
) -> Result<bool, StoreError> {
    let known = scopes(transaction)?;
    let wanted = entries(readable)?;
    for entry in known.difference(&wanted) {
        let (scope, below) = columns(*entry);
        transaction.execute(
            "DELETE FROM scopes WHERE scope = ?1 AND below = ?2",
            params![scope, below],
        )?;
    }
    // Nothing lies before the first position, and a whole history lacks nothing.
    let arrived = (copy.stage == Stage::Partial && copy.through > 0).then_some(0);
    for entry in wanted.difference(&known) {
        let (scope, below) = columns(*entry);
        transaction.execute(
            "INSERT INTO scopes VALUES (?1, ?2, ?3)",
            params![scope, below, arrived],
        )?;
    }
    transaction.execute("UPDATE replica SET stage = ?1", [Stage::Partial.name()])?;
    let (matching, values) = matching(readable);
    let mut removed = 0;
    for table in ["records", "arriving"] {
        removed += transaction.execute(
            &format!("DELETE FROM {table} WHERE NOT ({matching})"),
            rusqlite::params_from_iter(values.iter().cloned()),
        )?;
    }
    if removed > 0 {
        // An effect belongs to the event that demanded it: with that event it must come again.
        for table in ["erasures", "moves"] {
            transaction.execute(
                &format!(
                    "DELETE FROM {table} WHERE position NOT IN (SELECT position FROM records)"
                ),
                [],
            )?;
        }
        begin_again(transaction)?;
    }
    Ok(removed > 0)
}

/// Adds the collected scopes to the records.
fn complete(transaction: &Transaction<'_>) -> Result<(), StoreError> {
    let mut statement = transaction.prepare("SELECT DISTINCT scope FROM arriving")?;
    let scopes: Vec<String> = statement
        .query_map([], |row| row.get(0))?
        .collect::<Result<_, _>>()?;
    for scope in scopes {
        let now = scope_now(transaction, parsed(&scope)?)?;
        transaction.execute(
            "UPDATE arriving SET scope = ?1 WHERE scope = ?2 AND ?1 <> ?2",
            params![now, scope],
        )?;
    }
    let added = transaction.execute(
        "INSERT INTO records (position, time, id, hash, scope, event)
         SELECT position, time, id, hash, scope, event FROM arriving
         WHERE position NOT IN (SELECT position FROM records)",
        [],
    )?;
    transaction.execute("DELETE FROM arriving", [])?;
    transaction.execute("UPDATE scopes SET arrived = NULL", [])?;
    if added > 0 {
        begin_again(transaction)?;
    }
    Ok(())
}

/// Tells readers that records came in, or went away, before those they know.
fn begin_again(transaction: &Transaction<'_>) -> Result<(), StoreError> {
    transaction.execute("UPDATE revision SET insertions = insertions + 1", [])?;
    changed(transaction)
}

/// Adds a record of the server. Returns whether it was new.
fn insert(
    transaction: &Transaction<'_>,
    table: &str,
    copy: &Replica,
    record: &Record,
) -> Result<bool, StoreError> {
    if (record.position == 1) != (record.id == copy.tenant) {
        return Err(another_history());
    }
    if let Some(known) = position_of(transaction, record.id)? {
        return if known == (record.position, record.hash) {
            Ok(false)
        } else {
            Err(another_history())
        };
    }
    let other: Option<String> = transaction
        .query_row(
            &format!("SELECT id FROM {table} WHERE position = ?1"),
            [record.position.cast_signed()],
            |row| row.get(0),
        )
        .optional()?;
    if let Some(other) = other {
        return if other == record.id.to_string() {
            Ok(false)
        } else {
            Err(another_history())
        };
    }
    let event = record
        .event
        .as_ref()
        .map(|event| canonical_json(event.document()));
    transaction.execute(
        &format!(
            "INSERT INTO {table} (position, time, id, hash, scope, event)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)"
        ),
        params![
            record.position.cast_signed(),
            record.time.to_string(),
            record.id.to_string(),
            record.hash.to_string(),
            scope_now(transaction, record.scope)?,
            event.map_or(Column::Null, Column::Text),
        ],
    )?;
    Ok(true)
}
