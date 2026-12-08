//! Real V1 arrangement sections, reserved owners and final canonical evidence.
#[path = "support/project_mixer_fixture.rs"]
mod fixture;
use fixture::Fixture;
use serde_json::{Value, json};
use synth_project_v2::{document::ProjectDocument, transport::SectionKind};
use synth_v1_import::conversion::{catalogue::Catalogue, project::*, report::*, source::*};
fn section(id: u32, start: u64) -> Value {
    json!({"id":id,"name":format!("Section {id}"),"kind":"chorus","start":start,"length":960,"color":{"red":1,"green":2,"blue":3}})
}
fn input(sections: Value) -> Value {
    json!({"file_type":"project","version":"1.1","instruments":[],"song":{"tracks":[],"patterns":[],"sections":sections}})
}
fn prepare(f: &Fixture) -> Result<PreparedProjectSections, ProjectSectionsError> {
    prepare_project_sections(
        &f.owners,
        &f.allocation,
        &f.authority,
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
fn emit(f: &Fixture, native: &ProjectDocument, trace: ProjectSectionsTrace) -> ConversionReport {
    let catalogue = Catalogue::builtin().unwrap();
    let mut report =
        ReportBuilder::new_v4(f.capture.clone(), native, &catalogue, budget()).unwrap();
    trace.emit_report(&mut report).unwrap();
    let report = report.finish().unwrap();
    report.verify_candidate(native).unwrap();
    report
}
fn assert_source_unit_section_kinds() {
    for tag in [
        "intro",
        "verse",
        "pre_chorus",
        "chorus",
        "bridge",
        "break",
        "solo",
        "outro",
        "custom",
    ] {
        let actual: synth_sequencer::song::SectionKind =
            serde_json::from_value(json!({tag:null})).unwrap();
        assert_eq!(serde_json::to_value(actual).unwrap(), json!(tag));
    }
}

#[test]
fn object_and_positional_sections_keep_reserved_identity_and_equal_start_order_in_both_versions() {
    assert_source_unit_section_kinds();
    for version in ["1.0", "1.1"] {
        for positional in [false, true] {
            let source = if positional {
                json!([
                    [20, "Section 20", "chorus", 960, 960, [1, 2, 3]],
                    [2, "Section 2", "chorus", 0, 960, [1, 2, 3]],
                    [7, "Section 7", "chorus", 960, 960, [1, 2, 3]]
                ])
            } else {
                json!([section(20, 960), section(2, 0), section(7, 960)])
            };
            let actual: Vec<synth_sequencer::ArrangementSection> =
                serde_json::from_str(&source.to_string()).unwrap();
            assert_eq!(actual[0].color.red, 1);
            let mut data = input(source);
            data["version"] = json!(version);
            let mut f = Fixture::new(data, &[], &[]);
            let PreparedProjectSections { sections, trace } = prepare(&f).unwrap();
            assert_eq!(
                sections
                    .iter()
                    .map(|section| section.name.as_str())
                    .collect::<Vec<_>>(),
                ["Section 2", "Section 20", "Section 7"]
            );
            for (index, source_id) in [2, 20, 7].into_iter().enumerate() {
                use synth_v1_import::authoring::copy::legacy_modules::library::instruments::mixer::song::LegacySectionKey;
                let ReservedOwnerResolution::Reserved(ReservedProjectOwner::Section(id)) = f
                    .owners
                    .resolve(
                        f.capture.primary(),
                        &f.allocation,
                        &f.authority,
                        ProjectOwnerKey::Section(LegacySectionKey::new(source_id)),
                    )
                    .unwrap()
                else {
                    panic!("reserved")
                };
                assert_eq!(sections[index].id, *id);
                assert_eq!(sections[index].color.as_rgba(), [1, 2, 3, 255]);
            }
            f.candidate.transport.sections = sections;
            let native = f.native();
            let report = emit(&f, &native, trace);
            assert!(
                report
                    .entries()
                    .any(|row| row.path().as_str() == "/song/sections"
                        && matches!(
                            row.action(),
                            ReportAction::Normalized {
                                reason: Normalization::SourceType,
                                ..
                            }
                        ))
            );
            let name_path = if positional {
                "/song/sections/1/1"
            } else {
                "/song/sections/1/name"
            };
            assert!(report.entries().any(|row|row.path().as_str()==name_path && matches!(row.action(),ReportAction::Exact{destination:ReportDestination::SnapshotField{field}}if field.as_str()=="/transport/sections/0/name")));
            let id_path = if positional {
                "/song/sections/1/0"
            } else {
                "/song/sections/1/id"
            };
            assert!(report.entries().any(|row| row.path().as_str() == id_path
                && matches!(
                    row.action(),
                    ReportAction::Exact {
                        destination: ReportDestination::Entity(_)
                    }
                )));
            assert!(report.entries().any(|row| row.path().as_str() == id_path && matches!(row.action(), ReportAction::Normalized {reason:Normalization::SourceType,destination:ReportDestination::SnapshotField{field},..} if field.as_str()=="/transport/sections/0/id")));
        }
    }
}
#[test]
fn native_color_fallbacks_match_v1_kind_palettes_and_keep_valid_authored_channels() {
    for (index, kind) in [
        "intro",
        "verse",
        "pre_chorus",
        "chorus",
        "bridge",
        "break",
        "solo",
        "outro",
        "custom",
    ]
    .into_iter()
    .enumerate()
    {
        let source_kind: synth_sequencer::SectionKind =
            serde_json::from_str(&format!("\"{kind}\"")).unwrap();
        let color = source_kind.default_color();
        let mut row = section(u32::try_from(index).unwrap(), 0);
        row["kind"] = json!(kind);
        row.as_object_mut().unwrap().remove("color");
        let mut f = Fixture::new(input(json!([row])), &[], &[]);
        let PreparedProjectSections { sections, trace } = prepare(&f).unwrap();
        assert_eq!(
            sections[0].color.as_rgba(),
            [color.red, color.green, color.blue, 255]
        );
        f.candidate.transport.sections = sections;
        let native = f.native();
        let report = emit(&f, &native, trace);
        assert!(
            report
                .entries()
                .any(|row| row.path().as_str() == "/song/sections/0/color"
                    && matches!(
                        row.action(),
                        ReportAction::Normalized {
                            reason: Normalization::NativeDefault,
                            ..
                        }
                    ))
        );
    }
    let mut row = section(1, 0);
    row["name"] = json!(42);
    row["color"] = json!({"red":1,"green":"bad","blue":3,"alpha":12});
    let mut f = Fixture::new(input(json!([row])), &[], &[]);
    let PreparedProjectSections { sections, trace } = prepare(&f).unwrap();
    assert_eq!(sections[0].name, "");
    assert_eq!(sections[0].color.as_rgba(), [1, 142, 3, 255]);
    f.candidate.transport.sections = sections;
    let native = f.native();
    let report = emit(&f, &native, trace);
    for path in ["/song/sections/0/name", "/song/sections/0/color/green"] {
        assert!(report.entries().any(|row| row.path().as_str() == path
            && matches!(
                row.action(),
                ReportAction::Normalized {
                    reason: Normalization::NativeDefault,
                    ..
                }
            )));
    }
    assert!(
        report
            .entries()
            .any(|row| row.path().as_str() == "/song/sections/0/color/alpha"
                && matches!(
                    row.action(),
                    ReportAction::Omitted {
                        reason: Omission::UnknownField
                    }
                ))
    );
    assert!(
        report
            .entries()
            .any(|row| row.path().as_str() == "/song/sections/0/color"
                && matches!(
                    row.action(),
                    ReportAction::Normalized {
                        reason: Normalization::SourceRepair,
                        ..
                    }
                ))
    );
    let mut row = section(1, 0);
    row["color"] = json!({"red":"bad","green":false,"blue":null});
    let mut f = Fixture::new(input(json!([row])), &[], &[]);
    let PreparedProjectSections { sections, trace } = prepare(&f).unwrap();
    assert_eq!(sections[0].color.as_rgba(), [224, 142, 52, 255]);
    f.candidate.transport.sections = sections;
    let native = f.native();
    let report = emit(&f, &native, trace);
    assert!(
        report
            .entries()
            .any(|row| row.path().as_str() == "/song/sections/0/color"
                && matches!(
                    row.action(),
                    ReportAction::Normalized {
                        reason: Normalization::NativeDefault,
                        ..
                    }
                ))
    );
}
#[test]
fn colliding_invalid_kinds_and_invalid_temporal_owners_are_omitted_without_a_winner() {
    let mut zero = section(3, 0);
    zero["length"] = json!(0);
    let actual: synth_sequencer::ArrangementSection =
        serde_json::from_str(&zero.to_string()).unwrap();
    assert_eq!(actual.length.0, 0);
    let mut unknown = section(1, 0);
    unknown["kind"] = json!("future");
    let mut overflow = section(4, u64::MAX);
    overflow["length"] = json!(1);
    let mut bad_start = section(5, 0);
    bad_start["start"] = json!(-1);
    let mut f = Fixture::new(
        input(json!([
            section(1, 0),
            unknown,
            zero,
            overflow,
            bad_start,
            false,
            section(9, 240)
        ])),
        &[],
        &[],
    );
    let PreparedProjectSections { sections, trace } = prepare(&f).unwrap();
    assert_eq!(sections.len(), 1);
    assert_eq!(sections[0].name, "Section 9");
    f.candidate.transport.sections = sections;
    let native = f.native();
    let report = emit(&f, &native, trace);
    for index in 0..6 {
        let path = format!("/song/sections/{index}");
        let rows: Vec<_> = report
            .entries()
            .filter(|row| row.path().as_str() == path)
            .collect();
        assert_eq!(rows.len(), 1);
        let expected = if index < 2 {
            Omission::InvalidIdentity
        } else if index == 4 {
            Omission::InvalidValue
        } else {
            Omission::InvalidTopology
        };
        assert!(
            matches!(rows[0].action(),ReportAction::Omitted{reason} if std::mem::discriminant(reason)==std::mem::discriminant(&expected))
        );
    }
    let mut row = section(8, 0);
    row["kind"] = json!("future");
    let mut f = Fixture::new(input(json!([row])), &[], &[]);
    let PreparedProjectSections { sections, trace } = prepare(&f).unwrap();
    assert!(sections.is_empty());
    f.candidate.transport.sections = sections;
    let native = f.native();
    let report = emit(&f, &native, trace);
    assert!(
        report
            .entries()
            .any(|row| row.path().as_str() == "/song/sections/0"
                && matches!(
                    row.action(),
                    ReportAction::Omitted {
                        reason: Omission::InvalidValue
                    }
                ))
    );
    let pool_rows: Vec<_> = report
        .entries()
        .filter(|row| row.path().as_str() == "/song/sections")
        .collect();
    assert_eq!(pool_rows.len(), 1);
    assert_eq!(pool_rows[0].native_json(), Some("[]"));
    assert!(matches!(
        pool_rows[0].action(),
        ReportAction::Normalized {
            reason: Normalization::SourceType,
            ..
        }
    ));
}
#[test]
fn optional_empty_and_unavailable_section_pools_keep_their_original_dispositions() {
    for case in 0..5 {
        let mut data = input(json!([]));
        match case {
            0 => (),
            1 => data["song"]["sections"] = Value::Null,
            2 => {
                data["song"].as_object_mut().unwrap().remove("sections");
            }
            3 => data["song"] = Value::Null,
            _ => {
                data.as_object_mut().unwrap().remove("song");
            }
        }
        let mut f = Fixture::new(data, &[], &[]);
        let before: Vec<_> = f
            .owners
            .census()
            .pools()
            .map(|(kind, pool)| (kind, pool.disposition()))
            .collect();
        let PreparedProjectSections { sections, trace } = prepare(&f).unwrap();
        assert!(sections.is_empty());
        assert_eq!(
            before,
            f.owners
                .census()
                .pools()
                .map(|(kind, pool)| (kind, pool.disposition()))
                .collect::<Vec<_>>()
        );
        f.candidate.transport.sections = sections;
        let native = f.native();
        let report = emit(&f, &native, trace);
        let rows: Vec<_> = report.entries().collect();
        assert_eq!(rows.len(), 1);
        assert_eq!(
            rows[0].path().as_str(),
            if case >= 3 { "/song" } else { "/song/sections" }
        );
        assert_eq!(rows[0].native_json(), Some("[]"));
        match case {
            0 => assert!(matches!(rows[0].action(), ReportAction::Exact { .. })),
            2 => assert!(matches!(
                rows[0].action(),
                ReportAction::Normalized {
                    reason: Normalization::SourceDefault,
                    ..
                }
            )),
            _ => assert!(matches!(
                rows[0].action(),
                ReportAction::Normalized {
                    reason: Normalization::NativeDefault,
                    ..
                }
            )),
        }
    }
}
#[test]
fn raw_record_and_omitted_color_limits_and_foreign_or_stale_batches_fail_closed() {
    let f = Fixture::new(input(json!([])), &[], &[]);
    assert!(matches!(
        prepare_project_sections(
            &f.owners,
            &f.authority.begin(),
            &f.authority,
            SourceRecordFieldCount::new(100)
        ),
        Err(ProjectSectionsError::Reservation(
            ProjectReservationError::BatchContext
        ))
    ));
    let mut a = section(1, 0);
    a["kind"] = json!("bad");
    a["color"] = json!({"red":1,"green":2,"blue":3,"a":0,"b":0,"c":0,"d":0});
    let f = Fixture::new(input(json!([a, section(1, 0)])), &[], &[]);
    assert!(matches!(
        prepare_project_sections(
            &f.owners,
            &f.allocation,
            &f.authority,
            SourceRecordFieldCount::new(6)
        ),
        Err(ProjectSectionsError::Record(SourceRecordError::Limit))
    ));
    let mut f = Fixture::new(input(json!([])), &[], &[]);
    let state = f.authority.snapshot().clone();
    f.authority.restore(&state).unwrap();
    assert!(matches!(
        prepare(&f),
        Err(ProjectSectionsError::Reservation(
            ProjectReservationError::Allocation(
                synth_project_v2::identity::AllocationError::StaleBatch
            )
        ))
    ));
    let mut baseline = Fixture::new(input(json!([section(1, 0)])), &[], &[]);
    let PreparedProjectSections { sections, trace } = prepare_project_sections(
        &baseline.owners,
        &baseline.allocation,
        &baseline.authority,
        SourceRecordFieldCount::new(6),
    )
    .unwrap();
    baseline.candidate.transport.sections = sections;
    let native = baseline.native();
    assert!(emit(&baseline, &native, trace).entries().next().is_some());
    for ambiguous in [false, true] {
        let mut oversized = section(1, 0);
        oversized["extra"] = json!(1);
        if !ambiguous {
            oversized["id"] = Value::Null;
        }
        let f = Fixture::new(input(json!([oversized, section(1, 0)])), &[], &[]);
        assert!(matches!(
            prepare_project_sections(
                &f.owners,
                &f.allocation,
                &f.authority,
                SourceRecordFieldCount::new(6)
            ),
            Err(ProjectSectionsError::Record(SourceRecordError::Limit))
        ));
    }
}
#[test]
fn changed_final_sections_order_source_and_report_budgets_poison_completion() {
    let data = input(json!([section(1, 0), section(2, 0)]));
    let mut baseline = Fixture::new(data.clone(), &[], &[]);
    let PreparedProjectSections { sections, trace } = prepare(&baseline).unwrap();
    baseline.candidate.transport.sections = sections;
    let native = baseline.native();
    assert!(emit(&baseline, &native, trace).entries().next().is_some());
    for case in 0..12 {
        let mut f = Fixture::new(data.clone(), &[], &[]);
        let PreparedProjectSections { sections, trace } = prepare(&f).unwrap();
        f.candidate.transport.sections = sections;
        match case {
            0 => f.candidate.transport.sections.truncate(1),
            1 => {
                let mut added = f.candidate.transport.sections[0].clone();
                added.id = f.allocation.allocate().unwrap();
                f.candidate.transport.sections.push(added);
            }
            2 => f.candidate.transport.sections[0].name = "Changed".into(),
            3 => f.candidate.transport.sections[0].kind = SectionKind::Custom,
            4 => {
                f.candidate.transport.sections[0].start =
                    synth_project_v2::automation::SongTick::new(1)
            }
            5 => {
                f.candidate.transport.sections[0].length =
                    synth_project_v2::transport::SectionLength::try_from(1920).unwrap()
            }
            6 => {
                f.candidate.transport.sections[0].color =
                    synth_project_v2::values::ProjectColor::new([1, 2, 3, 4])
            }
            7 => f.candidate.transport.sections.reverse(),
            11 => f.candidate.transport.sections[0].id = f.allocation.allocate().unwrap(),
            _ => (),
        }
        let native = f.native();
        let catalogue = Catalogue::builtin().unwrap();
        let capture = if case == 8 {
            Fixture::new(data.clone(), &[], &[]).capture
        } else {
            f.capture.clone()
        };
        let mut budget = budget();
        if case == 9 {
            budget.entries = ReportEntries::new(0);
        }
        let mut builder = if case == 10 {
            ReportBuilder::new_v3(capture, &native, &catalogue, budget).unwrap()
        } else {
            ReportBuilder::new_v4(capture, &native, &catalogue, budget).unwrap()
        };
        assert!(trace.emit_report(&mut builder).is_err(), "case {case}");
        assert!(builder.finish().is_err());
    }
}
#[test]
fn section_and_transport_producers_compose_without_erasing_each_others_values() {
    for section_first in [false, true] {
        let mut data = input(json!([section(1, 960)]));
        data["song"]["default_tempo"] = json!(144);
        data["song"]["default_time_signature"] = json!({"numerator":3,"denominator":4});
        data["song"]["tempo_changes"] = json!([]);
        data["song"]["time_signature_changes"] = json!([]);
        data["song"]["return_busses"] =
            json!([{"id":7,"name":"Unrelated return","volume":0.5,"pan":0.0}]);
        let mut f = Fixture::new(data, &[], &[7]);
        assert_eq!(f.candidate.returns[0].id, f.bus(7));
        let returns = f.candidate.returns.clone();
        let PreparedProjectSections { sections, trace } = prepare(&f).unwrap();
        let transport = convert_project_transport(
            f.capture.primary().clone(),
            ProjectTransportLimits {
                fields: SourceRecordFieldCount::new(100),
                tempo_changes: ProjectTransportChangeCount::new(100),
                meter_changes: ProjectTransportChangeCount::new(100),
            },
        )
        .unwrap();
        let metadata = f.candidate.metadata.clone();
        if section_first {
            f.candidate.transport.sections = sections;
            transport.apply_to(&mut f.candidate);
        } else {
            transport.apply_to(&mut f.candidate);
            f.candidate.transport.sections = sections;
        }
        let native = f.native();
        assert_eq!(native.data().transport.default_tempo.as_f64(), 144.0);
        assert_eq!(native.data().transport.sections[0].name, "Section 1");
        assert_eq!(native.data().metadata, metadata);
        assert_eq!(native.data().returns, returns);
        let catalogue = Catalogue::builtin().unwrap();
        let mut report =
            ReportBuilder::new_v4(f.capture.clone(), &native, &catalogue, budget()).unwrap();
        trace.emit_report(&mut report).unwrap();
        transport.emit_report(&mut report).unwrap();
        report.finish().unwrap().verify_candidate(&native).unwrap();
    }
}

#[test]
fn positional_song_section_pools_use_real_present_or_absent_parent_anchors() {
    let mut data = input(json!([]));
    data["song"] = json!([
        "Song",
        "Author",
        "",
        [],
        0,
        [],
        0,
        [],
        [section(7, 0)],
        0,
        [],
        [],
        120,
        [4, 4]
    ]);
    let _: synth_sequencer::Song = serde_json::from_str(&data["song"].to_string()).unwrap();
    let mut f = Fixture::new(data, &[], &[]);
    let PreparedProjectSections { sections, trace } = prepare(&f).unwrap();
    f.candidate.transport.sections = sections;
    let native = f.native();
    let report = emit(&f, &native, trace);
    assert!(
        report
            .entries()
            .any(|row| row.path().as_str() == "/song/8/0/name"
                && matches!(row.action(), ReportAction::Exact { .. }))
    );
    let mut data = input(json!([]));
    data["song"] = json!(["Song", "Author", "", [], 0, [], 0, []]);
    // This tests the optional field's declared default in a best-effort record,
    // not admission of the complete Song with its later required fields missing.
    assert!(serde_json::from_str::<synth_sequencer::Song>(&data["song"].to_string()).is_err());
    let mut f = Fixture::new(data, &[], &[]);
    let PreparedProjectSections { sections, trace } = prepare(&f).unwrap();
    f.candidate.transport.sections = sections;
    let native = f.native();
    let report = emit(&f, &native, trace);
    let rows: Vec<_> = report.entries().collect();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].path().as_str(), "/song");
    assert!(
        matches!(rows[0].action(),ReportAction::Normalized{reason:Normalization::SourceDefault,destination:ReportDestination::SnapshotField{field},..}if field.as_str()=="/transport/sections")
    );
}
#[test]
fn an_omitted_section_reservation_cannot_be_resurrected_in_the_final_candidate() {
    use synth_v1_import::authoring::copy::legacy_modules::library::instruments::mixer::song::LegacySectionKey;
    let mut zero = section(3, 0);
    zero["length"] = json!(0);
    let mut f = Fixture::new(input(json!([zero, section(9, 0)])), &[], &[]);
    let PreparedProjectSections { sections, trace } = prepare(&f).unwrap();
    assert_eq!(sections.len(), 1);
    f.candidate.transport.sections = sections;
    let ReservedOwnerResolution::Reserved(ReservedProjectOwner::Section(id)) = f
        .owners
        .resolve(
            f.capture.primary(),
            &f.allocation,
            &f.authority,
            ProjectOwnerKey::Section(LegacySectionKey::new(3)),
        )
        .unwrap()
    else {
        panic!("omitted reservation")
    };
    let mut resurrected = f.candidate.transport.sections[0].clone();
    resurrected.id = *id;
    f.candidate.transport.sections.push(resurrected);
    let native = f.native();
    let catalogue = Catalogue::builtin().unwrap();
    let mut builder =
        ReportBuilder::new_v4(f.capture.clone(), &native, &catalogue, budget()).unwrap();
    assert!(matches!(
        trace.emit_report(&mut builder),
        Err(ReportError::Destination)
    ));
    assert!(builder.finish().is_err());
}
