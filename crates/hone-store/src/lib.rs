//! The event store of hone (`spec/history.md`, rule 25): the ordered history of one tenant.
//!
//! [`EventStore`] is the port. It gives events a position and hands them out again, and it never
//! interprets them: what an event means, and what must be erased or moved because of it, is told
//! to it. [`Local`] keeps the history in one file and assigns the positions itself. [`Remote`]
//! keeps a copy of what one device may read of a history on a server. [`hand_over`] moves a
//! history from the first to the second, and [`Arrival`] is its other end.

mod api;
mod arrival;
mod departure;
mod file;
mod local;
mod outbox;
mod port;
mod remote;
mod replica;
pub mod wire;

pub use api::Access;
pub use arrival::Arrival;
pub use departure::{NotHandedOver, hand_over};
pub use local::Local;
pub use port::{
    Batch, Condition, Effect, EventStore, Outcome, Page, Position, Record, Refusal, Revision,
    Selected, Selection, StoreError, Unsettled,
};
pub use remote::{Connection, Remote};
