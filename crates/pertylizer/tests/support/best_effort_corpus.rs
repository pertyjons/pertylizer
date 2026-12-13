//! Exact bundled-input census; conversion completeness is a separate control.
use pertylizer::app_services::native_project::project_import_limits;
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, BTreeSet},
    io::Read,
    path::{Path, PathBuf},
    sync::Arc,
};
use synth_project_v2::{
    archive,
    assets::{CanonicalAsset, CanonicalAssets},
    format::{DecodedEnvelope, FormatReadLimits, SemanticProjectDigest, encode_envelope},
    identity::ProjectNamespace,
    json::CanonicalJsonDepth,
};
use synth_v1_import::conversion::{catalogue::Catalogue, project::*, source::*};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Inventory {
    format_version: u32,
    scope: String,
    roots: Vec<String>,
    projects: Vec<Project>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Project {
    path: String,
    container: Container,
    source_version: Version,
    sha256: String,
}
#[derive(Deserialize)]
#[serde(rename_all = "snake_case")]
enum Container {
    Json,
    Zip,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
enum Version {
    #[serde(rename = "1.0")]
    V1_0,
    #[serde(rename = "1.1")]
    V1_1,
}
fn discover(path: &Path, paths: &mut BTreeSet<PathBuf>) {
    for entry in std::fs::read_dir(path).unwrap() {
        let entry = entry.unwrap();
        let kind = entry.file_type().unwrap();
        if kind.is_dir() {
            discover(&entry.path(), paths);
        } else if kind.is_file() {
            let path = entry.path();
            let name = path.file_name().unwrap().to_str().unwrap();
            if name.ends_with(".ptz") || name.ends_with(".ptz.zip") {
                assert!(paths.insert(path));
            }
        } else {
            panic!("unexpected corpus entry: {:?}", entry.path());
        }
    }
}
#[test]
fn bundled_conversion_inventory_covers_both_roots_with_exact_container_version_and_bytes() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let inventory: Inventory = serde_json::from_str(include_str!(
        "../../../../plans/v2/inventories/project-conversion-corpus.json"
    ))
    .unwrap();
    assert_eq!(inventory.format_version, 1);
    assert!(!inventory.scope.is_empty());
    assert_eq!(
        inventory.roots,
        ["assets/examples/projects", "corpus/v2-reference/projects"]
    );
    let mut discovered = BTreeSet::new();
    for base in &inventory.roots {
        discover(&root.join(base), &mut discovered);
    }
    let mut listed = BTreeSet::new();
    let mut previous: Option<&str> = None;
    for project in &inventory.projects {
        assert!(previous.is_none_or(|p| p < project.path.as_str()));
        previous = Some(&project.path);
        let path = root.join(&project.path);
        assert!(listed.insert(path.clone()));
        let bytes = std::fs::read(path).unwrap();
        let digest = Sha256::digest(&bytes)
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect::<String>();
        assert_eq!(digest, project.sha256, "{}", project.path);
        let primary = match project.container {
            Container::Json => bytes,
            Container::Zip => {
                let mut archive = zip::ZipArchive::new(std::io::Cursor::new(bytes)).unwrap();
                let mut primary = Vec::new();
                archive
                    .by_name("project.json")
                    .unwrap()
                    .read_to_end(&mut primary)
                    .unwrap();
                primary
            }
        };
        let header: serde_json::Value = serde_json::from_slice(&primary).unwrap();
        assert_eq!(header["file_type"], "project");
        let version: Version = serde_json::from_value(header["version"].clone()).unwrap();
        assert_eq!(version, project.source_version, "{}", project.path);
    }
    assert_eq!(
        listed, discovered,
        "new or missing bundled project requires an explicit inventory update"
    );
}

fn capture_limits() -> CaptureLimits {
    CaptureLimits {
        members: SourceMemberCount::new(20),
        names: SourceNameBytes::new(4096),
        payload: SourcePayloadBytes::new(16 * 1024 * 1024),
        values: JsonValueCount::new(2_000_000),
        pointers: JsonPointerBytes::new(256 * 1024 * 1024),
        depth: CanonicalJsonDepth::MAX,
        primary: FormatReadLimits::DEFAULT,
    }
}

/// Trusted bundled bytes only. Production archive admission is a separate host.
fn capture_project(bytes: &[u8], container: &Container) -> SourceCapture {
    let limits = capture_limits();
    match container {
        Container::Json => SourceCapture::plain(bytes, limits).unwrap(),
        Container::Zip => {
            let mut archive = zip::ZipArchive::new(std::io::Cursor::new(bytes)).unwrap();
            let mut capture =
                SourceCaptureBuilder::bundle(SourceMemberCount::new(archive.len()), limits)
                    .unwrap();
            for index in 0..archive.len() {
                let mut member = archive.by_index(index).unwrap();
                let name = SourceMemberName::parse(member.name().into()).unwrap();
                let maximum = u64::try_from(limits.payload.get()).unwrap();
                assert!(member.size() <= maximum);
                let mut payload = Vec::new();
                // Read through EOF (and CRC verification), or one byte beyond
                // the trusted ceiling so a dishonest decoded size still fails.
                member
                    .by_ref()
                    .take(maximum + 1)
                    .read_to_end(&mut payload)
                    .unwrap();
                assert!(payload.len() <= limits.payload.get());
                capture.admit_member(&name, &payload).unwrap();
            }
            capture.finish().unwrap()
        }
    }
}

fn inventory() -> Inventory {
    serde_json::from_str(include_str!(
        "../../../../plans/v2/inventories/project-conversion-corpus.json"
    ))
    .unwrap()
}

fn native_fixture_path(root: &Path, project: &Project) -> PathBuf {
    let source = Path::new(&project.path);
    let filename = source.file_name().unwrap().to_str().unwrap();
    let name = filename.strip_suffix(".zip").unwrap_or(filename);
    root.join(source.parent().unwrap().parent().unwrap())
        .join("native-projects")
        .join(format!("{name}.zip"))
}

// Enumerate source leaves with serde_json independently of the importer's
// source index. A wrong original, member or path in the public report fails
// even when the candidate and the checked-in native bytes still agree.
fn assert_reported_source_values(
    reference: &SourceCapture,
    converted: &ValidatedProjectConversion,
) {
    use serde_json::Value;
    use synth_v1_import::conversion::report::ReportAction;

    fn leaves<'a>(
        value: &'a Value,
        path: JsonPointer,
        output: &mut BTreeMap<JsonPointer, &'a Value>,
    ) {
        match value {
            Value::Object(object) if !object.is_empty() => {
                for (key, child) in object {
                    leaves(child, path.member(key), output);
                }
            }
            Value::Array(array) if !array.is_empty() => {
                for (index, child) in array.iter().enumerate() {
                    leaves(child, path.member(&index.to_string()), output);
                }
            }
            leaf => {
                assert!(output.insert(path, leaf).is_none());
            }
        }
    }

    let primary = reference.primary_member_name();
    for member in reference
        .members()
        .filter(|member| member.kind() == SourceMemberKind::Json)
    {
        let value: Value = serde_json::from_slice(member.bytes()).unwrap();
        let mut missing = BTreeMap::new();
        leaves(&value, JsonPointer::root(), &mut missing);
        for row in converted.report().entries().filter(|row| {
            row.source_document().unwrap_or(primary.as_str()) == member.name().as_str()
        }) {
            assert_eq!(
                row.original(),
                member.value(row.path()),
                "{} {}",
                member.name().as_str(),
                row.path().as_str()
            );
            if matches!(row.action(), ReportAction::Unqualified { .. }) {
                continue;
            }
            if let Some(expected) = missing.get(row.path()) {
                let actual = row
                    .original()
                    .and_then(|raw| serde_json::from_str::<Value>(raw).ok());
                assert_eq!(
                    actual.as_ref(),
                    Some(*expected),
                    "{} {}",
                    member.name().as_str(),
                    row.path().as_str()
                );
                missing.remove(row.path());
            }
        }
        assert!(
            missing.is_empty(),
            "{}: missing source dispositions at {:?}",
            member.name().as_str(),
            missing.keys().take(8).collect::<Vec<_>>()
        );
    }
}

