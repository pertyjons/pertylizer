use super::{
    ArchiveError, ArchiveLimits,
    codec::{self, DecodedArchive},
    directory, member,
};
use crate::{
    assets::CanonicalAssets,
    document::ProjectDocument,
    format::{ArchiveEntryLimit, ByteLength, LegacyProjectVersion, SemanticProjectDigest},
};
use std::{
    cell::Cell,
    io::{self, Cursor, Read, Seek, SeekFrom, Write},
};
use zip::{CompressionMethod, write::SimpleFileOptions};

use crate::{
    canonical_test_fixture as canonical_fixture, sample_test_fixture as sample_map_fixture,
};

fn fixture(sample: bool) -> (ProjectDocument, CanonicalAssets) {
    let (mut candidate, assets) = if sample {
        sample_map_fixture::fixture()
    } else {
        canonical_fixture::fixture()
    };
    candidate.default_glide =
        crate::values::GlideTime::try_from(synth_core_v2::Seconds::new(0.1).unwrap()).unwrap();
    (candidate.validate(&assets).unwrap(), assets)
}
fn encoded(sample: bool) -> Vec<u8> {
    let (document, assets) = fixture(sample);
    let mut writer = Cursor::new(Vec::new());
    codec::encode(
        &mut writer,
        &document,
        &assets,
        crate::format::PublicationId::from([7; 32]),
        ArchiveLimits::DEFAULT,
    )
    .unwrap();
    writer.into_inner()
}
fn zip_entries(entries: &[(&str, &[u8], CompressionMethod)]) -> Vec<u8> {
    let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for (name, bytes, method) in entries {
        zip.start_file(
            *name,
            SimpleFileOptions::default().compression_method(*method),
        )
        .unwrap();
        zip.write_all(bytes).unwrap();
    }
    zip.finish().unwrap().into_inner()
}

#[test]
fn native_asset_free_and_sample_packages_round_trip_canonical_source_and_digest() {
    for sample in [false, true] {
        let (expected, originals) = fixture(sample);
        let bytes = encoded(sample);
        let result = codec::decode(&mut Cursor::new(&bytes), ArchiveLimits::DEFAULT).unwrap();
        let DecodedArchive::Native {
            document, assets, ..
        } = result
        else {
            panic!("expected native package")
        };
        assert_eq!(*document, expected);
        assert_eq!(
            SemanticProjectDigest::of(&document).unwrap(),
            SemanticProjectDigest::of(&expected).unwrap()
        );
        for original in originals.iter() {
            assert_eq!(
                assets
                    .get(original.id(), original.encoding())
                    .unwrap()
                    .bytes(),
                original.bytes()
            );
        }
        let mut directory =
            directory::read(&mut Cursor::new(&bytes), ArchiveLimits::DEFAULT).unwrap();
        directory.validate_native(&mut Cursor::new(&bytes)).unwrap();
        let names: Vec<_> = directory
            .entries
            .iter()
            .map(|entry| entry.name.as_slice())
            .collect();
        let mut sorted = names.clone();
        sorted.sort_unstable();
        assert_eq!(names, sorted);
        for entry in directory.entries {
            assert_eq!(entry.method, 8);
        }
        let mut zip = zip::ZipArchive::new(Cursor::new(&bytes)).unwrap();
        assert!(zip.comment().is_empty());
        for index in 0..zip.len() {
            let file = zip.by_index(index).unwrap();
            assert_eq!(file.last_modified(), Some(zip::DateTime::default()));
            assert!(file.comment().is_empty());
            assert_eq!(file.unix_mode().unwrap() & 0o7777, 0);
        }
    }
}

#[test]
fn legacy_json_and_zip_dispatch_before_native_closed_member_checks() {
    for version in ["1.0", "1.1"] {
        let json = format!("{{\"file_type\":\"project\",\"version\":\"{version}\",\"song\":{{}}}}");
        let bytes = zip_entries(&[
            ("project.json", json.as_bytes(), CompressionMethod::Stored),
            (
                "legacy-only-metadata.json",
                b"{}",
                CompressionMethod::Stored,
            ),
        ]);
        for source in [json.as_bytes(), bytes.as_slice()] {
            let result = codec::decode(&mut Cursor::new(source), ArchiveLimits::DEFAULT).unwrap();
            let DecodedArchive::Legacy {
                version: found,
                project_json,
            } = result
            else {
                panic!("expected converter dispatch")
            };
            assert_eq!(
                found,
                if version == "1.0" {
                    LegacyProjectVersion::V1_0
                } else {
                    LegacyProjectVersion::V1_1
                }
            );
            assert_eq!(project_json, json);
        }
    }
}

#[test]
fn native_raw_json_stored_members_unknown_members_and_missing_assets_refuse() {
    let (document, assets) = fixture(false);
    let json = crate::format::encode_envelope(
        &document,
        &assets,
        crate::format::PublicationId::from([7; 32]),
        ArchiveLimits::DEFAULT.format,
    )
    .unwrap();
    assert!(matches!(
        codec::decode(&mut Cursor::new(json.as_bytes()), ArchiveLimits::DEFAULT),
        Err(ArchiveError::Structure(_))
    ));
    let stored = zip_entries(&[("project.json", json.as_bytes(), CompressionMethod::Stored)]);
    assert!(matches!(
        codec::decode(&mut Cursor::new(stored), ArchiveLimits::DEFAULT),
        Err(ArchiveError::Member(_))
    ));
    let extra = zip_entries(&[
        ("project.json", json.as_bytes(), CompressionMethod::Deflated),
        ("extra.bin", b"x", CompressionMethod::Deflated),
    ]);
    assert!(matches!(
        codec::decode(&mut Cursor::new(extra), ArchiveLimits::DEFAULT),
        Err(ArchiveError::Member(name)) if name == "extra.bin"
    ));
    let (document, assets) = fixture(true);
    let json = crate::format::encode_envelope(
        &document,
        &assets,
        crate::format::PublicationId::from([7; 32]),
        ArchiveLimits::DEFAULT.format,
    )
    .unwrap();
    let missing = zip_entries(&[("project.json", json.as_bytes(), CompressionMethod::Deflated)]);
    let declared =
        crate::format::DecodedEnvelope::decode(&json, ArchiveLimits::DEFAULT.format).unwrap();
    let expected = declared.asset_records()[0].path().as_str();
    let failure = codec::decode(&mut Cursor::new(missing), ArchiveLimits::DEFAULT)
        .err()
        .unwrap();
    assert!(failure.to_string().contains(expected));
    assert!(matches!(failure, ArchiveError::Missing(name) if name == expected));
}

