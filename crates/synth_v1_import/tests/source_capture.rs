//! In-memory original payload provenance; no archive or native publication claim.
use std::sync::Arc;
use synth_project_v2::{format::FormatReadLimits, json::CanonicalJsonDepth};
use synth_v1_import::conversion::source::*;
const PROJECT: &[u8] = b" {\"file_type\":\"project\",\"version\":\"1.1\"}\r\n";
fn limits() -> CaptureLimits {
    CaptureLimits {
        members: SourceMemberCount::new(20),
        names: SourceNameBytes::new(1024),
        payload: SourcePayloadBytes::new(4096),
        values: JsonValueCount::new(100),
        pointers: JsonPointerBytes::new(2048),
        depth: CanonicalJsonDepth::MAX,
        primary: FormatReadLimits::DEFAULT,
    }
}
fn name(text: &str) -> SourceMemberName {
    SourceMemberName::parse(text.into()).unwrap()
}
fn pointer(text: &str) -> JsonPointer {
    JsonPointer::parse(text.into()).unwrap()
}
fn builder(count: usize) -> SourceCaptureBuilder {
    SourceCaptureBuilder::bundle(SourceMemberCount::new(count), limits()).unwrap()
}
fn bundle(entries: &[(&str, &[u8])]) -> SourceCapture {
    let mut capture = builder(entries.len());
    for (key, bytes) in entries {
        capture.admit_member(&name(key), bytes).unwrap();
    }
    capture.finish().unwrap()
}
#[test]
fn json_leaf_inventory_preserves_empty_containers_escaped_paths_and_raw_numbers() {
    let primary = br#"{"file_type":"project","version":"1.1","odd/~":{"empty":[{},[],null,true,"{}",1e1000],"branch":{"leaf":0}},"x":{
    }}"#;
    let metadata = br#"{"samples": [  ], "zero": { }, "unknown": {"v": []}}"#;
    let capture = bundle(&[
        ("project.json", primary),
        ("metadata.json", metadata),
        ("opaque.json", br#"{"not":"indexed"}"#),
        ("empty/", b""),
    ]);
    let source = capture.member(&name("project")).unwrap();
    let paths: Vec<_> = source
        .json_leaf_locations()
        .map(JsonPointer::as_str)
        .collect();
    assert_eq!(
        paths,
        [
            "/file_type",
            "/odd~1~0/branch/leaf",
            "/odd~1~0/empty/0",
            "/odd~1~0/empty/1",
            "/odd~1~0/empty/2",
            "/odd~1~0/empty/3",
            "/odd~1~0/empty/4",
            "/odd~1~0/empty/5",
            "/version",
            "/x",
        ]
    );
    assert_eq!(source.value(&pointer("/odd~1~0/empty/5")), Some("1e1000"));
    assert_eq!(source.bytes(), primary);
    let metadata = capture.member(&name("metadata.json")).unwrap();
    assert_eq!(
        metadata
            .json_leaf_locations()
            .map(JsonPointer::as_str)
            .collect::<Vec<_>>(),
        ["/samples", "/unknown/v", "/zero"]
    );
    assert_eq!(
        capture
            .member(&name("opaque.json"))
            .unwrap()
            .json_leaf_locations()
            .count(),
        0
    );
    assert_eq!(
        capture
            .member(&name("empty/"))
            .unwrap()
            .json_leaf_locations()
            .count(),
        0
    );
    for root in [b"[]".as_slice(), b"{}", b"null", b"3", b"\"[]\""] {
        let capture = bundle(&[("project.json", PROJECT), ("metadata.json", root)]);
        assert_eq!(
            capture
                .member(&name("metadata.json"))
                .unwrap()
                .json_leaf_locations()
                .map(JsonPointer::as_str)
                .collect::<Vec<_>>(),
            [""]
        );
    }
}
#[test]
fn complete_inventory_retains_exact_bytes_original_ordinals_and_independent_digests() {
    let mut bytes = b"abc".to_vec();
    let mut capture = builder(4);
    capture
        .admit_member(&name("samples/+01.wav"), &bytes)
        .unwrap();
    capture
        .admit_member(&name("project.json"), PROJECT)
        .unwrap();
    capture.admit_member(&name("extra/"), b"").unwrap();
    capture
        .admit_member(&name("metadata.json"), "{\"å/~\": -0.0}".as_bytes())
        .unwrap();
    bytes.fill(0);
    let capture = capture.finish().unwrap();
    assert_eq!(capture.primary().text().as_bytes(), PROJECT);
    let blob = capture.member(&name("samples/+01.wav")).unwrap();
    assert_eq!(blob.bytes(), b"abc");
    assert_eq!(blob.ordinal().get(), 0);
    assert_eq!(
        blob.digest().hex(),
        "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
    );
    assert_eq!(capture.member(&name("project")).unwrap().ordinal().get(), 1);
    let directory = capture.member(&name("extra/")).unwrap();
    assert_eq!(directory.kind(), SourceMemberKind::Directory);
    assert_eq!(
        directory.digest().hex(),
        "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
    );
    assert_eq!(
        capture
            .member(&name("metadata.json"))
            .unwrap()
            .value(&pointer("/å~1~0")),
        Some("-0.0")
    );
    assert_eq!(
        capture
            .members()
            .map(|m| m.name().as_str())
            .collect::<Vec<_>>(),
        ["extra/", "metadata.json", "project", "samples/+01.wav"]
    );
    assert!(capture.is_bundle());
    assert!(!SourceCapture::plain(PROJECT, limits()).unwrap().is_bundle());
}
#[test]
fn unsafe_duplicate_reserved_and_nonempty_directory_inputs_refuse() {
    for bad in [
        "", "/", "/a", "a//b", "a//", ".", "../x", "a/./b", "a/../b", "a\\b", "a:b", "a\0b", "a\nb",
    ] {
        assert!(
            matches!(SourceMemberName::parse(bad.into()), Err(CaptureError::Name)),
            "{bad:?}"
        );
    }
    for (key, bytes, expected) in [
        ("project.json", PROJECT, "duplicate"),
        ("project", b"".as_slice(), "reserved"),
        ("a/", b"x".as_slice(), "directory"),
    ] {
        let mut capture = builder(2);
        capture
            .admit_member(&name("project.json"), PROJECT)
            .unwrap();
        let error = capture.admit_member(&name(key), bytes).unwrap_err();
        match expected {
            "directory" => assert!(matches!(error, CaptureError::Directory)),
            "duplicate" | "reserved" => assert!(matches!(error, CaptureError::Duplicate)),
            _ => panic!("unregistered error case"),
        }
        assert!(matches!(
            capture.admit_member(&name("other"), b""),
            Err(CaptureError::Failed)
        ));
        assert!(matches!(capture.finish(), Err(CaptureError::Failed)));
    }
    let capture = bundle(&[
        ("project.json", PROJECT),
        ("Project", b"opaque"),
        ("project/x", b"sidecar"),
    ]);
    assert_eq!(
        capture.member(&name("Project")).unwrap().kind(),
        SourceMemberKind::Blob
    );
}
#[test]
fn cumulative_payload_name_and_json_indexes_include_primary_and_poison_on_exhaustion() {
    let metadata = b"{\"x\":-0.0}";
    let mut exact = limits();
    exact.members = SourceMemberCount::new(2);
    exact.names =
        SourceNameBytes::new("project.json".len() + "project".len() + "metadata.json".len());
    exact.payload = SourcePayloadBytes::new(PROJECT.len() + metadata.len());
    exact.values = JsonValueCount::new(5);
    exact.pointers = JsonPointerBytes::new("/file_type".len() + "/version".len() + "/x".len());
    let mut good = SourceCaptureBuilder::bundle(SourceMemberCount::new(2), exact).unwrap();
    good.admit_member(&name("metadata.json"), metadata).unwrap();
    good.admit_member(&name("project.json"), PROJECT).unwrap();
    assert_eq!(good.finish().unwrap().members().count(), 2);
    for dimension in 0..4 {
        let mut low = exact;
        match dimension {
            0 => low.names = SourceNameBytes::new(exact.names.get() - 1),
            1 => low.payload = SourcePayloadBytes::new(exact.payload.get() - 1),
            2 => low.values = JsonValueCount::new(exact.values.get() - 1),
            _ => low.pointers = JsonPointerBytes::new(exact.pointers.get() - 1),
        }
        let mut capture = SourceCaptureBuilder::bundle(SourceMemberCount::new(2), low).unwrap();
        capture
            .admit_member(&name("project.json"), PROJECT)
            .unwrap();
        let error = capture
            .admit_member(&name("metadata.json"), metadata)
            .unwrap_err();
        if dimension < 2 {
            assert!(matches!(error, CaptureError::Budget));
        } else {
            assert!(matches!(error, CaptureError::Source(SourceError::Index)));
        }
        assert!(matches!(capture.finish(), Err(CaptureError::Failed)));
    }
    let mut low = limits();
    low.payload = SourcePayloadBytes::new(PROJECT.len() - 1);
    assert!(matches!(
        SourceCapture::plain(PROJECT, low),
        Err(CaptureError::Budget)
    ));
    low = limits();
    low.members = SourceMemberCount::new(1);
    assert!(matches!(
        SourceCaptureBuilder::bundle(SourceMemberCount::new(2), low),
        Err(CaptureError::Budget)
    ));
}
#[test]
fn supporting_json_is_layout_selected_and_never_silently_reclassified() {
    for bytes in [
        b"{".as_slice(),
        b"\xff",
        b"{\"x\":1,\"\\u0078\":2}",
        b"\xef\xbb\xbf{}",
    ] {
        let mut capture = builder(2);
        capture
            .admit_member(&name("project.json"), PROJECT)
            .unwrap();
        assert!(capture.admit_member(&name("metadata.json"), bytes).is_err());
        assert!(matches!(capture.finish(), Err(CaptureError::Failed)));
    }
    for bytes in [b"null".as_slice(), b"[]", b"{}"] {
        let capture = bundle(&[("project.json", PROJECT), ("metadata.json", bytes)]);
        assert_eq!(
            capture.member(&name("metadata.json")).unwrap().kind(),
            SourceMemberKind::Json
        );
    }
    let capture = bundle(&[("project.json", PROJECT), ("unknown.json", b"\xff")]);
    assert_eq!(
        capture.member(&name("unknown.json")).unwrap().kind(),
        SourceMemberKind::Blob
    );
    let mut low = limits();
    low.depth = CanonicalJsonDepth::try_from(1).unwrap();
    let mut capture = SourceCaptureBuilder::bundle(SourceMemberCount::new(2), low).unwrap();
    capture
        .admit_member(&name("project.json"), PROJECT)
        .unwrap();
    assert!(
        capture
            .admit_member(&name("metadata.json"), b"{\"x\":{}}")
            .is_err()
    );
    assert!(matches!(capture.finish(), Err(CaptureError::Failed)));
}
#[test]
fn issued_coordinates_preserve_capture_identity_and_only_justify_real_absence() {
    let capture = Arc::new(bundle(&[
        ("project.json", PROJECT),
        ("samples/+01.wav", b"abc"),
    ]));
    let other = Arc::new(bundle(&[
        ("project.json", PROJECT),
        ("samples/+01.wav", b"abc"),
    ]));
    let location = capture
        .coordinate(&name("project"), pointer("/version"))
        .unwrap();
    assert!(location.belongs_to(&capture));
    for debug in [
        format!("{capture:?}"),
        format!("{location:?}"),
        format!("{:?}", capture.member(&name("samples/+01.wav")).unwrap()),
    ] {
        assert!(!debug.contains("file_type"));
        assert!(!debug.contains("abc"));
        assert!(!debug.contains("97, 98, 99"));
    }
    assert!(!location.belongs_to(&other));
    assert_eq!(location.member().as_str(), "project");
    assert_eq!(location.pointer().as_str(), "/version");
    let missing_field = capture
        .coordinate(&name("project"), pointer("/missing_field"))
        .unwrap();
    assert_eq!(missing_field.pointer().as_str(), "/missing_field");
    let missing_metadata = capture
        .coordinate(&name("metadata.json"), JsonPointer::root())
        .unwrap();
    assert!(capture.member(missing_metadata.member()).is_none());
    let missing_wave = capture
        .coordinate(&name("samples/2.wav"), JsonPointer::root())
        .unwrap();
    assert!(capture.member(missing_wave.member()).is_none());
    for (key, path) in [
        ("samples/1.wav", ""),
        ("samples/02.wav", ""),
        ("unregistered", ""),
        ("metadata.json", "/x"),
        ("samples/+01.wav", "/x"),
        ("project", "/missing/child"),
    ] {
        assert!(
            matches!(
                capture.coordinate(&name(key), pointer(path)),
                Err(CaptureError::Coordinate)
            ),
            "{key}{path}"
        );
    }
    let plain = Arc::new(SourceCapture::plain(PROJECT, limits()).unwrap());
    assert!(
        plain
            .coordinate(&name("metadata.json"), JsonPointer::root())
            .is_err()
    );
    drop(capture);
    assert_eq!(
        location.capture().primary().value(location.pointer()),
        Some("\"1.1\"")
    );
}
#[test]
fn incomplete_or_aborted_inventory_never_becomes_a_completed_capture() {
    assert!(matches!(builder(1).finish(), Err(CaptureError::Incomplete)));
    let mut capture = builder(2);
    capture
        .admit_member(&name("project.json"), PROJECT)
        .unwrap();
    assert!(matches!(capture.finish(), Err(CaptureError::Incomplete)));
    let mut capture = builder(1);
    capture.admit_member(&name("other"), b"").unwrap();
    assert!(matches!(capture.finish(), Err(CaptureError::Incomplete)));
    let mut capture = builder(1);
    capture
        .admit_member(&name("project.json"), PROJECT)
        .unwrap();
    assert!(matches!(
        capture.admit_member(&name("other"), b""),
        Err(CaptureError::Budget)
    ));
    assert!(matches!(capture.finish(), Err(CaptureError::Failed)));
    let mut capture = builder(1);
    capture
        .admit_member(&name("project.json"), PROJECT)
        .unwrap();
    capture.abort();
    assert!(matches!(capture.finish(), Err(CaptureError::Failed)));
}
