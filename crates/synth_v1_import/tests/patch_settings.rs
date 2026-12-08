//! Embedded settings, complete native order and immutable source insertion facts.
#[path = "support/project_conversion_fixture.rs"]
mod shared;
use serde_json::{Value, json};
use std::sync::Arc;
use synth_core::{InstrumentId as LegacyId, ModuleType};
use synth_project_v2::{
    document::{InstrumentInstance, PatchMetadata, ProjectDocument},
    identity::{ChannelId, NodeId},
};
use synth_v1_import::{
    authoring::{
        copy::legacy_modules::{
            connections::LegacyConnectionCount, effects::LegacyEffectOrderCount,
        },
        saved_modules::SavedModuleCount,
    },
    conversion::{catalogue::Catalogue, graph_parts::*, project::*, report::*, source::*},
};
fn limits() -> PatchSettingsLimits {
    PatchSettingsLimits {
        fields: SourceRecordFieldCount::new(100),
        order: LegacyEffectOrderCount::new(100),
    }
}
fn metadata() -> PatchMetadata {
    serde_json::from_value(
        json!({"name":"Prepared patch","version":"1","description":null,
        "notes":null,"author":null,"color":null,"tags":[]}),
    )
    .unwrap()
}
fn module(kind: ModuleType, id: &str) -> String {
    json!({"id":id,"type":kind,"position":{"x":0,"y":0},"parameters":{}}).to_string()
}
fn normal_modules() -> Vec<String> {
    (1..=3)
        .map(|index| module(ModuleType::Chorus, &format!("chr-{index}")))
        .collect()
}
fn rows(settings: Option<&str>, modules: &[String]) -> String {
    let settings = settings
        .map(|value| format!(",\"settings\":{value}"))
        .unwrap_or_default();
    format!(
        r#"[{{"id":7,"patch":{{"modules":[{}],"connections":[]{settings}}}}}]"#,
        modules.join(",")
    )
}
fn prepared(f: &shared::Fixture) -> PreparedPatchSettings {
    prepare_instrument_patch_settings(
        &f.owners,
        &f.allocation,
        &f.authority,
        LegacyId::new(7),
        limits(),
    )
    .unwrap()
}
fn build(
    settings: Option<&str>,
    modules: &[String],
) -> (shared::Fixture, PreparedPatchSettings, GraphParts) {
    let mut f = shared::Fixture::new(&rows(settings, modules));
    let settings = prepared(&f);
    let catalogue = Catalogue::builtin().unwrap();
    let converted = convert_graph_parts(
        f.capture.primary().clone(),
        settings.patch_path().clone(),
        settings.owner().graphs(),
        &catalogue,
        f.allocation,
        GraphSourceLimits {
            modules: SavedModuleCount::new(100),
            connections: LegacyConnectionCount::new(100),
        },
    )
    .unwrap();
    f.allocation = converted.allocation;
    let GraphConversionOutcome::Retained { parts, .. } = converted.outcome else {
        panic!("retained graph")
    };
    (f, settings, *parts)
}
fn node(
    f: &shared::Fixture,
    settings: &PreparedPatchSettings,
    parts: &GraphParts,
    key: &str,
) -> NodeId {
    let ModuleResolution::Retained(binding) = parts
        .bindings
        .resolve(f.capture.primary(), settings.patch_path(), key)
        .unwrap()
    else {
        panic!("retained key {key}")
    };
    binding.node()
}
fn instrument(settings: &ConvertedPatchSettings, parts: &GraphParts) -> InstrumentInstance {
    let mut instrument = shared::instrument(settings.owner(), &metadata());
    instrument.patch.graph = parts.voice.clone();
    instrument.channel.inserts = parts.effects.clone();
    settings.apply_to(&mut instrument).unwrap();
    instrument
}
fn make_native(
    f: &shared::Fixture,
    settings: &ConvertedPatchSettings,
    parts: &GraphParts,
) -> ProjectDocument {
    let mut data = f.candidate.clone();
    data.instruments.push(instrument(settings, parts));
    data.allocation = f.allocation.candidate_snapshot(&f.authority).unwrap();
    data.validate(&f.assets).unwrap()
}
fn report_limits() -> ReportLimits {
    ReportLimits {
        entries: ReportEntries::new(200),
        encoded_bytes: ReportBytes::new(200_000),
        native_capture_bytes: ReportBytes::new(200_000),
        native_index_values: JsonValueCount::new(20_000),
        native_index_pointer_bytes: JsonPointerBytes::new(200_000),
    }
}
fn emit(
    f: &shared::Fixture,
    settings: ConvertedPatchSettings,
    native: &ProjectDocument,
) -> ConversionReport {
    let catalogue = Catalogue::builtin().unwrap();
    let mut report =
        ReportBuilder::new_v4(f.capture.clone(), native, &catalogue, report_limits()).unwrap();
    settings.emit_report(&mut report).unwrap();
    report.finish().unwrap()
}
#[test]
fn requested_effects_precede_unmentioned_source_order_even_after_native_reordering() {
    for settings in [
        r#"{"master_volume":0.2,"bpm":132.0,"octave_offset":-7,"glide_time":0.3,"canvas_size":{"width":30,"height":40},"effect_chain_order":["chr-2"],"extra/key":1e1000}"#,
        r#"[0.2,132.0,-7,0.3,{"width":30,"height":40},["chr-2"],1e1000]"#,
    ] {
        let modules = [
            module(ModuleType::Chorus, "chr-3"),
            module(ModuleType::Chorus, "chr-1"),
            module(ModuleType::Chorus, "chr-2"),
        ];
        let (f, prepared, mut parts) = build(Some(settings), &modules);
        let expected = [
            node(&f, &prepared, &parts, "chr-2"),
            node(&f, &prepared, &parts, "chr-3"),
            node(&f, &prepared, &parts, "chr-1"),
        ];
        parts.effects.nodes.reverse();
        let converted = prepared.bind_graph(&parts).unwrap();
        assert_eq!(converted.preview_octave().as_i32(), -7);
        assert_eq!(converted.insert_order(), expected);
        let native = make_native(&f, &converted, &parts);
        let report = emit(&f, converted, &native);
        assert_eq!(
            report
                .entries()
                .filter(|row| matches!(
                    row.action(),
                    ReportAction::Omitted {
                        reason: Omission::SourceIgnored
                    }
                ))
                .count(),
            4
        );
        let extra = report
            .entries()
            .find(|row| {
                matches!(
                    row.action(),
                    ReportAction::Omitted {
                        reason: Omission::UnknownField
                    }
                )
            })
            .unwrap();
        assert_eq!(extra.original(), Some("1e1000"));
        assert!(report.entries().any(|row| row.native_json() == Some("-7")));
        let encoded: Value = serde_json::from_str(report.export_json()).unwrap();
        assert!(
            encoded
                .to_string()
                .contains("/instruments/0/channel/insert_order")
        );
        assert!(matches!(
            report.entries().last().unwrap().action(),
            ReportAction::Normalized {
                reason: Normalization::SourceSetter,
                ..
            }
        ));
        assert!(report.entries().any(
            |row| (row.path().as_str().ends_with("/effect_chain_order/0")
                || row.path().as_str().ends_with("/5/0"))
                && matches!(row.action(), ReportAction::Exact { .. })
        ));
    }
}
#[test]
fn order_aliases_duplicates_bad_roles_and_omitted_declarations_have_explicit_dispositions() {
    let mut modules = normal_modules();
    modules.push(module(ModuleType::Chorus, "chr-02"));
    modules.push(module(ModuleType::Oscillator, "osc-1"));
    let settings = r#"{"effect_chain_order":["chr-3","chr-01","chr-03","osc-1","chr-99","bad","",null,"chr-2"]}"#;
    let (f, prepared, parts) = build(Some(settings), &modules);
    let expected = [
        node(&f, &prepared, &parts, "chr-3"),
        node(&f, &prepared, &parts, "chr-1"),
    ];
    let converted = prepared.bind_graph(&parts).unwrap();
    assert_eq!(converted.insert_order(), expected);
    let native = make_native(&f, &converted, &parts);
    let report = emit(&f, converted, &native);
    assert!(matches!(
        report.entries().last().unwrap().action(),
        ReportAction::Normalized {
            reason: Normalization::SourceSetter,
            ..
        }
    ));
    for index in [0, 1] {
        let path = format!("/instruments/0/patch/settings/effect_chain_order/{index}");
        assert!(matches!(
            report
                .entries()
                .find(|row| row.path().as_str() == path)
                .unwrap()
                .action(),
            ReportAction::Exact { .. }
        ));
    }
    for (index, reason) in [
        (2, "source_ignored"),
        (3, "invalid_topology"),
        (4, "invalid_identity"),
        (5, "invalid_identity"),
        (6, "invalid_identity"),
        (7, "invalid_value"),
        (8, "dependent_omission"),
    ] {
        let path = format!("/instruments/0/patch/settings/effect_chain_order/{index}");
        let row = report
            .entries()
            .find(|row| row.path().as_str() == path)
            .unwrap();
        let ReportAction::Omitted { reason: actual } = row.action() else {
            panic!("{path}")
        };
        assert_eq!(serde_json::to_value(actual).unwrap(), reason);
    }
    // Supported native observations retain requested authoring order even though
    // the V1 project loader does not install them. GraphTrace owns that capability.
    let scope = format!("{}-1", ModuleType::Oscilloscope.prefix());
    let modules = [
        module(ModuleType::Chorus, "chr-1"),
        module(ModuleType::Oscilloscope, &scope),
    ];
    let settings = json!({"effect_chain_order":[scope,"chr-1"]}).to_string();
    let (f, prepared, parts) = build(Some(&settings), &modules);
    let expected = [
        node(&f, &prepared, &parts, &scope),
        node(&f, &prepared, &parts, "chr-1"),
    ];
    let converted = prepared.bind_graph(&parts).unwrap();
    assert_eq!(converted.insert_order(), expected);
    let native = make_native(&f, &converted, &parts);
    let _report = emit(&f, converted, &native);
}
#[test]
fn absent_empty_and_malformed_settings_default_at_real_source_coordinates() {
    for (settings, preview_path, original, reason) in [
        (
            None,
            "/instruments/0/patch/settings",
            None,
            Normalization::SourceDefault,
        ),
        (
            Some("{}"),
            "/instruments/0/patch/settings/octave_offset",
            None,
            Normalization::SourceDefault,
        ),
        (
            Some("[]"),
            "/instruments/0/patch/settings",
            Some("[]"),
            Normalization::SourceDefault,
        ),
        (
            Some("null"),
            "/instruments/0/patch/settings",
            Some("null"),
            Normalization::NativeDefault,
        ),
        (
            Some("false"),
            "/instruments/0/patch/settings",
            Some("false"),
            Normalization::NativeDefault,
        ),
        (
            Some(r#"{"octave_offset":null,"effect_chain_order":{}}"#),
            "/instruments/0/patch/settings/octave_offset",
            Some("null"),
            Normalization::NativeDefault,
        ),
    ] {
        let (f, prepared, parts) = build(settings, &normal_modules());
        let expected: Vec<_> = parts.effects.nodes.iter().map(|node| node.id).collect();
        let converted = prepared.bind_graph(&parts).unwrap();
        assert_eq!(converted.preview_octave().as_i32(), 0);
        assert_eq!(converted.insert_order(), expected);
        let native = make_native(&f, &converted, &parts);
        let report = emit(&f, converted, &native);
        let preview = report.entries().next().unwrap();
        assert_eq!(preview.path().as_str(), preview_path);
        assert_eq!(preview.original(), original);
        assert!(
            matches!(preview.action(),ReportAction::Normalized{reason:actual,..} if *actual==reason)
        );
        assert_eq!(report.entries().count(), 2);
        assert!(matches!(report.entries().nth(1).unwrap().action(),
            ReportAction::Normalized { reason: actual, .. } if *actual == reason));
    }
    let (f, prepared, parts) = build(Some(r#"{"effect_chain_order":[]}"#), &[]);
    let converted = prepared.bind_graph(&parts).unwrap();
    let native = make_native(&f, &converted, &parts);
    let report = emit(&f, converted, &native);
    assert!(matches!(
        report.entries().last().unwrap().action(),
        ReportAction::Exact { .. }
    ));
    for (settings, preview_reason, order_reason) in [
        (
            r#"{"octave_offset":null}"#,
            Normalization::NativeDefault,
            Normalization::SourceDefault,
        ),
        (
            r#"{"effect_chain_order":{}}"#,
            Normalization::SourceDefault,
            Normalization::NativeDefault,
        ),
    ] {
        let (f, prepared, parts) = build(Some(settings), &normal_modules());
        let converted = prepared.bind_graph(&parts).unwrap();
        let native = make_native(&f, &converted, &parts);
        let report = emit(&f, converted, &native);
        assert_eq!(report.entries().count(), 2);
        assert!(matches!(report.entries().next().unwrap().action(),
            ReportAction::Normalized { reason, .. } if *reason == preview_reason));
        assert!(matches!(report.entries().nth(1).unwrap().action(),
            ReportAction::Normalized { reason, .. } if *reason == order_reason));
    }
    for requested in [
        vec!["chr-1", "chr-2", "chr-3"],
        vec!["chr-2", "chr-1", "chr-3"],
        vec!["chr-03", "chr-+1", "chr-2"],
    ] {
        let raw = json!({"effect_chain_order":requested}).to_string();
        let (f, prepared, parts) = build(Some(&raw), &normal_modules());
        let expected: Vec<_> = requested
            .iter()
            .map(|key| node(&f, &prepared, &parts, key))
            .collect();
        let converted = prepared.bind_graph(&parts).unwrap();
        assert_eq!(converted.insert_order(), expected);
        let native = make_native(&f, &converted, &parts);
        let report = emit(&f, converted, &native);
        let order_rows: Vec<_> = report
            .entries()
            .filter(|row| {
                row.path()
                    .as_str()
                    .starts_with("/instruments/0/patch/settings/effect_chain_order")
            })
            .collect();
        assert_eq!(order_rows.len(), 4);
        assert!(
            order_rows
                .iter()
                .all(|row| matches!(row.action(), ReportAction::Exact { .. }))
        );
    }
}
#[test]
fn limits_and_original_allocation_authority_precede_filtering_and_publish_nothing() {
    let mut f = shared::Fixture::new(&rows(
        Some(r#"{"effect_chain_order":[null,null]}"#),
        &normal_modules(),
    ));
    let original = f.authority.snapshot().clone();
    let sibling = f.authority.begin();
    assert!(matches!(
        prepare_instrument_patch_settings(
            &f.owners,
            &sibling,
            &f.authority,
            LegacyId::new(7),
            limits()
        ),
        Err(PatchSettingsError::Reservation(
            ProjectReservationError::BatchContext
        ))
    ));
    let mut bounded = limits();
    bounded.order = LegacyEffectOrderCount::new(1);
    assert!(matches!(
        prepare_instrument_patch_settings(
            &f.owners,
            &f.allocation,
            &f.authority,
            LegacyId::new(7),
            bounded
        ),
        Err(PatchSettingsError::OrderLimit)
    ));
    assert_eq!(f.authority.snapshot(), &original);
    f.authority.restore(&original).unwrap();
    bounded.fields = SourceRecordFieldCount::new(0);
    assert!(matches!(
        prepare_instrument_patch_settings(
            &f.owners,
            &f.allocation,
            &f.authority,
            LegacyId::new(7),
            bounded
        ),
        Err(PatchSettingsError::Reservation(
            ProjectReservationError::Allocation(
                synth_project_v2::identity::AllocationError::StaleBatch
            )
        ))
    ));
    for patch in [r#"{"id":7}"#, r#"{"id":7,"patch":false}"#] {
        let f = shared::Fixture::new(&format!("[{patch}]"));
        assert!(
            prepare_instrument_patch_settings(
                &f.owners,
                &f.allocation,
                &f.authority,
                LegacyId::new(7),
                limits()
            )
            .is_err()
        );
    }
}
#[test]
fn binding_and_apply_preflight_refuse_foreign_source_changed_graphs_and_wrong_owners() {
    let (f, prepared, _) = build(None, &normal_modules());
    let (_, _, foreign) = build(None, &normal_modules());
    assert!(matches!(
        prepared.bind_graph(&foreign),
        Err(PatchSettingsError::Context)
    ));
    let (_, prepared, mut parts) = build(None, &normal_modules());
    let _removed = parts.effects.nodes.pop().unwrap();
    assert!(matches!(
        prepared.bind_graph(&parts),
        Err(PatchSettingsError::Context)
    ));
    let (_, prepared, mut parts) = build(None, &normal_modules());
    parts.effects.id = parts.voice.id;
    assert!(matches!(
        prepared.bind_graph(&parts),
        Err(PatchSettingsError::Context)
    ));
    let (mut f2, prepared, parts) = build(None, &normal_modules());
    let converted = prepared.bind_graph(&parts).unwrap();
    let mut target = instrument(&converted, &parts);
    target.channel.id = f2.allocation.allocate::<ChannelId>().unwrap();
    let original = target.clone();
    assert!(matches!(
        converted.apply_to(&mut target),
        Err(PatchSettingsError::Context)
    ));
    assert_eq!(target, original);
    assert!(Arc::ptr_eq(f.capture.primary(), f.owners.census().source()));
}
#[test]
fn report_rechecks_complete_order_preview_identity_and_budget_with_poisoned_failure() {
    let (f, _initial, parts) = build(
        Some(r#"{"octave_offset":3,"effect_chain_order":["chr-2"]}"#),
        &normal_modules(),
    );
    for case in 0..4 {
        // Each trace is consumed only once, all bound to the same source capture.
        let converted = prepared(&f).bind_graph(&parts).unwrap();
        let mut native = make_native(&f, &converted, &parts);
        if case < 2 {
            let mut changed = native.data().clone();
            if case == 0 {
                changed.instruments[0].channel.insert_order.swap(0, 1);
            } else {
                changed.instruments[0].performance.preview_octave =
                    synth_project_v2::values::PreviewOctave::new(4);
            }
            native = changed.validate(&f.assets).unwrap();
        }
        let source = if case == 2 {
            shared::Fixture::new(&rows(
                Some(r#"{"octave_offset":3,"effect_chain_order":["chr-2"]}"#),
                &normal_modules(),
            ))
            .capture
        } else {
            f.capture.clone()
        };
        let catalogue = Catalogue::builtin().unwrap();
        let mut budget = report_limits();
        if case == 3 {
            budget.entries = ReportEntries::new(1);
        }
        let mut report = ReportBuilder::new_v4(source, &native, &catalogue, budget).unwrap();
        assert!(converted.emit_report(&mut report).is_err());
        assert!(report.finish().is_err());
    }
}
