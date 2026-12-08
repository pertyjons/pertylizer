//! Complete source tracks and derived automation retain separate owner roles.
#[path = "support/project_mixer_fixture.rs"]
mod fixture;
#[path = "support/project_instrument_fixture.rs"]
mod native_instrument;
use fixture::Fixture;
use serde_json::{Value, json};
use synth_core::InstrumentId as LegacyInstrumentId;
use synth_project_v2::document::{AutomationTrack, ProjectDocument, Track};
use synth_v1_import::conversion::{catalogue::Catalogue, project::*, report::*, source::*};
fn track(id: u16, volume: f32) -> Value {
    json!({"id":id,"name":format!("Track {id}"),"mode":"Polyphonic","volume":volume,"pan":0.0,"mute":false,"color":{"r":100,"g":100,"b":255},"instrument":0})
}
fn input(tracks: Value, instruments: bool) -> Value {
    json!({"file_type":"project","version":"1.1","instruments":if instruments{json!([{"id":0}])}else{json!([])},"song":{"tracks":tracks,"patterns":[],"return_busses":[{"id":7}]}})
}
fn with_note_reservations(data: Value, tracks: &[u16], returns: &[u16]) -> Fixture {
    use synth_v1_import::authoring::copy::legacy_modules::library::instruments::mixer::song::timeline::LegacyNoteCount;
    let mut f = Fixture::new(data, tracks, returns);
    let (owners, allocation) = reserve_project_note_owners(
        f.owners,
        f.allocation,
        &f.authority,
        ProjectNoteOwnerLimits {
            fields: SourceRecordFieldCount::new(100),
            notes: LegacyNoteCount::new(100),
            notes_per_pattern: LegacyNoteCount::new(100),
        },
    )
    .unwrap();
    f.owners = owners;
    f.allocation = allocation;
    f
}
fn install_instrument(f: &mut Fixture) {
    let ReservedOwnerResolution::Reserved(ReservedProjectOwner::Instrument(owner)) = f
        .owners
        .resolve(
            f.capture.primary(),
            &f.allocation,
            &f.authority,
            ProjectOwnerKey::Instrument(LegacyInstrumentId::new(0)),
        )
        .unwrap()
    else {
        panic!("instrument")
    };
    let metadata=serde_json::from_value(json!({"name":"Patch","version":"1","description":null,"notes":null,"author":null,"color":null,"tags":[]})).unwrap();
    f.candidate
        .instruments
        .push(native_instrument::instrument(*owner, &metadata));
}
fn prepare(f: &Fixture) -> Result<PreparedTrackSet, TrackSetError> {
    prepare_project_tracks(
        &f.owners,
        &f.allocation,
        &f.authority,
        &f.candidate.instruments,
        SourceRecordFieldCount::new(100),
    )
}
fn budget() -> ReportLimits {
    ReportLimits {
        entries: ReportEntries::new(1000),
        encoded_bytes: ReportBytes::new(2_000_000),
        native_capture_bytes: ReportBytes::new(5_000_000),
        native_index_values: JsonValueCount::new(100_000),
        native_index_pointer_bytes: JsonPointerBytes::new(5_000_000),
    }
}
fn emit(
    f: &Fixture,
    native: &ProjectDocument,
    trace: TrackSetTrace,
) -> Result<ConversionReport, ReportError> {
    let catalogue = Catalogue::builtin().unwrap();
    let mut builder =
        ReportBuilder::new_v4(f.capture.clone(), native, &catalogue, budget()).unwrap();
    match trace.emit_report(&mut builder) {
        Ok(()) => builder.finish(),
        Err(error) => {
            assert!(builder.finish().is_err());
            Err(error)
        }
    }
}
#[test]
fn shared_instance_tracks_keep_independent_mix_and_authored_source_order() {
    let mut f = with_note_reservations(
        input(json!([track(5, 0.75), track(2, 0.25)]), true),
        &[],
        &[7],
    );
    assert_eq!(f.candidate.returns[0].id, f.bus(7));
    install_instrument(&mut f);
    let before = f.candidate.instruments.clone();
    let PreparedTrackSet { tracks, trace } = prepare(&f).unwrap();
    assert_eq!(tracks.len(), 2);
    for track in &tracks {
        let Track::Instrument(track) = track else {
            panic!("source kind")
        };
        assert_eq!(track.instrument, Some(before[0].id));
        assert!(track.sends.is_empty() && track.automation.is_empty());
    }
    assert_eq!(f.candidate.instruments, before);
    f.candidate.tracks = tracks;
    let native = f.native();
    let report = emit(&f, &native, trace).unwrap();
    for (source, destination, value) in [
        (
            "/song/tracks/0/volume",
            "/tracks/0/instrument/mix/volume",
            "0.75",
        ),
        (
            "/song/tracks/1/volume",
            "/tracks/1/instrument/mix/volume",
            "0.25",
        ),
    ] {
        assert!(report.entries().any(|entry|entry.path().as_str()==source && matches!(entry.action(),ReportAction::Exact{destination:ReportDestination::SnapshotField{field}} if field.as_str()==destination) && entry.native_json()==Some(value)));
    }
}
#[test]
fn invalid_modes_and_all_colliding_owners_are_omitted_without_dropping_valid_tracks() {
    let mut bad = track(9, 0.5);
    bad["mode"] = json!("Mono");
    let mut f = with_note_reservations(
        input(
            json!([bad, track(7, 0.75), track(7, 0.25), 125, track(2, 0.5)]),
            false,
        ),
        &[],
        &[],
    );
    let PreparedTrackSet { tracks, trace } = prepare(&f).unwrap();
    assert_eq!(tracks.len(), 1);
    let Track::Instrument(valid) = &tracks[0] else {
        panic!("kind")
    };
    assert_eq!(valid.instrument, None);
    f.candidate.tracks = tracks;
    let native = f.native();
    let report = emit(&f, &native, trace).unwrap();
    for (index, reason) in [
        (0, Omission::InvalidTopology),
        (1, Omission::InvalidIdentity),
        (2, Omission::InvalidIdentity),
        (3, Omission::InvalidTopology),
    ] {
        let path = format!("/song/tracks/{index}");
        let rows: Vec<_> = report
            .entries()
            .filter(|entry| {
                entry.path().as_str() == path
                    || entry.path().as_str().starts_with(&format!("{path}/"))
            })
            .collect();
        assert_eq!(rows.len(), 1);
        assert!(
            matches!(rows[0].action(),ReportAction::Omitted{reason:actual} if std::mem::discriminant(actual)==std::mem::discriminant(&reason))
        );
    }
}
#[test]
fn empty_pool_checks_allocation_and_roles_and_repairs_unavailable_required_input() {
    let f = with_note_reservations(input(json!([]), false), &[], &[]);
    let foreign = f.authority.begin();
    assert!(matches!(
        prepare_project_tracks(
            &f.owners,
            &foreign,
            &f.authority,
            &[],
            SourceRecordFieldCount::new(100)
        ),
        Err(TrackSetError::Reservation(
            ProjectReservationError::BatchContext
        ))
    ));
    let mut f = with_note_reservations(input(json!([]), true), &[], &[]);
    install_instrument(&mut f);
    f.candidate.instruments[0].channel.id = f.allocation.allocate().unwrap();
    assert!(matches!(
        prepare(&f),
        Err(TrackSetError::Controls(ProjectTrackControlsError::Context))
    ));
    for tracks in [None, Some(Value::Null)] {
        let mut data = input(json!([]), false);
        data["song"].as_object_mut().unwrap().remove("tracks");
        if let Some(tracks) = tracks {
            data["song"]["tracks"] = tracks;
        }
        let mut f = with_note_reservations(data, &[], &[]);
        let PreparedTrackSet { tracks, trace } = prepare(&f).unwrap();
        assert!(tracks.is_empty());
        f.candidate.tracks = tracks;
        let native = f.native();
        let report = emit(&f, &native, trace).unwrap();
        let rows: Vec<_> = report.entries().collect();
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].path().as_str(), "/song/tracks");
        assert_eq!(rows[0].native_json(), Some("[]"));
        assert!(
            matches!(rows[0].action(),ReportAction::Normalized{reason:Normalization::NativeDefault,destination:ReportDestination::SnapshotField{field},..}if field.as_str()=="/tracks")
        );
    }
}
#[test]
fn derived_automation_can_precede_source_tracks_but_cannot_reuse_an_omitted_reservation() {
    for reuse in [false, true] {
        let mut bad = track(9, 0.5);
        bad["mode"] = json!("Mono");
        let mut f = with_note_reservations(input(json!([track(2, 0.75), bad]), false), &[], &[]);
        let PreparedTrackSet { tracks, trace } = prepare(&f).unwrap();
        f.candidate.tracks = tracks;
        let id = if reuse {
            let ReservedOwnerResolution::Reserved(ReservedProjectOwner::Track(id))=f.owners.resolve(f.capture.primary(),&f.allocation,&f.authority,ProjectOwnerKey::Track(synth_v1_import::authoring::copy::legacy_modules::library::instruments::mixer::LegacyTrackKey::new(9))).unwrap()else{panic!("source track")};
            *id
        } else {
            f.allocation.allocate().unwrap()
        };
        let metadata = match &f.candidate.tracks[0] {
            Track::Instrument(track) => track.metadata.clone(),
            Track::Automation(_) => panic!("kind"),
        };
        f.candidate.tracks.insert(
            0,
            Track::Automation(AutomationTrack {
                id,
                metadata,
                enabled: true,
                target: None,
                automation: Vec::new(),
            }),
        );
        let native = f.native();
        let report = emit(&f, &native, trace);
        if reuse {
            assert!(report.is_err());
        } else {
            assert!(report.unwrap().entries().any(|entry|entry.path().as_str()=="/song/tracks/0/volume" && matches!(entry.action(),ReportAction::Exact{destination:ReportDestination::SnapshotField{field}} if field.as_str()=="/tracks/1/instrument/mix/volume")));
        }
    }
}

