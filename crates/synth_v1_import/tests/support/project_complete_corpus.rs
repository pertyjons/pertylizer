//! Actual bundled plain JSON inputs. ZIP qualification belongs to container I/O.
use super::*;

#[test]
fn bundled_plain_projects_convert_and_round_trip_with_verified_mandatory_reports() {
    let directory =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/examples/projects");
    let mut paths: Vec<_> = std::fs::read_dir(directory)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| path.extension().is_some_and(|extension| extension == "ptz"))
        .collect();
    paths.sort();
    assert_eq!(
        paths.len(),
        17,
        "update the explicit bundled plain-project inventory"
    );
    for path in paths {
        let bytes = std::fs::read(&path).unwrap();
        let capture = Arc::new(
            SourceCapture::plain(
                &bytes,
                CaptureLimits {
                    members: SourceMemberCount::new(1),
                    names: SourceNameBytes::new(100),
                    payload: SourcePayloadBytes::new(16_000_000),
                    values: JsonValueCount::new(2_000_000),
                    pointers: JsonPointerBytes::new(256_000_000),
                    depth: CanonicalJsonDepth::MAX,
                    primary: FormatReadLimits::DEFAULT,
                },
            )
            .unwrap(),
        );
        let mut bounds = complete_conversion::limits();
        bounds.census.patterns = LegacyPatternCount::new(10_000);
        bounds.census.total = ProjectOwnerCount::new(20_000);
        bounds.note_owners.notes = LegacyNoteCount::new(100_000);
        bounds.note_owners.notes_per_pattern = LegacyNoteCount::new(10_000);
        bounds.instruments.graph.connections = LegacyConnectionCount::new(10_000);
        bounds.arrangement.placements = LegacyArrangementCount::new(100_000);
        bounds.automation.arrangement.placements = LegacyArrangementCount::new(100_000);
        bounds.automation.placements = ProjectAutomationDerivedCount::new(100_000);
        bounds.patterns.automation.points = SourceAutomationPointCount::new(100_000);
        bounds.patterns.automation.points_per_lane = SourceAutomationPointCount::new(100_000);
        bounds.patterns.automation.lanes = SourceAutomationLaneCount::new(10_000);
        bounds.automation.clips = ProjectAutomationDerivedCount::new(10_000);
        bounds.automation.tracks = ProjectAutomationDerivedCount::new(10_000);
        bounds.report = ReportLimits {
            entries: ReportEntries::new(1_000_000),
            encoded_bytes: ReportBytes::new(256_000_000),
            native_capture_bytes: ReportBytes::new(64_000_000),
            native_index_values: JsonValueCount::new(2_000_000),
            native_index_pointer_bytes: JsonPointerBytes::new(256_000_000),
        };
        let converted = prepare_project_conversion(
            capture,
            ProjectNamespace::from_bytes([93; 16]),
            Arc::new(Catalogue::builtin().unwrap()),
            bounds,
        )
        .unwrap_or_else(|error| panic!("{}: {error}", path.display()))
        .validate()
        .unwrap_or_else(|error| panic!("{}: {error}", path.display()));
        let encoded = serde_json::to_vec(converted.document().data()).unwrap();
        let candidate: synth_project_v2::document::ProjectCandidate =
            serde_json::from_slice(&encoded).unwrap();
        let restored = candidate.validate(converted.assets()).unwrap();
        if let Err(error) = converted.report().verify_candidate(&restored) {
            let before = serde_json::to_value(converted.document().data()).unwrap();
            let after = serde_json::to_value(restored.data()).unwrap();
            panic!(
                "{}: {error}; first change: {:?}",
                path.display(),
                first_change(&before, &after, String::new())
            );
        }
        println!(
            "{}: instruments={}, patterns={}, report_entries={}",
            path.file_name().unwrap().to_string_lossy(),
            restored.data().instruments.len(),
            restored.data().patterns.len(),
            converted.report().entries().count()
        );
    }
}
fn first_change(
    before: &serde_json::Value,
    after: &serde_json::Value,
    path: String,
) -> Option<String> {
    use serde_json::Value;
    match (before, after) {
        (Value::Object(left), Value::Object(right)) if left.keys().eq(right.keys()) => left
            .iter()
            .find_map(|(key, value)| first_change(value, &right[key], format!("{path}/{key}"))),
        (Value::Array(left), Value::Array(right)) if left.len() == right.len() => left
            .iter()
            .zip(right)
            .enumerate()
            .find_map(|(index, (left, right))| {
                first_change(left, right, format!("{path}/{index}"))
            }),
        _ if before == after => None,
        _ => Some(format!("{path}: {before} -> {after}")),
    }
}
