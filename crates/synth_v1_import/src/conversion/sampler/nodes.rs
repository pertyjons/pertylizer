//! Project Root, Mod Grid and standalone profiles with shared scalar replay.
use super::*;
use crate::conversion::project::{
    ProjectRecordKind, graph_field_anchor, graph_field_path, graph_record_fields,
};
use crate::{
    authoring::saved_parameters::LegacyParameterLookup,
    conversion::{
        catalogue::Module,
        parameter_object::{
            ModGridParameterLimits, ParameterTarget, ParameterTrace,
            convert_mod_grid_sampler_scalars, convert_sampler_scalars,
        },
        parameters::{InterpretationError, InterpretedParameter},
        source::{JsonPointer, SourceCoordinate},
    },
};
use serde_json::value::RawValue;
use std::collections::{BTreeMap, BTreeSet};
use synth_core::params::{ModuleType, Param, SamplerParam};
use synth_project_v2::graph::NodeDefinition;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum SamplerNodeScope {
    RootPatch,
    ModGrid,
    StandaloneRoot,
}
#[derive(Debug, Clone, Copy)]
enum Profile {
    RootPatch,
    ModGrid(ModGridParameterLimits),
    StandaloneRoot,
}
impl Profile {
    fn scope(self) -> SamplerNodeScope {
        match self {
            Self::RootPatch => SamplerNodeScope::RootPatch,
            Self::StandaloneRoot => SamplerNodeScope::StandaloneRoot,
            Self::ModGrid(_) => SamplerNodeScope::ModGrid,
        }
    }
    fn record(self) -> ProjectRecordKind {
        match self {
            Self::RootPatch | Self::StandaloneRoot => ProjectRecordKind::Module,
            Self::ModGrid(_) => ProjectRecordKind::ModModule,
        }
    }
    fn params(self) -> &'static str {
        match self {
            Self::RootPatch | Self::StandaloneRoot => "parameters",
            Self::ModGrid(_) => "params",
        }
    }
    fn lookup(self) -> LegacyParameterLookup {
        match self {
            Self::RootPatch | Self::StandaloneRoot => LegacyParameterLookup::Patch,
            Self::ModGrid(_) => LegacyParameterLookup::GlobalEffect,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[must_use]
pub struct SamplerHydrationRequest {
    source: SourceSampleId,
    root: Option<MidiNote>,
}
impl SamplerHydrationRequest {
    pub const fn source(self) -> SourceSampleId {
        self.source
    }
    /// Known source metadata root only for a retained supported source resource.
    pub const fn root(self) -> Option<MidiNote> {
        self.root
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SamplerReferenceOutcome {
    Mapped(SamplerResource),
    Omitted,
    Undeclared,
}
#[derive(Debug)]
#[must_use]
pub struct SamplerReferenceEvent {
    coordinate: SourceCoordinate,
    input: SamplerReferenceInput,
    outcome: SamplerReferenceOutcome,
    before: Option<SampleMapId>,
    additive: Vec<SourceCoordinate>,
}
impl SamplerReferenceEvent {
    pub fn coordinate(&self) -> &SourceCoordinate {
        &self.coordinate
    }
    pub fn input(&self) -> &SamplerReferenceInput {
        &self.input
    }
    pub const fn outcome(&self) -> SamplerReferenceOutcome {
        self.outcome
    }
    /// Prior staged map, not a promise of membership in a final package.
    pub const fn before(&self) -> Option<SampleMapId> {
        self.before
    }
    pub fn additive_fields(&self) -> &[SourceCoordinate] {
        &self.additive
    }
}
#[derive(Debug)]
#[must_use]
pub struct SamplerNodeTrace {
    scope: SamplerNodeScope,
    capture: Arc<SourceCapture>,
    bindings: Arc<SamplerMapBindings>,
    path: JsonPointer,
    target: ParameterTarget,
    expected: Option<NodeDefinition>,
    scalar: Option<ParameterTrace>,
    events: Vec<SamplerReferenceEvent>,
    hydration: Option<SamplerHydrationRequest>,
    selected: SourceSampleId,
    repaired: bool,
}
impl SamplerNodeTrace {
    pub(super) fn take_captured_scalars(
        &mut self,
    ) -> Result<Option<ParameterTrace>, crate::conversion::report::ReportError> {
        if self.scope != SamplerNodeScope::StandaloneRoot || self.hydration.is_some() {
            return Err(crate::conversion::report::ReportError::Source);
        }
        Ok(self.scalar.take())
    }
    pub(crate) const fn scope(&self) -> SamplerNodeScope {
        self.scope
    }
    pub fn capture(&self) -> &Arc<SourceCapture> {
        &self.capture
    }
    pub fn bindings(&self) -> &Arc<SamplerMapBindings> {
        &self.bindings
    }
    pub fn path(&self) -> &JsonPointer {
        &self.path
    }
    pub const fn target(&self) -> ParameterTarget {
        self.target
    }
    pub fn expected(&self) -> Option<&NodeDefinition> {
        self.expected.as_ref()
    }
    pub fn scalar_trace(&self) -> Option<&ParameterTrace> {
        self.scalar.as_ref()
    }
    pub fn reference_events(&self) -> &[SamplerReferenceEvent] {
        &self.events
    }
    pub const fn hydration(&self) -> Option<SamplerHydrationRequest> {
        self.hydration
    }
    pub const fn selected(&self) -> SourceSampleId {
        self.selected
    }
    pub const fn parameter_repaired(&self) -> bool {
        self.repaired
    }
}
/// None means the final positive resource is unavailable. The graph parent must
/// omit this source node and its dependents; it must still consume the trace.
#[derive(Debug)]
#[must_use]
pub struct SamplerNodeConversion {
    pub definition: Option<NodeDefinition>,
    pub trace: SamplerNodeTrace,
}
fn outcome(
    bindings: &SamplerMapBindings,
    capture: &Arc<SourceCapture>,
    source: SourceSampleId,
) -> Result<SamplerReferenceOutcome, SamplerError> {
    Ok(match bindings.resolve(capture, source)? {
        SamplerResourceResolution::Retained(resource) => SamplerReferenceOutcome::Mapped(resource),
        SamplerResourceResolution::Omitted => SamplerReferenceOutcome::Omitted,
        SamplerResourceResolution::Undeclared => SamplerReferenceOutcome::Undeclared,
    })
}
/// The source path names the already classified root instrument ModuleState.
/// Scalar replay shares the existing producer, excluding only checked reference
/// writes; failed scalar values cannot be guessed into reference assignments.
pub fn convert_sampler_node(
    capture: Arc<SourceCapture>,
    path: JsonPointer,
    target: ParameterTarget,
    module: Module<'_>,
    bindings: Arc<SamplerMapBindings>,
) -> Result<SamplerNodeConversion, SamplerError> {
    convert_profile(capture, path, target, module, bindings, Profile::RootPatch)
}
pub(crate) fn convert_mod_grid_sampler_node(
    capture: Arc<SourceCapture>,
    path: JsonPointer,
    target: ParameterTarget,
    module: Module<'_>,
    bindings: Arc<SamplerMapBindings>,
    limits: ModGridParameterLimits,
) -> Result<SamplerNodeConversion, SamplerError> {
    let body = crate::conversion::project::ProjectSourceRecord::capture(
        capture.primary().clone(),
        path.clone(),
        ProjectRecordKind::ModModule,
        limits.fields,
    )
    .map_err(crate::conversion::parameter_object::ParameterObjectError::from)?;
    if let Some(field) = body
        .field("params")
        .map_err(crate::conversion::parameter_object::ParameterObjectError::from)?
        && field.raw().starts_with(['{', '['])
    {
        let _bounded = crate::conversion::project::ProjectSourceRecord::capture(
            capture.primary().clone(),
            field.path().clone(),
            ProjectRecordKind::RackUnknown,
            crate::conversion::project::SourceRecordFieldCount::new(limits.entries.get()),
        )
        .map_err(crate::conversion::parameter_object::ParameterObjectError::from)?;
    }
    convert_profile(
        capture,
        path,
        target,
        module,
        bindings,
        Profile::ModGrid(limits),
    )
}
pub(super) fn replay_standalone(
    capture: Arc<SourceCapture>,
    path: JsonPointer,
    target: ParameterTarget,
    module: Module<'_>,
    bindings: Arc<SamplerMapBindings>,
) -> Result<SamplerNodeConversion, SamplerError> {
    convert_profile(
        capture,
        path,
        target,
        module,
        bindings,
        Profile::StandaloneRoot,
    )
}
fn convert_profile(
    capture: Arc<SourceCapture>,
    path: JsonPointer,
    target: ParameterTarget,
    module: Module<'_>,
    bindings: Arc<SamplerMapBindings>,
    profile: Profile,
) -> Result<SamplerNodeConversion, SamplerError> {
    let resource_capture = bindings.capture().clone();
    let valid_capture = match profile {
        Profile::RootPatch | Profile::ModGrid(_) => Arc::ptr_eq(&capture, &resource_capture),
        Profile::StandaloneRoot => {
            matches!(
                capture.primary().kind(),
                crate::conversion::source::ConversionSourceKind::Standalone(_)
            ) && resource_capture.is_bundle()
                && resource_capture.primary().kind()
                    == crate::conversion::source::ConversionSourceKind::Project
        }
    };
    if !valid_capture
        || capture.primary().version() != module.provenance().version()
        || module.kind() != ModuleType::Sampler
        || module.provenance().revision() != bindings.catalogue()
    {
        return Err(SamplerError::LibraryContext);
    }
    let source = capture.primary();
    let header = source
        .value(&path)
        .and_then(|raw| graph_record_fields(raw, profile.record()))
        .ok_or(SamplerError::LibraryContext)?;
    if header
        .get(
            if matches!(profile, Profile::RootPatch | Profile::StandaloneRoot) {
                "type"
            } else {
                "module_type"
            },
        )
        .and_then(|raw| serde_json::from_str::<ModuleType>(raw.get()).ok())
        != Some(ModuleType::Sampler)
    {
        return Err(SamplerError::LibraryContext);
    }
    let params = graph_field_path(source, &path, profile.record(), profile.params());
    let raw = source.value(&params);
    let object = raw.is_some_and(|raw| raw.starts_with('{'));
    let mut repaired = raw.is_some() && !object;
    let entries: BTreeMap<String, &RawValue> = if object {
        serde_json::from_str(raw.ok_or(SamplerError::LibraryContext)?)?
    } else {
        BTreeMap::new()
    };
    let mut hydration = None;
    if matches!(profile, Profile::RootPatch)
        && let Some(raw) = entries
            .get("sample_select")
            .filter(|raw| raw.get().starts_with('{'))
    {
        let descriptor = module
            .parameter("sample_select", LegacyParameterLookup::Patch)
            .ok_or(SamplerError::LibraryContext)?;
        if let Ok(input) = InterpretedParameter::decode(descriptor, raw.get())
            && let Param::Sampler(SamplerParam::SampleSelect(id)) = input.requested()
            && id.as_u64() > 0
        {
            let root = match bindings.resolve(&resource_capture, *id)? {
                SamplerResourceResolution::Retained(resource) => resource.v1_root(),
                SamplerResourceResolution::Omitted | SamplerResourceResolution::Undeclared => None,
            };
            hydration = Some(SamplerHydrationRequest { source: *id, root });
        }
    }
    let initial = outcome(&bindings, &resource_capture, SourceSampleId::new(0))?;
    let SamplerReferenceOutcome::Mapped(initial) = initial else {
        return Err(SamplerError::LibraryContext);
    };
    let mut current = Some(initial);
    let mut selected = SourceSampleId::new(0);
    let mut events = Vec::new();
    let mut excluded = BTreeSet::new();
    for (key, raw) in &entries {
        let Some(descriptor) = module.parameter(key, profile.lookup()) else {
            continue;
        };
        let decoded = match profile {
            Profile::RootPatch | Profile::StandaloneRoot => {
                InterpretedParameter::decode(descriptor, raw.get())
            }
            Profile::ModGrid(_) => InterpretedParameter::decode_mod_grid(descriptor, raw.get()),
        };
        let input = match decoded {
            Ok(input) => match SamplerReferenceInput::capture(&input)? {
                Some(reference) => reference,
                None => continue,
            },
            Err(InterpretationError::Choices) => return Err(SamplerError::LibraryContext),
            Err(_) => {
                repaired = true;
                if !matches!(
                    descriptor.template(),
                    Param::Sampler(SamplerParam::SampleSelect(_))
                ) {
                    continue;
                }
                SamplerReferenceInput::default(module.provenance(), true)
            }
        };
        excluded.insert(key.clone());
        selected = input.source();
        let coordinate = capture.coordinate(&capture.primary_member_name(), params.member(key))?;
        let mut additive = Vec::new();
        if input.route() == SamplerReferenceRoute::ObjectId {
            let fields: BTreeMap<String, &RawValue> = serde_json::from_str(raw.get())?;
            for field in fields.keys().filter(|field| field.as_str() != "sample_id") {
                additive.push(
                    capture.coordinate(coordinate.member(), coordinate.pointer().member(field))?,
                );
            }
        }
        let result = outcome(&bindings, &resource_capture, selected)?;
        let before = current.map(SamplerResource::map);
        current = match result {
            SamplerReferenceOutcome::Mapped(resource) => Some(resource),
            _ => None,
        };
        events.push(SamplerReferenceEvent {
            coordinate,
            input,
            outcome: result,
            before,
            additive,
        });
    }
    if events.is_empty() {
        let coordinate = if object {
            params.member("sample_select")
        } else {
            graph_field_anchor(source, &path, profile.record(), profile.params())
        };
        events.push(SamplerReferenceEvent {
            coordinate: capture.coordinate(&capture.primary_member_name(), coordinate)?,
            input: SamplerReferenceInput::default(module.provenance(), raw.is_some() && !object),
            outcome: SamplerReferenceOutcome::Mapped(initial),
            before: None,
            additive: Vec::new(),
        });
    }
    let (definition, scalar) = if let Some(resource) = current {
        let converted = match profile {
            Profile::RootPatch | Profile::StandaloneRoot => convert_sampler_scalars(
                source.clone(),
                path.clone(),
                target,
                module,
                resource.map(),
                &excluded,
            )?,
            Profile::ModGrid(limits) => convert_mod_grid_sampler_scalars(
                source.clone(),
                path.clone(),
                target,
                module,
                resource.map(),
                &excluded,
                limits,
            )?,
        };
        let (definition, trace) = converted.into_parts();
        (Some(definition), Some(trace))
    } else {
        (None, None)
    };
    let trace = SamplerNodeTrace {
        scope: profile.scope(),
        capture,
        bindings,
        path,
        target,
        expected: definition.clone(),
        scalar,
        events,
        hydration,
        selected,
        repaired,
    };
    Ok(SamplerNodeConversion { definition, trace })
}

impl SamplerNodeTrace {
    /// Emit all scalar/reference and execution dispositions for this source node.
    /// Any failed source, native binding, version or budget check poisons finish.
    pub fn emit_report(
        self,
        report: &mut crate::conversion::report::ReportBuilder<'_>,
    ) -> Result<(), crate::conversion::report::ReportError> {
        match self.emit_checked(report) {
            Ok(()) => Ok(()),
            Err(error) => Err(report.reject(error)),
        }
    }
    fn emit_checked(
        mut self,
        report: &mut crate::conversion::report::ReportBuilder<'_>,
    ) -> Result<(), crate::conversion::report::ReportError> {
        use crate::conversion::report::{
            CapabilityId, Omission, ReportAction, ReportError, ReportOwner, SamplerResourceEvidence,
        };
        if self.scope == SamplerNodeScope::StandaloneRoot {
            return Err(ReportError::StandaloneCaptureRequired);
        }
        if report.version() < 5 {
            return Err(ReportError::Version);
        }
        if !report.binds_source(self.capture.primary())
            || !report.binds_catalogue(self.bindings.catalogue())
            || report.candidate()?.data().allocation.namespace() != self.bindings.namespace()
        {
            return Err(ReportError::Source);
        }
        self.bindings
            .verify_sampling(&report.candidate()?.data().sampling)
            .map_err(|_| ReportError::Destination)?;
        if let Some(expected) = &self.expected {
            let bound = match self.scope {
                SamplerNodeScope::RootPatch => {
                    report.binds_node(self.target.graph, self.target.node, expected)
                }
                SamplerNodeScope::ModGrid => {
                    report.binds_mod_grid_node(self.target.graph, self.target.node, expected)
                }
                SamplerNodeScope::StandaloneRoot => {
                    return Err(ReportError::StandaloneCaptureRequired);
                }
            };
            if !bound {
                return Err(ReportError::Destination);
            }
        }
        let owner = self
            .capture
            .coordinate(&self.capture.primary_member_name(), self.path.clone())
            .map_err(|_| ReportError::Source)?;
        if self.expected.is_none() {
            if report.contains_node_allocation(self.target.node) {
                return Err(ReportError::Destination);
            }
            let reason = match self.events.last().map(SamplerReferenceEvent::outcome) {
                Some(SamplerReferenceOutcome::Omitted) => Omission::DependentOmission,
                Some(SamplerReferenceOutcome::Undeclared) => Omission::MissingAsset,
                _ => return Err(ReportError::Source),
            };
            omit_reference_value(report, owner, reason)?;
            for (index, event) in self.events.iter().enumerate() {
                report.record_sampler_resource(SamplerResourceEvidence::capture(&self, index)?)?;
                let reason = match event.outcome() {
                    SamplerReferenceOutcome::Undeclared => Omission::MissingAsset,
                    _ => Omission::DependentOmission,
                };
                omit_reference_value(report, event.coordinate().clone(), reason)?;
            }
            return Ok(());
        }
        self.scalar
            .take()
            .ok_or(ReportError::Destination)?
            .emit_report(report)?;
        for (index, event) in self.events.iter().enumerate() {
            report.record_sampler_resource(SamplerResourceEvidence::capture(&self, index)?)?;
            if event.input().route() == SamplerReferenceRoute::NativeDefault
                && event
                    .coordinate()
                    .capture()
                    .member(event.coordinate().member())
                    .and_then(|member| member.value(event.coordinate().pointer()))
                    .is_some_and(|raw| raw.starts_with(['{', '[']))
            {
                omit_reference_value(report, event.coordinate().clone(), Omission::InvalidValue)?;
            }
            match event.outcome() {
                SamplerReferenceOutcome::Mapped(resource) => {
                    self.emit_mapping(report, index, event, resource)?;
                }
                outcome => omit_reference_value(
                    report,
                    event.coordinate().clone(),
                    if outcome == SamplerReferenceOutcome::Undeclared {
                        Omission::MissingAsset
                    } else {
                        Omission::DependentOmission
                    },
                )?,
            }
            for coordinate in event.additive_fields() {
                omit_reference_value(report, coordinate.clone(), Omission::UnknownField)?;
            }
        }
        self.emit_common_qualifications(report)?;
        let capability = |name: &str| CapabilityId::new(name.to_owned());
        let node = ReportOwner::entity(self.target.node);
        if self
            .hydration
            .map(SamplerHydrationRequest::source)
            .unwrap_or(SourceSampleId::new(0))
            != self.selected
        {
            report.record_at(
                owner.clone(),
                ReportAction::Unqualified {
                    owner: node,
                    capability: capability(match self.scope {
                        SamplerNodeScope::RootPatch => "v1_sampler_project_hydration",
                        SamplerNodeScope::ModGrid => {
                            "v1_mod_grid_sampler_selection_without_hydration"
                        }
                        SamplerNodeScope::StandaloneRoot => {
                            return Err(ReportError::StandaloneCaptureRequired);
                        }
                    })?,
                },
            )?;
        }
        let native_root = self.events.last().and_then(|event| match event.outcome() {
            SamplerReferenceOutcome::Mapped(resource) => resource.native_root(),
            _ => None,
        });
        if let Some(root) = self.hydration.and_then(SamplerHydrationRequest::root)
            && Some(root) != native_root
        {
            report.record_at(
                owner.clone(),
                ReportAction::Unqualified {
                    owner: node,
                    capability: capability("v1_sampler_hydration_root")?,
                },
            )?;
        }
        Ok(())
    }
    /// Shared diagnostics for retained samplers; hydration remains profile-specific.
    pub(super) fn emit_common_qualifications(
        &self,
        report: &mut crate::conversion::report::ReportBuilder<'_>,
    ) -> Result<(), crate::conversion::report::ReportError> {
        use crate::conversion::report::{CapabilityId, ReportAction, ReportError, ReportOwner};
        if self.expected.is_none() {
            return Ok(());
        }
        let owner = self
            .capture
            .coordinate(&self.capture.primary_member_name(), self.path.clone())
            .map_err(|_| ReportError::Source)?;
        let capability = |name: &str| CapabilityId::new(name.to_owned());
        let node = ReportOwner::entity(self.target.node);
        report.record_at(
            owner.clone(),
            ReportAction::Unqualified {
                owner: node,
                capability: capability("v1_sampler_execution")?,
            },
        )?;
        if self.events.last().is_some_and(|event|matches!(event.outcome(),SamplerReferenceOutcome::Mapped(resource) if resource.root_changed())) {
            report.record_at(owner.clone(),ReportAction::Unqualified{owner:node,capability:capability("v1_sampler_metadata_root_repair")?})?;
        }
        if self.repaired {
            report.record_at(
                owner.clone(),
                ReportAction::Unqualified {
                    owner: node,
                    capability: capability("v1_sampler_parameter_repair")?,
                },
            )?;
        }
        if let Some(definition) = &self.expected {
            for difference in
                crate::authoring::saved_parameters::sampler::playback_differences(definition)
            {
                let name=match difference {
                    crate::authoring::saved_parameters::sampler::SamplerPlaybackDifference::HalfOpenCropEnd=>"v1_sampler_reverse_end",
                    crate::authoring::saved_parameters::sampler::SamplerPlaybackDifference::ReflectedLoopEndpoints=>"v1_sampler_reflected_loop_endpoints",
                    crate::authoring::saved_parameters::sampler::SamplerPlaybackDifference::BoundedLoopAdvance=>"v1_sampler_loop_advance",
                };
                report.record_at(
                    owner.clone(),
                    ReportAction::Unqualified {
                        owner: node,
                        capability: capability(name)?,
                    },
                )?;
            }
        }
        Ok(())
    }
    fn emit_mapping(
        &self,
        report: &mut crate::conversion::report::ReportBuilder<'_>,
        index: usize,
        event: &SamplerReferenceEvent,
        resource: SamplerResource,
    ) -> Result<(), crate::conversion::report::ReportError> {
        use crate::conversion::report::{
            NativeFieldPath, Normalization, PolicyId, ReportAction, ReportDestination,
            ValueChangeReason,
        };
        let destination = ReportDestination::NodeField {
            graph: self.target.graph,
            node: self.target.node,
            field: NativeFieldPath::parse("/sampler/map".into())?,
        };
        let object_member = if report.is_complete_project()
            && event.input().route() == SamplerReferenceRoute::ObjectId
        {
            Some(
                self.capture
                    .coordinate(
                        event.coordinate().member(),
                        event.coordinate().pointer().member("sample_id"),
                    )
                    .map_err(|_| crate::conversion::report::ReportError::Source)?,
            )
        } else {
            None
        };
        let final_write = index.checked_add(1) == Some(self.events.len());
        if !final_write || index > 0 {
            let before = event
                .before()
                .map(|map| serde_json::to_string(&map))
                .transpose()?
                .map(|raw| report.value_evidence(&raw))
                .transpose()?;
            let after = report.value_evidence(&serde_json::to_string(&resource.map())?)?;
            let native_default = event.input().route() == SamplerReferenceRoute::NativeDefault;
            let action = ReportAction::ValueChange {
                destination: destination.clone(),
                reason: if native_default {
                    ValueChangeReason::NativeDefault
                } else {
                    ValueChangeReason::SourceKeyOrder
                },
                policy: PolicyId::new(
                    if native_default {
                        "v1_sampler_native_reference_default_v1"
                    } else {
                        "v1_parameter_key_order_v1"
                    }
                    .into(),
                )?,
                before,
                after,
            };
            report.record_at(event.coordinate().clone(), action.clone())?;
            if let Some(coordinate) = &object_member {
                report.record_at_interpreted(coordinate.clone(), action)?;
            }
            if !final_write {
                return Ok(());
            }
        }
        let mut normalized = false;
        for (changed, reason, policy) in [
            (
                event.input().numeric_changed(),
                Normalization::SourceNumeric,
                "v1_sampler_reference_numeric_v1",
            ),
            (
                event.input().type_changed(),
                Normalization::SourceType,
                "v1_sampler_reference_cast_v1",
            ),
            (
                event.input().unknown_choice(),
                Normalization::SourceType,
                "v1_unknown_choice_zero_v1",
            ),
            (
                event.input().route() == SamplerReferenceRoute::NativeDefault,
                Normalization::NativeDefault,
                "v1_sampler_native_reference_default_v1",
            ),
            (
                event.input().route() == SamplerReferenceRoute::SourceDefault,
                Normalization::SourceDefault,
                "v1_sampler_unassigned_constructor_v1",
            ),
        ] {
            if changed {
                normalized = true;
                report.record_at(
                    event.coordinate().clone(),
                    ReportAction::Normalized {
                        destination: destination.clone(),
                        reason,
                        policy: PolicyId::new(policy.into())?,
                        evidence: None,
                    },
                )?;
            }
        }
        if !normalized {
            report.record_at(
                event.coordinate().clone(),
                ReportAction::Exact {
                    destination: destination.clone(),
                },
            )?;
        }
        if let Some(coordinate) = object_member {
            report.record_at_interpreted(
                coordinate,
                ReportAction::Normalized {
                    destination,
                    reason: Normalization::SourceType,
                    policy: PolicyId::new("v1_sampler_object_id_to_native_map_v1".into())?,
                    evidence: None,
                },
            )?;
        }
        Ok(())
    }
}

fn omit_reference_value(
    report: &mut crate::conversion::report::ReportBuilder<'_>,
    coordinate: SourceCoordinate,
    reason: crate::conversion::report::Omission,
) -> Result<(), crate::conversion::report::ReportError> {
    if report.is_complete_project() {
        report.omit_at_interpreted_value(coordinate, reason)
    } else {
        report.record_at(
            coordinate,
            crate::conversion::report::ReportAction::Omitted { reason },
        )
    }
}