fn convert_fixture(
    root: &Path,
    project: &Project,
    catalogue: &Arc<Catalogue>,
) -> ValidatedProjectConversion {
    let bytes = std::fs::read(root.join(&project.path)).unwrap();
    assert_eq!(
        Sha256::digest(&bytes)
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect::<String>(),
        project.sha256,
        "{}",
        project.path
    );
    let reference = capture_project(&bytes, &project.container);
    let reserved = pertylizer::app_services::native_project::NativeRecoveryRoot::new(
        root.join("recovery-cache"),
    )
    .unwrap();
    let path =
        synth_project_v2::authoring::save::SavePath::try_from(root.join(&project.path)).unwrap();
    let capture = Arc::new(
        pertylizer::app_services::native_project::capture_v1_project(
            &path,
            &reserved,
            pertylizer::app_services::native_project::ImportFileLimits {
                capture: capture_limits(),
                zip_metadata: synth_project_v2::format::ByteLength::new(1024 * 1024),
                input_bytes: synth_project_v2::format::ByteLength::new(32 * 1024 * 1024),
            },
        )
        .unwrap(),
    );
    assert_eq!(capture.is_bundle(), reference.is_bundle());
    assert_eq!(capture.members().count(), reference.members().count());
    for expected in reference.members() {
        let member = capture.member(expected.name()).unwrap();
        assert_eq!(member.ordinal(), expected.ordinal());
        assert_eq!(member.bytes(), expected.bytes());
    }
    // Fixture identities remain stable when the inventory grows or is reordered.
    let path_digest = Sha256::digest(project.path.as_bytes());
    let namespace = ProjectNamespace::from_bytes(path_digest[..16].try_into().unwrap());
    let converted = prepare_project_conversion(
        Arc::clone(&capture),
        namespace,
        Arc::clone(catalogue),
        project_import_limits(),
    )
    .and_then(|prepared| prepared.validate())
    .unwrap_or_else(|error| panic!("{}: {error}", project.path));
    assert_reported_source_values(&reference, &converted);
    assert!(Arc::ptr_eq(converted.report().capture().unwrap(), &capture));
    converted
        .report()
        .verify_candidate(converted.document())
        .unwrap();
    converted
}

