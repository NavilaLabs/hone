//! The event store of hone (`spec/history.md`, rule 25): the ordered history of one tenant.
//!
//! [`EventStore`] is the port. It gives events a position and hands them out again, and it never
//! interprets them: what an event means, and what must be erased or moved because of it, is told
//! to it. [`Local`] keeps the history in one file and assigns the positions itself.

mod file;
mod local;
mod port;
pub mod wire;

pub use local::Local;
pub use port::{
    Batch, Condition, Effect, EventStore, Outcome, Page, Position, Record, Refusal, Revision,
    Selected, Selection, StoreError, Unsettled,
};
