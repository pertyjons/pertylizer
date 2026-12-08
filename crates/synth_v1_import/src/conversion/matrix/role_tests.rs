//! Isolated Matrix trace checks do not rely on a parent graph trace's refusal.
use super::*;
use crate::conversion::{
    parameter_object::{ModGridParameterLimits, ParameterTarget},
    project::SourceRecordFieldCount,
    report::{ReportBuilder, ReportBytes, ReportEntries, ReportError, ReportLimits},
    source::{JsonPointerBytes, JsonValueCount},
};
use synth_project_v2::{
    authoring::AllocationAuthority,
    graph::GraphNode,
    mod_grid::{
        ModGridCandidate, ModGridConfig, ModGridDefinition, ModGridNode, ModGridScope,
        ModGridVersion,
    },
};

#[test]
fn root_and_hosted_matrix_traces_only_bind_their_own_graph_role() {
    for source_hosted in [false, true] {
        for candidate_hosted in [false, true] {
            let (mut candidate, assets) = crate::canonical_test_fixture::fixture();
            let authority = AllocationAuthority::open(candidate.allocation.clone());
            let mut allocation = authority.begin();
            let graph = allocation.allocate().unwrap();
            let node = allocation.allocate().unwrap();
            let text = if source_hosted {
                r#"{"file_type":"project","version":"1.1","node":{"module_type":"mod_matrix","params":{"slot_1_amount":0.25}}}"#
            } else {
                r#"{"file_type":"project","version":"1.1","patch":{"modules":[{"id":"mmx-1","type":"mod_matrix","parameters":{"slot_1_amount":0.25}}]}}"#
            };
            let capture = Arc::new(
                crate::conversion::source::SourceCapture::plain(
                    text.as_bytes(),
                    crate::conversion::source::CaptureLimits {
                        members: crate::conversion::source::SourceMemberCount::new(1),
                        names: crate::conversion::source::SourceNameBytes::new(100),
                        payload: crate::conversion::source::SourcePayloadBytes::new(10000),
                        values: JsonValueCount::new(1000),
                        pointers: JsonPointerBytes::new(10000),
                        depth: synth_project_v2::json::CanonicalJsonDepth::MAX,
                        primary: synth_project_v2::format::FormatReadLimits::DEFAULT,
                    },
                )
                .unwrap(),
            );
            let source = capture.primary().clone();
            let catalogue = crate::conversion::catalogue::Catalogue::builtin().unwrap();
            let module = catalogue
                .module(source.version(), ModuleType::ModMatrix)
                .unwrap();
            let target = ParameterTarget { graph, node };
            let trace = if source_hosted {
                nodes::MatrixNodeTrace::stage_mod_grid(
                    source.clone(),
                    JsonPointer::parse("/node".into()).unwrap(),
                    target,
                    module,
                    ModGridParameterLimits {
                        fields: SourceRecordFieldCount::new(100),
                        entries: crate::authoring::saved_mod_pool::LegacyModParameterCount::new(
                            100,
                        ),
                    },
                    &mut allocation,
                )
                .unwrap()
            } else {
                let census = MatrixReferenceCensus::capture(
                    source.clone(),
                    JsonPointer::parse("/patch".into()).unwrap(),
                    SavedModuleCount::new(1),
                )
                .unwrap();
                nodes::MatrixNodeTrace::stage(
                    &census,
                    JsonPointer::parse("/patch/modules/0".into()).unwrap(),
                    target,
                    module,
                    &mut allocation,
                )
                .unwrap()
            };
            if candidate_hosted {
                candidate.mod_grids.push(
                    ModGridDefinition::try_from(ModGridCandidate {
                        version: ModGridVersion,
                        id: graph,
                        name: "Hosted".into(),
                        description: String::new(),
                        color: None,
                        scope: ModGridScope::Global,
                        assigned_tracks: vec![],
                        nodes: vec![ModGridNode {
                            id: node,
                            description: String::new(),
                            config: ModGridConfig::Module {
                                definition: Box::new(trace.definition().clone()),
                                seed: None,
                            },
                        }],
                        edges: vec![],
                    })
                    .unwrap(),
                );
            } else {
                candidate.master.effects.id = graph;
                candidate.master.effects.nodes.push(GraphNode {
                    id: node,
                    description: String::new(),
                    definition: trace.definition().clone(),
                });
                candidate.master.effect_order.push(node);
            }
            candidate.allocation = allocation.candidate_snapshot(&authority).unwrap();
            let native = candidate.validate(&assets).unwrap();
            let mut report = ReportBuilder::new_v4(
                capture,
                &native,
                &catalogue,
                ReportLimits {
                    entries: ReportEntries::new(1000),
                    encoded_bytes: ReportBytes::new(1_000_000),
                    native_capture_bytes: ReportBytes::new(1_000_000),
                    native_index_values: JsonValueCount::new(10000),
                    native_index_pointer_bytes: JsonPointerBytes::new(1_000_000),
                },
            )
            .unwrap();
            if source_hosted == candidate_hosted {
                trace.emit_report(&mut report).unwrap();
                report.finish().unwrap().verify_candidate(&native).unwrap();
            } else {
                assert!(matches!(
                    trace.emit_report(&mut report),
                    Err(ReportError::Destination)
                ));
                assert!(matches!(report.finish(), Err(ReportError::Failed)));
            }
        }
    }
}