#[test]
fn missing_and_undeclared_members_are_named_before_any_asset_decode_in_either_file_order() {
    use crate::{
        assets::{AssetEncoding, CanonicalAsset},
        format::{DecodedEnvelope, encode_envelope},
        sampling::{SampleAsset, SampleSource, SamplingData},
    };
    let (mut candidate, mut assets) = sample_map_fixture::fixture();
    let original = assets
        .insert(
            CanonicalAsset::from_bytes(
                AssetEncoding::SourceBytesV1,
                b"original".to_vec().into_boxed_slice(),
            )
            .unwrap(),
        )
        .unwrap();
    let sample = &candidate.sampling.samples()[0];
    let sample = SampleAsset::new(
        sample.id(),
        sample.name().into(),
        sample.description().into(),
        sample.pcm(),
        sample.defaults(),
        SampleSource::new(sample.source().origin().clone(), Some(original)),
    );
    candidate.sampling =
        SamplingData::new(vec![sample], candidate.sampling.maps().to_vec()).unwrap();
    let document = candidate.validate(&assets).unwrap();
    let json = encode_envelope(
        &document,
        &assets,
        crate::format::PublicationId::from([7; 32]),
        ArchiveLimits::DEFAULT.format,
    )
    .unwrap();
    let envelope = DecodedEnvelope::decode(&json, ArchiveLimits::DEFAULT.format).unwrap();
    assert_eq!(envelope.asset_records().len(), 2);
    let first = &envelope.asset_records()[0];
    let second = &envelope.asset_records()[1];
    let mut corrupt = assets
        .get(first.id(), first.encoding())
        .unwrap()
        .bytes()
        .to_vec();
    *corrupt.last_mut().unwrap() ^= 1;
    let other = assets.get(second.id(), second.encoding()).unwrap().bytes();
    for reversed in [false, true] {
        for extra in [false, true] {
            let mut entries = vec![
                ("project.json", json.as_bytes(), CompressionMethod::Deflated),
                (
                    first.path().as_str(),
                    corrupt.as_slice(),
                    CompressionMethod::Deflated,
                ),
            ];
            if extra {
                // Equal counts still hide the second declared member: its
                // name, rather than this replacement, must explain the refusal.
                entries.push(("extra.bin", b"extra", CompressionMethod::Deflated));
            }
            if reversed {
                entries.reverse();
            }
            let failure = codec::decode(
                &mut Cursor::new(zip_entries(&entries)),
                ArchiveLimits::DEFAULT,
            )
            .err()
            .unwrap();
            assert!(failure.to_string().contains(second.path().as_str()));
            assert!(
                matches!(failure, ArchiveError::Missing(name) if name == second.path().as_str())
            );
        }
        let mut entries = vec![
            ("project.json", json.as_bytes(), CompressionMethod::Deflated),
            (
                first.path().as_str(),
                corrupt.as_slice(),
                CompressionMethod::Deflated,
            ),
            (second.path().as_str(), other, CompressionMethod::Deflated),
            ("extra.bin", b"extra", CompressionMethod::Deflated),
        ];
        if reversed {
            entries.reverse();
        }
        assert!(matches!(
            codec::decode(&mut Cursor::new(zip_entries(&entries)), ArchiveLimits::DEFAULT),
            Err(ArchiveError::Member(name)) if name == "extra.bin"
        ));
    }
}

#[test]
fn archive_directory_input_and_decoded_limits_are_enforced() {
    let bytes = encoded(true);
    let mut limits = ArchiveLimits::DEFAULT;
    limits.format.entries = ArchiveEntryLimit::new(1);
    assert!(matches!(
        codec::decode(&mut Cursor::new(&bytes), limits),
        Err(ArchiveError::EntryLimit)
    ));
    limits = ArchiveLimits::DEFAULT;
    limits.metadata_bytes = ByteLength::new(1);
    assert!(matches!(
        codec::decode(&mut Cursor::new(&bytes), limits),
        Err(ArchiveError::MetadataLimit)
    ));
    limits = ArchiveLimits::DEFAULT;
    limits.input_bytes = ByteLength::new(1);
    assert!(matches!(
        codec::decode(&mut Cursor::new(&bytes), limits),
        Err(ArchiveError::InputLimit)
    ));
    limits = ArchiveLimits::DEFAULT;
    limits.format.json.bytes = crate::json::CanonicalJsonBytes::new(1);
    assert!(codec::decode(&mut Cursor::new(&bytes), limits).is_err());
}

