//! V1-import-driven owned-patch rendering, comparison, and file-root runtime tests.
#![allow(dead_code, unused_imports)]
#[path = "../../synth_project_v2/tests/support/note_rack_fixture.rs"]
mod canonical_fixture;
#[path = "support/captured_standalone_runtime.rs"]
mod captured_standalone_runtime;
#[path = "support/project_runtime_conversion_limits.rs"]
mod conversion_limits;
#[path = "../../synth_project_v2/tests/support/denormal.rs"]
mod denormal;
#[path = "../../synth_project_v2/tests/support/history_owner_conformance.rs"]
mod history_owner_conformance;
#[path = "../../synth_project_v2/tests/support/module_cases.rs"]
mod module_cases;
#[path = "../../synth_project_v2/tests/support/native_template_runtime_controls.rs"]
mod native_template_runtime_controls;
#[path = "../../synth_project_v2/tests/support/native_template_runtime_host.rs"]
mod native_template_runtime_host;
#[path = "../../synth_project_v2/tests/support/owned_patch_cases.rs"]
mod owned_patch_cases;
#[cfg(feature = "mixed-source-rehearsal")]
#[path = "support/v1_runtime_imports.rs"]
mod runtime_imports;
#[path = "../../synth_project_v2/tests/support/native_package_runtime_protocol.rs"]
mod runtime_protocol;
#[path = "../../synth_project_v2/tests/support/sample_map_fixture.rs"]
mod sample_map_fixture;
// The directory path keeps the renderer's own submodule lookup.
#[path = "../../synth_native_render/src"]
mod native_render {
    pub mod owned_patch;
    pub mod sampler_core_bridge;
}
use native_render::{owned_patch, sampler_core_bridge};
#[path = "../../synth_project_v2/tests/support/standalone_runtime_probe.rs"]
mod standalone_runtime_probe;
#[path = "../../synth_project_v2/tests/support/standalone_template_runtime_probe.rs"]
mod standalone_template_runtime_probe;
#[path = "../../synth_project_v2/tests/support/native_template_runtime_protocol.rs"]
mod template_runtime_protocol;
#[path = "support/v1_cases.rs"]
mod v1_cases;

use synth_core_v2::MidiNote;
use synth_engine_v2::{
    compile::{RenderConfig, compile},
    diagnostics::{CompileError as CoreCompileError, PreparationFault as CorePreparationFault},
    ir::NodeId as CoreNodeId,
    profile::HostProfile,
    publish::PublicationArbiter,
    quantities::{ChannelLayout, MidiNote as EngineMidiNote, PreparedBytes, SampleRate, Velocity},
    render::AudioBlockMut,
    sample::PlayDirection as CoreDirection,
    schedule::{AdmittedCompiledStream, CompiledEventScheduler, CompiledPayload, PlanEvent},
    stream::StreamControl,
    time::{FrameCount, PlanPosition, QUANTUM_FRAMES, SampleTime, StreamAnchor},
};
use synth_project_v2::{
    authoring::{
        AllocationAuthority,
        revision::{OpenInstanceCount, OpenInstanceRegistry, ProjectSnapshot},
    },
    graph::{NodeDefinition, SamplerDefinition},
    sampling::{
        KeyRange, SampleFrame, SampleMap, SampleRegion, SampleZone, SampleZoneSettings,
        SamplingData,
    },
};

fn node(snapshot: &ProjectSnapshot) -> &SamplerDefinition {
    let NodeDefinition::Sampler(node) =
        &snapshot.document().data().master.effects.nodes[0].definition
    else {
        panic!("sampler fixture")
    };
    node
}
fn host() -> HostProfile {
    HostProfile::harness(
        SampleRate::new(44_100.0).unwrap(),
        FrameCount::new(256),
        ChannelLayout::Mono,
    )
    .unwrap()
}