// A checked-in fixture is a reproducible snapshot. Product saves mint a
// fresh random publication in NativeFileBackend on each successful attempt.
fn encode_fixture(converted: &ValidatedProjectConversion) -> Vec<u8> {
    let digest = SemanticProjectDigest::of(converted.document()).unwrap();
    let mut hash = Sha256::new();
    hash.update(b"pertylizer native example fixture v3");
    hash.update(digest.bytes());
    let publication =
        synth_project_v2::format::PublicationId::from(<[u8; 32]>::from(hash.finalize()));
    let mut output = std::io::Cursor::new(Vec::new());
    archive::encode(
        &mut output,
        converted.document(),
        converted.assets(),
        publication,
        archive::ArchiveLimits::DEFAULT,
    )
    .unwrap();
    output.into_inner()
}

#[test]
#[ignore = "regenerates the bundled native project files"]
fn regenerate_native_project_fixtures() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let catalogue = Arc::new(Catalogue::builtin().unwrap());
    let inventory = inventory();
    let destinations: BTreeSet<_> = inventory
        .projects
        .iter()
        .map(|project| native_fixture_path(&root, project))
        .collect();
    assert_eq!(
        destinations.len(),
        inventory.projects.len(),
        "native fixture destinations must be unique before regeneration"
    );
    for project in &inventory.projects {
        let converted = convert_fixture(&root, project, &catalogue);
        let path = native_fixture_path(&root, project);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        let mut output = tempfile::NamedTempFile::new_in(path.parent().unwrap()).unwrap();
        std::io::Write::write_all(output.as_file_mut(), &encode_fixture(&converted)).unwrap();
        output.persist(path).unwrap();
    }
}