#[test]
fn mismatched_local_names_offsets_trailing_bytes_and_crc_refuse() {
    let original = encoded(false);
    let mut bytes = original.clone();
    bytes[30] ^= 1;
    assert!(matches!(
        codec::decode(&mut Cursor::new(bytes), ArchiveLimits::DEFAULT),
        Err(ArchiveError::Structure(_))
    ));
    let mut bytes = original.clone();
    bytes.push(0);
    assert!(codec::decode(&mut Cursor::new(bytes), ArchiveLimits::DEFAULT).is_err());
    let directory_at = original
        .windows(4)
        .position(|bytes| bytes == b"PK\x01\x02")
        .unwrap();
    let mut bytes = original.clone();
    bytes[directory_at + 42..directory_at + 46].copy_from_slice(&u32::MAX.to_le_bytes());
    assert!(codec::decode(&mut Cursor::new(bytes), ArchiveLimits::DEFAULT).is_err());
    let mut bytes = original;
    bytes[14..18].copy_from_slice(&0_u32.to_le_bytes());
    bytes[directory_at + 16..directory_at + 20].copy_from_slice(&0_u32.to_le_bytes());
    assert!(codec::decode(&mut Cursor::new(bytes), ArchiveLimits::DEFAULT).is_err());
}

fn descriptor_fixture(wide: bool, signature: bool) -> Vec<u8> {
    let mut bytes = encoded(false);
    let directory = directory::read(&mut Cursor::new(&bytes), ArchiveLimits::DEFAULT).unwrap();
    let entry = directory.document("project.json").unwrap();
    let central = usize::try_from(entry.data.get() + entry.compressed.get()).unwrap();
    let crc = entry.crc;
    let compressed = entry.compressed.get();
    let decoded = entry.decoded.get();
    bytes[6..8].copy_from_slice(&8_u16.to_le_bytes());
    bytes[14..26].fill(0);
    bytes[central + 8..central + 10].copy_from_slice(&8_u16.to_le_bytes());
    if wide {
        bytes[4..6].copy_from_slice(&45_u16.to_le_bytes());
        bytes[central + 6..central + 8].copy_from_slice(&45_u16.to_le_bytes());
    }
    let mut descriptor = Vec::new();
    if signature {
        descriptor.extend_from_slice(b"PK\x07\x08");
    }
    descriptor.extend_from_slice(&crc.to_le_bytes());
    if wide {
        descriptor.extend_from_slice(&compressed.to_le_bytes());
        descriptor.extend_from_slice(&decoded.to_le_bytes());
    } else {
        descriptor.extend_from_slice(&u32::try_from(compressed).unwrap().to_le_bytes());
        descriptor.extend_from_slice(&u32::try_from(decoded).unwrap().to_le_bytes());
    }
    let added = descriptor.len();
    bytes.splice(central..central, descriptor);
    let footer = bytes.len() - 22;
    bytes[footer + 16..footer + 20]
        .copy_from_slice(&u32::try_from(central + added).unwrap().to_le_bytes());
    bytes
}

fn zip64_footer_fixture() -> Vec<u8> {
    let mut bytes = encoded(false);
    let footer = bytes.split_off(bytes.len() - 22);
    let size = u64::from(directory::u32_at(&footer, 12).unwrap());
    let start = u64::from(directory::u32_at(&footer, 16).unwrap());
    let offset = u64::try_from(bytes.len()).unwrap();
    let mut extended = Vec::new();
    extended.extend_from_slice(b"PK\x06\x06");
    extended.extend_from_slice(&44_u64.to_le_bytes());
    extended.extend_from_slice(&45_u16.to_le_bytes());
    extended.extend_from_slice(&45_u16.to_le_bytes());
    extended.extend_from_slice(&0_u32.to_le_bytes());
    extended.extend_from_slice(&0_u32.to_le_bytes());
    extended.extend_from_slice(&1_u64.to_le_bytes());
    extended.extend_from_slice(&1_u64.to_le_bytes());
    extended.extend_from_slice(&size.to_le_bytes());
    extended.extend_from_slice(&start.to_le_bytes());
    extended.extend_from_slice(b"PK\x06\x07");
    extended.extend_from_slice(&0_u32.to_le_bytes());
    extended.extend_from_slice(&offset.to_le_bytes());
    extended.extend_from_slice(&1_u32.to_le_bytes());
    let mut footer = footer;
    footer[8..12].fill(0xff);
    footer[12..20].fill(0xff);
    bytes.extend(extended);
    bytes.extend(footer);
    bytes
}

#[test]
fn signed_unsigned_and_zip64_data_descriptors_preserve_the_native_document() {
    let (expected, _) = fixture(false);
    for wide in [false, true] {
        for signature in [false, true] {
            let bytes = descriptor_fixture(wide, signature);
            let result = codec::decode(&mut Cursor::new(&bytes), ArchiveLimits::DEFAULT).unwrap();
            let DecodedArchive::Native { document, .. } = result else {
                panic!("expected native descriptor package")
            };
            assert_eq!(*document, expected);
            let mut damaged = bytes;
            let dir = directory::read(&mut Cursor::new(&damaged), ArchiveLimits::DEFAULT).unwrap();
            let entry = dir.document("project.json").unwrap();
            let at = usize::try_from(entry.data.get() + entry.compressed.get()).unwrap();
            damaged[at + if signature { 4 } else { 0 }] ^= 1;
            assert!(matches!(
                codec::decode(&mut Cursor::new(damaged), ArchiveLimits::DEFAULT),
                Err(ArchiveError::Structure(_))
            ));
        }
    }
}

