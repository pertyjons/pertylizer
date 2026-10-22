//! Canonical authoring data for Core V2, independent of runtime and frontends.
//!
//! This crate is experimental and has no shipping consumer. Its unfinished root
//! integrates the reviewed identity, tuning and sampling foundations; the full
//! project schema and acceptance checks remain Phase 10A work.

pub mod assets;
pub mod authoring;
pub mod automation;
pub mod document;
pub mod editor;
pub mod graph;
pub mod identity;
pub mod identity_table;
pub mod mod_matrix;
pub mod native;
pub mod note_arpeggiator;
pub mod note_clock;
pub mod note_controls;
pub mod note_generation;
pub mod note_grid;
pub mod note_intervals;
pub mod note_placement_clock;
mod note_random;
pub mod note_script;
mod note_script_math;
pub mod note_shaping;
pub mod note_sources;
pub mod note_transforms;
pub mod notes;
pub mod occurrence;
pub mod patterns;
pub mod sampling;
mod schema;
pub mod script_parameters;
pub mod scripts;
pub mod timeline;
pub mod transport;
pub mod tuning;
pub mod values;