#[test]
fn every_inventory_project_converts_with_retained_report_and_exact_native_round_trip() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let inventory = inventory();
    assert_eq!(inventory.projects.len(), 28);
    let catalogue = Arc::new(Catalogue::builtin().unwrap());
    let mut converted_paths = BTreeSet::new();
    for project in &inventory.projects {
        let converted = convert_fixture(&root, project, &catalogue);
        let repeated = convert_fixture(&root, project, &catalogue);
        assert_eq!(
            Sha256::digest(converted.report().export_json().as_bytes()),
            Sha256::digest(repeated.report().export_json().as_bytes()),
            "report drift for {}",
            project.path
        );
        drop(repeated);
        let path = native_fixture_path(&root, project);
        assert_eq!(
            std::fs::read(&path).unwrap(),
            encode_fixture(&converted),
            "fixture drift: {}",
            path.display()
        );
        let mut file = std::fs::File::open(&path)
            .unwrap_or_else(|error| panic!("{}: {error}", path.display()));
        let archive::DecodedArchive::Native {
            document,
            assets: bundled_assets,
            ..
        } = archive::decode(&mut file, archive::ArchiveLimits::DEFAULT).unwrap()
        else {
            panic!("expected native archive at {}", path.display());
        };
        assert_eq!(&*document, converted.document(), "{}", project.path);
        assert_eq!(
            bundled_assets.iter().count(),
            converted.assets().iter().count()
        );
        for asset in converted.assets().iter() {
            assert_eq!(
                bundled_assets
                    .get(asset.id(), asset.encoding())
                    .unwrap()
                    .bytes(),
                asset.bytes()
            );
        }
        converted.report().verify_candidate(&document).unwrap();
        let encoded = encode_envelope(
            converted.document(),
            converted.assets(),
            synth_project_v2::format::PublicationId::from([7; 32]),
            FormatReadLimits::DEFAULT,
        )
        .unwrap();
        let decoded = DecodedEnvelope::decode(&encoded, FormatReadLimits::DEFAULT).unwrap();
        let mut assets = CanonicalAssets::default();
        for record in decoded.asset_records() {
            let original = converted
                .assets()
                .get(record.id(), record.encoding())
                .unwrap();
            let fresh = CanonicalAsset::from_claimed_bytes(
                record.id(),
                record.encoding(),
                original.bytes().to_vec().into_boxed_slice(),
            )
            .unwrap();
            assert_eq!(fresh.bytes(), original.bytes());
            if !fresh.bytes().is_empty() {
                assert_ne!(fresh.bytes().as_ptr(), original.bytes().as_ptr());
            }
            assert_eq!(assets.insert(fresh).unwrap(), record.id());
        }
        let restored = decoded.validate(&assets).unwrap();
        assert_eq!(&restored, converted.document(), "{}", project.path);
        assert_eq!(
            SemanticProjectDigest::of(&restored).unwrap(),
            SemanticProjectDigest::of(converted.document()).unwrap(),
            "{}",
            project.path
        );
        converted.report().verify_candidate(&restored).unwrap();
        assert_eq!(
            encode_envelope(
                &restored,
                &assets,
                synth_project_v2::format::PublicationId::from([7; 32]),
                FormatReadLimits::DEFAULT
            )
            .unwrap(),
            encoded
        );
        assert!(converted_paths.insert(&project.path));
        println!(
            "{}: assets={}, report_entries={}",
            project.path,
            assets.iter().count(),
            converted.report().entries().count()
        );
    }
    assert_eq!(converted_paths.len(), 28);
}

#[path = "../../../synth_project_v2/tests/support/native_sampler_map_runtime_protocol.rs"]
mod native_sampler_protocol;
use native_sampler_protocol as map_probe;

fn assert_programmatic_sampler_census() {
    let patches = pertylizer::patches::example_patches();
    let templates = pertylizer::group_templates::builtin_group_templates();
    assert_eq!(patches.len(), 68);
    assert_eq!(templates.len(), 12);
    let samplers: Vec<_> = patches
        .iter()
        .flat_map(|patch| {
            patch
                .modules
                .iter()
                .filter(|module| module.module_type == synth_core::ModuleType::Sampler)
                .map(|_| patch.name.as_str())
        })
        .chain(templates.iter().flat_map(|template| {
            template
                .modules
                .iter()
                .filter(|module| module.module_type == synth_core::ModuleType::Sampler)
                .map(|_| template.name.as_str())
        }))
        .collect();
    assert!(
        samplers.is_empty(),
        "new programmatic sampler needs an explicit resource inventory: {samplers:?}"
    );
}

fn assert_file_patch_sampler_census() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/examples/patches");
    let mut paths: Vec<_> = std::fs::read_dir(root)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| {
            path.extension()
                .is_some_and(|extension| extension == "json")
        })
        .collect();
    paths.sort();
    assert_eq!(
        paths
            .iter()
            .map(|path| path.file_name().unwrap().to_str().unwrap())
            .collect::<Vec<_>>(),
        [
            "hybrid_resonator.json",
            "moog_resonant_sweep.json",
            "robot-from-hell-audio-input.json",
            "spatial_orbit.json"
        ]
    );
    for path in paths {
        let patch: serde_json::Value =
            serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
        for module in patch["modules"].as_array().unwrap() {
            let kind: synth_core::ModuleType =
                serde_json::from_value(module["type"].clone()).unwrap();
            assert_ne!(
                kind,
                synth_core::ModuleType::Sampler,
                "new file-backed sampler needs an explicit resource inventory: {}",
                path.display()
            );
        }
    }
}