#[test]
fn zip64_local_fields_and_footer_are_bounded_and_round_trip() {
    let (expected, assets) = fixture(false);
    let json = crate::format::encode_envelope(
        &expected,
        &assets,
        crate::format::PublicationId::from([7; 32]),
        ArchiveLimits::DEFAULT.format,
    )
    .unwrap();
    let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
    zip.start_file(
        "project.json",
        SimpleFileOptions::default()
            .compression_method(CompressionMethod::Deflated)
            .large_file(true),
    )
    .unwrap();
    zip.write_all(json.as_bytes()).unwrap();
    let local = zip.finish().unwrap().into_inner();
    for bytes in [local, zip64_footer_fixture()] {
        let result = codec::decode(&mut Cursor::new(bytes), ArchiveLimits::DEFAULT).unwrap();
        let DecodedArchive::Native { document, .. } = result else {
            panic!("expected native ZIP64 package")
        };
        assert_eq!(*document, expected);
    }
    let mut bytes = zip64_footer_fixture();
    let at = bytes
        .windows(4)
        .position(|bytes| bytes == b"PK\x06\x06")
        .unwrap();
    bytes[at + 24..at + 40].fill(0xff);
    assert!(matches!(
        codec::decode(&mut Cursor::new(bytes), ArchiveLimits::DEFAULT),
        Err(ArchiveError::EntryLimit)
    ));
    let mut bytes = zip64_footer_fixture();
    bytes[at + 48..at + 56].fill(0xff);
    assert!(codec::decode(&mut Cursor::new(bytes), ArchiveLimits::DEFAULT).is_err());
}

#[test]
fn native_unsafe_paths_symlinks_directories_and_encryption_refuse() {
    let (document, assets) = fixture(false);
    let json = crate::format::encode_envelope(
        &document,
        &assets,
        crate::format::PublicationId::from([7; 32]),
        ArchiveLimits::DEFAULT.format,
    )
    .unwrap();
    for name in [
        "../escape",
        "/absolute",
        "a\\b",
        "assets/../x",
        "dir/",
        "C:/file",
        "a//b",
    ] {
        let bytes = zip_entries(&[
            ("project.json", json.as_bytes(), CompressionMethod::Deflated),
            (name, b"x", CompressionMethod::Deflated),
        ]);
        assert!(matches!(
            codec::decode(&mut Cursor::new(bytes), ArchiveLimits::DEFAULT),
            Err(ArchiveError::Member(_))
        ));
    }
    let original = encoded(false);
    let central = original
        .windows(4)
        .position(|bytes| bytes == b"PK\x01\x02")
        .unwrap();
    let mut bytes = original.clone();
    bytes[central + 4..central + 6].copy_from_slice(&0x0314_u16.to_le_bytes());
    bytes[central + 38..central + 42].copy_from_slice(&(0o120_777_u32 << 16).to_le_bytes());
    assert!(matches!(
        codec::decode(&mut Cursor::new(bytes), ArchiveLimits::DEFAULT),
        Err(ArchiveError::Member(_))
    ));
    let mut bytes = original;
    bytes[6..8].copy_from_slice(&1_u16.to_le_bytes());
    bytes[central + 8..central + 10].copy_from_slice(&1_u16.to_le_bytes());
    assert!(matches!(
        codec::decode(&mut Cursor::new(bytes), ArchiveLimits::DEFAULT),
        Err(ArchiveError::Member(_))
    ));
}

struct Counted<'a> {
    cursor: Cursor<&'a [u8]>,
    reads: &'a Cell<usize>,
    chunk: usize,
}
impl Read for Counted<'_> {
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        let n = buffer.len().min(self.chunk);
        let read = self.cursor.read(&mut buffer[..n])?;
        self.reads.set(self.reads.get() + read);
        Ok(read)
    }
}
impl Seek for Counted<'_> {
    fn seek(&mut self, position: SeekFrom) -> io::Result<u64> {
        self.cursor.seek(position)
    }
}

#[test]
fn quota_refusal_and_partial_decode_do_not_drain_compressed_data_on_drop() {
    let bytes = encoded(false);
    let dir = directory::read(&mut Cursor::new(&bytes), ArchiveLimits::DEFAULT).unwrap();
    let entry = dir.document("project.json").unwrap();
    let reads = Cell::new(0);
    let mut reader = Counted {
        cursor: Cursor::new(&bytes),
        reads: &reads,
        chunk: 1,
    };
    let mut limits = ArchiveLimits::DEFAULT.format;
    limits.json.bytes = crate::json::CanonicalJsonBytes::new(0);
    let mut budget = crate::format::FormatReadBudget::new(limits);
    let result = member::decode(&mut reader, entry, |input| {
        budget
            .read_json(input, entry.decoded)
            .map_err(ArchiveError::from)
    });
    assert!(result.is_err());
    assert_eq!(reads.get(), 0);
    let before_drop = Cell::new(0);
    let mut budget = crate::format::FormatReadBudget::new(ArchiveLimits::DEFAULT.format);
    let result = member::decode(&mut reader, entry, |input| {
        let result = budget
            .read_json(input, ByteLength::new(1))
            .map_err(ArchiveError::from);
        before_drop.set(reads.get());
        result
    });
    assert!(result.is_err());
    assert!(u64::try_from(before_drop.get()).unwrap() < entry.compressed.get());
    assert_eq!(reads.get(), before_drop.get());
}

#[test]
fn decompressor_does_not_read_during_unwinding() {
    let bytes = encoded(false);
    let dir = directory::read(&mut Cursor::new(&bytes), ArchiveLimits::DEFAULT).unwrap();
    let entry = dir.document("project.json").unwrap();
    let reads = Cell::new(0);
    let before_drop = Cell::new(0);
    let mut reader = Counted {
        cursor: Cursor::new(&bytes),
        reads: &reads,
        chunk: 1,
    };
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let _: Result<(), ArchiveError> = member::decode(&mut reader, entry, |input| {
            let mut one = [0_u8; 1];
            input.read_exact(&mut one)?;
            before_drop.set(reads.get());
            panic!("injected decoder action panic")
        });
    }));
    assert!(result.is_err());
    assert!(u64::try_from(before_drop.get()).unwrap() < entry.compressed.get());
    assert_eq!(reads.get(), before_drop.get());
}

