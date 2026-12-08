//! Complete-inventory WAV admission and construction-budget precedence.
use std::{io::Cursor, sync::Arc};
use synth_core::SampleId as SourceId;
use synth_project_v2::{
    authoring::AllocationAuthority,
    format::FormatReadLimits,
    identity::{AllocationState, ProjectNamespace},
    json::CanonicalJsonDepth,
};
use synth_v1_import::{
    authoring::legacy_sample_assets::*,
    conversion::{sample_library::*, source::*},
};
fn name(key: &str) -> SourceMemberName {
    SourceMemberName::parse(key.into()).unwrap()
}
fn capture(entries: &[(&str, &[u8])]) -> Arc<SourceCapture> {
    capture_version("1.1", entries)
}
fn capture_version(version: &str, entries: &[(&str, &[u8])]) -> Arc<SourceCapture> {
    let mut b = SourceCaptureBuilder::bundle(
        SourceMemberCount::new(entries.len() + 1),
        CaptureLimits {
            members: SourceMemberCount::new(100),
            names: SourceNameBytes::new(10000),
            payload: SourcePayloadBytes::new(1_000_000),
            values: JsonValueCount::new(1000),
            pointers: JsonPointerBytes::new(10000),
            depth: CanonicalJsonDepth::MAX,
            primary: FormatReadLimits::DEFAULT,
        },
    )
    .unwrap();
    b.admit_member(
        &name("project.json"),
        &serde_json::to_vec(&serde_json::json!({"file_type":"project","version":version})).unwrap(),
    )
    .unwrap();
    for (key, bytes) in entries {
        b.admit_member(&name(key), bytes).unwrap();
    }
    Arc::new(b.finish().unwrap())
}
fn wave(values: &[f32]) -> Vec<u8> {
    let mut c = Cursor::new(Vec::new());
    let mut w = hound::WavWriter::new(
        &mut c,
        hound::WavSpec {
            channels: 1,
            sample_rate: 48000,
            bits_per_sample: 32,
            sample_format: hound::SampleFormat::Float,
        },
    )
    .unwrap();
    for value in values {
        w.write_sample(*value).unwrap();
    }
    w.finalize().unwrap();
    c.into_inner()
}
fn limits(total: usize) -> LibraryWaveLimits {
    LibraryWaveLimits {
        wave: LegacyWaveLimits {
            source: LegacyWaveBytes::new(100_000),
            pcm: LegacyPcmBytes::new(100_000),
        },
        total_pcm: LegacyPcmBytes::new(total),
        samples: LibrarySampleCount::new(100),
    }
}
fn stage(
    capture: Arc<SourceCapture>,
    limits: LibraryWaveLimits,
) -> Result<LibraryWaveStage, LibraryConversionError> {
    let authority =
        AllocationAuthority::open(AllocationState::new(ProjectNamespace::from_bytes([17; 16])));
    capture_library_waves(capture, authority.begin(), limits)
}
#[test]
fn unreferenced_waves_allocate_in_numeric_order_and_equal_pcm_keeps_entities() {
    let w = wave(&[-0.0, 0.25]);
    let source = capture(&[("samples/4294967297.wav", &w), ("samples/2.wav", &w)]);
    let result = stage(source.clone(), limits(64)).unwrap();
    assert_eq!(result.seeds.len(), 2);
    assert_eq!(result.attempted_pcm.get(), 64);
    assert_eq!(result.seeds[0].decoded.source_sample(), SourceId::new(2));
    assert_eq!(
        result.seeds[1].decoded.source_sample(),
        SourceId::new(4294967297)
    );
    assert_ne!(result.seeds[0].sample.id(), result.seeds[1].sample.id());
    assert_eq!(result.seeds[0].sample.pcm(), result.seeds[1].sample.pcm());
    assert_eq!(result.assets.iter().count(), 2);
    assert_eq!(
        result.bindings.resolve(&source, SourceId::new(2)).unwrap(),
        LibrarySampleResolution::Retained(result.seeds[0].sample.id())
    );
    assert_eq!(
        result.bindings.resolve(&source, SourceId::new(3)).unwrap(),
        LibrarySampleResolution::Undeclared
    );
    let equal_capture = capture(&[("samples/4294967297.wav", &w), ("samples/2.wav", &w)]);
    assert!(
        result
            .bindings
            .resolve(&equal_capture, SourceId::new(2))
            .is_err()
    );
    assert_eq!(result.seeds[0].sample.name(), "imported");
    assert_eq!(result.seeds[0].sample.defaults().root_key(), None);
}
#[test]
fn aliases_are_all_omitted_without_decode_or_allocation() {
    let a = wave(&[0.25]);
    let b = wave(&[0.5]);
    let source = capture(&[
        ("samples/1.wav", &a),
        ("samples/+1.wav", &b),
        ("samples/01.wav", &a),
        ("other.bin", b"opaque"),
    ]);
    let result = stage(source.clone(), limits(0)).unwrap();
    assert!(result.seeds.is_empty());
    assert_eq!(result.omissions.len(), 4);
    assert_eq!(result.attempted_pcm.get(), 0);
    assert_eq!(result.assets.iter().count(), 0);
    assert_eq!(
        result.bindings.resolve(&source, SourceId::new(1)).unwrap(),
        LibrarySampleResolution::Omitted
    );
    let paths = result
        .omissions
        .iter()
        .map(|o| o.coordinate().member().as_str())
        .collect::<Vec<_>>();
    assert_eq!(
        paths,
        [
            "other.bin",
            "samples/+1.wav",
            "samples/01.wav",
            "samples/1.wav"
        ]
    );
}
#[test]
fn truncated_huge_data_does_not_consume_pcm_grant_in_either_order() {
    let valid = wave(&[0.25]);
    let mut corrupt = valid.clone();
    let start = usize::try_from(
        hound::WavReader::new(Cursor::new(&corrupt))
            .unwrap()
            .into_inner()
            .position(),
    )
    .unwrap();
    assert_eq!(&corrupt[start - 8..start - 4], b"data");
    corrupt[start - 4..start].copy_from_slice(&0xffff_ff00u32.to_le_bytes());
    for entries in [
        vec![
            ("samples/1.wav", corrupt.as_slice()),
            ("samples/2.wav", valid.as_slice()),
        ],
        vec![
            ("samples/1.wav", valid.as_slice()),
            ("samples/2.wav", corrupt.as_slice()),
        ],
    ] {
        let result = stage(capture(&entries), limits(28)).unwrap();
        assert_eq!(result.seeds.len(), 1);
        assert_eq!(result.omissions.len(), 1);
        assert_eq!(result.attempted_pcm.get(), 28);
    }
    assert!(matches!(
        stage(capture(&[("samples/1.wav", &valid)]), limits(27)),
        Err(LibraryConversionError::Budget)
    ));
}
#[test]
fn nonfinite_decode_consumes_grant_but_header_rejections_do_not() {
    let bad = wave(&[f32::NAN]);
    let valid = wave(&[0.25]);
    let empty = wave(&[]);
    let result = stage(capture(&[("samples/1.wav", &bad)]), limits(28)).unwrap();
    assert_eq!(result.attempted_pcm.get(), 28);
    assert_eq!(result.omissions.len(), 1);
    assert!(matches!(
        stage(
            capture(&[("samples/1.wav", &bad), ("samples/2.wav", &valid)]),
            limits(28)
        ),
        Err(LibraryConversionError::Budget)
    ));
    let result = stage(
        capture(&[("samples/1.wav", &empty), ("samples/2.wav", &valid)]),
        limits(28),
    )
    .unwrap();
    assert_eq!(result.attempted_pcm.get(), 28);
    assert_eq!(result.seeds.len(), 1);
    let mut zero = valid.clone();
    zero[24..32].fill(0);
    let result = stage(capture(&[("samples/1.wav", &zero)]), limits(0)).unwrap();
    assert_eq!(result.attempted_pcm.get(), 0);
    assert_eq!(result.omissions.len(), 1);
}
#[test]
fn oversized_garbage_and_valid_entity_overflow_abort_the_stage() {
    let mut bound = limits(100);
    bound.wave.source = LegacyWaveBytes::new(2);
    assert!(matches!(
        stage(capture(&[("samples/1.wav", b"garbage")]), bound),
        Err(LibraryConversionError::Budget)
    ));
    let valid = wave(&[0.25]);
    let mut bound = limits(28);
    bound.samples = LibrarySampleCount::new(0);
    assert!(matches!(
        stage(capture(&[("samples/1.wav", &valid)]), bound),
        Err(LibraryConversionError::Budget)
    ));
}

