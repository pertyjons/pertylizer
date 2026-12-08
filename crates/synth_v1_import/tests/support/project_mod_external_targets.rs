//! Concrete external parameter spaces, joined to real instrument preparation.
use super::*;
use serde_json::{Value, json};
use std::collections::BTreeMap;
use synth_core::ModuleType;
use synth_project_v2::{
    authoring::{AllocationAuthority, AllocationBatch},
    document::ProjectCandidate,
    graph::NodeDefinition,
    mod_grid::{ModGridConfig, ModGridDefinition, ModGridTarget},
    parameter_reference::ParameterSelector,
    values::ParameterKey,
};
use synth_v1_import::{
    authoring::{legacy_sample_assets::*, saved_mod_pool::*},
    conversion::{graph_parts::GraphBindings, sample_library::*, sampler::*},
};
fn target(kind: ModuleType, instance: u16, name: &str) -> Value {
    json!({"Target":{"target":{"Module":{"instrument":9,"module_type":kind,"instance":instance,"param_id":name}},"amount":0.5}})
}
pub(super) fn source(version: &str) -> Value {
    let mut data = source_fixture::project();
    data["version"] = json!(version);
    let modules = data["instruments"][1]["patch"]["modules"]
        .as_array_mut()
        .unwrap();
    for (address, kind, params, program) in [
        (
            "scr-4".to_owned(),
            ModuleType::Script,
            json!({"Drive":0.75,"Dormant":0.25}),
            Some("param Drive = 0.5\nout = Drive"),
        ),
        (
            "lfo-8".to_owned(),
            ModuleType::Script,
            json!({"Other":0.5}),
            Some("param Other = 0.5\nout = Other"),
        ),
        (
            format!("{}-11", ModuleType::AudioScript.prefix()),
            ModuleType::AudioScript,
            json!({"Drive":0.5}),
            Some("param Drive = 0.5\nout = Drive"),
        ),
        (
            format!("{}-9", ModuleType::Sampler.prefix()),
            ModuleType::Sampler,
            json!({"sample_select":0}),
            None,
        ),
        ("mmx-10".to_owned(), ModuleType::ModMatrix, json!({}), None),
    ] {
        let mut module = json!({"id":address,"type":kind,"position":[0,0],"parameters":params});
        if let Some(program) = program {
            module["scripts"] = json!({"1":program});
        }
        modules.push(module);
    }
    let grid = &mut data["song"]["mod_graphs"][0];
    grid["scope"] = json!("Global");
    grid["assigned_tracks"] = json!([]);
    grid["nodes"] = json!({
        "1":target(ModuleType::Script,4,"Drive"),
        "2":target(ModuleType::Script,4,"Dormant"),
        "3":target(ModuleType::Lfo,8,"Other"),
        "4":target(ModuleType::AudioScript,11,"Drive"),
        "5":target(ModuleType::Sampler,9,"level"),
        "6":target(ModuleType::Sampler,9,"sample_select"),
        "7":target(ModuleType::ModMatrix,10,"slot_1_amount"),
        "8":target(ModuleType::ModMatrix,10,"slot_1_source"),
        "9":target(ModuleType::Script,4,"Unknown"),
        "10":{"Target":{"target":["Module",{}],"amount":0.5}},
        "11":target(ModuleType::Sampler,9,"sample_select"),
        "12":target(ModuleType::ModMatrix,10,"slot_1_dest"),
        "13":target(ModuleType::Script,4,"AnotherUnknown"),
        "14":target(ModuleType::Chorus,1,"mix")
    });
    grid["connections"] = json!([]);
    data
}
pub(super) fn limits() -> ProjectModGridLimits {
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
pub(super) struct Fixture {
    pub(super) candidate: ProjectCandidate,
    pub(super) assets: CanonicalAssets,
    pub(super) capture: Arc<SourceCapture>,
    pub(super) owners: ReservedProjectOwners,
    pub(super) authority: AllocationAuthority,
    pub(super) allocation: AllocationBatch,
    pub(super) bindings: BTreeMap<ProjectOwnerKey, GraphBindings>,
    resources: Arc<SamplerMapBindings>,
    library: LibraryTrace,
    instruments: InstrumentSetTrace,
}
impl Fixture {
    fn new(version: &str) -> Self {
        Self::from_source(source(version))
    }
    pub(super) fn from_source(data: Value) -> Self {
        let capture = Arc::new(
            SourceCapture::plain(
                data.to_string().as_bytes(),
                CaptureLimits {
                    members: SourceMemberCount::new(1),
                    names: SourceNameBytes::new(100),
                    payload: SourcePayloadBytes::new(2_000_000),
                    values: JsonValueCount::new(10000),
                    pointers: JsonPointerBytes::new(1_000_000),
                    depth: CanonicalJsonDepth::MAX,
                    primary: FormatReadLimits::DEFAULT,
                },
            )
            .unwrap(),
        );
        let PreparedProjectRoot {
            mut candidate,
            authority,
            allocation,
        } = prepare_fresh_project_root(ProjectNamespace::from_bytes([77; 16])).unwrap();
        let census =
            ProjectOwnerCensus::capture(capture.primary().clone(), owner_limits()).unwrap();
        let (owners, allocation) = reserve_project_owners(census, allocation, &authority)
            .unwrap()
            .into_parts();
        let (owners, allocation) = reserve_project_note_owners(
            owners,
            allocation,
            &authority,
            ProjectNoteOwnerLimits {
                fields: SourceRecordFieldCount::new(100),
                notes: LegacyNoteCount::new(100),
                notes_per_pattern: LegacyNoteCount::new(100),
            },
        )
        .unwrap();
        let catalogue = Catalogue::builtin().unwrap();
        let library = convert_sample_library(
            capture.clone(),
            allocation,
            authority.snapshot().namespace(),
            &catalogue,
            LibraryLimits {
                waves: LibraryWaveLimits {
                    wave: LegacyWaveLimits {
                        source: LegacyWaveBytes::new(100000),
                        pcm: LegacyPcmBytes::new(100000),
                    },
                    total_pcm: LegacyPcmBytes::new(100000),
                    samples: LibrarySampleCount::new(100),
                },
                metadata_rows: LegacyMetadataEntryCount::new(100),
            },
        )
        .unwrap();
        let resources = prepare_sampler_resources(
            library,
            SamplerResourceLimits {
                maps: SamplerMapCount::new(100),
                zones: SamplerZoneCount::new(100),
            },
        )
        .unwrap();
        candidate.sampling = resources.sampling;
        let instruments = prepare_project_instruments(
            InstrumentSetContext {
                owners: &owners,
                authority: &authority,
                catalogue: &catalogue,
                resources: Some(resources.bindings.clone()),
                limits: instrument_limits(),
            },
            resources.allocation,
        )
        .unwrap();
        candidate.instruments = instruments.instruments;
        candidate.editor.layouts = instruments.layouts;
        Self {
            candidate,
            assets: resources.assets,
            capture,
            owners,
            authority,
            allocation: instruments.allocation,
            bindings: instruments.bindings,
            resources: resources.bindings,
            library: resources.library_trace,
            instruments: instruments.trace,
        }
    }
    fn install(&mut self) -> ProjectModGridsTrace {
        let result = prepare_project_mod_grids(
            ProjectModGridContext {
                owners: &self.owners,
                authority: &self.authority,
                catalogue: &Catalogue::builtin().unwrap(),
                candidate: &self.candidate,
                bindings: &self.bindings,
                resources: Some(self.resources.clone()),
                limits: limits(),
            },
            &mut self.allocation,
        )
        .unwrap();
        self.candidate.mod_grids = result.graphs;
        self.candidate.editor.layouts.extend(result.layouts);
        result.trace
    }
    fn native(&self) -> synth_project_v2::document::ProjectDocument {
        let mut candidate = self.candidate.clone();
        candidate.allocation = self.allocation.candidate_snapshot(&self.authority).unwrap();
        candidate.validate(&self.assets).unwrap()
    }
}
#[test]
fn concrete_script_histories_and_resource_scalar_spaces_survive_prefix_mismatches() {
    for version in ["1.0", "1.1"] {
        let mut f = Fixture::new(version);
        let trace = f.install();
        let native = f.native();
        let grid = native.data().mod_grids[0].data();
        assert_eq!(grid.nodes.len(), 7);
        assert!(ModuleType::AudioScript.is_voice_module());
        for (index, name) in [(0, "Drive"), (1, "Dormant"), (2, "Other"), (3, "Drive")] {
            let ModGridConfig::Target {
                target: ModGridTarget::Absolute(target),
                ..
            } = &grid.nodes[index].config
            else {
                panic!("target")
            };
            let synth_project_v2::automation::TargetOwner::Node(owner) = target.owner else {
                panic!("owner")
            };
            let script = native
                .data()
                .instruments
                .iter()
                .flat_map(|instrument| {
                    instrument
                        .patch
                        .graph
                        .nodes
                        .iter()
                        .chain(&instrument.channel.inserts.nodes)
                })
                .find_map(|node| {
                    if node.id == owner {
                        if let NodeDefinition::Script(script) = &node.definition {
                            Some(script)
                        } else {
                            None
                        }
                    } else {
                        None
                    }
                })
                .unwrap();
            assert_eq!(
                target.parameter,
                ParameterSelector::Script(
                    script
                        .parameters()
                        .get(&ParameterKey::try_from(name.to_owned()).unwrap())
                        .unwrap()
                )
            );
        }
        for (index, key) in [(4, "level"), (5, "slot_1_amount"), (6, "mix")] {
            assert!(
                matches!(&grid.nodes[index].config, ModGridConfig::Target {target: ModGridTarget::Absolute(target),..}
                if target.parameter==ParameterSelector::Native(ParameterKey::try_from(key.to_owned()).unwrap()))
            );
        }
        let encoded = serde_json::to_string(&native).unwrap();
        let decoded = synth_project_v2::document::ProjectDocument::decode_json(
            &encoded,
            &f.assets,
            synth_project_v2::json::CanonicalJsonLimits {
                bytes: synth_project_v2::json::CanonicalJsonBytes::new(encoded.len()),
                depth: CanonicalJsonDepth::MAX,
            },
        )
        .unwrap();
        assert_eq!(decoded.data(), native.data());
        let catalogue = Catalogue::builtin().unwrap();
        let mut report =
            ReportBuilder::new_v5(f.capture.clone(), &native, &catalogue, report_limits()).unwrap();
        f.library.emit_report(&mut report).unwrap();
        let _outputs = f.instruments.emit_report(&mut report).unwrap();
        trace.emit_report(&mut report).unwrap();
        let report = report.finish().unwrap();
        report.verify_candidate(&native).unwrap();
        for capability in [
            "v1_mod_grid_sample_identity_target_unrepresented",
            "v1_mod_grid_routing_selector_target_unrepresented",
            "v1_mod_grid_script_parameter_target_unreserved",
            "v1_mod_grid_effect_chain_target_was_inactive",
        ] {
            assert!(report.entries().any(|row| matches!(row.action(), ReportAction::Unqualified {capability: actual,..} if actual.as_str()==capability)));
        }
        for (index, source_node) in [(0, 1), (1, 2), (2, 3), (3, 4)] {
            assert!(report.entries().any(|row| row.path().as_str()==format!("/song/mod_graphs/0/nodes/{source_node}/Target")
                && matches!(row.action(), ReportAction::Unqualified {owner,capability}
                    if *owner==ReportOwner::entity(grid.nodes[index].id)
                        && capability.as_str()=="v1_mod_grid_script_parameter_target_activation_not_qualified")));
        }
        for (source_node, reason) in [
            (6, "source_ignored"),
            (11, "source_ignored"),
            (8, "source_ignored"),
            (12, "source_ignored"),
            (9, "invalid_identity"),
            (13, "invalid_identity"),
            (10, "invalid_value"),
        ] {
            assert!(
                report.entries().any(|row| row.path().as_str()
                    == format!("/song/mod_graphs/0/nodes/{source_node}/Target/target")
                    && serde_json::to_value(row).unwrap()["action"]["reason"] == json!(reason)),
                "node {source_node}"
            );
        }
        let ModGridConfig::Target {
            target: ModGridTarget::Absolute(audio),
            ..
        } = &grid.nodes[3].config
        else {
            panic!("audio")
        };
        let synth_project_v2::automation::TargetOwner::Node(audio_owner) = audio.owner else {
            panic!("owner")
        };
        assert!(
            native.data().instruments[1]
                .patch
                .graph
                .nodes
                .iter()
                .any(|node| node.id == audio_owner)
        );
        assert!(!report.entries().any(|row| matches!(row.action(), ReportAction::Unqualified {owner,capability}
            if *owner==ReportOwner::entity(audio_owner) && capability.as_str()=="v1_mod_grid_effect_chain_target_was_inactive")));
        let ModGridConfig::Target {
            target: ModGridTarget::Absolute(effect),
            ..
        } = &grid.nodes[6].config
        else {
            panic!("effect")
        };
        let synth_project_v2::automation::TargetOwner::Node(effect_owner) = effect.owner else {
            panic!("owner")
        };
        assert!(
            native.data().instruments[1]
                .channel
                .inserts
                .nodes
                .iter()
                .any(|node| node.id == effect_owner)
        );
        assert!(report.entries().any(|row| matches!(row.action(), ReportAction::Unqualified {owner,capability}
            if *owner==ReportOwner::entity(effect_owner) && capability.as_str()=="v1_mod_grid_effect_chain_target_was_inactive")));
        assert!(!report.entries().any(|row| {
            row.path()
                .as_str()
                .starts_with("/song/mod_graphs/0/nodes/10/Target/target/")
                && matches!(
                    row.action(),
                    ReportAction::Omitted {
                        reason: Omission::UnknownField
                    }
                )
        }));
    }
}
#[test]
fn changed_external_script_selectors_and_owners_poison_the_target_report() {
    for case in 0..3 {
        let mut f = Fixture::new("1.1");
        let trace = f.install();
        let ModGridConfig::Target {
            target: ModGridTarget::Absolute(target),
            ..
        } = &f.candidate.mod_grids[0].data().nodes[0].config
        else {
            panic!("target")
        };
        let synth_project_v2::automation::TargetOwner::Node(owner) = target.owner else {
            panic!("owner")
        };
        if case == 0 {
            let script = f
                .candidate
                .instruments
                .iter()
                .flat_map(|instrument| &instrument.patch.graph.nodes)
                .find_map(|node| {
                    if node.id == owner {
                        if let NodeDefinition::Script(script) = &node.definition {
                            Some(script)
                        } else {
                            None
                        }
                    } else {
                        None
                    }
                })
                .unwrap();
            let dormant = script
                .parameters()
                .get(&ParameterKey::try_from("Dormant".to_owned()).unwrap())
                .unwrap();
            let mut grid = f.candidate.mod_grids.pop().unwrap().data().clone();
            let ModGridConfig::Target {
                target: ModGridTarget::Absolute(target),
                ..
            } = &mut grid.nodes[0].config
            else {
                panic!("target")
            };
            target.parameter = ParameterSelector::Script(dormant);
            f.candidate
                .mod_grids
                .push(ModGridDefinition::try_from(grid).unwrap());
        } else if case == 1 {
            let replacement = f
                .candidate
                .instruments
                .iter()
                .flat_map(|instrument| &instrument.patch.graph.nodes)
                .find_map(|node| {
                    if let NodeDefinition::Script(script) = &node.definition {
                        script
                            .parameters()
                            .get(&ParameterKey::try_from("Other".to_owned()).unwrap())
                            .map(|id| (node.id, id))
                    } else {
                        None
                    }
                })
                .unwrap();
            let mut grid = f.candidate.mod_grids.pop().unwrap().data().clone();
            let ModGridConfig::Target {
                target: ModGridTarget::Absolute(target),
                ..
            } = &mut grid.nodes[1].config
            else {
                panic!("target")
            };
            assert_eq!(target.parameter, ParameterSelector::Script(replacement.1));
            assert_ne!(
                target.owner,
                synth_project_v2::automation::TargetOwner::Node(replacement.0)
            );
            target.owner = synth_project_v2::automation::TargetOwner::Node(replacement.0);
            f.candidate
                .mod_grids
                .push(ModGridDefinition::try_from(grid).unwrap());
        } else {
            f.candidate.instruments[1].name.push('!');
        }
        let native = f.native();
        let catalogue = Catalogue::builtin().unwrap();
        let mut report =
            ReportBuilder::new_v5(f.capture.clone(), &native, &catalogue, report_limits()).unwrap();
        assert!(matches!(
            trace.emit_report(&mut report),
            Err(ReportError::Destination)
        ));
        assert!(matches!(report.finish(), Err(ReportError::Failed)));
    }
}

#[test]
fn external_target_trace_refuses_old_reports_and_an_exact_late_row_budget() {
    let mut f = Fixture::new("1.1");
    let trace = f.install();
    let native = f.native();
    let catalogue = Catalogue::builtin().unwrap();
    let mut report =
        ReportBuilder::new_v5(f.capture.clone(), &native, &catalogue, report_limits()).unwrap();
    f.library.emit_report(&mut report).unwrap();
    let _outputs = f.instruments.emit_report(&mut report).unwrap();
    trace.emit_report(&mut report).unwrap();
    let count = report.finish().unwrap().entries().count();
    for old_version in [false, true] {
        let mut f = Fixture::new("1.1");
        let trace = f.install();
        let native = f.native();
        let mut bounds = report_limits();
        bounds.entries = ReportEntries::new(count - 1);
        let mut report = if old_version {
            ReportBuilder::new_v3(f.capture.clone(), &native, &catalogue, bounds).unwrap()
        } else {
            ReportBuilder::new_v5(f.capture.clone(), &native, &catalogue, bounds).unwrap()
        };
        if !old_version {
            f.library.emit_report(&mut report).unwrap();
            let _outputs = f.instruments.emit_report(&mut report).unwrap();
        }
        let error = trace.emit_report(&mut report).unwrap_err();
        assert!(
            if old_version {
                matches!(error, ReportError::Version)
            } else {
                matches!(error, ReportError::Budget)
            },
            "{error:?}"
        );
        assert!(matches!(report.finish(), Err(ReportError::Failed)));
    }
}