#[test]
fn fragmented_archive_reads_do_not_change_container_dispatch() {
    let bytes = encoded(true);
    let reads = Cell::new(0);
    let mut reader = Counted {
        cursor: Cursor::new(&bytes),
        reads: &reads,
        chunk: 1,
    };
    assert!(matches!(
        codec::decode(&mut reader, ArchiveLimits::DEFAULT),
        Ok(DecodedArchive::Native { .. })
    ));
}

#[test]
fn duplicate_directory_names_and_undeclared_local_files_refuse() {
    let (document, assets) = fixture(false);
    let json = crate::format::encode_envelope(
        &document,
        &assets,
        crate::format::PublicationId::from([7; 32]),
        ArchiveLimits::DEFAULT.format,
    )
    .unwrap();
    let mut bytes = zip_entries(&[
        ("project.json", json.as_bytes(), CompressionMethod::Deflated),
        ("same.txt", b"a", CompressionMethod::Deflated),
        ("diff.txt", b"b", CompressionMethod::Deflated),
    ]);
    for at in 0..bytes.len() - 7 {
        if bytes.get(at..at + 8) == Some(b"diff.txt") {
            bytes[at..at + 8].copy_from_slice(b"same.txt");
        }
    }
    assert!(matches!(
        codec::decode(&mut Cursor::new(bytes), ArchiveLimits::DEFAULT),
        Err(ArchiveError::Structure("duplicate member name"))
    ));

    let mut bytes = zip_entries(&[
        ("hidden.bin", b"hidden", CompressionMethod::Deflated),
        ("project.json", json.as_bytes(), CompressionMethod::Deflated),
    ]);
    let footer = bytes.len() - 22;
    let central = usize::try_from(directory::u32_at(&bytes, footer + 16).unwrap()).unwrap();
    let removed = 46
        + usize::from(directory::u16_at(&bytes, central + 28).unwrap())
        + usize::from(directory::u16_at(&bytes, central + 30).unwrap())
        + usize::from(directory::u16_at(&bytes, central + 32).unwrap());
    let size = directory::u32_at(&bytes, footer + 12).unwrap() - u32::try_from(removed).unwrap();
    bytes.drain(central..central + removed);
    let footer = bytes.len() - 22;
    bytes[footer + 8..footer + 10].copy_from_slice(&1_u16.to_le_bytes());
    bytes[footer + 10..footer + 12].copy_from_slice(&1_u16.to_le_bytes());
    bytes[footer + 12..footer + 16].copy_from_slice(&size.to_le_bytes());
    assert!(matches!(
        codec::decode(&mut Cursor::new(bytes), ArchiveLimits::DEFAULT),
        Err(ArchiveError::Structure(
            "overlapping or undeclared local member"
        ))
    ));
}

#[test]
fn forged_directory_counts_and_multipart_footers_refuse() {
    let original = encoded(false);
    for count in [0_u16, 2, u16::MAX] {
        let mut bytes = original.clone();
        let footer = bytes.len() - 22;
        bytes[footer + 8..footer + 10].copy_from_slice(&count.to_le_bytes());
        bytes[footer + 10..footer + 12].copy_from_slice(&count.to_le_bytes());
        assert!(codec::decode(&mut Cursor::new(bytes), ArchiveLimits::DEFAULT).is_err());
    }
    let mut bytes = original;
    let footer = bytes.len() - 22;
    bytes[footer + 4..footer + 6].copy_from_slice(&1_u16.to_le_bytes());
    assert!(matches!(
        codec::decode(&mut Cursor::new(bytes), ArchiveLimits::DEFAULT),
        Err(ArchiveError::Structure("multipart archive"))
    ));
}

#[test]
fn bundled_v1_zip_selects_the_converter_without_native_member_rejection() {
    let bytes = include_bytes!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../assets/examples/projects/echoing.ptz.zip"
    ));
    assert!(matches!(
        codec::decode(&mut Cursor::new(bytes.as_slice()), ArchiveLimits::DEFAULT),
        Ok(DecodedArchive::Legacy { .. })
    ));
}

#[test]
fn native_reference_validation_runs_before_returning_a_document() {
    let (document, assets) = fixture(false);
    let json = crate::format::encode_envelope(
        &document,
        &assets,
        crate::format::PublicationId::from([7; 32]),
        ArchiveLimits::DEFAULT.format,
    )
    .unwrap();
    let mut value: serde_json::Value = serde_json::from_str(&json).unwrap();
    value["document"]["default_tuning"] = serde_json::json!("999999");
    let text = value.to_string();
    let bytes = zip_entries(&[("project.json", text.as_bytes(), CompressionMethod::Deflated)]);
    assert!(matches!(
        codec::decode(&mut Cursor::new(bytes), ArchiveLimits::DEFAULT),
        Err(ArchiveError::Format(crate::format::FormatError::Document(
            _
        )))
    ));
}

#[test]
fn undeclared_overlapping_compressed_ranges_refuse_after_dispatch() {
    let (document, assets) = fixture(false);
    let json = crate::format::encode_envelope(
        &document,
        &assets,
        crate::format::PublicationId::from([7; 32]),
        ArchiveLimits::DEFAULT.format,
    )
    .unwrap();
    let mut bytes = zip_entries(&[
        ("first", b"x", CompressionMethod::Deflated),
        ("project.json", json.as_bytes(), CompressionMethod::Deflated),
    ]);
    let directory = directory::read(&mut Cursor::new(&bytes), ArchiveLimits::DEFAULT).unwrap();
    let root = directory.document("project.json").unwrap();
    let central = usize::try_from(root.data.get() + root.compressed.get()).unwrap();
    let first = &directory.entries[0];
    let overlapping = root.local.get() + 1 - first.data.get();
    let size = u32::try_from(overlapping).unwrap();
    bytes[18..22].copy_from_slice(&size.to_le_bytes());
    bytes[central + 20..central + 24].copy_from_slice(&size.to_le_bytes());
    assert!(matches!(
        codec::decode(&mut Cursor::new(bytes), ArchiveLimits::DEFAULT),
        Err(ArchiveError::Structure("overlapping compressed members"))
    ));
}

