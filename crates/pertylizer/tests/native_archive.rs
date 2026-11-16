//! Application-side consumer of the production archive codec.
use std::io::Cursor;
use synth_project_v2::archive::{ArchiveLimits, DecodedArchive, decode};

#[test]
fn legacy_dispatch_uses_production_codec() {
    let source = br#"{"file_type":"project","version":"1.0","song":{}}"#;
    assert!(matches!(
        decode(&mut Cursor::new(source), ArchiveLimits::DEFAULT).unwrap(),
        DecodedArchive::Legacy { .. }
    ));
}
