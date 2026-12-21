//! Judges the history of a tenant (`spec/history.md`): whether each event counts, and what
//! follows from those that do.
//!
//! A [`Node`] reads an [`EventStore`](hone_store::EventStore) in the order of the positions,
//! gives every event its [`Verdict`], keeps the state of accounts and layers
//! (`spec/identity.md`, `spec/tenancy.md`), and erases what an accepted deletion demands.
//! Configurations, tickets, documents, and plugins are not judged yet: their events are
//! [`Verdict::Undecided`].

mod judge;
mod layers;
mod node;
mod signature;
mod tenant;
mod verdict;

pub use judge::judge_creation;
pub use node::{Device, Node, View};
pub use signature::{signer, verify_device};
pub use verdict::Verdict;
