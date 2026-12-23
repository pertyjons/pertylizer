//! Full matrix owner/role identity beside actual immutable Core modulation records.
mod identity;
mod routes;
mod targets;
use super::*;
pub use identity::{LoweredModulation, ModGridTargetIdentity, NativeModulationIdentity};
#[cfg(test)]
use routes::stable_sort_routes;
pub(super) use routes::{Route, RouteSource, RouteStorageQuote, routes};
use synth_engine_v2::ir::{IrModulation, ModulationDepth, ModulationUnit, ParameterId, parameters};
use synth_engine_v2::script::ParameterRead;
use synth_project_v2::choices::MacroSource;
use synth_project_v2::mod_matrix::{ModMatrixPosition, ModulationParameterLayer, ModulationSource};
use synth_project_v2::parameter_reference::ParameterSelector;
use synth_project_v2::scripts::{ScriptDefinition, ScriptDomain};
#[cfg(test)]
use targets::native_key;
pub(super) use targets::resolve_parameter_target;

/// Modulation depth scales (at unity control amount) for the native
/// owned-patch modulation matrix targets.
pub const CUTOFF_MOD_SEMITONES: f32 = 48.0;
pub(crate) const PITCH_MOD_SEMITONES: f32 = 1.0;
pub(crate) const DETUNE_MOD_SEMITONES: f32 = 1.0;
pub(crate) const FREQUENCY_MOD_SEMITONES: f32 = 12.0;
pub(crate) const LFO_RATE_MOD_SEMITONES: f32 = 48.0;
pub(crate) const AMP_LEVEL_MOD_DECIBELS: f32 = 24.0;
pub(crate) const SAMPLER_LEVEL_MOD_DECIBELS: f32 = 24.0;
pub(crate) const SAMPLER_PITCH_MOD_SEMITONES: f32 = 12.0;

pub(super) fn is_control_modulation_source(def: &NodeDefinition) -> bool {
    matches!(
        def,
        NodeDefinition::Lfo(_)
            | NodeDefinition::Envelope(_)
            | NodeDefinition::Mseg(_)
            | NodeDefinition::KineticModulator(_)
            | NodeDefinition::EnvelopeFollower(_)
            | NodeDefinition::DriftGenerator(_)
            | NodeDefinition::ChaoticOsc(_)
            | NodeDefinition::Euclidean(_)
            | NodeDefinition::RandomGates(_)
            | NodeDefinition::TuringMachine(_)
            | NodeDefinition::BeatDetector(_)
            | NodeDefinition::PitchTracker(_)
    ) || matches!(def, NodeDefinition::Script(script) if script.domain() == ScriptDomain::Control)
}
pub(super) fn map_parameter_layer(layer: ModulationParameterLayer) -> ParameterRead {
    match layer {
        ModulationParameterLayer::Base => ParameterRead::Base,
        ModulationParameterLayer::Automated => ParameterRead::Automated,
        ModulationParameterLayer::PreviousResolved => ParameterRead::PreviousResolved,
    }
}

#[cfg(test)]
#[path = "../../../synth_project_v2/tests/support/owned_patch_modulation_original.rs"]
pub(super) mod original;
#[cfg(test)]
#[path = "../../../synth_project_v2/tests/support/owned_patch_route_storage_tests.rs"]
mod storage_tests;
