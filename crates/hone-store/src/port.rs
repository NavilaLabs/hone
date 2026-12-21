use std::fmt::{Display, Formatter, Result as Written};
use std::time::Duration;

use hone_protocol::{Event, Hash, Id, Scope, Time};
use serde_json::Value;

/// The place of an event in the one order of its tenant, counted from 1 without gaps.
pub type Position = u64;

/// The history of one tenant, as one device or server holds it.
///
/// Calls block. Several threads and several processes may use one history at the same time.
pub trait EventStore: Send + Sync {
    /// Hands over events in order, all or none.
    ///
    /// Submitting an event again that already has a position gives that position.
    ///
    /// # Errors
    ///
    /// Fails when the store cannot be used. A refused batch is an [`Outcome`], not an error.
    fn submit(&self, batch: &Batch) -> Result<Outcome, StoreError>;

    /// The own batches that wait for a position or were refused after [`Outcome::Waiting`], in
    /// the order of submission.
    ///
    /// # Errors
    ///
    /// Fails when the store cannot be used.
    fn unsettled(&self) -> Result<Vec<Unsettled>, StoreError>;

    /// Drops the refused batch that holds an event from [`EventStore::unsettled`]. A batch that
    /// still waits stays.
    ///
    /// # Errors
    ///
    /// Fails when the store cannot be used.
    fn dismiss(&self, event: Id) -> Result<(), StoreError>;

    /// At most `limit` records of a selection after a position, in order.
    ///
    /// # Errors
    ///
    /// Fails when the store cannot be used.
    fn read(
        &self,
        selection: &Selection,
        after: Position,
        limit: usize,
    ) -> Result<Page, StoreError>;

    /// Blocks until the revision is another than `seen` or the time is over, and returns the
    /// current one. Taking the revision before reading misses no change.
    ///
    /// # Errors
    ///
    /// Fails when the store cannot be used.
    fn wait(&self, seen: Revision, timeout: Duration) -> Result<Revision, StoreError>;

    /// Erases or moves scopes. Applying the same effect again changes nothing.
    ///
    /// # Errors
    ///
    /// Fails when the store cannot be used.
    fn apply(&self, effect: &Effect) -> Result<(), StoreError>;

    /// Content by its hash, such as a file of a package, or `None` where the store lacks it.
    ///
    /// # Errors
    ///
    /// Fails when the store cannot be used.
    fn content(&self, hash: &Hash) -> Result<Option<Vec<u8>>, StoreError>;

    /// Stores content and returns its hash.
    ///
    /// # Errors
    ///
    /// Fails when the store cannot be used.
    fn keep(&self, content: &[u8]) -> Result<Hash, StoreError>;
}

/// Events submitted together: all of them get positions, or none.
#[derive(Debug, Clone, PartialEq)]
pub struct Batch {
    /// The events, in order.
    pub events: Vec<Event>,
    /// What must hold when they get their positions.
    pub condition: Option<Condition>,
}

/// Holds while no event other than those of the batch was added to the selection after the
/// position, and no scope of it was moved since. An entry that names the old scope of an earlier
/// move stands for the new one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Condition {
    /// The scopes that must stay as they are.
    pub unchanged: Selection,
    /// The position up to which the writer knows them.
    pub after: Position,
}

/// What became of a batch.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outcome {
    /// The batch is kept and gets positions or a refusal later.
    Waiting,
    /// The position of every event, in the order of the batch.
    Positioned(Vec<Position>),
    /// No event of the batch got a position.
    Refused(Refusal),
}

/// Why a store gives no position. It is no verdict: the rules judge an event only at a position.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Refusal {
    /// Another event with the ID of this one has a position.
    IdTaken(Id),
    /// The condition of the batch does not hold.
    ConditionFailed,
    /// The account may not write this event.
    NotAllowed(Id),
    /// The event is larger than the store accepts.
    TooLarge(Id),
}

/// An own batch without positions.
#[derive(Debug, Clone, PartialEq)]
pub struct Unsettled {
    /// The batch as submitted.
    pub batch: Batch,
    /// Why it was refused, or `None` while it waits.
    pub refusal: Option<Refusal>,
}

/// A choice of scopes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Selection {
    /// Every scope the store holds.
    All,
    /// The scopes of any entry.
    Of(Vec<Selected>),
}

/// An entry of a [`Selection`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Selected {
    /// The scope alone.
    Only(Scope),
    /// The scope and every scope below it.
    Within(Scope),
}

/// An event at its position.
#[derive(Debug, Clone, PartialEq)]
pub struct Record {
    /// The position.
    pub position: Position,
    /// The time of the position, never earlier than that of the position before.
    pub time: Time,
    /// The ID of the event.
    pub id: Id,
    /// The hash of the event's canonical form. It stays when the event is erased.
    pub hash: Hash,
    /// The scope the event lies in now, after every move.
    pub scope: Scope,
    /// The event, or `None` once it is erased.
    pub event: Option<Event>,
    /// What [`Effect::Erase`] left at this position.
    pub remains: Option<Value>,
}

/// Records in the order of their positions.
#[derive(Debug, Clone, PartialEq)]
pub struct Page {
    /// The records.
    pub records: Vec<Record>,
    /// The position up to which the store holds every record of the selection. A position up to
    /// it that is not in `records` lies in other scopes.
    pub through: Position,
}

/// A state of a store, to be compared with another.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Revision {
    pub(crate) changes: u64,
    pub(crate) insertions: u64,
}

impl Revision {
    /// Whether the store still holds every record it held at `earlier`, and every record that came
    /// since lies after those. Otherwise a reader starts again from the beginning.
    #[must_use]
    pub fn continues(&self, earlier: Self) -> bool {
        self.insertions == earlier.insertions
    }
}

/// What an accepted event demands of the store.
#[derive(Debug, Clone, PartialEq)]
pub enum Effect {
    /// Removes the events of a scope and of every scope below it up to a position. Their
    /// positions, IDs, and hashes stay.
    Erase {
        /// The scope.
        scope: Scope,
        /// The last position to erase, of the event that demands it.
        at: Position,
        /// What to keep in place of the events, returned as [`Record::remains`] of that event.
        remains: Value,
    },
    /// Moves the events of a scope and of every scope below it to another scope, unchanged.
    /// Later events that name the old scope lie in the new one as well.
    Move {
        /// The old scope.
        from: Scope,
        /// The new scope.
        to: Scope,
        /// The position of the event that completes the move.
        at: Position,
    },
}

/// Why a store cannot be used.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StoreError {
    /// Reading or writing the file failed.
    Storage(String),
    /// The file is no history this version reads.
    Unreadable(String),
    /// The history lives on a server now, or is on its way there. This file gives no positions.
    HandedOver,
    /// What was asked for is on the server only, which does not answer.
    Unreachable(String),
}

impl Display for StoreError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> Written {
        match self {
            Self::Storage(message) => write!(formatter, "the store failed: {message}"),
            Self::Unreadable(message) => write!(formatter, "no readable history: {message}"),
            Self::HandedOver => formatter.write_str("the history was handed over to a server"),
            Self::Unreachable(message) => write!(formatter, "the server is needed: {message}"),
        }
    }
}

impl std::error::Error for StoreError {}
