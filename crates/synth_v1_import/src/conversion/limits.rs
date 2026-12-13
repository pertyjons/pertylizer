//! Application-owned limits for converting untrusted project data. They cover
//! the frozen bundled corpus while bounding graph expansion, source indexing,
//! and diagnostic storage separately. In particular, repeated automation can
//! expand one source lane over many placements, and each converted value may
//! require several report entries. Crossing a grant refuses the import.
use crate::{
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
    use crate::authoring::{
        copy::legacy_modules::library::instruments::mixer::song::timeline::note_pool::LegacyRetiredStageCount,
        saved_note_config::LegacyNoteConfigEntries,
    };
    ProjectPatternLimits {
        graphs: note_graph_limits(fields),
        automation: SourceAutomationLimits {
            fields,
            lanes: SourceAutomationLaneCount::new(10_000),
            lanes_per_pattern: SourceAutomationLaneCount::new(100),
            points: SourceAutomationPointCount::new(100_000),
            points_per_lane: SourceAutomationPointCount::new(100_000),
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
        patterns: LegacyPatternCount::new(10_000),
        returns: LegacyReturnCount::new(100),
        sections: LegacySectionCount::new(100),
        note_graphs: LegacyNotePoolGraphCount::new(100),
        mod_graphs: LegacyModGraphCount::new(100),
        total: ProjectOwnerCount::new(20_000),
    }
}

fn instrument_limits() -> InstrumentPreparationLimits {
    InstrumentPreparationLimits {
        fields: SourceRecordFieldCount::new(100),
        tags: SavedMetadataTagCount::new(100),
        graph: GraphSourceLimits {
            modules: SavedModuleCount::new(1024),
            connections: LegacyConnectionCount::new(10_000),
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
        entries: ReportEntries::new(1_000_000),
        encoded_bytes: ReportBytes::new(256 << 20),
        native_capture_bytes: ReportBytes::new(64 << 20),
        native_index_values: JsonValueCount::new(2_000_000),
        native_index_pointer_bytes: JsonPointerBytes::new(256 << 20),
    }
}
fn mod_grid_limits() -> ProjectModGridLimits {
    ProjectModGridLimits {
        fields: SourceRecordFieldCount::new(100),
        graphs: LegacyModGraphCount::new(100),
        nodes: LegacyModNodeCount::new(4096),
        nodes_per_graph: LegacyModNodeCount::new(4096),
        edges: LegacyModEdgeCount::new(8192),
        edges_per_graph: LegacyModEdgeCount::new(8192),
        assignments: LegacyModAssignmentCount::new(100),
        metadata: ProjectModMetadataCount::new(100),
        parameters: LegacyModParameterCount::new(100),
        parameters_per_module: LegacyModParameterCount::new(100),
    }
}
pub fn project_import_limits() -> ProjectConversionLimits {
    let fields = SourceRecordFieldCount::new(100);
    ProjectConversionLimits {
        fields,
        census: owner_limits(),
        note_owners: ProjectNoteOwnerLimits {
            fields,
            notes: LegacyNoteCount::new(100_000),
            notes_per_pattern: LegacyNoteCount::new(10_000),
        },
        library: LibraryLimits {
            waves: LibraryWaveLimits {
                wave: LegacyWaveLimits {
                    source: LegacyWaveBytes::new(64 << 20),
                    pcm: LegacyPcmBytes::new(128 << 20),
                },
                total_pcm: LegacyPcmBytes::new(256 << 20),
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
            placements: LegacyArrangementCount::new(100_000),
        },
        transport: ProjectTransportLimits {
            fields,
            tempo_changes: ProjectTransportChangeCount::new(100),
            meter_changes: ProjectTransportChangeCount::new(100),
        },
        effects: GlobalEffectLimits {
            fields,
            carriers: GlobalEffectCarrierCount::new(100),
            modules: SavedModuleCount::new(1024),
        },
        sends: ProjectSendLimits {
            fields,
            sends: crate::authoring::copy::legacy_modules::library::instruments::mixer::LegacySendCount::new(100),
        },
        mod_grids: mod_grid_limits(),
        automation: ProjectAutomationJoinLimits {
            arrangement: ProjectArrangementLimits {
                fields,
                placements: LegacyArrangementCount::new(100_000),
            },
            clips: ProjectAutomationDerivedCount::new(10_000),
            tracks: ProjectAutomationDerivedCount::new(10_000),
            placements: ProjectAutomationDerivedCount::new(100_000),
        },
        report: report_limits(),
    }
}

fn note_graph_limits(fields: SourceRecordFieldCount) -> ProjectNoteGraphLimits {
    use crate::authoring::{
        saved_note_config::LegacyNoteConfigEntries,
        saved_note_pool::{LegacyNotePoolEdgeCount, LegacyNotePoolNodeCount},
    };
    ProjectNoteGraphLimits {
        fields,
        nodes: LegacyNotePoolNodeCount::new(100),
        nodes_per_graph: LegacyNotePoolNodeCount::new(100),
        edges: LegacyNotePoolEdgeCount::new(100),
        edges_per_graph: LegacyNotePoolEdgeCount::new(100),
        metadata: LegacyNotePoolNodeCount::new(200),
        configuration_entries: LegacyNoteConfigEntries::new(100),
    }
}
