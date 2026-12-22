//! The configuration of hone (`spec/configuration.md`, `spec/plugins.md`, `spec/data.md`):
//! packages read from their files, the profile of JSON Schemas, resolving the configuration of a
//! ticket, and judging a layer's new configuration.
//!
//! A [`Package`] is read from a [`Tree`] of files or from the store by its tree hash.
//! [`resolve`] computes a [`Resolution`] from [`Layers`]; [`judge`] and [`judge_approval`] judge
//! `layer.configured` and `package.approved`, failing with a [`Failure`]. A [`Schema`] evaluates
//! the JSON Schemas configurations and manifests carry.

mod consistency;
mod effective;
mod failure;
mod judge;
mod merge;
mod node;
mod package;
mod pattern;
mod resolve;
mod schema;
mod shape;
mod tree;

pub use failure::{Code, Failure};
pub use judge::{Context, Standing, judge, judge_approval};
pub use package::{Kind, Package, Plugin, Unreadable};
pub use resolve::{Conflict, Layer, Layers, Resolution, resolve};
pub use schema::Schema;
pub use tree::Tree;
