//! Direct controls for report guards whose public producers have parent checks.
use super::*;
use synth_project_v2::{
    authoring::AllocationAuthority,
    graph::{GraphNode, NodeDefinition},
    mod_grid::{
        ModGridCandidate, ModGridConfig, ModGridDefinition, ModGridNode, ModGridScope,
        ModGridVersion,
    },
    mod_matrix::{ControlScriptNode, ModMatrixDefinition, ModMatrixPosition, ModMatrixSlot},
    script_bindings::ScriptBindingTable,
    script_parameters::ScriptParameterState,
    scripts::ScriptDomain,
    values::BipolarAmount,
};

#[test]
fn root_matrix_child_guard_accepts_dsp_and_refuses_hosted_grid_owners() {
    for hosted in [false, true] {
        let (mut candidate, assets) = crate::canonical_test_fixture::fixture();
        let authority = AllocationAuthority::open(candidate.allocation.clone());
        let mut allocation = authority.begin();
        let parent = allocation.allocate().unwrap();
        let child = allocation.allocate().unwrap();
        let definition = ScriptDefinition::new(
            ScriptDomain::Control,
            "out = 0.5".to_owned().into(),
            allocation.allocate().unwrap(),
            ScriptParameterState::empty(),
            ScriptBindingTable::empty(),
        );
        let position = ModMatrixPosition::try_from(0).unwrap();
        let slots = (0..16)
            .map(|index| ModMatrixSlot {
                position: ModMatrixPosition::try_from(index).unwrap(),
                source: None,
                destination: None,
                amount: BipolarAmount::try_from(0.0).unwrap(),
                enabled: false,
                script: (index == 0).then(|| {
                    ControlScriptNode::new(child, String::new(), definition.clone()).unwrap()
                }),
            })
            .collect();
        let matrix = NodeDefinition::ModMatrix(Box::new(
            ModMatrixDefinition::new(synth_project_v2::choices::ModMatrixGridSize::Grid1x1, slots)
                .unwrap(),
        ));
        let graph = if hosted {
            let graph = allocation.allocate().unwrap();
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
                        id: parent,
                        description: String::new(),
                        config: ModGridConfig::Module {
                            definition: Box::new(matrix),
                            seed: None,
                        },
                    }],
                    edges: vec![],
                })
                .unwrap(),
            );
            graph
        } else {
            candidate.master.effects.nodes.push(GraphNode {
                id: parent,
                description: String::new(),
                definition: matrix,
            });
            candidate.master.effect_order.push(parent);
            candidate.master.effects.id
        };
        candidate.allocation = allocation.candidate_snapshot(&authority).unwrap();
        let native = candidate.validate(&assets).unwrap();
        let source = Arc::new(
            SourceDocument::decode(
                Arc::from(r#"{"file_type":"project","version":"1.1"}"#),
                super::super::source::SourceLimits {
                    envelope: synth_project_v2::format::FormatReadLimits::DEFAULT,
                    values: JsonValueCount::new(100),
                    pointer_bytes: JsonPointerBytes::new(1000),
                },
            )
            .unwrap(),
        );
        let catalogue = Catalogue::builtin().unwrap();
        let report = ReportBuilder::new(
            source,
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
        assert_eq!(
            report.binds_script_child(
                graph,
                parent,
                position,
                child,
                &NodeDefinition::Script(definition),
            ),
            !hosted,
        );
    }
}
