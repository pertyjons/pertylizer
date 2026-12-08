//! Source-qualified pooled references; absent native content never invents an owner.
use super::*;
use crate::authoring::saved_note_pool::LegacyNoteGraphKey;
use synth_project_v2::identity::GraphId;
#[derive(Clone, Copy)]
pub(super) enum Resolution {
    Absent,
    Retained(GraphId),
    Missing(Omission),
    Omitted(Omission),
}
impl Context<'_> {
    fn resolve_graph(
        &self,
        record: &ProjectSourceRecord,
    ) -> Result<Resolution, ProjectPatternsError> {
        let Some(key) = record
            .field("note_graph")?
            .and_then(|field| serde_json::from_str::<u32>(field.raw()).ok())
            .map(LegacyNoteGraphKey::new)
        else {
            return Ok(Resolution::Absent);
        };
        Ok(
            match self.owners.resolve(
                record.source(),
                self.allocation,
                self.authority,
                ProjectOwnerKey::NoteGraph(key),
            )? {
                ReservedOwnerResolution::Reserved(ReservedProjectOwner::NoteGraph(id)) => {
                    if self.graphs.iter().any(|graph| graph.id == *id) {
                        Resolution::Retained(*id)
                    } else {
                        Resolution::Omitted(Omission::DependentOmission)
                    }
                }
                ReservedOwnerResolution::Reserved(_) => return Err(ProjectPatternsError::Context),
                ReservedOwnerResolution::Ambiguous(_) => {
                    Resolution::Omitted(Omission::InvalidIdentity)
                }
                ReservedOwnerResolution::AbsentPool(_) => {
                    Resolution::Missing(Omission::InvalidIdentity)
                }
                ReservedOwnerResolution::UnavailablePool(_) => {
                    Resolution::Omitted(Omission::DependentOmission)
                }
                ReservedOwnerResolution::Undeclared => {
                    // An unreadable declaration cannot establish source absence.
                    let pool = self
                        .owners
                        .census()
                        .pools()
                        .find_map(|(kind, pool)| {
                            (kind == ProjectOwnerKind::NoteGraph).then_some(pool)
                        })
                        .ok_or(ProjectPatternsError::Context)?;
                    if pool.entries().iter().any(|entry| entry.key().is_none()) {
                        Resolution::Omitted(Omission::InvalidIdentity)
                    } else {
                        Resolution::Missing(Omission::InvalidIdentity)
                    }
                }
            },
        )
    }
    pub(super) fn note_binding(
        &self,
        state: &mut State,
        record: &ProjectSourceRecord,
        id: NoteId,
        destination: String,
    ) -> Result<Option<GraphId>, ProjectPatternsError> {
        let binding = self.resolve_graph(record)?;
        match binding {
            Resolution::Retained(graph) => {
                state.transfer_policy(
                    record,
                    "note_graph",
                    destination,
                    Some(Normalization::SourceType),
                    "v1_note_scope_reference_to_reserved_pool_v1".into(),
                )?;
                state.capability(
                    metadata::field_path(record, "note_graph")?,
                    id,
                    "v1_note_scope_execution_not_qualified",
                );
                Ok(Some(graph))
            }
            Resolution::Absent => {
                state.absent_block(record, "note_graph", destination)?;
                Ok(None)
            }
            Resolution::Missing(reason) | Resolution::Omitted(reason) => {
                state.rows.push(Row::Omitted(
                    metadata::field_path(record, "note_graph")?,
                    reason,
                ));
                state.transfer_policy(
                    record,
                    "note_graph",
                    destination,
                    Some(Normalization::NativeAbsence),
                    "native_unresolved_note_scope_reference_absence_v1".into(),
                )?;
                state.capability(
                    metadata::field_path(record, "note_graph")?,
                    id,
                    "v1_unresolved_note_scope_articulation_not_qualified",
                );
                Ok(None)
            }
        }
    }
    pub(super) fn pattern_binding(
        &self,
        state: &mut State,
        record: &ProjectSourceRecord,
        id: PatternId,
        destination: &str,
        rack: Option<&racks::Rack>,
    ) -> Result<Option<GraphId>, ProjectPatternsError> {
        let binding = self.resolve_graph(record)?;
        let target = format!("{destination}/note_graph");
        let active = match binding {
            Resolution::Retained(graph) => {
                state.transfer_policy(
                    record,
                    "note_graph",
                    target.clone(),
                    Some(Normalization::SourceType),
                    "v1_pattern_reference_to_reserved_pool_v1".into(),
                )?;
                Some(graph)
            }
            Resolution::Missing(reason) if rack.is_some() => {
                state.rows.push(Row::Omitted(
                    metadata::field_path(record, "note_graph")?,
                    reason,
                ));
                state.transfer_policy(
                    record,
                    "note_graph",
                    target.clone(),
                    Some(Normalization::SourceRepair),
                    "native_missing_note_graph_then_retired_rack_v1".into(),
                )?;
                state.capability(
                    metadata::field_path(record, "note_graph")?,
                    id,
                    "v1_missing_note_graph_late_resolution_not_preserved",
                );
                rack.map(|rack| rack.graph.id)
            }
            Resolution::Absent if rack.is_some() => {
                let (reason, policy) = match record.field("note_graph")? {
                    None => (
                        Normalization::SourceDefault,
                        "v1_pattern_source_absence_then_retired_rack_v1",
                    ),
                    Some(field) if field.raw() == "null" => (
                        Normalization::SourceType,
                        "v1_pattern_source_absence_then_retired_rack_v1",
                    ),
                    Some(_) => {
                        state.reject_field(record, "note_graph")?;
                        (
                            Normalization::SourceRepair,
                            "native_invalid_pattern_graph_absence_then_retired_rack_v1",
                        )
                    }
                };
                state.transfer_policy(
                    record,
                    "note_graph",
                    target.clone(),
                    Some(reason),
                    policy.into(),
                )?;
                rack.map(|rack| rack.graph.id)
            }
            Resolution::Absent => {
                state.absent_block(record, "note_graph", target.clone())?;
                None
            }
            Resolution::Missing(reason) | Resolution::Omitted(reason) => {
                state.rows.push(Row::Omitted(
                    metadata::field_path(record, "note_graph")?,
                    reason,
                ));
                state.transfer_policy(
                    record,
                    "note_graph",
                    target.clone(),
                    Some(Normalization::NativeAbsence),
                    "native_unavailable_pattern_graph_reference_absence_v1".into(),
                )?;
                None
            }
        };
        if let Some(rack) = rack {
            if active == Some(rack.graph.id) {
                state.transfer_policy(
                    record,
                    "processors",
                    target,
                    Some(Normalization::SourceType),
                    "v1_retired_rack_pattern_graph_binding_v1".into(),
                )?;
            } else {
                state.capability(
                    metadata::field_path(record, "processors")?,
                    id,
                    "v1_dormant_rack_kept_as_unbound_graph",
                );
                state.capability(
                    metadata::field_path(record, "processors")?,
                    id,
                    "v1_dormant_rack_fallback_not_native_bound",
                );
            }
        } else if active.is_none() {
            state.empty_relation(record, "processors", target, true)?;
        } else if let Some(field) = record.field("processors")? {
            let reason = if bounded_array(field.raw(), 0).is_ok() {
                Omission::SourceIgnored
            } else {
                Omission::InvalidValue
            };
            state.rows.push(Row::Omitted(field.path().clone(), reason));
        }
        Ok(active)
    }
}
impl State {
    pub(super) fn capability<I: PersistentId>(
        &mut self,
        source: JsonPointer,
        owner: I,
        capability: &'static str,
    ) {
        self.rows.push(Row::Capability(
            source,
            EntityIdentity::of(owner),
            capability,
        ));
    }
}
