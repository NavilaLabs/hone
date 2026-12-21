use std::fmt::{Display, Formatter, Result as Written};
use std::path::Path;

use hone_protocol::{Hash, Id, canonical_json};
use reqwest::Method;
use rusqlite::params;
use serde_json::Value;

use crate::api::{Failure, Http};
use crate::file::{File, Stage, changed, head, parsed, replica};
use crate::port::{Page, Position, Selection, StoreError};
use crate::wire;

/// The size of a part, unless a single event is larger.
const PART: usize = 4 << 20;
/// Why a history was not handed over.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NotHandedOver {
    /// The file cannot be used, or its history lives on a server already.
    Store(StoreError),
    /// Nothing signed.
    Unsigned(String),
    /// The server declined and does not have the history. It stays where it is and can grow again.
    Declined(String),
    /// The connection failed.
    Unreachable {
        /// The reason.
        message: String,
        /// Whether the server may have the history already. The file then gives no positions
        /// until handing over is tried again and either succeeds or is declined.
        open: bool,
    },
}

impl Display for NotHandedOver {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> Written {
        match self {
            Self::Store(error) => error.fmt(formatter),
            Self::Unsigned(message) => write!(formatter, "nothing was signed: {message}"),
            Self::Declined(message) => write!(formatter, "the server declined: {message}"),
            Self::Unreachable {
                message,
                open: false,
            } => write!(formatter, "the server cannot be reached: {message}"),
            Self::Unreachable {
                message,
                open: true,
            } => write!(
                formatter,
                "the connection failed at the end, and the server may have the history already; \
                 hand it over again: {message}"
            ),
        }
    }
}

impl std::error::Error for NotHandedOver {}

impl From<StoreError> for NotHandedOver {
    fn from(error: StoreError) -> Self {
        Self::Store(error)
    }
}

/// Moves the whole history in a file to a server, with its positions and times. Afterwards the
/// file is a copy, to be opened with [`Remote`](crate::Remote).
///
/// `sign` signs a message with an SSH key that the server lets create tenants and returns the
/// signature in the form of the member `account` of an event's signatures.
///
/// # Errors
///
/// Fails as [`NotHandedOver`] says. Trying again is always possible.
pub fn hand_over(
    path: &Path,
    server: &str,
    sign: impl FnOnce(&[u8]) -> Result<Value, String>,
) -> Result<(), NotHandedOver> {
    let file = File::open(path)?;
    let (tenant, already_leaving) = file.leave()?;
    let mut open = already_leaving;
    let result = deliver(&file, server, tenant, sign, &mut open);
    match &result {
        Ok(()) => file.become_copy()?,
        Err(NotHandedOver::Declined(_)) => file.stay()?,
        Err(_) if !open => file.stay()?,
        Err(_) => {}
    }
    result
}

/// Sends everything. `open` is set as soon as the server may have the whole history.
fn deliver(
    file: &File,
    server: &str,
    tenant: Id,
    sign: impl FnOnce(&[u8]) -> Result<Value, String>,
    open: &mut bool,
) -> Result<(), NotHandedOver> {
    let mut parts = Vec::new();
    let mut starts = Vec::new();
    let mut after = 0;
    while let Some((part, through)) = file.part(after)? {
        parts.push(Hash::of(&part));
        starts.push(after);
        after = through;
    }
    let signature =
        sign(&wire::history_message(server, tenant, &parts)).map_err(NotHandedOver::Unsigned)?;
    let announcement = wire::from_announcement(&parts, &signature);
    let http = Http::new(server, tenant).map_err(|message| NotHandedOver::Unreachable {
        message,
        open: *open,
    })?;
    let announced = announcement.to_string().into_bytes();
    let mut answer = ask(&http, Method::POST, announced, *open)?;
    let first = answer["missing"].as_u64().map_or(starts.len(), |missing| {
        usize::try_from(missing).unwrap_or(usize::MAX)
    });
    for (index, after) in starts.iter().enumerate().skip(first) {
        if answer["missing"].as_u64() != Some(index as u64) {
            break;
        }
        let Some((part, _)) = file.part(*after)? else {
            break;
        };
        *open |= index + 1 == starts.len();
        answer = ask(&http, Method::PUT, part, *open)?;
    }
    if answer["complete"] == Value::Bool(true) {
        return Ok(());
    }
    Err(NotHandedOver::Unreachable {
        message: "the server's answer is not understood".into(),
        open: *open,
    })
}

/// Runs on a thread of its own, because the caller may be inside a runtime.
fn ask(http: &Http, method: Method, body: Vec<u8>, open: bool) -> Result<Value, NotHandedOver> {
    let answer = std::thread::scope(|scope| {
        let request = scope.spawn(|| {
            tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
                .map_err(|error| Failure::Unreachable(error.to_string()))?
                .block_on(http.json(method, "history", body))
        });
        request
            .join()
            .unwrap_or_else(|_| Err(Failure::Unreachable("the request failed".into())))
    });
    answer.map_err(|failure| match failure {
        // Once the server may have the history, only these two say that it does not.
        Failure::Declined(ref code, _)
            if !open || matches!(code.as_str(), "tenant-exists" | "rejected") =>
        {
            NotHandedOver::Declined(failure.to_string())
        }
        _ => NotHandedOver::Unreachable {
            message: failure.to_string(),
            open,
        },
    })
}

impl File {
    /// Ends giving positions. Returns the tenant, and whether that had happened before.
    fn leave(&self) -> Result<(Id, bool), StoreError> {
        self.write(|transaction| {
            if let Some(known) = replica(transaction)? {
                return if known.stage == Stage::Leaving {
                    Ok((known.tenant, true))
                } else {
                    Err(StoreError::HandedOver)
                };
            }
            let (through, _) = head(transaction)?;
            if through == 0 {
                return Err(StoreError::Unreadable("the history is empty".into()));
            }
            let tenant: String =
                transaction.query_row("SELECT id FROM records WHERE position = 1", [], |row| {
                    row.get(0)
                })?;
            transaction.execute(
                "INSERT INTO replica VALUES (?1, ?2, ?3)",
                params![tenant, through.cast_signed(), Stage::Leaving.name()],
            )?;
            Ok((parsed(&tenant)?, false))
        })
    }

    /// Gives positions again.
    fn stay(&self) -> Result<(), StoreError> {
        self.write(|transaction| {
            transaction.execute(
                "DELETE FROM replica WHERE stage = ?1",
                [Stage::Leaving.name()],
            )?;
            Ok(())
        })
    }

    fn become_copy(&self) -> Result<(), StoreError> {
        self.write(|transaction| {
            transaction.execute("UPDATE replica SET stage = ?1", [Stage::Whole.name()])?;
            transaction.execute("UPDATE contents SET outgoing = 1", [])?;
            changed(transaction)
        })
    }

    /// The next part of the history after a position and the position it reaches. The same
    /// history has the same parts.
    fn part(&self, after: Position) -> Result<Option<(Vec<u8>, Position)>, StoreError> {
        let (mut records, mut through, mut size) = (Vec::new(), after, 0);
        while size < PART {
            let Some(record) = self.read(&Selection::All, through, 1)?.records.pop() else {
                break;
            };
            // Beside the event a record has members of a few hundred bytes.
            size += 500;
            if let Some(event) = &record.event {
                size += canonical_json(event.document()).len();
            }
            through = record.position;
            records.push(record);
        }
        Ok((!records.is_empty()).then(|| {
            let page = Page { records, through };
            (
                canonical_json(&wire::from_page(&page)).into_bytes(),
                through,
            )
        }))
    }
}
