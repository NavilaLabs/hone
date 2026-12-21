use std::path::Path;
use std::str::FromStr;
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use hone_protocol::{Event, Hash, Id, Scope, Time, canonical_json, parse_json};
use rusqlite::types::Value as Column;
use rusqlite::{Connection, OptionalExtension, Row, Transaction, TransactionBehavior, params};
use serde_json::Value;

use crate::port::{
    Batch, Condition, Effect, Outcome, Page, Position, Record, Refusal, Revision, Selected,
    Selection, StoreError,
};

const APPLICATION: i64 = 0x686f_6e65;
const FORMAT: i64 = 2;
const LARGEST_EVENT: usize = 1 << 20;
// A server takes 16 MiB per request, and JSON around the events needs some of it.
const LARGEST_BATCH: usize = 15 << 20;
const LARGEST_CONTENT: usize = 16 << 20;
const BUSY: Duration = Duration::from_secs(10);
const POLL: Duration = Duration::from_millis(20);

const TABLES: &str = "
    CREATE TABLE records (
        position INTEGER PRIMARY KEY,
        time     TEXT NOT NULL,
        id       TEXT NOT NULL UNIQUE,
        hash     TEXT NOT NULL,
        scope    TEXT NOT NULL,
        event    TEXT,
        remains  TEXT
    ) STRICT;
    CREATE INDEX records_by_scope ON records (scope, position);
    CREATE TABLE moves (
        position  INTEGER NOT NULL,
        old_scope TEXT NOT NULL,
        new_scope TEXT NOT NULL,
        PRIMARY KEY (position, old_scope)
    ) STRICT;
    CREATE TABLE erasures (
        position INTEGER NOT NULL,
        scope    TEXT NOT NULL,
        PRIMARY KEY (position, scope)
    ) STRICT;
    CREATE TABLE contents (
        hash     TEXT PRIMARY KEY,
        bytes    BLOB NOT NULL,
        outgoing INTEGER NOT NULL
    ) STRICT;
    CREATE TABLE replica (
        tenant  TEXT NOT NULL,
        through INTEGER NOT NULL,
        stage   TEXT NOT NULL
    ) STRICT;
    CREATE TABLE scopes (
        scope   TEXT NOT NULL,
        below   INTEGER NOT NULL,
        arrived INTEGER,
        PRIMARY KEY (scope, below)
    ) STRICT;
    CREATE TABLE arriving (
        position INTEGER PRIMARY KEY,
        time     TEXT NOT NULL,
        id       TEXT NOT NULL,
        hash     TEXT NOT NULL,
        scope    TEXT NOT NULL,
        event    TEXT
    ) STRICT;
    CREATE TABLE outbox (
        number     INTEGER PRIMARY KEY AUTOINCREMENT,
        batch      TEXT NOT NULL UNIQUE,
        positioned INTEGER,
        refusal    TEXT
    ) STRICT;
    CREATE TABLE origin (announcement TEXT NOT NULL) STRICT;
    CREATE TABLE revision (changes INTEGER NOT NULL, insertions INTEGER NOT NULL) STRICT;
    INSERT INTO revision VALUES (0, 0);
";

/// The SQLite file of one tenant's history.
pub(crate) struct File {
    connection: Mutex<Connection>,
}

/// An event of a batch that may get a position.
pub(crate) struct Checked {
    id: Id,
    scope: Scope,
    hash: Hash,
    text: String,
    pub(crate) earlier: Option<Position>,
}

impl From<rusqlite::Error> for StoreError {
    fn from(error: rusqlite::Error) -> Self {
        Self::Storage(error.to_string())
    }
}

impl File {
    pub(crate) fn open(path: &Path) -> Result<Self, StoreError> {
        create_private(path)?;
        let mut connection = Connection::open(path)?;
        connection.busy_timeout(BUSY)?;
        prepare(&mut connection)?;
        connection.pragma_update(None, "journal_mode", "WAL")?;
        // A position a server has confirmed must survive a power failure.
        connection.pragma_update(None, "synchronous", "FULL")?;
        connection.pragma_update(None, "secure_delete", "ON")?;
        Ok(Self {
            connection: Mutex::new(connection),
        })
    }

