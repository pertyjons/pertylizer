//! Sequencer-specific target selection against actual prepared instrument owners.
use super::external_targets::{Fixture, source};
use super::*;
use serde_json::{Value, json};
use synth_core::{InstrumentId, ModuleType};
use synth_project_v2::{
    automation::TargetOwner,
    identity::{BusId, PersistentId},
    parameter_reference::ParameterSelector,
    values::ParameterKey,
};
use synth_v1_import::conversion::graph_parts::ModuleResolution;
fn module(kind: ModuleType, instance: u16, key: &str) -> Value {
    json!({"Module":{"instrument":9,"module_type":kind,"instance":instance,"param_id":key}})
}
fn instrument(key: &str) -> Value {
    json!({"Instrument":{"instrument":9,"param":key}})
}
fn data(version: &str, targets: Vec<Value>, omitted_first: bool) -> Value {
    let mut data = source(version);
    let modules = data["instruments"][1]["patch"]["modules"]
        .as_array_mut()
        .unwrap();
    for (kind, instance) in [
        (ModuleType::Filter, 2),
        (ModuleType::Filter, 3),
        (ModuleType::Envelope, 2),
        (ModuleType::Envelope, 3),
    ] {
        modules.push(json!({"id":format!("{}-{instance}",kind.prefix()),"type":kind,"position":[0,0],"parameters":{}}));
        if omitted_first && kind == ModuleType::Filter && instance == 2 {
            modules.push(json!({"id":format!("{}-02",kind.prefix()),"type":kind,"position":[0,0],"parameters":{}}));
        }
    }
    data["song"]["patterns"][0]["automation"] = Value::Array(
        targets
            .into_iter()
            .map(|target| json!({"target":target,"points":[[0,0.25,"Linear"]]}))
            .collect(),
    );
    data
}
pub(super) fn prepare_patterns(f: &mut Fixture) -> PreparedProjectPatterns {
    f.candidate.tracks = prepare_project_tracks(
        &f.owners,
        &f.allocation,
        &f.authority,
        &f.candidate.instruments,
        SourceRecordFieldCount::new(100),
    )
    .unwrap()
    .tracks;
    let prepared = prepare_project_patterns(
        &f.owners,
        &mut f.allocation,
        &f.authority,
        pattern_limits(SourceRecordFieldCount::new(100)),
    )
    .unwrap();
    f.candidate.patterns = prepared.patterns.clone();
    f.candidate.editor.note_lanes = prepared.note_lanes.clone();
    f.candidate.note_graphs.extend(prepared.note_graphs.clone());
    f.candidate
        .editor
        .layouts
        .extend(prepared.graph_layouts.clone());
    prepared
}
fn prepare(f: &mut Fixture) -> ProjectPatternAutomationPlans {
    prepare_patterns(f).automation
}

fn project(
    f: &Fixture,
    plans: &ProjectPatternAutomationPlans,
    index: usize,
) -> ProjectedAutomationTarget {
    prepare_project_automation_target(
        ProjectAutomationTargetContext {
            owners: &f.owners,
            authority: &f.authority,
            candidate: &f.candidate,
            bindings: &f.bindings,
        },
        &f.allocation,
        plans,
        plans.lanes()[index].id(),
    )
    .unwrap()
}
fn node(f: &Fixture, address: &str) -> synth_project_v2::identity::NodeId {
    let bindings = &f.bindings[&ProjectOwnerKey::Instrument(InstrumentId::new(9))];
    let ModuleResolution::Retained(binding) = bindings
        .resolve(f.owners.census().source(), bindings.scope(), address)
        .unwrap()
    else {
        panic!("retained node");
    };
    binding.node()
}
#[test]
fn instrument_automation_selects_lowest_existing_source_instance_and_never_promotes_an_omitted_winner()
 {
    for version in ["1.0", "1.1"] {
        let mut f = Fixture::from_source(data(
            version,
            vec![
                instrument("FilterCutoff"),
                instrument("Attack"),
                instrument("Volume"),
                json!({"Global":"MasterVolume"}),
                json!({"Track":{"track":1,"param":"Pitch"}}),
            ],
            false,
        ));
        let plans = prepare(&mut f);
        for (index, kind, key) in [
            (0, ModuleType::Filter, "cutoff"),
            (1, ModuleType::Envelope, "attack"),
        ] {
            let target = project(&f, &plans, index);
            let address = format!("{}-2", kind.prefix());
            assert_eq!(
                target.target().unwrap().owner,
                TargetOwner::Node(node(&f, &address))
            );
            assert_eq!(
                target.target().unwrap().parameter,
                ParameterSelector::Native(ParameterKey::try_from(key.to_owned()).unwrap())
            );
        }
        assert!(
            project(&f, &plans, 2)
                .capabilities()
                .contains(&"v1_automation_instrument_mix_writes_stored_state")
        );
        assert_eq!(
            project(&f, &plans, 3).target().unwrap().owner,
            TargetOwner::Bus(f.candidate.master.id)
        );
        assert!(
            project(&f, &plans, 3)
                .capabilities()
                .contains(&"v1_automation_master_volume_writes_stored_state")
        );
        assert!(matches!(
            project(&f, &plans, 4).target().unwrap().owner,
            TargetOwner::Track(_)
        ));
        let mut omitted =
            Fixture::from_source(data(version, vec![instrument("FilterCutoff")], true));
        let plans = prepare(&mut omitted);
        let target = project(&omitted, &plans, 0);
        assert!(target.target().is_none());
        assert!(matches!(
            target.omission(),
            Some(Omission::DependentOmission)
        ));
        let _retained = node(&omitted, &format!("{}-3", ModuleType::Filter.prefix()));
    }
}

