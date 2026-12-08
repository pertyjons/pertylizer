#[allow(unused_imports)]
use synth_v1_import::prelude::*;
// Actual V1 ProjectFile groups pass through the complete fresh-namespace route.
use synth_project_v2::{
    authoring::copy::{CopyByteCount, CopyChoiceCount, CopyEntityCount, CopyLimits},
    editor::EditorLayoutScope,
    values::ProjectColor,
};

fn grouped_project(color: serde_json::Value) -> serde_json::Value {
    let mut raw = project();
    for instrument in raw["instruments"].as_array_mut().unwrap() {
        let members: Vec<_> = instrument["patch"]["modules"].as_array().unwrap()
            .iter().map(|module| module["id"].clone()).collect();
        assert!(!members.is_empty());
        instrument["patch"]["groups"] = json!([
            {"id":0,"name":"Voice and effects Ω","members":members,"collapsed":true,
                "position":{"x":-127.25,"y":64.5},"color":color,
                "exposed_inputs":[{"label":"in Ω","module_id":"amp-1","port":"in"}],
                "exposed_outputs":[{"label":"wet","module_id":"amp-1","port":"out"}]},
            {"id":u32::MAX,"name":"Empty authored group","members":[],"collapsed":false,
                "position":{"x":0.0,"y":-0.0}}
        ]);
    }
    raw
}

#[test]
fn actual_v1_editor_groups_open_reload_and_copy_with_voice_and_effect_references() {
    for (raw_color, expected) in [
        (json!(null), None),
        (json!(" #aBcD12 "), Some(ProjectColor::new([171,205,18,255]))),
        (json!("#12345600"), Some(ProjectColor::new([18,52,86,0]))),
    ] {
        let raw = grouped_project(raw_color);
        let old: pertylizer::project::ProjectFile = serde_json::from_value(raw.clone()).unwrap();
        let mut registry = OpenInstanceRegistry::new(OpenInstanceCount::new(4));
        let (owner, receipts) = open(&mut registry, &raw, 41, 42, &[]);
        let before = owner.snapshot();
        let data = before.document().data();
        for (source, instrument) in old.instruments.iter().zip(&data.instruments) {
            let layout = data.editor.layouts.iter().find(|layout| {
                layout.scope == EditorLayoutScope::Instrument { instrument: instrument.id }
            }).unwrap();
            assert_eq!(layout.groups.len(), 2);
            let group = &layout.groups[0];
            assert_eq!(group.name, source.patch.groups[0].name);
            assert_eq!(group.color, expected);
            assert_eq!(group.collapsed, source.patch.groups[0].collapsed);
            assert_eq!(group.position.x.as_f32(), source.patch.groups[0].position.x);
            assert_eq!(group.position.y.as_f32(), source.patch.groups[0].position.y);
            assert_eq!(group.members.len(), source.patch.modules.len());
            assert_eq!(group.inputs[0].label, "in Ω");
            assert_eq!(group.inputs[0].port.as_str(), "in");
            assert!(group.members.contains(&group.inputs[0].node));
            assert_eq!(group.outputs[0].node, group.inputs[0].node);
            assert_eq!(layout.nodes.len(), source.patch.modules.len());
            for member in &group.members {
                assert!(layout.nodes.iter().any(|node| node.node == *member));
            }
            assert!(instrument.patch.graph.nodes.iter().any(|node| group.members.contains(&node.id)));
            assert!(instrument.channel.inserts.nodes.iter().any(|node| group.members.contains(&node.id)));
            assert_eq!(layout.groups[1].name, "Empty authored group");
            assert!(layout.groups[1].members.is_empty());
            assert_eq!(layout.groups[1].color, None);
        }
        assert!(receipts.source().raw().contains("Voice and effects"));
        assert_reload(&owner);
        let copy = registry.copy_independent_with(
            before.clone(), &[], CopyLimits {
                selected_entities: CopyEntityCount::new(10000),
                binding_choices: CopyChoiceCount::new(10000),
                captured_document_bytes: CopyByteCount::new(10_000_000),
                prepared_document_bytes: CopyByteCount::new(10_000_000),
                referenced_asset_bytes: CopyByteCount::new(10_000_000),
            },
            |bytes| { bytes.fill(43); Ok(()) },
            |bytes| { bytes.fill(44); Ok(()) },
        ).unwrap();
        assert_reload(&copy);
        let copied = copy.snapshot();
        let target = copied.document().data();
        assert_ne!(target.allocation.namespace(), data.allocation.namespace());
        for (original, replacement) in data.editor.layouts.iter().filter(|l| !l.groups.is_empty())
            .zip(target.editor.layouts.iter().filter(|l| !l.groups.is_empty())) {
            assert_ne!(original.id, replacement.id);
            assert_ne!(original.scope, replacement.scope);
            for (a,b) in original.groups.iter().zip(&replacement.groups) {
                assert_ne!(a.id,b.id);
                assert_eq!(a.name,b.name);
                assert_eq!(a.color,b.color);
                assert_eq!(a.position,b.position);
                assert_eq!(a.collapsed,b.collapsed);
                assert_eq!(a.members.len(),b.members.len());
                for node in &b.members {
                    assert!(!a.members.contains(node));
                    assert!(replacement.nodes.iter().any(|layout| layout.node == *node));
                }
                for port in b.inputs.iter().chain(&b.outputs) {
                    assert!(b.members.contains(&port.node));
                }
            }
        }
        assert!(owner.is_current(&before));
    }
}

