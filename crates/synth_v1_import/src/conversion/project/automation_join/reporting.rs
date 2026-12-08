use super::*;
impl ProjectAutomationTrace {
    pub(in crate::conversion::project) fn emit_report(
        self,
        report: &mut ReportBuilder<'_>,
    ) -> Result<(), ReportError> {
        if report.version() < 4 {
            return Err(ReportError::Version);
        }
        if !report.binds_source(&self.source) {
            return Err(ReportError::Source);
        }
        if report.candidate_digest()? != self.expected {
            return Err(ReportError::Destination);
        }
        for row in self.rows {
            match row {
                Row::Omitted(source, reason) => {
                    report.record_interpreted(source, ReportAction::Omitted { reason })?
                }
                Row::OmittedValue(source, reason) => {
                    report.omit_interpreted_value(source, reason)?
                }
                Row::Capability(source, owner, capability) => report.record(
                    source,
                    ReportAction::Unqualified {
                        owner: ReportOwner::Entity(owner),
                        capability: CapabilityId::new(capability.into())?,
                    },
                )?,
                Row::Field {
                    origin,
                    source,
                    destination,
                    reason,
                    policy,
                } => {
                    let field = destination.path(report.candidate()?.data())?;
                    let destination = ReportDestination::SnapshotField {
                        field: SnapshotFieldPath::parse(field)?,
                    };
                    let action = match reason {
                        None => ReportAction::Exact { destination },
                        Some(reason) => ReportAction::Normalized {
                            destination,
                            reason,
                            policy: PolicyId::new(policy.into())?,
                            evidence: None,
                        },
                    };
                    origin.emit(&source, report, action)?;
                }
            }
        }
        Ok(())
    }
}
impl Destination {
    fn path(self, native: &ProjectCandidate) -> Result<String, ReportError> {
        Ok(match self {
            Self::Clip(id, suffix) => format!(
                "/automation_clips/{}{suffix}",
                native
                    .automation_clips
                    .iter()
                    .position(|clip| clip.id == id)
                    .ok_or(ReportError::Destination)?
            ),
            Self::Track(id, suffix) => format!(
                "/tracks/{}/automation{suffix}",
                native
                    .tracks
                    .iter()
                    .position(|track| track.id() == id)
                    .ok_or(ReportError::Destination)?
            ),
            Self::Placement(id, suffix) => format!(
                "/placements/{}/automation{suffix}",
                native
                    .placements
                    .iter()
                    .position(|placement| placement.id() == id)
                    .ok_or(ReportError::Destination)?
            ),
        })
    }
}
pub(super) fn clip_rows(
    plan: &ExtractedProjectAutomationLane,
    id: ClipId,
    target: &RelativeTarget,
    rows: &mut Vec<Row>,
) -> Result<(), ProjectAutomationJoinError> {
    let source = plan.source().path();
    rows.push(Row::Field {
        origin: metadata::TransferOrigin::Source,
        source: source.clone(),
        destination: Destination::Clip(id, String::new()),
        reason: Some(Normalization::SourceType),
        policy: "v1_automation_extracted_clip_v1",
    });
    rows.push(Row::Field {
        origin: metadata::TransferOrigin::DefaultAnchor,
        source: source.clone(),
        destination: Destination::Clip(id, "/id".into()),
        reason: Some(Normalization::NativeDefault),
        policy: "v1_automation_fresh_clip_identity_v1",
    });
    rows.push(Row::Field {
        origin: metadata::TransferOrigin::DefaultAnchor,
        source: source.clone(),
        destination: Destination::Clip(id, "/lanes/0/id".into()),
        reason: Some(Normalization::NativeDefault),
        policy: "v1_automation_fresh_lane_identity_v1",
    });
    let record = plan
        .source()
        .record()
        .ok_or(ProjectAutomationJoinError::Context)?;
    for suffix in ["/name", "/description", "/node_slots"] {
        generated(
            rows,
            source,
            Destination::Clip(id, suffix.into()),
            "v1_automation_generated_clip_defaults_v1",
        );
    }
    let parent = source
        .parent()
        .and_then(|path| path.parent())
        .ok_or(ProjectAutomationJoinError::Context)?;
    let period = graph_field_path(
        record.source(),
        &parent,
        ProjectRecordKind::Pattern,
        "length",
    );
    let raw = record
        .source()
        .value(&period)
        .ok_or(ProjectAutomationJoinError::Context)?;
    rows.push(Row::Field {
        origin: metadata::TransferOrigin::Source,
        source: period,
        destination: Destination::Clip(id, "/length".into()),
        reason: serde_json::from_str::<u32>(raw)
            .is_err()
            .then_some(Normalization::SourceRepair),
        policy: "v1_automation_clip_period_native_width_v1",
    });
    rows.push(Row::Field {
        origin: metadata::TransferOrigin::Source,
        source: metadata::field_path(record, "target")?,
        destination: Destination::Clip(id, "/lanes/0/target".into()),
        reason: Some(Normalization::SourceType),
        policy: "v1_automation_extracted_target_v1",
    });
    rows.extend(
        record
            .unknown_fields()
            .cloned()
            .map(|path| Row::OmittedValue(path, Omission::UnknownField)),
    );
    if plan.relative().is_some() {
        let target = record
            .field("target")?
            .ok_or(ProjectAutomationJoinError::Context)?;
        let tag = ProjectSourceRecord::capture(
            record.source().clone(),
            target.path().clone(),
            ProjectRecordKind::ModTargetKind,
            plan.source().field_limit(),
        )?;
        let track = tag
            .field("Track")?
            .ok_or(ProjectAutomationJoinError::Context)?;
        let body = ProjectSourceRecord::capture(
            record.source().clone(),
            track.path().clone(),
            ProjectRecordKind::ModTrackTarget,
            plan.source().field_limit(),
        )?;
        rows.extend(
            body.unknown_fields()
                .cloned()
                .map(|path| Row::OmittedValue(path, Omission::UnknownField)),
        );
    }
    target_parameters(plan, id, target, rows)?;
    for event in plan.points().dispositions() {
        match event {
            AutomationPointDisposition::Omitted { source, reason } => {
                rows.push(Row::OmittedValue(source.clone(), *reason))
            }
            AutomationPointDisposition::Transfer {
                origin,
                source,
                point,
                field,
                reason,
                policy,
            } => {
                let suffix = match (point, field) {
                    (None, AutomationPointField::Points) => "/lanes/0/points".into(),
                    (Some(index), AutomationPointField::Time) => {
                        format!("/lanes/0/points/{index}/at")
                    }
                    (Some(index), AutomationPointField::Value) => {
                        format!("/lanes/0/points/{index}/value")
                    }
                    (Some(index), AutomationPointField::Curve) => {
                        format!("/lanes/0/points/{index}/curve")
                    }
                    (Some(index), AutomationPointField::CurveStrength) => {
                        format!("/lanes/0/points/{index}/curve/exponential")
                    }
                    _ => return Err(ProjectAutomationJoinError::Context),
                };
                rows.push(Row::Field {
                    origin: origin.transfer_origin(),
                    source: source.clone(),
                    destination: Destination::Clip(id, suffix),
                    reason: *reason,
                    policy,
                });
            }
        }
    }
    for capability in [
        "v1_automation_extraction_editing_association_not_preserved",
        "v1_automation_curve_evaluation_not_qualified",
        "v1_automation_parameter_denormalization_not_qualified",
        "v1_automation_endpoint_hold_not_qualified",
        "v1_automation_placement_window_not_qualified",
        "v1_automation_host_preview_gates_not_qualified",
        "v1_automation_writer_priority_and_dedup_not_qualified",
    ] {
        rows.push(Row::Capability(
            source.clone(),
            EntityIdentity::of(plan.id()),
            capability,
        ));
    }
    Ok(())
}