#[test]
fn compressed_tail_and_truncated_stream_refuse_even_with_matching_decoded_crc() {
    let original = encoded(false);
    let directory = directory::read(&mut Cursor::new(&original), ArchiveLimits::DEFAULT).unwrap();
    let entry = directory.document("project.json").unwrap();
    let data = usize::try_from(entry.data.get()).unwrap();
    let end = usize::try_from(entry.data.get() + entry.compressed.get()).unwrap();
    for tail in [vec![0], vec![0; 9000]] {
        let mut bytes = original.clone();
        bytes.splice(end..end, tail.iter().copied());
        let mut entry_directory =
            directory::read(&mut Cursor::new(&original), ArchiveLimits::DEFAULT).unwrap();
        let entry = &mut entry_directory.entries[0];
        entry.compressed =
            ByteLength::new(entry.compressed.get() + u64::try_from(tail.len()).unwrap());
        let result = member::decode(&mut Cursor::new(bytes), entry, |reader| {
            let mut decoded = Vec::new();
            reader.read_to_end(&mut decoded)?;
            Ok(decoded)
        });
        assert!(result.is_err());
    }
    // Clip a genuine stream before its final byte. Keep the decoded size and
    // CRC from the complete stream, while bounding the compressed input to the
    // actual truncated span: the decoder must require StreamEnd, not just EOF.
    let mut truncated_directory =
        directory::read(&mut Cursor::new(&original), ArchiveLimits::DEFAULT).unwrap();
    let truncated = &mut truncated_directory.entries[0];
    truncated.compressed = ByteLength::new(truncated.compressed.get() - 1);
    assert!(
        member::decode(
            &mut Cursor::new(&original[..end - 1]),
            truncated,
            |reader| {
                io::copy(reader, &mut io::sink())?;
                Ok(())
            }
        )
        .is_err()
    );
    assert!(data < end - 1);
}

#[test]
fn native_container_rejects_a_declared_compressed_tail() {
    let (document, assets) = fixture(false);
    let json = crate::format::encode_envelope(
        &document,
        &assets,
        crate::format::PublicationId::from([7; 32]),
        ArchiveLimits::DEFAULT.format,
    )
    .unwrap();
    let mut bytes = zip_entries(&[("project.json", json.as_bytes(), CompressionMethod::Deflated)]);
    let footer = bytes.len() - 22;
    let central = usize::try_from(directory::u32_at(&bytes, footer + 16).unwrap()).unwrap();
    let compressed = directory::u32_at(&bytes, central + 20).unwrap();
    bytes[18..22].copy_from_slice(&(compressed + 1).to_le_bytes());
    bytes[central + 20..central + 24].copy_from_slice(&(compressed + 1).to_le_bytes());
    bytes.splice(central..central, [0]);
    let footer = bytes.len() - 22;
    bytes[footer + 16..footer + 20]
        .copy_from_slice(&u32::try_from(central + 1).unwrap().to_le_bytes());
    // Directory closure, decoded size and CRC are otherwise all consistent.
    let mut directory = directory::read(&mut Cursor::new(&bytes), ArchiveLimits::DEFAULT).unwrap();
    directory.validate_native(&mut Cursor::new(&bytes)).unwrap();
    assert!(codec::decode(&mut Cursor::new(bytes), ArchiveLimits::DEFAULT).is_err());
}

fn zip_with_extra(raw: &str, json: &[u8], kind: u16, value: &[u8]) -> Vec<u8> {
    // Inject after writing: ZipWriter parses Unicode extras before assigning its
    // raw filename, so it cannot construct this adversarial reader fixture.
    let mut bytes = zip_entries(&[(raw, json, CompressionMethod::Deflated)]);
    let footer = bytes.len() - 22;
    let central = usize::try_from(directory::u32_at(&bytes, footer + 16).unwrap()).unwrap();
    let mut extra = Vec::new();
    extra.extend_from_slice(&kind.to_le_bytes());
    extra.extend_from_slice(&u16::try_from(value.len()).unwrap().to_le_bytes());
    extra.extend_from_slice(value);
    let central_extra = central + 46 + raw.len();
    bytes.splice(central_extra..central_extra, extra.iter().copied());
    bytes[central + 30..central + 32]
        .copy_from_slice(&u16::try_from(extra.len()).unwrap().to_le_bytes());
    let local_extra = 30 + raw.len();
    bytes.splice(local_extra..local_extra, extra.iter().copied());
    bytes[28..30].copy_from_slice(&u16::try_from(extra.len()).unwrap().to_le_bytes());
    let footer = bytes.len() - 22;
    let size = directory::u32_at(&bytes, footer + 12).unwrap();
    bytes[footer + 12..footer + 16]
        .copy_from_slice(&(size + u32::try_from(extra.len()).unwrap()).to_le_bytes());
    bytes[footer + 16..footer + 20]
        .copy_from_slice(&u32::try_from(central + extra.len()).unwrap().to_le_bytes());
    bytes
}

fn unicode_zip(raw: &str, effective: &str, json: &[u8]) -> Vec<u8> {
    let mut value = vec![1];
    value.extend_from_slice(&crc32fast::hash(raw.as_bytes()).to_le_bytes());
    value.extend_from_slice(effective.as_bytes());
    zip_with_extra(raw, json, 0x7075, &value)
}