#[test]
fn invalid_editor_groups_refuse_before_final_registry_mint() {
    let base = grouped_project(json!(null));
    let mut variants = Vec::new();
    for bad in [json!("invalid"), json!("#123"), json!(false)] {
        let mut raw = base.clone();
        raw["instruments"][0]["patch"]["groups"][0]["color"] = bad;
        variants.push(raw);
    }
    for (key, bad) in [
        ("members", json!(["amp-65535"])),
        ("members", json!(["unknown-1"])),
        ("members", json!([base["instruments"][0]["patch"]["modules"][0]["id"],base["instruments"][0]["patch"]["modules"][0]["id"]])),
        ("position", json!({"x":null,"y":0.0})),
        ("extra", json!(true)),
    ] {
        let mut raw = base.clone();
        raw["instruments"][0]["patch"]["groups"][0][key] = bad;
        variants.push(raw);
    }
    let mut duplicate_id = base.clone();
    duplicate_id["instruments"][0]["patch"]["groups"][1]["id"] = json!(0);
    variants.push(duplicate_id);
    let mut overlapping = base.clone();
    overlapping["instruments"][0]["patch"]["groups"][1]["members"] =
        json!([base["instruments"][0]["patch"]["modules"][0]["id"]]);
    variants.push(overlapping);
    let mut outside = base.clone();
    outside["instruments"][0]["patch"]["groups"][0]["members"] = json!([]);
    variants.push(outside);
    let mut dangling_port = base.clone();
    dangling_port["instruments"][0]["patch"]["groups"][0]["exposed_inputs"][0]["module_id"] = json!("amp-65535");
    variants.push(dangling_port);
    for raw in variants {
        let mut registry = OpenInstanceRegistry::new(OpenInstanceCount::new(2));
        let mut mint_calls = 0;
        let result = registry.open_legacy_project_with(
            root_request(&raw.to_string(), LegacyProjectFocusInterpretation::V1LoadFallback),
            options(&[]), join_limits(),
            |r| Ok::<_, Infallible>(open_contexts(r)),
            |bytes| { bytes.fill(45); Ok(()) },
            |bytes| { mint_calls += 1; bytes.fill(46); Ok(()) },
        );
        assert!(result.is_err(), "invalid group was admitted: {raw}");
        assert_eq!(mint_calls,0);
        assert_eq!(registry.registered_count().get(),0);
    }
}


#[test]
fn editor_group_positions_use_actual_v1_numeric_decoding() {
    for scalar in ["0.5000000298023224", "0.5000000298023225", "0.2500000149011612", "0.9999999701976776", "5.000000298023224e-1", "-0.0"] {
        let mut raw = grouped_project(json!(null));
        raw["instruments"][0]["patch"]["groups"][0]["name"] = json!("Numeric position");
        raw["instruments"][0]["patch"]["groups"][0]["position"]["x"] = json!(345678.0);
        let text = raw.to_string().replace("345678.0", scalar);
        let old: pertylizer::project::ProjectFile = serde_json::from_str(&text).unwrap();
        let mut registry = OpenInstanceRegistry::new(OpenInstanceCount::new(2));
        let (owner, _) = registry.open_legacy_project_with(
            root_request(&text, LegacyProjectFocusInterpretation::V1LoadFallback),
            options(&[]), join_limits(),
            |r| Ok::<_, Infallible>(open_contexts(r)),
            |bytes| { bytes.fill(47); Ok(()) },
            |bytes| { bytes.fill(48); Ok(()) },
        ).unwrap();
        let snapshot = owner.snapshot();
        let position = snapshot.document().data().editor.layouts.iter()
            .flat_map(|layout| &layout.groups)
            .find(|group| group.name == "Numeric position").unwrap().position.x.as_f32();
        let source = old.instruments[0].patch.groups[0].position.x;
        assert_eq!(position, source, "source {scalar}");
        assert_eq!(position.to_bits(), if source == 0.0 { 0.0_f32.to_bits() } else { source.to_bits() });
        assert_reload(&owner);
    }
}

