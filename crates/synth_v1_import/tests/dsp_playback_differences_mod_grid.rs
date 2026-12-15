//! Conversion-report tests for global Mod Grid V1-to-V2 DSP execution differences.
#[path = "support/project_mixer_fixture.rs"]
mod mixer_fixture;

use serde_json::json;
use std::collections::BTreeMap;
use synth_sequencer::{ModConnection, ModNodeConfig, ModNodeId, ModuleNode, Song};
use synth_v1_import::{
    authoring::{
        copy::legacy_modules::library::instruments::mixer::song::timeline::LegacyNoteCount,
        saved_mod_pool::*,
    },
    conversion::{catalogue::Catalogue, project::*, report::*, source::*},
};

fn limits() -> ReportLimits {
    ReportLimits {
        entries: ReportEntries::new(1000),
        encoded_bytes: ReportBytes::new(1_000_000),
        native_capture_bytes: ReportBytes::new(1_000_000),
        native_index_values: JsonValueCount::new(100_000),
        native_index_pointer_bytes: JsonPointerBytes::new(1_000_000),
    }
}

fn has_capability(report: &ConversionReport, capability_id: &str) -> bool {
    report.entries().any(|row| {
        matches!(
            row.action(),
            ReportAction::Unqualified { capability, .. } if capability.as_str() == capability_id
        )
    })
}

#[test]
fn mod_grid_tempo_synced_lfo_reports_external_retrigger_difference_only_when_connected() {
    for connected in [false, true] {
        let mut song = Song::new("Mod grid LFO retrigger");
        let _ = song.create_return_bus("Return");
        let id = song.create_mod_graph("Shared");
        let graph = song.mod_graph_mut(id).unwrap();
        graph
            .try_insert_node(
                ModNodeId::new(2),
                ModNodeConfig::Macro(synth_sequencer::mod_grid::MacroNode {
                    name: "Trig".into(),
                    value: synth_core::NormalizedValue::new(0.0),
                }),
            )
            .unwrap();
        graph
            .try_insert_node(
                ModNodeId::new(10),
                ModNodeConfig::Module(ModuleNode {
                    module_type: synth_core::ModuleType::Lfo,
                    params: BTreeMap::from([("tempo_sync".into(), 1.0), ("retrigger".into(), 1.0)]),
                    seed: None,
                }),
            )
            .unwrap();
        if connected {
            graph
                .try_connect(ModConnection::new(
                    ModNodeId::new(2),
                    "out",
                    ModNodeId::new(10),
                    "retrigger",
                ))
                .unwrap();
        }
        let raw = json!({"file_type":"project","version":"1.1","instruments":[],"song":song});
        let mut f = mixer_fixture::Fixture::new(raw, &[], &[0]);
        let (owners, allocation) = reserve_project_note_owners(
            f.owners,
            f.allocation,
            &f.authority,
            ProjectNoteOwnerLimits {
                fields: SourceRecordFieldCount::new(100),
                notes: LegacyNoteCount::new(100),
                notes_per_pattern: LegacyNoteCount::new(100),
            },
        )
        .unwrap();
        f.owners = owners;
        f.allocation = allocation;
        let catalogue = Catalogue::builtin().unwrap();
        let result = prepare_project_mod_grids(
            ProjectModGridContext {
                owners: &f.owners,
                authority: &f.authority,
                catalogue: &catalogue,
                candidate: &f.candidate,
                bindings: &BTreeMap::new(),
                resources: None,
                limits: ProjectModGridLimits {
                    fields: SourceRecordFieldCount::new(100),
                    graphs: LegacyModGraphCount::new(100),
                    nodes: LegacyModNodeCount::new(500),
                    nodes_per_graph: LegacyModNodeCount::new(100),
                    edges: LegacyModEdgeCount::new(500),
                    edges_per_graph: LegacyModEdgeCount::new(100),
                    assignments: LegacyModAssignmentCount::new(100),
                    metadata: ProjectModMetadataCount::new(100),
                    parameters: LegacyModParameterCount::new(500),
                    parameters_per_module: LegacyModParameterCount::new(100),
                },
            },
            &mut f.allocation,
        )
        .unwrap();
        f.candidate.mod_grids = result.graphs;
        f.candidate.editor.layouts.extend(result.layouts);
        let native = f.native();
        assert_eq!(native.data().returns[0].id, f.bus(0));
        let mut builder = ReportBuilder::new_v4(f.capture, &native, &catalogue, limits()).unwrap();
        result.trace.emit_report(&mut builder).unwrap();
        let report = builder.finish().unwrap();
        assert_eq!(
            has_capability(&report, "v1_lfo_tempo_sync_external_retrigger"),
            connected,
            "Mod Grid LFO report must match retrigger connected={connected}"
        );
    }
}