#[test]
fn session_dependent_instrument_winners_are_not_guessed_and_signal_monitor_dispatch_is_qualified() {
    for version in ["1.0", "1.1"] {
        for kind in [ModuleType::SignalMonitor, ModuleType::Oscilloscope] {
            let mut data = data(
                version,
                vec![
                    instrument("FilterCutoff"),
                    module(ModuleType::SignalMonitor, 5, "time"),
                ],
                false,
            );
            let modules = data["instruments"][1]["patch"]["modules"]
                .as_array_mut()
                .unwrap();
            modules.push(json!({"id":format!("{}-1",ModuleType::Filter.prefix()),"type":kind,"position":[0,0],"parameters":{}}));
            modules.push(json!({"id":format!("{}-5",ModuleType::SignalMonitor.prefix()),"type":ModuleType::SignalMonitor,"position":[0,0],"parameters":{}}));
            let mut f = Fixture::from_source(data);
            let plans = prepare(&mut f);
            let selected = project(&f, &plans, 0);
            assert!(selected.target().is_none());
            assert!(matches!(
                selected.omission(),
                Some(Omission::UnsupportedKind)
            ));
            assert!(
                selected
                    .capabilities()
                    .contains(&"v1_automation_instrument_headless_gui_winner_unrepresented")
            );
            let monitor = project(&f, &plans, 1);
            assert!(monitor.target().is_some());
            assert!(monitor.capabilities().contains(
                &"v1_automation_signal_monitor_visualizer_session_dispatch_not_qualified"
            ));
        }
    }
}

