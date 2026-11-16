//! Trusted limits shared only by the small complete-conversion/runtime fixtures.
#[path = "project_note_limits.rs"]
mod note_limits;
use synth_project_v2::{
    authoring::{
        copy::legacy_modules::{
            connections::LegacyConnectionCount,
            effects::LegacyEffectOrderCount,
            library::instruments::{
                LegacyInstrumentCount,
                mixer::{
                    LegacyReturnCount, LegacyTrackCount,
                    song::{
                        LegacySectionCount,
                        timeline::{LegacyArrangementCount, LegacyNoteCount, LegacyPatternCount},
                    },
                },
            },
        },
        legacy_sample_assets::{
            LegacyMetadataEntryCount, LegacyPcmBytes, LegacyWaveBytes, LegacyWaveLimits,
        },
        saved_metadata::SavedMetadataTagCount,
        saved_mod_pool::*,
        saved_modules::SavedModuleCount,
        saved_note_pool::LegacyNotePoolGraphCount,
    },
    conversion::{
        graph_parts::GraphSourceLimits,
        project::*,
        report::*,
        sample_library::{LibraryLimits, LibrarySampleCount, LibraryWaveLimits},
        sampler::{SamplerMapCount, SamplerResourceLimits, SamplerZoneCount},
        source::*,
    },
};
fn pattern_limits(fields: SourceRecordFieldCount) -> ProjectPatternLimits {
    use synth_project_v2::authoring::{
        copy::legacy_modules::library::instruments::mixer::song::timeline::note_pool::LegacyRetiredStageCount,
        saved_note_config::LegacyNoteConfigEntries,
    };
    ProjectPatternLimits {
        graphs: note_limits::limits(fields),
        automation: SourceAutomationLimits {
            fields,
            lanes: SourceAutomationLaneCount::new(100),
            lanes_per_pattern: SourceAutomationLaneCount::new(100),
            points: SourceAutomationPointCount::new(1000),
            points_per_lane: SourceAutomationPointCount::new(1000),
        },
        fields,
        racks: ProjectRackLimits {
            stages: LegacyRetiredStageCount::new(100),
            stages_per_pattern: LegacyRetiredStageCount::new(100),
            array_entries: LegacyNoteConfigEntries::new(100),
        },
    }
}

fn owner_limits() -> ProjectCensusLimits {
    ProjectCensusLimits {
        instruments: LegacyInstrumentCount::new(100),
        tracks: LegacyTrackCount::new(100),
        patterns: LegacyPatternCount::new(100),
        returns: LegacyReturnCount::new(100),
        sections: LegacySectionCount::new(100),
        note_graphs: LegacyNotePoolGraphCount::new(100),
        mod_graphs: LegacyModGraphCount::new(100),
        total: ProjectOwnerCount::new(100),
    }
}

fn instrument_limits() -> InstrumentPreparationLimits {
    InstrumentPreparationLimits {
        fields: SourceRecordFieldCount::new(100),
        tags: SavedMetadataTagCount::new(100),
        graph: GraphSourceLimits {
            modules: SavedModuleCount::new(100),
            connections: LegacyConnectionCount::new(100),
        },
        effect_order: LegacyEffectOrderCount::new(100),
        groups: ProjectGroupLimits {
            fields: SourceRecordFieldCount::new(100),
            groups: ProjectGroupCount::new(100),
            members: ProjectGroupMemberCount::new(100),
            ports: ProjectExposedPortCount::new(100),
        },
    }
}

fn report_limits() -> ReportLimits {
    ReportLimits {
        entries: ReportEntries::new(20_000),
        encoded_bytes: ReportBytes::new(5_000_000),
        native_capture_bytes: ReportBytes::new(5_000_000),
        native_index_values: JsonValueCount::new(100_000),
        native_index_pointer_bytes: JsonPointerBytes::new(5_000_000),
    }
}
fn mod_grid_limits() -> ProjectModGridLimits {
    ProjectModGridLimits {
        fields: SourceRecordFieldCount::new(100),
        graphs: LegacyModGraphCount::new(100),
        nodes: LegacyModNodeCount::new(100),
        nodes_per_graph: LegacyModNodeCount::new(100),
        edges: LegacyModEdgeCount::new(100),
        edges_per_graph: LegacyModEdgeCount::new(100),
        assignments: LegacyModAssignmentCount::new(100),
        metadata: ProjectModMetadataCount::new(100),
        parameters: LegacyModParameterCount::new(100),
        parameters_per_module: LegacyModParameterCount::new(100),
    }
}
pub fn limits() -> ProjectConversionLimits {
    let fields = SourceRecordFieldCount::new(100);
    ProjectConversionLimits {
        fields,
        census: owner_limits(),
        note_owners: ProjectNoteOwnerLimits {
            fields,
            notes: LegacyNoteCount::new(100),
            notes_per_pattern: LegacyNoteCount::new(100),
        },
        library: LibraryLimits {
            waves: LibraryWaveLimits {
                wave: LegacyWaveLimits {
                    source: LegacyWaveBytes::new(100_000),
                    pcm: LegacyPcmBytes::new(100_000),
                },
                total_pcm: LegacyPcmBytes::new(100_000),
                samples: LibrarySampleCount::new(100),
            },
            metadata_rows: LegacyMetadataEntryCount::new(100),
        },
        sampler: SamplerResourceLimits {
            maps: SamplerMapCount::new(100),
            zones: SamplerZoneCount::new(100),
        },
        instruments: instrument_limits(),
        patterns: pattern_limits(fields),
        arrangement: ProjectArrangementLimits {
            fields,
            placements: LegacyArrangementCount::new(100),
        },
        transport: ProjectTransportLimits {
            fields,
            tempo_changes: ProjectTransportChangeCount::new(100),
            meter_changes: ProjectTransportChangeCount::new(100),
        },
        effects: GlobalEffectLimits {
            fields,
            carriers: GlobalEffectCarrierCount::new(100),
            modules: SavedModuleCount::new(100),
        },
        sends: ProjectSendLimits {
            fields,
            sends: synth_project_v2::authoring::copy::legacy_modules::library::instruments::mixer::LegacySendCount::new(100),
        },
        mod_grids: mod_grid_limits(),
        automation: ProjectAutomationJoinLimits {
            arrangement: ProjectArrangementLimits {
                fields,
                placements: LegacyArrangementCount::new(100),
            },
            clips: ProjectAutomationDerivedCount::new(100),
            tracks: ProjectAutomationDerivedCount::new(100),
            placements: ProjectAutomationDerivedCount::new(100),
        },
        report: report_limits(),
    }
}
