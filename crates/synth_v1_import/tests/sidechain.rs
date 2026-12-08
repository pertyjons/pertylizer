//! Retained owner references, source coordinates and final candidate witnesses.
#[path = "support/project_conversion_fixture.rs"]
mod shared;
use serde_json::{Value, json};
use synth_core::InstrumentId as LegacyId;
use synth_project_v2::document::{
    AudioTapOwner, InstrumentInstance, PatchMetadata, ProjectDocument, TapPosition,
};
use synth_v1_import::conversion::{catalogue::Catalogue, project::*, report::*, source::*};
fn owner(f: &shared::Fixture, id: u64) -> ReservedInstrumentOwner {
    let ReservedOwnerResolution::Reserved(ReservedProjectOwner::Instrument(owner)) = f
        .owners
        .resolve(
            f.capture.primary(),
            &f.allocation,
            &f.authority,
            ProjectOwnerKey::Instrument(LegacyId::new(id)),
        )
        .unwrap()
    else {
        panic!("unique instrument")
    };
    *owner
}
fn instrument(f: &shared::Fixture, id: u64) -> InstrumentInstance {
    let metadata: PatchMetadata = serde_json::from_value(json!({"name":"Patch","version":"1","description":null,"notes":null,"author":null,"color":null,"tags":[]})).unwrap();
    shared::instrument(owner(f, id), &metadata)
}
fn convert(f: &shared::Fixture, instruments: &[InstrumentInstance], id: u64) -> ConvertedSidechain {
    convert_instrument_sidechain(
        &f.owners,
        &f.allocation,
        &f.authority,
        LegacyId::new(id),
        instruments,
        SourceRecordFieldCount::new(100),
    )
    .unwrap()
}
fn native(f: &shared::Fixture, instruments: Vec<InstrumentInstance>) -> ProjectDocument {
    let mut candidate = f.candidate.clone();
    candidate.instruments = instruments;
    candidate.allocation = f.allocation.candidate_snapshot(&f.authority).unwrap();
    candidate.validate(&f.assets).unwrap()
}
fn limits() -> ReportLimits {
    ReportLimits {
        entries: ReportEntries::new(100),
        encoded_bytes: ReportBytes::new(200_000),
        native_capture_bytes: ReportBytes::new(200_000),
        native_index_values: JsonValueCount::new(20_000),
        native_index_pointer_bytes: JsonPointerBytes::new(200_000),
    }
}
fn report(
    f: &shared::Fixture,
    converted: ConvertedSidechain,
    instruments: Vec<InstrumentInstance>,
) -> Value {
    let native = native(f, instruments);
    let catalogue = Catalogue::builtin().unwrap();
    let mut builder =
        ReportBuilder::new_v4(f.capture.clone(), &native, &catalogue, limits()).unwrap();
    converted.emit_report(&mut builder).unwrap();
    serde_json::from_str(builder.finish().unwrap().export_json()).unwrap()
}
#[test]
fn stable_zero_target_uses_retained_channel_pre_fader_and_reports_timing() {
    let f = shared::Fixture::new(r#"[{"id":8,"sidechain_source_id":0},{"id":0}]"#);
    let mut instruments = vec![instrument(&f, 0), instrument(&f, 8)];
    let converted = convert(&f, &instruments, 8);
    let tap = converted.tap().unwrap();
    assert_eq!(tap.owner, AudioTapOwner::Channel(owner(&f, 0).channel()));
    assert_eq!(tap.position, TapPosition::PreFader);
    assert!(!converted.saved_control_cycle_rejected());
    converted.apply_to(&mut instruments[1]).unwrap();
    let output = report(&f, converted, instruments).to_string();
    assert!(output.contains("v1_sidechain_previous_callback_timing"));
    assert!(output.contains("/instruments/1/performance/sidechain"));
    assert!(output.contains("/instruments/0/sidechain_source_id"));
    assert!(output.contains("source_type"));
}
#[test]
fn missing_null_bad_undeclared_ambiguous_and_omitted_targets_are_distinct() {
    for (rows, expected, omission) in [
        (r#"[{"id":8}]"#, "source_default", None),
        (r#"[{"id":8,"sidechain_source_id":null}]"#, "exact", None),
        (
            r#"[{"id":8,"sidechain_source_id":-1}]"#,
            "native_absence",
            Some("invalid_value"),
        ),
        (
            r#"[{"id":8,"sidechain_source_id":"0"}]"#,
            "native_absence",
            Some("invalid_value"),
        ),
        (
            r#"[{"id":8,"sidechain_source_id":18446744073709551616}]"#,
            "native_absence",
            Some("invalid_value"),
        ),
        (
            r#"[{"id":8,"sidechain_source_id":0}]"#,
            "native_absence",
            Some("invalid_identity"),
        ),
        (
            r#"[{"id":8,"sidechain_source_id":0},{"id":0},{"id":0}]"#,
            "native_absence",
            Some("invalid_identity"),
        ),
        (
            r#"[{"id":8,"sidechain_source_id":0},{"id":0}]"#,
            "native_absence",
            Some("dependent_omission"),
        ),
    ] {
        let f = shared::Fixture::new(rows);
        let instruments = vec![instrument(&f, 8)];
        let converted = convert(&f, &instruments, 8);
        assert_eq!(converted.tap(), None);
        let output = report(&f, converted, instruments).to_string();
        assert!(output.contains(expected), "{rows}: {output}");
        if let Some(reason) = omission {
            assert!(output.contains(reason), "{output}");
        }
        if omission.is_none() {
            assert!(!output.contains("\"kind\":\"omitted\""));
            if expected == "exact" {
                assert!(!output.contains("native_absence"));
            }
        }
        assert!(!output.contains("previous_callback"));
    }
}
#[test]
fn positional_self_and_cyclic_references_keep_authoring_intent() {
    let mut row = vec![Value::Null; 21];
    row[0] = json!(0);
    row[20] = json!(0);
    let f = shared::Fixture::new(&json!([row]).to_string());
    let mut instruments = vec![instrument(&f, 0)];
    let converted = convert(&f, &instruments, 0);
    assert!(converted.saved_control_cycle_rejected());
    converted.apply_to(&mut instruments[0]).unwrap();
    let output = report(&f, converted, instruments).to_string();
    assert!(output.contains("/instruments/0/20"));
    assert!(output.contains("v1_sidechain_cycle_rejected"));
    assert!(!output.contains("v1_sidechain_previous_callback_timing"));
    let f = shared::Fixture::new(
        r#"[{"id":8,"sidechain_source_id":0},{"id":0,"sidechain_source_id":8}]"#,
    );
    let mut instruments = vec![instrument(&f, 8), instrument(&f, 0)];
    for (index, id) in [8, 0].into_iter().enumerate() {
        let converted = convert(&f, &instruments, id);
        converted.apply_to(&mut instruments[index]).unwrap();
        assert!(converted.tap().is_some());
    }
    for id in [8, 0] {
        let converted = convert(&f, &instruments, id);
        assert_eq!(converted.saved_control_cycle_rejected(), id == 0);
        let output = report(&f, converted, instruments.clone()).to_string();
        assert_eq!(output.contains("v1_sidechain_cycle_rejected"), id == 0);
        assert_eq!(
            output.contains("v1_sidechain_previous_callback_timing"),
            id != 0
        );
    }
    let f = shared::Fixture::new(
        r#"[{"id":9,"sidechain_source_id":8},{"id":0,"sidechain_source_id":9},{"id":8,"sidechain_source_id":0}]"#,
    );
    let mut instruments = vec![instrument(&f, 8), instrument(&f, 0)];
    let converted = convert(&f, &instruments, 8);
    assert!(
        converted.saved_control_cycle_rejected(),
        "raw omitted owner remains in the source chain"
    );
    converted.apply_to(&mut instruments[0]).unwrap();
    assert!(
        report(&f, converted, instruments)
            .to_string()
            .contains("v1_sidechain_cycle_rejected")
    );
    for (rows, rejected) in [
        (
            r#"[{"id":1,"sidechain_source_id":2},{"id":2},{"id":2,"sidechain_source_id":3},{"id":3,"sidechain_source_id":1}]"#,
            true,
        ),
        (
            r#"[{"id":1,"sidechain_source_id":2},{"id":2,"sidechain_source_id":3},{"id":2},{"id":3,"sidechain_source_id":1}]"#,
            false,
        ),
    ] {
        let f = shared::Fixture::new(rows);
        let mut instruments = vec![instrument(&f, 1), instrument(&f, 3)];
        let converted = convert(&f, &instruments, 3);
        assert_eq!(converted.saved_control_cycle_rejected(), rejected);
        converted.apply_to(&mut instruments[1]).unwrap();
        let output = report(&f, converted, instruments).to_string();
        assert!(output.contains("v1_sidechain_duplicate_source_installation_unqualified"));
        assert!(!output.contains("v1_sidechain_cycle_rejected"));
        assert!(!output.contains("v1_sidechain_previous_callback_timing"));
    }
}
#[test]
fn construction_rejects_duplicate_wrong_owner_stale_batch_and_record_limits() {
    let mut f = shared::Fixture::new(r#"[{"id":8,"sidechain_source_id":0},{"id":0}]"#);
    let instruments = vec![instrument(&f, 8), instrument(&f, 0)];
    let call = |batch: &_, rows: &[InstrumentInstance], fields| {
        convert_instrument_sidechain(
            &f.owners,
            batch,
            &f.authority,
            LegacyId::new(8),
            rows,
            SourceRecordFieldCount::new(fields),
        )
    };
    assert!(
        call(
            &f.allocation,
            &[instruments[0].clone(), instruments[0].clone()],
            100
        )
        .is_err()
    );
    let mut changed = instruments.clone();
    changed[1].channel.id = instruments[0].channel.id;
    assert!(call(&f.allocation, &changed, 100).is_err());
    assert!(call(&f.authority.begin(), &instruments, 100).is_err());
    assert!(call(&f.allocation, &instruments, 1).is_err());
    assert!(call(&f.allocation, &instruments[1..], 100).is_err());
    let converted = convert(&f, &instruments, 8);
    let before = changed[1].clone();
    assert!(converted.apply_to(&mut changed[1]).is_err());
    assert_eq!(changed[1], before);
    let snapshot = f.authority.snapshot().clone();
    f.authority.restore(&snapshot).unwrap();
    assert!(matches!(
        convert_instrument_sidechain(
            &f.owners,
            &f.allocation,
            &f.authority,
            LegacyId::new(8),
            &instruments,
            SourceRecordFieldCount::new(100)
        ),
        Err(SidechainError::Reservation(
            ProjectReservationError::Allocation(
                synth_project_v2::identity::AllocationError::StaleBatch
            )
        ))
    ));
}
#[test]
fn final_report_rechecks_source_retained_set_target_roles_value_and_budget() {
    for failure in 0..5 {
        let f = shared::Fixture::new(r#"[{"id":8,"sidechain_source_id":0},{"id":0}]"#);
        let mut instruments = vec![instrument(&f, 8), instrument(&f, 0)];
        let converted = convert(&f, &instruments, 8);
        converted.apply_to(&mut instruments[0]).unwrap();
        match failure {
            0 => instruments[0].performance.sidechain = None,
            1 => {
                instruments.pop();
                instruments[0].performance.sidechain = None;
            }
            2 => {
                let first = instruments[0].channel.id;
                instruments[0].channel.id = instruments[1].channel.id;
                instruments[1].channel.id = first;
            }
            _ => (),
        }
        let native = native(&f, instruments);
        let foreign = shared::Fixture::new(r#"[{"id":8,"sidechain_source_id":0},{"id":0}]"#);
        let catalogue = Catalogue::builtin().unwrap();
        let mut budget = limits();
        if failure == 4 {
            budget.entries = ReportEntries::new(0);
        }
        let capture = if failure == 3 {
            foreign.capture
        } else {
            f.capture.clone()
        };
        let mut builder = ReportBuilder::new_v4(capture, &native, &catalogue, budget).unwrap();
        assert!(converted.emit_report(&mut builder).is_err());
        assert!(builder.finish().is_err());
    }
    // A previously omitted target cannot silently appear after the trace was made.
    let f = shared::Fixture::new(r#"[{"id":8,"sidechain_source_id":0},{"id":0}]"#);
    let converted = convert(&f, &[instrument(&f, 8)], 8);
    let native = native(&f, vec![instrument(&f, 8), instrument(&f, 0)]);
    let catalogue = Catalogue::builtin().unwrap();
    let mut builder =
        ReportBuilder::new_v4(f.capture.clone(), &native, &catalogue, limits()).unwrap();
    assert!(converted.emit_report(&mut builder).is_err());
    assert!(builder.finish().is_err());
}