    fn connection(&self) -> MutexGuard<'_, Connection> {
        self.connection
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }

    pub(crate) fn write<T>(
        &self,
        work: impl FnOnce(&Transaction<'_>) -> Result<T, StoreError>,
    ) -> Result<T, StoreError> {
        let mut connection = self.connection();
        let transaction = connection.transaction_with_behavior(TransactionBehavior::Immediate)?;
        let result = work(&transaction)?;
        transaction.commit()?;
        Ok(result)
    }

    pub(crate) fn look<T>(
        &self,
        work: impl FnOnce(&Transaction<'_>) -> Result<T, StoreError>,
    ) -> Result<T, StoreError> {
        work(&self.connection().transaction()?)
    }

    /// Gives the events of a batch the next positions with the time `now`, or the time of the
    /// last position where the clock went back.
    pub(crate) fn append(&self, batch: &Batch, now: Time) -> Result<Outcome, StoreError> {
        self.write(|transaction| {
            if replica(transaction)?.is_some() {
                return Err(StoreError::HandedOver);
            }
            let checked = match check(transaction, batch)? {
                Ok(checked) => checked,
                Err(refusal) => return Ok(Outcome::Refused(refusal)),
            };
            let (last, time) = head(transaction)?;
            let time = time.map_or(now, |time| time.max(now));
            let mut next = last + 1;
            let mut positions = Vec::new();
            for event in checked {
                if let Some(position) = event.earlier {
                    positions.push(position);
                    continue;
                }
                let scope = scope_now(transaction, event.scope)?;
                transaction.execute(
                    "INSERT INTO records (position, time, id, hash, scope, event)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                    params![
                        next.cast_signed(),
                        time.to_string(),
                        event.id.to_string(),
                        event.hash.to_string(),
                        scope,
                        event.text
                    ],
                )?;
                positions.push(next);
                next += 1;
            }
            if next > last + 1 {
                changed(transaction)?;
            }
            Ok(Outcome::Positioned(positions))
        })
    }

    pub(crate) fn read(
        &self,
        selection: &Selection,
        after: Position,
        limit: usize,
    ) -> Result<Page, StoreError> {
        let mut connection = self.connection();
        let transaction = connection.transaction()?;
        let last = match replica(&transaction)? {
            Some(replica) => replica.through,
            None => head(&transaction)?.0,
        };
        let (matching, mut values) = matching(selection);
        values.push(Column::from(after.cast_signed()));
        values.push(Column::from(i64::try_from(limit).unwrap_or(i64::MAX)));
        let mut statement = transaction.prepare_cached(&format!(
            "SELECT position, time, id, hash, scope, event, remains FROM records
             WHERE ({matching}) AND position > ? ORDER BY position LIMIT ?"
        ))?;
        let mut rows = statement.query(rusqlite::params_from_iter(values))?;
        let mut records = Vec::new();
        while let Some(row) = rows.next()? {
            records.push(record(row)?);
        }
        let through = if records.len() < limit {
            last.max(after)
        } else {
            records.last().map_or(after, |record| record.position)
        };
        Ok(Page { records, through })
    }

    pub(crate) fn wait(&self, seen: Revision, timeout: Duration) -> Result<Revision, StoreError> {
        let deadline = Instant::now() + timeout;
        loop {
            let now = self.connection().query_row(
                "SELECT changes, insertions FROM revision",
                [],
                |row| {
                    Ok(Revision {
                        changes: row.get::<_, i64>(0)?.cast_unsigned(),
                        insertions: row.get::<_, i64>(1)?.cast_unsigned(),
                    })
                },
            )?;
            let left = deadline.saturating_duration_since(Instant::now());
            if now != seen || left.is_zero() {
                return Ok(now);
            }
            std::thread::sleep(POLL.min(left));
        }
    }

    pub(crate) fn apply(&self, effect: &Effect) -> Result<(), StoreError> {
        match effect {
            Effect::Erase { scope, at, remains } => self.erase(*scope, *at, remains),
            Effect::Move { from, to, at } => self.write(|transaction| {
                let (from, to) = (from.to_string(), to.to_string());
                let new = transaction.execute(
                    "INSERT OR IGNORE INTO moves VALUES (?1, ?2, ?3)",
                    params![at.cast_signed(), from, to],
                )?;
                if new == 0 {
                    return Ok(());
                }
                let (below, end) = range_below(&from);
                transaction.execute(
                    "UPDATE records SET scope = ?1 || substr(scope, length(?2) + 1)
                     WHERE scope = ?2 OR (scope > ?3 AND scope < ?4)",
                    params![to, from, below, end],
                )?;
                changed(transaction)
            }),
        }
    }

    fn erase(&self, scope: Scope, at: Position, remains: &Value) -> Result<(), StoreError> {
        let text = canonical_json(remains);
        if parse_json(text.as_bytes()).as_ref() != Ok(remains) {
            return Err(StoreError::Storage(
                "`remains` lies outside the data model".into(),
            ));
        }
        self.write(|transaction| {
            let scope = scope.to_string();
            let (below, end) = range_below(&scope);
            // A repeat must not write `remains` again: a wider erasure may have removed it since.
            let new = transaction.execute(
                "INSERT OR IGNORE INTO erasures VALUES (?1, ?2)",
                params![at.cast_signed(), scope],
            )?;
            if new == 0 {
                return Ok(());
            }
            transaction.execute(
                "UPDATE records SET event = NULL, remains = NULL
                 WHERE (scope = ?1 OR (scope > ?2 AND scope < ?3)) AND position <= ?4",
                params![scope, below, end, at.cast_signed()],
            )?;
            transaction.execute(
                "UPDATE records SET remains = ?1 WHERE position = ?2",
                params![text, at.cast_signed()],
            )?;
            changed(transaction)
        })?;
        self.empty_write_ahead_log()
    }

    // `secure_delete` overwrites the content in the file, but the log still holds the pages as
    // they were. Truncating needs a moment without readers in other processes.
    pub(crate) fn empty_write_ahead_log(&self) -> Result<(), StoreError> {
        let deadline = Instant::now() + BUSY;
        loop {
            let busy: i64 =
                self.connection()
                    .query_row("PRAGMA wal_checkpoint(TRUNCATE)", [], |row| row.get(0))?;
            if busy == 0 {
                return Ok(());
            }
            if Instant::now() >= deadline {
                return Err(StoreError::Storage(
                    "erased content may still stand in the write-ahead log, which another process keeps in use".into(),
                ));
            }
            std::thread::sleep(POLL);
        }
    }

    pub(crate) fn content(&self, hash: &Hash) -> Result<Option<Vec<u8>>, StoreError> {
        Ok(self
            .connection()
            .query_row(
                "SELECT bytes FROM contents WHERE hash = ?1",
                [hash.to_string()],
                |row| row.get(0),
            )
            .optional()?)
    }

    pub(crate) fn keep(&self, content: &[u8]) -> Result<Hash, StoreError> {
        if content.len() > LARGEST_CONTENT {
            return Err(StoreError::Storage(format!(
                "content of {} bytes is larger than {LARGEST_CONTENT}",
                content.len()
            )));
        }
        let hash = Hash::of(content);
        self.connection().execute(
            "INSERT OR IGNORE INTO contents
             VALUES (?1, ?2, EXISTS (SELECT 1 FROM replica))",
            params![hash.to_string(), content],
        )?;
        Ok(hash)
    }
}

