//! Authored project global scalars, independent of effect and root construction.
use super::{
    ProjectRecordKind, ProjectSourceRecord, SourceRecordError, SourceRecordFieldCount,
    metadata::field_path,
};
use crate::{
    conversion::{
        parameters::decimal_changed,
        report::{
            CapabilityId, Normalization, Omission, PolicyId, ReportAction, ReportBuilder,
            ReportDestination, ReportError, ReportOwner, SnapshotFieldPath,
        },
        source::{JsonPointer, SourceDocument},
    },
    document::ProjectCandidate,
    identity::BusId,
    values::{GlideTime, LinearGain},
};
use serde::{Serialize, de::DeserializeOwned};
use std::sync::Arc;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProjectGlobalControls {
    pub master_volume: LinearGain,
    pub default_glide: GlideTime,
}
#[derive(Debug, thiserror::Error)]
pub enum ProjectGlobalControlsError {
    #[error(transparent)]
    Record(#[from] SourceRecordError),
    #[error(transparent)]
    Json(#[from] serde_json::Error),
    #[error("global controls target a different master bus")]
    Context,
}
#[derive(Debug, Clone, Copy)]
enum Field {
    Volume,
    Glide,
}
impl Field {
    fn destination(self) -> &'static str {
        match self {
            Self::Volume => "/master/volume",
            Self::Glide => "/default_glide",
        }
    }
    fn capability(self) -> &'static str {
        match self {
            Self::Volume => "v1_master_volume_setter_ceiling_not_applied",
            Self::Glide => "v1_global_glide_setter_ceiling_not_applied",
        }
    }
}
#[derive(Debug, Clone, Copy)]
enum RowOrigin {
    Source,
    DefaultAnchor,
}
#[derive(Debug)]
struct Row {
    origin: RowOrigin,
    source: JsonPointer,
    field: Field,
    normalization: Option<Normalization>,
    zero: bool,
}
#[derive(Debug)]
struct Fields {
    source: Arc<SourceDocument>,
    record: Option<ProjectSourceRecord>,
    anchor: JsonPointer,
    anchor_origin: RowOrigin,
    inherited: Normalization,
    rows: Vec<Row>,
    omitted: Vec<(JsonPointer, Omission)>,
    unqualified: Vec<(JsonPointer, Field)>,
}
impl Fields {
    fn scalar<T: DeserializeOwned + Serialize>(
        &mut self,
        key: &str,
        field: Field,
        default: &str,
        setter: fn(f32) -> f32,
    ) -> Result<T, ProjectGlobalControlsError> {
        let input = self
            .record
            .as_ref()
            .map(|record| record.field(key))
            .transpose()?
            .flatten();
        let path = match self.record.as_ref() {
            Some(record) => field_path(record, key)?,
            None => self.anchor.clone(),
        };
        let raw = input.as_ref().map(|input| input.raw());
        // Observe the active V1 decoder before native admission. Some profiles
        // decode finite overflow tokens as infinity; only the bounded setter
        // result may then enter native data.
        let source = raw.and_then(|raw| serde_json::from_str::<f32>(raw).ok());
        let authored = raw.and_then(|raw| crate::values::parse_legacy_value::<T>(raw).ok());
        let typed = match source.filter(|value| value.is_finite()) {
            Some(value) => serde_json::from_str::<T>(&serde_json::to_string(&value)?).ok(),
            None => None,
        };
        let selected = authored.or(typed);
        let source_setter = selected.is_none() && source.is_some();
        let selected = match (selected, source) {
            (Some(value), _) => Some(value),
            (None, Some(value)) => {
                serde_json::from_str::<T>(&serde_json::to_string(&setter(value))?).ok()
            }
            _ => None,
        };
        let defaulted = selected.is_none();
        let value = match selected {
            Some(value) => value,
            None => serde_json::from_str(default)?,
        };
        let native: f32 = serde_json::from_str(&serde_json::to_string(&value)?)?;
        let numeric = raw
            .zip(source)
            .is_some_and(|(raw, value)| decimal_changed(raw, value));
        let origin = if input.is_some() {
            RowOrigin::Source
        } else if self.record.is_none() {
            self.anchor_origin
        } else {
            RowOrigin::DefaultAnchor
        };
        let mut add = |normalization, zero| {
            self.rows.push(Row {
                origin,
                source: path.clone(),
                field,
                normalization,
                zero,
            })
        };
        if numeric {
            add(Some(Normalization::SourceNumeric), false);
        }
        if defaulted {
            let reason = if raw.is_some() {
                Normalization::NativeDefault
            } else if self.record.is_some() {
                Normalization::SourceDefault
            } else {
                self.inherited
            };
            add(Some(reason), false);
        } else if source_setter {
            add(Some(Normalization::SourceSetter), false);
        } else if source.is_some_and(|source| source.to_bits() != native.to_bits()) {
            add(
                Some(Normalization::SourceType),
                source.is_some_and(|source| source == 0.0 && native == 0.0),
            );
        } else if !numeric {
            add(None, false);
        }
        if source.is_some_and(|source| setter(source) != native) {
            self.unqualified.push((path, field));
        }
        Ok(value)
    }
}
#[derive(Debug)]
#[must_use]
pub struct ConvertedProjectGlobalControls {
    source: Arc<SourceDocument>,
    master: BusId,
    values: ProjectGlobalControls,
    rows: Vec<Row>,
    omitted: Vec<(JsonPointer, Omission)>,
    unqualified: Vec<(JsonPointer, Field)>,
    empty_container: Option<JsonPointer>,
}
impl ConvertedProjectGlobalControls {
    pub const fn values(&self) -> &ProjectGlobalControls {
        &self.values
    }
    pub fn apply_to(
        &self,
        candidate: &mut ProjectCandidate,
    ) -> Result<(), ProjectGlobalControlsError> {
        if candidate.master.id != self.master {
            return Err(ProjectGlobalControlsError::Context);
        }
        candidate.master.volume = self.values.master_volume;
        candidate.default_glide = self.values.default_glide;
        Ok(())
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
        let native = report.candidate()?.data();
        if native.master.id != self.master
            || native.master.volume != self.values.master_volume
            || native.default_glide != self.values.default_glide
        {
            return Err(ReportError::Destination);
        }
        for row in self.rows {
            let destination = ReportDestination::SnapshotField {
                field: SnapshotFieldPath::parse(row.field.destination().into())?,
            };
            let action = match row.normalization {
                None => ReportAction::Exact { destination },
                Some(reason) => ReportAction::Normalized {
                    destination,
                    reason,
                    policy: PolicyId::new(
                        if row.zero {
                            "native_zero_canonicalization_v1"
                        } else {
                            "v1_project_global_controls_v1"
                        }
                        .into(),
                    )?,
                    evidence: None,
                },
            };
            match row.origin {
                RowOrigin::Source => report.record_interpreted(row.source, action)?,
                RowOrigin::DefaultAnchor => report.record(row.source, action)?,
            }
        }
        if report.is_complete_project()
            && let Some(path) = self.empty_container
        {
            for field in [Field::Volume, Field::Glide] {
                report.record_interpreted(
                    path.clone(),
                    ReportAction::Normalized {
                        destination: ReportDestination::SnapshotField {
                            field: SnapshotFieldPath::parse(field.destination().into())?,
                        },
                        reason: Normalization::SourceDefault,
                        policy: PolicyId::new("v1_project_global_controls_v1".into())?,
                        evidence: None,
                    },
                )?;
            }
        }
        for (path, reason) in self.omitted {
            report.omit_interpreted_value(path, reason)?;
        }
        for (path, field) in self.unqualified {
            report.record(
                path,
                ReportAction::Unqualified {
                    owner: match field {
                        Field::Volume => ReportOwner::entity(self.master),
                        Field::Glide => ReportOwner::Document,
                    },
                    capability: CapabilityId::new(field.capability().into())?,
                },
            )?;
        }
        Ok(())
    }
}
/// The enclosing fresh-root producer supplies the intended stable master ID.
/// Global effect fields are deliberately left for the complete carrier producer.
pub fn convert_project_global_controls(
    source: Arc<SourceDocument>,
    master: BusId,
    limit: SourceRecordFieldCount,
) -> Result<ConvertedProjectGlobalControls, ProjectGlobalControlsError> {
    let root = ProjectSourceRecord::capture(
        source.clone(),
        JsonPointer::root(),
        ProjectRecordKind::Project,
        limit,
    )?;
    let global = root.field("global")?;
    let anchor = field_path(&root, "global")?;
    let inherited = if global.is_none() {
        Normalization::SourceDefault
    } else {
        Normalization::NativeDefault
    };
    let record = if global
        .as_ref()
        .is_some_and(|field| field.raw().starts_with(['{', '[']))
    {
        Some(ProjectSourceRecord::capture(
            source.clone(),
            anchor.clone(),
            ProjectRecordKind::Global,
            limit,
        )?)
    } else {
        None
    };
    let empty_container = record
        .as_ref()
        .filter(|record| record.is_empty())
        .map(|record| record.path().clone());
    let mut fields = Fields {
        source: source.clone(),
        record,
        anchor,
        anchor_origin: if global.is_some() {
            RowOrigin::Source
        } else {
            RowOrigin::DefaultAnchor
        },
        inherited,
        rows: Vec::new(),
        omitted: Vec::new(),
        unqualified: Vec::new(),
    };
    let master_volume = fields.scalar("master_volume", Field::Volume, "0.8", |value| {
        value.clamp(0.0, 2.0)
    })?;
    let default_glide = fields.scalar("glide_time", Field::Glide, "0.0", |value| {
        value.clamp(0.0, 5.0)
    })?;
    if let Some(record) = &fields.record {
        if let Some(octave) = record.field("octave_offset")? {
            fields.omitted.push((
                octave.path().clone(),
                if serde_json::from_str::<i32>(octave.raw()).is_ok() {
                    Omission::SourceIgnored
                } else {
                    Omission::InvalidValue
                },
            ));
        }
        for path in record.unknown_fields() {
            fields.omitted.push((path.clone(), Omission::UnknownField));
        }
    }
    Ok(ConvertedProjectGlobalControls {
        source: fields.source,
        master,
        values: ProjectGlobalControls {
            master_volume,
            default_glide,
        },
        rows: fields.rows,
        omitted: fields.omitted,
        unqualified: fields.unqualified,
        empty_container,
    })
}
