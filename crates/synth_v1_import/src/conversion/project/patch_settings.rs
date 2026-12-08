//! Shared patch settings and source-qualified insert order with explicit destinations.
use super::{
    ProjectOwnerKey, ProjectOwnerResolution, ProjectRecordKind, ProjectReservationError,
    ProjectSourceRecord, ReservedInstrumentOwner, ReservedOwnerResolution, ReservedProjectOwner,
    ReservedProjectOwners, SourceRecordError, SourceRecordFieldCount, metadata::field_path,
};
use crate::{
    authoring::{
        copy::legacy_modules::effects::LegacyEffectOrderCount, saved_modules::SavedModuleSourceKey,
    },
    conversion::{
        graph_parts::{GraphConversionError, GraphParts, InstrumentGraphTargets, ModuleResolution},
        report::{
            CapabilityId, Normalization, Omission, PolicyId, ReportAction, ReportBuilder,
            ReportDestination, ReportError, ReportOwner, SnapshotFieldPath,
        },
        source::{
            ConversionSourceKind, JsonPointer, SourceArrayError, SourceDocument,
            StandaloneSourceKind, bounded_array,
        },
    },
};
use std::{collections::BTreeSet, sync::Arc};
use synth_core::InstrumentId as LegacyInstrumentId;
use synth_project_v2::{
    authoring::{AllocationAuthority, AllocationBatch},
    document::InstrumentInstance,
    identity::NodeId,
    values::PreviewOctave,
};