// SQLite gives its side files the permissions of the main file, so that one is created first. An
// existing file is not opened: closing it would drop the locks that this process holds on it
// (https://www.sqlite.org/howtocorrupt.html, Section 2.2).
fn create_private(path: &Path) -> Result<(), StoreError> {
    let mut options = std::fs::OpenOptions::new();
    options.append(true).create_new(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    match options.open(path) {
        Err(error) if error.kind() != std::io::ErrorKind::AlreadyExists => {
            Err(StoreError::Storage(format!("{}: {error}", path.display())))
        }
        _ => Ok(()),
    }
}

/// How a file that is no longer the place where positions are given relates to the server.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Stage {
    /// The history is on its way to the server and must not grow meanwhile.
    Leaving,
    /// The file holds the whole history, whatever its reader may read.
    Whole,
    /// The file holds the scopes its reader may read.
    Partial,
}

impl Stage {
    pub(crate) fn name(self) -> &'static str {
        match self {
            Self::Leaving => "leaving",
            Self::Whole => "whole",
            Self::Partial => "partial",
        }
    }
}

pub(crate) struct Replica {
    pub(crate) tenant: Id,
    pub(crate) through: Position,
    pub(crate) stage: Stage,
}

/// What the file says about the server its history lives on, or `None` where it gives the
/// positions itself.
pub(crate) fn replica(transaction: &Transaction<'_>) -> Result<Option<Replica>, StoreError> {
    let row = transaction
        .query_row("SELECT tenant, through, stage FROM replica", [], |row| {
            let text = |index: usize| row.get::<_, String>(index);
            Ok((text(0)?, row.get::<_, i64>(1)?, text(2)?))
        })
        .optional()?;
    row.map(|(tenant, through, stage)| {
        let stage = [Stage::Leaving, Stage::Whole, Stage::Partial]
            .into_iter()
            .find(|known| known.name() == stage);
        Ok(Replica {
            tenant: parsed(&tenant)?,
            through: through.cast_unsigned(),
            stage: stage.ok_or_else(|| damaged("the stage is unknown"))?,
        })
    })
    .transpose()
}

