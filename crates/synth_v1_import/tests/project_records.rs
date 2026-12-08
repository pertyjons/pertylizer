//! Original record coordinates, absence and bounded unknown fields.

use std::sync::Arc;
use synth_project_v2::format::FormatReadLimits;
use synth_v1_import::conversion::project::*;
use synth_v1_import::conversion::source::{JsonPointer, SourceDocument};
use synth_v1_import::conversion::source::{JsonPointerBytes, JsonValueCount, SourceLimits};
fn source(fields: &str) -> Arc<SourceDocument> {
    Arc::new(
        SourceDocument::decode(
            Arc::from(format!(
                r#"{{"file_type":"project","version":"1.1",{fields}}}"#
            )),
            SourceLimits {
                envelope: FormatReadLimits::DEFAULT,
                values: JsonValueCount::new(1000),
                pointer_bytes: JsonPointerBytes::new(100_000),
            },
        )
        .unwrap(),
    )
}
fn pointer(value: &str) -> JsonPointer {
    JsonPointer::parse(value.to_owned()).unwrap()
}
#[test]
fn object_and_sequence_keep_exact_paths_lexemes_absence_and_unknown_values() {
    let source = source(
        r#""object":{"name":"\u00e5","email":null,"mystery/key":1e1000},"sequence":["\u00e5",null,"site","license",1e1000]"#,
    );
    let object = ProjectSourceRecord::capture(
        source.clone(),
        pointer("/object"),
        ProjectRecordKind::Author,
        SourceRecordFieldCount::new(3),
    )
    .unwrap();
    assert_eq!(object.shape(), SourceRecordShape::Object);
    assert_eq!(object.field("name").unwrap().unwrap().raw(), r#""\u00e5""#);
    assert_eq!(object.field("email").unwrap().unwrap().raw(), "null");
    assert!(object.field("website").unwrap().is_none());
    assert!(matches!(
        object.field("unregistered"),
        Err(SourceRecordError::Field)
    ));
    let unknown = object.unknown_fields().next().unwrap();
    assert_eq!(unknown.as_str(), "/object/mystery~1key");
    assert_eq!(source.value(unknown), Some("1e1000"));
    let sequence = ProjectSourceRecord::capture(
        source.clone(),
        pointer("/sequence"),
        ProjectRecordKind::Author,
        SourceRecordFieldCount::new(5),
    )
    .unwrap();
    assert_eq!(sequence.shape(), SourceRecordShape::Sequence);
    let field = sequence.field("name").unwrap().unwrap();
    assert_eq!(field.path().as_str(), "/sequence/0");
    assert_eq!(field.raw(), r#""\u00e5""#);
    assert_eq!(
        sequence.unknown_fields().next().unwrap().as_str(),
        "/sequence/4"
    );
    assert_eq!(
        source.value(sequence.unknown_fields().next().unwrap()),
        Some("1e1000")
    );
}
#[test]
fn limits_include_unknown_fields_and_missing_or_scalar_records_do_not_default() {
    let source = source(
        r#""object":{"name":"x","extra":null},"sequence":["x",null],"scalar":false,"empty":[]"#,
    );
    for path in ["/object", "/sequence"] {
        assert!(matches!(
            ProjectSourceRecord::capture(
                source.clone(),
                pointer(path),
                ProjectRecordKind::Author,
                SourceRecordFieldCount::new(1)
            ),
            Err(SourceRecordError::Limit)
        ));
    }
    assert!(matches!(
        ProjectSourceRecord::capture(
            source.clone(),
            pointer("/missing"),
            ProjectRecordKind::Author,
            SourceRecordFieldCount::new(0)
        ),
        Err(SourceRecordError::Missing)
    ));
    assert!(matches!(
        ProjectSourceRecord::capture(
            source.clone(),
            pointer("/scalar"),
            ProjectRecordKind::Author,
            SourceRecordFieldCount::new(0)
        ),
        Err(SourceRecordError::Shape)
    ));
    let empty = ProjectSourceRecord::capture(
        source,
        pointer("/empty"),
        ProjectRecordKind::Author,
        SourceRecordFieldCount::new(0),
    )
    .unwrap();
    assert!(empty.field("name").unwrap().is_none());
    assert_eq!(empty.unknown_fields().count(), 0);
}

#[test]
fn automation_records_keep_point_order_raw_values_and_positional_absence() {
    let source = source(
        r#""lane":{"target":{"Track":{"param":"Volume"}},"points":[{"tick":9,"value":1e1000,"curve":{"Exponential":127}},[2,-0.0,"Step"],[2]],"extra/key":false}"#,
    );
    let lane = ProjectSourceRecord::capture(
        source.clone(),
        pointer("/lane"),
        ProjectRecordKind::AutomationLane,
        SourceRecordFieldCount::new(3),
    )
    .unwrap();
    assert_eq!(
        lane.unknown_fields().next().unwrap().as_str(),
        "/lane/extra~1key"
    );
    for (index, tick) in ["9", "2", "2"].into_iter().enumerate() {
        let path = format!("/lane/points/{index}");
        let point = ProjectSourceRecord::capture(
            source.clone(),
            pointer(&path),
            ProjectRecordKind::AutomationPoint,
            SourceRecordFieldCount::new(3),
        )
        .unwrap();
        assert_eq!(point.field("tick").unwrap().unwrap().raw(), tick);
        if index == 0 {
            assert_eq!(point.field("value").unwrap().unwrap().raw(), "1e1000");
        } else if index == 1 {
            let value = point.field("value").unwrap().unwrap();
            assert_eq!(value.path().as_str(), "/lane/points/1/1");
            assert_eq!(value.raw(), "-0.0");
        } else {
            assert!(point.field("value").unwrap().is_none());
            assert!(point.field("curve").unwrap().is_none());
        }
    }
    assert!(matches!(
        ProjectSourceRecord::capture(
            source,
            pointer("/lane"),
            ProjectRecordKind::AutomationLane,
            SourceRecordFieldCount::new(2),
        ),
        Err(SourceRecordError::Limit)
    ));
}

fn automation_budget(lanes: usize, points: usize) -> SourceAutomationBudget {
    SourceAutomationBudget::new(SourceAutomationLimits {
        fields: SourceRecordFieldCount::new(10),
        lanes: SourceAutomationLaneCount::new(lanes),
        lanes_per_pattern: SourceAutomationLaneCount::new(10),
        points: SourceAutomationPointCount::new(points),
        points_per_lane: SourceAutomationPointCount::new(10),
    })
}

#[test]
fn raw_automation_limits_charge_invalid_targets_and_points_before_filtering_atomically() {
    let source = source(
        r#""pattern":{"automation":[false,{"target":false,"points":[null,[9,0.25,"Step"],[2,0.75,"Linear"]]}]}"#,
    );
    let pattern = ProjectSourceRecord::capture(
        source,
        pointer("/pattern"),
        ProjectRecordKind::Pattern,
        SourceRecordFieldCount::new(1),
    )
    .unwrap();
    for (lanes, points) in [(1, 3), (2, 2)] {
        let mut budget = automation_budget(lanes, points);
        assert!(matches!(
            capture_pattern_automation(&pattern, &mut budget),
            Err(SourceAutomationError::Limit)
        ));
        assert_eq!(budget.lanes().get(), 0);
        assert_eq!(budget.points().get(), 0);
    }
    let mut budget = automation_budget(2, 3);
    let SourceAutomationArray::Present { entries, .. } =
        capture_pattern_automation(&pattern, &mut budget).unwrap()
    else {
        panic!("expected source array");
    };
    assert_eq!(budget.lanes().get(), 2);
    assert_eq!(budget.points().get(), 3);
    assert!(entries[0].record().is_none());
    assert!(matches!(
        prepare_automation_points(&entries[0]),
        Err(SourceAutomationError::Context)
    ));
    let SourceAutomationArray::Present { entries, .. } = &entries[1].points() else {
        panic!("expected source points");
    };
    assert!(entries[0].record().is_none());
    assert_eq!(entries[0].path().as_str(), "/pattern/automation/1/points/0");
    for (point, tick) in entries[1..].iter().zip(["9", "2"]) {
        assert_eq!(
            point
                .record()
                .as_ref()
                .unwrap()
                .field("tick")
                .unwrap()
                .unwrap()
                .raw(),
            tick
        );
    }
    assert!(matches!(
        capture_pattern_automation(&pattern, &mut budget),
        Err(SourceAutomationError::Limit)
    ));
    assert_eq!(budget.lanes().get(), 2);
    assert_eq!(budget.points().get(), 3);
    let foreign = ProjectSourceRecord::capture(
        self::source(r#""pattern":{"automation":[]}"#),
        pointer("/pattern"),
        ProjectRecordKind::Pattern,
        SourceRecordFieldCount::new(10),
    )
    .unwrap();
    assert!(matches!(
        capture_pattern_automation(&foreign, &mut budget),
        Err(SourceAutomationError::Context)
    ));
    assert_eq!(budget.lanes().get(), 2);
    assert_eq!(budget.points().get(), 3);
}

#[test]
fn raw_automation_distinguishes_missing_invalid_empty_and_positional_containers() {
    let source = source(
        r#""missing":{},"invalid":{"automation":null},"empty":{"automation":[]},"positional":[1,"p","",960,[],[[false,null],[false,[]],[false]]]"#,
    );
    let mut budget = automation_budget(3, 0);
    for key in ["missing", "invalid", "empty", "positional"] {
        let pattern = ProjectSourceRecord::capture(
            source.clone(),
            pointer(&format!("/{key}")),
            ProjectRecordKind::Pattern,
            SourceRecordFieldCount::new(10),
        )
        .unwrap();
        let result = capture_pattern_automation(&pattern, &mut budget).unwrap();
        match (key, result) {
            ("missing", SourceAutomationArray::Missing) => {}
            ("invalid", SourceAutomationArray::Invalid(path)) => {
                assert_eq!(path.as_str(), "/invalid/automation");
            }
            ("empty", SourceAutomationArray::Present { entries, .. }) => {
                assert!(entries.is_empty());
            }
            ("positional", SourceAutomationArray::Present { path, entries }) => {
                assert_eq!(path.as_str(), "/positional/5");
                assert!(
                    matches!(&entries[0].points(), SourceAutomationArray::Invalid(path) if path.as_str() == "/positional/5/0/1")
                );
                assert!(
                    matches!(&entries[1].points(), SourceAutomationArray::Present { entries, .. } if entries.is_empty())
                );
                assert!(matches!(
                    &entries[2].points(),
                    SourceAutomationArray::Missing
                ));
            }
            _ => panic!("source container disposition changed"),
        }
    }
    assert_eq!(budget.lanes().get(), 3);
    assert_eq!(budget.points().get(), 0);
}

fn projected_points(points: &str) -> PreparedAutomationPoints {
    let source = source(&format!(
        r#""pattern":{{"automation":[{{"target":false,"points":{points}}}]}}"#
    ));
    let pattern = ProjectSourceRecord::capture(
        source,
        pointer("/pattern"),
        ProjectRecordKind::Pattern,
        SourceRecordFieldCount::new(10),
    )
    .unwrap();
    let SourceAutomationArray::Present { entries, .. } =
        capture_pattern_automation(&pattern, &mut automation_budget(10, 10)).unwrap()
    else {
        panic!("expected lanes");
    };
    prepare_automation_points(&entries[0]).unwrap()
}

#[test]
fn automation_point_collisions_have_no_winner_and_decreases_empty_only_the_points() {
    use synth_project_v2::automation::AutomationCurve;
    use synth_v1_import::conversion::report::Omission;
    let result = projected_points(
        r#"[[0,0.25,{"Step":null}],[1,0.5,"Linear"],[1,0.75,"SCurve"],[2,1.0,{"Exponential":-128}]]"#,
    );
    assert_eq!(
        result
            .points()
            .iter()
            .map(|p| p.at.as_u64())
            .collect::<Vec<_>>(),
        [0, 2]
    );
    assert_eq!(result.points()[0].curve, AutomationCurve::Step);
    assert!(matches!(result.points()[1].curve, AutomationCurve::Exponential(s) if s.as_i8() == 0));
    assert!(result.dispositions().iter().any(|event| matches!(event,
        AutomationPointDisposition::Transfer {
            source, field: AutomationPointField::CurveStrength,
            reason: Some(synth_v1_import::conversion::report::Normalization::NativeDefault), ..
        } if source.as_str() == "/pattern/automation/0/points/3/2/Exponential")));
    let omitted: Vec<_> = result
        .dispositions()
        .iter()
        .filter_map(|event| match event {
            AutomationPointDisposition::Omitted {
                source,
                reason: Omission::UnsupportedKind,
            } => Some(source.as_str()),
            _ => None,
        })
        .collect();
    assert_eq!(
        omitted,
        [
            "/pattern/automation/0/points/1",
            "/pattern/automation/0/points/2"
        ]
    );
    let decreased = projected_points(r#"[[10,0.25,"Step"],[5,0.5,"Linear"],[10,0.75,"SCurve"]]"#);
    assert!(decreased.points().is_empty());
    assert!(decreased.dispositions().iter().any(|event| matches!(event,
        AutomationPointDisposition::Omitted { source, reason: Omission::InvalidTopology }
        if source.as_str() == "/pattern/automation/0/points")));
    let empty = projected_points("[]");
    assert!(empty.dispositions().iter().any(|event| matches!(
        event,
        AutomationPointDisposition::Transfer {
            field: AutomationPointField::Points,
            reason: None,
            ..
        }
    )));
}

#[test]
fn automation_point_width_saturation_zero_and_curve_repairs_have_explicit_dispositions() {
    use synth_project_v2::automation::AutomationCurve;
    use synth_v1_import::conversion::report::{Normalization, Omission};
    let result = projected_points(
        r#"[[0,0.10000000000000002,"Linear"],[1,2.0,{"Step":5}],[2,-0.0,"SCurve"],[3,false,{"Exponential":127}],[4,0.5,{"Exponential":-127}]]"#,
    );
    assert_eq!(result.points().len(), 5);
    assert_eq!(result.points()[0].value.as_normalized().as_f32(), 0.1_f32);
    assert_eq!(result.points()[1].value.as_normalized().as_f32(), 1.0);
    assert_eq!(result.points()[1].curve, AutomationCurve::Step);
    assert_eq!(
        result.points()[2].value.as_normalized().as_f32().to_bits(),
        0.0_f32.to_bits()
    );
    assert_eq!(result.points()[3].value.as_normalized().as_f32(), 0.0);
    assert!(
        matches!(result.points()[3].curve, AutomationCurve::Exponential(s) if s.as_i8() == 127)
    );
    assert!(
        matches!(result.points()[4].curve, AutomationCurve::Exponential(s) if s.as_i8() == -127)
    );
    for (path, reason) in [
        (
            "/pattern/automation/0/points/0/1",
            Normalization::SourceNumeric,
        ),
        (
            "/pattern/automation/0/points/1/1",
            Normalization::SourceType,
        ),
        (
            "/pattern/automation/0/points/2/1",
            Normalization::SourceType,
        ),
        (
            "/pattern/automation/0/points/3/1",
            Normalization::NativeDefault,
        ),
    ] {
        assert!(result.dispositions().iter().any(|event| matches!(event,
            AutomationPointDisposition::Transfer { source, reason: Some(actual), .. }
            if source.as_str() == path && std::mem::discriminant(actual) == std::mem::discriminant(&reason))));
    }
    assert!(result.dispositions().iter().any(|event| matches!(event,
        AutomationPointDisposition::Omitted { source, reason: Omission::InvalidValue }
        if source.as_str() == "/pattern/automation/0/points/1/2/Step")));
}