#[test]
fn unicode_path_dispatch_matches_pinned_reader_and_native_aliases_refuse() {
    let legacy = br#"{"file_type":"project","version":"1.0","song":{}}"#;
    let bytes = unicode_zip("source.json", "project.json", legacy);
    let mut pinned = zip::ZipArchive::new(Cursor::new(&bytes)).unwrap();
    let mut expected = String::new();
    pinned
        .by_name("project.json")
        .unwrap()
        .read_to_string(&mut expected)
        .unwrap();
    let DecodedArchive::Legacy { project_json, .. } =
        codec::decode(&mut Cursor::new(&bytes), ArchiveLimits::DEFAULT).unwrap()
    else {
        panic!("expected legacy dispatch")
    };
    assert_eq!(project_json, expected);
    let hidden = unicode_zip("project.json", "other.json", legacy);
    assert!(codec::decode(&mut Cursor::new(hidden), ArchiveLimits::DEFAULT).is_err());
    let (document, assets) = fixture(false);
    let native = crate::format::encode_envelope(
        &document,
        &assets,
        crate::format::PublicationId::from([7; 32]),
        ArchiveLimits::DEFAULT.format,
    )
    .unwrap();
    for (raw, effective) in [
        ("source.json", "project.json"),
        ("project.json", "../project.json"),
    ] {
        let bytes = unicode_zip(raw, effective, native.as_bytes());
        assert!(codec::decode(&mut Cursor::new(bytes), ArchiveLimits::DEFAULT).is_err());
    }
}

#[test]
fn full_zip64_overrides_must_agree_with_zip32_member_values() {
    let json = br#"{"file_type":"project","version":"1.0","song":{}}"#;
    let original = zip_entries(&[("project.json", json, CompressionMethod::Deflated)]);
    let directory = directory::read(&mut Cursor::new(&original), ArchiveLimits::DEFAULT).unwrap();
    let entry = directory.document("project.json").unwrap();
    let mut value = Vec::new();
    value.extend_from_slice(&entry.decoded.get().to_le_bytes());
    value.extend_from_slice(&entry.compressed.get().to_le_bytes());
    value.extend_from_slice(&0_u64.to_le_bytes());
    let valid = zip_with_extra("project.json", json, 1, &value);
    assert!(matches!(
        codec::decode(&mut Cursor::new(valid), ArchiveLimits::DEFAULT),
        Ok(DecodedArchive::Legacy { .. })
    ));
    for at in [0, 8, 16] {
        let mut changed = value.clone();
        changed[at] ^= 1;
        let invalid = zip_with_extra("project.json", json, 1, &changed);
        assert!(codec::decode(&mut Cursor::new(invalid), ArchiveLimits::DEFAULT).is_err());
    }
}

#[test]
fn misleading_footer_comments_and_semantic_extra_fields_refuse() {
    let json = br#"{"file_type":"project","version":"1.0","song":{}}"#;
    let mut bytes = zip_entries(&[("project.json", json, CompressionMethod::Deflated)]);
    let end = bytes.len();
    bytes[end - 2..].copy_from_slice(&23_u16.to_le_bytes());
    bytes.extend_from_slice(b"PK\x05\x06");
    bytes.extend_from_slice(&[0; 18]);
    bytes.push(0);
    assert_eq!(zip::ZipArchive::new(Cursor::new(&bytes)).unwrap().len(), 0);
    assert!(codec::decode(&mut Cursor::new(bytes), ArchiveLimits::DEFAULT).is_err());
    for (kind, value) in [
        (0x000a, vec![0; 31]),
        (0x5455, vec![1]),
        (0x6375, vec![1, 0, 0, 0, 0]),
        (0x9901, vec![0; 7]),
    ] {
        let bytes = zip_with_extra("project.json", json, kind, &value);
        if matches!(kind, 0x000a | 0x5455) {
            assert!(zip::ZipArchive::new(Cursor::new(&bytes)).is_err());
        }
        assert!(codec::decode(&mut Cursor::new(bytes), ArchiveLimits::DEFAULT).is_err());
    }
    let mut ntfs = vec![0; 32];
    ntfs[4..6].copy_from_slice(&1_u16.to_le_bytes());
    ntfs[6..8].copy_from_slice(&24_u16.to_le_bytes());
    for (kind, value) in [(0x000a, ntfs), (0x5455, vec![1, 0, 0, 0, 0])] {
        let bytes = zip_with_extra("project.json", json, kind, &value);
        let mut v1 = zip::ZipArchive::new(Cursor::new(&bytes)).unwrap();
        let mut selected = Vec::new();
        v1.by_name("project.json")
            .unwrap()
            .read_to_end(&mut selected)
            .unwrap();
        assert_eq!(selected, json);
        assert!(matches!(
            codec::decode(&mut Cursor::new(bytes), ArchiveLimits::DEFAULT),
            Ok(DecodedArchive::Legacy { .. })
        ));
    }
}

#[test]
fn refused_writer_leaves_staging_output_owned_by_its_caller() {
    let (document, assets) = fixture(false);
    let mut writer = Cursor::new(Vec::new());
    let mut limits = ArchiveLimits::DEFAULT;
    limits.input_bytes = ByteLength::new(1);
    assert!(matches!(
        codec::encode(
            &mut writer,
            &document,
            &assets,
            crate::format::PublicationId::from([7; 32]),
            limits
        ),
        Err(ArchiveError::InputLimit)
    ));
    assert!(!writer.get_ref().is_empty());
    writer.get_mut().clear();
    assert!(writer.get_ref().is_empty());
}

