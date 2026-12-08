//! The actual inactive Script request map retains intent, despite execution loss.
use super::*;
use crate::conversion::{catalogue::Catalogue, report::*, source::*};
use synth_project_v2::{
    authoring::AllocationAuthority,
    format::FormatReadLimits,
    json::CanonicalJsonDepth,
    mod_grid::{
        ModGridCandidate, ModGridConfig, ModGridDefinition, ModGridNode, ModGridScope,
        ModGridVersion,
    },
};

#[test]
fn retained_inactive_requests_distinguish_direct_execution_loss_from_whole_value_loss() {
    for whole_value_fault in [false, true] {
        let source = Arc::new(
            SourceCapture::plain(
                br#"{"file_type":"project","version":"1.1","params":{"Amount":0.75}}"#,
                CaptureLimits {
                    members: SourceMemberCount::new(1),
                    names: SourceNameBytes::new(100),
                    payload: SourcePayloadBytes::new(100_000),
                    values: JsonValueCount::new(1000),
                    pointers: JsonPointerBytes::new(100_000),
                    depth: CanonicalJsonDepth::MAX,
                    primary: FormatReadLimits::DEFAULT,
                },
            )
            .unwrap(),
        );
        let body = ProjectSourceRecord::capture(
            Arc::clone(source.primary()),
            JsonPointer::root(),
            ProjectRecordKind::ModModule,
            SourceRecordFieldCount::new(100),
        )
        .unwrap();
        let (mut data, assets) = crate::canonical_test_fixture::fixture();
        let authority = AllocationAuthority::open(data.allocation.clone());
        let mut batch = authority.begin();
        let graph = batch.allocate().unwrap();
        let node = batch.allocate().unwrap();
        let state = batch.allocate().unwrap();
        let trace =
            ModScriptTrace::prepare(&body, node, state, LegacyModParameterCount::new(100)).unwrap();
        let definition = trace.definition();
        data.mod_grids.push(
            ModGridDefinition::try_from(ModGridCandidate {
                version: ModGridVersion,
                id: graph,
                name: "Inactive requests".into(),
                description: String::new(),
                color: None,
                scope: ModGridScope::Global,
                assigned_tracks: vec![],
                nodes: vec![ModGridNode {
                    id: node,
                    description: String::new(),
                    config: ModGridConfig::Module {
                        definition: Box::new(definition),
                        seed: None,
                    },
                }],
                edges: vec![],
            })
            .unwrap(),
        );
        data.allocation = batch.candidate_snapshot(&authority).unwrap();
        let native = data.validate(&assets).unwrap();
        let catalogue = Catalogue::builtin().unwrap();
        let mut report = ReportBuilder::new_complete_project(
            Arc::clone(&source),
            &native,
            &catalogue,
            ReportLimits {
                entries: ReportEntries::new(100),
                encoded_bytes: ReportBytes::new(100_000),
                native_capture_bytes: ReportBytes::new(100_000),
                native_index_values: JsonValueCount::new(10_000),
                native_index_pointer_bytes: JsonPointerBytes::new(100_000),
            },
        )
        .unwrap();
        for stage in [
            ProjectReportStage::Library,
            ProjectReportStage::Instruments,
            ProjectReportStage::Returns,
            ProjectReportStage::Tracks,
            ProjectReportStage::Sections,
            ProjectReportStage::Patterns,
            ProjectReportStage::Arrangement,
            ProjectReportStage::Metadata,
            ProjectReportStage::Transport,
            ProjectReportStage::Globals,
            ProjectReportStage::Effects,
            ProjectReportStage::Sends,
            ProjectReportStage::ModGrids,
            ProjectReportStage::Root,
        ] {
            report.complete_project_stage(stage).unwrap();
        }
        for path in ["/file_type", "/version"] {
            report
                .record_interpreted(
                    JsonPointer::parse(path.into()).unwrap(),
                    ReportAction::Omitted {
                        reason: Omission::UnsupportedKind,
                    },
                )
                .unwrap();
        }
        trace
            .emit(
                &mut report,
                graph,
                "/mod_grids/0/nodes/0/config/module/definition",
            )
            .unwrap();
        if whole_value_fault {
            // Reclassify the real compound's execution loss as a full loss of its
            // contents. The native retained child makes the resulting claim false.
            report
                .omit_interpreted_value(
                    JsonPointer::parse("/params".into()).unwrap(),
                    Omission::SourceIgnored,
                )
                .unwrap();
        }
        let report = report.finish().unwrap();
        assert!(
            report
                .entries()
                .any(|entry| entry.path().as_str() == "/params/Amount"
                    && entry.native_json() == Some("0.75")
                    && matches!(entry.action(), ReportAction::Normalized { .. }))
        );
        assert!(
            report
                .entries()
                .any(|entry| entry.path().as_str() == "/params"
                    && matches!(
                        entry.action(),
                        ReportAction::Omitted {
                            reason: Omission::SourceIgnored
                        }
                    ))
        );
        let falsely_dropped_child = report.entries().any(|entry| {
            entry.path().as_str() == "/params/Amount"
                && matches!(
                    entry.action(),
                    ReportAction::Omitted {
                        reason: Omission::DependentOmission
                    }
                )
        });
        assert_eq!(falsely_dropped_child, whole_value_fault);
    }
}
