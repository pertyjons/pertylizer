//! Actual V1 bundle laws for the standalone library converter; development only.
use pertylizer::{
    bundle::load_bundle,
    project::{GlobalProjectState, ProjectFile},
};
use serde_json::{Value, json};
use std::{
    io::{Cursor, Write},
    path::Path,
};
use synth_core::SampleId as SourceSampleId;
use synth_sampler::{SampleLibrary, SampleSource};
use synth_v1_import::authoring::legacy_sample_assets::{
    LegacyPcmBytes, LegacyWaveBytes, LegacyWaveCapture, LegacyWaveKey, LegacyWaveLimits,
};

fn project(version: &str) -> Vec<u8> {
    let mut project = ProjectFile::new(
        vec![],
        0,
        None,
        synth_sequencer::Song::new("bundle oracle"),
        GlobalProjectState::default(),
    );
    project.version = version.into();
    serde_json::to_vec(&project).unwrap()
}
fn float_wave() -> Vec<u8> {
    float_wave_values(&[-0.0, 0.25])
}
fn float_wave_values(values: &[f32]) -> Vec<u8> {
    float_wave_at_rate(values, 48000)
}
fn float_wave_at_rate(values: &[f32], rate: u32) -> Vec<u8> {
    let mut cursor = Cursor::new(Vec::new());
    let mut writer = hound::WavWriter::new(
        &mut cursor,
        hound::WavSpec {
            channels: 1,
            sample_rate: rate,
            bits_per_sample: 32,
            sample_format: hound::SampleFormat::Float,
        },
    )
    .unwrap();
    for sample in values {
        writer.write_sample(*sample).unwrap();
    }
    writer.finalize().unwrap();
    cursor.into_inner()
}
fn bundle(path: &Path, version: &str, metadata: Option<&Value>, waves: &[(&str, &[u8])]) {
    let encoded = metadata.map(serde_json::to_vec).transpose().unwrap();
    bundle_raw_metadata(path, version, encoded.as_deref(), waves);
}
fn bundle_raw_metadata(
    path: &Path,
    version: &str,
    metadata: Option<&[u8]>,
    waves: &[(&str, &[u8])],
) {
    let mut archive = zip::ZipWriter::new(std::fs::File::create(path).unwrap());
    let options = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated);
    archive.start_file("project.json", options).unwrap();
    archive.write_all(&project(version)).unwrap();
    if let Some(metadata) = metadata {
        archive.start_file("metadata.json", options).unwrap();
        archive.write_all(metadata).unwrap();
    }
    for (name, bytes) in waves {
        archive.start_file(*name, options).unwrap();
        archive.write_all(bytes).unwrap();
    }
    archive.finish().unwrap();
}
fn entry(id: u64, name: &str) -> Value {
    json!({"id":id,"name":name,"sample_rate":48000,"channels":1,"frame_count":2,"root_note":null,"loop_region":null,"crop":null})
}
#[test]
fn actual_v1_metadata_free_and_last_foreign_reference_defaults_are_observed() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("oracle.zip");
    let bytes = float_wave();
    let id = (1u64 << 32) + 1;
    let key = format!("samples/{id}.wav");
    for version in ["1.0", "1.1"] {
        bundle(&path, version, None, &[(&key, &bytes)]);
        let mut library = SampleLibrary::new();
        let loaded = load_bundle(&path, &mut library).unwrap();
        assert_eq!(loaded.version, version);
        let sample = library.get(synth_sampler::SampleId::new(id)).unwrap();
        assert_eq!(sample.meta.name, "imported");
        assert!(sample.meta.root_note.is_none());
        assert!(sample.meta.loop_region.is_none());
        assert!(sample.meta.crop.is_none());
        assert_eq!(sample.meta.sample_rate.as_u32(), 48000);
        assert_eq!(sample.data[0].to_bits(), (-0.0f32).to_bits());
        assert!(matches!(
            sample.meta.source,
            SampleSource::Imported {
                original_path: None
            }
        ));
        let mut selected = entry(id, "last");
        selected["root_note"] = json!(200);
        selected["loop_region"] = json!({"start":0,"end":2,"crossfade":99});
        selected["crop"] = json!({"start":0,"end":1});
        let metadata = json!({"samples":[entry(id,"first"),selected]});
        bundle(&path, version, Some(&metadata), &[(&key, &bytes)]);
        let mut library = SampleLibrary::new();
        load_bundle(&path, &mut library).unwrap();
        let sample = library.get(synth_sampler::SampleId::new(id)).unwrap();
        assert_eq!(sample.meta.name, "last");
        assert_eq!(sample.meta.root_note.unwrap().as_u8(), 127);
        assert_eq!(sample.meta.loop_region.unwrap().end.as_usize(), 2);
        assert!(sample.meta.crop.is_some());
        let mut bad = entry(id, "discarded by V1 whole-table decode");
        bad["root_note"] = json!(300);
        let metadata = json!({"samples":[bad]});
        bundle(&path, version, Some(&metadata), &[(&key, &bytes)]);
        let mut library = SampleLibrary::new();
        load_bundle(&path, &mut library).unwrap();
        assert_eq!(
            library
                .get(synth_sampler::SampleId::new(id))
                .unwrap()
                .meta
                .name,
            "imported"
        );
    }
}
#[test]
fn actual_v1_ignores_shape_claims_and_aliases_choose_archive_order() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("oracle.zip");
    let bytes = float_wave();
    let later = float_wave_values(&[0.5, -0.25]);
    let mut declared = entry(1, "shape claims");
    declared["sample_rate"] = json!(44100);
    declared["channels"] = json!(2);
    declared["frame_count"] = json!(999);
    bundle(
        &path,
        "1.1",
        Some(&json!({"samples":[declared]})),
        &[("samples/1.wav", &bytes), ("samples/01.wav", &later)],
    );
    let mut library = SampleLibrary::new();
    load_bundle(&path, &mut library).unwrap();
    assert_eq!(library.len(), 1);
    let sample = library.get(synth_sampler::SampleId::new(1)).unwrap();
    assert_eq!(sample.meta.name, "shape claims");
    assert_eq!(sample.meta.sample_rate.as_u32(), 48000);
    assert_eq!(sample.data.len(), 2);
    assert_eq!(sample.data[0].to_bits(), 0.5f32.to_bits());
    // This normal model decoder is independent of the application's private WAV function.
    let canonical = LegacyWaveCapture::decode(
        LegacyWaveKey::parse("samples/1.wav".into()).unwrap(),
        later.into_boxed_slice(),
        LegacyWaveLimits {
            source: LegacyWaveBytes::new(65536),
            pcm: LegacyPcmBytes::new(65536),
        },
    )
    .unwrap();
    assert_eq!(canonical.key().source(), SourceSampleId::new(1));
    for (word, actual) in canonical.pcm().bytes()[24..]
        .as_chunks::<4>()
        .0
        .iter()
        .zip(sample.data.iter())
    {
        assert_eq!(f32::from_le_bytes(*word).to_bits(), actual.to_bits());
    }
}
#[test]
fn actual_v1_player_bounds_regions_at_playback_without_consuming_crossfade() {
    use synth_core::{ChannelCount, SampleCount};
    use synth_sampler::{CropRegion, FrameIndex, LoopRegion, SamplePlayer};
    let data: std::sync::Arc<[f32]> = vec![0.25, 0.5, 0.75, 1.0].into();
    let crop = CropRegion {
        start: FrameIndex::new(1),
        end: FrameIndex::new(99),
    };
    let loop_region = LoopRegion {
        start: FrameIndex::new(0),
        end: FrameIndex::new(99),
        crossfade: SampleCount::new(77),
    };
    let mut player = SamplePlayer::new(
        data.clone(),
        ChannelCount::Mono,
        4,
        Some(crop),
        Some(loop_region),
    );
    let mut output = [0.0f32; 8];
    assert!(player.render(&mut output, 4));
    assert_eq!(output, [0.5, 0.5, 0.75, 0.75, 1.0, 1.0, 0.5, 0.5]);
    let exact = CropRegion {
        start: FrameIndex::new(1),
        end: FrameIndex::new(3),
    };
    let mut player = SamplePlayer::new(data, ChannelCount::Mono, 4, Some(exact), Some(loop_region));
    let mut output = [0.0f32; 8];
    assert!(player.render(&mut output, 4));
    assert_eq!(output, [0.5, 0.5, 0.75, 0.75, 0.5, 0.5, 0.75, 0.75]);
}
#[test]
fn actual_v1_integer_pcm_edges_match_the_frozen_native_decoder() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("integer.zip");
    for (bits, values, expected, divisor) in [
        (
            16,
            [-32768, -1, 0, 32767],
            [-32768.0f32, -1.0, 0.0, 32767.0],
            32767.0f32,
        ),
        (
            24,
            [-8_388_608, -1, 0, 8_388_607],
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
        for value in values {
            writer.write_sample(value).unwrap();
        }
        writer.finalize().unwrap();
        let bytes = cursor.into_inner();
        let canonical = LegacyWaveCapture::decode(
            LegacyWaveKey::parse("samples/42.wav".into()).unwrap(),
            bytes.clone().into_boxed_slice(),
            LegacyWaveLimits {
                source: LegacyWaveBytes::new(65536),
                pcm: LegacyPcmBytes::new(65536),
            },
        )
        .unwrap();
        for version in ["1.0", "1.1"] {
            bundle(&path, version, None, &[("samples/42.wav", &bytes)]);
            let mut library = SampleLibrary::new();
            load_bundle(&path, &mut library).unwrap();
            let sample = library.get(synth_sampler::SampleId::new(42)).unwrap();
            assert_eq!(sample.data.len(), 4);
            for ((actual, word), expected) in sample
                .data
                .iter()
                .zip(canonical.pcm().bytes()[24..].as_chunks::<4>().0.iter())
                .zip(expected)
            {
                assert_eq!(actual.to_bits(), (expected / divisor).to_bits());
                assert_eq!(f32::from_le_bytes(*word).to_bits(), actual.to_bits());
            }
        }
    }
}
#[test]
fn actual_v1_empty_nonfinite_zero_rate_and_malformed_metadata_differences_are_explicit() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("invalid-native.zip");
    let mut zero_rate = float_wave_values(&[0.25]);
    assert_eq!(&zero_rate[12..16], b"fmt ");
    zero_rate[24..32].fill(0); // rate and byte rate; Hound's writer cannot construct rate zero.
    for bytes in [
        float_wave_values(&[]),
        float_wave_values(&[f32::NAN]),
        zero_rate,
    ] {
        bundle_raw_metadata(
            &path,
            "1.1",
            Some(b"{not json"),
            &[("samples/1.wav", &bytes)],
        );
        let mut library = SampleLibrary::new();
        load_bundle(&path, &mut library).unwrap();
        assert_eq!(library.len(), 1);
        assert_eq!(
            library
                .get(synth_sampler::SampleId::new(1))
                .unwrap()
                .meta
                .name,
            "imported"
        );
        assert!(
            LegacyWaveCapture::decode(
                LegacyWaveKey::parse("samples/1.wav".into()).unwrap(),
                bytes.into_boxed_slice(),
                LegacyWaveLimits {
                    source: LegacyWaveBytes::new(65536),
                    pcm: LegacyPcmBytes::new(65536)
                }
            )
            .is_err()
        );
    }
    let bytes = float_wave();
    bundle_raw_metadata(&path, "1.1", Some(b"\xff"), &[("samples/1.wav", &bytes)]);
    assert!(load_bundle(&path, &mut SampleLibrary::new()).is_err());
}

