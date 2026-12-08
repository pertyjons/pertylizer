//! Actual V1 transport wire shapes and fail-closed native report evidence.
use serde_json::{Value, json};
use std::sync::Arc;
use synth_project_v2::{
    assets::CanonicalAssets, document::ProjectDocument, format::FormatReadLimits,
    identity::ProjectNamespace, json::CanonicalJsonDepth,
};
use synth_v1_import::conversion::{catalogue::Catalogue, project::*, report::*, source::*};
struct Fixture {
    capture: Arc<SourceCapture>,
    root: PreparedProjectRoot,
}
impl Fixture {
    fn text(text: &str) -> Self {
        let capture = Arc::new(
            SourceCapture::plain(
                text.as_bytes(),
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
        );
        Self {
            capture,
            root: prepare_fresh_project_root(ProjectNamespace::from_bytes([74; 16])).unwrap(),
        }
    }
    fn song(song: Value) -> Self {
        Self::text(&input(song).to_string())
    }
    fn convert(&self) -> ConvertedProjectTransport {
        convert_project_transport(self.capture.primary().clone(), limits()).unwrap()
    }
    fn native(&self) -> ProjectDocument {
        let mut data = self.root.candidate.clone();
        data.allocation = self
            .root
            .allocation
            .candidate_snapshot(&self.root.authority)
            .unwrap();
        data.validate(&CanonicalAssets::default()).unwrap()
    }
}
fn input(song: Value) -> Value {
    json!({"file_type":"project","version":"1.1","instruments":[],"song":song})
}
fn song() -> Value {
    json!({"name":"Song","author":"Author","description":"","patterns":[],"next_pattern_id":0,"tracks":[],"next_track_id":0,"arrangement":[],"sections":[],"next_section_id":0,
        "default_tempo":136.25,"default_time_signature":{"numerator":7,"denominator":8},
        "tempo_changes":[{"tick":0,"bpm":120.0,"ramp":true},{"tick":960,"bpm":240.0,"ramp":false}],
        "time_signature_changes":[{"tick":480,"signature":{"numerator":3,"denominator":4}}],
        "row_resolution":{"rows":32,"ticks_per_row":120},"return_busses":[],"next_return_bus_id":0,"note_graphs":[],"next_note_graph_id":0,"mod_graphs":[],"next_mod_graph_id":0,
        "transport_loop":{"start":0,"end":1920,"enabled":false}})
}
fn limits() -> ProjectTransportLimits {
    ProjectTransportLimits {
        fields: SourceRecordFieldCount::new(100),
        tempo_changes: ProjectTransportChangeCount::new(100),
        meter_changes: ProjectTransportChangeCount::new(100),
    }
}
fn budget() -> ReportLimits {
    ReportLimits {
        entries: ReportEntries::new(1000),
        encoded_bytes: ReportBytes::new(2_000_000),
        native_capture_bytes: ReportBytes::new(5_000_000),
        native_index_values: JsonValueCount::new(100_000),
        native_index_pointer_bytes: JsonPointerBytes::new(5_000_000),
    }
}
fn emit(
    f: &Fixture,
    native: &ProjectDocument,
    converted: ConvertedProjectTransport,
) -> ConversionReport {
    let catalogue = Catalogue::builtin().unwrap();
    let mut builder =
        ReportBuilder::new_v4(f.capture.clone(), native, &catalogue, budget()).unwrap();
    converted.emit_report(&mut builder).unwrap();
    let result = builder.finish().unwrap();
    result.verify_candidate(native).unwrap();
    result
}
fn reasons(report: &ConversionReport, path: &str) -> Vec<Normalization> {
    report
        .entries()
        .filter(|entry| entry.path().as_str() == path)
        .filter_map(|entry| match entry.action() {
            ReportAction::Normalized { reason, .. } => Some(*reason),
            _ => None,
        })
        .collect()
}
#[test]
fn object_and_positional_transport_match_actual_v1_records_in_both_versions() {
    for version in ["1.0", "1.1"] {
        for positional in [false, true] {
            let mut source = song();
            if positional {
                source = json!([
                    "Song",
                    "Author",
                    "",
                    [],
                    0,
                    [],
                    0,
                    [],
                    [],
                    0,
                    [[0, 120.0, true], [960, 240.0, false]],
                    [[480, [3, 4]]],
                    136.25,
                    [7, 8],
                    [32, 120],
                    [],
                    0,
                    [],
                    0,
                    [],
                    0,
                    [0, 1920, false]
                ]);
            }
            let actual: synth_sequencer::Song = serde_json::from_str(&source.to_string()).unwrap();
            assert!((actual.tempo_at(synth_sequencer::Tick(480)).as_f32() - 180.0).abs() < 0.001);
            let mut data = input(source);
            data["version"] = json!(version);
            let mut f = Fixture::text(&data.to_string());
            let converted = f.convert();
            assert_eq!(
                converted.values().transport.default_tempo.as_f64(),
                f64::from(actual.default_tempo.as_f32())
            );
            assert_eq!(
                converted
                    .values()
                    .transport
                    .default_meter
                    .numerator
                    .as_u16(),
                u16::from(actual.default_time_signature.numerator)
            );
            assert_eq!(converted.values().row_grid.rows.as_u32(), 32);
            assert_eq!(converted.values().transport.tempo_changes.len(), 2);
            converted.apply_to(&mut f.root.candidate);
            let native = f.native();
            assert_eq!(
                native.data().transport.loop_region.unwrap().end.as_u64(),
                1920
            );
            assert!(!native.data().transport.loop_region.unwrap().enabled);
            let segment = native.tempo_segment_at(synth_project_v2::automation::SongTick::new(480));
            assert_eq!(
                segment.shape,
                synth_project_v2::transport::TempoShape::LinearPeriod
            );
            assert_eq!(segment.initial.as_f64(), 120.0);
            assert_eq!(segment.final_tempo.as_f64(), 240.0);
            let report = emit(&f, &native, converted);
            let tempo_path = if positional {
                "/song/12"
            } else {
                "/song/default_tempo"
            };
            let row = report
                .entries()
                .find(|row| row.path().as_str() == tempo_path)
                .unwrap();
            assert!(
                matches!(row.action(),ReportAction::Exact{destination: ReportDestination::SnapshotField{field}} if field.as_str()=="/transport/default_tempo")
            );
            let ramp_path = if positional {
                "/song/10/0/2"
            } else {
                "/song/tempo_changes/0/ramp"
            };
            assert!(report.entries().any(|row|row.path().as_str()==ramp_path && matches!(row.action(),ReportAction::Unqualified{capability,..} if capability.as_str()=="v1_tempo_linear_bpm_to_native_period_law_unqualified")));
        }
    }
}
#[test]
fn required_defaults_optional_defaults_and_real_zero_domains_are_distinct() {
    let mut f = Fixture::song(json!({}));
    let converted = f.convert();
    converted.apply_to(&mut f.root.candidate);
    let native = f.native();
    let report = emit(&f, &native, converted);
    for path in [
        "/song/default_tempo",
        "/song/default_time_signature",
        "/song/tempo_changes",
        "/song/time_signature_changes",
    ] {
        assert_eq!(reasons(&report, path), [Normalization::NativeDefault]);
    }
    for path in ["/song/row_resolution", "/song/transport_loop"] {
        assert_eq!(reasons(&report, path), [Normalization::SourceDefault]);
    }
    let mut f = Fixture::song(
        json!({"default_tempo":-12,"default_time_signature":{"numerator":0,"denominator":0,"future":1},"row_resolution":{"rows":0,"ticks_per_row":1},"transport_loop":null,"tempo_changes":[],"time_signature_changes":[]}),
    );
    let sig: synth_sequencer::TimeSignature =
        serde_json::from_str(r#"{"numerator":0,"denominator":0}"#).unwrap();
    assert_eq!(sig.numerator, 0);
    assert_eq!(sig.denominator, 0);
    let grid: synth_sequencer::RowResolution =
        serde_json::from_str(r#"{"rows":0,"ticks_per_row":1}"#).unwrap();
    assert_eq!(grid.rows.as_u16(), 0);
    assert_eq!(grid.ticks_per_row.as_u16(), 1);
    let converted = f.convert();
    assert_eq!(converted.values().row_grid.rows.as_u32(), 64);
    assert_eq!(converted.values().row_grid.ticks_per_row.as_u64(), 1);
    converted.apply_to(&mut f.root.candidate);
    let native = f.native();
    let report = emit(&f, &native, converted);
    assert_eq!(
        reasons(&report, "/song/default_tempo"),
        [Normalization::SourceSetter]
    );
    assert_eq!(
        reasons(&report, "/song/default_time_signature/denominator"),
        [Normalization::NativeDefault]
    );
    assert_eq!(
        reasons(&report, "/song/row_resolution/rows"),
        [Normalization::NativeDefault]
    );
    assert!(report.entries().any(|row| row.path().as_str()
        == "/song/row_resolution/ticks_per_row"
        && matches!(row.action(), ReportAction::Exact { .. })));
    assert!(report.entries().any(|row| row.path().as_str()
        == "/song/default_time_signature/future"
        && matches!(
            row.action(),
            ReportAction::Omitted {
                reason: Omission::UnknownField
            }
        )));
}
#[test]
fn native_tempo_json_preserves_binary64_bits_and_rejects_invalid_values() {
    use synth_project_v2::transport::TempoBpm;
    for value in [93.983_512_878_417_97_f64, 120.0, 1e-200, 1e100, f64::MAX] {
        let tempo = TempoBpm::try_from(value).unwrap();
        let encoded = serde_json::to_string(&tempo).unwrap();
        let restored: TempoBpm = serde_json::from_str(&encoded).unwrap();
        assert_eq!(restored.as_f64().to_bits(), value.to_bits(), "{encoded}");
    }
    for raw in [
        "0", "-0.0", "-2", "1e-400", "1e400", "null", "true", r#""120""#,
    ] {
        assert!(serde_json::from_str::<TempoBpm>(raw).is_err(), "{raw}");
    }
}
#[test]
fn tempo_scalar_goldens_use_direct_v1_bpm_decode_with_numeric_and_setter_evidence() {
    for raw in [
        "-0.0", "-12", "0", "0.1", "1e40", "1e-400", r#""bad""#, "120.125",
    ] {
        let actual = serde_json::from_str::<synth_core::Bpm>(raw);
        let mut f = Fixture::text(&format!(
            r#"{{"file_type":"project","version":"1.1","song":{{"default_tempo":{raw},"default_time_signature":{{"numerator":4,"denominator":4}},"tempo_changes":[],"time_signature_changes":[]}}}}"#
        ));
        let converted = f.convert();
        let expected = actual.as_ref().map_or(120.0, |bpm| f64::from(bpm.as_f32()));
        assert_eq!(
            converted.values().transport.default_tempo.as_f64(),
            expected,
            "{raw}"
        );
        converted.apply_to(&mut f.root.candidate);
        let native = f.native();
        let report = emit(&f, &native, converted);
        let rows = reasons(&report, "/song/default_tempo");
        if actual.is_err() {
            assert_eq!(rows, [Normalization::NativeDefault], "{raw}");
        } else if let Ok(scalar) = serde_json::from_str::<f32>(raw) {
            if !scalar.is_finite() || scalar <= 0.0 {
                assert!(
                    rows.contains(&Normalization::SourceSetter),
                    "{raw}: {rows:?}"
                );
            }
            if raw == "0.1" || raw == "1e-400" || !scalar.is_finite() {
                assert_eq!(rows.first(), Some(&Normalization::SourceNumeric), "{raw}");
            }
        }
    }
}
#[test]
fn invalid_and_duplicate_temporal_rows_are_omitted_and_unique_rows_keep_final_coordinates() {
    let source = json!({"default_tempo":120,"default_time_signature":{"numerator":4,"denominator":4},"tempo_changes":[{"tick":960,"bpm":150},{"tick":0,"bpm":100},{"tick":0,"bpm":200},{"tick":"bad","bpm":80},false,{"tick":480,"bpm":130}],"time_signature_changes":[{"tick":240,"signature":{"numerator":5,"denominator":8}},{"tick":240,"signature":{"numerator":3,"denominator":4}},{"tick":960,"signature":{"numerator":7,"denominator":8}}]});
    let _: Vec<synth_sequencer::TempoChange> =
        serde_json::from_str(r#"[{"tick":0,"bpm":100},{"tick":0,"bpm":200}]"#).unwrap();
    let mut f = Fixture::song(source);
    let converted = f.convert();
    assert_eq!(
        converted
            .values()
            .transport
            .tempo_changes
            .iter()
            .map(|entry| entry.at.as_u64())
            .collect::<Vec<_>>(),
        [480, 960]
    );
    assert_eq!(converted.values().transport.meter_changes.len(), 1);
    converted.apply_to(&mut f.root.candidate);
    let native = f.native();
    let report = emit(&f, &native, converted);
    for index in [1, 2, 3, 4] {
        let path = format!("/song/tempo_changes/{index}");
        assert!(report.entries().any(|row| row.path().as_str() == path
            && matches!(
                row.action(),
                ReportAction::Omitted {
                    reason: Omission::InvalidTopology
                }
            )));
    }
    assert_eq!(
        reasons(&report, "/song/tempo_changes"),
        [Normalization::SourceRepair]
    );
    assert!(report.entries().any(|row|row.path().as_str()=="/song/tempo_changes/5/tick" && matches!(row.action(),ReportAction::Exact{destination:ReportDestination::SnapshotField{field}} if field.as_str()=="/transport/tempo_changes/0/at")));
}
#[test]
fn raw_limits_and_omitted_nested_records_refuse_before_filtering() {
    let f = Fixture::song(json!({"tempo_changes":[null,null]}));
    let mut bounded = limits();
    bounded.tempo_changes = ProjectTransportChangeCount::new(1);
    assert!(matches!(
        convert_project_transport(f.capture.primary().clone(), bounded),
        Err(ProjectTransportError::Limit)
    ));
    let f = Fixture::song(
        json!({"time_signature_changes":[{"tick":0,"signature":{"numerator":4,"denominator":4,"a":1,"b":2,"c":3}},{"tick":0,"signature":{"numerator":3,"denominator":4}}]}),
    );
    let mut bounded = limits();
    bounded.fields = SourceRecordFieldCount::new(4);
    assert!(matches!(
        convert_project_transport(f.capture.primary().clone(), bounded),
        Err(ProjectTransportError::Record(SourceRecordError::Limit))
    ));
}
#[test]
fn invalid_optional_loops_have_explicit_absence_while_disabled_valid_bounds_survive() {
    for source in [
        json!(false),
        json!({"start":960,"end":0,"enabled":false}),
        json!({"start":0,"end":0,"enabled":true}),
        json!({"start":0,"end":960}),
        json!([0, 960, "bad"]),
    ] {
        let mut data = song();
        data["transport_loop"] = source;
        let mut f = Fixture::song(data);
        let converted = f.convert();
        assert!(converted.values().transport.loop_region.is_none());
        converted.apply_to(&mut f.root.candidate);
        let native = f.native();
        let report = emit(&f, &native, converted);
        assert_eq!(
            reasons(&report, "/song/transport_loop"),
            [Normalization::NativeAbsence]
        );
    }
    for enabled in [false, true] {
        let mut data = song();
        data["transport_loop"] = json!({"start":0,"end":1920,"enabled":enabled});
        let mut f = Fixture::song(data);
        let converted = f.convert();
        converted.apply_to(&mut f.root.candidate);
        let native = f.native();
        assert_eq!(
            native.data().transport.loop_region.unwrap().enabled,
            enabled
        );
        let report = emit(&f, &native, converted);
        for key in ["start", "end", "enabled"] {
            let path = format!("/song/transport_loop/{key}");
            assert!(report.entries().any(|row| row.path().as_str() == path
                && matches!(row.action(), ReportAction::Exact { .. })));
        }
    }
}
#[test]
fn changed_final_values_foreign_source_old_format_and_exhausted_budget_poison_reports() {
    let mut baseline = Fixture::song(song());
    let converted = baseline.convert();
    converted.apply_to(&mut baseline.root.candidate);
    let native = baseline.native();
    assert!(
        emit(&baseline, &native, converted)
            .entries()
            .next()
            .is_some()
    );
    for case in 0..16 {
        let mut f = Fixture::song(song());
        let converted = f.convert();
        converted.apply_to(&mut f.root.candidate);
        match case {
            0 => {
                f.root.candidate.transport.default_tempo =
                    synth_project_v2::transport::TempoBpm::try_from(137.0).unwrap()
            }
            1 => {
                f.root.candidate.transport.tempo_changes[0].bpm =
                    synth_project_v2::transport::TempoBpm::try_from(121.0).unwrap()
            }
            2 => f.root.candidate.transport.meter_changes.clear(),
            3 => f.root.candidate.transport.loop_region = None,
            4 => {
                f.root.candidate.editor.row_grid.rows =
                    synth_project_v2::editor::EditorRowCount::try_from(64).unwrap()
            }
            8 => {
                f.root.candidate.transport.default_meter.numerator =
                    synth_project_v2::transport::BeatsPerBar::try_from(5).unwrap()
            }
            9 => {
                f.root.candidate.transport.tempo_changes[0].at =
                    synth_project_v2::automation::SongTick::new(1)
            }
            10 => {
                f.root.candidate.transport.tempo_changes[0].shape =
                    synth_project_v2::transport::TempoShape::Step
            }
            11 => {
                f.root.candidate.transport.meter_changes[0].meter.numerator =
                    synth_project_v2::transport::BeatsPerBar::try_from(6).unwrap()
            }
            12 => {
                f.root.candidate.transport.meter_changes[0].at =
                    synth_project_v2::automation::SongTick::new(481)
            }
            13 => {
                f.root.candidate.editor.row_grid.ticks_per_row =
                    synth_project_v2::editor::EditorTicksPerRow::try_from(240).unwrap()
            }
            14 => {
                f.root.candidate.transport.loop_region.as_mut().unwrap().end =
                    synth_project_v2::automation::SongTick::new(1921)
            }
            15 => {
                f.root
                    .candidate
                    .transport
                    .loop_region
                    .as_mut()
                    .unwrap()
                    .enabled = true
            }
            _ => (),
        }
        let native = f.native();
        let catalogue = Catalogue::builtin().unwrap();
        let capture = if case == 5 {
            Fixture::song(song()).capture
        } else {
            f.capture.clone()
        };
        let mut budget = budget();
        if case == 6 {
            budget.entries = ReportEntries::new(1);
        }
        let mut builder = if case == 7 {
            ReportBuilder::new_v3(capture, &native, &catalogue, budget).unwrap()
        } else {
            ReportBuilder::new_v4(capture, &native, &catalogue, budget).unwrap()
        };
        assert!(converted.emit_report(&mut builder).is_err(), "case {case}");
        assert!(builder.finish().is_err());
    }
}
#[test]
fn apply_and_reporting_preserve_sections_and_unrelated_editor_intent() {
    use synth_project_v2::{
        automation::SongTick,
        transport::{Section, SectionKind, SectionLength},
        values::ProjectColor,
    };
    let mut f = Fixture::song(song());
    let section = Section {
        id: f.root.allocation.allocate().unwrap(),
        name: "Keep".into(),
        kind: SectionKind::Intro,
        start: SongTick::new(0),
        length: SectionLength::try_from(960).unwrap(),
        color: ProjectColor::new([1, 2, 3, 255]),
    };
    f.root.candidate.transport.sections.push(section.clone());
    f.root.candidate.metadata.name = "Unrelated".into();
    let converted = f.convert();
    converted.apply_to(&mut f.root.candidate);
    assert_eq!(
        f.root.candidate.transport.sections.as_slice(),
        std::slice::from_ref(&section)
    );
    let native = f.native();
    assert_eq!(native.data().metadata.name, "Unrelated");
    let report = emit(&f, &native, converted);
    assert!(!report.entries().any(|row|matches!(row.action(),ReportAction::Exact{destination:ReportDestination::SnapshotField{field}} if field.as_str().starts_with("/transport/sections"))));
}

#[test]
fn malformed_present_pools_and_short_positional_defaults_keep_real_source_coordinates() {
    let mut f = Fixture::song(
        json!({"tempo_changes":null,"time_signature_changes":{},"row_resolution":false,"default_time_signature":false}),
    );
    let converted = f.convert();
    converted.apply_to(&mut f.root.candidate);
    let native = f.native();
    let report = emit(&f, &native, converted);
    for path in [
        "/song/tempo_changes",
        "/song/time_signature_changes",
        "/song/row_resolution",
        "/song/default_time_signature",
    ] {
        assert_eq!(reasons(&report, path), [Normalization::NativeDefault]);
    }
    let actual: synth_sequencer::TempoChange = serde_json::from_str("[0,120]").unwrap();
    assert!(!actual.ramp);
    let mut f = Fixture::song(json!({"tempo_changes":[[0,120]],"time_signature_changes":[]}));
    let converted = f.convert();
    converted.apply_to(&mut f.root.candidate);
    let native = f.native();
    let report = emit(&f, &native, converted);
    assert_eq!(
        reasons(&report, "/song/tempo_changes/0"),
        [Normalization::SourceDefault]
    );
    assert!(
        !report
            .entries()
            .any(|row| row.path().as_str() == "/song/tempo_changes/0/2")
    );
    assert_eq!(
        native.data().transport.tempo_changes[0].shape,
        synth_project_v2::transport::TempoShape::Step
    );
}

#[test]
fn missing_or_unreadable_song_defaults_each_destination_at_the_real_parent() {
    for raw in ["[]", r#"["project","1.1",[],0,null]"#] {
        assert!(
            SourceDocument::decode(
                Arc::from(raw),
                SourceLimits {
                    envelope: FormatReadLimits::DEFAULT,
                    values: JsonValueCount::new(100),
                    pointer_bytes: JsonPointerBytes::new(10_000)
                }
            )
            .is_err()
        );
    }
    for text in [
        r#"{"file_type":"project","version":"1.1"}"#,
        r#"{"file_type":"project","version":"1.1","song":null}"#,
        r#"{"file_type":"project","version":"1.1","song":false}"#,
    ] {
        let mut f = Fixture::text(text);
        let converted = f.convert();
        converted.apply_to(&mut f.root.candidate);
        let native = f.native();
        assert_eq!(native.data().transport.default_tempo.as_f64(), 120.0);
        assert_eq!(native.data().transport.default_meter.numerator.as_u16(), 4);
        assert!(native.data().transport.tempo_changes.is_empty());
        assert!(native.data().transport.meter_changes.is_empty());
        assert!(native.data().transport.loop_region.is_none());
        assert_eq!(native.data().editor.row_grid.rows.as_u32(), 64);
        assert_eq!(native.data().editor.row_grid.ticks_per_row.as_u64(), 240);
        let report = emit(&f, &native, converted);
        let rows: Vec<_> = report.entries().collect();
        assert_eq!(rows.len(), 6);
        let mut destinations = std::collections::BTreeSet::new();
        for row in rows {
            assert_eq!(row.path().as_str(), "/song");
            let ReportAction::Normalized {
                reason: Normalization::NativeDefault,
                policy,
                destination: ReportDestination::SnapshotField { field },
                ..
            } = row.action()
            else {
                panic!("native parent default")
            };
            assert_eq!(
                policy.as_str(),
                "v1_invalid_song_native_transport_defaults_v1"
            );
            assert!(destinations.insert(field.as_str().to_owned()));
        }
        assert_eq!(destinations.len(), 6);
    }
}

#[test]
fn short_positional_parents_never_become_their_missing_signature_or_grid() {
    let mut f = Fixture::song(json!({"tempo_changes":[],"time_signature_changes":[[99]]}));
    let converted = f.convert();
    assert_eq!(
        converted.values().transport.meter_changes[0]
            .meter
            .numerator
            .as_u16(),
        4
    );
    converted.apply_to(&mut f.root.candidate);
    let native = f.native();
    let report = emit(&f, &native, converted);
    assert_eq!(
        reasons(&report, "/song/time_signature_changes/0"),
        [Normalization::NativeDefault]
    );
    assert!(report.entries().any(|row| row.path().as_str() == "/song/time_signature_changes/0" && matches!(row.action(), ReportAction::Normalized {reason:Normalization::NativeDefault,policy,destination:ReportDestination::SnapshotField{field},..} if policy.as_str()=="v1_song_meter_native_default_v1" && field.as_str()=="/transport/meter_changes/0/meter")));

    assert!(!report.entries().any(|row|matches!(row.action(),ReportAction::Exact{destination:ReportDestination::SnapshotField{field}} if field.as_str().starts_with("/transport/meter_changes/0/meter"))));
    for length in [13, 14] {
        let mut source = json!([
            "Song",
            "Author",
            "",
            [],
            0,
            [],
            0,
            [],
            [],
            0,
            [],
            [],
            136.25,
            [7, 8]
        ]);
        source.as_array_mut().unwrap().truncate(length);
        let admission = serde_json::from_str::<synth_sequencer::Song>(&source.to_string());
        assert_eq!(admission.is_ok(), length == 14);
        let mut f = Fixture::song(source);
        let converted = f.convert();
        assert_eq!(
            converted
                .values()
                .transport
                .default_meter
                .numerator
                .as_u16(),
            if length == 14 { 7 } else { 4 }
        );
        assert_eq!(converted.values().row_grid.rows.as_u32(), 64);
        assert_eq!(converted.values().row_grid.ticks_per_row.as_u64(), 240);
        converted.apply_to(&mut f.root.candidate);
        let native = f.native();
        let report = emit(&f, &native, converted);
        if length == 13 {
            assert!(report.entries().any(|row| row.path().as_str()=="/song" && matches!(row.action(), ReportAction::Normalized {reason:Normalization::NativeDefault,destination:ReportDestination::SnapshotField{field},..} if field.as_str()=="/transport/default_meter")));
        }
        assert!(report.entries().any(|row|row.path().as_str()=="/song" && matches!(row.action(),ReportAction::Normalized{reason:Normalization::SourceDefault,destination:ReportDestination::SnapshotField{field},..} if field.as_str()=="/editor/row_grid")));
        assert!(!report.entries().any(|row| matches!(
            row.action(),
            ReportAction::Omitted {
                reason: Omission::UnknownField
            }
        )));
        assert!(
            !report
                .entries()
                .any(|row| row.path().as_str() == "/song/0" || row.path().as_str() == "/song/1")
        );
    }
}
