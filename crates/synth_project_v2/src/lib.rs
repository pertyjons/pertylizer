//! Canonical authoring data for Core V2, independent of runtime and frontends.
//!
//! This crate is experimental and has no shipping consumer. The canonical root
//! integrates identity, graph, timeline, sampling, tuning and editor ownership.
//! Application services, packaged files and the product V1 converter are separate
//! later-phase consumers of these plain authored snapshots.

#[cfg(test)]
extern crate self as synth_project_v2;
#[cfg(test)]
#[path = "../tests/support/note_rack_fixture.rs"]
mod canonical_test_fixture;

pub mod assets;
pub mod authoring;
pub mod automation;
pub mod document;
pub mod editor;
pub mod graph;
pub mod identity;
pub mod identity_table;
pub mod json;
pub mod mod_grid;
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
pub mod parameter_reference;
pub mod patterns;
pub mod sampling;
mod schema;
pub mod script_bindings;
pub mod script_parameters;
pub mod scripts;
pub mod snapshot_storage;
pub mod timeline;
pub mod transport;
pub mod tuning;
pub mod values;

pub mod placement_source;
