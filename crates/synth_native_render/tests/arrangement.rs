use std::io::Cursor;
use synth_core_v2::DeviceSampleRate;
use synth_native_render::owned_patch::jobs::{arrangement_end, inspect_arrangement};
use synth_project_v2::{
    archive::{self, ArchiveLimits, DecodedArchive},
    authoring::revision::{OpenInstanceCount, OpenInstanceRegistry},
    format::SemanticProjectDigest,
};

#[test]
fn production_compiler_prepares_the_bundled_song_at_two_rates_and_reports_empty_arrangements() {
    let source =
        include_bytes!("../../../corpus/v2-reference/native-projects/subtractive-voice.ptz.zip");
    let DecodedArchive::Native {
        document, assets, ..
    } = archive::decode(&mut Cursor::new(source), ArchiveLimits::DEFAULT).unwrap()
    else {
        panic!("expected native project")
    };
    let digest = SemanticProjectDigest::of(&document).unwrap();
    let mut registry = OpenInstanceRegistry::new(OpenInstanceCount::new(2));
    let mut candidate = document.into_candidate();
    let song = registry
        .open(candidate.clone(), assets.clone())
        .unwrap()
        .snapshot();
    assert!(arrangement_end(&song).unwrap().as_u64() > 0);
    for rate in [DeviceSampleRate::CD_QUALITY, DeviceSampleRate::DVD_QUALITY] {
        inspect_arrangement(&song, rate).unwrap();
        assert_eq!(SemanticProjectDigest::of(song.document()).unwrap(), digest);
    }
    candidate.placements.clear();
    let empty = registry.open(candidate, assets).unwrap().snapshot();
    assert!(
        inspect_arrangement(&empty, DeviceSampleRate::DVD_QUALITY)
            .unwrap_err()
            .to_string()
            .contains("no placed patterns")
    );
}