#[test]
fn hosted_binding_checks_module_scope_capture_and_graph_even_without_endpoint_reads() {
    use crate::conversion::graph_parts::{GraphConversionError, ModGridModuleBindings};
    let text = r#"{"file_type":"project","version":"1.1","grids":[{"nodes":{"1":{"Module":{"module_type":"mod_matrix"}}}},{"nodes":{"1":{"Module":{"module_type":"mod_matrix"}}}}]}"#;
    let decode = || {
        Arc::new(
            SourceDocument::decode(
                Arc::from(text),
                crate::conversion::source::SourceLimits {
                    envelope: synth_project_v2::format::FormatReadLimits::DEFAULT,
                    values: JsonValueCount::new(100),
                    pointer_bytes: JsonPointerBytes::new(10000),
                },
            )
            .unwrap(),
        )
    };
    for case in 0..4 {
        let (candidate, _) = crate::canonical_test_fixture::fixture();
        let authority = AllocationAuthority::open(candidate.allocation);
        let mut allocation = authority.begin();
        let graph = allocation.allocate().unwrap();
        let node = allocation.allocate().unwrap();
        let source = decode();
        let catalogue = crate::conversion::catalogue::Catalogue::builtin().unwrap();
        let trace = nodes::MatrixNodeTrace::stage_mod_grid(
            source.clone(),
            JsonPointer::parse("/grids/0/nodes/1/Module".into()).unwrap(),
            ParameterTarget { graph, node },
            catalogue
                .module(source.version(), ModuleType::ModMatrix)
                .unwrap(),
            ModGridParameterLimits {
                fields: SourceRecordFieldCount::new(100),
                entries: crate::authoring::saved_mod_pool::LegacyModParameterCount::new(100),
            },
            &mut allocation,
        )
        .unwrap();
        let bindings = ModGridModuleBindings::new(
            if case == 2 { decode() } else { source },
            JsonPointer::parse(if case == 1 { "/grids/1" } else { "/grids/0" }.into()).unwrap(),
            if case == 3 {
                allocation.allocate().unwrap()
            } else {
                graph
            },
            [],
        )
        .unwrap();
        let result = trace.bind_mod_grid(&bindings, &catalogue);
        if case == 0 {
            assert!(result.is_ok());
        } else {
            assert!(matches!(result, Err(GraphConversionError::SourceContext)));
        }
    }
}