#[test]
fn direct_instrument_import_groups_publish_once_and_layout_conflict_preserves_owner() {
    use crate::imported_instrument_shells as shell;
    use synth_project_v2::editor::{CanvasPosition, Viewport};
    let mut owner = shell::owner();
    let before = owner.snapshot();
    let mut raw = shell::instrument(0, true);
    raw["patch"]["groups"] = json!([{
        "id":0,"name":"Combined surface","members":["amp-1","dly-1"],
        "collapsed":false,"position":{"x":0.0,"y":0.0},
        "exposed_inputs":[{"label":"Audio","module_id":"amp-1","port":"in"}]
    }]);
    let plan = shell::plan(&owner, vec![raw]);
    let mut bad = shell::inputs(&plan);
    bad[0].layout.viewport = Some(Viewport {
        origin: CanvasPosition { x: 1.0.try_into().unwrap(), y: 2.0.try_into().unwrap() },
        zoom: 1.0.try_into().unwrap(),
    });
    assert!(plan.prepare(&owner, bad).is_err());
    assert!(owner.is_current(&before));
    let prepared = plan.prepare(&owner, shell::inputs(&plan)).unwrap();
    assert!(owner.is_current(&before));
    let binding = plan.bindings().next().unwrap();
    let layout = prepared.snapshot().candidate().data().editor.layouts.iter()
        .find(|layout| layout.scope == EditorLayoutScope::Instrument { instrument: binding.instance() }).unwrap();
    assert_eq!(layout.groups[0].members.len(),2);
    let publication = owner.commit(prepared.into_parts().0).unwrap();
    assert_eq!(publication.snapshot().revision().ordinal().as_u64(), before.revision().ordinal().as_u64()+1);
    assert_reload(&owner);
}

#[test]
fn editor_group_port_names_and_directions_are_validated_and_legacy_outputs_remap() {
    for (old_name, native_name) in [("left","out_l"),("right","out_r"),("out","out")] {
        let mut raw = grouped_project(json!(null));
        for instrument in raw["instruments"].as_array_mut().unwrap() {
            instrument["patch"]["groups"][0]["exposed_outputs"][0]["port"] = json!(old_name);
        }
        let mut registry = OpenInstanceRegistry::new(OpenInstanceCount::new(2));
        let (owner,_) = open(&mut registry,&raw,49,50,&[]);
        let snapshot = owner.snapshot();
        for layout in &snapshot.document().data().editor.layouts {
            if let Some(group) = layout.groups.first() {
                assert_eq!(group.outputs[0].port.as_str(),native_name);
            }
        }
        assert_reload(&owner);
    }
    for (side, node, port) in [
        ("exposed_inputs","amp-1","out"),
        ("exposed_outputs","amp-1","in"),
        ("exposed_outputs","amp-1","absent"),
        ("exposed_inputs","dly-1","in"),
        ("exposed_outputs","dly-1","out"),
        ("exposed_inputs","amp-1","left"),
    ] {
        let mut raw = grouped_project(json!(null));
        raw["instruments"][0]["patch"]["groups"][0][side][0]["module_id"] = json!(node);
        raw["instruments"][0]["patch"]["groups"][0][side][0]["port"] = json!(port);
        let mut registry = OpenInstanceRegistry::new(OpenInstanceCount::new(2));
        let mut mints = 0;
        let result = registry.open_legacy_project_with(
            root_request(&raw.to_string(), LegacyProjectFocusInterpretation::V1LoadFallback),
            options(&[]),join_limits(),
            |r| Ok::<_,Infallible>(open_contexts(r)),
            |bytes| { bytes.fill(51); Ok(()) },
            |bytes| { mints+=1; bytes.fill(52); Ok(()) },
        );
        assert!(result.is_err(),"{side}.{node}.{port} was accepted");
        assert_eq!(mints,0);
        assert_eq!(registry.registered_count().get(),0);
    }
}
