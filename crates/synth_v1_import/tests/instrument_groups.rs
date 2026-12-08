//! Cross-graph editor groups, collision policies and final witnessed references.
#[path = "support/project_conversion_fixture.rs"]
mod shared;
use serde_json::{Value, json};
use synth_core::{InstrumentId as LegacyId, ModuleType};
use synth_project_v2::{
    document::{PatchMetadata, ProjectDocument},
    editor::EditorLayoutScope,
};
use synth_v1_import::{
    authoring::{
        copy::legacy_modules::connections::LegacyConnectionCount, saved_modules::SavedModuleCount,
    },
    conversion::{catalogue::Catalogue, graph_parts::*, project::*, report::*, source::*},
};
fn node(id: &str, kind: ModuleType) -> Value {
    json!({"id":id,"type":kind,"position":[0,0]})
}
fn group(id: Value, members: Value) -> Value {
    json!({"id":id,"name":"Group","color":"#12345678","members":members,"collapsed":true,"position":[0.125,-0.25],"exposed_inputs":[],"exposed_outputs":[]})
}
fn port(label: &str, id: &str, name: &str) -> Value {
    json!({"label":label,"module_id":id,"port":name})
}
fn limits() -> ProjectGroupLimits {
    ProjectGroupLimits {
        fields: SourceRecordFieldCount::new(100),
        groups: ProjectGroupCount::new(100),
        members: ProjectGroupMemberCount::new(100),
        ports: ProjectExposedPortCount::new(100),
    }
}
fn setup(groups: Value, nodes: Value) -> (shared::Fixture, GraphParts) {
    setup_rows(
        &json!([{"id":7,"patch":{"modules":nodes,"connections":[],"groups":groups}}]).to_string(),
    )
}
fn setup_rows(rows: &str) -> (shared::Fixture, GraphParts) {
    let mut f = shared::Fixture::new(rows);
    let source = f.capture.primary().clone();
    let ReservedOwnerResolution::Reserved(ReservedProjectOwner::Instrument(owner)) = f
        .owners
        .resolve(
            &source,
            &f.allocation,
            &f.authority,
            ProjectOwnerKey::Instrument(LegacyId::new(7)),
        )
        .unwrap()
    else {
        panic!("instrument owner");
    };
    let record = ProjectSourceRecord::capture(
        source.clone(),
        JsonPointer::parse("/instruments/0".into()).unwrap(),
        ProjectRecordKind::Instrument,
        SourceRecordFieldCount::new(100),
    )
    .unwrap();
    let path = record.field("patch").unwrap().unwrap().path().clone();
    let converted = convert_graph_parts(
        source,
        path,
        owner.graphs(),
        &Catalogue::builtin().unwrap(),
        f.allocation,
        GraphSourceLimits {
            modules: SavedModuleCount::new(100),
            connections: LegacyConnectionCount::new(100),
        },
    )
    .unwrap();
    f.allocation = converted.allocation;
    let GraphConversionOutcome::Retained { parts, .. } = converted.outcome else {
        panic!("graph");
    };
    (f, *parts)
}
fn convert(
    mut f: shared::Fixture,
    parts: &GraphParts,
    budget: ProjectGroupLimits,
) -> (shared::Fixture, ConvertedInstrumentGroups) {
    let converted = convert_instrument_groups(
        ProjectGroupContext {
            owners: &f.owners,
            authority: &f.authority,
            source_id: LegacyId::new(7),
            catalogue: &Catalogue::builtin().unwrap(),
            limits: budget,
        },
        parts,
        f.allocation,
    )
    .unwrap();
    f.allocation = converted.allocation;
    (f, converted.converted)
}
fn native(
    f: &shared::Fixture,
    groups: &ConvertedInstrumentGroups,
    parts: &GraphParts,
) -> ProjectDocument {
    let metadata:PatchMetadata=serde_json::from_value(json!({"name":"Groups","version":"1","description":null,"notes":null,"author":null,"color":null,"tags":[]})).unwrap();
    let mut instrument = shared::instrument(groups.owner(), &metadata);
    instrument.patch.graph = parts.voice.clone();
    instrument.channel.inserts = parts.effects.clone();
    instrument.channel.insert_order = parts.effects.nodes.iter().map(|node| node.id).collect();
    let mut data = f.candidate.clone();
    data.instruments.push(instrument);
    data.editor.layouts.push(groups.layout().clone());
    data.allocation = f.allocation.candidate_snapshot(&f.authority).unwrap();
    data.validate(&f.assets).unwrap()
}
fn budgets() -> ReportLimits {
    ReportLimits {
        entries: ReportEntries::new(10_000),
        encoded_bytes: ReportBytes::new(2_000_000),
        native_capture_bytes: ReportBytes::new(2_000_000),
        native_index_values: JsonValueCount::new(20_000),
        native_index_pointer_bytes: JsonPointerBytes::new(1_000_000),
    }
}
fn emit(f: &shared::Fixture, groups: ConvertedInstrumentGroups, native: &ProjectDocument) -> Value {
    let catalogue = Catalogue::builtin().unwrap();
    let mut builder =
        ReportBuilder::new_v4(f.capture.clone(), native, &catalogue, budgets()).unwrap();
    groups.emit_report(&mut builder).unwrap();
    serde_json::from_str(builder.finish().unwrap().export_json()).unwrap()
}
fn report_rows(value: &Value) -> Vec<&Value> {
    value["entries"].as_array().unwrap().iter().collect()
}
#[test]
fn one_instrument_group_retains_voice_effect_members_ports_color_and_position() {
    let delay = format!("{}-2", ModuleType::Delay.prefix());
    let mut source = group(json!(0), json!(["amp-1", delay]));
    source["exposed_inputs"] = json!([
        port("Voice", "amp-1", "in"),
        port("Unknown effect port", &delay, "in_l")
    ]);
    source["exposed_outputs"] = json!([port("Voice", "amp-1", "left")]);
    let (f, parts) = setup(
        json!([source]),
        json!([
            node("amp-1", ModuleType::Amplifier),
            node(&delay, ModuleType::Delay)
        ]),
    );
    let (f, converted) = convert(f, &parts, limits());
    assert_eq!(
        converted.layout().scope,
        EditorLayoutScope::Instrument {
            instrument: converted.owner().instrument()
        }
    );
    let group = &converted.layout().groups[0];
    assert_eq!(group.members.len(), 2);
    assert_eq!(group.name, "Group");
    assert_eq!(
        group.color.map(|color| color.as_rgba()),
        Some([0x12, 0x34, 0x56, 0x78])
    );
    assert_eq!(group.position.x.as_f32(), 0.125);
    assert_eq!(group.position.y.as_f32(), -0.25);
    assert!(group.collapsed);
    assert_eq!(group.inputs.len(), 1);
    assert_eq!(group.inputs[0].node, parts.voice.nodes[0].id);
    assert!(group.members.contains(&parts.effects.nodes[0].id));
    assert_eq!(group.outputs[0].port.as_str(), "out_l");
    let document = native(&f, &converted, &parts);
    let report = emit(&f, converted, &document);
    assert!(report.to_string().contains("source_type"));
    assert!(
        report
            .to_string()
            .contains("v1_group_editor_load_projection")
    );
    assert!(report_rows(&report).iter().any(|row| row["source_path"]
        == "/instruments/0/patch/groups/0/id"
        && row["action"]["destination"]["kind"] == "entity"));
    assert!(
        report_rows(&report)
            .iter()
            .any(|row| row["source_path"] == "/instruments/0/patch"
                && row["action"]["destination"]["kind"] == "entity")
    );
}
#[test]
fn group_identity_collisions_include_malformed_siblings_and_keep_full_u32_unique_owner() {
    let mut duplicate = group(json!(0), json!(["amp-1"]));
    duplicate["name"] = json!(false);
    let (f, parts) = setup(
        json!([
            group(json!(0), json!([])),
            duplicate,
            group(json!(u32::MAX), json!(["amp-1"]))
        ]),
        json!([node("amp-1", ModuleType::Amplifier)]),
    );
    let (f, converted) = convert(f, &parts, limits());
    assert_eq!(converted.layout().groups.len(), 1);
    let document = native(&f, &converted, &parts);
    let report = emit(&f, converted, &document);
    for index in 0..2 {
        assert!(report_rows(&report).iter().any(|row| row["source_path"]
            == format!("/instruments/0/patch/groups/{index}")
            && row["action"]["reason"] == "invalid_identity"));
    }
}
#[test]
fn competing_memberships_are_removed_everywhere_without_source_order_winner() {
    for reverse in [false, true] {
        let mut a = group(json!(1), json!(["amp-1", "osc-2", "osc-2"]));
        a["exposed_outputs"] = json!([
            port("conflict", "amp-1", "out"),
            port("kept", "osc-2", "out")
        ]);
        let b = group(json!(2), json!(["amp-1"]));
        let groups = if reverse {
            json!([b, a])
        } else {
            json!([a, b])
        };
        let (f, parts) = setup(
            groups,
            json!([
                node("amp-1", ModuleType::Amplifier),
                node("osc-2", ModuleType::Oscillator)
            ]),
        );
        let (f, converted) = convert(f, &parts, limits());
        assert_eq!(
            converted
                .layout()
                .groups
                .iter()
                .map(|group| group.members.len())
                .sum::<usize>(),
            1
        );
        let kept = converted
            .layout()
            .groups
            .iter()
            .find(|group| !group.members.is_empty())
            .unwrap();
        assert_eq!(kept.outputs.len(), 1);
        assert_eq!(kept.outputs[0].label, "kept");
        let document = native(&f, &converted, &parts);
        let report = emit(&f, converted, &document);
        assert!(report.to_string().contains("dependent_omission"));
    }
}
#[test]
fn duplicate_exposures_wrong_directions_missing_members_and_omitted_nodes_keep_valid_siblings() {
    let fooglers = format!("{}-1", ModuleType::Fooglers.prefix());
    let mut source = group(json!(3), json!(["amp-1", fooglers, "unknown-1", false]));
    source["exposed_outputs"] = json!([
        port("one", "amp-1", "left"),
        port("two", "amp-1", "out_l"),
        port("wrong", "amp-1", "in"),
        port("Fooglers output", &fooglers, "out"),
        port("not member", "osc-2", "out"),
        port("kept", "amp-1", "out_r")
    ]);
    let (f, parts) = setup(
        json!([source]),
        json!([
            node("amp-1", ModuleType::Amplifier),
            node("osc-2", ModuleType::Oscillator),
            node(&fooglers, ModuleType::Fooglers)
        ]),
    );
    let (f, converted) = convert(f, &parts, limits());
    let group = &converted.layout().groups[0];
    assert_eq!(group.members.len(), 2);
    assert_eq!(group.outputs.len(), 2);
    assert_eq!(group.outputs[0].label, "Fooglers output");
    let document = native(&f, &converted, &parts);
    let report = emit(&f, converted, &document);
    assert!(report.to_string().contains("invalid_topology"));
}
#[test]
fn positional_records_and_short_defaults_keep_actual_coordinates_and_unknown_tails() {
    let source = json!([
        [
            0,
            "Positional",
            null,
            ["amp-1"],
            true,
            [0.1, -0.0],
            [],
            [["Alias", "amp-1", "left", 125]],
            125
        ],
        [9]
    ]);
    let patch = json!([
        "Patch",
        null,
        "1",
        null,
        null,
        null,
        [],
        [["amp-1", "amplifier", [0, 0]]],
        [],
        source
    ]);
    let (f, parts) = setup_rows(&json!([{"id":7,"patch":patch}]).to_string());
    let (f, converted) = convert(f, &parts, limits());
    assert_eq!(converted.layout().groups.len(), 2);
    assert_eq!(converted.layout().groups[1].name, "");
    assert!(converted.layout().groups[1].members.is_empty());
    let document = native(&f, &converted, &parts);
    let report = emit(&f, converted, &document);
    let rows = report_rows(&report);
    assert!(
        rows.iter()
            .any(|row| row["source_path"] == "/instruments/0/patch/9/0/8"
                && row["action"]["reason"] == "unknown_field")
    );
    assert!(
        rows.iter()
            .any(|row| row["source_path"] == "/instruments/0/patch/9/0/7/0/3"
                && row["action"]["reason"] == "unknown_field")
    );
    assert!(
        rows.iter()
            .any(|row| row["source_path"] == "/instruments/0/patch/9/1"
                && row["action"]["reason"] == "native_default")
    );
    assert!(
        !rows
            .iter()
            .any(|row| row["source_path"].as_str().unwrap().contains("/groups/"))
    );
}
#[test]
fn raw_and_nested_limits_are_charged_before_invalid_or_colliding_owners_are_filtered() {
    for case in 0..4 {
        let mut source = group(json!(null), json!(["amp-1", "amp-1", "amp-1"]));
        let mut budget = limits();
        let groups = match case {
            0 => {
                budget.groups = ProjectGroupCount::new(2);
                json!([null, false, []])
            }
            1 => {
                budget.members = ProjectGroupMemberCount::new(2);
                json!([source])
            }
            2 => {
                budget.ports = ProjectExposedPortCount::new(1);
                source["exposed_outputs"] = json!([null, null]);
                json!([source])
            }
            _ => {
                budget.fields = SourceRecordFieldCount::new(8);
                source["position"] = json!([0, 0, 0, 0, 0, 0, 0, 0, 0]);
                json!([source])
            }
        };
        let (f, parts) = setup(groups, json!([node("amp-1", ModuleType::Amplifier)]));
        assert!(
            convert_instrument_groups(
                ProjectGroupContext {
                    owners: &f.owners,
                    authority: &f.authority,
                    source_id: LegacyId::new(7),
                    catalogue: &Catalogue::builtin().unwrap(),
                    limits: budget
                },
                &parts,
                f.allocation
            )
            .is_err()
        );
    }
}
#[test]
fn final_group_and_native_port_shape_tampering_poison_report_completion() {
    let (_, replacement) = setup(json!([]), json!([node("osc-2", ModuleType::Oscillator)]));
    for case in 0..6 {
        let mut source = group(json!(1), json!(["amp-1"]));
        source["exposed_inputs"] = json!([port("Input", "amp-1", "in")]);
        let (f, parts) = setup(
            json!([source]),
            json!([node("amp-1", ModuleType::Amplifier)]),
        );
        let (f, converted) = convert(f, &parts, limits());
        let document = native(&f, &converted, &parts);
        let mut data = document.data().clone();
        if case == 0 {
            data.editor.layouts[0].groups[0].name = "changed".into();
        }
        if case == 1 {
            data.instruments[0].patch.graph.nodes[0].description = "changed".into();
        }
        if case == 2 {
            data.editor.layouts[0].groups.clear();
        }
        if case == 5 {
            // Native validation checks group membership, but not this port's
            // direction/existence. The conversion receipt must catch the change.
            data.instruments[0].patch.graph.nodes[0].definition =
                replacement.voice.nodes[0].definition.clone();
        }
        let document = data.validate(&f.assets).unwrap();
        let catalogue = Catalogue::builtin().unwrap();
        let mut budget = budgets();
        if case == 3 {
            budget.entries = ReportEntries::new(0);
        }
        let capture = if case == 4 {
            shared::Fixture::new("[]").capture
        } else {
            f.capture.clone()
        };
        let mut builder = ReportBuilder::new_v4(capture, &document, &catalogue, budget).unwrap();
        assert!(converted.emit_report(&mut builder).is_err());
        assert!(builder.finish().is_err());
    }
}

