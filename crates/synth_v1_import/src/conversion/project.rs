//! Whole-project conversion inputs. Owner census has no native allocation or
//! publication authority; construction and protected opening are separate stages.
mod arrangement;
mod automation_join;
mod automation_points;
mod automation_source;
mod automation_targets;
mod census;
mod complete;
mod global_controls;
mod global_effects;
mod groups;
mod instrument_controls;
mod instrument_set;
mod instruments;
mod metadata;
mod mixer_controls;
mod mod_grids;
mod note_owners;
pub mod output_source;
mod outputs;
mod patch_metadata;
mod patch_settings;
mod patterns;
mod placement_window;
mod pool_defaults;
mod records;
mod reservations;
mod return_controls;
mod return_set;
mod sections;
mod sends;
mod sidechain;
mod song_transport;
mod template_metadata;
mod track_controls;
mod track_set;
pub use arrangement::*;
pub use automation_join::*;
pub use automation_points::*;
pub use automation_source::*;
pub use automation_targets::*;
pub use census::*;
pub use complete::*;
pub use global_controls::*;
pub use global_effects::*;
pub use groups::*;
pub use instrument_controls::*;
pub use instrument_set::*;
pub use instruments::*;
pub use metadata::*;
pub use mod_grids::*;
pub use note_owners::*;
pub use outputs::*;
pub use patch_metadata::*;
pub use patch_settings::*;
pub use patterns::*;
pub use records::*;
pub use reservations::*;
pub use return_controls::*;
pub use return_set::*;
pub use sections::*;
pub use sends::*;
pub use sidechain::*;
pub use song_transport::*;
pub use synth_project_v2::authoring::save::{
    FreshProjectRootError, PreparedProjectRoot, prepare_fresh_project_root,
};
pub use template_metadata::*;
pub use track_controls::*;
pub use track_set::*;

pub(crate) use records::{
    graph_field_anchor, graph_field_path, graph_record_fields, graph_unit_variant_path,
};

pub(crate) use groups::convert_unhosted_interfaces;
