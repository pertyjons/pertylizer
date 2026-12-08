//! Extracted curves, source occurrences and final-candidate report attachment.
use super::*;
use super::{
    automation_targets::prepare_patterns,
    external_targets::{Fixture, source},
};
use serde_json::{Value, json};
use synth_project_v2::{
    automation::{SongTick, TargetOwner},
    document::{ProjectDocument, Track},
    identity::{NodeId, PersistentId},
    sampling::UnitValue,
    timeline::{ClipTargetResolution, LoopMode, Placement},
};
fn lane(target: Value) -> Value {
    json!({"target":target,"points":[[0,0.25,"Linear"],[1920,0.75,"Step"]]})
}
fn input(version: &str, relative: bool) -> Value {
    let mut input = source(version);
    let mut lanes = vec![lane(json!({"Global":"MasterVolume"}))];
    if relative {
        lanes.extend([
            lane(json!({"Track":{"param":"Volume"}})),
            lane(json!({"Track":{"param":"Volume"}})),
        ]);
    }
    input["song"]["patterns"][0]["automation"] = Value::Array(lanes);
    input
}
fn limits() -> ProjectAutomationJoinLimits {
    ProjectAutomationJoinLimits {
        arrangement: ProjectArrangementLimits {
            fields: SourceRecordFieldCount::new(100),
            placements: LegacyArrangementCount::new(100),
        },
        clips: ProjectAutomationDerivedCount::new(100),
        tracks: ProjectAutomationDerivedCount::new(100),
        placements: ProjectAutomationDerivedCount::new(100),
    }
}
fn join(
    f: &mut Fixture,
    plans: ProjectPatternAutomationPlans,
    limits: ProjectAutomationJoinLimits,
) -> Result<PreparedProjectAutomation, ProjectAutomationJoinError> {
    prepare_project_automation(
        ProjectAutomationJoinContext {
            targets: ProjectAutomationTargetContext {
                owners: &f.owners,
                authority: &f.authority,
                candidate: &f.candidate,
                bindings: &f.bindings,
            },
            limits,
            assets: &f.assets,
        },
        plans,
        &mut f.allocation,
    )
}
fn install(f: &mut Fixture, prepared: PreparedProjectAutomation) -> ProjectAutomationTrace {
    f.candidate.automation_clips.extend(prepared.clips);
    f.candidate.tracks.extend(prepared.tracks);
    f.candidate.placements.extend(prepared.placements);
    prepared.trace
}
fn native(f: &Fixture) -> ProjectDocument {
    let mut data = f.candidate.clone();
    data.allocation = f.allocation.candidate_snapshot(&f.authority).unwrap();
    data.validate(&f.assets).unwrap()
}
fn report(f: &Fixture, native: &ProjectDocument, trace: ProjectPatternsTrace) -> ConversionReport {
    let catalogue = Catalogue::builtin().unwrap();
    let mut report =
        ReportBuilder::new_v4(f.capture.clone(), native, &catalogue, report_limits()).unwrap();
    trace.emit_report(&mut report).unwrap();
    let report = report.finish().unwrap();
    report.verify_candidate(native).unwrap();
    report
}
#[test]
fn extracted_lanes_create_independent_clips_and_copy_source_windows_without_flattening() {
    for version in ["1.0", "1.1"] {
        let mut f = Fixture::from_source(input(version, true));
        let patterns = prepare_patterns(&mut f);
        let prepared = join(&mut f, patterns.automation, limits()).unwrap();
        assert_eq!(prepared.clips.len(), 3);
        assert_eq!(prepared.tracks.len(), 1);
        assert_eq!(prepared.placements.len(), 6);
        for (index, placement) in prepared.placements.iter().enumerate() {
            let Placement::Automation(placement) = placement else {
                panic!("automation");
            };
            assert_eq!(placement.start.as_u64(), if index < 3 { 0 } else { 1920 });
            assert_eq!(
                placement.length_override.unwrap().as_u64(),
                if index < 3 { 1920 } else { 0 }
            );
            assert_eq!(
                placement.loop_mode,
                if index < 3 {
                    LoopMode::Repeat
                } else {
                    LoopMode::Clip
                }
            );
        }
        let trace = install(&mut f, prepared);
        let native = native(&f);
        assert!(
            native
                .data()
                .automation_clips
                .iter()
                .all(|clip| clip.lanes[0].points[1].at.as_u64() == 1920)
        );
        for placement in &native.data().placements {
            let Placement::Automation(placement) = placement else {
                continue;
            };
            let clip = native
                .data()
                .automation_clips
                .iter()
                .find(|clip| clip.id == placement.clip)
                .unwrap();
            assert!(matches!(
                native
                    .resolve_clip_target(placement.id, clip.lanes[0].id)
                    .unwrap(),
                ClipTargetResolution::Resolved(_)
            ));
        }
        let decoded: synth_project_v2::document::ProjectCandidate =
            serde_json::from_str(&serde_json::to_string(native.data()).unwrap()).unwrap();
        let decoded = decoded.validate(&f.assets).unwrap();
        let report = report(&f, &decoded, patterns.trace.with_automation(trace).unwrap());
        assert!(report.entries().any(|row|matches!(row.action(),ReportAction::Unqualified {capability,..} if capability.as_str()=="v1_automation_extraction_editing_association_not_preserved")));
    }
}
#[test]
fn unplaced_fixed_curves_get_generated_zero_occurrences_and_relative_curves_stay_unplaced() {
    let mut input = input("1.1", true);
    input["song"]["arrangement"] = json!([]);
    let mut f = Fixture::from_source(input);
    let patterns = prepare_patterns(&mut f);
    let prepared = join(&mut f, patterns.automation, limits()).unwrap();
    assert_eq!(prepared.clips.len(), 3);
    assert_eq!(prepared.placements.len(), 1);
    let trace = install(&mut f, prepared);
    let native = native(&f);
    let Placement::Automation(placement) = &native.data().placements[0] else {
        panic!("automation");
    };
    assert_eq!(placement.start.as_u64(), 0);
    assert_eq!(placement.length_override.unwrap().as_u64(), 0);
    let clip = native
        .data()
        .automation_clips
        .iter()
        .find(|clip| clip.id == placement.clip)
        .unwrap();
    assert!(matches!(
        native
            .resolve_clip_target(placement.id, clip.lanes[0].id)
            .unwrap(),
        ClipTargetResolution::Resolved(_)
    ));
    let report = report(&f, &native, patterns.trace.with_automation(trace).unwrap());
    assert!(report.entries().any(|row|matches!(row.action(),ReportAction::Unqualified {capability,..} if capability.as_str()=="native_generated_zero_length_automation_execution_not_qualified")));
}
#[test]
fn fixed_occurrences_survive_source_host_collisions_while_absent_hosts_are_explicit() {
    let mut input = input("1.1", false);
    let duplicate = input["song"]["tracks"][0].clone();
    input["song"]["tracks"]
        .as_array_mut()
        .unwrap()
        .push(duplicate);
    input["song"]["arrangement"][1]["track_id"] = json!(999);
    input["song"]["arrangement"].as_array_mut().unwrap().push(json!({"pattern_id":4,"track_id":1,"start":u64::MAX,"length_override":1,"loop_mode":"clip"}));
    let mut f = Fixture::from_source(input);
    let patterns = prepare_patterns(&mut f);
    assert_eq!(f.candidate.tracks.len(), 1);
    let prepared = join(&mut f, patterns.automation, limits()).unwrap();
    assert_eq!(prepared.placements.len(), 1);
    let trace = install(&mut f, prepared);
    let native = native(&f);
    let report = report(&f, &native, patterns.trace.with_automation(trace).unwrap());
    for (index, reason) in [
        (1, Omission::InvalidIdentity),
        (2, Omission::InvalidTopology),
    ] {
        assert!(report.entries().any(|row|row.path().as_str()==format!("/song/arrangement/{index}")&&matches!(row.action(),ReportAction::Omitted {reason:actual} if std::mem::discriminant(actual)==std::mem::discriminant(&reason))));
    }
}

