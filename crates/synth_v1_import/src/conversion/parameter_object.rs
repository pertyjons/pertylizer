//! Complete parameter-object conversion for the frozen reference-free kinds.
//! Parent converters supply validated module headers and trusted node bindings.
use super::{
    catalogue::{Module, ModuleProvenance},
    native_values::{
        NATIVE_DEFAULT_POLICY, NativeAssignment, NativeModuleValues, NativeValueError,
        RestoredField, SelectedValue, ValueOrigin, native_field_text,
    },
    parameters::{InterpretationError, InterpretedParameter},
    project::{ProjectRecordKind, graph_field_path, graph_record_fields},
    report::{
        CapabilityId, DiagnosticNumber, NativeFieldPath, Normalization, NumericEvidence, Omission,
        PolicyId, ReportAction, ReportBuilder, ReportDestination, ReportError, ReportOwner,
        ValueChangeReason,
    },
    source::{JsonPointer, SourceDocument},
};
use crate::authoring::{
    native_parameters::native_parameter_assignment, saved_parameters::LegacyParameterLookup,
};
use serde_json::value::RawValue;
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::Arc,
};
use synth_core::ModuleParam;
use synth_project_v2::{
    graph::NodeDefinition,
    identity::{GraphId, NodeId},
};

pub const SOURCE_DEFAULT_POLICY: &str = "frozen_v1_constructor_defaults_v1";
#[derive(Debug, Clone, Copy)]
#[must_use]
pub struct ParameterTarget {
    pub graph: GraphId,
    pub node: NodeId,
}
#[derive(Debug, thiserror::Error)]
pub enum ParameterObjectError {
    #[error("parameter source location or containing module record is invalid")]
    Location,
    #[error("Mod Grid parameter members exceed the trusted limit")]
    Limit,
    #[error(transparent)]
    Record(#[from] super::project::SourceRecordError),
    #[error(transparent)]
    Native(#[from] NativeValueError),
    #[error(transparent)]
    Json(#[from] serde_json::Error),
    #[error(transparent)]
    Report(#[from] ReportError),
}
#[derive(Debug)]
struct SourceStages {
    scalar: Option<f32>,
    numeric: bool,
    numeric_policy: &'static str,
    typed: bool,
    unknown_choice: bool,
    wire_repair_policy: Option<&'static str>,
}
#[derive(Debug)]
enum Event {
    Applied {
        path: JsonPointer,
        assignment: NativeAssignment,
        stages: SourceStages,
    },
    Invalid {
        path: JsonPointer,
        fields: Vec<RestoredField>,
        cause: InterpretationError,
    },
    Unknown(JsonPointer),
    InvalidContainer(JsonPointer),
    IgnoredGlobal(JsonPointer, Omission),
    IgnoredModGrid(JsonPointer, Omission),
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum DefaultOrigin {
    Creation,
    InvalidSource,
}
#[derive(Debug)]
struct DefaultField {
    path: JsonPointer,
    field: NativeFieldPath,
    origin: DefaultOrigin,
}
/// A stage-two node configuration and its complete parameter disposition trace.
/// No project references, allocation authority, publication or audio claim.
#[derive(Debug)]
#[must_use]
pub struct ConvertedParameters {
    definition: NodeDefinition,
    trace: ParameterTrace,
}
impl ConvertedParameters {
    pub fn definition(&self) -> &NodeDefinition {
        &self.definition
    }
    pub fn into_parts(self) -> (NodeDefinition, ParameterTrace) {
        (self.definition, self.trace)
    }
}
#[derive(Debug)]
#[must_use]
pub struct ParameterTrace {
    source: Arc<SourceDocument>,
    target: ParameterTarget,
    provenance: ModuleProvenance,
    expected: NodeDefinition,
    anchor: JsonPointer,
    events: Vec<Event>,
    defaults: Vec<DefaultField>,
    empty_parameters: Option<JsonPointer>,
    context: ParameterContext,
    snapshot_prefix: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ParameterContext {
    Legacy(LegacyParameterLookup),
    ModGrid,
    ModGridUnhosted,
}
impl ParameterContext {
    const fn is_mod_grid(self) -> bool {
        matches!(self, Self::ModGrid | Self::ModGridUnhosted)
    }
    const fn is_unhosted(self) -> bool {
        matches!(self, Self::ModGridUnhosted)
    }
}
impl From<LegacyParameterLookup> for ParameterContext {
    fn from(value: LegacyParameterLookup) -> Self {
        Self::Legacy(value)
    }
}
#[derive(Debug, Clone, Copy)]
pub struct ModGridParameterLimits {
    pub fields: super::project::SourceRecordFieldCount,
    pub entries: crate::authoring::saved_mod_pool::LegacyModParameterCount,
}
/// Convert exact-ID, direct-f32 requests from a bounded Mod Grid ModuleNode record.
/// The source kind must match the catalogue. The parent owns discriminator, seed,
/// trusted node binding and resource joins. Short sequences use the profile's
/// defaults at their existing record anchor. Non-voice kinds retain native config
/// with explicit unhosted catalogue-law policies and native initialization defaults.
/// This scalar step does not admit a graph or qualify execution.
pub fn convert_mod_grid_parameters(
    source: Arc<SourceDocument>,
    record: JsonPointer,
    target: ParameterTarget,
    module: Module<'_>,
    limits: ModGridParameterLimits,
) -> Result<ConvertedParameters, ParameterObjectError> {
    let location = mod_grid_location(&source, record, module, limits)?;
    let values = NativeModuleValues::new(target.node, module)?;
    convert_with_values(
        source,
        location,
        target,
        module,
        if module.kind().is_voice_module() {
            ParameterContext::ModGrid
        } else {
            ParameterContext::ModGridUnhosted
        },
        values,
        &BTreeSet::new(),
    )
}

fn mod_grid_location(
    source: &Arc<SourceDocument>,
    record: JsonPointer,
    module: Module<'_>,
    limits: ModGridParameterLimits,
) -> Result<ParameterLocation, ParameterObjectError> {
    let body = super::project::ProjectSourceRecord::capture(
        source.clone(),
        record.clone(),
        ProjectRecordKind::ModModule,
        limits.fields,
    )
    .map_err(|error| match error {
        super::project::SourceRecordError::Missing | super::project::SourceRecordError::Shape => {
            ParameterObjectError::Location
        }
        error => ParameterObjectError::Record(error),
    })?;
    if body
        .field("module_type")?
        .and_then(|field| serde_json::from_str::<synth_core::ModuleType>(field.raw()).ok())
        != Some(module.kind())
    {
        return Err(ParameterObjectError::Location);
    }
    let path = graph_field_path(source, &record, ProjectRecordKind::ModModule, "params");
    if source
        .value(&path)
        .is_some_and(|raw| raw.starts_with(['{', '[']))
    {
        let _bounded = super::project::ProjectSourceRecord::capture(
            source.clone(),
            path.clone(),
            ProjectRecordKind::RackUnknown,
            super::project::SourceRecordFieldCount::new(limits.entries.get()),
        )
        .map_err(|error| match error {
            super::project::SourceRecordError::Limit => ParameterObjectError::Limit,
            error => ParameterObjectError::Record(error),
        })?;
    }
    let positional_owner = (body.shape() == super::project::SourceRecordShape::Sequence
        && body.field("params")?.is_none())
    .then_some(record);
    Ok(ParameterLocation {
        path,
        positional_owner,
    })
}

pub(crate) fn checked_mod_grid_parameter_path(
    source: &Arc<SourceDocument>,
    record: JsonPointer,
    module: Module<'_>,
    limits: ModGridParameterLimits,
) -> Result<JsonPointer, ParameterObjectError> {
    Ok(mod_grid_location(source, record, module, limits)?.path)
}

pub(crate) fn convert_mod_grid_sampler_scalars(
    source: Arc<SourceDocument>,
    record: JsonPointer,
    target: ParameterTarget,
    module: Module<'_>,
    map: synth_project_v2::identity::SampleMapId,
    excluded: &BTreeSet<String>,
    limits: ModGridParameterLimits,
) -> Result<ConvertedParameters, ParameterObjectError> {
    let location = mod_grid_location(&source, record, module, limits)?;
    let values = NativeModuleValues::sampler(target.node, module, map)?;
    convert_with_values(
        source,
        location,
        target,
        module,
        ParameterContext::ModGrid,
        values,
        excluded,
    )
}

/// `path` names the module's parameters member. The parent converter owns header,
/// source identity/discriminator/topology validation and supplies this binding.
pub fn convert_parameters(
    source: Arc<SourceDocument>,
    path: JsonPointer,
    target: ParameterTarget,
    module: Module<'_>,
    lookup: LegacyParameterLookup,
) -> Result<ConvertedParameters, ParameterObjectError> {
    let values = NativeModuleValues::new(target.node, module)?;
    convert_with_values(
        source,
        ParameterLocation {
            path,
            positional_owner: None,
        },
        target,
        module,
        lookup.into(),
        values,
        &BTreeSet::new(),
    )
}

// Only containing module converters may authorize the missing positional field.
// The public path API retains its existing rejection of missing array elements.
struct ParameterLocation {
    path: JsonPointer,
    positional_owner: Option<JsonPointer>,
}
impl ParameterLocation {
    fn module(
        source: &SourceDocument,
        record: JsonPointer,
        module: Module<'_>,
    ) -> Result<Self, ParameterObjectError> {
        let raw = source
            .value(&record)
            .ok_or(ParameterObjectError::Location)?;
        let fields = graph_record_fields(raw, ProjectRecordKind::Module)
            .ok_or(ParameterObjectError::Location)?;
        if fields
            .get("type")
            .and_then(|raw| serde_json::from_str::<synth_core::ModuleType>(raw.get()).ok())
            != Some(module.kind())
        {
            return Err(ParameterObjectError::Location);
        }
        let path = graph_field_path(source, &record, ProjectRecordKind::Module, "parameters");
        let positional_owner =
            (raw.starts_with('[') && source.value(&path).is_none()).then_some(record);
        Ok(Self {
            path,
            positional_owner,
        })
    }
}
pub(crate) fn convert_module_parameters(
    source: Arc<SourceDocument>,
    record: JsonPointer,
    target: ParameterTarget,
    module: Module<'_>,
    lookup: LegacyParameterLookup,
) -> Result<ConvertedParameters, ParameterObjectError> {
    let location = ParameterLocation::module(&source, record, module)?;
    let values = NativeModuleValues::new(target.node, module)?;
    convert_with_values(
        source,
        location,
        target,
        module,
        lookup.into(),
        values,
        &BTreeSet::new(),
    )
}

/// Resource replay supplies the final checked map and exact handled keys. All
/// remaining scalar/default/unknown behavior uses the qualified common producer.
pub(crate) fn convert_sampler_scalars(
    source: Arc<SourceDocument>,
    record: JsonPointer,
    target: ParameterTarget,
    module: Module<'_>,
    map: synth_project_v2::identity::SampleMapId,
    excluded: &BTreeSet<String>,
) -> Result<ConvertedParameters, ParameterObjectError> {
    let location = ParameterLocation::module(&source, record, module)?;
    let values = NativeModuleValues::sampler(target.node, module, map)?;
    convert_with_values(
        source,
        location,
        target,
        module,
        LegacyParameterLookup::Patch.into(),
        values,
        excluded,
    )
}
fn convert_with_values(
    source: Arc<SourceDocument>,
    location: ParameterLocation,
    target: ParameterTarget,
    module: Module<'_>,
    lookup: ParameterContext,
    values: NativeModuleValues,
    excluded: &BTreeSet<String>,
) -> Result<ConvertedParameters, ParameterObjectError> {
    if source.version() != module.provenance().version() {
        return Err(NativeValueError::SourceContext.into());
    }
    let ParameterLocation {
        path,
        positional_owner,
    } = location;
    let raw = source.value(&path);
    let missing_positional = raw.is_none() && !source.missing_member(&path);
    let path = if missing_positional {
        let parent = positional_owner.ok_or(ParameterObjectError::Location)?;
        if !source
            .value(&parent)
            .is_some_and(|value| value.starts_with('['))
            || super::project::graph_field_path(
                &source,
                &parent,
                if lookup.is_mod_grid() {
                    ProjectRecordKind::ModModule
                } else {
                    ProjectRecordKind::Module
                },
                if lookup.is_mod_grid() {
                    "params"
                } else {
                    "parameters"
                },
            ) != path
        {
            return Err(ParameterObjectError::Location);
        }
        // Missing positional parameters select the profile's constructor defaults;
        // unhosted initialization is native. Use the real record as the anchor.
        parent
    } else {
        path
    };
    let mut values = values;
    let baseline = values.constructor_json().clone();
    let mut events = Vec::new();
    let mut touched = BTreeSet::new();
    let mut empty_parameters = None;
    let invalid_object = raw.is_some_and(|value| !value.starts_with('{'));
    if invalid_object {
        if lookup.is_unhosted() {
            events.push(Event::IgnoredModGrid(path.clone(), Omission::InvalidValue));
        } else {
            events.push(Event::InvalidContainer(path.clone()));
        }
    }
    if let Some(raw) = raw.filter(|_| !invalid_object) {
        // V1 ModuleState stores BTreeMap<String, ParamValue>. RawValue retains
        // unknown numbers without serde feature-dependent Value conversion.
        let entries: BTreeMap<String, &RawValue> = serde_json::from_str(raw)?;
        if entries.is_empty() {
            empty_parameters = Some(path.clone());
        }
        for (key, value) in entries {
            if excluded.contains(&key) {
                continue;
            }
            let location = path.member(&key);
            let selected = match lookup {
                ParameterContext::Legacy(context) => module.parameter(&key, context),
                ParameterContext::ModGrid | ParameterContext::ModGridUnhosted => {
                    module.parameter(&key, LegacyParameterLookup::GlobalEffect)
                }
            };
            let Some(parameter) = selected else {
                if lookup.is_mod_grid() {
                    let reason = if serde_json::from_str::<f32>(value.get()).is_ok() {
                        Omission::SourceIgnored
                    } else {
                        Omission::InvalidValue
                    };
                    events.push(Event::IgnoredModGrid(location, reason));
                    continue;
                }
                if lookup == ParameterContext::Legacy(LegacyParameterLookup::GlobalEffect) {
                    let reason = if source_parameter_value_is_v1(value.get()) {
                        Omission::SourceIgnored
                    } else {
                        Omission::InvalidValue
                    };
                    events.push(Event::IgnoredGlobal(location, reason));
                } else {
                    events.push(Event::Unknown(location));
                }
                continue;
            };
            let interpreted = if lookup.is_mod_grid() {
                InterpretedParameter::decode_mod_grid(parameter, value.get())
            } else {
                InterpretedParameter::decode(parameter, value.get())
            };
            match interpreted {
                Ok(input) => {
                    let stages = SourceStages {
                        wire_repair_policy: (!lookup.is_mod_grid()
                            && !source_parameter_value_is_v1(value.get()))
                        .then_some(
                            if lookup
                                == ParameterContext::Legacy(LegacyParameterLookup::GlobalEffect)
                            {
                                "v1_global_wire_rejection_native_authored_recovery_v1"
                            } else {
                                "v1_patch_wire_rejection_native_authored_recovery_v1"
                            },
                        ),
                        scalar: input.scalar(),
                        numeric: input.source_numeric_changed_value(),
                        numeric_policy: if lookup.is_mod_grid() {
                            "v1_mod_grid_direct_f32_decode_v1"
                        } else {
                            "v1_parameter_numeric_decode_v1"
                        },
                        typed: input.parameter_type_changed_value(),
                        unknown_choice: input.unknown_choice_fell_back_to_zero(),
                    };
                    let assignment = values.apply_interpreted(&input)?;
                    match &assignment {
                        NativeAssignment::Fields { fields, .. } => {
                            touched.extend(fields.iter().map(|field| field.field().clone()))
                        }
                        NativeAssignment::IgnoredForeignSampleIdentity(_) => {
                            let object: BTreeMap<String, &RawValue> =
                                serde_json::from_str(value.get())?;
                            events.extend(
                                object
                                    .keys()
                                    .filter(|key| key.as_str() != "sample_id")
                                    .map(|key| Event::Unknown(location.member(key))),
                            );
                        }
                    }
                    events.push(Event::Applied {
                        path: location,
                        assignment,
                        stages,
                    });
                }
                Err(InterpretationError::Choices) => return Err(NativeValueError::Mapping.into()),
                Err(cause) => {
                    let fields = values.restore_defaults(parameter)?;
                    touched.extend(fields.iter().map(|field| field.field.clone()));
                    events.push(Event::Invalid {
                        path: location,
                        fields,
                        cause,
                    });
                }
            }
        }
    }
    let definition = values.finish()?;
    let variant = baseline
        .as_object()
        .and_then(|value| value.keys().next())
        .ok_or(NativeValueError::Mapping)?;
    let mut defaults = Vec::new();
    for parameter in module.constructor() {
        if matches!(
            parameter,
            synth_core::params::Param::Sampler(synth_core::params::SamplerParam::SampleSelect(_))
        ) {
            continue;
        }
        let (field, _) = native_parameter_assignment(target.node, module.kind(), *parameter)
            .map_err(NativeValueError::from)?;
        let field = NativeFieldPath::parse(format!("/{variant}{field}"))?;
        if touched.contains(&field) {
            continue;
        }
        let key = module
            .parameters()
            .find(|entry| entry.template().same_kind(parameter))
            .ok_or(NativeValueError::Mapping)?;
        defaults.push(DefaultField {
            path: if raw.is_none() || invalid_object {
                path.clone()
            } else {
                path.member(key.type_id())
            },
            field,
            origin: if invalid_object {
                DefaultOrigin::InvalidSource
            } else {
                DefaultOrigin::Creation
            },
        });
    }
    let anchor = if raw.is_some() || missing_positional {
        path
    } else {
        path.parent().ok_or(ParameterObjectError::Location)?
    };
    let trace = ParameterTrace {
        source,
        target,
        provenance: module.provenance(),
        expected: definition.clone(),
        anchor,
        events,
        defaults,
        empty_parameters,
        context: lookup,
        snapshot_prefix: None,
    };
    Ok(ConvertedParameters { definition, trace })
}

impl ParameterTrace {
    /// Active parameter-object inputs rejected by V1's wire decoder but recovered through
    /// the checked authored-value path. Native field assignments emit SourceRepair;
    /// ignored foreign sample identities emit their separate omission instead.
    pub fn source_wire_recoveries(&self) -> impl Iterator<Item = &JsonPointer> {
        self.events.iter().filter_map(|event| match event {
            Event::Applied { path, stages, .. } if stages.wire_repair_policy.is_some() => {
                Some(path)
            }
            _ => None,
        })
    }
    /// Source-only dispositions for keys excluded by exact global lookup.
    /// These observations never admit their payload as a native parameter.
    pub fn omitted_global_values(&self) -> impl Iterator<Item = (&JsonPointer, Omission)> {
        self.events.iter().filter_map(|event| match event {
            Event::IgnoredGlobal(path, reason) => Some((path, *reason)),
            _ => None,
        })
    }

    pub fn invalid_values(&self) -> impl Iterator<Item = (&JsonPointer, &InterpretationError)> {
        self.events.iter().filter_map(|event| {
            if let Event::Invalid { path, cause, .. } = event {
                Some((path, cause))
            } else {
                None
            }
        })
    }
    /// Consume this complete trace; any failed emission poisons report completion.
    pub fn emit_report(mut self, report: &mut ReportBuilder<'_>) -> Result<(), ReportError> {
        let result = self
            .prepare_destination(report)
            .and_then(|()| self.emit_checked(report));
        match result {
            Ok(()) => Ok(()),
            Err(error) => Err(report.reject(error)),
        }
    }
    fn prepare_destination(&mut self, report: &ReportBuilder<'_>) -> Result<(), ReportError> {
        if !self.context.is_mod_grid() {
            return Ok(());
        }
        let (grid_index, grid) = report
            .candidate()?
            .data()
            .mod_grids
            .iter()
            .enumerate()
            .find(|(_, grid)| grid.data().id == self.target.graph)
            .ok_or(ReportError::Destination)?;
        let (node_index, node) = grid
            .data()
            .nodes
            .iter()
            .enumerate()
            .find(|(_, node)| node.id == self.target.node)
            .ok_or(ReportError::Destination)?;
        let synth_project_v2::mod_grid::ModGridConfig::Module { definition, .. } = &node.config
        else {
            return Err(ReportError::Destination);
        };
        if definition.as_ref() != &self.expected {
            return Err(ReportError::Destination);
        }
        self.snapshot_prefix = Some(format!(
            "/mod_grids/{grid_index}/nodes/{node_index}/config/module/definition"
        ));
        Ok(())
    }
    fn destination(&self, field: &NativeFieldPath) -> Result<ReportDestination, ReportError> {
        if let Some(prefix) = &self.snapshot_prefix {
            Ok(ReportDestination::SnapshotField {
                field: super::report::SnapshotFieldPath::parse(format!(
                    "{prefix}{}",
                    field.as_str()
                ))?,
            })
        } else {
            Ok(ReportDestination::NodeField {
                graph: self.target.graph,
                node: self.target.node,
                field: field.clone(),
            })
        }
    }
    fn normalized(
        &self,
        report: &mut ReportBuilder<'_>,
        path: &JsonPointer,
        field: &NativeFieldPath,
        reason: Normalization,
        policy: &str,
        evidence: Option<NumericEvidence>,
    ) -> Result<(), ReportError> {
        report.record_interpreted(
            path.clone(),
            ReportAction::Normalized {
                destination: self.destination(field)?,
                reason,
                policy: PolicyId::new(policy.to_owned())?,
                evidence,
            },
        )
    }
    fn changed(
        &self,
        report: &mut ReportBuilder<'_>,
        path: &JsonPointer,
        field: &NativeFieldPath,
        reason: ValueChangeReason,
        policy: &str,
        values: (Option<&str>, &str),
    ) -> Result<(), ReportError> {
        let before = values
            .0
            .map(|value| report.value_evidence(value))
            .transpose()?;
        let after = report.value_evidence(values.1)?;
        report.record_interpreted(
            path.clone(),
            ReportAction::ValueChange {
                destination: self.destination(field)?,
                reason,
                policy: PolicyId::new(policy.to_owned())?,
                before,
                after,
            },
        )
    }
    fn overwrite(
        &self,
        report: &mut ReportBuilder<'_>,
        path: &JsonPointer,
        field: &NativeFieldPath,
        before: &str,
        successor: Option<&&str>,
    ) -> Result<(), ReportError> {
        if let Some(after) = successor {
            self.changed(
                report,
                path,
                field,
                ValueChangeReason::SourceKeyOrder,
                "v1_parameter_key_order_v1",
                (Some(before), after),
            )?;
        }
        Ok(())
    }
    fn emit_checked(&self, report: &mut ReportBuilder<'_>) -> Result<(), ReportError> {
        if !report.binds_catalogue(self.provenance.revision()) {
            return Err(ReportError::Source);
        }
        if !report.binds_source(&self.source) {
            return Err(ReportError::Source);
        }
        if !self.context.is_mod_grid()
            && !report.binds_node(self.target.graph, self.target.node, &self.expected)
        {
            return Err(ReportError::Destination);
        }
        // Track the immediate later write to each field, not value equality with
        // the final node. Equal writes and A -> B -> A still supersede history.
        let mut latest = BTreeMap::new();
        let mut successors = BTreeMap::new();
        for (index, event) in self.events.iter().enumerate().rev() {
            let mut register = |field: &NativeFieldPath, json| {
                if let Some(next) = latest.insert(field.clone(), json) {
                    successors.insert((index, field.clone()), next);
                }
            };
            match event {
                Event::Invalid { fields, .. } => {
                    for field in fields {
                        register(&field.field, field.json.as_str());
                    }
                }
                Event::Applied {
                    assignment: NativeAssignment::Fields { fields, .. },
                    ..
                } => {
                    for field in fields {
                        register(field.field(), field.native_json());
                    }
                }
                _ => {}
            }
        }
        for (index, event) in self.events.iter().enumerate() {
            match event {
                Event::IgnoredGlobal(path, reason) | Event::IgnoredModGrid(path, reason) => {
                    report.omit_interpreted_value(path.clone(), *reason)?;
                }
                Event::InvalidContainer(path) => {
                    if report.is_complete_project() {
                        report.omit_interpreted_value(path.clone(), Omission::InvalidValue)?;
                    }
                }
                Event::Unknown(path) => {
                    report.omit_interpreted_value(path.clone(), Omission::UnknownField)?
                }
                Event::Invalid { path, fields, .. } => {
                    if self.context.is_unhosted()
                        || report.captured_pair().is_some()
                        || report.is_complete_project()
                    {
                        report.omit_interpreted_value(path.clone(), Omission::InvalidValue)?;
                    }
                    for field in fields {
                        self.changed(
                            report,
                            path,
                            &field.field,
                            ValueChangeReason::NativeDefault,
                            NATIVE_DEFAULT_POLICY,
                            (None, &field.json),
                        )?;
                        self.overwrite(
                            report,
                            path,
                            &field.field,
                            &field.json,
                            successors.get(&(index, field.field.clone())),
                        )?;
                    }
                }
                Event::Applied {
                    path,
                    assignment: NativeAssignment::IgnoredForeignSampleIdentity(_),
                    ..
                } => {
                    if report.is_complete_project() {
                        report.omit_interpreted_value(path.clone(), Omission::UnsupportedKind)?;
                    } else {
                        report.record_interpreted(
                            path.clone(),
                            ReportAction::Omitted {
                                reason: Omission::UnsupportedKind,
                            },
                        )?;
                    }
                }
                Event::Applied {
                    path,
                    assignment:
                        NativeAssignment::Fields {
                            request, fields, ..
                        },
                    stages,
                } => {
                    for field in fields {
                        let mut normalized = false;
                        if let Some(policy) = stages.wire_repair_policy {
                            self.normalized(
                                report,
                                path,
                                field.field(),
                                Normalization::SourceRepair,
                                policy,
                                None,
                            )?;
                            normalized = true;
                        }

                        if stages.numeric {
                            self.normalized(
                                report,
                                path,
                                field.field(),
                                Normalization::SourceNumeric,
                                stages.numeric_policy,
                                None,
                            )?;
                            normalized = true;
                        }
                        if field.origin() != ValueOrigin::AuthoredRequest
                            && (stages.typed
                                || stages.unknown_choice
                                || field.origin() == ValueOrigin::SourceType)
                        {
                            self.normalized(
                                report,
                                path,
                                field.field(),
                                Normalization::SourceType,
                                if self.context.is_unhosted() {
                                    if stages.unknown_choice {
                                        "v1_mod_grid_unhosted_catalogue_choice_v1"
                                    } else {
                                        "v1_mod_grid_unhosted_catalogue_type_v1"
                                    }
                                } else if stages.unknown_choice {
                                    "v1_unknown_choice_zero_v1"
                                } else {
                                    "v1_parameter_type_v1"
                                },
                                stages
                                    .scalar
                                    .map(|before| evidence(before, request.typed().as_f32())),
                            )?;
                            normalized = true;
                        }
                        if field.origin() == ValueOrigin::SourceSetter {
                            let SelectedValue::Typed(after) = field.selected_value() else {
                                return Err(ReportError::Field);
                            };
                            self.normalized(
                                report,
                                path,
                                field.field(),
                                Normalization::SourceSetter,
                                if self.context.is_unhosted() {
                                    "v1_mod_grid_unhosted_catalogue_setter_laws_v1"
                                } else {
                                    "frozen_v1_setter_laws_v1"
                                },
                                Some(evidence(
                                    field.typed_target_request().as_f32(),
                                    after.as_f32(),
                                )),
                            )?;
                            normalized = true;
                        }
                        if field.origin() == ValueOrigin::NativeDefault {
                            self.changed(
                                report,
                                path,
                                field.field(),
                                ValueChangeReason::NativeDefault,
                                NATIVE_DEFAULT_POLICY,
                                (None, field.native_json()),
                            )?;
                            normalized = true;
                        }
                        if field.canonicalized() {
                            self.normalized(
                                report,
                                path,
                                field.field(),
                                Normalization::SourceType,
                                "native_zero_canonicalization_v1",
                                None,
                            )?;
                            normalized = true;
                        }
                        let successor = successors.get(&(index, field.field().clone()));
                        if successor.is_some() {
                            self.overwrite(
                                report,
                                path,
                                field.field(),
                                field.native_json(),
                                successor,
                            )?;
                            normalized = true;
                        }
                        if !normalized {
                            report.record_interpreted(
                                path.clone(),
                                ReportAction::Exact {
                                    destination: self.destination(field.field())?,
                                },
                            )?;
                        }
                    }
                }
            }
        }
        for default in &self.defaults {
            let origin = match default.origin {
                DefaultOrigin::Creation => super::report::CapturedOrigin::Creation,
                DefaultOrigin::InvalidSource => super::report::CapturedOrigin::Parameters,
            };
            report.with_captured_origin(origin, |report| {
                if self.context.is_unhosted() && default.origin == DefaultOrigin::Creation {
                    self.normalized(
                        report,
                        &default.path,
                        &default.field,
                        Normalization::NativeDefault,
                        "v1_mod_grid_unhosted_missing_parameter_native_defaults_v1",
                        None,
                    )?;
                } else if default.origin == DefaultOrigin::InvalidSource {
                    let after = native_field_text(&self.expected, default.field.as_str())?;
                    self.changed(
                        report,
                        &default.path,
                        &default.field,
                        ValueChangeReason::NativeDefault,
                        NATIVE_DEFAULT_POLICY,
                        (None, &after),
                    )?;
                } else {
                    self.normalized(
                        report,
                        &default.path,
                        &default.field,
                        Normalization::SourceDefault,
                        SOURCE_DEFAULT_POLICY,
                        None,
                    )?;
                }
                Ok(())
            })?;
        }
        if report.is_complete_project()
            && let Some(path) = &self.empty_parameters
        {
            // The actual empty input map makes no setter requests. Its source
            // disposition is distinct from absent-member creation anchors.
            for default in &self.defaults {
                let (reason, policy) = if self.context.is_unhosted() {
                    (
                        Normalization::NativeDefault,
                        "v1_mod_grid_unhosted_missing_parameter_native_defaults_v1",
                    )
                } else {
                    (Normalization::SourceDefault, SOURCE_DEFAULT_POLICY)
                };
                self.normalized(report, path, &default.field, reason, policy, None)?;
            }
        }
        if self.context.is_unhosted() {
            report.record_interpreted(
                self.anchor.clone(),
                ReportAction::Unqualified {
                    owner: ReportOwner::entity(self.target.node),
                    capability: CapabilityId::new(
                        "v1_mod_grid_factory_unhosted_stored_intent".to_owned(),
                    )?,
                },
            )?;
        }
        for difference in
            crate::authoring::saved_parameters::envelope::playback_differences(&self.expected)
        {
            let name = match difference {
                crate::authoring::saved_parameters::envelope::EnvelopePlaybackDifference::CurveShaping => {
                    "v1_envelope_curve_shaping"
                }
            };
            report.record_interpreted(
                self.anchor.clone(),
                ReportAction::Unqualified {
                    owner: ReportOwner::entity(self.target.node),
                    capability: CapabilityId::new(name.to_owned())?,
                },
            )?;
        }
        for difference in crate::authoring::saved_parameters::dsp_differences::playback_differences(
            &self.expected,
        ) {
            report.record_interpreted(
                self.anchor.clone(),
                ReportAction::Unqualified {
                    owner: ReportOwner::entity(self.target.node),
                    capability: CapabilityId::new(difference.capability_id().to_owned())?,
                },
            )?;
        }
        report.record_interpreted(
            self.anchor.clone(),
            ReportAction::Unqualified {
                owner: ReportOwner::entity(self.target.node),
                capability: CapabilityId::new("v1_execution".to_owned())?,
            },
        )
    }
}
fn evidence(before: f32, after: f32) -> NumericEvidence {
    NumericEvidence {
        before: DiagnosticNumber::from_binary32(before),
        after: DiagnosticNumber::from_binary32(after),
    }
}

// Observe V1's untagged ParamValue shape. A nonfinite source float is discarded
// here and never enters native authored data or numeric evidence.
fn source_parameter_value_is_v1(raw: &str) -> bool {
    #[derive(serde::Deserialize)]
    #[serde(untagged)]
    enum SourceValue {
        Bool(bool),
        Int(i32),
        Float(f32),
        Choice(String),
        SampleId { sample_id: u64 },
    }
    let Ok(value) = serde_json::from_str::<SourceValue>(raw) else {
        return false;
    };
    match value {
        SourceValue::Bool(value) => {
            let _source_bool = value;
        }
        SourceValue::Int(value) => {
            let _source_int = value;
        }
        SourceValue::Float(value) => {
            let _source_float = value;
        }
        SourceValue::Choice(value) => {
            let _source_choice = value;
        }
        SourceValue::SampleId { sample_id } => {
            let _source_sample_id = sample_id;
        }
    }
    true
}