#[test]
fn reordering_the_source_track_subsequence_poison_reports_even_when_roles_and_values_match() {
    let mut f = with_note_reservations(
        input(json!([track(5, 0.75), track(2, 0.25)]), false),
        &[],
        &[],
    );
    let PreparedTrackSet { tracks, trace } = prepare(&f).unwrap();
    f.candidate.tracks = tracks;
    f.candidate.tracks.reverse();
    let native = f.native();
    assert!(emit(&f, &native, trace).is_err());
}

#[test]
fn automation_cannot_reuse_any_omitted_owner_ordinal_across_all_reserved_kinds() {
    use synth_v1_import::authoring::copy::legacy_modules::library::instruments::mixer::song::timeline::{LegacyLocalNoteKey, LegacyPatternKey, LegacyScopedNoteKey};
    use synth_project_v2::identity::{PersistentId, TrackId};
    let mut bad = track(9, 0.5);
    bad["mode"] = json!("Mono");
    let mut data = input(json!([track(2, 0.75), bad]), true);
    data["song"]["patterns"] = json!([{"id":1,"notes":[{"id":99,"pitch":"invalid"}]}]);
    data["song"]["sections"] = json!([{"id":3}]);
    data["song"]["note_graphs"] = json!([{"id":4}]);
    data["song"]["mod_graphs"] = json!([{"id":5}]);
    let mut f = with_note_reservations(data, &[], &[]);
    let mut ordinals = Vec::new();
    let mut live = None;
    for (_, pool) in f.owners.census().pools() {
        for entry in pool.entries() {
            if entry.disposition() != ProjectOwnerDisposition::Unique {
                continue;
            }
            let key = entry.key().unwrap();
            let ReservedOwnerResolution::Reserved(owner) = f
                .owners
                .resolve(f.capture.primary(), &f.allocation, &f.authority, key)
                .unwrap()
            else {
                panic!("reservation")
            };
            match owner {
                ReservedProjectOwner::Instrument(owner) => ordinals.extend([
                    owner.instrument().ordinal(),
                    owner.patch().ordinal(),
                    owner.channel().ordinal(),
                    owner.graphs().voice().ordinal(),
                    owner.graphs().effects().ordinal(),
                ]),
                ReservedProjectOwner::ReturnBus(owner) => {
                    ordinals.extend([owner.bus().ordinal(), owner.effects().ordinal()])
                }
                ReservedProjectOwner::Track(id) => {
                    if matches!(key,ProjectOwnerKey::Track(source) if source==synth_v1_import::authoring::copy::legacy_modules::library::instruments::mixer::LegacyTrackKey::new(2))
                    {
                        live = Some(id.ordinal());
                    } else {
                        ordinals.push(id.ordinal());
                    }
                }
                ReservedProjectOwner::Pattern(id) => ordinals.push(id.ordinal()),
                ReservedProjectOwner::Section(id) => ordinals.push(id.ordinal()),
                ReservedProjectOwner::NoteGraph(id) | ReservedProjectOwner::ModGraph(id) => {
                    ordinals.push(id.ordinal())
                }
            }
        }
    }
    assert!(live.is_some());
    let ProjectNoteOwnerResolution::Reserved { note, .. } = f
        .owners
        .note_owners()
        .unwrap()
        .resolve(
            &f.owners,
            &f.allocation,
            &f.authority,
            LegacyScopedNoteKey {
                pattern: LegacyPatternKey::new(1),
                note: LegacyLocalNoteKey::new(99),
            },
        )
        .unwrap()
    else {
        panic!("reserved note");
    };
    ordinals.push(note.ordinal());
    assert_eq!(ordinals.len(), 13);
    let base = f.candidate.clone();
    let PreparedTrackSet { tracks, trace } = prepare(&f).unwrap();
    f.candidate.tracks = tracks;
    let metadata = match &f.candidate.tracks[0] {
        Track::Instrument(track) => track.metadata.clone(),
        _ => panic!("kind"),
    };
    let fresh = f.allocation.allocate().unwrap();
    f.candidate.tracks.push(Track::Automation(AutomationTrack {
        id: fresh,
        metadata,
        enabled: true,
        target: None,
        automation: Vec::new(),
    }));
    let native = f.native();
    assert!(emit(&f, &native, trace).unwrap().entries().next().is_some());
    for ordinal in ordinals {
        f.candidate = base.clone();
        let PreparedTrackSet { tracks, trace } = prepare(&f).unwrap();
        f.candidate.tracks = tracks;
        let metadata = match &f.candidate.tracks[0] {
            Track::Instrument(track) => track.metadata.clone(),
            _ => panic!("kind"),
        };
        f.candidate.tracks.push(Track::Automation(AutomationTrack {
            id: TrackId::try_from(ordinal.as_u64()).unwrap(),
            metadata,
            enabled: true,
            target: None,
            automation: Vec::new(),
        }));
        let native = f.native();
        let catalogue = Catalogue::builtin().unwrap();
        let mut builder =
            ReportBuilder::new_v4(f.capture.clone(), &native, &catalogue, budget()).unwrap();
        assert!(
            trace.emit_report(&mut builder).is_err(),
            "reused {ordinal:?}"
        );
        assert!(builder.finish().is_err());
    }
}
#[test]
fn final_track_set_values_instrument_roles_source_and_budget_falsifiers_poison_completion() {
    let mut bad = track(9, 0.5);
    bad["mode"] = json!("Mono");
    let data = input(json!([track(2, 0.75), track(5, 0.25), bad]), true);
    let mut baseline = with_note_reservations(data.clone(), &[], &[]);
    install_instrument(&mut baseline);
    let PreparedTrackSet { tracks, trace } = prepare(&baseline).unwrap();
    baseline.candidate.tracks = tracks;
    let native = baseline.native();
    assert!(
        emit(&baseline, &native, trace)
            .unwrap()
            .entries()
            .next()
            .is_some()
    );
    for case in 0..6 {
        let mut f = with_note_reservations(data.clone(), &[], &[]);
        install_instrument(&mut f);
        let PreparedTrackSet { tracks, trace } = prepare(&f).unwrap();
        f.candidate.tracks = tracks;
        match case {
            0 => f.candidate.tracks.truncate(1),
            1 => {
                let ReservedOwnerResolution::Reserved(ReservedProjectOwner::Track(id))=f.owners.resolve(f.capture.primary(),&f.allocation,&f.authority,ProjectOwnerKey::Track(synth_v1_import::authoring::copy::legacy_modules::library::instruments::mixer::LegacyTrackKey::new(9))).unwrap()else{panic!("track")};
                let mut added = f.candidate.tracks[0].clone();
                let Track::Instrument(track) = &mut added else {
                    panic!("kind")
                };
                track.id = *id;
                f.candidate.tracks.push(added);
            }
            2 => f.candidate.instruments[0].channel.id = f.allocation.allocate().unwrap(),
            3 => {
                let Track::Instrument(track) = &mut f.candidate.tracks[0] else {
                    panic!("kind")
                };
                track.metadata.name = "Changed".into();
            }
            _ => (),
        }
        let native = f.native();
        let catalogue = Catalogue::builtin().unwrap();
        let capture = if case == 4 {
            with_note_reservations(data.clone(), &[], &[]).capture
        } else {
            f.capture.clone()
        };
        let mut limits = budget();
        if case == 5 {
            limits.entries = ReportEntries::new(1);
        }
        let mut builder = ReportBuilder::new_v4(capture, &native, &catalogue, limits).unwrap();
        assert!(trace.emit_report(&mut builder).is_err(), "case {case}");
        assert!(builder.finish().is_err());
    }
    let mut f = with_note_reservations(input(json!([]), true), &[], &[]);
    let PreparedTrackSet { tracks, trace } = prepare(&f).unwrap();
    f.candidate.tracks = tracks;
    install_instrument(&mut f);
    let native = f.native();
    assert!(emit(&f, &native, trace).is_err());
}

