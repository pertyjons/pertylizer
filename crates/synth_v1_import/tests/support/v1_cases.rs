//! V1-import-driven owned-patch cases mounted under `v1_owned_patch_bridge`.
use super::*;
use crate::owned_patch::{MixPolicy, NativeLimits, SourcePassCount};
use crate::owned_patch_cases::{
    application, capture, compile, fixture, limits, profile, render, render_at, render_partitioned,
    requests,
};
use serde_json::json;
use synth_core_v2::DeviceSampleRate;
use synth_engine_v2::{
    logical::{DerivedNodeRole, LogicalNodeIdentity, ProjectNamespace as CoreNamespace},
    quantities::{EdgeCount, NodeCount, SamplerSelectionWork, SamplerZoneCount},
    sample::selection::SelectionLimits,
    schedule::exact::notes::{ExactNoteBuildLimits, ExactNoteEventCount},
    tempo::projection::{ProjectionInputCount, ProjectionLimits, ProjectionWork},
};
use synth_project_v2::{
    assets::{CanonicalAsset, PcmShape, SourceChannelCount, SourceFrameCount, SourceSampleRate},
    authoring::AllocationBatch,
    automation::SongTick,
    document::{InstrumentInstance, ProjectCandidate, Track},
    graph::{GraphDefinition, GraphEdge, GraphEndpoint, GraphNode},
    identity::{ChannelId, EdgeId, GraphId, InstrumentId, NodeId, PatchId, PersistentId},
    note_clock::NoteClockSegmentCount,
    note_grid::NoteGridAnalysisLimits,
    note_sources::NoteSourceCount,
    note_transforms::{NoteMaterialCount, NoteTransformLimits, NoteTransformWork},
    notes::{ClipTick, NoteVelocity, TickSpan},
    occurrence::{PlacementPass, TransportPass},
    placement_source::PlacementSourceRequest,
    sampling::{SampleAsset, SampleZoneSettings},
    values::PortKey,
};
use synth_v1_import::authoring::{
    copy::{
        legacy_modules::{
            LegacyModulesPlanExt,
            library::{
                LegacyLibraryPlanExt,
                batch::LegacyBatchPlanExt,
                instruments::{
                    LegacyInstrumentsPlanExt,
                    mixer::{
                        LegacyMixerPlanExt,
                        song::{
                            LegacySongPlanExt,
                            timeline::{LegacyTimelinePlanExt, note_pool::LegacyNotePoolPlanExt},
                        },
                    },
                },
            },
        },
        legacy_sampler::LegacySamplerPlanExt,
    },
    saved_legacy_project::{LegacyProjectImportExt, LegacyProjectOpenExt},
};

fn mint<I: PersistentId>(batch: &mut AllocationBatch) -> I {
    batch.allocate().unwrap()
}
fn endpoint(node: NodeId, port: &str) -> GraphEndpoint {
    GraphEndpoint {
        node,
        port: PortKey::try_from(port.to_owned()).unwrap(),
    }
}

#[path = "owned_patch_comparison.rs"]
mod comparison;
#[path = "converted_sampler_graph.rs"]
mod converted_sampler_graph;
#[path = "owned_patch_effect_cases.rs"]
mod effect_cases;
#[path = "owned_patch_modulation_cases.rs"]
mod modulation_cases;
#[path = "owned_patch_native_dsp.rs"]
mod native_dsp;
#[path = "owned_patch_note_corpus.rs"]
mod note_corpus;
#[path = "owned_patch_parameter_domains.rs"]
mod parameter_domains;
#[path = "owned_patch_subtractive.rs"]
mod subtractive;
#[path = "owned_patch_voice_cases.rs"]
mod voice_cases;
