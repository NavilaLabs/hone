//! The data of the hone protocol (`spec/data.md`, `spec/history.md`): what every node reads and
//! writes the same way, without any state.
//!
//! [`parse_json`] and [`parse_yaml`] read data, [`canonical_json`] writes its canonical form, and
//! [`Hash`] identifies it. [`Id`], [`Time`], and [`Scope`] are the building blocks of an
//! [`Event`]. [`check_schema`] checks data against the schemas of the protocol.

mod canonical;
mod event;
mod hash;
mod id;
mod json;
mod schema;
mod scope;
mod time;
mod yaml;

pub use canonical::canonical_json;
pub use event::{Event, InvalidEvent};
pub use hash::Hash;
pub use id::Id;
pub use json::{JsonError, parse_json};
pub use schema::check_schema;
pub use scope::{Part, Scope};
pub use time::Time;
pub use yaml::{YamlProfileError, parse_yaml};

/// A text that is not in the form of the type it was read as.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Malformed {
    /// The name of the type.
    pub expected: &'static str,
    /// The text.
    pub found: String,
}

impl std::fmt::Display for Malformed {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(formatter, "`{}` is no {}", self.found, self.expected)
    }
}

impl std::error::Error for Malformed {}
