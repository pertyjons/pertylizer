//! Best-effort authored transport; sections and complete Song admission are separate.
mod changes;
mod scalars;
use super::{
    ProjectRecordKind, ProjectSourceRecord, SourceRecordError, SourceRecordFieldCount,
    metadata::field_path,
};
use crate::conversion::{
    report::{
        CapabilityId, Normalization, Omission, PolicyId, ReportAction, ReportBuilder,
        ReportDestination, ReportError, ReportOwner, SnapshotFieldPath,
    },
    source::{JsonPointer, SourceDocument},
};
use std::sync::Arc;
use synth_project_v2::{document::ProjectCandidate, editor::EditorRowGrid, transport::Transport};

#[derive(Debug, Clone, Copy)]
#[must_use]
pub struct ProjectTransportChangeCount(usize);
impl ProjectTransportChangeCount {
    pub const fn new(value: usize) -> Self {
        Self(value)
    }
    pub const fn get(self) -> usize {
        self.0
    }
}
#[derive(Debug, Clone, Copy)]
pub struct ProjectTransportLimits {
    pub fields: SourceRecordFieldCount,
    pub tempo_changes: ProjectTransportChangeCount,
    pub meter_changes: ProjectTransportChangeCount,
}
#[derive(Debug, thiserror::Error)]
pub enum ProjectTransportError {
    #[error(transparent)]
    Record(#[from] SourceRecordError),
    #[error("raw transport changes exceed their trusted limit")]
    Limit,
    #[error(transparent)]
    Json(#[from] serde_json::Error),
    #[error(transparent)]
    Native(#[from] synth_project_v2::transport::TransportError),
    #[error(transparent)]
    Value(#[from] synth_project_v2::values::ValueError),
}
#[derive(Debug, Clone, PartialEq)]
pub struct ProjectTransportValues {
    /// Sections are supplied separately and are never applied by this producer.
    pub transport: Transport,
    pub row_grid: EditorRowGrid,
}
#[derive(Debug, Clone, Copy)]
enum Origin {
    Source,
    DefaultAnchor,
    ProjectProjection,
}
impl Origin {
    fn field(record: &ProjectSourceRecord, key: &str) -> Result<Self, ProjectTransportError> {
        Ok(if record.field(key)?.is_some() {
            Self::Source
        } else {
            Self::DefaultAnchor
        })
    }
}
#[derive(Debug)]
enum Event {
    Transfer {
        origin: Origin,
        source: JsonPointer,
        destination: String,
        reason: Option<Normalization>,
        policy: &'static str,
    },
    OmittedValue(JsonPointer, Omission),
    RejectedValue(JsonPointer),
    Unqualified(JsonPointer, &'static str),
}
#[derive(Debug)]
struct State {
    source: Arc<SourceDocument>,
    fields: SourceRecordFieldCount,
    events: Vec<Event>,
}
impl State {
    fn record(
        &self,
        path: &JsonPointer,
        kind: ProjectRecordKind,
    ) -> Result<Option<ProjectSourceRecord>, ProjectTransportError> {
        match ProjectSourceRecord::capture(self.source.clone(), path.clone(), kind, self.fields) {
            Ok(record) => Ok(Some(record)),
            Err(SourceRecordError::Shape | SourceRecordError::Missing) => Ok(None),
            Err(error) => Err(error.into()),
        }
    }
    fn transfer(
        &mut self,
        origin: Origin,
        source: JsonPointer,
        destination: &str,
        reason: Option<Normalization>,
        policy: &'static str,
    ) {
        self.events.push(Event::Transfer {
            origin,
            source,
            destination: destination.into(),
            reason,
            policy,
        });
    }
    fn field(
        &mut self,
        record: &ProjectSourceRecord,
        key: &str,
        destination: &str,
        reason: Option<Normalization>,
    ) -> Result<(), ProjectTransportError> {
        self.transfer(
            Origin::field(record, key)?,
            field_path(record, key)?,
            destination,
            reason,
            "v1_song_transport_values_v1",
        );
        Ok(())
    }
    fn unknown(&mut self, record: &ProjectSourceRecord) {
        self.events.extend(
            record
                .unknown_fields()
                .cloned()
                .map(|path| Event::OmittedValue(path, Omission::UnknownField)),
        );
    }
}
#[derive(Debug)]
#[must_use]
pub struct ConvertedProjectTransport {
    source: Arc<SourceDocument>,
    values: ProjectTransportValues,
    events: Vec<Event>,
}
impl ConvertedProjectTransport {
    #[cfg(test)]
    pub(super) fn remove_empty_projection_for_test(&mut self, path: &JsonPointer) {
        self.events.retain(|event| {
            !matches!(event,
            Event::Transfer { origin: Origin::ProjectProjection, source, .. } if source == path)
        });
    }
    pub const fn values(&self) -> &ProjectTransportValues {
        &self.values
    }
    pub fn apply_to(&self, candidate: &mut ProjectCandidate) {
        let value = &self.values.transport;
        candidate.transport.default_tempo = value.default_tempo;
        candidate.transport.default_meter = value.default_meter;
        candidate
            .transport
            .tempo_changes
            .clone_from(&value.tempo_changes);
        candidate
            .transport
            .meter_changes
            .clone_from(&value.meter_changes);
        candidate.transport.loop_region = value.loop_region;
        candidate.editor.row_grid = self.values.row_grid;
    }
    pub fn emit_report(self, report: &mut ReportBuilder<'_>) -> Result<(), ReportError> {
        self.emit_checked(report)
            .map_err(|error| report.reject(error))
    }
    fn emit_checked(self, report: &mut ReportBuilder<'_>) -> Result<(), ReportError> {
        if report.version() < 4 {
            return Err(ReportError::Version);
        }
        if !report.binds_source(&self.source) {
            return Err(ReportError::Source);
        }
        let actual = &report.candidate()?.data().transport;
        let expected = &self.values.transport;
        if actual.default_tempo != expected.default_tempo
            || actual.default_meter != expected.default_meter
            || actual.tempo_changes != expected.tempo_changes
            || actual.meter_changes != expected.meter_changes
            || actual.loop_region != expected.loop_region
            || report.candidate()?.data().editor.row_grid != self.values.row_grid
        {
            return Err(ReportError::Destination);
        }
        for event in self.events {
            let (path, action, origin) = match event {
                Event::Transfer {
                    origin,
                    source,
                    destination,
                    reason,
                    policy,
                } => {
                    if matches!(origin, Origin::ProjectProjection) && !report.is_complete_project()
                    {
                        continue;
                    }
                    let destination = ReportDestination::SnapshotField {
                        field: SnapshotFieldPath::parse(destination)?,
                    };
                    (
                        source,
                        match reason {
                            None => ReportAction::Exact { destination },
                            Some(reason) => ReportAction::Normalized {
                                destination,
                                reason,
                                policy: PolicyId::new(policy.into())?,
                                evidence: None,
                            },
                        },
                        origin,
                    )
                }
                Event::OmittedValue(path, reason) => {
                    report.omit_interpreted_value(path, reason)?;
                    continue;
                }
                Event::RejectedValue(path) => {
                    if report.is_complete_project() {
                        report.omit_interpreted_value(path, Omission::InvalidValue)?;
                    }
                    continue;
                }
                Event::Unqualified(path, capability) => (
                    path,
                    ReportAction::Unqualified {
                        owner: ReportOwner::Document,
                        capability: CapabilityId::new(capability.into())?,
                    },
                    Origin::DefaultAnchor,
                ),
            };
            match origin {
                Origin::Source | Origin::ProjectProjection => {
                    report.record_interpreted(path, action)?
                }
                Origin::DefaultAnchor => report.record(path, action)?,
            }
        }
        Ok(())
    }
}

pub fn convert_project_transport(
    source: Arc<SourceDocument>,
    limits: ProjectTransportLimits,
) -> Result<ConvertedProjectTransport, ProjectTransportError> {
    let root = ProjectSourceRecord::capture(
        source.clone(),
        JsonPointer::root(),
        ProjectRecordKind::Project,
        limits.fields,
    )?;
    let song_field = root.field("song")?;
    let song_path = song_field
        .as_ref()
        .map_or_else(|| root.path().member("song"), |field| field.path().clone());
    let mut state = State {
        source: source.clone(),
        fields: limits.fields,
        events: Vec::new(),
    };
    let song = match song_field {
        Some(field) => state.record(field.path(), ProjectRecordKind::Song)?,
        None => None,
    };
    let Some(song) = song else {
        let values = scalars::parent_defaults(&mut state, song_path)?;
        return Ok(ConvertedProjectTransport {
            source,
            values,
            events: state.events,
        });
    };
    let default_tempo = scalars::tempo(
        &mut state,
        &song,
        "default_tempo",
        "/transport/default_tempo",
    )?;
    let default_meter = scalars::meter(
        &mut state,
        &song,
        "default_time_signature",
        "/transport/default_meter",
    )?;
    let tempo_changes = changes::tempos(&mut state, &song, limits.tempo_changes)?;
    let meter_changes = changes::meters(&mut state, &song, limits.meter_changes)?;
    let loop_region = scalars::loop_region(&mut state, &song)?;
    let row_grid = scalars::row_grid(&mut state, &song)?;
    Ok(ConvertedProjectTransport {
        source,
        values: ProjectTransportValues {
            transport: Transport {
                default_tempo,
                default_meter,
                tempo_changes,
                meter_changes,
                loop_region,
                sections: Vec::new(),
            },
            row_grid,
        },
        events: state.events,
    })
}