struct ExpectedSamplerProject {
    name: String,
    document: synth_project_v2::document::ProjectDocument,
    assets: CanonicalAssets,
}
fn native_sampler_probe_input() -> (map_probe::ProbeInput, Vec<ExpectedSamplerProject>) {
    bundled_conversion_inventory_covers_both_roots_with_exact_container_version_and_bytes();
    assert_programmatic_sampler_census();
    assert_file_patch_sampler_census();
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let inventory: Inventory = serde_json::from_str(include_str!(
        "../../../../plans/v2/inventories/project-conversion-corpus.json"
    ))
    .unwrap();
    let catalogue = Arc::new(Catalogue::builtin().unwrap());
    let mut cases = Vec::new();
    let mut expected = Vec::new();
    for (index, project) in inventory.projects.iter().enumerate() {
        let bytes = std::fs::read(root.join(&project.path)).unwrap();
        let actual_digest = Sha256::digest(&bytes)
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect::<String>();
        assert_eq!(actual_digest, project.sha256);
        let capture = Arc::new(capture_project(&bytes, &project.container));
        let mut namespace = [198; 16];
        namespace[..8].copy_from_slice(&u64::try_from(index).unwrap().to_le_bytes());
        let converted = prepare_project_conversion(
            capture,
            ProjectNamespace::from_bytes(namespace),
            Arc::clone(&catalogue),
            project_import_limits(),
        )
        .unwrap()
        .validate()
        .unwrap();
        cases.push(map_probe::ProbeCase {
            name: project.path.clone(),
            native_json: encode_envelope(
                converted.document(),
                converted.assets(),
                synth_project_v2::format::PublicationId::from([7; 32]),
                FormatReadLimits::DEFAULT,
            )
            .unwrap(),
            assets: converted
                .assets()
                .iter()
                .map(|asset| map_probe::AssetBytes {
                    id: asset.id(),
                    encoding: asset.encoding(),
                    bytes: asset.bytes().to_vec(),
                })
                .collect(),
        });
        expected.push(ExpectedSamplerProject {
            name: project.path.clone(),
            document: converted.document().clone(),
            assets: converted.assets().clone(),
        });
    }
    (
        map_probe::ProbeInput {
            format: map_probe::ProbeFormat::NativeSamplerMapsV2,
            cases,
        },
        expected,
    )
}