#[test]
fn aes_method_in_an_extra_v1_member_cannot_trigger_a_different_fallback_root() {
    let earlier_json = br#"{"file_type":"project","version":"1.0","song":{"name":"earlier"}}"#;
    let later_json = br#"{"file_type":"project","version":"1.0","song":{"name":"later"}}"#;
    let earlier = zip_entries(&[("project.json", earlier_json, CompressionMethod::Stored)]);
    let mut bytes = zip_entries(&[
        ("embedded.zip", &earlier, CompressionMethod::Stored),
        ("project.json", later_json, CompressionMethod::Stored),
        ("aes.bin", b"x", CompressionMethod::Stored),
    ]);
    let directory = directory::read(&mut Cursor::new(&bytes), ArchiveLimits::DEFAULT).unwrap();
    let entry = directory
        .entries
        .iter()
        .find(|entry| entry.name == b"aes.bin")
        .unwrap();
    let local = usize::try_from(entry.local.get()).unwrap();
    bytes[local + 8..local + 10].copy_from_slice(&99_u16.to_le_bytes());
    let central = bytes
        .windows(4)
        .enumerate()
        .find_map(|(at, magic)| {
            (magic == b"PK\x01\x02" && bytes.get(at + 46..at + 53) == Some(b"aes.bin"))
                .then_some(at)
        })
        .unwrap();
    bytes[central + 10..central + 12].copy_from_slice(&99_u16.to_le_bytes());
    let mut pinned = zip::ZipArchive::new(Cursor::new(&bytes)).unwrap();
    let mut selected = Vec::new();
    pinned
        .by_name("project.json")
        .unwrap()
        .read_to_end(&mut selected)
        .unwrap();
    assert_eq!(selected, earlier_json);
    assert!(matches!(
        codec::decode(&mut Cursor::new(bytes), ArchiveLimits::DEFAULT),
        Err(ArchiveError::Structure("unsupported AES member method"))
    ));
}

struct FailOnceWriter {
    output: Cursor<Vec<u8>>,
    failed: bool,
    writes_after_failure: usize,
}
impl Write for FailOnceWriter {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        if !self.failed {
            self.failed = true;
            return Err(io::Error::other("injected staging write failure"));
        }
        self.writes_after_failure += 1;
        self.output.write(bytes)
    }
    fn flush(&mut self) -> io::Result<()> {
        self.output.flush()
    }
}
impl Seek for FailOnceWriter {
    fn seek(&mut self, position: SeekFrom) -> io::Result<u64> {
        self.output.seek(position)
    }
}

#[test]
fn early_writer_failure_retains_output_even_when_drop_attempts_more_writes() {
    let (document, assets) = fixture(false);
    let mut writer = FailOnceWriter {
        output: Cursor::new(Vec::new()),
        failed: false,
        writes_after_failure: 0,
    };
    assert!(
        codec::encode(
            &mut writer,
            &document,
            &assets,
            crate::format::PublicationId::from([7; 32]),
            ArchiveLimits::DEFAULT
        )
        .is_err()
    );
    assert!(writer.failed);
    assert!(writer.writes_after_failure > 0);
    writer.output.get_mut().clear();
    assert!(writer.output.get_ref().is_empty());
}

#[test]
fn source_members_preserve_directory_order_and_refuse_corrupt_supporting_data() {
    let source = zip_entries(&[
        ("project.json", b"{}", CompressionMethod::Stored),
        ("sample.wav", b"data", CompressionMethod::Stored),
    ]);
    let footer = source.len() - 22;
    let central = usize::try_from(directory::u32_at(&source, footer + 16).unwrap()).unwrap();
    // Swap only the central records. Physical payload offsets remain unchanged.
    let mut reversed = source.clone();
    let first_len = 46
        + "project.json".len()
        + usize::from(directory::u16_at(&source, central + 30).unwrap())
        + usize::from(directory::u16_at(&source, central + 32).unwrap());
    reversed[central..footer].rotate_left(first_len);
    let mut entries =
        super::SourceArchiveMembers::open(Cursor::new(&reversed), ArchiveLimits::DEFAULT).unwrap();
    assert_eq!(entries.remaining().get(), 2);
    let sample = entries.next().unwrap().unwrap();
    assert_eq!(sample.name(), "sample.wav");
    assert_eq!(sample.payload(), b"data");
    assert_eq!(entries.next().unwrap().unwrap().name(), "project.json");
    assert!(entries.next().is_none());

    let offset = reversed
        .windows(4)
        .position(|bytes| bytes == b"data")
        .unwrap();
    reversed[offset] ^= 1;
    let mut entries =
        super::SourceArchiveMembers::open(Cursor::new(&reversed), ArchiveLimits::DEFAULT).unwrap();
    assert!(entries.next().unwrap().is_err());
    assert!(entries.next().is_none());
}

#[test]
fn source_member_legacy_name_requires_an_unambiguous_encoding() {
    let name = "räv.wav";
    for (has_unicode_override, mut bytes) in [
        (true, unicode_zip(name, name, b"wave")),
        (
            false,
            zip_entries(&[(name, b"wave", CompressionMethod::Stored)]),
        ),
    ] {
        let footer = bytes.len() - 22;
        let central = usize::try_from(directory::u32_at(&bytes, footer + 16).unwrap()).unwrap();
        for flags_at in [6, central + 8] {
            let flags = directory::u16_at(&bytes, flags_at).unwrap() & !0x0800;
            bytes[flags_at..flags_at + 2].copy_from_slice(&flags.to_le_bytes());
        }
        let mut members =
            super::SourceArchiveMembers::open(Cursor::new(&bytes), ArchiveLimits::DEFAULT).unwrap();
        let member = members.next().unwrap();
        if has_unicode_override {
            assert_eq!(member.unwrap().name(), name);
        } else {
            assert!(matches!(
                member,
                Err(ArchiveError::Structure(
                    "unsupported legacy ZIP name encoding"
                ))
            ));
        }
    }
}