#[test]
fn echoing_library_retains_all_nine_samples_through_the_standalone_converter() {
    use std::io::Read;
    use synth_project_v2::{
        assets::AssetEncoding,
        authoring::AllocationAuthority,
        format::FormatReadLimits,
        identity::{AllocationState, ProjectNamespace},
        json::CanonicalJsonDepth,
    };
    use synth_v1_import::{
        authoring::legacy_sample_assets::LegacyMetadataEntryCount,
        conversion::{catalogue::Catalogue, sample_library::*, source::*},
    };
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../assets/examples/projects/echoing.ptz.zip");
    let mut legacy = SampleLibrary::new();
    load_bundle(&path, &mut legacy).unwrap();
    let mut archive = zip::ZipArchive::new(std::fs::File::open(path).unwrap()).unwrap();
    let mut capture = SourceCaptureBuilder::bundle(
        SourceMemberCount::new(archive.len()),
        CaptureLimits {
            members: SourceMemberCount::new(20),
            names: SourceNameBytes::new(4096),
            payload: SourcePayloadBytes::new(2_000_000),
            values: JsonValueCount::new(100_000),
            pointers: JsonPointerBytes::new(8_000_000),
            depth: CanonicalJsonDepth::MAX,
            primary: FormatReadLimits::DEFAULT,
        },
    )
    .unwrap();
    for index in 0..archive.len() {
        let mut member = archive.by_index(index).unwrap();
        let name = SourceMemberName::parse(member.name().into()).unwrap();
        assert!(member.size() <= 2_000_000);
        let mut bytes = Vec::new();
        member.read_to_end(&mut bytes).unwrap();
        capture.admit_member(&name, &bytes).unwrap();
    }
    let capture = std::sync::Arc::new(capture.finish().unwrap());
    let authority =
        AllocationAuthority::open(AllocationState::new(ProjectNamespace::from_bytes([17; 16])));
    let converted = convert_sample_library(
        capture,
        authority.begin(),
        authority.snapshot().namespace(),
        &Catalogue::builtin().unwrap(),
        LibraryLimits {
            waves: LibraryWaveLimits {
                wave: LegacyWaveLimits {
                    source: LegacyWaveBytes::new(1_000_000),
                    pcm: LegacyPcmBytes::new(2_000_000),
                },
                total_pcm: LegacyPcmBytes::new(4_000_000),
                samples: LibrarySampleCount::new(9),
            },
            metadata_rows: LegacyMetadataEntryCount::new(20),
        },
    )
    .unwrap();
    assert_eq!(converted.sampling.samples().len(), 9);
    for (index, native) in converted.sampling.samples().iter().enumerate() {
        let source_id = SourceSampleId::new(u64::try_from(index + 1).unwrap());
        let original = legacy.get(source_id).unwrap();
        assert_eq!(native.name(), original.meta.name);
        let actual = converted
            .assets
            .get(native.pcm(), AssetEncoding::PcmF32LeV1)
            .unwrap();
        let shape = actual.pcm_shape().unwrap();
        assert_eq!(
            shape.rate().as_device_rate().as_u32(),
            original.meta.sample_rate.as_u32()
        );
        assert_eq!(
            shape.frames().as_u64(),
            u64::try_from(original.meta.frame_count.as_usize()).unwrap()
        );
        let (chunks, remainder) = actual.bytes().get(24..).unwrap().as_chunks::<4>();
        assert!(remainder.is_empty());
        let pcm = chunks
            .iter()
            .map(|b| u32::from_le_bytes(*b))
            .collect::<Vec<_>>();
        assert_eq!(
            pcm,
            original
                .data()
                .iter()
                .map(|v| v.to_bits())
                .collect::<Vec<_>>()
        );
    }
}

