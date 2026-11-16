//! Trusted pooled-note limits for small conversion fixtures.
use synth_project_v2::{
    authoring::{
        saved_note_config::LegacyNoteConfigEntries,
        saved_note_pool::{LegacyNotePoolEdgeCount, LegacyNotePoolNodeCount},
    },
    conversion::project::{ProjectNoteGraphLimits, SourceRecordFieldCount},
};
pub fn limits(fields: SourceRecordFieldCount) -> ProjectNoteGraphLimits {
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