#[test]
fn retained_instrument_descriptor_mismatches_are_inactive_not_invalid_source_identities() {
    for (kind, knob) in [
        (ModuleType::Lfo, false),
        (ModuleType::Script, false),
        (ModuleType::Script, true),
    ] {
        let mut data = data("1.1", vec![instrument("FilterCutoff")], false);
        data["instruments"][1]["patch"]["modules"].as_array_mut().unwrap().push(json!({"id":format!("{}-1",ModuleType::Filter.prefix()),"type":kind,"position":[0,0],"parameters":{}}));
        if knob {
            let script = data["instruments"][1]["patch"]["modules"]
                .as_array_mut()
                .unwrap()
                .last_mut()
                .unwrap();
            script["parameters"] = json!({"cutoff":0.5});
            script["scripts"] = json!({"1":"param cutoff = 0.5\nout = cutoff"});
        }
        let mut f = Fixture::from_source(data);
        let plans = prepare(&mut f);
        let selected = project(&f, &plans, 0);
        assert!(
            selected
                .capabilities()
                .contains(&"v1_automation_instrument_descriptor_target_was_inactive")
        );
        if kind == ModuleType::Script {
            if knob {
                let owner = node(&f, &format!("{}-1", ModuleType::Filter.prefix()));
                assert!(f.candidate.instruments.iter().flat_map(|instrument|&instrument.patch.graph.nodes).any(|node|node.id==owner&&matches!(&node.definition,synth_project_v2::graph::NodeDefinition::Script(script) if script.parameters().get(&ParameterKey::try_from("cutoff".to_owned()).unwrap()).is_some())));
            }
            assert!(matches!(selected.omission(), Some(Omission::SourceIgnored)));
            assert!(
                !selected
                    .capabilities()
                    .contains(&"v1_automation_script_parameter_target_unreserved")
            );
        } else {
            assert_eq!(
                selected.target().unwrap().owner,
                TargetOwner::Node(node(&f, &format!("{}-1", ModuleType::Filter.prefix())))
            );
        }
    }
}
#[test]
fn automation_module_selectors_follow_actual_script_histories_and_keep_resource_identities_distinct()
 {
    for version in ["1.0", "1.1"] {
        let targets = vec![
            module(ModuleType::Script, 4, "Drive"),
            module(ModuleType::Script, 4, "Dormant"),
            module(ModuleType::Lfo, 8, "Other"),
            module(ModuleType::AudioScript, 11, "Drive"),
            module(ModuleType::Sampler, 9, "level"),
            module(ModuleType::Sampler, 9, "sample_select"),
            module(ModuleType::ModMatrix, 10, "slot_1_amount"),
            module(ModuleType::ModMatrix, 10, "slot_1_source"),
            module(ModuleType::Chorus, 1, "mix"),
            module(ModuleType::Script, 4, "Unknown"),
        ];
        let mut f = Fixture::from_source(data(version, targets, false));
        let plans = prepare(&mut f);
        for index in 0..4 {
            let target = project(&f, &plans, index);
            let target = target.target().unwrap();
            let TargetOwner::Node(owner) = target.owner else {
                panic!("node owner");
            };
            let script = f
                .candidate
                .instruments
                .iter()
                .flat_map(|instrument| instrument.patch.graph.nodes.iter())
                .find_map(|node| {
                    if node.id == owner {
                        if let synth_project_v2::graph::NodeDefinition::Script(script) =
                            &node.definition
                        {
                            Some(script)
                        } else {
                            None
                        }
                    } else {
                        None
                    }
                })
                .unwrap();
            let name = ["Drive", "Dormant", "Other", "Drive"][index];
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
        for index in [4, 6] {
            assert!(matches!(
                project(&f, &plans, index).target().unwrap().parameter,
                ParameterSelector::Native(_)
            ));
        }
        for index in [5, 7] {
            assert!(matches!(
                project(&f, &plans, index).omission(),
                Some(Omission::SourceIgnored)
            ));
        }
        assert!(
            project(&f, &plans, 8)
                .capabilities()
                .contains(&"v1_automation_effect_chain_target_was_inactive")
        );
        assert!(
            !project(&f, &plans, 3)
                .capabilities()
                .contains(&"v1_automation_effect_chain_target_was_inactive")
        );
        assert!(matches!(
            project(&f, &plans, 9).omission(),
            Some(Omission::InvalidIdentity)
        ));
    }
}
#[test]
fn automation_target_resolution_rejects_foreign_source_plans_and_foreign_batches_without_allocating()
 {
    let mut f = Fixture::from_source(data("1.1", vec![instrument("Volume")], false));
    let plans = prepare(&mut f);
    let mut foreign = Fixture::from_source(data("1.1", vec![instrument("Volume")], false));
    let foreign_plans = prepare(&mut foreign);
    let before = f.allocation.candidate_snapshot(&f.authority).unwrap();
    for (allocation, plans) in [
        (&f.allocation, &foreign_plans),
        (&f.authority.begin(), &plans),
    ] {
        assert!(
            prepare_project_automation_target(
                ProjectAutomationTargetContext {
                    owners: &f.owners,
                    authority: &f.authority,
                    candidate: &f.candidate,
                    bindings: &f.bindings
                },
                allocation,
                plans,
                plans.lanes()[0].id()
            )
            .is_err()
        );
    }
    for changed in 0..2 {
        let mut candidate = f.candidate.clone();
        if changed == 0 {
            candidate.master.id =
                BusId::try_from(candidate.instruments[0].id.ordinal().as_u64()).unwrap();
        } else {
            candidate.patterns[0].length =
                synth_project_v2::patterns::ClipLength::try_from(1920_u64).unwrap();
        }
        assert!(
            prepare_project_automation_target(
                ProjectAutomationTargetContext {
                    owners: &f.owners,
                    authority: &f.authority,
                    candidate: &candidate,
                    bindings: &f.bindings
                },
                &f.allocation,
                &plans,
                plans.lanes()[0].id()
            )
            .is_err()
        );
    }
    assert_eq!(
        before,
        f.allocation.candidate_snapshot(&f.authority).unwrap()
    );
}