fn generated(
    rows: &mut Vec<Row>,
    source: &JsonPointer,
    destination: Destination,
    policy: &'static str,
) {
    rows.push(Row::Field {
        origin: metadata::TransferOrigin::DefaultAnchor,
        source: source.clone(),
        destination,
        reason: Some(Normalization::NativeDefault),
        policy,
    });
}
pub(super) fn track_rows(
    plan: &ExtractedProjectAutomationLane,
    id: TrackId,
    owner: &synth_project_v2::automation::TargetOwner,
    rows: &mut Vec<Row>,
) -> Result<(), ProjectAutomationJoinError> {
    let source = plan.source().path();
    for suffix in ["/id", "/metadata", "/enabled", "/automation"] {
        generated(
            rows,
            source,
            Destination::Track(id, suffix.into()),
            "v1_automation_generated_owner_track_defaults_v1",
        );
    }
    let record = plan
        .source()
        .record()
        .ok_or(ProjectAutomationJoinError::Context)?;
    rows.push(Row::Field {
        origin: metadata::TransferOrigin::Source,
        source: metadata::field_path(record, "target")?,
        destination: Destination::Track(id, "/target".into()),
        reason: Some(Normalization::SourceType),
        policy: "v1_automation_concrete_owner_track_binding_v1",
    });
    target_owner(plan, id, owner, rows)?;
    Ok(())
}
pub(super) fn placement_bindings(
    plan: &ExtractedProjectAutomationLane,
    occurrence: &occurrences::Occurrence,
    id: PlacementId,
    fixed: bool,
    rows: &mut Vec<Row>,
) -> Result<(), ProjectAutomationJoinError> {
    generated(
        rows,
        &occurrence.source,
        Destination::Placement(id, "/id".into()),
        "v1_automation_fresh_placement_identity_v1",
    );
    generated(
        rows,
        &occurrence.source,
        Destination::Placement(id, "/node_bindings".into()),
        "v1_automation_empty_node_bindings_v1",
    );
    rows.push(Row::Field {
        origin: metadata::TransferOrigin::Source,
        source: plan.source().path().clone(),
        destination: Destination::Placement(id, "/clip".into()),
        reason: Some(Normalization::SourceType),
        policy: "v1_automation_derived_clip_binding_v1",
    });
    let track = if fixed {
        metadata::field_path(
            plan.source()
                .record()
                .ok_or(ProjectAutomationJoinError::Context)?,
            "target",
        )?
    } else {
        graph_field_path(
            plan.source()
                .record()
                .ok_or(ProjectAutomationJoinError::Context)?
                .source(),
            &occurrence.source,
            ProjectRecordKind::PatternPlacement,
            "track_id",
        )
    };
    rows.push(Row::Field {
        origin: metadata::TransferOrigin::Source,
        source: track,
        destination: Destination::Placement(id, "/track".into()),
        reason: Some(Normalization::SourceType),
        policy: "v1_automation_occurrence_track_binding_v1",
    });
    if occurrence.order == occurrences::Order::Generated {
        for suffix in ["/start", "/length_override", "/loop_mode"] {
            generated(
                rows,
                &occurrence.source,
                Destination::Placement(id, suffix.into()),
                "v1_automation_generated_zero_window_v1",
            );
        }
    }
    Ok(())
}