#[test]
fn foreign_capture_and_a_fresh_batch_cannot_reuse_source_scoped_group_bindings() {
    let (f, parts) = setup(
        json!([group(json!(0), json!(["amp-1"]))]),
        json!([node("amp-1", ModuleType::Amplifier)]),
    );
    let (foreign, _) = setup(
        json!([group(json!(0), json!(["amp-1"]))]),
        json!([node("amp-1", ModuleType::Amplifier)]),
    );
    let catalogue = Catalogue::builtin().unwrap();
    assert!(
        convert_instrument_groups(
            ProjectGroupContext {
                owners: &foreign.owners,
                authority: &foreign.authority,
                source_id: LegacyId::new(7),
                catalogue: &catalogue,
                limits: limits()
            },
            &parts,
            foreign.allocation
        )
        .is_err()
    );
    assert!(
        convert_instrument_groups(
            ProjectGroupContext {
                owners: &f.owners,
                authority: &f.authority,
                source_id: LegacyId::new(7),
                catalogue: &catalogue,
                limits: limits()
            },
            &parts,
            f.authority.begin()
        )
        .is_err()
    );
}
#[test]
fn native_layout_and_group_reordering_preserve_stable_report_destinations() {
    let (f, parts) = setup(
        json!([
            group(json!(0), json!(["amp-1"])),
            group(json!(1), json!([]))
        ]),
        json!([node("amp-1", ModuleType::Amplifier)]),
    );
    let (f, converted) = convert(f, &parts, limits());
    let document = native(&f, &converted, &parts);
    let mut data = document.data().clone();
    data.editor.layouts[0].groups.reverse();
    data.editor.layouts[0].nodes.reverse();
    let document = data.validate(&f.assets).unwrap();
    emit(&f, converted, &document);
}