/// Checks a batch against the records of the file: the IDs, the sizes, and the condition.
pub(crate) fn check(
    transaction: &Transaction<'_>,
    batch: &Batch,
) -> Result<Result<Vec<Checked>, Refusal>, StoreError> {
    let mut checked: Vec<Checked> = Vec::new();
    let mut size = 0;
    for event in &batch.events {
        let text = canonical_json(event.document());
        size += text.len();
        if text.len() > LARGEST_EVENT || size > LARGEST_BATCH {
            return Ok(Err(Refusal::TooLarge(event.id())));
        }
        let hash = Hash::of(text.as_bytes());
        let earlier = position_of(transaction, event.id())?;
        let repeated = checked.iter().any(|other| other.id == event.id());
        if repeated || earlier.is_some_and(|(_, known)| known != hash) {
            return Ok(Err(Refusal::IdTaken(event.id())));
        }
        checked.push(Checked {
            id: event.id(),
            scope: event.scope(),
            hash,
            text,
            earlier: earlier.map(|(position, _)| position),
        });
    }
    // A batch that has its positions keeps them, whatever was added since.
    let settled = checked.iter().all(|event| event.earlier.is_some());
    if let Some(condition) = &batch.condition
        && !settled
        && !holds(transaction, condition, &batch.events)?
    {
        return Ok(Err(Refusal::ConditionFailed));
    }
    Ok(Ok(checked))
}

fn prepare(connection: &mut Connection) -> Result<(), StoreError> {
    let unreadable = |message: &str| Err(StoreError::Unreadable(message.into()));
    let transaction = connection
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(|error| match error.sqlite_error_code() {
            Some(rusqlite::ErrorCode::NotADatabase) => {
                StoreError::Unreadable("the file is no database".into())
            }
            _ => error.into(),
        })?;
    let number = |pragma: &str| transaction.pragma_query_value(None, pragma, |row| row.get(0));
    let (application, format): (i64, i64) = (number("application_id")?, number("user_version")?);
    let tables: i64 =
        transaction.query_row("SELECT count(*) FROM sqlite_schema", [], |row| row.get(0))?;
    match (application, format) {
        (APPLICATION, FORMAT) => {}
        (APPLICATION, _) => return unreadable("the file has the format of another version"),
        _ if tables > 0 => return unreadable("the file belongs to another program"),
        _ => {
            transaction.execute_batch(TABLES)?;
            transaction.pragma_update(None, "application_id", APPLICATION)?;
            transaction.pragma_update(None, "user_version", FORMAT)?;
        }
    }
    Ok(transaction.commit()?)
}

pub(crate) fn head(transaction: &Transaction<'_>) -> Result<(Position, Option<Time>), StoreError> {
    let last = transaction
        .query_row(
            "SELECT position, time FROM records ORDER BY position DESC LIMIT 1",
            [],
            |row| Ok((row.get::<_, i64>(0)?, row.get::<_, String>(1)?)),
        )
        .optional()?;
    match last {
        None => Ok((0, None)),
        Some((position, time)) => Ok((position.cast_unsigned(), Some(parsed(&time)?))),
    }
}

pub(crate) fn position_of(
    transaction: &Transaction<'_>,
    id: Id,
) -> Result<Option<(Position, Hash)>, StoreError> {
    transaction
        .query_row(
            "SELECT position, hash FROM records WHERE id = ?1",
            [id.to_string()],
            |row| Ok((row.get::<_, i64>(0)?, row.get::<_, String>(1)?)),
        )
        .optional()?
        .map(|(position, hash)| Ok((position.cast_unsigned(), parsed(&hash)?)))
        .transpose()
}

fn holds(
    transaction: &Transaction<'_>,
    condition: &Condition,
    own: &[Event],
) -> Result<bool, StoreError> {
    let Some(unchanged) = selection_now(transaction, condition)? else {
        return Ok(false);
    };
    let (matching, mut values) = matching(&unchanged);
    values.push(Column::from(condition.after.cast_signed()));
    values.extend(own.iter().map(|event| Column::from(event.id().to_string())));
    let own = vec!["?"; own.len()].join(", ");
    let changed: bool = transaction.query_row(
        &format!(
            "SELECT EXISTS (SELECT 1 FROM records
             WHERE ({matching}) AND position > ? AND id NOT IN ({own}))"
        ),
        rusqlite::params_from_iter(values),
        |row| row.get(0),
    )?;
    Ok(!changed)
}

