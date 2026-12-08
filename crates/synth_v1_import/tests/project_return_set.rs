//! Complete retained return owners before downstream send/effect binding.
#[path = "support/project_mixer_fixture.rs"]
mod fixture;
use fixture::Fixture;
use serde_json::{Value, json};
use synth_project_v2::document::ProjectDocument;
use synth_v1_import::conversion::{catalogue::Catalogue, project::*, report::*, source::*};
fn bus(id: u16, volume: f32) -> Value {
    json!({"id":id,"name":format!("Return {id}"),"volume":volume,"pan":0.0})
}
fn input(returns: Value) -> Value {
    json!({"file_type":"project","version":"1.1","instruments":[],"song":{"tracks":[],"patterns":[],"return_busses":returns}})
}
fn prepare(f: &Fixture) -> Result<PreparedReturnSet, ReturnSetError> {
    prepare_project_returns(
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
fn emit(f: &Fixture, native: &ProjectDocument, trace: ReturnSetTrace) -> ConversionReport {
    let catalogue = Catalogue::builtin().unwrap();
    let mut builder =
        ReportBuilder::new_v4(f.capture.clone(), native, &catalogue, budget()).unwrap();
    trace.emit_report(&mut builder).unwrap();
    let report = builder.finish().unwrap();
    report.verify_candidate(native).unwrap();
    report
}
#[test]
fn complete_returns_keep_source_identity_and_authored_order_in_final_report_coordinates() {
    let mut f = Fixture::new(input(json!([bus(7, 0.75), bus(0, 0.25)])), &[], &[]);
    let PreparedReturnSet { returns, trace } = prepare(&f).unwrap();
    assert_eq!(returns[0].id, f.bus(7));
    assert_eq!(returns[1].id, f.bus(0));
    assert!(
        returns
            .iter()
            .all(|bus| bus.effects.nodes.is_empty() && bus.sends.is_empty())
    );
    f.candidate.returns = returns;
    let native = f.native();
    let report = emit(&f, &native, trace);
    for (source, destination, value) in [
        (
            "/song/return_busses/0/volume",
            "/returns/0/mix/volume",
            "0.75",
        ),
        (
            "/song/return_busses/1/volume",
            "/returns/1/mix/volume",
            "0.25",
        ),
    ] {
        assert!(report.entries().any(|entry|entry.path().as_str()==source && matches!(entry.action(),ReportAction::Exact{destination:ReportDestination::SnapshotField{field}} if field.as_str()==destination) && entry.native_json()==Some(value)));
    }
}
#[test]
fn invalid_and_all_colliding_returns_are_omitted_without_hiding_later_siblings() {
    let mut f = Fixture::new(
        input(json!([bus(7,0.75),bus(7,0.25),125,{"id":null},bus(2,0.5)])),
        &[],
        &[],
    );
    let PreparedReturnSet { returns, trace } = prepare(&f).unwrap();
    assert_eq!(returns.len(), 1);
    assert_eq!(returns[0].id, f.bus(2));
    f.candidate.returns = returns;
    let native = f.native();
    let report = emit(&f, &native, trace);
    for (index, reason) in [
        (0, Omission::InvalidIdentity),
        (1, Omission::InvalidIdentity),
        (2, Omission::InvalidTopology),
        (3, Omission::InvalidIdentity),
    ] {
        let path = format!("/song/return_busses/{index}");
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
fn optional_empty_pool_and_unavailable_parent_dispositions_are_distinct_without_fabricated_records()
{
    for case in 0..4 {
        let mut data = input(json!([]));
        match case {
            0 => {
                data["song"]
                    .as_object_mut()
                    .unwrap()
                    .remove("return_busses");
            }
            1 => data["song"]["return_busses"] = Value::Null,
            2 => (),
            _ => {
                let source = serde_json::to_value(synth_sequencer::Song::new("Song")).unwrap();
                let names = [
                    "name",
                    "author",
                    "description",
                    "patterns",
                    "next_pattern_id",
                    "tracks",
                    "next_track_id",
                    "arrangement",
                    "sections",
                    "next_section_id",
                    "tempo_changes",
                    "time_signature_changes",
                    "default_tempo",
                    "default_time_signature",
                ];
                data["song"] = Value::Array(
                    names
                        .iter()
                        .map(|key| {
                            source.get(*key).cloned().unwrap_or_else(|| {
                                assert_eq!(*key, "sections");
                                json!([])
                            })
                        })
                        .collect(),
                );
                serde_json::from_str::<synth_sequencer::Song>(&data["song"].to_string()).unwrap();
            }
        }
        let mut f = Fixture::new(data, &[], &[]);
        let PreparedReturnSet { returns, trace } = prepare(&f).unwrap();
        assert!(returns.is_empty());
        f.candidate.returns = returns;
        let native = f.native();
        let report = emit(&f, &native, trace);
        let path = if case == 3 {
            "/song"
        } else {
            "/song/return_busses"
        };
        let rows: Vec<_> = report
            .entries()
            .filter(|entry| entry.path().as_str() == path)
            .collect();
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].native_json(), Some("[]"));
        assert!(match rows[0].action() {
            ReportAction::Exact {
                destination: ReportDestination::SnapshotField { field },
            } => case == 2 && field.as_str() == "/returns",
            ReportAction::Normalized {
                destination: ReportDestination::SnapshotField { field },
                reason,
                policy,
                ..
            } =>
                field.as_str() == "/returns"
                    && policy.as_str() == "v1_return_pool_empty_v1"
                    && if case == 1 {
                        matches!(reason, Normalization::NativeDefault)
                    } else {
                        matches!(reason, Normalization::SourceDefault)
                    },
            _ => false,
        });
    }
    for song in [None, Some(Value::Null), Some(json!(false))] {
        let mut data = input(json!([]));
        data.as_object_mut().unwrap().remove("song");
        if let Some(song) = song {
            data["song"] = song;
        }
        let mut f = Fixture::new(data, &[], &[]);
        let PreparedReturnSet { returns, trace } = prepare(&f).unwrap();
        assert!(returns.is_empty());
        f.candidate.returns = returns;
        let native = f.native();
        let report = emit(&f, &native, trace);
        let rows: Vec<_> = report.entries().collect();
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].path().as_str(), "/song");
        assert_eq!(rows[0].native_json(), Some("[]"));
        assert!(
            matches!(rows[0].action(),ReportAction::Normalized{reason:Normalization::NativeDefault,destination:ReportDestination::SnapshotField{field},..}if field.as_str()=="/returns")
        );
    }
}
#[test]
fn foreign_empty_batch_and_trusted_field_limit_abort_and_final_set_role_value_source_budget_changes_poison()
 {
    let f = Fixture::new(input(json!([])), &[], &[]);
    let foreign = f.authority.begin();
    assert!(matches!(
        prepare_project_returns(
            &f.owners,
            &foreign,
            &f.authority,
            SourceRecordFieldCount::new(100)
        ),
        Err(ReturnSetError::Reservation(
            ProjectReservationError::BatchContext
        ))
    ));
    let f = Fixture::new(input(json!([bus(7, 0.75)])), &[], &[]);
    assert!(matches!(
        prepare_project_returns(
            &f.owners,
            &f.allocation,
            &f.authority,
            SourceRecordFieldCount::new(1)
        ),
        Err(ReturnSetError::Record(SourceRecordError::Limit))
    ));
    for case in 0..6 {
        let data = input(json!([bus(7, 0.75), bus(2, 0.5)]));
        let mut f = Fixture::new(data.clone(), &[], &[]);
        let PreparedReturnSet { returns, trace } = prepare(&f).unwrap();
        f.candidate.returns = returns;
        match case {
            0 => {
                f.candidate.returns.pop();
            }
            1 => f.candidate.returns[0].effects.id = f.allocation.allocate().unwrap(),
            2 => f.candidate.returns[0].metadata.name = "changed".into(),
            5 => f.candidate.returns.reverse(),
            _ => (),
        }
        let native = f.native();
        let capture = if case == 3 {
            Fixture::new(data, &[], &[]).capture
        } else {
            f.capture.clone()
        };
        let catalogue = Catalogue::builtin().unwrap();
        let mut limits = budget();
        if case == 4 {
            limits.entries = ReportEntries::new(1);
        }
        let mut builder = ReportBuilder::new_v4(capture, &native, &catalogue, limits).unwrap();
        assert!(trace.emit_report(&mut builder).is_err());
        assert!(builder.finish().is_err());
    }
}