fn assert_native_map_result(
    actual: &map_probe::MapResult,
    expected: &synth_project_v2::sampling::SampleMap,
    project: &ExpectedSamplerProject,
    nodes: &[synth_project_v2::identity::NodeId],
) -> usize {
    assert_eq!(actual.map, expected.id());
    assert_eq!(
        actual.zones,
        expected
            .zones()
            .iter()
            .map(|zone| zone.id())
            .collect::<Vec<_>>()
    );
    assert_eq!(actual.sampler_nodes.as_slice(), nodes);
    assert_eq!(actual.hosts.len(), 2);
    let mut source_checks = 0;
    for (result, host) in actual.hosts.iter().zip([
        map_probe::ProbeHost::Mono44100,
        map_probe::ProbeHost::Mono48000,
    ]) {
        assert_eq!(result.host, host);
        match &result.outcome {
            map_probe::MapOutcome::ExcludedUnboundEmptyMap {} => {
                assert!(expected.zones().is_empty());
                assert!(nodes.is_empty());
            }
            map_probe::MapOutcome::ExcludedBoundEmptyMap {} => {
                assert!(expected.zones().is_empty());
                assert!(!nodes.is_empty());
            }
            map_probe::MapOutcome::Compiled {
                prepared_zones,
                prepared_samples,
                source_pcm,
            } => {
                assert_eq!(expected.zones().len(), 1);
                assert_eq!(*prepared_zones, expected.zones().len());
                assert_eq!(*prepared_samples, 1);
                let source = project
                    .document
                    .data()
                    .sampling
                    .samples()
                    .iter()
                    .find(|sample| sample.id() == expected.zones()[0].sample())
                    .unwrap();
                let shape = project
                    .assets
                    .get(
                        source.pcm(),
                        synth_project_v2::assets::AssetEncoding::PcmF32LeV1,
                    )
                    .unwrap()
                    .pcm_shape()
                    .unwrap();
                let (asset, rate, exact) = match source_pcm {
                    map_probe::SourcePcmCheck::Exact { asset, rate } => (asset, rate, true),
                    map_probe::SourcePcmCheck::Resampled { asset, rate } => (asset, rate, false),
                };
                assert_eq!(*asset, source.pcm());
                assert_eq!(*rate, shape.rate());
                assert_eq!(
                    exact,
                    host.rate().as_u32() == shape.rate().as_device_rate().as_u32()
                );
                source_checks += usize::from(exact);
            }
        }
    }
    source_checks
}
fn assert_sampler_probe_output(
    output: &map_probe::ProbeOutput,
    expected: &[ExpectedSamplerProject],
) {
    assert_eq!(output.format, map_probe::ProbeFormat::NativeSamplerMapsV2);
    assert_eq!(output.cases.len(), expected.len());
    let (mut maps, mut zones, mut empty, mut samples, mut checks, mut nodes) = (0, 0, 0, 0, 0, 0);
    let mut bound_empty = Vec::new();
    for (result, project) in output.cases.iter().zip(expected) {
        assert_eq!(result.name, project.name);
        assert_eq!(
            result.digest,
            SemanticProjectDigest::of(&project.document)
                .unwrap()
                .bytes()
        );
        let sampling = &project.document.data().sampling;
        let bindings = map_probe::sampler_bindings(&project.document);
        assert_eq!(result.maps.len(), sampling.maps().len());
        for (actual, expected) in result.maps.iter().zip(sampling.maps()) {
            let users = bindings.get(&expected.id()).map_or(&[][..], Vec::as_slice);
            checks += assert_native_map_result(actual, expected, project, users);
            nodes += users.len();
            maps += 1;
            zones += expected.zones().len();
            empty += usize::from(expected.zones().is_empty());
            if expected.zones().is_empty() && !users.is_empty() {
                bound_empty.push((project.name.as_str(), users.len()));
            }
        }
        samples += sampling.samples().len();
        println!(
            "{}: maps={}, zones={}, samples={}",
            project.name,
            sampling.maps().len(),
            sampling
                .maps()
                .iter()
                .map(|map| map.zones().len())
                .sum::<usize>(),
            sampling.samples().len()
        );
    }
    assert_eq!(
        (maps, zones, empty, samples, checks, nodes),
        (37, 9, 28, 9, 9, 10)
    );
    assert_eq!(
        bound_empty,
        [("assets/examples/projects/all-modules-reference.ptz", 1)]
    );
}

#[test]
fn every_bundled_native_sample_map_round_trips_and_compiles_at_both_rates() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let task = tempfile::Builder::new()
        .prefix("pertylizer-native-sampler-maps-")
        .tempdir()
        .unwrap();
    let input_path = task.path().join("input.json");
    let output_path = task.path().join("outcomes.json");
    let (input, expected) = native_sampler_probe_input();
    std::fs::write(&input_path, serde_json::to_vec(&input).unwrap()).unwrap();
    let parent_target = std::env::var_os("CARGO_TARGET_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| root.join("target"));
    let result = std::process::Command::new(env!("CARGO"))
        .args([
            "test",
            "--locked",
            "--offline",
            "-p",
            "synth_project_v2",
            "--test",
            "sampler_runtime_bridge",
            "native_sampler_probe::qualify_actual_bundled_native_sample_maps",
            "--",
            "--exact",
            "--ignored",
            "--nocapture",
        ])
        .env(
            "CARGO_TARGET_DIR",
            parent_target.join("native-sampler-map-qualification"),
        )
        .env("PERTYLIZER_NATIVE_SAMPLER_MAP_PROBE_INPUT", &input_path)
        .env("PERTYLIZER_NATIVE_SAMPLER_MAP_PROBE_OUTPUT", &output_path)
        .current_dir(root)
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "native sample-map probe failed:\n{}\n{}",
        String::from_utf8_lossy(&result.stdout),
        String::from_utf8_lossy(&result.stderr)
    );
    let output: map_probe::ProbeOutput =
        serde_json::from_slice(&std::fs::read(output_path).unwrap()).unwrap();
    assert_sampler_probe_output(&output, &expected);
    println!(
        "native_sampler_inventory_json={}",
        serde_json::to_string(&output).unwrap()
    );
}