#[test]
fn occurrence_absence_defaults_and_invalid_clocks_have_explicit_dispositions() {
    let mut source = input("1.1", false);
    source["song"]["arrangement"] = json!([
        {"pattern_id":4,"track_id":1,"start":0,"length_override":null,"loop_mode":"clip"},
        {"pattern_id":4,"track_id":1,"start":960},
        {"pattern_id":4,"track_id":1,"start":"bad"},
        {"pattern_id":4,"track_id":1},
        {"pattern_id":4,"track_id":1,"start":1920,"length_override":"bad"}
    ]);
    let mut f = Fixture::from_source(source);
    let patterns = prepare_patterns(&mut f);
    let prepared = join(&mut f, patterns.automation, limits()).unwrap();
    assert_eq!(prepared.placements.len(), 5);
    for (index, placement) in prepared.placements.iter().enumerate() {
        let Placement::Automation(placement) = placement else {
            panic!("automation");
        };
        assert!(placement.length_override.is_none());
        assert_eq!(
            placement.loop_mode,
            if index == 0 {
                LoopMode::Clip
            } else {
                LoopMode::Repeat
            }
        );
    }
    let trace = install(&mut f, prepared);
    let native = native(&f);
    let report = report(&f, &native, patterns.trace.with_automation(trace).unwrap());
    for key in ["length_override", "loop_mode"] {
        assert!(report.entries().any(|row| row.path().as_str()
            == format!("/song/arrangement/1/{key}")
            && matches!(
                row.action(),
                ReportAction::Normalized {
                    reason: Normalization::SourceDefault,
                    ..
                }
            )));
    }
    for (path, reason, expected_policy, expected_field) in [
        (
            "/song/arrangement/2/start",
            Normalization::NativeDefault,
            "native_automation_occurrence_start_zero_v1",
            "/placements/2/automation/start",
        ),
        (
            "/song/arrangement/3/start",
            Normalization::NativeDefault,
            "native_automation_occurrence_start_zero_v1",
            "/placements/3/automation/start",
        ),
        (
            "/song/arrangement/4/length_override",
            Normalization::NativeAbsence,
            "native_automation_occurrence_invalid_length_absence_v1",
            "/placements/4/automation/length_override",
        ),
    ] {
        assert!(report.entries().any(|row| row.path().as_str() == path
            && matches!(row.action(), ReportAction::Normalized { reason: actual, policy,
                destination: ReportDestination::SnapshotField { field }, .. }
                if *actual == reason && policy.as_str() == expected_policy
                    && field.as_str() == expected_field)));
    }
    for index in [2, 3, 4] {
        assert!(!report.entries().any(|row| row.path().as_str()
            == format!("/song/arrangement/{index}")
            && matches!(row.action(), ReportAction::Omitted { .. })));
    }
}