fn project_field<T: serde::de::DeserializeOwned>(
    rows: &mut Vec<Row>,
    field: &SourceRecordField<'_>,
    destination: Destination,
) {
    for source in std::iter::once(field.path().clone()).chain(field.unit_variant_path::<T>()) {
        rows.push(Row::Field {
            origin: metadata::TransferOrigin::ProjectProjection,
            source,
            destination: destination.clone(),
            reason: Some(Normalization::SourceType),
            policy: "v1_automation_resolved_target_field_v1",
        });
    }
}
fn selected_target(
    plan: &ExtractedProjectAutomationLane,
) -> Result<(&'static str, ProjectSourceRecord), ProjectAutomationJoinError> {
    let record = plan
        .source()
        .record()
        .ok_or(ProjectAutomationJoinError::Context)?;
    let field = record
        .field("target")?
        .ok_or(ProjectAutomationJoinError::Context)?;
    let tag = ProjectSourceRecord::capture(
        record.source().clone(),
        field.path().clone(),
        ProjectRecordKind::ModTargetKind,
        plan.source().field_limit(),
    )?;
    let mut selected = None;
    for name in ["Global", "Instrument", "Track", "Module"] {
        if let Some(field) = tag.field(name)? {
            if selected.is_some() {
                return Err(ProjectAutomationJoinError::Context);
            }
            selected = Some((name, field.path().clone()));
        }
    }
    let (name, path) = selected.ok_or(ProjectAutomationJoinError::Context)?;
    let kind = match name {
        "Global" => return Ok((name, tag)),
        "Instrument" => ProjectRecordKind::ModInstrumentTarget,
        "Track" => ProjectRecordKind::ModTrackTarget,
        _ => ProjectRecordKind::ModModuleTarget,
    };
    Ok((
        name,
        ProjectSourceRecord::capture(
            record.source().clone(),
            path,
            kind,
            plan.source().field_limit(),
        )?,
    ))
}
fn target_parameters(
    plan: &ExtractedProjectAutomationLane,
    id: ClipId,
    target: &RelativeTarget,
    rows: &mut Vec<Row>,
) -> Result<(), ProjectAutomationJoinError> {
    use crate::authoring::saved_mod_pool::{
        LegacyModGlobalParameter, LegacyModInstrumentParameter, LegacyModTrackParameter,
    };
    use synth_project_v2::parameter_reference::ParameterSelector;
    let (name, record) = selected_target(plan)?;
    let suffix = match target {
        RelativeTarget::ThisTarget(ParameterSelector::Native(_)) => {
            "/lanes/0/target/this_target/native"
        }
        RelativeTarget::ThisTarget(ParameterSelector::Script(_)) => {
            "/lanes/0/target/this_target/script"
        }
        RelativeTarget::ThisTrackPerformanceMix(_) => "/lanes/0/target/this_track_performance_mix",
        RelativeTarget::ThisTrackPitch => "/lanes/0/target",
        _ => return Err(ProjectAutomationJoinError::Context),
    };
    let destination = Destination::Clip(id, suffix.into());
    let key = match name {
        "Global" => "Global",
        "Module" => "param_id",
        _ => "param",
    };
    let field = record
        .field(key)?
        .ok_or(ProjectAutomationJoinError::Context)?;
    match name {
        "Global" => project_field::<LegacyModGlobalParameter>(rows, &field, destination),
        "Instrument" => project_field::<LegacyModInstrumentParameter>(rows, &field, destination),
        "Track" => project_field::<LegacyModTrackParameter>(rows, &field, destination),
        _ => project_field::<String>(rows, &field, destination),
    }
    if plan.relative().is_some()
        && let Some(field) = record.field("track")?
    {
        project_field::<
            Option<
                crate::authoring::copy::legacy_modules::library::instruments::mixer::LegacyTrackKey,
            >,
        >(
            rows,
            &field,
            Destination::Clip(id, "/lanes/0/target".into()),
        );
    }
    Ok(())
}
fn target_owner(
    plan: &ExtractedProjectAutomationLane,
    id: TrackId,
    owner: &synth_project_v2::automation::TargetOwner,
    rows: &mut Vec<Row>,
) -> Result<(), ProjectAutomationJoinError> {
    use synth_project_v2::automation::TargetOwner;
    let (name, record) = selected_target(plan)?;
    let key = match owner {
        TargetOwner::Track(_) => "track",
        TargetOwner::Channel(_) => "channel",
        TargetOwner::Instance(_) => "instance",
        TargetOwner::Patch(_) => "patch",
        TargetOwner::Bus(_) => "bus",
        TargetOwner::Node(_) => "node",
    };
    let destination = Destination::Track(id, format!("/target/{key}"));
    let fields: &[&str] = match name {
        "Global" => &[],
        "Instrument" => &["instrument"],
        "Track" => &["track"],
        _ => &["instrument", "module_type", "instance"],
    };
    for name in fields {
        let field = record
            .field(name)?
            .ok_or(ProjectAutomationJoinError::Context)?;
        match *name {
            "module_type" => {
                project_field::<synth_core::ModuleType>(rows, &field, destination.clone())
            }
            "instrument" => {
                project_field::<synth_core::InstrumentId>(rows, &field, destination.clone())
            }
            "track" => project_field::<
                crate::authoring::copy::legacy_modules::library::instruments::mixer::LegacyTrackKey,
            >(rows, &field, destination.clone()),
            _ => project_field::<u16>(rows, &field, destination.clone()),
        }
    }
    Ok(())
}