#[test]
fn empty_track_projection_distinguishes_derived_automation_from_whole_array_defaults() {
    for source in [Some(json!([])), None, Some(Value::Null)] {
        for derived in [false, true] {
            let mut data = input(json!([]), false);
            data["song"].as_object_mut().unwrap().remove("tracks");
            if let Some(source) = &source {
                data["song"]["tracks"] = source.clone();
            }
            let mut f = with_note_reservations(data, &[], &[]);
            let before: Vec<_> = f
                .owners
                .census()
                .pools()
                .map(|(kind, pool)| (kind, pool.disposition()))
                .collect();
            let PreparedTrackSet { tracks, trace } = prepare(&f).unwrap();
            f.candidate.tracks = tracks;
            assert_eq!(
                before,
                f.owners
                    .census()
                    .pools()
                    .map(|(kind, pool)| (kind, pool.disposition()))
                    .collect::<Vec<_>>()
            );
            if derived {
                f.candidate.tracks.push(Track::Automation(AutomationTrack {
                    id: f.allocation.allocate().unwrap(),
                    metadata: fixture::metadata(),
                    enabled: true,
                    target: None,
                    automation: Vec::new(),
                }));
            }
            let native = f.native();
            let report = emit(&f, &native, trace).unwrap();
            let rows: Vec<_> = report.entries().collect();
            assert_eq!(rows.len(), 1);
            assert_eq!(rows[0].path().as_str(), "/song/tracks");
            if derived {
                if source.as_ref().is_some_and(Value::is_array) {
                    assert!(
                        matches!(rows[0].action(),ReportAction::Normalized{reason:Normalization::SourceType,policy,..}if policy.as_str()=="v1_empty_source_tracks_then_derived_tracks_v1")
                    );
                } else {
                    assert!(
                        matches!(rows[0].action(),ReportAction::Normalized{reason:Normalization::SourceRepair,policy,..}if policy.as_str()=="v1_source_tracks_native_empty_repair_then_derived_tracks_v1")
                    );
                }
                assert_ne!(rows[0].native_json(), Some("[]"));
            } else if source.as_ref().is_some_and(Value::is_array) {
                assert!(matches!(rows[0].action(), ReportAction::Exact { .. }));
                assert_eq!(rows[0].native_json(), Some("[]"));
            } else {
                assert!(matches!(
                    rows[0].action(),
                    ReportAction::Normalized {
                        reason: Normalization::NativeDefault,
                        ..
                    }
                ));
                assert_eq!(rows[0].native_json(), Some("[]"));
            }
        }
    }
}
#[test]
fn unavailable_track_parents_and_short_sequences_keep_real_anchors_and_budget_failures() {
    for song in [
        None,
        Some(Value::Null),
        Some(json!(false)),
        Some(json!(["Song", "Author", "", [], 0])),
    ] {
        let mut data = input(json!([]), false);
        data.as_object_mut().unwrap().remove("song");
        if let Some(song) = song {
            data["song"] = song;
        }
        let mut f = with_note_reservations(data, &[], &[]);
        let PreparedTrackSet { tracks, trace } = prepare(&f).unwrap();
        f.candidate.tracks = tracks;
        let native = f.native();
        let report = emit(&f, &native, trace).unwrap();
        let rows: Vec<_> = report.entries().collect();
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].path().as_str(), "/song");
        assert!(matches!(
            rows[0].action(),
            ReportAction::Normalized {
                reason: Normalization::NativeDefault,
                ..
            }
        ));
    }
    let f = with_note_reservations(input(json!([]), false), &[], &[]);
    assert!(matches!(
        prepare_project_tracks(
            &f.owners,
            &f.allocation,
            &f.authority,
            &[],
            SourceRecordFieldCount::new(1)
        ),
        Err(TrackSetError::Record(SourceRecordError::Limit))
    ));
    for budget_failure in [false, true] {
        let mut f = with_note_reservations(input(json!([]), false), &[], &[]);
        let PreparedTrackSet { tracks, trace } = prepare(&f).unwrap();
        f.candidate.tracks = tracks;
        let native = f.native();
        let catalogue = Catalogue::builtin().unwrap();
        let capture = if budget_failure {
            f.capture.clone()
        } else {
            with_note_reservations(input(json!([]), false), &[], &[]).capture
        };
        let mut limits = budget();
        if budget_failure {
            limits.entries = ReportEntries::new(0);
        }
        let mut report = ReportBuilder::new_v4(capture, &native, &catalogue, limits).unwrap();
        assert!(trace.emit_report(&mut report).is_err());
        assert!(report.finish().is_err());
    }
}