#[test]
fn actual_v1_accepts_struct_sequences_in_metadata_roots_rows_and_regions() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("sequence.zip");
    let wave = float_wave_values(&[0.25, 0.5]);
    // The empty sequence root's bundle result alone cannot distinguish accepted
    // metadata from V1's silent fallback. Observe its actual DTO decoder too.
    assert!(serde_json::from_value::<pertylizer::bundle::BundleMetadata>(json!([[]])).is_ok());
    for root in [json!([]), json!([[], true])] {
        assert!(serde_json::from_value::<pertylizer::bundle::BundleMetadata>(root).is_err());
    }
    for version in ["1.0", "1.1"] {
        for metadata in [
            json!({"samples":[[1,"sequence",48000,1,2,null,[0,2,77],[0,2]]]}),
            json!([[[1, "sequence", 48000, 1, 2, null, [0, 2, 77], [0, 2]]]]),
        ] {
            bundle(&path, version, Some(&metadata), &[("samples/1.wav", &wave)]);
            let mut library = SampleLibrary::new();
            load_bundle(&path, &mut library).unwrap();
            let sample = library.get(SourceSampleId::new(1)).unwrap();
            assert_eq!(sample.meta.name, "sequence");
            assert_eq!(sample.meta.crop.unwrap().end.as_usize(), 2);
            assert_eq!(sample.meta.loop_region.unwrap().crossfade.as_usize(), 77);
        }
        for bad_row in [
            json!([1, "partial"]),
            json!([1, "excess", 48000, 1, 2, null, null, null, true]),
            json!({"id":1,"name":"short crop","sample_rate":48000,"channels":1,"frame_count":2,"crop":[0]}),
            json!({"id":1,"name":"long crop","sample_rate":48000,"channels":1,"frame_count":2,"crop":[0,2,3]}),
            json!({"id":1,"name":"short loop","sample_rate":48000,"channels":1,"frame_count":2,"loop_region":[0,2]}),
            json!({"id":1,"name":"long loop","sample_rate":48000,"channels":1,"frame_count":2,"loop_region":[0,2,77,88]}),
        ] {
            let metadata = json!({"samples":[entry(2,"valid companion"),bad_row]});
            assert!(
                serde_json::from_value::<pertylizer::bundle::BundleMetadata>(metadata.clone())
                    .is_err()
            );
            bundle(
                &path,
                version,
                Some(&metadata),
                &[("samples/1.wav", &wave), ("samples/2.wav", &wave)],
            );
            let mut library = SampleLibrary::new();
            load_bundle(&path, &mut library).unwrap();
            // One bad struct sequence rejects the complete table, including a
            // separate valid row whose name would otherwise be applied.
            assert_eq!(
                library.get(SourceSampleId::new(2)).unwrap().meta.name,
                "imported"
            );
        }
        bundle(
            &path,
            version,
            Some(&json!([[]])),
            &[("samples/1.wav", &wave)],
        );
        let mut library = SampleLibrary::new();
        load_bundle(&path, &mut library).unwrap();
        assert_eq!(
            library.get(SourceSampleId::new(1)).unwrap().meta.name,
            "imported"
        );
    }
}
