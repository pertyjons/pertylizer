//! Real source graphs sharing the node/resource fixtures in the parent test.
use super::*;
use synth_project_v2::{
    editor::{EditorLayoutScope, EditorLayoutVersion, GraphLayout, ModuleGroup},
    format::package::{DecodedPackage, ValidatedPackage},
    graph::GraphDefinition,
    standalone::{
        PackageResources, PresetCandidate, TemplateCandidate, TemplateMetadata, TemplateOrigin,
    },
};
use synth_v1_import::{
    authoring::{
        copy::legacy_modules::connections::LegacyConnectionCount, saved_modules::SavedModuleCount,
    },
    conversion::{graph_parts::*, report::*},
};
#[path = "../../../synth_project_v2/tests/support/note_rack_fixture.rs"]
mod native_fixture;

fn graph_limits() -> GraphSourceLimits {
    GraphSourceLimits {
        modules: SavedModuleCount::new(20),
        connections: LegacyConnectionCount::new(20),
    }
}
fn graph_report_limits() -> ReportLimits {
    ReportLimits {
        entries: ReportEntries::new(100),
        encoded_bytes: ReportBytes::new(100_000),
        native_capture_bytes: ReportBytes::new(100_000),
        native_index_values: JsonValueCount::new(10000),
        native_index_pointer_bytes: JsonPointerBytes::new(100_000),
    }
}
fn root(selected: u64) -> serde_json::Value {
    serde_json::json!({"name":"Actual captured graph", "modules":[
        {"id":"sam-1","type":"sampler","position":{"x":1.0,"y":2.0},
            "parameters":{"sample_select":{"sample_id":7},"velocity_sensitivity":{"sample_id":selected},"level":0.25}},
        {"id":"amp-1","type":"amplifier","position":{"x":12.0,"y":34.0},"parameters":{"level":0.375}},
        {"id":"amp-2","type":"amplifier","position":{"x":56.0,"y":78.0},"parameters":{"level":0.5}},
        {"id":"dly-1","type":"delay","position":{"x":90.0,"y":12.0},"parameters":{}}
    ],"connections":[
        {"from":["sam-1","out"],"to":["amp-1","in"]},
        {"from":["amp-1","left"],"to":["amp-2","in_l"]}
    ]})
}
enum Parts {
    Patch(GraphParts),
    Template(UnhostedGraphParts),
}
impl Parts {
    fn bindings(&self) -> &GraphBindings {
        match self {
            Self::Patch(parts) => &parts.bindings,
            Self::Template(parts) => &parts.bindings,
        }
    }
    fn graph(&self) -> &GraphDefinition {
        match self {
            Self::Patch(parts) => &parts.voice,
            Self::Template(parts) => &parts.graph,
        }
    }
    fn positions(&self) -> &[synth_project_v2::editor::NodeLayout] {
        match self {
            Self::Patch(parts) => &parts.positions,
            Self::Template(parts) => &parts.positions,
        }
    }
}

#[test]
fn duplicate_sampler_addresses_are_omitted_before_reference_replay() {
    for kind in [
        StandaloneSourceKind::Patch,
        StandaloneSourceKind::GroupTemplate,
    ] {
        let mut source = root(8);
        let duplicate = source["modules"][0].clone();
        source["modules"].as_array_mut().unwrap().push(duplicate);
        let (capture, mut library, authority) = fixture_source(kind, &source, &[]);
        let (parts, trace, scope) = stage(kind, Arc::clone(&capture), &mut library, &authority);
        assert_eq!(
            parts
                .bindings()
                .resolve(capture.source().primary(), &JsonPointer::root(), "sam-1")
                .unwrap(),
            ModuleResolution::Omitted
        );
        assert!(trace.standalone_sampler_nodes().is_empty());
        assert_eq!(parts.graph().edges.len(), 1);
        assert_eq!(
            parts.graph().nodes.len(),
            2 + usize::from(kind == StandaloneSourceKind::GroupTemplate)
        );
        let projection = scope
            .project_resources(&library, trace.standalone_sampler_nodes(), &authority)
            .unwrap();
        assert!(projection.sampling().maps().is_empty());
        assert_eq!(projection.assets().iter().count(), 0);
    }
}

fn try_entry(
    kind: StandaloneSourceKind,
    capture: Arc<StandaloneSamplerCapture>,
    bindings: Arc<SamplerMapBindings>,
    allocation: synth_project_v2::authoring::AllocationBatch,
    authority: &AllocationAuthority,
) -> Result<(), GraphConversionError> {
    let catalogue = Catalogue::builtin().unwrap();
    match kind {
        StandaloneSourceKind::Patch => convert_standalone_patch_graphs(
            capture,
            bindings,
            &catalogue,
            allocation,
            authority,
            graph_limits(),
        )
        .map(|_| ()),
        StandaloneSourceKind::GroupTemplate => convert_standalone_template_graph(
            capture,
            bindings,
            &catalogue,
            allocation,
            authority,
            graph_limits(),
        )
        .map(|_| ()),
    }
}

