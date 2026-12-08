//! Raw project owner observations before omission or native identity allocation.
use std::sync::Arc;
use synth_core::InstrumentId;
use synth_project_v2::format::FormatReadLimits;
use synth_v1_import::{
    authoring::{
        copy::legacy_modules::library::instruments::{
            LegacyInstrumentCount,
            mixer::{
                LegacyReturnCount, LegacyReturnKey, LegacyTrackCount, LegacyTrackKey,
                song::{
                    LegacySectionCount, LegacySectionKey,
                    timeline::{LegacyPatternCount, LegacyPatternKey},
                },
            },
        },
        saved_mod_pool::{LegacyModGraphCount, LegacyModGraphKey},
        saved_note_pool::{LegacyNoteGraphKey, LegacyNotePoolGraphCount},
    },
    conversion::{project::*, source::*},
};
fn source(fields: &str) -> Arc<SourceDocument> {
    source_version(fields, "1.1")
}
fn source_version(fields: &str, version: &str) -> Arc<SourceDocument> {
    Arc::new(
        SourceDocument::decode(
            Arc::from(format!(
                r#"{{"file_type":"project","version":"{version}",{fields}}}"#
            )),
            SourceLimits {
                envelope: FormatReadLimits::DEFAULT,
                values: JsonValueCount::new(10_000),
                pointer_bytes: JsonPointerBytes::new(1_000_000),
            },
        )
        .unwrap(),
    )
}
fn limits() -> ProjectCensusLimits {
    ProjectCensusLimits {
        instruments: LegacyInstrumentCount::new(100),
        tracks: LegacyTrackCount::new(100),
        patterns: LegacyPatternCount::new(100),
        returns: LegacyReturnCount::new(100),
        sections: LegacySectionCount::new(100),
        note_graphs: LegacyNotePoolGraphCount::new(100),
        mod_graphs: LegacyModGraphCount::new(100),
        total: ProjectOwnerCount::new(700),
    }
}
fn pool(census: &ProjectOwnerCensus, kind: ProjectOwnerKind) -> &ProjectOwnerPool {
    census
        .pools()
        .find(|(actual, _)| *actual == kind)
        .unwrap()
        .1
}
#[test]
fn all_seven_identity_domains_keep_real_zero_and_full_source_widths() {
    let source = source(
        r#""instruments":[{"id":0},{"id":18446744073709551615}],"song":{"tracks":[{"id":0},{"id":65535}],"patterns":[{"id":0},{"id":4294967295}],"return_busses":[{"id":0},{"id":65535}],"sections":[{"id":0},{"id":4294967295}],"note_graphs":[{"id":0},{"id":4294967295}],"mod_graphs":[{"id":0},{"id":4294967295}]}"#,
    );
    let census = ProjectOwnerCensus::capture(source.clone(), limits()).unwrap();
    let cases = [
        (
            ProjectOwnerKey::Instrument(InstrumentId::FIRST),
            "/instruments/0",
        ),
        (
            ProjectOwnerKey::Instrument(InstrumentId::new(u64::MAX)),
            "/instruments/1",
        ),
        (
            ProjectOwnerKey::Track(LegacyTrackKey::new(0)),
            "/song/tracks/0",
        ),
        (
            ProjectOwnerKey::Track(LegacyTrackKey::new(u16::MAX)),
            "/song/tracks/1",
        ),
        (
            ProjectOwnerKey::Pattern(LegacyPatternKey::new(0)),
            "/song/patterns/0",
        ),
        (
            ProjectOwnerKey::Pattern(LegacyPatternKey::new(u32::MAX)),
            "/song/patterns/1",
        ),
        (
            ProjectOwnerKey::ReturnBus(LegacyReturnKey::new(0)),
            "/song/return_busses/0",
        ),
        (
            ProjectOwnerKey::ReturnBus(LegacyReturnKey::new(u16::MAX)),
            "/song/return_busses/1",
        ),
        (
            ProjectOwnerKey::Section(LegacySectionKey::new(0)),
            "/song/sections/0",
        ),
        (
            ProjectOwnerKey::Section(LegacySectionKey::new(u32::MAX)),
            "/song/sections/1",
        ),
        (
            ProjectOwnerKey::NoteGraph(LegacyNoteGraphKey::new(0)),
            "/song/note_graphs/0",
        ),
        (
            ProjectOwnerKey::NoteGraph(LegacyNoteGraphKey::new(u32::MAX)),
            "/song/note_graphs/1",
        ),
        (
            ProjectOwnerKey::ModGraph(LegacyModGraphKey::new(0)),
            "/song/mod_graphs/0",
        ),
        (
            ProjectOwnerKey::ModGraph(LegacyModGraphKey::new(u32::MAX)),
            "/song/mod_graphs/1",
        ),
    ];
    assert_eq!(census.pools().count(), 7);
    for (key, expected) in cases {
        let ProjectOwnerResolution::Unique(path) = census.resolve(&source, key).unwrap() else {
            panic!("{key:?}")
        };
        assert_eq!(path.as_str(), expected);
        let entry = pool(&census, key.kind())
            .entries()
            .iter()
            .find(|entry| entry.path() == path)
            .unwrap();
        assert_eq!(entry.disposition(), ProjectOwnerDisposition::Unique);
        assert_eq!(entry.key(), Some(key));
    }
}
#[test]
fn collisions_keep_all_declarations_before_filtering_and_never_choose_a_winner() {
    let source = source(
        r#""instruments":[{"id":0,"patch":null},{"id":2},{"id":0,"patch":{"unsupported":true}}],"song":{"tracks":[{"id":1},{"id":9},{"id":1}],"patterns":[{"id":1}]}"#,
    );
    let census = ProjectOwnerCensus::capture(source.clone(), limits()).unwrap();
    let instruments = pool(&census, ProjectOwnerKind::Instrument).entries();
    assert_eq!(instruments.len(), 3);
    assert_eq!(instruments[0].path().as_str(), "/instruments/0");
    assert_eq!(
        instruments[0].disposition(),
        ProjectOwnerDisposition::Ambiguous
    );
    assert_eq!(
        instruments[1].disposition(),
        ProjectOwnerDisposition::Unique
    );
    assert_eq!(
        instruments[2].disposition(),
        ProjectOwnerDisposition::Ambiguous
    );
    let ProjectOwnerResolution::Ambiguous(paths) = census
        .resolve(&source, ProjectOwnerKey::Instrument(InstrumentId::FIRST))
        .unwrap()
    else {
        panic!("collision")
    };
    assert_eq!(
        paths.iter().map(JsonPointer::as_str).collect::<Vec<_>>(),
        ["/instruments/0", "/instruments/2"]
    );
    assert!(matches!(
        census
            .resolve(&source, ProjectOwnerKey::Track(LegacyTrackKey::new(1)))
            .unwrap(),
        ProjectOwnerResolution::Ambiguous(_)
    ));
    assert!(matches!(
        census
            .resolve(&source, ProjectOwnerKey::Pattern(LegacyPatternKey::new(1)))
            .unwrap(),
        ProjectOwnerResolution::Unique(_)
    ));
    assert!(matches!(
        census
            .resolve(&source, ProjectOwnerKey::Instrument(InstrumentId::new(99)))
            .unwrap(),
        ProjectOwnerResolution::Undeclared
    ));
}
#[test]
fn malformed_owners_and_identity_leaves_have_distinct_source_dispositions() {
    let source = source(
        r#""instruments":[null,[],{}, {"id":null},{"id":true},{"id":"0"},{"id":1.0},{"id":1e0},{"id":-1},{"id":18446744073709551616},{"id":[]},{"id":{}},{"id":0}]"#,
    );
    let census = ProjectOwnerCensus::capture(source, limits()).unwrap();
    let entries = pool(&census, ProjectOwnerKind::Instrument).entries();
    assert_eq!(entries.len(), 13);
    assert_eq!(
        entries[0].disposition(),
        ProjectOwnerDisposition::InvalidOwner
    );
    assert_eq!(
        entries[1].disposition(),
        ProjectOwnerDisposition::MissingIdentity
    );
    assert_eq!(
        entries[2].disposition(),
        ProjectOwnerDisposition::MissingIdentity
    );
    for entry in &entries[3..12] {
        assert_eq!(
            entry.disposition(),
            ProjectOwnerDisposition::InvalidIdentity,
            "{:?}",
            entry.path()
        );
        assert!(entry.key().is_none());
    }
    assert_eq!(
        entries[12].key(),
        Some(ProjectOwnerKey::Instrument(InstrumentId::FIRST))
    );
    let source = source_version(
        r#""instruments":[],"song":{"tracks":[{"id":65536}],"patterns":[{"id":4294967296}],"return_busses":[{"id":65536}],"sections":[{"id":4294967296}],"note_graphs":[{"id":4294967296}],"mod_graphs":[{"id":4294967296}]}"#,
        "1.0",
    );
    let census = ProjectOwnerCensus::capture(source, limits()).unwrap();
    for (_, pool) in census
        .pools()
        .filter(|(kind, _)| *kind != ProjectOwnerKind::Instrument)
    {
        assert_eq!(
            pool.entries()[0].disposition(),
            ProjectOwnerDisposition::InvalidIdentity
        );
    }
}
#[test]
fn missing_invalid_and_unavailable_collections_never_fabricate_source_owners() {
    let census = ProjectOwnerCensus::capture(source(r#""extra":true"#), limits()).unwrap();
    assert_eq!(
        pool(&census, ProjectOwnerKind::Instrument).disposition(),
        ProjectPoolDisposition::MissingRequired
    );
    for (kind, pool) in census.pools() {
        if kind != ProjectOwnerKind::Instrument {
            assert_eq!(pool.disposition(), ProjectPoolDisposition::MissingParent);
        }
        assert!(pool.entries().is_empty());
    }
    for raw in ["null", "0", "\"song\""] {
        let census = ProjectOwnerCensus::capture(
            source(&format!(r#""instruments":null,"song":{raw}"#)),
            limits(),
        )
        .unwrap();
        assert_eq!(
            pool(&census, ProjectOwnerKind::Instrument).disposition(),
            ProjectPoolDisposition::Invalid
        );
        for (_, pool) in census
            .pools()
            .filter(|(kind, _)| *kind != ProjectOwnerKind::Instrument)
        {
            assert_eq!(pool.disposition(), ProjectPoolDisposition::InvalidParent);
            assert!(pool.entries().is_empty());
        }
    }
    let census = ProjectOwnerCensus::capture(
        source(r#""instruments":[],"song":{"tracks":{},"patterns":[],"sections":null}"#),
        limits(),
    )
    .unwrap();
    for (kind, expected) in [
        (ProjectOwnerKind::Track, ProjectPoolDisposition::Invalid),
        (ProjectOwnerKind::Pattern, ProjectPoolDisposition::Present),
        (ProjectOwnerKind::ReturnBus, ProjectPoolDisposition::Absent),
        (ProjectOwnerKind::Section, ProjectPoolDisposition::Invalid),
    ] {
        assert_eq!(pool(&census, kind).disposition(), expected);
    }
}
#[test]
fn pool_and_cumulative_limits_charge_collisions_and_malformed_rows_before_filtering() {
    let source = source(r#""instruments":[null,{"id":0}],"song":{"tracks":[{"id":0}]}"#);
    let mut cap = limits();
    cap.instruments = LegacyInstrumentCount::new(1);
    assert!(matches!(
        ProjectOwnerCensus::capture(source.clone(), cap),
        Err(ProjectCensusError::Limit(ProjectOwnerKind::Instrument))
    ));
    cap = limits();
    cap.total = ProjectOwnerCount::new(2);
    assert!(matches!(
        ProjectOwnerCensus::capture(source.clone(), cap),
        Err(ProjectCensusError::Limit(ProjectOwnerKind::Track))
    ));
    cap.total = ProjectOwnerCount::new(3);
    assert_eq!(
        ProjectOwnerCensus::capture(source, cap)
            .unwrap()
            .pools()
            .map(|(_, pool)| pool.entries().len())
            .sum::<usize>(),
        3
    );
    let mut cap = limits();
    cap.total = ProjectOwnerCount::new(1);
    assert!(matches!(
        ProjectOwnerCensus::capture(
            source_version(r#""instruments":[{"id":0},{"id":0}]"#, "1.1"),
            cap
        ),
        Err(ProjectCensusError::Limit(ProjectOwnerKind::Instrument))
    ));
    cap.total = ProjectOwnerCount::new(0);
    assert!(
        ProjectOwnerCensus::capture(
            source_version(r#""instruments":[],"song":{"tracks":[]}"#, "1.1"),
            cap
        )
        .is_ok()
    );
}
#[test]
fn lookups_refuse_foreign_equal_text_and_the_census_retains_its_source_lifetime() {
    let source = source(r#""instruments":[{"id":0}]"#);
    let weak = Arc::downgrade(&source);
    let foreign = source_version(r#""instruments":[{"id":0}]"#, "1.1");
    let census = ProjectOwnerCensus::capture(source.clone(), limits()).unwrap();
    assert!(matches!(
        census.resolve(&foreign, ProjectOwnerKey::Instrument(InstrumentId::FIRST)),
        Err(ProjectCensusError::SourceContext)
    ));
    drop(source);
    assert!(weak.upgrade().is_some());
    assert!(matches!(
        census
            .resolve(
                census.source(),
                ProjectOwnerKey::Instrument(InstrumentId::FIRST)
            )
            .unwrap(),
        ProjectOwnerResolution::Unique(_)
    ));
    drop(census);
    assert!(weak.upgrade().is_none());
}
#[test]
fn source_versions_and_decoded_identity_keys_preserve_original_lexemes() {
    for version in ["1.0", "1.1"] {
        let source = source_version(
            r#""instruments":[{"\u0069d":0,"name":"\u00e5","extra/key":1e1000}],"song":{"tracks":[]}"#,
            version,
        );
        let original = source.text().to_owned();
        let census = ProjectOwnerCensus::capture(source.clone(), limits()).unwrap();
        let ProjectOwnerResolution::Unique(path) = census
            .resolve(&source, ProjectOwnerKey::Instrument(InstrumentId::FIRST))
            .unwrap()
        else {
            panic!("escaped identity key")
        };
        assert_eq!(source.value(&path.member("extra/key")), Some("1e1000"));
        assert_eq!(source.value(&path.member("name")), Some(r#""\u00e5""#));
        assert_eq!(census.source().text(), original);
    }
}
#[test]
fn source_allocation_cursors_never_replace_declaration_identity_or_source_order() {
    for cursors in [
        r#""next_pattern_id":4294967295,"next_track_id":65535,"next_section_id":4294967295,"next_return_bus_id":65535,"next_note_graph_id":4294967295,"next_mod_graph_id":4294967295"#,
        r#""next_pattern_id":null,"next_track_id":-1,"next_section_id":"bad","next_return_bus_id":false,"next_note_graph_id":{},"next_mod_graph_id":[]"#,
    ] {
        let source = source(&format!(
            r#""instruments":[{{"id":8}},{{"id":0}}],"song":{{"patterns":[{{"id":12,"next_note_id":18446744073709551615}}],{cursors}}}"#
        ));
        let census = ProjectOwnerCensus::capture(source.clone(), limits()).unwrap();
        assert_eq!(
            pool(&census, ProjectOwnerKind::Instrument).entries()[0].key(),
            Some(ProjectOwnerKey::Instrument(InstrumentId::new(8)))
        );
        let ProjectOwnerResolution::Unique(path) = census
            .resolve(&source, ProjectOwnerKey::Pattern(LegacyPatternKey::new(12)))
            .unwrap()
        else {
            panic!("pattern identity")
        };
        assert_eq!(
            source.value(&path.member("next_note_id")),
            Some("18446744073709551615")
        );
        assert!(
            source
                .value(&JsonPointer::root().member("song").member("next_pattern_id"))
                .is_some()
        );
    }
}

#[test]
fn positional_song_and_owner_records_keep_real_paths_and_mixed_collisions() {
    use serde_json::json;
    let mut song = vec![serde_json::Value::Null; 22];
    for slot in [3, 5, 8, 15, 17, 19] {
        song[slot] = json!([[1], {"id":1}, [2]]);
    }
    let source = source(&format!(
        r#""instruments":[[1],{{"id":1}},[2]],"song":{}"#,
        serde_json::to_string(&song).unwrap()
    ));
    let mut cap = limits();
    cap.instruments = LegacyInstrumentCount::new(3);
    cap.tracks = LegacyTrackCount::new(3);
    cap.patterns = LegacyPatternCount::new(3);
    cap.returns = LegacyReturnCount::new(3);
    cap.sections = LegacySectionCount::new(3);
    cap.note_graphs = LegacyNotePoolGraphCount::new(3);
    cap.mod_graphs = LegacyModGraphCount::new(3);
    cap.total = ProjectOwnerCount::new(21);
    let census = ProjectOwnerCensus::capture(source.clone(), cap).unwrap();
    for (kind, expected) in [
        (ProjectOwnerKind::Instrument, "/instruments"),
        (ProjectOwnerKind::Track, "/song/5"),
        (ProjectOwnerKind::Pattern, "/song/3"),
        (ProjectOwnerKind::ReturnBus, "/song/15"),
        (ProjectOwnerKind::Section, "/song/8"),
        (ProjectOwnerKind::NoteGraph, "/song/17"),
        (ProjectOwnerKind::ModGraph, "/song/19"),
    ] {
        let pool = pool(&census, kind);
        assert_eq!(pool.path().as_str(), expected);
        assert_eq!(pool.disposition(), ProjectPoolDisposition::Present);
        assert_eq!(pool.entries().len(), 3);
        for (index, entry) in pool.entries().iter().enumerate() {
            assert_eq!(
                entry.disposition(),
                if index == 2 {
                    ProjectOwnerDisposition::Unique
                } else {
                    ProjectOwnerDisposition::Ambiguous
                }
            );
            let leaf = entry.identity_path().unwrap();
            assert_eq!(
                leaf.as_str(),
                format!("{expected}/{index}/{}", if index == 1 { "id" } else { "0" })
            );
            assert_eq!(source.value(leaf), Some(if index == 2 { "2" } else { "1" }));
        }
        let ProjectOwnerResolution::Ambiguous(paths) = census
            .resolve(&source, pool.entries()[0].key().unwrap())
            .unwrap()
        else {
            panic!("mixed representation collision")
        };
        assert_eq!(paths.len(), 2);
    }
    cap.mod_graphs = LegacyModGraphCount::new(2);
    assert!(matches!(
        ProjectOwnerCensus::capture(source, cap),
        Err(ProjectCensusError::Limit(ProjectOwnerKind::ModGraph))
    ));
    let empty = ProjectOwnerCensus::capture(
        source_version(r#""instruments":[[]],"song":[]"#, "1.1"),
        limits(),
    )
    .unwrap();
    assert_eq!(
        pool(&empty, ProjectOwnerKind::Instrument).entries()[0].disposition(),
        ProjectOwnerDisposition::MissingIdentity
    );
    assert_eq!(
        pool(&empty, ProjectOwnerKind::Track).disposition(),
        ProjectPoolDisposition::MissingRequired
    );
}

#[test]
fn unreadable_pools_are_distinct_from_undeclared_keys_and_optional_absence() {
    for (fields, key, expected) in [
        (
            r#""song":{}"#,
            ProjectOwnerKey::Instrument(InstrumentId::FIRST),
            ProjectPoolDisposition::MissingRequired,
        ),
        (
            r#""song":{}"#,
            ProjectOwnerKey::Track(LegacyTrackKey::new(0)),
            ProjectPoolDisposition::MissingRequired,
        ),
        (
            r#""song":[]"#,
            ProjectOwnerKey::Pattern(LegacyPatternKey::new(0)),
            ProjectPoolDisposition::MissingRequired,
        ),
        (
            r#""instruments":null"#,
            ProjectOwnerKey::Instrument(InstrumentId::FIRST),
            ProjectPoolDisposition::Invalid,
        ),
        (
            r#""instruments":[]"#,
            ProjectOwnerKey::Track(LegacyTrackKey::new(0)),
            ProjectPoolDisposition::MissingParent,
        ),
        (
            r#""song":null"#,
            ProjectOwnerKey::Pattern(LegacyPatternKey::new(0)),
            ProjectPoolDisposition::InvalidParent,
        ),
        (
            r#""song":{"note_graphs":null}"#,
            ProjectOwnerKey::NoteGraph(LegacyNoteGraphKey::new(0)),
            ProjectPoolDisposition::Invalid,
        ),
        (
            r#""song":{"mod_graphs":{}}"#,
            ProjectOwnerKey::ModGraph(LegacyModGraphKey::new(0)),
            ProjectPoolDisposition::Invalid,
        ),
    ] {
        let source = source(fields);
        let census = ProjectOwnerCensus::capture(source.clone(), limits()).unwrap();
        let ProjectOwnerResolution::UnavailablePool(pool) = census.resolve(&source, key).unwrap()
        else {
            panic!("unreadable pool")
        };
        assert_eq!(pool.disposition(), expected);
        assert!(pool.entries().is_empty());
    }
    let keys = [
        ProjectOwnerKey::Section(LegacySectionKey::new(0)),
        ProjectOwnerKey::ReturnBus(LegacyReturnKey::new(0)),
        ProjectOwnerKey::NoteGraph(LegacyNoteGraphKey::new(0)),
        ProjectOwnerKey::ModGraph(LegacyModGraphKey::new(0)),
    ];
    for fields in [r#""song":{}"#, r#""song":[]"#] {
        let source = source(fields);
        let census = ProjectOwnerCensus::capture(source.clone(), limits()).unwrap();
        for key in keys {
            assert_eq!(
                pool(&census, key.kind()).disposition(),
                ProjectPoolDisposition::Absent
            );
            assert!(matches!(
                census.resolve(&source, key).unwrap(),
                ProjectOwnerResolution::AbsentPool(_)
            ));
        }
    }
    let source =
        source(r#""song":{"sections":[],"return_busses":[],"note_graphs":[],"mod_graphs":[]}"#);
    let census = ProjectOwnerCensus::capture(source.clone(), limits()).unwrap();
    for key in keys {
        assert_eq!(
            pool(&census, key.kind()).disposition(),
            ProjectPoolDisposition::Present
        );
        assert!(matches!(
            census.resolve(&source, key).unwrap(),
            ProjectOwnerResolution::Undeclared
        ));
    }
}