#[derive(Debug, Clone, Copy)]
pub struct PatchSettingsLimits {
    pub fields: SourceRecordFieldCount,
    pub order: LegacyEffectOrderCount,
}
#[derive(Debug, thiserror::Error)]
pub enum PatchSettingsError {
    #[error(transparent)]
    Reservation(#[from] ProjectReservationError),
    #[error(transparent)]
    Record(#[from] SourceRecordError),
    #[error(transparent)]
    Graph(#[from] GraphConversionError),
    #[error(transparent)]
    Json(#[from] serde_json::Error),
    #[error("source must be an explicitly admitted standalone patch")]
    StandalonePatchRequired,
    #[error("source instrument has no unique reserved owner")]
    OwnerUnavailable,
    #[error("source instrument has no required patch record")]
    MissingPatch,
    #[error("source effect-order array exceeds its trusted row limit")]
    OrderLimit,
    #[error("patch settings do not match the supplied source graph or native owner")]
    Context,
}
#[derive(Debug)]
enum OrderRequest {
    Key(SavedModuleSourceKey),
    InvalidValue,
    InvalidIdentity,
}
#[derive(Debug)]
struct OrderEntry {
    path: JsonPointer,
    request: OrderRequest,
}
#[derive(Debug, Clone, Copy)]
enum RowOrigin {
    Source,
    DefaultAnchor,
    ProjectProjection,
}
#[derive(Debug)]
struct Row {
    origin: RowOrigin,
    path: JsonPointer,
    destination: Option<String>,
    disposition: Disposition,
}
#[derive(Debug, Clone, Copy)]
enum Disposition {
    Exact,
    Normalized(Normalization),
    Omitted(Omission),
    RejectedValue,
}
#[derive(Debug)]
#[must_use]
pub struct PreparedPatchSettings {
    owner: ReservedInstrumentOwner,
    fields: PreparedSettings,
}
#[derive(Debug)]
struct PreparedSettings {
    source: Arc<SourceDocument>,
    patch: JsonPointer,
    preview: PreviewOctave,
    missing_settings_default_tempo: bool,
    rows: Vec<Row>,
    order_path: JsonPointer,
    order_origin: RowOrigin,
    order_default: Option<Normalization>,
    requests: Vec<OrderEntry>,
}
#[derive(Debug)]
#[must_use]
pub struct ConvertedPatchSettings {
    owner: ReservedInstrumentOwner,
    fields: BoundSettings,
}
#[derive(Debug)]
struct BoundSettings {
    source: Arc<SourceDocument>,
    targets: InstrumentGraphTargets,
    preview: PreviewOctave,
    missing_settings_default_tempo: bool,
    order: Vec<NodeId>,
    effects: BTreeSet<NodeId>,
    rows: Vec<Row>,
}
impl PreparedPatchSettings {
    pub fn patch_path(&self) -> &JsonPointer {
        &self.fields.patch
    }
    pub const fn preview_octave(&self) -> PreviewOctave {
        self.fields.preview
    }
    pub const fn owner(&self) -> ReservedInstrumentOwner {
        self.owner
    }
    /// Bind only the graph pair reserved for this project owner.
    pub fn bind_graph(
        self,
        parts: &GraphParts,
    ) -> Result<ConvertedPatchSettings, PatchSettingsError> {
        if parts.bindings.targets() != Some(self.owner.graphs()) {
            return Err(PatchSettingsError::Context);
        }
        Ok(ConvertedPatchSettings {
            owner: self.owner,
            fields: self.fields.bind_graph(parts)?,
        })
    }
}
impl PreparedSettings {
    fn bind_graph(mut self, parts: &GraphParts) -> Result<BoundSettings, PatchSettingsError> {
        if !parts.bindings.binds_source(&self.source, &self.patch)
            || parts.voice.id
                != parts
                    .bindings
                    .targets()
                    .ok_or(PatchSettingsError::Context)?
                    .voice()
            || parts.effects.id
                != parts
                    .bindings
                    .targets()
                    .ok_or(PatchSettingsError::Context)?
                    .effects()
        {
            return Err(PatchSettingsError::Context);
        }
        let source_order: Vec<_> = parts
            .bindings
            .declaration_order()
            .iter()
            .filter(|binding| binding.graph() == parts.effects.id)
            .map(|binding| binding.node())
            .collect();
        let effects: BTreeSet<_> = source_order.iter().copied().collect();
        if effects.len() != source_order.len() || !matches_effects(&parts.effects, &effects) {
            return Err(PatchSettingsError::Context);
        }
        let mut order = Vec::new();
        let mut seen = BTreeSet::new();
        let mut completed_or_dropped = false;
        for entry in self.requests {
            let disposition = match entry.request {
                OrderRequest::InvalidValue => Disposition::Omitted(Omission::InvalidValue),
                OrderRequest::InvalidIdentity => Disposition::Omitted(Omission::InvalidIdentity),
                OrderRequest::Key(key) => {
                    match parts
                        .bindings
                        .resolve(&self.source, &self.patch, key.as_str())?
                    {
                        ModuleResolution::InvalidAddress => {
                            Disposition::Omitted(Omission::InvalidIdentity)
                        }
                        ModuleResolution::Undeclared => {
                            Disposition::Omitted(Omission::InvalidIdentity)
                        }
                        ModuleResolution::Omitted => {
                            Disposition::Omitted(Omission::DependentOmission)
                        }
                        ModuleResolution::Retained(binding)
                            if binding.graph() != parts.effects.id =>
                        {
                            Disposition::Omitted(Omission::InvalidTopology)
                        }
                        ModuleResolution::Retained(binding) => {
                            if !effects.contains(&binding.node()) {
                                return Err(PatchSettingsError::Context);
                            }
                            if seen.insert(binding.node()) {
                                let index = order.len();
                                order.push(binding.node());
                                self.rows.push(Row {
                                    origin: RowOrigin::Source,
                                    path: entry.path,
                                    destination: Some(format!("/channel/insert_order/{index}")),
                                    disposition: Disposition::Exact,
                                });
                                continue;
                            }
                            Disposition::Omitted(Omission::SourceIgnored)
                        }
                    }
                }
            };
            completed_or_dropped = true;
            self.rows.push(Row {
                origin: RowOrigin::Source,
                path: entry.path,
                destination: None,
                disposition,
            });
        }
        for node in source_order {
            if seen.insert(node) {
                order.push(node);
                completed_or_dropped = true;
            }
        }
        let disposition = match self.order_default {
            Some(reason) => Disposition::Normalized(reason),
            None if !completed_or_dropped => Disposition::Exact,
            None => Disposition::Normalized(Normalization::SourceSetter),
        };
        self.rows.push(Row {
            origin: self.order_origin,
            path: self.order_path,
            destination: Some("/channel/insert_order".to_owned()),
            disposition,
        });
        Ok(BoundSettings {
            source: self.source,
            targets: parts
                .bindings
                .targets()
                .ok_or(PatchSettingsError::Context)?,
            preview: self.preview,
            missing_settings_default_tempo: self.missing_settings_default_tempo,
            order,
            effects,
            rows: self.rows,
        })
    }
}
fn matches_effects(
    graph: &synth_project_v2::graph::GraphDefinition,
    expected: &BTreeSet<NodeId>,
) -> bool {
    graph.nodes.len() == expected.len()
        && graph
            .nodes
            .iter()
            .map(|node| node.id)
            .collect::<BTreeSet<_>>()
            == *expected
}
impl ConvertedPatchSettings {
    pub const fn preview_octave(&self) -> PreviewOctave {
        self.fields.preview
    }
    pub fn insert_order(&self) -> &[NodeId] {
        &self.fields.order
    }
    pub const fn owner(&self) -> ReservedInstrumentOwner {
        self.owner
    }
    fn matches_owner(&self, instrument: &InstrumentInstance) -> bool {
        instrument.id == self.owner.instrument()
            && instrument.patch.id == self.owner.patch()
            && instrument.channel.id == self.owner.channel()
            && instrument.patch.graph.id == self.owner.graphs().voice()
            && instrument.channel.inserts.id == self.owner.graphs().effects()
            && matches_effects(&instrument.channel.inserts, &self.fields.effects)
    }
    pub fn apply_to(&self, instrument: &mut InstrumentInstance) -> Result<(), PatchSettingsError> {
        if !self.matches_owner(instrument) {
            return Err(PatchSettingsError::Context);
        }
        instrument.performance.preview_octave = self.fields.preview;
        instrument
            .channel
            .insert_order
            .clone_from(&self.fields.order);
        Ok(())
    }
    pub fn emit_report(self, report: &mut ReportBuilder<'_>) -> Result<(), ReportError> {
        self.emit_checked(report)
            .map_err(|error| report.reject(error))
    }
    fn emit_checked(&self, report: &mut ReportBuilder<'_>) -> Result<(), ReportError> {
        if report.version() < 4 {
            return Err(ReportError::Version);
        }
        if !report.binds_source(&self.fields.source) {
            return Err(ReportError::Source);
        }
        let (index, instrument) = report
            .candidate()?
            .data()
            .instruments
            .iter()
            .enumerate()
            .find(|(_, instrument)| instrument.id == self.owner.instrument())
            .ok_or(ReportError::Destination)?;
        if !self.matches_owner(instrument)
            || instrument.performance.preview_octave != self.fields.preview
            || instrument.channel.insert_order != self.fields.order
        {
            return Err(ReportError::Destination);
        }
        self.fields.emit_rows(
            report,
            &format!("/instruments/{index}"),
            "v1_embedded_patch_settings_and_order_v1",
        )
    }
}
impl BoundSettings {
    fn matches_graphs(&self, instrument: &InstrumentInstance) -> bool {
        instrument.patch.graph.id == self.targets.voice()
            && instrument.channel.inserts.id == self.targets.effects()
            && matches_effects(&instrument.channel.inserts, &self.effects)
    }
    fn emit_rows(
        &self,
        report: &mut ReportBuilder<'_>,
        prefix: &str,
        policy: &str,
    ) -> Result<(), ReportError> {
        for row in &self.rows {
            if matches!(row.origin, RowOrigin::ProjectProjection) && !report.is_complete_project() {
                continue;
            }
            if matches!(row.disposition, Disposition::RejectedValue) {
                if report.is_complete_project() {
                    report.omit_interpreted_value(row.path.clone(), Omission::InvalidValue)?;
                }
                continue;
            }
            if let Disposition::Omitted(reason) = row.disposition
                && report.is_complete_project()
            {
                report.omit_interpreted_value(row.path.clone(), reason)?;
                continue;
            }
            let action = match row.disposition {
                Disposition::Omitted(reason) => ReportAction::Omitted { reason },
                disposition => {
                    let destination = ReportDestination::SnapshotField {
                        field: SnapshotFieldPath::parse(format!(
                            "{prefix}{}",
                            row.destination.as_ref().ok_or(ReportError::Destination)?
                        ))?,
                    };
                    match disposition {
                        Disposition::Exact => ReportAction::Exact { destination },
                        Disposition::Normalized(reason) => ReportAction::Normalized {
                            destination,
                            reason,
                            policy: PolicyId::new(policy.to_owned())?,
                            evidence: None,
                        },
                        Disposition::Omitted(_) | Disposition::RejectedValue => {
                            return Err(ReportError::Destination);
                        }
                    }
                }
            };
            if !report.is_complete_project()
                && matches!(
                    row.disposition,
                    Disposition::Normalized(Normalization::NativeDefault)
                )
            {
                report.rejected_compound(&row.path, "")?;
            }
            if report.is_complete_project() && matches!(row.origin, RowOrigin::DefaultAnchor) {
                report.record(row.path.clone(), action)?;
            } else {
                report.record_interpreted(row.path.clone(), action)?;
            }
        }
        Ok(())
    }
}
/// Prepared settings captured from an actual standalone patch root.
#[derive(Debug)]
#[must_use]
pub struct PreparedStandalonePatchSettings {
    fields: PreparedSettings,
}
#[derive(Debug)]
#[must_use]
pub struct ConvertedStandalonePatchSettings {
    fields: BoundSettings,
}
impl PreparedStandalonePatchSettings {
    pub fn bind_graph(
        self,
        parts: &GraphParts,
    ) -> Result<ConvertedStandalonePatchSettings, PatchSettingsError> {
        Ok(ConvertedStandalonePatchSettings {
            fields: self.fields.bind_graph(parts)?,
        })
    }
}
impl ConvertedStandalonePatchSettings {
    pub const fn preview_octave(&self) -> PreviewOctave {
        self.fields.preview
    }
    pub fn insert_order(&self) -> &[NodeId] {
        &self.fields.order
    }
    pub fn apply_to(&self, instrument: &mut InstrumentInstance) -> Result<(), PatchSettingsError> {
        if !self.fields.matches_graphs(instrument) {
            return Err(PatchSettingsError::Context);
        }
        instrument.performance.preview_octave = self.fields.preview;
        instrument
            .channel
            .insert_order
            .clone_from(&self.fields.order);
        Ok(())
    }
    pub fn emit_report(self, report: &mut ReportBuilder<'_>) -> Result<(), ReportError> {
        let result = self.emit_checked(report);
        result.map_err(|error| report.reject(error))
    }
    fn emit_checked(&self, report: &mut ReportBuilder<'_>) -> Result<(), ReportError> {
        if !report.binds_source(&self.fields.source) {
            return Err(ReportError::Source);
        }
        let instrument = report.target().standalone_instrument()?;
        if !self.fields.matches_graphs(instrument)
            || instrument.performance.preview_octave != self.fields.preview
            || instrument.channel.insert_order != self.fields.order
        {
            return Err(ReportError::Destination);
        }
        self.fields.emit_rows(
            report,
            "/content/instrument",
            "v1_standalone_patch_settings_and_order_v1",
        )?;
        report.record_interpreted(
            JsonPointer::root(),
            ReportAction::Unqualified {
                owner: ReportOwner::Document,
                capability: CapabilityId::new("v1_standalone_tempo_not_materialized".into())?,
            },
        )?;
        if self.fields.missing_settings_default_tempo {
            report.record_interpreted(
                JsonPointer::root(),
                ReportAction::Unqualified {
                    owner: ReportOwner::Document,
                    capability: CapabilityId::new(
                        "v1_standalone_missing_settings_default_120_bpm_not_materialized".into(),
                    )?,
                },
            )?;
        }
        Ok(())
    }
}
pub fn prepare_standalone_patch_settings(
    source: Arc<SourceDocument>,
    limits: PatchSettingsLimits,
) -> Result<PreparedStandalonePatchSettings, PatchSettingsError> {
    if source.kind() != ConversionSourceKind::Standalone(StandaloneSourceKind::Patch) {
        return Err(PatchSettingsError::StandalonePatchRequired);
    }
    let record = ProjectSourceRecord::capture(
        source.clone(),
        JsonPointer::root(),
        ProjectRecordKind::Patch,
        limits.fields,
    )?;
    Ok(PreparedStandalonePatchSettings {
        fields: prepare_settings(source, record, limits)?,
    })
}
/// Prepare source values before module binding. Invalid scalar settings repair
/// independently; every source order row is charged before reference filtering.
pub fn prepare_instrument_patch_settings(
    owners: &ReservedProjectOwners,
    allocation: &AllocationBatch,
    authority: &AllocationAuthority,
    source_id: LegacyInstrumentId,
    limits: PatchSettingsLimits,
) -> Result<PreparedPatchSettings, PatchSettingsError> {
    let source = owners.census().source();
    let key = ProjectOwnerKey::Instrument(source_id);
    let owner = match owners.resolve(source, allocation, authority, key)? {
        ReservedOwnerResolution::Reserved(ReservedProjectOwner::Instrument(owner)) => *owner,
        ReservedOwnerResolution::Reserved(_) => {
            return Err(ProjectReservationError::Invariant.into());
        }
        _ => return Err(PatchSettingsError::OwnerUnavailable),
    };
    let ProjectOwnerResolution::Unique(path) = owners
        .census()
        .resolve(source, key)
        .map_err(ProjectReservationError::from)?
    else {
        return Err(ProjectReservationError::Invariant.into());
    };
    let instrument = ProjectSourceRecord::capture(
        source.clone(),
        path.clone(),
        ProjectRecordKind::Instrument,
        limits.fields,
    )?;
    let patch = instrument
        .field("patch")?
        .ok_or(PatchSettingsError::MissingPatch)?;
    let patch = ProjectSourceRecord::capture(
        source.clone(),
        patch.path().clone(),
        ProjectRecordKind::Patch,
        limits.fields,
    )?;
    Ok(PreparedPatchSettings {
        owner,
        fields: prepare_settings(source.clone(), patch, limits)?,
    })
}
fn prepare_settings(
    source: Arc<SourceDocument>,
    patch: ProjectSourceRecord,
    limits: PatchSettingsLimits,
) -> Result<PreparedSettings, PatchSettingsError> {
    let settings_field = patch.field("settings")?;
    let anchor = field_path(&patch, "settings")?;
    let settings = match settings_field.as_ref() {
        None => None,
        Some(field) => match ProjectSourceRecord::capture(
            source.clone(),
            field.path().clone(),
            ProjectRecordKind::PatchSettings,
            limits.fields,
        ) {
            Ok(record) => Some(record),
            Err(SourceRecordError::Shape) => None,
            Err(error) => return Err(error.into()),
        },
    };
    let missing_whole = settings_field.is_none();
    let preview_field = settings
        .as_ref()
        .map(|record| record.field("octave_offset"))
        .transpose()?
        .flatten();
    let preview = preview_field
        .as_ref()
        .and_then(|field| serde_json::from_str::<i32>(field.raw()).ok());
    let preview_reason = if preview.is_some() {
        None
    } else if preview_field.is_none() && (settings.is_some() || missing_whole) {
        Some(Normalization::SourceDefault)
    } else {
        Some(Normalization::NativeDefault)
    };
    let mut rows = vec![Row {
        origin: if preview_field.is_some() {
            RowOrigin::Source
        } else {
            RowOrigin::DefaultAnchor
        },
        path: match &settings {
            Some(record) => field_path(record, "octave_offset")?,
            None => anchor.clone(),
        },
        destination: Some("/performance/preview_octave".to_owned()),
        disposition: preview_reason.map_or(Disposition::Exact, Disposition::Normalized),
    }];
    if let Some(field) = &preview_field
        && preview.is_none()
    {
        rows.push(Row {
            origin: RowOrigin::Source,
            path: field.path().clone(),
            destination: None,
            disposition: Disposition::RejectedValue,
        });
    }
    if settings.is_none()
        && let Some(field) = &settings_field
    {
        rows.push(Row {
            origin: RowOrigin::Source,
            path: field.path().clone(),
            destination: None,
            disposition: Disposition::RejectedValue,
        });
    }
    if let Some(record) = &settings {
        if record.is_empty() {
            for destination in ["/performance/preview_octave", "/channel/insert_order"] {
                rows.push(Row {
                    origin: RowOrigin::ProjectProjection,
                    path: record.path().clone(),
                    destination: Some(destination.into()),
                    disposition: Disposition::Normalized(Normalization::SourceDefault),
                });
            }
        }
        for key in ["master_volume", "bpm", "glide_time", "canvas_size"] {
            if let Some(field) = record.field(key)? {
                rows.push(Row {
                    origin: RowOrigin::Source,
                    path: field.path().clone(),
                    destination: None,
                    disposition: Disposition::Omitted(Omission::SourceIgnored),
                });
            }
        }
        rows.extend(record.unknown_fields().cloned().map(|path| Row {
            origin: RowOrigin::Source,
            path,
            destination: None,
            disposition: Disposition::Omitted(Omission::UnknownField),
        }));
    }
    let order_field = settings
        .as_ref()
        .map(|record| record.field("effect_chain_order"))
        .transpose()?
        .flatten();
    let order_origin = if order_field.is_some() {
        RowOrigin::Source
    } else {
        RowOrigin::DefaultAnchor
    };
    let order_path = match &settings {
        Some(record) => field_path(record, "effect_chain_order")?,
        None => anchor,
    };
    let mut order_default = if settings.is_none() && !missing_whole {
        Some(Normalization::NativeDefault)
    } else {
        Some(Normalization::SourceDefault)
    };
    let mut requests = Vec::new();
    if let Some(field) = order_field {
        if field.raw().starts_with('[') {
            let values =
                bounded_array(field.raw(), limits.order.get()).map_err(|error| match error {
                    SourceArrayError::Limit => PatchSettingsError::OrderLimit,
                    SourceArrayError::Json(error) => PatchSettingsError::Json(error),
                })?;
            order_default = None;
            for (index, raw) in values.iter().enumerate() {
                let request = match serde_json::from_str::<String>(raw.get()) {
                    Err(_) => OrderRequest::InvalidValue,
                    Ok(value) => match SavedModuleSourceKey::try_from(value) {
                        Ok(key) => OrderRequest::Key(key),
                        Err(_) => OrderRequest::InvalidIdentity,
                    },
                };
                requests.push(OrderEntry {
                    path: field.path().member(&index.to_string()),
                    request,
                });
            }
        } else {
            rows.push(Row {
                origin: RowOrigin::Source,
                path: field.path().clone(),
                destination: None,
                disposition: Disposition::RejectedValue,
            });
            order_default = Some(Normalization::NativeDefault);
        }
    }
    Ok(PreparedSettings {
        source,
        patch: patch.path().clone(),
        preview: PreviewOctave::new(preview.unwrap_or(0)),
        missing_settings_default_tempo: missing_whole,
        rows,
        order_path,
        order_origin,
        order_default,
        requests,
    })
}
