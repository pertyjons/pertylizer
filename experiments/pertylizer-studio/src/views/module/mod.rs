//! Module controls built from V2's field register.
//!
//! [`field`] describes what a node exposes, [`plan`] decides where each field
//! goes on a card, [`binding`] is the one path from a control to the document
//! and back, and [`build`] turns the three into a card and its tree rows.
mod binding;
mod build;
mod cell;
mod editor;
mod field;
mod number;
mod plan;
mod progressive;
mod routes;
pub(crate) mod script_editor;
#[cfg(test)]
mod tests;

pub(crate) use binding::{FieldSync, Follow, Live};
pub(super) use build::{Links, panel};
pub(crate) use build::{project_parameters, resettable};
pub(crate) use routes::{EditScript, Scope, ShowRoute};
