//! Source/PCM identity witnesses for metadata-free, unreferenced V1 bundle assets.
#[path = "../../synth_project_v2/tests/support/note_rack_fixture.rs"]
mod fixture;
use std::{io::Cursor, sync::Arc};
use synth_core::SampleId as SourceSampleId;
use synth_project_v2::{
    authoring::AllocationAuthority,
    document::ProjectDocument,
    format::FormatReadLimits,
    identity::{ProjectNamespace, SampleId},
    json::CanonicalJsonDepth,
    sampling::{SampleAsset, SampleOrigin, SampleSource, SamplingData},
};
use synth_v1_import::{
    authoring::legacy_sample_assets::{
        LegacyBundleMetadata, LegacyPcmBytes, LegacyWaveBytes, LegacyWaveCapture, LegacyWaveKey,
        LegacyWaveLimits,
    },
    conversion::{catalogue::Catalogue, report::*, source::*},
};
const PROJECT: &[u8] = b"{\"file_type\":\"project\",\"version\":\"1.1\"}";
fn name(key: &str) -> SourceMemberName {
    SourceMemberName::parse(key.into()).unwrap()
}
fn capture(entries: &[(&str, &[u8])]) -> Arc<SourceCapture> {
    let mut builder = SourceCaptureBuilder::bundle(
        SourceMemberCount::new(entries.len() + 1),
        CaptureLimits {
            members: SourceMemberCount::new(20),
            names: SourceNameBytes::new(4096),
            payload: SourcePayloadBytes::new(65536),
            values: JsonValueCount::new(100),
            pointers: JsonPointerBytes::new(4096),
            depth: CanonicalJsonDepth::MAX,
            primary: FormatReadLimits::DEFAULT,
        },
    )
    .unwrap();
    builder
        .admit_member(&name("project.json"), PROJECT)
        .unwrap();
    for (key, bytes) in entries {
        builder.admit_member(&name(key), bytes).unwrap();
    }
    Arc::new(builder.finish().unwrap())
}
fn wave(values: &[f32]) -> Vec<u8> {
    let mut cursor = Cursor::new(Vec::new());
    let mut writer = hound::WavWriter::new(
        &mut cursor,
        hound::WavSpec {
            channels: 1,
            sample_rate: 48000,
            bits_per_sample: 32,
            sample_format: hound::SampleFormat::Float,
        },
    )
    .unwrap();
    for value in values {
        writer.write_sample(*value).unwrap();
    }
    writer.finalize().unwrap();
    cursor.into_inner()
}
fn decode(key: &str, bytes: &[u8]) -> LegacyWaveCapture {
    LegacyWaveCapture::decode(
        LegacyWaveKey::parse(key.into()).unwrap(),
        bytes.into(),
        LegacyWaveLimits {
            source: LegacyWaveBytes::new(65536),
            pcm: LegacyPcmBytes::new(65536),
        },
    )
    .unwrap()
}
fn proof(source: &Arc<SourceCapture>, key: &str, wave: &LegacyWaveCapture) -> SampleDecodeEvidence {
    SampleDecodeEvidence::capture(
        source.coordinate(&name(key), JsonPointer::root()).unwrap(),
        wave,
    )
    .unwrap()
}
fn limits() -> ReportLimits {
    ReportLimits {
        entries: ReportEntries::new(100),
        encoded_bytes: ReportBytes::new(100_000),
        native_capture_bytes: ReportBytes::new(100_000),
        native_index_values: JsonValueCount::new(10_000),
        native_index_pointer_bytes: JsonPointerBytes::new(100_000),
    }
}
fn native(waves: Vec<LegacyWaveCapture>) -> (ProjectDocument, Vec<SampleId>) {
    native_with(waves, |_| {})
}
fn native_with(
    waves: Vec<LegacyWaveCapture>,
    edit: impl FnOnce(&mut Vec<SampleAsset>),
) -> (ProjectDocument, Vec<SampleId>) {
    let (mut data, mut assets) = fixture::fixture();
    let authority = AllocationAuthority::open(data.allocation.clone());
    let mut batch = authority.begin();
    let mut samples = Vec::new();
    let mut ids = Vec::new();
    for wave in waves {
        let id = batch.allocate().unwrap();
        ids.push(id);
        let draft = LegacyBundleMetadata::absent()
            .prepare_sample(wave, id)
            .unwrap()
            .admit()
            .unwrap();
        let (sample, payloads) = draft.into_parts();
        for payload in payloads {
            let _id = assets.insert(payload).unwrap();
        }
        samples.push(sample);
    }
    edit(&mut samples);
    data.sampling = SamplingData::new(samples, vec![]).unwrap();
    data.allocation = batch.candidate_snapshot(&authority).unwrap();
    (data.validate(&assets).unwrap(), ids)
}
fn mappings(source: Arc<SourceCapture>, doc: &ProjectDocument, ids: &[SampleId]) -> SampleMappings {
    SampleMappings::new(
        source,
        doc.data().allocation.namespace(),
        ids.iter()
            .enumerate()
            .map(|(i, id)| (SourceSampleId::new(u64::try_from(i + 1).unwrap()), *id)),
    )
    .unwrap()
}
fn disclaimer(
    report: &mut ReportBuilder<'_>,
    proof: &SampleDecodeEvidence,
    sample: SampleId,
) -> Result<(), ReportError> {
    report.record_at(
        proof.coordinate().clone(),
        ReportAction::Unqualified {
            owner: ReportOwner::entity(sample),
            capability: CapabilityId::new("pcm_decoding".into()).unwrap(),
        },
    )
}
#[test]
fn unreferenced_metadata_free_wave_has_a_checked_pcm_witness_without_native_pins() {
    let bytes = wave(&[-0.0, 0.25, -0.5]);
    let expected = bytes.clone();
    let source = capture(&[("samples/1.wav", &bytes)]);
    let decoded = decode("samples/1.wav", &bytes);
    let evidence = proof(&source, "samples/1.wav", &decoded);
    let pcm = decoded.pcm().id();
    let (doc, ids) = native(vec![decoded]);
    let catalogue = Catalogue::builtin().unwrap();
    let mut report = ReportBuilder::new_v3(source.clone(), &doc, &catalogue, limits()).unwrap();
    report
        .bind_sample_mappings(mappings(source, &doc, &ids))
        .unwrap();
    report.record_sample_decode(evidence.clone()).unwrap();
    report.record_sample_decode(evidence.clone()).unwrap();
    disclaimer(&mut report, &evidence, ids[0]).unwrap();
    let report = report.finish().unwrap();
    assert_eq!(report.entries().count(), 2);
    assert!(report.export_json().contains(r#""action":{"kind":"decoded_sample","sample":"9","source_sample":1,"policy":"v1_wav_decode_v1"},"native_json":"\"sha256:c7ce76687207cacc94ac2d75438568754b43f590d35f6415a1a87a9a3406be86\"""#));
    let wire: serde_json::Value = serde_json::from_str(report.export_json()).unwrap();
    assert_eq!(
        wire["entries"][0]["action"],
        serde_json::json!({"kind":"decoded_sample","sample":ids[0],"source_sample":1,"policy":"v1_wav_decode_v1"})
    );
    assert_eq!(
        wire["entries"][0]["native_json"],
        serde_json::to_string(&pcm).unwrap()
    );
    assert_eq!(wire["entries"][0]["source_document"], "samples/1.wav");
    assert_eq!(
        wire["header"]["source_members"].as_array().unwrap().len(),
        2
    );
    assert!(!report.export_json().contains("missing_member"));
    drop(doc);
    drop(bytes);
    drop(evidence);
    assert_eq!(
        report
            .capture()
            .unwrap()
            .member(&name("samples/1.wav"))
            .unwrap()
            .bytes(),
        expected
    );
}
#[test]
fn aliases_and_source_or_native_identity_merges_refuse_before_decoded_rows() {
    let bytes = wave(&[0.25]);
    let (doc, ids) = native(vec![
        decode("samples/1.wav", &bytes),
        decode("samples/2.wav", &bytes),
    ]);
    let source = capture(&[("samples/1.wav", &bytes), ("samples/2.wav", &bytes)]);
    for pairs in [
        vec![(1, ids[0]), (1, ids[1])],
        vec![(1, ids[0]), (2, ids[0])],
        vec![(0, ids[0])],
        vec![(3, ids[0])],
    ] {
        assert!(matches!(
            SampleMappings::new(
                source.clone(),
                doc.data().allocation.namespace(),
                pairs.into_iter().map(|(s, t)| (SourceSampleId::new(s), t))
            ),
            Err(ReportError::Source)
        ));
    }
    for alias in ["samples/01.wav", "samples/+1.wav"] {
        let ambiguous = capture(&[("samples/1.wav", &bytes), (alias, &bytes)]);
        assert!(matches!(
            SampleMappings::new(
                ambiguous.clone(),
                doc.data().allocation.namespace(),
                [(SourceSampleId::new(1), ids[0])]
            ),
            Err(ReportError::Source)
        ));
        assert!(matches!(
            SampleDecodeEvidence::capture(
                ambiguous
                    .coordinate(&name("samples/1.wav"), JsonPointer::root())
                    .unwrap(),
                &decode("samples/1.wav", &bytes)
            ),
            Err(ReportError::Source)
        ));
    }
}
#[test]
fn equal_pcm_sources_keep_distinct_sample_entities_and_clones_cannot_retarget() {
    let bytes = wave(&[0.25]);
    let source = capture(&[("samples/1.wav", &bytes), ("samples/2.wav", &bytes)]);
    let waves = [
        decode("samples/1.wav", &bytes),
        decode("samples/2.wav", &bytes),
    ];
    let evidence = [
        proof(&source, "samples/1.wav", &waves[0]),
        proof(&source, "samples/2.wav", &waves[1]),
    ];
    let (doc, ids) = native(waves.into());
    let catalogue = Catalogue::builtin().unwrap();
    assert_ne!(ids[0], ids[1]);
    assert_eq!(evidence[0].pcm(), evidence[1].pcm());
    let mut report = ReportBuilder::new_v3(source.clone(), &doc, &catalogue, limits()).unwrap();
    report
        .bind_sample_mappings(mappings(source.clone(), &doc, &ids))
        .unwrap();
    for (proof, id) in evidence.iter().zip(&ids) {
        disclaimer(&mut report, proof, *id).unwrap();
        report.record_sample_decode(proof.clone()).unwrap();
    }
    let report = report.finish().unwrap();
    assert_eq!(report.entries().count(), 4);
    let mut cloned = report
        .entries()
        .find_map(|row| {
            matches!(row.action(), ReportAction::DecodedSample { .. }).then(|| row.action().clone())
        })
        .unwrap();
    let ReportAction::DecodedSample { sample, .. } = &mut cloned else {
        panic!("fixture action");
    };
    *sample = ids[1];
    let mut retry = ReportBuilder::new_v3(source.clone(), &doc, &catalogue, limits()).unwrap();
    retry
        .bind_sample_mappings(mappings(source, &doc, &ids))
        .unwrap();
    assert!(matches!(
        retry.record_at(evidence[0].coordinate().clone(), cloned),
        Err(ReportError::Source)
    ));
    assert!(matches!(retry.finish(), Err(ReportError::Failed)));
}
#[test]
fn missing_pairs_conflicting_disclaimers_and_whole_blob_omissions_refuse() {
    let bytes = wave(&[0.25]);
    let source = capture(&[("samples/1.wav", &bytes)]);
    let decoded = decode("samples/1.wav", &bytes);
    let evidence = proof(&source, "samples/1.wav", &decoded);
    let (doc, ids) = native(vec![decoded]);
    let catalogue = Catalogue::builtin().unwrap();
    for decoded_first in [false, true] {
        let mut report = ReportBuilder::new_v3(source.clone(), &doc, &catalogue, limits()).unwrap();
        report
            .bind_sample_mappings(mappings(source.clone(), &doc, &ids))
            .unwrap();
        if decoded_first {
            report.record_sample_decode(evidence.clone()).unwrap();
        } else {
            disclaimer(&mut report, &evidence, ids[0]).unwrap();
        }
        assert!(matches!(report.finish(), Err(ReportError::Source)));
    }
    for decoded_first in [false, true] {
        let mut report = ReportBuilder::new_v3(source.clone(), &doc, &catalogue, limits()).unwrap();
        report
            .bind_sample_mappings(mappings(source.clone(), &doc, &ids))
            .unwrap();
        let omit = ReportAction::Omitted {
            reason: Omission::InvalidAsset,
        };
        let result = if decoded_first {
            report.record_sample_decode(evidence.clone()).unwrap();
            report.record_at(evidence.coordinate().clone(), omit)
        } else {
            report
                .record_at(evidence.coordinate().clone(), omit)
                .unwrap();
            report.record_sample_decode(evidence.clone())
        };
        assert!(matches!(result, Err(ReportError::Source)));
        assert!(matches!(report.finish(), Err(ReportError::Failed)));
    }
    for decoded_first in [false, true] {
        let mut report = ReportBuilder::new_v3(source.clone(), &doc, &catalogue, limits()).unwrap();
        report
            .bind_sample_mappings(mappings(source.clone(), &doc, &ids))
            .unwrap();
        let wrong = source
            .coordinate(&name("project"), JsonPointer::root())
            .unwrap();
        let action = ReportAction::Unqualified {
            owner: ReportOwner::entity(ids[0]),
            capability: CapabilityId::new("pcm_decoding".into()).unwrap(),
        };
        let result = if decoded_first {
            report.record_sample_decode(evidence.clone()).unwrap();
            report.record_at(wrong, action)
        } else {
            report.record_at(wrong, action).unwrap();
            report.record_sample_decode(evidence.clone())
        };
        assert!(matches!(result, Err(ReportError::Source)));
        assert!(matches!(report.finish(), Err(ReportError::Failed)));
    }
}
#[test]
fn byte_key_capture_namespace_and_sample_membership_mismatches_refuse() {
    let bytes = wave(&[0.25]);
    let other_bytes = wave(&[-0.5]);
    let source = capture(&[("samples/1.wav", &bytes), ("extra/", b"")]);
    let decoded = decode("samples/1.wav", &bytes);
    let evidence = proof(&source, "samples/1.wav", &decoded);
    let (doc, ids) = native(vec![decoded]);
    let catalogue = Catalogue::builtin().unwrap();
    for (key, decoded) in [
        ("samples/1.wav", decode("samples/1.wav", &other_bytes)),
        ("samples/1.wav", decode("samples/+1.wav", &bytes)),
        ("project", decode("samples/1.wav", &bytes)),
        ("extra/", decode("samples/1.wav", &bytes)),
    ] {
        assert!(matches!(
            SampleDecodeEvidence::capture(
                source.coordinate(&name(key), JsonPointer::root()).unwrap(),
                &decoded
            ),
            Err(ReportError::Source)
        ));
    }
    for table in [
        SampleMappings::new(
            source.clone(),
            ProjectNamespace::from_bytes([99; 16]),
            [(SourceSampleId::new(1), ids[0])],
        )
        .unwrap(),
        mappings(capture(&[("samples/1.wav", &bytes)]), &doc, &ids),
        SampleMappings::new(
            source.clone(),
            doc.data().allocation.namespace(),
            [(
                SourceSampleId::new(1),
                serde_json::from_str("\"999\"").unwrap(),
            )],
        )
        .unwrap(),
    ] {
        let mut report = ReportBuilder::new_v3(source.clone(), &doc, &catalogue, limits()).unwrap();
        assert!(report.bind_sample_mappings(table).is_err());
        assert!(matches!(report.finish(), Err(ReportError::Failed)));
    }
    let foreign = capture(&[("samples/1.wav", &bytes)]);
    let foreign_evidence = proof(&foreign, "samples/1.wav", &decode("samples/1.wav", &bytes));
    let mut report = ReportBuilder::new_v3(source.clone(), &doc, &catalogue, limits()).unwrap();
    report
        .bind_sample_mappings(mappings(source.clone(), &doc, &ids))
        .unwrap();
    assert!(matches!(
        report.record_sample_decode(foreign_evidence),
        Err(ReportError::Source)
    ));
    assert!(matches!(report.finish(), Err(ReportError::Failed)));
    let (wrong_doc, wrong_ids) = native(vec![decode("samples/1.wav", &other_bytes)]);
    let mut report =
        ReportBuilder::new_v3(source.clone(), &wrong_doc, &catalogue, limits()).unwrap();
    report
        .bind_sample_mappings(mappings(source, &wrong_doc, &wrong_ids))
        .unwrap();
    assert!(matches!(
        report.record_sample_decode(evidence),
        Err(ReportError::Destination)
    ));
    assert!(matches!(report.finish(), Err(ReportError::Failed)));
}
#[test]
fn decoded_native_and_wire_budgets_are_exact_and_maps_bind_only_once() {
    let bytes = wave(&[0.25]);
    let source = capture(&[("samples/1.wav", &bytes)]);
    let decoded = decode("samples/1.wav", &bytes);
    let evidence = proof(&source, "samples/1.wav", &decoded);
    let (doc, ids) = native(vec![decoded]);
    let catalogue = Catalogue::builtin().unwrap();
    let run = |budget| -> Result<ConversionReport, ReportError> {
        let mut report = ReportBuilder::new_v3(source.clone(), &doc, &catalogue, budget)?;
        report.bind_sample_mappings(mappings(source.clone(), &doc, &ids))?;
        disclaimer(&mut report, &evidence, ids[0])?;
        report.record_sample_decode(evidence.clone())?;
        report.record_sample_decode(evidence.clone())?;
        report.finish()
    };
    let successful = run(limits()).unwrap();
    let native_len = successful
        .entries()
        .find_map(|row| row.native_json().map(str::len))
        .unwrap();
    let mut exact = limits();
    exact.native_capture_bytes = ReportBytes::new(native_len);
    exact.encoded_bytes = ReportBytes::new(successful.export_json().len());
    assert_eq!(run(exact).unwrap().export_json(), successful.export_json());
    exact.native_capture_bytes = ReportBytes::new(native_len - 1);
    assert!(matches!(run(exact), Err(ReportError::Budget)));
    exact.native_capture_bytes = ReportBytes::new(native_len);
    exact.encoded_bytes = ReportBytes::new(successful.export_json().len() - 1);
    assert!(matches!(run(exact), Err(ReportError::Budget)));
    let mut report = ReportBuilder::new_v3(source.clone(), &doc, &catalogue, limits()).unwrap();
    report
        .bind_sample_mappings(mappings(source.clone(), &doc, &ids))
        .unwrap();
    assert!(matches!(
        report.bind_sample_mappings(mappings(source, &doc, &ids)),
        Err(ReportError::Source)
    ));
    assert!(matches!(report.finish(), Err(ReportError::Failed)));
}
#[test]
fn old_profiles_reject_mapping_and_prepared_decode_emission() {
    let bytes = wave(&[0.25]);
    let source = capture(&[("samples/1.wav", &bytes)]);
    let decoded = decode("samples/1.wav", &bytes);
    let evidence = proof(&source, "samples/1.wav", &decoded);
    let (doc, ids) = native(vec![decoded]);
    let catalogue = Catalogue::builtin().unwrap();
    for version in [1, 2] {
        let make = || {
            if version == 1 {
                ReportBuilder::new(source.primary().clone(), &doc, &catalogue, limits()).unwrap()
            } else {
                ReportBuilder::new_v2(source.primary().clone(), &doc, &catalogue, limits()).unwrap()
            }
        };
        let mut report = make();
        assert!(matches!(
            report.bind_sample_mappings(mappings(source.clone(), &doc, &ids)),
            Err(ReportError::Version)
        ));
        assert!(matches!(report.finish(), Err(ReportError::Failed)));
        let mut report = make();
        assert!(matches!(
            report.record_sample_decode(evidence.clone()),
            Err(ReportError::Version)
        ));
        assert!(matches!(report.finish(), Err(ReportError::Failed)));
    }
}
#[test]
fn frozen_decoder_law_pins_pcm_edges_signed_zero_and_parser_version() {
    let hound_versions = include_str!("../../../Cargo.lock")
        .split("[[package]]")
        .filter(|part| part.lines().any(|line| line == "name = \"hound\""))
        .collect::<Vec<_>>();
    assert_eq!(
        hound_versions.len(),
        1,
        "decoder policy requires one unambiguous parser version"
    );
    let hound = hound_versions[0];
    assert!(
        hound.lines().any(|line| line == "version = \"3.5.1\""),
        "decoder policy requires explicit parser-version review"
    );
    for (bits, values, expected_values, divisor) in [
        (
            16,
            vec![-32768, -1, 0, 32767],
            [-32768.0f32, -1.0, 0.0, 32767.0],
            32767.0f32,
        ),
        (
            24,
            vec![-8_388_608, -1, 0, 8_388_607],
            [-8_388_608.0f32, -1.0, 0.0, 8_388_607.0],
            8_388_607.0f32,
        ),
    ] {
        let mut cursor = Cursor::new(Vec::new());
        let mut writer = hound::WavWriter::new(
            &mut cursor,
            hound::WavSpec {
                channels: 2,
                sample_rate: 44100,
                bits_per_sample: bits,
                sample_format: hound::SampleFormat::Int,
            },
        )
        .unwrap();
        for value in &values {
            writer.write_sample(*value).unwrap();
        }
        writer.finalize().unwrap();
        let decoded = decode("samples/1.wav", &cursor.into_inner());
        let pcm = decoded.pcm().bytes();
        assert_eq!(&pcm[..8], b"PTYPCM2\0");
        assert_eq!(u32::from_le_bytes(pcm[8..12].try_into().unwrap()), 44100);
        assert_eq!(u32::from_le_bytes(pcm[12..16].try_into().unwrap()), 2);
        assert_eq!(u64::from_le_bytes(pcm[16..24].try_into().unwrap()), 2);
        for (encoded, value) in pcm[24..].as_chunks::<4>().0.iter().zip(expected_values) {
            let expected = value / divisor;
            assert_eq!(f32::from_le_bytes(*encoded).to_bits(), expected.to_bits());
        }
    }
    let decoded = decode("samples/1.wav", &wave(&[-0.0]));
    assert_eq!(&decoded.pcm().bytes()[24..], &(-0.0f32).to_le_bytes());
}
#[test]
fn native_source_origin_and_retained_original_bytes_are_checked() {
    let first = wave(&[0.25]);
    let second = wave(&[-0.5]);
    let source = capture(&[("samples/1.wav", &first), ("samples/2.wav", &second)]);
    let evidence = proof(&source, "samples/1.wav", &decode("samples/1.wav", &first));
    let catalogue = Catalogue::builtin().unwrap();
    for case in 0..4 {
        let (doc, ids) = native_with(
            vec![
                decode("samples/1.wav", &first),
                decode("samples/2.wav", &second),
            ],
            |samples| {
                let old = &samples[0];
                let (origin, original) = match case {
                    0 => (SampleOrigin::Generated {}, old.source().original_bytes()),
                    1 => (
                        SampleOrigin::Imported {
                            path_hint: Some("invented".into()),
                        },
                        old.source().original_bytes(),
                    ),
                    2 => (
                        SampleOrigin::Imported { path_hint: None },
                        samples[1].source().original_bytes(),
                    ),
                    _ => (SampleOrigin::Imported { path_hint: None }, None),
                };
                samples[0] = SampleAsset::new(
                    old.id(),
                    old.name().into(),
                    old.description().into(),
                    old.pcm(),
                    old.defaults(),
                    SampleSource::new(origin, original),
                );
            },
        );
        let mut report = ReportBuilder::new_v3(source.clone(), &doc, &catalogue, limits()).unwrap();
        report
            .bind_sample_mappings(
                SampleMappings::new(
                    source.clone(),
                    doc.data().allocation.namespace(),
                    [(SourceSampleId::new(1), ids[0])],
                )
                .unwrap(),
            )
            .unwrap();
        if case < 3 {
            assert!(matches!(
                report.record_sample_decode(evidence.clone()),
                Err(ReportError::Destination)
            ));
            assert!(matches!(report.finish(), Err(ReportError::Failed)));
        } else {
            report.record_sample_decode(evidence.clone()).unwrap();
            disclaimer(&mut report, &evidence, ids[0]).unwrap();
            assert_eq!(report.finish().unwrap().entries().count(), 2);
        }
    }
}