/// The selection of a condition with the scopes its entries lie in now, or `None` when a move the
/// writer does not know touched one of them.
fn selection_now(
    transaction: &Transaction<'_>,
    condition: &Condition,
) -> Result<Option<Selection>, StoreError> {
    let mut statement =
        transaction.prepare_cached("SELECT old_scope, new_scope FROM moves WHERE position > ?1")?;
    let mut rows = statement.query([condition.after.cast_signed()])?;
    let mut unknown: Vec<Scope> = Vec::new();
    while let Some(row) = rows.next()? {
        for index in [0, 1] {
            unknown.push(parsed(&row.get::<_, String>(index)?)?);
        }
    }
    let Selection::Of(entries) = &condition.unchanged else {
        return Ok(unknown.is_empty().then_some(Selection::All));
    };
    let mut now = Vec::new();
    for entry in entries {
        let (Selected::Only(named) | Selected::Within(named)) = entry;
        let current: Scope = parsed(&scope_now(transaction, *named)?)?;
        let touched = |scope: &Scope| {
            [named, &current]
                .iter()
                .any(|known| known.contains(scope) || scope.contains(known))
        };
        if unknown.iter().any(touched) {
            return Ok(None);
        }
        now.push(match entry {
            Selected::Only(_) => Selected::Only(current),
            Selected::Within(_) => Selected::Within(current),
        });
    }
    Ok(Some(Selection::Of(now)))
}

pub(crate) fn scope_now(transaction: &Transaction<'_>, named: Scope) -> Result<String, StoreError> {
    let mut scope = named.to_string();
    let mut statement = transaction
        .prepare_cached("SELECT old_scope, new_scope FROM moves ORDER BY position, old_scope")?;
    let mut rows = statement.query([])?;
    while let Some(row) = rows.next()? {
        let (old, new): (String, String) = (row.get(0)?, row.get(1)?);
        if let Some(rest) = scope.strip_prefix(&old)
            && (rest.is_empty() || rest.starts_with('/'))
        {
            scope = new + rest;
        }
    }
    Ok(scope)
}

pub(crate) fn changed(transaction: &Transaction<'_>) -> Result<(), StoreError> {
    transaction.execute("UPDATE revision SET changes = changes + 1", [])?;
    Ok(())
}

/// The bounds, both exclusive, between which every scope below a scope sorts.
fn range_below(scope: &str) -> (String, String) {
    // `0` follows `/` in ASCII.
    (format!("{scope}/"), format!("{scope}0"))
}

pub(crate) fn matching(selection: &Selection) -> (String, Vec<Column>) {
    let Selection::Of(entries) = selection else {
        return ("TRUE".into(), Vec::new());
    };
    let mut conditions = vec!["FALSE"];
    let mut values = Vec::new();
    for entry in entries {
        let (Selected::Only(scope) | Selected::Within(scope)) = entry;
        let scope = scope.to_string();
        if matches!(entry, Selected::Within(_)) {
            conditions.push("(scope > ? AND scope < ?)");
            let (below, end) = range_below(&scope);
            values.extend([Column::from(below), Column::from(end)]);
        }
        conditions.push("scope = ?");
        values.push(Column::from(scope));
    }
    (conditions.join(" OR "), values)
}

fn record(row: &Row<'_>) -> Result<Record, StoreError> {
    let text = |index: usize| row.get::<_, String>(index);
    let json = |index: usize| -> Result<Option<Value>, StoreError> {
        row.get::<_, Option<String>>(index)?
            .map(|text| parse_json(text.as_bytes()).map_err(damaged))
            .transpose()
    };
    Ok(Record {
        position: row.get::<_, i64>(0)?.cast_unsigned(),
        time: parsed(&text(1)?)?,
        id: parsed(&text(2)?)?,
        hash: parsed(&text(3)?)?,
        scope: parsed(&text(4)?)?,
        event: json(5)?
            .map(|event| Event::from_value(event).map_err(damaged))
            .transpose()?,
        remains: json(6)?,
    })
}

pub(crate) fn parsed<T: FromStr<Err: std::fmt::Display>>(text: &str) -> Result<T, StoreError> {
    text.parse().map_err(damaged)
}

pub(crate) fn damaged(error: impl std::fmt::Display) -> StoreError {
    StoreError::Unreadable(format!("the file is damaged: {error}"))
}
