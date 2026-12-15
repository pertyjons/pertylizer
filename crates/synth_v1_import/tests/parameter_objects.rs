//! Parameter-object recovery, V1 key order and complete final-value diagnostics.
#[path = "../../synth_project_v2/tests/support/note_rack_fixture.rs"]
mod fixture;
use std::sync::Arc;
use synth_core::params::ModuleType;
use synth_project_v2::{
    authoring::AllocationAuthority,
    document::ProjectDocument,
    format::{FormatReadLimits, LegacyProjectVersion},
    graph::GraphNode,
    json::CanonicalJsonDepth,
};
use synth_v1_import::{
    authoring::saved_parameters::LegacyParameterLookup,
    conversion::{catalogue::Catalogue, parameter_object::*, report::*, source::*},
};
fn pointer(path: &str) -> JsonPointer {
    JsonPointer::parse(path.to_owned()).unwrap()
}
fn source_document(parameters: Option<&str>) -> Arc<SourceCapture> {
    let member = parameters
        .map(|value| format!("\"parameters\":{value}"))
        .unwrap_or_default();
    Arc::new(
        SourceCapture::plain(
            format!(r#"{{"file_type":"project","version":"1.1","module":{{{member}}}}}"#)
                .as_bytes(),
            CaptureLimits {
                members: SourceMemberCount::new(1),
                names: SourceNameBytes::new(100),
                payload: SourcePayloadBytes::new(1_000_000),
                values: JsonValueCount::new(10_000),
                pointers: JsonPointerBytes::new(1_000_000),
                depth: CanonicalJsonDepth::MAX,
                primary: FormatReadLimits::DEFAULT,
            },
        )
        .unwrap(),
    )
}
fn limits() -> ReportLimits {
    ReportLimits {
        entries: ReportEntries::new(1000),
        encoded_bytes: ReportBytes::new(1_000_000),
        native_capture_bytes: ReportBytes::new(1_000_000),
        native_index_values: JsonValueCount::new(100_000),
        native_index_pointer_bytes: JsonPointerBytes::new(1_000_000),
    }
}
fn prepare(kind: ModuleType, source: Arc<SourceCapture>) -> (ProjectDocument, ParameterTrace) {
    let (mut data, assets) = fixture::fixture();
    let authority = AllocationAuthority::open(data.allocation.clone());
    let mut batch = authority.begin();
    let node = batch.allocate().unwrap();
    let catalogue = Catalogue::builtin().unwrap();
    let result = convert_parameters(
        source.primary().clone(),
        pointer("/module/parameters"),
        ParameterTarget {
            graph: data.master.effects.id,
            node,
        },
        catalogue.module(LegacyProjectVersion::V1_1, kind).unwrap(),
        LegacyParameterLookup::Patch,
    )
    .unwrap();
    let (definition, trace) = result.into_parts();
    data.master.effects.nodes.push(GraphNode {
        id: node,
        description: "Converted".into(),
        definition,
    });
    data.master.effect_order.push(node);
    data.allocation = batch.candidate_snapshot(&authority).unwrap();
    (data.validate(&assets).unwrap(), trace)
}
fn native(document: &ProjectDocument) -> serde_json::Value {
    serde_json::from_str(
        &serde_json::to_string(&document.data().master.effects.nodes[0].definition).unwrap(),
    )
    .unwrap()
}
fn build_report(
    source: Arc<SourceCapture>,
    document: &ProjectDocument,
    trace: ParameterTrace,
) -> ConversionReport {
    let catalogue = Catalogue::builtin().unwrap();
    let mut builder = if trace.source_wire_recoveries().next().is_some() {
        ReportBuilder::new_v4(source, document, &catalogue, limits()).unwrap()
    } else {
        ReportBuilder::new_v2(source.primary().clone(), document, &catalogue, limits()).unwrap()
    };
    trace.emit_report(&mut builder).unwrap();
    builder.finish().unwrap()
}
fn policies(report: &ConversionReport, path: &str) -> Vec<String> {
    report
        .entries()
        .filter(|row| row.path().as_str() == path)
        .filter_map(|row| match row.action() {
            ReportAction::Normalized { policy, .. } | ReportAction::ValueChange { policy, .. } => {
                Some(policy.as_str().to_owned())
            }
            _ => None,
        })
        .collect()
}

fn v1_accepts(raw: &str) -> bool {
    // Independent frozen V1 wire shape: untagged buffering is feature-sensitive.
    #[derive(serde::Deserialize)]
    #[serde(untagged)]
    #[allow(dead_code)]
    enum SourceValue {
        Bool(bool),
        Int(i32),
        Float(f32),
        Choice(String),
        SampleId { sample_id: u64 },
    }
    serde_json::from_str::<SourceValue>(raw).is_ok()
}
#[test]
fn missing_empty_and_wrong_shaped_objects_have_distinct_default_policies() {
    for (raw, expected) in [
        (None, Normalization::SourceDefault),
        (Some("{}"), Normalization::SourceDefault),
        (Some("null"), Normalization::NativeDefault),
        (Some("[]"), Normalization::NativeDefault),
    ] {
        let source = source_document(raw);
        let (document, trace) = prepare(ModuleType::Amplifier, source.clone());
        assert_eq!(native(&document)["amplifier"]["level"], 1.0);
        let report = build_report(source, &document, trace);
        let entries: Vec<_> = report.entries().collect();
        assert_eq!(entries.len(), 4);
        assert_eq!(
            entries
                .iter()
                .filter(|row| match row.action() {
                    ReportAction::Normalized { reason, .. } => *reason == expected,
                    ReportAction::ValueChange {
                        reason: ValueChangeReason::NativeDefault,
                        ..
                    } => expected == Normalization::NativeDefault,
                    _ => false,
                })
                .count(),
            3
        );
        assert_eq!(
            entries
                .iter()
                .filter(|row| matches!(row.action(), ReportAction::Unqualified { .. }))
                .count(),
            1
        );
        if raw.is_none() {
            assert!(entries.iter().take(3).all(|row| row.original().is_none()));
        }
    }
    let catalogue = Catalogue::builtin().unwrap();
    for kind in [
        ModuleType::Amplifier,
        ModuleType::AudioInput,
        ModuleType::Chorus,
        ModuleType::Compressor,
        ModuleType::Delay,
        ModuleType::Distortion,
        ModuleType::Envelope,
        ModuleType::Eq,
        ModuleType::Filter,
        ModuleType::Lfo,
        ModuleType::Limiter,
        ModuleType::Waveshaper,
        ModuleType::Phaser,
        ModuleType::Univibe,
        ModuleType::Flanger,
        ModuleType::EnsembleChorus,
        ModuleType::TransientShaper,
        ModuleType::CrossoverSplitter,
        ModuleType::FrequencyShifter,
        ModuleType::ModalResonator,
        ModuleType::BbdDelay,
        ModuleType::ReverseGateReverb,
        ModuleType::GranularFx,
        ModuleType::ShimmerReverb,
        ModuleType::Vocoder,
        ModuleType::SubOscillator,
        ModuleType::AdditiveOsc,
        ModuleType::AmFormant,
        ModuleType::MechanicalNoise,
        ModuleType::RingMod,
        ModuleType::LadderFilter,
        ModuleType::FormantFilter,
        ModuleType::BodyResonance,
        ModuleType::EnvelopeFollower,
        ModuleType::DriftGenerator,
        ModuleType::BeatDetector,
        ModuleType::ChaoticOsc,
        ModuleType::Convolver,
        ModuleType::Euclidean,
        ModuleType::Fof,
        ModuleType::Fooglers,
        ModuleType::FractalOsc,
        ModuleType::GranularOsc,
        ModuleType::KeyboardPanner,
        ModuleType::KineticModulator,
        ModuleType::LaSynth,
        ModuleType::MathOscillator,
        ModuleType::PadSynth,
        ModuleType::PhaseVocoder,
        ModuleType::PitchTracker,
        ModuleType::RandomGates,
        ModuleType::SidOscillator,
        ModuleType::SpatialPanner,
        ModuleType::SpectralBlur,
        ModuleType::TuringMachine,
        ModuleType::VectorMixer,
        ModuleType::VocalTract,
        ModuleType::VoiceSynth,
        ModuleType::MidSide,
        ModuleType::Mixer,
        ModuleType::Mseg,
        ModuleType::Noise,
        ModuleType::Oscillator,
        ModuleType::Reverb,
        ModuleType::StereoOutput,
        ModuleType::TiltEq,
        ModuleType::WavetableOsc,
    ] {
        let input = source_document(Some("{}"));
        let (document, trace) = prepare(kind, input.clone());
        let output = build_report(input, &document, trace);
        let fields = catalogue
            .module(LegacyProjectVersion::V1_1, kind)
            .unwrap()
            .constructor()
            .len();
        let dsp_diffs =
            synth_v1_import::authoring::saved_parameters::dsp_differences::playback_differences(
                &document.data().master.effects.nodes[0].definition,
            )
            .count();
        assert_eq!(output.entries().count(), fields + 1 + dsp_diffs, "{kind:?}");
        assert_eq!(
            output
                .entries()
                .filter(|row| matches!(
                    row.action(),
                    ReportAction::Normalized {
                        reason: Normalization::SourceDefault,
                        ..
                    }
                ))
                .count(),
            fields
        );
    }
}
#[test]
fn out_of_range_tilt_pivot_reports_the_v1_setter_repair() {
    for (requested, selected) in [(25_f32, 100_f32), (1234.5, 1234.5), (10000.0, 8000.0)] {
        let input = source_document(Some(&format!(r#"{{"center_freq":{requested}}}"#)));
        let (document, trace) = prepare(ModuleType::TiltEq, input.clone());
        assert_eq!(native(&document)["tilt_eq"]["center_freq"], selected);
        let report = build_report(input, &document, trace);
        let repairs: Vec<_> = report
            .entries()
            .filter(|row| row.path().as_str() == "/module/parameters/center_freq")
            .filter_map(|row| match row.action() {
                ReportAction::Normalized {
                    reason: Normalization::SourceSetter,
                    evidence: Some(numbers),
                    ..
                } => Some(numbers.clone()),
                _ => None,
            })
            .collect();
        if requested == selected {
            assert!(repairs.is_empty());
        } else {
            let [numbers] = repairs.as_slice() else {
                panic!("expected one pivot repair")
            };
            use synth_v1_import::conversion::report::DiagnosticNumber;
            for (actual, value) in [(&numbers.before, requested), (&numbers.after, selected)] {
                assert_eq!(
                    serde_json::to_value(actual).unwrap(),
                    serde_json::to_value(DiagnosticNumber::from_binary32(value)).unwrap()
                );
            }
        }
    }
}

#[test]
fn out_of_range_mid_side_gains_report_the_v1_setter_repair() {
    for key in ["mid_gain", "side_gain"] {
        for (requested, selected) in [(-20_f32, -12_f32), (6.5, 6.5), (20.0, 12.0)] {
            let input = source_document(Some(&format!(r#"{{"{key}":{requested}}}"#)));
            let (document, trace) = prepare(ModuleType::MidSide, input.clone());
            assert_eq!(native(&document)["mid_side"][key], selected);
            let report = build_report(input, &document, trace);
            let repairs: Vec<_> = report
                .entries()
                .filter(|row| row.path().as_str() == format!("/module/parameters/{key}"))
                .filter_map(|row| match row.action() {
                    ReportAction::Normalized {
                        reason: Normalization::SourceSetter,
                        evidence: Some(numbers),
                        ..
                    } => Some(numbers.clone()),
                    _ => None,
                })
                .collect();
            if requested == selected {
                assert!(repairs.is_empty());
            } else {
                let [numbers] = repairs.as_slice() else {
                    panic!("expected one gain repair")
                };
                use synth_v1_import::conversion::report::DiagnosticNumber;
                for (actual, value) in [(&numbers.before, requested), (&numbers.after, selected)] {
                    assert_eq!(
                        serde_json::to_value(actual).unwrap(),
                        serde_json::to_value(DiagnosticNumber::from_binary32(value)).unwrap()
                    );
                }
            }
        }
    }
}

#[test]
fn malformed_leaf_restores_constructor_and_alias_targets_after_edits() {
    let source = source_document(Some(r#"{"TIME_LEFT":0.75,"time":null}"#));
    let (document, trace) = prepare(ModuleType::Delay, source.clone());
    assert_eq!(trace.invalid_values().count(), 1);
    let actual = native(&document);
    assert_eq!(actual["delay"]["time_left"], 0.375);
    assert_eq!(actual["delay"]["time_right"], 0.5);
    let report = build_report(source, &document, trace);
    assert!(
        policies(&report, "/module/parameters/TIME_LEFT")
            .contains(&"v1_parameter_key_order_v1".into())
    );
    assert_eq!(
        policies(&report, "/module/parameters/time"),
        [NATIVE_POLICY, NATIVE_POLICY]
    );
    assert!(
        !report
            .entries()
            .any(|row| row.path().as_str().ends_with("TIME_LEFT")
                && matches!(row.action(), ReportAction::Exact { .. }))
    );
    for bad in [
        "null",
        "[]",
        r#"{"$serde_json::private::Number":"0.2"}"#,
        "1e1000",
    ] {
        let source = source_document(Some(&format!(r#"{{"level":{bad}}}"#)));
        let (document, trace) = prepare(ModuleType::Amplifier, source.clone());
        assert_eq!(trace.invalid_values().count(), 1);
        assert_eq!(native(&document)["amplifier"]["level"], 1.0);
        let output = build_report(source, &document, trace);
        assert_eq!(
            policies(&output, "/module/parameters/level"),
            [NATIVE_POLICY]
        );
    }
    let source = source_document(Some(r#"{"LIMIT":false,"limit":null}"#));
    let (document, trace) = prepare(ModuleType::StereoOutput, source.clone());
    assert_eq!(native(&document)["stereo_output"]["limiter_enabled"], true);
    let output = build_report(source, &document, trace);
    assert_eq!(
        policies(&output, "/module/parameters/limit"),
        [NATIVE_POLICY]
    );
}
const NATIVE_POLICY: &str = synth_v1_import::conversion::native_values::NATIVE_DEFAULT_POLICY;
#[test]
fn decoded_v1_key_order_and_shadowed_values_are_reported() {
    let first = source_document(Some(r#"{"time_left":0.75,"TIME":null}"#));
    let second = source_document(Some(r#"{"TIME":null,"time_left":0.75}"#));
    let (left, trace) = prepare(ModuleType::Delay, first.clone());
    let (right, _) = prepare(ModuleType::Delay, second);
    assert_eq!(native(&left), native(&right));
    assert_eq!(native(&left)["delay"]["time_left"], 0.75);
    assert_eq!(native(&left)["delay"]["time_right"], 0.5);
    let output = build_report(first, &left, trace);
    assert!(
        policies(&output, "/module/parameters/TIME").contains(&"v1_parameter_key_order_v1".into())
    );
    let source = source_document(Some(r#"{"TIME_LEFT":0.75,"time":1.5}"#));
    let (document, trace) = prepare(ModuleType::Delay, source.clone());
    assert_eq!(native(&document)["delay"]["time_left"], 1.5);
    let output = build_report(source, &document, trace);
    assert!(
        policies(&output, "/module/parameters/TIME_LEFT")
            .contains(&"v1_parameter_key_order_v1".into())
    );
    for (kind, raw, field, writes) in [
        (
            ModuleType::StereoOutput,
            r#"{"LIMIT":false,"Limit":false,"limit":false}"#,
            "/stereo_output/limiter_enabled",
            [("LIMIT", "false", "false"), ("Limit", "false", "false")],
        ),
        (
            ModuleType::StereoOutput,
            r#"{"LIMIT":null,"Limit":false,"limit":true}"#,
            "/stereo_output/limiter_enabled",
            [("LIMIT", "true", "false"), ("Limit", "false", "true")],
        ),
        (
            ModuleType::Delay,
            r#"{"MODE":null,"Mode":"stereo","mode":"mono"}"#,
            "/delay/mode",
            [
                ("MODE", r#""Mono""#, r#""Stereo""#),
                ("Mode", r#""Stereo""#, r#""Mono""#),
            ],
        ),
        (
            ModuleType::Delay,
            r#"{"TIME":null,"Time":0.75,"time":0.375}"#,
            "/delay/time_left",
            [("TIME", "0.375", "0.75"), ("Time", "0.75", "0.375")],
        ),
        (
            ModuleType::Delay,
            r#"{"TIME":null,"Time":0.75,"time":0.375}"#,
            "/delay/time_right",
            [("TIME", "0.5", "0.75"), ("Time", "0.75", "0.375")],
        ),
    ] {
        let source = source_document(Some(raw));
        let (document, trace) = prepare(kind, source.clone());
        let output = build_report(source, &document, trace);
        let encoded: serde_json::Value = serde_json::from_str(output.export_json()).unwrap();
        let rows = encoded["entries"].as_array().unwrap();
        let (_, _, final_value) = writes.last().unwrap();
        assert_eq!(
            serde_json::to_string(native(&document).pointer(field).unwrap()).unwrap(),
            *final_value
        );
        let final_path = format!(
            "/module/parameters/{}",
            writes.last().unwrap().0.to_lowercase()
        );
        let final_rows: Vec<_> = rows
            .iter()
            .filter(|row| {
                row["source_path"] == final_path && row["action"]["destination"]["field"] == field
            })
            .collect();
        assert_eq!(final_rows.len(), 1);
        let values: std::collections::BTreeMap<String, &serde_json::value::RawValue> =
            serde_json::from_str(raw).unwrap();
        let key = writes.last().unwrap().0.to_lowercase();
        if v1_accepts(values[&key].get()) {
            assert_eq!(final_rows[0]["action"]["kind"], "exact");
        } else {
            assert_eq!(final_rows[0]["action"]["kind"], "normalized");
            assert_eq!(final_rows[0]["action"]["reason"], "source_repair");
            assert_eq!(
                final_rows[0]["action"]["policy"],
                "v1_patch_wire_rejection_native_authored_recovery_v1"
            );
        }
        assert_eq!(final_rows[0]["native_json"], *final_value);
        for (key, before, after) in writes {
            let path = format!("/module/parameters/{key}");
            let rows: Vec<_> = rows
                .iter()
                .filter(|row| {
                    row["source_path"] == path && row["action"]["destination"]["field"] == field
                })
                .collect();
            assert!(!rows.iter().any(|row| row["action"]["kind"] == "exact"));
            let changes: Vec<_> = rows
                .iter()
                .filter(|row| row["action"]["reason"] == "source_key_order")
                .collect();
            assert_eq!(changes.len(), 1, "{raw}: {key}");
            assert_eq!(changes[0]["action"]["before_json"], before);
            assert_eq!(changes[0]["action"]["after_json"], after);
        }
    }
    let source = source_document(Some(r#"{"TIME":0.75,"time_left":0.2}"#));
    let (document, trace) = prepare(ModuleType::Delay, source.clone());
    assert_eq!(native(&document)["delay"]["time_left"], 0.2);
    assert_eq!(native(&document)["delay"]["time_right"], 0.75);
    let output = build_report(source, &document, trace);
    let encoded: serde_json::Value = serde_json::from_str(output.export_json()).unwrap();
    let alias_rows: Vec<_> = encoded["entries"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|row| row["source_path"] == "/module/parameters/TIME")
        .collect();
    let repaired = !v1_accepts("0.75");
    assert_eq!(alias_rows.len(), if repaired { 3 } else { 2 });
    assert_eq!(
        alias_rows
            .iter()
            .filter(|row| row["action"]["reason"] == "source_repair")
            .count(),
        if repaired { 2 } else { 0 }
    );
    let left = alias_rows
        .iter()
        .find(|row| {
            row["action"]["destination"]["field"] == "/delay/time_left"
                && row["action"]["reason"] == "source_key_order"
        })
        .unwrap();
    assert_eq!(left["action"]["reason"], "source_key_order");
    assert_eq!(left["action"]["before_json"], "0.75");
    assert_eq!(left["action"]["after_json"], "0.2");
    let right = alias_rows
        .iter()
        .find(|row| row["action"]["destination"]["field"] == "/delay/time_right")
        .unwrap();
    assert_eq!(
        right["action"]["kind"],
        if repaired { "normalized" } else { "exact" }
    );
    if repaired {
        assert_eq!(right["action"]["reason"], "source_repair");
        assert!(
            !alias_rows
                .iter()
                .any(|row| row["action"]["kind"] == "exact")
        );
    }
    assert_eq!(right["native_json"], "0.75");
}
#[test]
fn unknown_and_additive_values_keep_escaped_locations_and_lexemes() {
    let source = source_document(Some(
        r#"{"mystery/~":1e1000,"level":{"sample_id":18446744073709551615,"extra/key":[-0.0]}}"#,
    ));
    let (document, trace) = prepare(ModuleType::Amplifier, source.clone());
    assert_eq!(native(&document)["amplifier"]["level"], 1.0);
    let output = build_report(source, &document, trace);
    for (path, raw) in [
        ("/module/parameters/mystery~1~0", "1e1000"),
        ("/module/parameters/level/extra~1key", "[-0.0]"),
    ] {
        let entry = output
            .entries()
            .find(|row| row.path().as_str() == path)
            .unwrap();
        assert_eq!(entry.original(), Some(raw));
        assert!(matches!(
            entry.action(),
            ReportAction::Omitted {
                reason: Omission::UnknownField
            }
        ));
    }
    let ignored = output
        .entries()
        .find(|row| {
            row.path().as_str() == "/module/parameters/level"
                && matches!(row.action(), ReportAction::Omitted { .. })
        })
        .unwrap();
    assert!(ignored.original().unwrap().contains("18446744073709551615"));
}
#[test]
fn numeric_type_setter_and_canonicalization_rows_bind_final_values() {
    // Untagged Int precedes Float: these integers remain admitted in AP builds.
    assert!(v1_accepts("2"));
    assert!(v1_accepts("20"));
    let source = source_document(Some(r#"{"feedback":2}"#));
    let (document, trace) = prepare(ModuleType::Delay, source.clone());
    assert_eq!(native(&document)["delay"]["feedback"], 0.95);
    let output = build_report(source, &document, trace);
    assert_eq!(
        policies(&output, "/module/parameters/feedback"),
        ["v1_parameter_type_v1", "frozen_v1_setter_laws_v1"]
    );
    assert!(
        output
            .entries()
            .filter(|row| row.path().as_str().ends_with("feedback"))
            .all(|row| row.native_json() == Some("0.95"))
    );
    let source = source_document(Some(r#"{"time_scale":20}"#));
    let (document, trace) = prepare(ModuleType::Envelope, source.clone());
    assert_eq!(native(&document)["envelope"]["time_scale"], 20.0);
    let output = build_report(source, &document, trace);
    assert!(
        output
            .entries()
            .any(|row| row.path().as_str().ends_with("time_scale")
                && matches!(row.action(), ReportAction::Exact { .. }))
    );
    let source = source_document(Some(r#"{"level":-0.0,"pan":0.1}"#));
    let (document, trace) = prepare(ModuleType::Amplifier, source.clone());
    let output = build_report(source, &document, trace);
    assert_eq!(
        policies(&output, "/module/parameters/level"),
        if v1_accepts("-0.0") {
            vec!["native_zero_canonicalization_v1"]
        } else {
            vec![
                "v1_patch_wire_rejection_native_authored_recovery_v1",
                "native_zero_canonicalization_v1",
            ]
        }
    );
    assert_eq!(
        policies(&output, "/module/parameters/pan"),
        if v1_accepts("0.1") {
            vec!["v1_parameter_numeric_decode_v1"]
        } else {
            vec![
                "v1_patch_wire_rejection_native_authored_recovery_v1",
                "v1_parameter_numeric_decode_v1",
            ]
        }
    );
    let source = source_document(Some(r#"{"phase":1e40}"#));
    let (document, trace) = prepare(ModuleType::Lfo, source.clone());
    assert_eq!(native(&document)["lfo"]["phase"], 0.0);
    let output = build_report(source, &document, trace);
    assert!(output.export_json().contains("not_a_number"));
    assert!(policies(&output, "/module/parameters/phase").contains(&NATIVE_POLICY.to_owned()));
}
#[test]
fn report_source_node_and_budget_failures_poison_completion() {
    for variant in 0..3 {
        let source = source_document(Some("{}"));
        let (mut document, trace) = prepare(ModuleType::Amplifier, source.clone());
        let other_source = if variant == 0 {
            self::source_document(Some("{}"))
        } else {
            source
        };
        if variant == 1 {
            let mut data = document.candidate();
            data.master.effects.nodes.clear();
            data.master.effect_order.clear();
            document = data
                .validate(&synth_project_v2::assets::CanonicalAssets::default())
                .unwrap();
        }
        let catalogue = Catalogue::builtin().unwrap();
        let mut limit = limits();
        if variant == 2 {
            limit.entries = ReportEntries::new(1);
        }
        let mut builder =
            ReportBuilder::new(other_source.primary().clone(), &document, &catalogue, limit)
                .unwrap();
        assert!(trace.emit_report(&mut builder).is_err());
        assert!(matches!(builder.finish(), Err(ReportError::Failed)));
    }
}
#[test]
fn parameter_binding_version_and_location_errors_refuse_conversion() {
    let source = source_document(Some("{}"));
    let catalogue = Catalogue::builtin().unwrap();
    let module = catalogue
        .module(LegacyProjectVersion::V1_0, ModuleType::Amplifier)
        .unwrap();
    let target = ParameterTarget {
        graph: 4_u64.try_into().unwrap(),
        node: 9_u64.try_into().unwrap(),
    };
    assert!(matches!(
        convert_parameters(
            source.primary().clone(),
            pointer("/module/parameters"),
            target,
            module,
            LegacyParameterLookup::Patch
        ),
        Err(ParameterObjectError::Native(_))
    ));
    let module = catalogue
        .module(LegacyProjectVersion::V1_1, ModuleType::Amplifier)
        .unwrap();
    assert!(matches!(
        convert_parameters(
            source.primary().clone(),
            pointer("/absent/parameters"),
            target,
            module,
            LegacyParameterLookup::Patch
        ),
        Err(ParameterObjectError::Location)
    ));
}

#[test]
fn intermediate_boolean_and_choice_defaults_are_explicit_in_version_two() {
    for (kind, raw, path, default, final_value) in [
        (
            ModuleType::StereoOutput,
            r#"{"LIMIT":null,"limit":false}"#,
            "/module/parameters/LIMIT",
            "true",
            "false",
        ),
        (
            ModuleType::Delay,
            r#"{"MODE":null,"mode":"stereo"}"#,
            "/module/parameters/MODE",
            r#""Mono""#,
            r#""Stereo""#,
        ),
    ] {
        let source = source_document(Some(raw));
        let (document, trace) = prepare(kind, source.clone());
        let output = build_report(source.clone(), &document, trace);
        let default_row = output
            .entries()
            .find(|row| {
                row.path().as_str() == path
                    && matches!(
                        row.action(),
                        ReportAction::ValueChange {
                            reason: ValueChangeReason::NativeDefault,
                            ..
                        }
                    )
            })
            .unwrap();
        assert_eq!(default_row.original(), Some("null"));
        assert_eq!(default_row.native_json(), Some(final_value));
        let ReportAction::ValueChange { after, before, .. } = default_row.action() else {
            panic!("default evidence")
        };
        assert!(before.is_none());
        assert_eq!(after.json(), default);
        let ordered_row = output
            .entries()
            .find(|row| {
                row.path().as_str() == path
                    && matches!(
                        row.action(),
                        ReportAction::ValueChange {
                            reason: ValueChangeReason::SourceKeyOrder,
                            ..
                        }
                    )
            })
            .unwrap();
        let ReportAction::ValueChange { before, after, .. } = ordered_row.action() else {
            panic!("order evidence")
        };
        assert_eq!(before.as_ref().unwrap().json(), default);
        assert_eq!(after.json(), final_value);
        let encoded: serde_json::Value = serde_json::from_str(output.export_json()).unwrap();
        assert_eq!(encoded["header"]["version"], 2);
        let change = encoded["entries"]
            .as_array()
            .unwrap()
            .iter()
            .find(|row| row["source_path"] == path && row["action"]["reason"] == "native_default")
            .unwrap();
        assert_eq!(change["action"]["kind"], "value_change");
        assert_eq!(change["action"]["after_json"], default);
        assert!(change["action"]["before_json"].is_null());
        let (_, trace) = prepare(kind, source.clone());
        let catalogue = Catalogue::builtin().unwrap();
        let mut v1 =
            ReportBuilder::new(source.primary().clone(), &document, &catalogue, limits()).unwrap();
        assert!(matches!(
            trace.emit_report(&mut v1),
            Err(ReportError::Version)
        ));
        assert!(matches!(v1.finish(), Err(ReportError::Failed)));
    }
}

#[test]
fn version_two_wire_shape_and_exact_budget_are_pinned() {
    let source = source_document(Some(r#"{"LIMIT":null,"limit":false}"#));
    let (document, trace) = prepare(ModuleType::StereoOutput, source.clone());
    let output = build_report(source.clone(), &document, trace);
    let length = output.export_json().len();
    let catalogue = Catalogue::builtin().unwrap();
    for extra in [0, 1] {
        let (_, trace) = prepare(ModuleType::StereoOutput, source.clone());
        let mut bounded = limits();
        bounded.encoded_bytes = ReportBytes::new(length - extra);
        let mut builder =
            ReportBuilder::new_v2(source.primary().clone(), &document, &catalogue, bounded)
                .unwrap();
        let result = trace.emit_report(&mut builder);
        if extra == 0 {
            result.unwrap();
            assert_eq!(
                builder.finish().unwrap().export_json(),
                output.export_json()
            );
        } else {
            assert!(matches!(result, Err(ReportError::Budget)));
            assert!(matches!(builder.finish(), Err(ReportError::Failed)));
        }
    }
    let parsed: serde_json::Value = serde_json::from_str(output.export_json()).unwrap();
    use sha2::{Digest, Sha256};
    let hex = |bytes: &[u8]| {
        bytes
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect::<String>()
    };
    assert_eq!(
        parsed["header"]["source_sha256"],
        hex(&Sha256::digest(source.primary().text().as_bytes()))
    );
    assert_eq!(
        parsed["header"]["catalogue_revision"],
        catalogue.source_revision()
    );
    assert_eq!(
        parsed["header"]["native_semantic_digest"],
        hex(&Sha256::digest(serde_json::to_vec(&document).unwrap()))
    );
    let mut masked = output.export_json().to_owned();
    for field in [
        "source_sha256",
        "catalogue_revision",
        "native_semantic_digest",
    ] {
        let value = parsed["header"][field].as_str().unwrap();
        assert_eq!(value.len(), 64);
        assert!(
            value
                .bytes()
                .all(|byte| byte.is_ascii_hexdigit() && !byte.is_ascii_uppercase())
        );
        masked = masked.replace(
            &format!("\"{field}\":\"{value}\""),
            &format!("\"{field}\":\"<{field}>\""),
        );
    }
    assert_eq!(
        masked,
        include_str!("fixtures/v1_report_export_v2.json").trim()
    );
}

#[test]
fn public_parameter_paths_reject_missing_positional_members_without_internal_record_binding() {
    let source = Arc::new(SourceDocument::decode(
        Arc::from(r#"{"file_type":"project","version":"1.1","tags":["one"],"patch":[null,null,null,null,null,null,null,[]],"module":["osc-1","oscillator",[0,0]]}"#),
        SourceLimits { envelope:FormatReadLimits::DEFAULT, values:JsonValueCount::new(100), pointer_bytes:JsonPointerBytes::new(10_000) }
    ).unwrap());
    let (data, _) = fixture::fixture();
    let authority = AllocationAuthority::open(data.allocation.clone());
    let catalogue = Catalogue::builtin().unwrap();
    for path in ["/tags/4", "/patch/7/4", "/module/4"] {
        let mut batch = authority.begin();
        let target = ParameterTarget {
            graph: data.master.effects.id,
            node: batch.allocate().unwrap(),
        };
        assert!(
            matches!(
                convert_parameters(
                    source.clone(),
                    pointer(path),
                    target,
                    catalogue
                        .module(LegacyProjectVersion::V1_1, ModuleType::Oscillator)
                        .unwrap(),
                    LegacyParameterLookup::Patch
                ),
                Err(ParameterObjectError::Location)
            ),
            "{path}"
        );
    }
}

#[test]
fn patch_wire_rejection_preserves_authored_values_with_repair_evidence() {
    for raw in ["0.875", "1", "true", "1e-40", "-0.0"] {
        let accepted = v1_accepts(raw);
        let source = source_document(Some(&format!(r#"{{"level":{raw}}}"#)));
        let (document, trace) = prepare(ModuleType::Amplifier, source.clone());
        assert_eq!(
            trace.source_wire_recoveries().count(),
            usize::from(!accepted),
            "{raw}"
        );
        if !accepted {
            let (_, old_trace) = prepare(ModuleType::Amplifier, source.clone());
            let catalogue = Catalogue::builtin().unwrap();
            let mut old =
                ReportBuilder::new_v2(source.primary().clone(), &document, &catalogue, limits())
                    .unwrap();
            assert!(matches!(
                old_trace.emit_report(&mut old),
                Err(ReportError::Version)
            ));
            assert!(matches!(old.finish(), Err(ReportError::Failed)));
        }
        let report = build_report(source, &document, trace);
        let rows: Vec<_> = report
            .entries()
            .filter(|row| row.path().as_str() == "/module/parameters/level")
            .collect();
        let repairs = rows.iter().filter(|row| matches!(row.action(), ReportAction::Normalized { reason: Normalization::SourceRepair, policy, .. } if policy.as_str() == "v1_patch_wire_rejection_native_authored_recovery_v1")).count();
        assert_eq!(repairs, usize::from(!accepted), "{raw}");
        if !accepted {
            assert!(
                !rows
                    .iter()
                    .any(|row| matches!(row.action(), ReportAction::Exact { .. })),
                "{raw}"
            );
        }
        if raw == "0.875" {
            assert_eq!(native(&document)["amplifier"]["level"], 0.875);
        }
    }
}

#[test]
fn non_zero_v1_envelope_curves_report_adr_0105_playback_difference() {
    let linear_source =
        source_document(Some(r#"{"atk_curve":0.0,"dec_curve":0.0,"rel_curve":0.0}"#));
    let (linear_doc, linear_trace) = prepare(ModuleType::Envelope, linear_source.clone());
    let linear_report = build_report(linear_source, &linear_doc, linear_trace);
    assert!(
        !linear_report.entries().any(|row| matches!(
            row.action(),
            ReportAction::Unqualified { capability, .. }
                if capability.as_str() == "v1_envelope_curve_shaping"
        )),
        "linear V1 envelope must not report v1_envelope_curve_shaping"
    );

    for (key, native_key, value) in [
        ("atk_curve", "attack_curve", -0.75),
        ("dec_curve", "decay_curve", 0.5),
        ("rel_curve", "release_curve", -0.25),
    ] {
        let source = source_document(Some(&format!(r#"{{"{key}":{value}}}"#)));
        let (doc, trace) = prepare(ModuleType::Envelope, source.clone());
        assert_eq!(native(&doc)["envelope"][native_key], value);
        let report = build_report(source, &doc, trace);
        assert!(
            report.entries().any(|row| matches!(
                row.action(),
                ReportAction::Unqualified { capability, .. }
                    if capability.as_str() == "v1_envelope_curve_shaping"
            )),
            "non-zero V1 {key} must report v1_envelope_curve_shaping"
        );
    }
}