#[test]
fn graph_entries_refuse_wrong_source_foreign_capture_and_sibling_foreign_or_stale_batch() {
    for kind in [
        StandaloneSourceKind::Patch,
        StandaloneSourceKind::GroupTemplate,
    ] {
        let (capture, library, mut authority) = fixture_source(kind, &root(8), &[]);
        let wrong_kind = match kind {
            StandaloneSourceKind::Patch => StandaloneSourceKind::GroupTemplate,
            StandaloneSourceKind::GroupTemplate => StandaloneSourceKind::Patch,
        };
        assert!(matches!(
            try_entry(
                wrong_kind,
                Arc::clone(&capture),
                Arc::clone(&library.bindings),
                authority.begin(),
                &authority
            ),
            Err(GraphConversionError::SourceContext)
        ));
        assert!(matches!(
            try_entry(
                kind,
                Arc::clone(&capture),
                Arc::clone(&library.bindings),
                authority.begin(),
                &authority
            ),
            Err(GraphConversionError::Sampler(SamplerError::LibraryContext))
        ));
        let foreign = AllocationAuthority::open(AllocationState::new(
            ProjectNamespace::from_bytes([185; 16]),
        ));
        assert!(matches!(
            try_entry(
                kind,
                Arc::clone(&capture),
                Arc::clone(&library.bindings),
                foreign.begin(),
                &foreign
            ),
            Err(GraphConversionError::Sampler(SamplerError::LibraryContext))
        ));
        let (other_capture, other_library, other_authority) = fixture_source(kind, &root(8), &[]);
        assert_eq!(
            capture.source().primary().text(),
            other_capture.source().primary().text()
        );
        assert!(!Arc::ptr_eq(&capture, &other_capture));
        assert!(matches!(
            try_entry(
                kind,
                Arc::clone(&capture),
                Arc::clone(&other_library.bindings),
                other_library.allocation,
                &other_authority
            ),
            Err(GraphConversionError::Sampler(SamplerError::LibraryContext))
        ));
        let snapshot = authority.snapshot().clone();
        authority.restore(&snapshot).unwrap();
        assert!(matches!(
            try_entry(
                kind,
                capture,
                Arc::clone(&library.bindings),
                library.allocation,
                &authority
            ),
            Err(GraphConversionError::Sampler(SamplerError::Allocation(
                synth_project_v2::identity::AllocationError::StaleBatch
            )))
        ));
    }
}
fn stage(
    kind: StandaloneSourceKind,
    capture: Arc<StandaloneSamplerCapture>,
    library: &mut SamplerLibrary,
    authority: &AllocationAuthority,
) -> (Parts, GraphTrace, StandaloneSamplerGraph) {
    let catalogue = Catalogue::builtin().unwrap();
    let batch = std::mem::replace(&mut library.allocation, authority.begin());
    match kind {
        StandaloneSourceKind::Patch => {
            let result = convert_standalone_patch_graphs(
                capture,
                Arc::clone(&library.bindings),
                &catalogue,
                batch,
                authority,
                graph_limits(),
            )
            .unwrap();
            library.allocation = result.allocation;
            let GraphConversionOutcome::Retained { parts, trace } = result.outcome else {
                panic!("retained patch graphs")
            };
            (Parts::Patch(*parts), trace, result.samplers)
        }
        StandaloneSourceKind::GroupTemplate => {
            let result = convert_standalone_template_graph(
                capture,
                Arc::clone(&library.bindings),
                &catalogue,
                batch,
                authority,
                graph_limits(),
            )
            .unwrap();
            library.allocation = result.allocation;
            let GraphConversionOutcome::Retained { parts, trace } = result.outcome else {
                panic!("retained template graph")
            };
            (Parts::Template(*parts), trace, result.samplers)
        }
    }
}
fn native_body(
    parts: Parts,
    projection: StandaloneSamplerProjection,
    library: &mut SamplerLibrary,
    authority: &AllocationAuthority,
) -> ValidatedPackage {
    let (sampling, assets) = projection.into_parts();
    match parts {
        Parts::Patch(parts) => {
            let instrument: synth_project_v2::document::InstrumentInstance = serde_json::from_value(serde_json::json!({
                "id":library.allocation.allocate::<synth_project_v2::identity::InstrumentId>().unwrap(),
                "name":"Native graph fixture","description":"","category":"uncategorized","color":null,
                "performance":{"midi_channel":{"omni":{}},"key_range":{"low":0,"high":127},"transpose":0.0,
                    "max_voices":2,"allocation_mode":"polyphonic","stealing_strategy":"none","oversampling":"one",
                    "unison_detune":0.0,"unison_spread":0.0,"velocity_amp_sensitivity":1.0,"velocity_filter_sensitivity":0.0,
                    "tuning":{"kind":"project_default"},"preview_octave":0,"glide_override":null,"sidechain":null},
                "trim":1.0,"patch":{"id":library.allocation.allocate::<synth_project_v2::identity::PatchId>().unwrap(),
                    "metadata":{"name":"Native graph fixture","version":"1","description":null,"notes":null,"author":null,"color":null,"tags":[]},
                    "graph":parts.voice,"output_trim":1.0},
                "channel":{"id":library.allocation.allocate::<synth_project_v2::identity::ChannelId>().unwrap(),
                    "mix":{"volume":1.0,"pan":0.0,"mute":false},"insert_order":parts.effects.nodes.iter().map(|node| node.id).collect::<Vec<_>>(),
                    "inserts":parts.effects}
            })).unwrap();
            let layout = GraphLayout {
                version: EditorLayoutVersion,
                id: library.allocation.allocate().unwrap(),
                scope: EditorLayoutScope::Instrument {
                    instrument: instrument.id,
                },
                nodes: parts.positions,
                groups: vec![],
                viewport: None,
            };
            ValidatedPackage::Preset(Box::new(
                PresetCandidate {
                    resources: PackageResources {
                        allocation: library.allocation.candidate_snapshot(authority).unwrap(),
                        sampling,
                        tunings: vec![],
                    },
                    source_context: None,
                    content: synth_project_v2::standalone::PresetContent::Instrument(Box::new(
                        instrument,
                    )),
                    layouts: vec![layout],
                }
                .validate(assets)
                .unwrap(),
            ))
        }
        Parts::Template(parts) => {
            let group = ModuleGroup {
                id: library.allocation.allocate().unwrap(),
                name: "Native graph fixture".into(),
                color: None,
                position: serde_json::from_str(r#"{"x":0.0,"y":0.0}"#).unwrap(),
                collapsed: false,
                members: parts.graph.nodes.iter().map(|node| node.id).collect(),
                inputs: vec![],
                outputs: vec![],
            };
            let layout = GraphLayout {
                version: EditorLayoutVersion,
                id: library.allocation.allocate().unwrap(),
                scope: EditorLayoutScope::Graph {
                    graph: parts.graph.id,
                },
                nodes: parts.positions,
                groups: vec![group],
                viewport: None,
            };
            ValidatedPackage::Template(Box::new(
                TemplateCandidate {
                    resources: PackageResources {
                        allocation: library.allocation.candidate_snapshot(authority).unwrap(),
                        sampling,
                        tunings: vec![],
                    },
                    source_context: None,
                    metadata: TemplateMetadata {
                        name: "Native graph fixture".into(),
                        author_text: None,
                        description: None,
                        category: None,
                        tags: vec![],
                        color: None,
                    },
                    origin: TemplateOrigin::Unhosted {},
                    graph: parts.graph,
                    layout,
                }
                .validate(assets)
                .unwrap(),
            ))
        }
    }
}

#[test]
fn both_actual_source_graphs_keep_ordinary_nodes_edges_layout_and_exact_sampler_resources() {
    for kind in [
        StandaloneSourceKind::Patch,
        StandaloneSourceKind::GroupTemplate,
    ] {
        for selected in [8, 333] {
            let (capture, mut library, authority) = fixture_source(kind, &root(selected), &[]);
            let source_before = capture.source().primary().text().to_owned();
            let (parts, trace, samplers) =
                stage(kind, Arc::clone(&capture), &mut library, &authority);
            assert!(Arc::ptr_eq(
                trace.standalone_sampler_capture().unwrap(),
                &capture
            ));
            assert_eq!(parts.graph().id, samplers.graph());
            let retained = usize::from(selected == 8);
            assert_eq!(
                parts.graph().nodes.len(),
                2 + retained + usize::from(kind == StandaloneSourceKind::GroupTemplate)
            );
            assert_eq!(parts.graph().edges.len(), 1 + retained);
            assert_eq!(parts.positions().len(), 3 + retained);
            let migrated = parts
                .graph()
                .edges
                .iter()
                .find(|edge| edge.from.port.as_str() == "out_l")
                .unwrap();
            assert_eq!(migrated.to.port.as_str(), "in_l");
            let amp = parts.graph().nodes.iter().find(|node| matches!(&node.definition,
                NodeDefinition::Amplifier(definition) if definition.level.as_gain().as_f32() == 0.375)).unwrap();
            let position = parts
                .positions()
                .iter()
                .find(|position| position.node == amp.id)
                .unwrap();
            assert_eq!(
                serde_json::to_value(position).unwrap()["position"],
                serde_json::json!({"x":12.0,"y":34.0})
            );
            if let Parts::Patch(parts) = &parts {
                assert_ne!(parts.voice.id, parts.effects.id);
                assert_eq!(parts.effects.nodes.len(), 1);
                assert!(matches!(
                    parts.effects.nodes[0].definition,
                    NodeDefinition::Delay(_)
                ));
            }
            let nodes = trace.standalone_sampler_nodes();
            assert_eq!(nodes.len(), 1);
            assert_eq!(nodes[0].trace.reference_events().len(), 2);
            assert_eq!(nodes[0].trace.selected(), SourceId::new(selected));
            assert_eq!(nodes[0].definition.is_some(), selected == 8);
            assert!(
                nodes[0].trace.reference_events()[0]
                    .coordinate()
                    .belongs_to(capture.source())
            );
            let projection = samplers
                .project_resources(&library, nodes, &authority)
                .unwrap();
            assert_eq!(projection.sampling().maps().len(), retained);
            assert_eq!(projection.sampling().samples().len(), retained);
            assert_eq!(capture.source().primary().text(), source_before);
            let package = native_body(parts, projection, &mut library, &authority);
            let catalogue = Catalogue::builtin().unwrap();
            // A manual builder can bind a package digest without emitting any
            // traces. Complete captured conversion remains a producer contract.
            let manual = ReportBuilder::new_standalone(
                Arc::clone(capture.source().primary()),
                &package,
                &catalogue,
                graph_report_limits(),
            )
            .unwrap()
            .finish()
            .unwrap();
            assert_eq!(manual.entries().count(), 0);
            manual.verify_package(&package).unwrap();
            drop(manual);
            let mut report = ReportBuilder::new_standalone(
                Arc::clone(capture.source().primary()),
                &package,
                &catalogue,
                graph_report_limits(),
            )
            .unwrap();
            assert!(matches!(
                trace.emit_report(&mut report),
                Err(ReportError::StandaloneCaptureRequired)
            ));
            assert!(matches!(report.finish(), Err(ReportError::Failed)));
            let encoded = package.encode(FormatReadLimits::DEFAULT).unwrap();
            let reopened = DecodedPackage::decode(&encoded, FormatReadLimits::DEFAULT)
                .unwrap()
                .validate(package.assets().clone())
                .unwrap();
            assert_eq!(
                reopened.semantic_digest().unwrap(),
                package.semantic_digest().unwrap()
            );
            drop(samplers);
            drop(library);
            drop(capture);
            assert_eq!(reopened.assets().iter().count(), retained * 2);
        }
    }
}

#[test]
fn captured_graph_reports_refuse_even_without_surviving_sampler_or_valid_topology() {
    let catalogue = Catalogue::builtin().unwrap();
    let (candidate, assets) = native_fixture::fixture();
    let native = candidate.validate(&assets).unwrap();
    for kind in [
        StandaloneSourceKind::Patch,
        StandaloneSourceKind::GroupTemplate,
    ] {
        for source in [
            root(8),
            root(333),
            serde_json::json!({"modules":[],"connections":[]}),
            serde_json::json!({"modules":false,"connections":[]}),
        ] {
            let (capture, mut library, authority) = fixture_source(kind, &source, &[]);
            let batch = std::mem::replace(&mut library.allocation, authority.begin());
            let trace = match kind {
                StandaloneSourceKind::Patch => match convert_standalone_patch_graphs(
                    Arc::clone(&capture),
                    Arc::clone(&library.bindings),
                    &catalogue,
                    batch,
                    &authority,
                    graph_limits(),
                )
                .unwrap()
                .outcome
                {
                    GraphConversionOutcome::Retained { trace, .. }
                    | GraphConversionOutcome::Omitted { trace } => trace,
                    GraphConversionOutcome::MissingOwner { .. } => panic!("actual primary exists"),
                },
                StandaloneSourceKind::GroupTemplate => match convert_standalone_template_graph(
                    Arc::clone(&capture),
                    Arc::clone(&library.bindings),
                    &catalogue,
                    batch,
                    &authority,
                    graph_limits(),
                )
                .unwrap()
                .outcome
                {
                    GraphConversionOutcome::Retained { trace, .. }
                    | GraphConversionOutcome::Omitted { trace } => trace,
                    GraphConversionOutcome::MissingOwner { .. } => panic!("actual primary exists"),
                },
            };
            let mut report = ReportBuilder::new_v5(
                Arc::clone(capture.library_export()),
                &native,
                &catalogue,
                graph_report_limits(),
            )
            .unwrap();
            assert!(matches!(
                trace.emit_report(&mut report),
                Err(ReportError::StandaloneCaptureRequired)
            ));
            assert!(matches!(report.finish(), Err(ReportError::Failed)));
        }
    }
}