#[test]
fn unavailable_track_pool_keeps_batch_roles_and_all_source_reservations_guarded() {
    use synth_project_v2::identity::{PersistentId, TrackId};
    let f = with_note_reservations(input(Value::Null, true), &[], &[]);
    assert!(matches!(
        prepare_project_tracks(
            &f.owners,
            &f.authority.begin(),
            &f.authority,
            &[],
            SourceRecordFieldCount::new(100)
        ),
        Err(TrackSetError::Reservation(
            ProjectReservationError::BatchContext
        ))
    ));
    for reuse in [false, true] {
        let mut f = with_note_reservations(input(Value::Null, true), &[], &[]);
        let PreparedTrackSet { tracks, trace } = prepare(&f).unwrap();
        f.candidate.tracks = tracks;
        let id = if reuse {
            let ReservedOwnerResolution::Reserved(ReservedProjectOwner::Instrument(owner)) = f
                .owners
                .resolve(
                    f.capture.primary(),
                    &f.allocation,
                    &f.authority,
                    ProjectOwnerKey::Instrument(LegacyInstrumentId::new(0)),
                )
                .unwrap()
            else {
                panic!("reserved omitted owner")
            };
            TrackId::try_from(owner.graphs().effects().ordinal().as_u64()).unwrap()
        } else {
            f.allocation.allocate().unwrap()
        };
        f.candidate.tracks.push(Track::Automation(AutomationTrack {
            id,
            metadata: fixture::metadata(),
            enabled: true,
            target: None,
            automation: Vec::new(),
        }));
        let native = f.native();
        if reuse {
            assert!(emit(&f, &native, trace).is_err());
        } else {
            assert_eq!(emit(&f, &native, trace).unwrap().entries().count(), 1);
        }
    }
    let mut f = with_note_reservations(input(Value::Null, true), &[], &[]);
    install_instrument(&mut f);
    f.candidate.instruments[0].channel.id = f.allocation.allocate().unwrap();
    assert!(matches!(
        prepare(&f),
        Err(TrackSetError::Controls(ProjectTrackControlsError::Context))
    ));
}

#[test]
fn tracks_refuse_to_capture_an_incomplete_note_reservation_guard() {
    let f = Fixture::new(input(json!([]), false), &[], &[]);
    assert!(matches!(prepare(&f), Err(TrackSetError::NotesNotReserved)));
}