#[path = "../../synth_project_v2/tests/support/note_rack_fixture.rs"]
mod fixture;
use synth_project_v2::{
    document::ProjectDocument,
    sampling::{SampleAsset, SamplingData},
};
use synth_v1_import::conversion::{catalogue::Catalogue, report::*};
fn converted(
    entries: &[(&str, &[u8])],
) -> (Arc<SourceCapture>, LibraryConversion, AllocationAuthority) {
    converted_version("1.1", entries)
}
fn converted_version(
    version: &str,
    entries: &[(&str, &[u8])],
) -> (Arc<SourceCapture>, LibraryConversion, AllocationAuthority) {
    let source = capture_version(version, entries);
    let (data, _) = fixture::fixture();
    let authority = AllocationAuthority::open(data.allocation);
    let result = convert_sample_library(
        source.clone(),
        authority.begin(),
        authority.snapshot().namespace(),
        &Catalogue::builtin().unwrap(),
        LibraryLimits {
            waves: limits(1_000_000),
            metadata_rows: LegacyMetadataEntryCount::new(100),
        },
    )
    .unwrap();
    (source, result, authority)
}
#[test]
fn metadata_record_provenance_never_promotes_constructor_anchors_to_source_owners() {
    let wav = wave(&[0.25, -0.5]);
    for version in ["1.0", "1.1"] {
        for (metadata, expected) in [
            (br#"{"samples":[{"id":1,"name":"shadowed","sample_rate":48000,"channels":1,"frame_count":2,"root_note":60,"crop":null,"loop_region":null},{"id":1,"name":"selected","sample_rate":48000,"channels":1,"frame_count":2,"root_note":48,"crop":null,"loop_region":null}]}"#.as_slice(), Some("/samples/1")),
            (br#"[[[1,"selected",48000,1,2,48,null,null]]]"#, Some("/0/0")),
            (br#"{"samples":null}"#, None),
            (br#"{"samples":[]}"#, None),
        ] {
            let (source, result, _) = converted_version(version, &[("samples/1.wav", &wav),
                ("samples/2.wav", &wav), ("metadata.json", metadata)]);
            let LibrarySampleResolution::Retained(first) = result.bindings.resolve(&source, SourceId::new(1)).unwrap()
                else { panic!("retained source 1") };
            let LibrarySampleResolution::Retained(second) = result.bindings.resolve(&source, SourceId::new(2)).unwrap()
                else { panic!("retained source 2") };
            let record = result.trace.source_record(first);
            assert_eq!(record.map(|record| record.pointer().as_str()), expected);
            if let Some(record) = record {
                assert!(record.belongs_to(&source));
                assert_eq!(record.member().as_str(), "metadata.json");
                let foreign = capture_version(version, &[("samples/1.wav", &wav),
                    ("samples/2.wav", &wav), ("metadata.json", metadata)]);
                assert!(!record.belongs_to(&foreign));
                assert!(source.member(record.member()).unwrap().value(record.pointer()).is_some());
            }
            assert!(result.trace.source_record(second).is_none());
            assert_ne!(first, second);
        }
    }
    let (source, result, _) = converted(&[("samples/1.wav", &wav)]);
    let LibrarySampleResolution::Retained(sample) =
        result.bindings.resolve(&source, SourceId::new(1)).unwrap()
    else {
        panic!("retained source 1")
    };
    assert!(result.trace.source_record(sample).is_none());
}
fn candidate(
    result: LibraryConversion,
    authority: &AllocationAuthority,
) -> (ProjectDocument, LibraryTrace) {
    let (mut data, mut assets) = fixture::fixture();
    data.sampling = result.sampling;
    data.allocation = result.allocation.candidate_snapshot(authority).unwrap();
    for asset in result.assets.iter() {
        let _id = assets
            .insert_lease(result.assets.lease(asset.id(), asset.encoding()).unwrap())
            .unwrap();
    }
    (data.validate(&assets).unwrap(), result.trace)
}
fn report_limits_for_test() -> ReportLimits {
    ReportLimits {
        entries: ReportEntries::new(1000),
        encoded_bytes: ReportBytes::new(1_000_000),
        native_capture_bytes: ReportBytes::new(1_000_000),
        native_index_values: JsonValueCount::new(10000),
        native_index_pointer_bytes: JsonPointerBytes::new(1_000_000),
    }
}
fn report(
    source: Arc<SourceCapture>,
    native: &ProjectDocument,
    trace: LibraryTrace,
) -> ConversionReport {
    let catalogue = Catalogue::builtin().unwrap();
    let mut builder = ReportBuilder::new_v4(
        source,
        native,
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
    trace.emit_report(&mut builder).unwrap();
    builder.finish().unwrap()
}
#[test]
fn valid_table_ignores_shape_and_bounds_regions_preserving_crossfade() {
    let w = wave(&[0.25, 0.5, 0.75, 1.0]);
    let m=br#"{"samples":[{"id":1,"name":"last","sample_rate":1,"channels":0,"frame_count":999,"root_note":200,"crop":{"start":1,"end":99},"loop_region":{"start":0,"end":99,"crossfade":77},"future":true}]}"#;
    let (source, result, authority) = converted(&[("samples/1.wav", &w), ("metadata.json", m)]);
    let sample = &result.sampling.samples()[0];
    assert_eq!(sample.name(), "last");
    assert_eq!(sample.defaults().root_key().unwrap().as_u8(), 127);
    assert_eq!(sample.defaults().crop().unwrap().start().as_u64(), 1);
    assert_eq!(sample.defaults().crop().unwrap().end().as_u64(), 4);
    let region = sample.defaults().loop_region().unwrap();
    assert_eq!(region.region(), sample.defaults().crop().unwrap());
    assert_eq!(region.crossfade().as_u64(), 77);
    let (native, trace) = candidate(result, &authority);
    let r = report(source, &native, trace);
    let text = r.export_json();
    assert!(!text.contains("v1_metadata_table_repair"));
    assert!(text.contains("v1_sample_player_region_bounds_v1"));
    let json: serde_json::Value = serde_json::from_str(text).unwrap();
    for path in ["/samples/0/crop/start", "/samples/0/loop_region/crossfade"] {
        let rows = json["entries"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|r| r["source_path"] == path)
            .collect::<Vec<_>>();
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0]["action"]["kind"], "exact");
    }
    assert_eq!(text.matches("\"reason\":\"source_ignored\"").count(), 3);
    assert!(text.contains("\"reason\":\"unknown_field\""));
    assert!(text.contains("\"capability\":\"pcm_decoding\""));
}
#[test]
fn rejected_v1_table_salvages_selected_leaves_and_shadowed_rows_have_no_projection() {
    let w = wave(&[0.25, 0.5]);
    let m=br#"{"samples":[{"id":1,"name":"old"},{"id":1,"name":"salvaged","sample_rate":"ignored","root_note":null,"crop":{"start":9},"loop_region":null}]}"#;
    let (source, result, authority) = converted(&[("samples/1.wav", &w), ("metadata.json", m)]);
    let sample = &result.sampling.samples()[0];
    assert_eq!(sample.name(), "salvaged");
    assert!(sample.defaults().crop().is_none());
    let (native, trace) = candidate(result, &authority);
    let r = report(source, &native, trace);
    let json: serde_json::Value = serde_json::from_str(r.export_json()).unwrap();
    let rows = json["entries"].as_array().unwrap();
    assert_eq!(
        rows.iter()
            .filter(|r| r["action"]["capability"] == "v1_metadata_table_repair")
            .count(),
        1
    );
    let shadow = rows
        .iter()
        .find(|r| r["action"]["reason"] == "source_shadowed")
        .unwrap();
    assert_eq!(shadow["source_path"], "/samples/0");
    assert_eq!(shadow["native_json"], serde_json::Value::Null);
    for path in [
        "/samples/1/id",
        "/samples/1/name",
        "/samples/1/root_note",
        "/samples/1/crop/start",
        "/samples/1/crop/end",
        "/samples/1/loop_region",
    ] {
        assert!(
            rows.iter()
                .any(|r| r["source_path"] == path && r["action"]["reason"] == "source_repair"),
            "missing repair {path}"
        );
    }
}
#[test]
fn missing_metadata_uses_constructor_trace_and_changed_candidate_poisoning_is_atomic() {
    let w = wave(&[-0.0, 0.25]);
    let (source, result, authority) = converted(&[("samples/1.wav", &w)]);
    let (native, trace) = candidate(result, &authority);
    let r = report(source.clone(), &native, trace);
    assert!(r.export_json().contains("\"kind\":\"missing_member\""));
    let (second_source, result, authority) = converted(&[("samples/1.wav", &w)]);
    let (mut data, mut assets) = fixture::fixture();
    let expected = &result.sampling.samples()[0];
    let replacement = SampleAsset::new(
        expected.id(),
        "wrong name".into(),
        expected.description().into(),
        expected.pcm(),
        expected.defaults(),
        expected.source().clone(),
    );
    data.sampling = SamplingData::new(vec![replacement], vec![]).unwrap();
    data.allocation = result.allocation.candidate_snapshot(&authority).unwrap();
    for a in result.assets.iter() {
        let _id = assets
            .insert_lease(result.assets.lease(a.id(), a.encoding()).unwrap())
            .unwrap();
    }
    let native = data.validate(&assets).unwrap();
    let catalogue = Catalogue::builtin().unwrap();
    let mut builder =
        ReportBuilder::new_v4(second_source, &native, &catalogue, report_limits_for_test())
            .unwrap();
    assert!(result.trace.emit_report(&mut builder).is_err());
    assert!(matches!(builder.finish(), Err(ReportError::Failed)));
}

#[test]
fn malformed_containers_missing_assets_and_exact_row_limit_remain_explicit() {
    let w = wave(&[0.25]);
    for metadata in [b"[]".as_slice(), br#"{"samples":null}"#, br#"{}"#] {
        let (source, result, authority) =
            converted(&[("samples/1.wav", &w), ("metadata.json", metadata)]);
        assert_eq!(result.sampling.samples()[0].name(), "imported");
        let (native, trace) = candidate(result, &authority);
        let r = report(source, &native, trace);
        assert!(r.export_json().contains("v1_metadata_table_repair"));
        assert!(r.export_json().contains("\"reason\":\"invalid_value\""));
    }
    let metadata =
        br#"{"samples":[{"id":1,"name":"aliased"},{"id":99,"name":"missing"},false,{"id":0}]}"#;
    let (source, result, authority) = converted(&[
        ("samples/1.wav", &w),
        ("samples/01.wav", &w),
        ("metadata.json", metadata),
    ]);
    assert!(result.sampling.samples().is_empty());
    let (native, trace) = candidate(result, &authority);
    let r = report(source, &native, trace);
    for reason in [
        "missing_asset",
        "dependent_omission",
        "invalid_value",
        "invalid_identity",
    ] {
        assert!(
            r.export_json()
                .contains(&format!("\"reason\":\"{reason}\""))
        );
    }
    let source = capture(&[("metadata.json", metadata)]);
    let authority =
        AllocationAuthority::open(AllocationState::new(ProjectNamespace::from_bytes([17; 16])));
    let l = LibraryLimits {
        waves: limits(0),
        metadata_rows: LegacyMetadataEntryCount::new(3),
    };
    assert!(matches!(
        convert_sample_library(
            source,
            authority.begin(),
            authority.snapshot().namespace(),
            &Catalogue::builtin().unwrap(),
            l
        ),
        Err(LibraryConversionError::Budget)
    ));
}
#[test]
fn integer_field_types_and_empty_region_fallback_do_not_invent_coordinates() {
    let w = wave(&[0.25, 0.5]);
    let metadata=br#"{"samples":[{"id":1,"name":"","root_note":300,"crop":{"start":5.0,"end":10},"loop_region":{"start":9,"end":99,"crossfade":1e2}}]}"#;
    let (source, result, authority) =
        converted(&[("samples/1.wav", &w), ("metadata.json", metadata)]);
    let s = &result.sampling.samples()[0];
    assert_eq!(s.name(), "");
    assert!(s.defaults().root_key().is_none());
    assert!(s.defaults().crop().is_none());
    assert!(s.defaults().loop_region().is_none());
    let (native, trace) = candidate(result, &authority);
    let r = report(source, &native, trace);
    let json: serde_json::Value = serde_json::from_str(r.export_json()).unwrap();
    for row in json["entries"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|r| r["source_path"] == "/samples/0/crop/start")
    {
        assert_eq!(row["native_json"], "null");
        assert!(
            row["action"]["destination"]["field"]
                .as_str()
                .unwrap()
                .ends_with("/defaults/crop")
        );
    }
}

#[test]
fn padded_pcm24_and_multichannel_storage_use_physical_container_width() {
    let mut cursor = Cursor::new(Vec::new());
    let mut writer = hound::WavWriter::new_with_spec_ex(
        &mut cursor,
        hound::WavSpecEx {
            spec: hound::WavSpec {
                channels: 3,
                sample_rate: 44100,
                bits_per_sample: 24,
                sample_format: hound::SampleFormat::Int,
            },
            bytes_per_sample: 4,
        },
    )
    .unwrap();
    for value in [-8_388_608i32, 0, 8_388_607] {
        writer.write_sample(value).unwrap();
    }
    writer.finalize().unwrap();
    let wave = cursor.into_inner();
    let result = stage(capture(&[("samples/1.wav", &wave)]), limits(36)).unwrap();
    assert_eq!(result.seeds.len(), 1);
    assert_eq!(result.attempted_pcm.get(), 36);
    let asset = result
        .assets
        .get(
            result.seeds[0].sample.pcm(),
            synth_project_v2::assets::AssetEncoding::PcmF32LeV1,
        )
        .unwrap();
    let shape = asset.pcm_shape().unwrap();
    assert_eq!(shape.channels().as_u32(), 3);
    assert_eq!(shape.frames().as_u64(), 1);
    // The stored data has twelve bytes, although valid sample bits total nine.
    let reader = hound::WavReader::new(Cursor::new(&wave)).unwrap();
    let start = usize::try_from(reader.into_inner().position()).unwrap();
    assert_eq!(
        u32::from_le_bytes(wave[start - 4..start].try_into().unwrap()),
        12
    );
    let truncated = &wave[..wave.len() - 1];
    let result = stage(capture(&[("samples/1.wav", truncated)]), limits(0)).unwrap();
    assert!(result.seeds.is_empty());
    assert_eq!(result.omissions.len(), 1);
    assert_eq!(result.attempted_pcm.get(), 0);
}

#[test]
fn metadata_struct_sequences_preserve_values_and_positional_source_coordinates() {
    let w = wave(&[0.25, 0.5]);
    for version in ["1.0", "1.1"] {
        for metadata in [
            br#"{"samples":[[1,"sequence",48000,1,2,null,[0,2,77],[0,2]]]}"#.as_slice(),
            br#"[[[1,"sequence",48000,1,2,null,[0,2,77],[0,2]]]]"#,
        ] {
            let (source, result, authority) = converted_version(
                version,
                &[("samples/1.wav", &w), ("metadata.json", metadata)],
            );
            let s = &result.sampling.samples()[0];
            assert_eq!(s.name(), "sequence");
            assert_eq!(s.defaults().crop().unwrap().end().as_u64(), 2);
            assert_eq!(s.defaults().loop_region().unwrap().crossfade().as_u64(), 77);
            let (native, trace) = candidate(result, &authority);
            let r = report(source, &native, trace);
            assert!(!r.export_json().contains("v1_metadata_table_repair"));
            let root = if metadata.starts_with(b"{") {
                "/samples"
            } else {
                "/0"
            };
            let json: serde_json::Value = serde_json::from_str(r.export_json()).unwrap();
            assert!(
                json["entries"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .any(|r| r["source_path"] == format!("{root}/0/1")
                        && r["native_json"] == "\"sequence\"")
            );
            assert!(
                json["entries"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .any(
                        |r| r["source_path"] == format!("{root}/0/6/2") && r["native_json"] == "77"
                    )
            );
        }
    }
    let (source, result, authority) =
        converted(&[("samples/1.wav", &w), ("metadata.json", b"[[]]")]);
    let (native, trace) = candidate(result, &authority);
    let r = report(source, &native, trace);
    assert!(!r.export_json().contains("v1_metadata_table_repair"));
    let (source, result, authority) = converted(&[
        ("samples/1.wav", &w),
        ("metadata.json", br#"{"samples":[[1,"partial"]]}"#),
    ]);
    let (native, trace) = candidate(result, &authority);
    let r = report(source, &native, trace);
    assert!(r.export_json().contains("v1_metadata_table_repair"));
}
#[test]
fn unsupported_container_width_and_entity_limit_precede_decode_work() {
    let mut bad = wave(&[0.25, 0.5]);
    bad[28..32].copy_from_slice(&384_000u32.to_le_bytes());
    bad[32..34].copy_from_slice(&8u16.to_le_bytes());
    let reader = hound::WavReader::new(Cursor::new(&bad)).unwrap();
    assert_eq!(reader.len(), 1);
    let result = stage(capture(&[("samples/1.wav", &bad)]), limits(0)).unwrap();
    assert_eq!(result.omissions.len(), 1);
    assert_eq!(result.attempted_pcm.get(), 0);
    let nan = wave(&[f32::NAN]);
    let mut bound = limits(28);
    bound.samples = LibrarySampleCount::new(0);
    // The entity budget refuses before inspecting the NaN payload. A late budget
    // check would decode, omit it and incorrectly return a successful empty stage.
    assert!(matches!(
        stage(capture(&[("samples/1.wav", &nan)]), bound),
        Err(LibraryConversionError::Budget)
    ));
}