#[test]
fn unreadable_track_pools_and_relative_host_losses_name_the_actual_dependency() {
    for unreadable in [false, true] {
        let mut source = input("1.1", true);
        if unreadable {
            source["song"]["tracks"] = json!(null);
        } else {
            let duplicate = source["song"]["tracks"][0].clone();
            source["song"]["tracks"]
                .as_array_mut()
                .unwrap()
                .push(duplicate);
        }
        source["song"]["arrangement"]
            .as_array_mut()
            .unwrap()
            .push(json!({"pattern_id":4,"track_id":"bad","start":0}));
        let mut f = Fixture::from_source(source);
        let patterns = prepare_patterns(&mut f);
        let prepared = join(&mut f, patterns.automation, limits()).unwrap();
        assert_eq!(prepared.clips.len(), 3);
        assert_eq!(prepared.placements.len(), if unreadable { 1 } else { 2 });
        assert!(prepared.placements.iter().all(|placement| {
            match placement {
                Placement::Automation(placement) => prepared
                    .tracks
                    .iter()
                    .any(|track| track.id() == placement.track),
                Placement::Pattern(_) => false,
            }
        }));
        let trace = install(&mut f, prepared);
        let native = native(&f);
        let report = report(&f, &native, patterns.trace.with_automation(trace).unwrap());
        for index in 0..2 {
            assert!(report.entries().any(|row| row.path().as_str()
                == format!("/song/arrangement/{index}")
                && matches!(
                    row.action(),
                    ReportAction::Omitted {
                        reason: Omission::DependentOmission
                    }
                )));
        }
        if !unreadable {
            assert!(report.entries().any(|row|matches!(row.action(),ReportAction::Unqualified {capability,..} if capability.as_str()=="v1_automation_host_relative_placement_dependency_unrepresented")));
        }
        assert!(
            report
                .entries()
                .any(|row| row.path().as_str() == "/song/arrangement/2"
                    && matches!(
                        row.action(),
                        ReportAction::Omitted {
                            reason: Omission::InvalidIdentity
                        }
                    ))
        );
    }
}
#[test]
fn derived_limits_and_omitted_lane_ordinal_reuse_refuse_before_allocation() {
    for mode in 0..6 {
        let mut source = input("1.1", false);
        if mode == 5 {
            source["song"]["patterns"][0]["automation"][0]["target"] = json!({"Module":{"instrument":9,"module_type":"script","instance":4,"param_id":"Unknown"}});
        }
        let mut f = Fixture::from_source(source);
        let patterns = prepare_patterns(&mut f);
        let before = f.allocation.candidate_snapshot(&f.authority).unwrap();
        if mode == 5 {
            let omitted = prepare_project_automation_target(
                ProjectAutomationTargetContext {
                    owners: &f.owners,
                    authority: &f.authority,
                    candidate: &f.candidate,
                    bindings: &f.bindings,
                },
                &f.allocation,
                &patterns.automation,
                patterns.automation.lanes()[0].id(),
            )
            .unwrap();
            assert!(omitted.target().is_none());
            assert!(matches!(
                omitted.omission(),
                Some(Omission::InvalidIdentity)
            ));
        }
        let mut bounds = limits();
        match mode {
            0 => bounds.clips = ProjectAutomationDerivedCount::new(0),
            1 => bounds.tracks = ProjectAutomationDerivedCount::new(0),
            2 => bounds.placements = ProjectAutomationDerivedCount::new(0),
            3 => bounds.arrangement.placements = LegacyArrangementCount::new(0),
            _ => {
                let mut node = f.candidate.instruments[0].patch.graph.nodes[0].clone();
                node.id = NodeId::try_from(patterns.automation.lanes()[0].id().ordinal().as_u64())
                    .unwrap();
                f.candidate.instruments[0].patch.graph.nodes.push(node);
            }
        }
        let failed = join(&mut f, patterns.automation, bounds);
        if mode >= 4 {
            assert!(matches!(failed, Err(ProjectAutomationJoinError::Context)));
        } else {
            assert!(failed.is_err());
        }
        assert_eq!(
            before,
            f.allocation.candidate_snapshot(&f.authority).unwrap()
        );
    }
}
#[test]
fn joined_reports_reject_changed_values_owners_placements_and_wrong_lineage() {
    for mode in 0..6 {
        let mut f = Fixture::from_source(input("1.1", false));
        let base = f.candidate.clone();
        let patterns = prepare_patterns(&mut f);
        if mode == 4 {
            f.candidate = base;
            let other = prepare_patterns(&mut f);
            let prepared = join(&mut f, other.automation, limits()).unwrap();
            assert!(patterns.trace.with_automation(prepared.trace).is_err());
            continue;
        }
        let prepared = join(&mut f, patterns.automation, limits()).unwrap();
        let trace = install(&mut f, prepared);
        let trace = patterns.trace.with_automation(trace).unwrap();
        match mode {
            0 => f.candidate.automation_clips[0].lanes[0].points[0].value = UnitValue::MAX,
            1 => {
                let owner = f.candidate.instruments[0].channel.id;
                let Track::Automation(track) = f.candidate.tracks.last_mut().unwrap() else {
                    panic!("automation");
                };
                track.target = Some(TargetOwner::Channel(owner));
            }
            2 => {
                let Placement::Automation(placement) = &mut f.candidate.placements[0] else {
                    panic!("automation");
                };
                placement.start = SongTick::new(1);
            }
            5 => f.candidate.metadata.name.push('!'),
            _ => {}
        }
        let native = native(&f);
        let catalogue = Catalogue::builtin().unwrap();
        let mut bounds = report_limits();
        if mode == 3 {
            bounds.entries = ReportEntries::new(1);
        }
        let mut builder =
            ReportBuilder::new_v4(f.capture.clone(), &native, &catalogue, bounds).unwrap();
        assert!(trace.emit_report(&mut builder).is_err());
        assert!(builder.finish().is_err());
    }
}
