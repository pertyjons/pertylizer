use super::*;
use crate::conversion::{
    report::*,
    source::{JsonPointer, SourceDocument},
};
use synth_project_v2::identity::InstrumentId;

pub(super) struct RootFields {
    source: Arc<SourceDocument>,
    pub(super) rows: Vec<(JsonPointer, ReportAction)>,
    pub(super) anchors: Vec<(JsonPointer, ReportAction)>,
    pub(super) omitted_values: Vec<(JsonPointer, Omission)>,
}
impl RootFields {
    pub(super) fn emit(self, report: &mut ReportBuilder<'_>) -> Result<(), ReportError> {
        if !report.binds_source(&self.source) {
            return Err(ReportError::Source);
        }
        for (source, action) in self.anchors {
            report.record(source, action)?;
        }
        for (source, action) in self.rows {
            report.record_interpreted(source, action)?;
        }
        for (source, reason) in self.omitted_values {
            report.omit_interpreted_value(source, reason)?;
        }
        Ok(())
    }
}
fn normalized(
    path: &str,
    reason: Normalization,
    policy: &str,
) -> Result<ReportAction, ReportError> {
    Ok(ReportAction::Normalized {
        destination: ReportDestination::SnapshotField {
            field: SnapshotFieldPath::parse(path.into())?,
        },
        reason,
        policy: PolicyId::new(policy.into())?,
        evidence: None,
    })
}
pub(super) fn prepare(
    owners: &ReservedProjectOwners,
    allocation: &AllocationBatch,
    authority: &AllocationAuthority,
    candidate: &mut ProjectCandidate,
    fields: SourceRecordFieldCount,
) -> Result<RootFields, ProjectConversionError> {
    use ProjectConversionStage::RootFields as S;
    let source = owners.census().source();
    let root = at(
        S,
        ProjectSourceRecord::capture(
            source.clone(),
            JsonPointer::root(),
            ProjectRecordKind::Project,
            fields,
        ),
    )?;
    let mut rows = Vec::new();
    let mut anchors = Vec::new();
    let mut omitted_values = Vec::new();
    for key in ["file_type", "version"] {
        if let Some(field) = at(S, root.field(key))? {
            rows.push((
                field.path().clone(),
                ReportAction::Omitted {
                    // Consumed for source admission, but a V1 envelope tag has
                    // no authored field in the native document model.
                    reason: Omission::UnsupportedKind,
                },
            ));
        }
    }
    omitted_values.extend(
        root.unknown_fields()
            .cloned()
            .map(|path| (path, Omission::UnknownField)),
    );
    if let Some(song) = at(S, root.field("song"))?
        && !song.raw().starts_with(['{', '['])
    {
        omitted_values.push((song.path().clone(), Omission::InvalidTopology));
    }
    if let Some(song) =
        at(S, root.field("song"))?.filter(|field| field.raw().starts_with(['{', '[']))
    {
        let song = at(
            S,
            ProjectSourceRecord::capture(
                source.clone(),
                song.path().clone(),
                ProjectRecordKind::Song,
                fields,
            ),
        )?;
        omitted_values.extend(
            song.unknown_fields()
                .cloned()
                .map(|path| (path, Omission::UnknownField)),
        );
        for key in [
            "next_pattern_id",
            "next_track_id",
            "next_return_bus_id",
            "next_section_id",
            "next_note_graph_id",
            "next_mod_graph_id",
        ] {
            if let Some(field) = at(S, song.field(key))? {
                omitted_values.push((field.path().clone(), Omission::SourceIgnored));
            }
        }
    }
    for path in [
        "/seed",
        "/default_tuning",
        "/tunings",
        "/automation",
        "/master/id",
        "/master/effects/id",
    ] {
        anchors.push((
            root.path().clone(),
            at(
                S,
                normalized(
                    path,
                    Normalization::NativeDefault,
                    "native_generated_project_root_defaults_v1",
                ),
            )?,
        ));
    }
    anchors.push((
        root.path().clone(),
        ReportAction::Unqualified {
            owner: ReportOwner::Document,
            capability: at(
                S,
                CapabilityId::new("v1_project_execution_not_qualified".into()),
            )?,
        },
    ));
    let field = at(S, root.field("active_instrument_id"))?;
    let path = at(S, metadata::field_path(&root, "active_instrument_id"))?;
    let requested = field
        .as_ref()
        .and_then(|field| serde_json::from_str::<synth_core::InstrumentId>(field.raw()).ok());
    let mut used_fallback = false;
    let mut no_source_owner = false;
    let (focus, omission) = if let Some(requested) = requested {
        let mut resolved = at(
            S,
            owners.resolve(
                source,
                allocation,
                authority,
                ProjectOwnerKey::Instrument(requested),
            ),
        )?;
        if matches!(resolved, ReservedOwnerResolution::Undeclared) {
            resolved = match owners
                .census()
                .pools()
                .find(|(kind, _)| *kind == ProjectOwnerKind::Instrument)
                .and_then(|(_, pool)| pool.entries().first())
            {
                Some(entry) => {
                    used_fallback = true;
                    match entry.key() {
                        Some(key) => at(S, owners.resolve(source, allocation, authority, key))?,
                        None => ReservedOwnerResolution::Undeclared,
                    }
                }
                None => {
                    no_source_owner = true;
                    ReservedOwnerResolution::Undeclared
                }
            };
        }
        if no_source_owner {
            (None, None)
        } else {
            let (focus, mut omission) = resolve_focus(resolved, &candidate.instruments);
            if used_fallback && focus.is_none() {
                // The instrument producer reports the broken fallback owner's
                // identity. The saved selection depends on that unavailable owner.
                omission = Some(Omission::DependentOmission);
            }
            (focus, omission)
        }
    } else {
        (None, field.as_ref().map(|_| Omission::InvalidValue))
    };
    candidate.editor.focused_instrument = focus;
    if let Some(reason) = omission
        && field.is_some()
    {
        if field
            .as_ref()
            .is_some_and(|field| field.raw().starts_with(['{', '[']))
        {
            // No valid saved selection can be read from this compound input;
            // all of its contents are rejected, alongside the native absence.
            omitted_values.push((path.clone(), reason));
        } else {
            rows.push((path.clone(), ReportAction::Omitted { reason }));
        }
    }
    let focus_row = (
        path,
        at(
            S,
            normalized(
                "/editor/focused_instrument",
                if focus.is_some() || no_source_owner {
                    Normalization::SourceType
                } else if field.is_none() {
                    Normalization::NativeDefault
                } else {
                    Normalization::NativeAbsence
                },
                if no_source_owner {
                    "v1_project_saved_focus_empty_source_v1"
                } else if focus.is_some() {
                    if used_fallback {
                        "v1_project_focus_first_source_fallback_v1"
                    } else {
                        "v1_project_saved_focus_identity_remap_v1"
                    }
                } else if field.is_none() {
                    "native_missing_required_saved_focus_default_v1"
                } else {
                    "native_unavailable_saved_focus_absence_v1"
                },
            ),
        )?,
    );
    if field.is_some() {
        rows.push(focus_row);
    } else {
        anchors.push(focus_row);
    }
    Ok(RootFields {
        source: source.clone(),
        rows,
        anchors,
        omitted_values,
    })
}
fn resolve_focus(
    resolved: ReservedOwnerResolution<'_>,
    instruments: &[synth_project_v2::document::InstrumentInstance],
) -> (Option<InstrumentId>, Option<Omission>) {
    match resolved {
        ReservedOwnerResolution::Reserved(ReservedProjectOwner::Instrument(owner)) => {
            if instruments
                .iter()
                .any(|instrument| instrument.id == owner.instrument())
            {
                (Some(owner.instrument()), None)
            } else {
                (None, Some(Omission::DependentOmission))
            }
        }
        ReservedOwnerResolution::AbsentPool(_) | ReservedOwnerResolution::UnavailablePool(_) => {
            (None, Some(Omission::DependentOmission))
        }
        _ => (None, Some(Omission::InvalidIdentity)),
    }
}
