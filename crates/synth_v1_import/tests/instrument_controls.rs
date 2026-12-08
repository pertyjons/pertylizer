//! Authored instrument controls, real source coordinates and provisional owners.
#[path = "support/project_conversion_fixture.rs"]
mod shared;
use serde_json::{Value, json};
use std::sync::Arc;
use synth_core::InstrumentId as LegacyId;
use synth_project_v2::document::{MidiChannelSelection, PatchMetadata, ProjectDocument};
use synth_v1_import::conversion::{catalogue::Catalogue, project::*, report::*, source::*};
fn metadata() -> PatchMetadata {
    serde_json::from_value(
        json!({"name":"Unrelated patch","version":"1","description":null,
        "notes":null,"author":null,"color":null,"tags":[]}),
    )
    .unwrap()
}
fn convert(f: &shared::Fixture) -> ConvertedInstrumentControls {
    assert!(Arc::ptr_eq(f.capture.primary(), f.owners.census().source()));
    convert_instrument_controls(
        &f.owners,
        &f.allocation,
        &f.authority,
        LegacyId::new(7),
        SourceRecordFieldCount::new(100),
    )
    .unwrap()
}
fn native(f: &shared::Fixture, converted: &ConvertedInstrumentControls) -> ProjectDocument {
    let mut instrument = shared::instrument(converted.owner(), &metadata());
    converted.apply_to(&mut instrument).unwrap();
    let mut data = f.candidate.clone();
    data.instruments.push(instrument);
    data.allocation = f.allocation.candidate_snapshot(&f.authority).unwrap();
    data.validate(&f.assets).unwrap()
}
fn limits() -> ReportLimits {
    ReportLimits {
        entries: ReportEntries::new(200),
        encoded_bytes: ReportBytes::new(100_000),
        native_capture_bytes: ReportBytes::new(100_000),
        native_index_values: JsonValueCount::new(10_000),
        native_index_pointer_bytes: JsonPointerBytes::new(100_000),
    }
}
fn emit(
    f: &shared::Fixture,
    converted: ConvertedInstrumentControls,
    native: &ProjectDocument,
) -> ConversionReport {
    let catalogue = Catalogue::builtin().unwrap();
    let mut report =
        ReportBuilder::new_v4(f.capture.clone(), native, &catalogue, limits()).unwrap();
    converted.emit_report(&mut report).unwrap();
    report.finish().unwrap()
}
fn reasons(report: &ConversionReport, path: &str) -> Vec<Option<Normalization>> {
    report
        .entries()
        .filter(|row| row.path().as_str() == path)
        .filter_map(|row| match row.action() {
            ReportAction::Exact { .. } => Some(None),
            ReportAction::Normalized { reason, .. } => Some(Some(*reason)),
            _ => None,
        })
        .collect()
}
fn full() -> Value {
    json!({"id":7,"name":"Instrument","channel":3,"volume":0.75,"pan":-0.25,
        "muted":true,"solo":false,"key_range":[36,96],"transpose":-12.5,"oversampling":4,
        "category":6,"description":"Intent","color":"#12aBcD80","allocation_mode":"Legato",
        "stealing_strategy":"Quietest","unison_detune":23.5,"unison_spread":0.5,"max_voices":16,
        "velocity_amp_sensitivity":0.25,"velocity_filter_sensitivity":0.75,
        "sidechain_source_id":null,"patch":{}})
}
#[test]
fn all_owned_fields_keep_values_and_original_object_or_sequence_paths() {
    let object = full();
    let sequence: Value = [
        "id",
        "name",
        "channel",
        "volume",
        "pan",
        "muted",
        "solo",
        "key_range",
        "transpose",
        "oversampling",
        "category",
        "description",
        "color",
        "allocation_mode",
        "stealing_strategy",
        "unison_detune",
        "unison_spread",
        "max_voices",
        "velocity_amp_sensitivity",
        "velocity_filter_sensitivity",
        "sidechain_source_id",
        "patch",
    ]
    .iter()
    .map(|key| object[*key].clone())
    .collect();
    for source in [object, sequence] {
        let positional = source.is_array();
        let f = shared::Fixture::new(&json!([{"id":"bad"},source]).to_string());
        let converted = convert(&f);
        let v = converted.values();
        assert_eq!(v.name, "Instrument");
        assert_eq!(v.description, "Intent");
        assert_eq!(serde_json::to_value(v.category).unwrap(), "keys");
        assert_eq!(v.color.unwrap().as_rgba(), [18, 171, 205, 128]);
        assert_eq!(v.mix.volume.as_normalized().as_f32(), 0.75);
        assert_eq!(v.mix.pan.as_f32(), -0.25);
        assert!(v.mix.mute);
        assert!(
            matches!(v.midi_channel, MidiChannelSelection::Channel(channel) if channel.as_u8() == 3)
        );
        assert_eq!(
            serde_json::to_value(v.key_range).unwrap(),
            json!({"low":36,"high":96})
        );
        assert_eq!(v.transpose.as_semitones().as_f32(), -12.5);
        assert_eq!(v.max_voices.as_u32(), 16);
        assert_eq!(serde_json::to_value(v.allocation_mode).unwrap(), "legato");
        assert_eq!(
            serde_json::to_value(v.stealing_strategy).unwrap(),
            "quietest"
        );
        assert_eq!(serde_json::to_value(v.oversampling).unwrap(), "four");
        assert_eq!(v.unison_detune.as_cents().as_f32(), 23.5);
        assert_eq!(v.unison_spread.as_normalized().as_f32(), 0.5);
        assert_eq!(v.velocity_amp_sensitivity.as_normalized().as_f32(), 0.25);
        assert_eq!(v.velocity_filter_sensitivity.as_normalized().as_f32(), 0.75);
        let native = native(&f, &converted);
        let report = emit(&f, converted, &native);
        let path = if positional {
            "/instruments/1/3"
        } else {
            "/instruments/1/volume"
        };
        let row = report
            .entries()
            .find(|row| row.path().as_str() == path)
            .unwrap();
        assert!(matches!(row.action(), ReportAction::Exact { .. }));
        assert_eq!(row.native_json(), Some("0.75"));
        assert!(
            report
                .entries()
                .all(|row| row.path().as_str().starts_with("/instruments/1/"))
        );
        let solo = if positional {
            "/instruments/1/6"
        } else {
            "/instruments/1/solo"
        };
        assert!(report.entries().any(|row| row.path().as_str() == solo
            && matches!(
                row.action(),
                ReportAction::Omitted {
                    reason: Omission::SourceIgnored
                }
            )));
        assert!(
            report
                .export_json()
                .contains("/instruments/0/channel/mix/volume")
        );
    }
}
#[test]
fn numeric_decode_type_setter_and_native_defaults_have_distinct_dispositions() {
    for (key, raw, expected, stages) in [
        ("pan", "2.0", "1.0", vec![Normalization::SourceType]),
        (
            "unison_spread",
            "-2.0",
            "0.0",
            vec![Normalization::SourceType],
        ),
        (
            "velocity_amp_sensitivity",
            "1e40",
            "1.0",
            vec![Normalization::SourceNumeric, Normalization::SourceType],
        ),
        (
            "transpose",
            "1e40",
            "24.0",
            vec![Normalization::SourceNumeric, Normalization::SourceSetter],
        ),
        (
            "transpose",
            "-1e40",
            "-24.0",
            vec![Normalization::SourceNumeric, Normalization::SourceSetter],
        ),
        ("volume", "2.0", "1.0", vec![Normalization::NativeDefault]),
        (
            "unison_detune",
            "1e40",
            "10.0",
            vec![Normalization::SourceNumeric, Normalization::NativeDefault],
        ),
        ("pan", "1e-100", "0.0", vec![Normalization::SourceNumeric]),
        ("pan", "-0.0", "0.0", vec![Normalization::SourceType]),
        ("volume", "-0.0", "0.0", vec![Normalization::SourceType]),
        (
            "unison_spread",
            "-0.0",
            "0.0",
            vec![Normalization::SourceType],
        ),
        (
            "velocity_amp_sensitivity",
            "-0.0",
            "0.0",
            vec![Normalization::SourceType],
        ),
        (
            "velocity_filter_sensitivity",
            "-0.0",
            "0.0",
            vec![Normalization::SourceType],
        ),
        (
            "pan",
            "-1e-50",
            "0.0",
            vec![Normalization::SourceNumeric, Normalization::SourceType],
        ),
        ("unison_detune", "-0.0", "-0.0", vec![]),
        ("transpose", "-0.0", "-0.0", vec![]),
        ("pan", "0.1", "0.1", vec![Normalization::SourceNumeric]),
        (
            "volume",
            "1.0000000000000000001",
            "1.0",
            vec![Normalization::SourceNumeric],
        ),
    ] {
        let (expected, stages) = if serde_json::from_str::<f32>(raw).is_err() {
            let expected = match key {
                "transpose" | "pan" | "unison_spread" | "velocity_filter_sensitivity" => "0.0",
                "unison_detune" => "10.0",
                "volume" | "velocity_amp_sensitivity" => "1.0",
                _ => panic!("unqualified scalar default"),
            };
            (expected, vec![Normalization::NativeDefault])
        } else {
            (expected, stages)
        };
        let f = shared::Fixture::new(&format!("[{{\"id\":7,\"{key}\":{raw}}}]"));
        let converted = convert(&f);
        let native = native(&f, &converted);
        let report = emit(&f, converted, &native);
        let path = format!("/instruments/0/{key}");
        assert_eq!(
            reasons(&report, &path),
            if stages.is_empty() {
                vec![None]
            } else {
                stages.into_iter().map(Some).collect::<Vec<_>>()
            },
            "{key}: {raw}"
        );
        for row in report.entries().filter(|row| row.path().as_str() == path) {
            assert_eq!(row.original(), Some(raw));
            assert_eq!(row.native_json(), Some(expected), "{key}: {raw}");
            if let ReportAction::Normalized {
                reason: Normalization::SourceType,
                policy,
                ..
            } = row.action()
            {
                assert_eq!(
                    policy.as_str(),
                    if ["-0.0", "-1e-50"].contains(&raw) {
                        "native_zero_canonicalization_v1"
                    } else {
                        "frozen_v1_instrument_controls_v1"
                    }
                );
            }
        }
    }
}
#[test]
fn source_u8_domains_clamps_and_native_authored_requests_are_separate() {
    for (raw, voices, channel, category, oversampling) in [
        ("0", 1, 0, "uncategorized", "one"),
        ("2", 2, 2, "bass", "two"),
        ("4", 4, 4, "lead", "four"),
        ("129", 129, 16, "uncategorized", "one"),
        ("255", 255, 16, "uncategorized", "one"),
        ("256", 8, 0, "uncategorized", "one"),
        ("-1", 8, 0, "uncategorized", "one"),
        ("1.0", 8, 0, "uncategorized", "one"),
    ] {
        let f = shared::Fixture::new(&format!(
            "[{{\"id\":7,\"max_voices\":{raw},\"channel\":{raw},\"category\":{raw},\"oversampling\":{raw},\"key_range\":[255,12],\"transpose\":40.0}}]"
        ));
        let converted = convert(&f);
        assert_eq!(converted.values().max_voices.as_u32(), voices);
        match converted.values().midi_channel {
            MidiChannelSelection::Omni {} => assert_eq!(channel, 0),
            MidiChannelSelection::Channel(value) => assert_eq!(i32::from(value.as_u8()), channel),
        }
        assert_eq!(
            serde_json::to_value(converted.values().category).unwrap(),
            category
        );
        assert_eq!(
            serde_json::to_value(converted.values().oversampling).unwrap(),
            oversampling
        );
        assert_eq!(
            serde_json::to_value(converted.values().key_range).unwrap(),
            json!({"low":12,"high":127})
        );
        assert_eq!(converted.values().transpose.as_semitones().as_f32(), 40.0);
        let native = native(&f, &converted);
        let report = emit(&f, converted, &native);
        assert!(report.entries().any(
            |row| matches!(row.action(), ReportAction::Unqualified { capability, .. }
            if capability.as_str() == "v1_instrument_transpose_setter_difference")
        ));
        assert_eq!(
            report.entries().any(
                |row| matches!(row.action(), ReportAction::Unqualified { capability, .. }
            if capability.as_str() == "v1_instrument_voice_count_type_difference")
            ),
            voices > 128
        );
        if raw == "0" {
            assert_eq!(
                reasons(&report, "/instruments/0/max_voices"),
                [Some(Normalization::SourceType)]
            );
        }
        if ["256", "-1", "1.0"].contains(&raw) {
            assert_eq!(
                reasons(&report, "/instruments/0/max_voices"),
                [Some(Normalization::NativeDefault)]
            );
        }
    }
}
#[test]
fn malformed_siblings_missing_fields_and_unowned_context_are_preserved_explicitly() {
    let f = shared::Fixture::new(
        r#"[{"id":7,"name":5,"description":false,"channel":null,"volume":false,"muted":null,"allocation_mode":{"Unison":null},"stealing_strategy":{"SameNote":null},"unison_detune":null,"sidechain_source_id":999,"patch":false}]"#,
    );
    let converted = convert(&f);
    assert_eq!(converted.values().name, "");
    assert_eq!(converted.values().description, "");
    assert_eq!(
        serde_json::to_value(converted.values().allocation_mode).unwrap(),
        "unison"
    );
    assert_eq!(
        serde_json::to_value(converted.values().stealing_strategy).unwrap(),
        "same_note"
    );
    let mut instrument = shared::instrument(converted.owner(), &metadata());
    instrument.performance.preview_octave = synth_project_v2::values::PreviewOctave::new(-7);
    instrument.performance.glide_override = Some(serde_json::from_str("0.5").unwrap());
    let patch_before = instrument.patch.clone();
    converted.apply_to(&mut instrument).unwrap();
    assert_eq!(instrument.patch, patch_before);
    assert_eq!(instrument.performance.preview_octave.as_i32(), -7);
    assert_eq!(
        instrument
            .performance
            .glide_override
            .unwrap()
            .as_seconds()
            .as_f32(),
        0.5
    );
    let native = native(&f, &converted);
    let report = emit(&f, converted, &native);
    assert_eq!(
        reasons(&report, "/instruments/0/name"),
        [Some(Normalization::NativeDefault)]
    );
    assert_eq!(
        reasons(&report, "/instruments/0/channel"),
        [Some(Normalization::NativeDefault)]
    );
    assert_eq!(
        reasons(&report, "/instruments/0/pan"),
        [Some(Normalization::NativeDefault)]
    );
    assert_eq!(
        reasons(&report, "/instruments/0/unison_spread"),
        [Some(Normalization::SourceDefault)]
    );
    assert!(
        !report
            .entries()
            .any(|row| row.path().as_str().ends_with("/sidechain_source_id")
                || row.path().as_str().ends_with("/patch"))
    );
}
#[test]
fn stale_or_foreign_batches_bad_owners_limits_and_apply_mismatches_publish_nothing() {
    let mut f = shared::Fixture::new(r#"[{"id":7},{"id":8}]"#);
    let original = f.authority.snapshot().clone();
    let sibling = f.authority.begin();
    assert!(matches!(
        convert_instrument_controls(
            &f.owners,
            &sibling,
            &f.authority,
            LegacyId::new(7),
            SourceRecordFieldCount::new(100)
        ),
        Err(InstrumentControlsError::Reservation(
            ProjectReservationError::BatchContext
        ))
    ));
    assert!(matches!(
        convert_instrument_controls(
            &f.owners,
            &f.allocation,
            &f.authority,
            LegacyId::new(99),
            SourceRecordFieldCount::new(100)
        ),
        Err(InstrumentControlsError::OwnerUnavailable)
    ));
    assert!(matches!(
        convert_instrument_controls(
            &f.owners,
            &f.allocation,
            &f.authority,
            LegacyId::new(7),
            SourceRecordFieldCount::new(0)
        ),
        Err(InstrumentControlsError::Record(SourceRecordError::Limit))
    ));
    let converted = convert(&f);
    let other = convert_instrument_controls(
        &f.owners,
        &f.allocation,
        &f.authority,
        LegacyId::new(8),
        SourceRecordFieldCount::new(100),
    )
    .unwrap();
    let mut target = shared::instrument(other.owner(), &metadata());
    let unchanged = target.clone();
    assert!(matches!(
        converted.apply_to(&mut target),
        Err(InstrumentControlsError::Destination)
    ));
    assert_eq!(target, unchanged);
    assert_eq!(f.authority.snapshot(), &original);
    f.authority.restore(&original).unwrap();
    assert!(matches!(
        convert_instrument_controls(
            &f.owners,
            &f.allocation,
            &f.authority,
            LegacyId::new(7),
            SourceRecordFieldCount::new(0)
        ),
        Err(InstrumentControlsError::Reservation(
            ProjectReservationError::Allocation(
                synth_project_v2::identity::AllocationError::StaleBatch
            )
        ))
    ));
    let ambiguous = shared::Fixture::new(r#"[{"id":7},{"id":7}]"#);
    assert!(matches!(
        convert_instrument_controls(
            &ambiguous.owners,
            &ambiguous.allocation,
            &ambiguous.authority,
            LegacyId::new(7),
            SourceRecordFieldCount::new(100)
        ),
        Err(InstrumentControlsError::OwnerUnavailable)
    ));
}
#[test]
fn report_binds_source_owner_and_all_owned_values_and_poisoning_is_complete() {
    let f = shared::Fixture::new(&json!([full()]).to_string());
    for case in 0..4 {
        let converted = convert(&f);
        let mut native = native(&f, &converted);
        if case == 0 {
            let mut data = native.data().clone();
            data.instruments[0].channel.mix.pan = serde_json::from_str("0.5").unwrap();
            native = data.validate(&f.assets).unwrap();
        }
        let capture = if case == 1 {
            shared::Fixture::new(&json!([full()]).to_string()).capture
        } else {
            f.capture.clone()
        };
        let catalogue = Catalogue::builtin().unwrap();
        let mut budget = limits();
        if case == 2 {
            budget.entries = ReportEntries::new(1);
        }
        let mut report = if case == 3 {
            ReportBuilder::new(
                f.owners.census().source().clone(),
                &native,
                &catalogue,
                budget,
            )
            .unwrap()
        } else {
            ReportBuilder::new_v4(capture, &native, &catalogue, budget).unwrap()
        };
        assert!(converted.emit_report(&mut report).is_err());
        assert!(report.finish().is_err());
    }
    // Unowned patch metadata can change independently without falsifying these controls.
    let converted = convert(&f);
    let mut data = native(&f, &converted).data().clone();
    data.instruments[0].patch.metadata.name = "Other prepared patch".into();
    let native = data.validate(&f.assets).unwrap();
    let _report = emit(&f, converted, &native);
}
