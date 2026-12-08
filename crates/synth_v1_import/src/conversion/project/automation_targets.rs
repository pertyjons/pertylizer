//! Sequencer automation target resolution, distinct from Mod Grid dispatch.
use super::*;
use crate::{
    authoring::saved_mod_pool::{
        LegacyModGlobalParameter, LegacyModInstrumentParameter, LegacyModTrackParameter,
    },
    conversion::{
        graph_parts::{GraphBindings, GraphConversionError, ModuleResolution},
        report::Omission,
    },
};
use std::collections::BTreeMap;
use synth_core::ModuleType;
use synth_project_v2::{
    authoring::{AllocationAuthority, AllocationBatch},
    automation::{AbsoluteTarget, TargetOwner},
    document::{ProjectCandidate, Track},
    graph::NodeDefinition,
    identity::PersistentId,
    parameter_reference::ParameterSelector,
    values::ParameterKey,
};

pub struct ProjectAutomationTargetContext<'a> {
    pub owners: &'a ReservedProjectOwners,
    pub authority: &'a AllocationAuthority,
    pub candidate: &'a ProjectCandidate,
    pub bindings: &'a BTreeMap<ProjectOwnerKey, GraphBindings>,
}
#[derive(Debug, thiserror::Error)]
pub enum ProjectAutomationTargetError {
    #[error(transparent)]
    Reservation(#[from] ProjectReservationError),
    #[error(transparent)]
    Record(#[from] SourceRecordError),
    #[error(transparent)]
    Graph(#[from] GraphConversionError),
    #[error(transparent)]
    Value(#[from] synth_project_v2::values::ValueError),
    #[error("automation target inputs disagree with their original source, batch or owner role")]
    Context,
}
#[derive(Debug)]
#[must_use]
pub struct ProjectedAutomationTarget {
    target: Option<AbsoluteTarget>,
    omission: Option<Omission>,
    capabilities: Vec<&'static str>,
    unknown: Vec<crate::conversion::source::JsonPointer>,
}
impl ProjectedAutomationTarget {
    pub const fn target(&self) -> Option<&AbsoluteTarget> {
        self.target.as_ref()
    }
    pub const fn omission(&self) -> Option<Omission> {
        self.omission
    }
    pub fn capabilities(&self) -> &[&'static str] {
        &self.capabilities
    }
    pub fn unknown_fields(&self) -> &[crate::conversion::source::JsonPointer] {
        &self.unknown
    }
}
type Error = ProjectAutomationTargetError;
type Resolution = Result<AbsoluteTarget, Omission>;

impl ProjectAutomationTargetContext<'_> {
    fn owner(
        &self,
        allocation: &AllocationBatch,
        key: ProjectOwnerKey,
    ) -> Result<Result<ReservedProjectOwner, Omission>, Error> {
        Ok(
            match self.owners.resolve(
                self.owners.census().source(),
                allocation,
                self.authority,
                key,
            )? {
                ReservedOwnerResolution::Reserved(owner) => Ok(*owner),
                ReservedOwnerResolution::UnavailablePool(_) => Err(Omission::DependentOmission),
                _ => Err(Omission::InvalidIdentity),
            },
        )
    }
    fn check(
        &self,
        allocation: &AllocationBatch,
        plans: &ProjectPatternAutomationPlans,
        plan: &ExtractedProjectAutomationLane,
    ) -> Result<(), Error> {
        self.owners.check_allocation(allocation, self.authority)?;
        let reserved = self.owners.reserved_ordinals(allocation, self.authority)?;
        let record = plan.source().record().ok_or(Error::Context)?;
        if !std::sync::Arc::ptr_eq(record.source(), self.owners.census().source())
            || !plans.binds_allocation(allocation)
            || !std::sync::Arc::ptr_eq(plans.source(), self.owners.census().source())
            || plan.relative().is_some()
            || self.bindings.len() != self.candidate.instruments.len()
            || self.candidate.allocation.namespace() != self.owners.allocation().namespace()
            || reserved.contains(&self.candidate.master.id.ordinal())
            || self.candidate.master.id.ordinal().as_u64()
                > self.owners.allocation().high_water().as_u64()
            || !self
                .candidate
                .patterns
                .iter()
                .any(|pattern| pattern.id == plan.pattern() && pattern.length == plan.length())
        {
            return Err(Error::Context);
        }
        for (key, binding) in self.bindings {
            let Ok(ReservedProjectOwner::Instrument(owner)) = self.owner(allocation, *key)? else {
                return Err(Error::Context);
            };
            let entry = self
                .owners
                .census()
                .pools()
                .filter(|(kind, _)| *kind == ProjectOwnerKind::Instrument)
                .flat_map(|(_, pool)| pool.entries())
                .find(|entry| entry.key() == Some(*key))
                .ok_or(Error::Context)?;
            let scope = graph_field_path(
                self.owners.census().source(),
                entry.path(),
                ProjectRecordKind::Instrument,
                "patch",
            );
            if !binding.binds_source(self.owners.census().source(), &scope)
                || binding.targets() != Some(owner.graphs())
                || !self
                    .candidate
                    .instruments
                    .iter()
                    .any(|native| track_controls::matches_owner(native, owner))
            {
                return Err(Error::Context);
            }
        }
        Ok(())
    }
}
fn absolute(owner: TargetOwner, key: &str) -> Result<AbsoluteTarget, Error> {
    Ok(AbsoluteTarget {
        owner,
        parameter: ParameterSelector::Native(ParameterKey::try_from(key.to_owned())?),
    })
}

/// Kept scalar descriptor keys remain authored intent; executable availability
/// is qualified separately. Resource/routing identities never become scalars.
pub fn prepare_project_automation_target(
    context: ProjectAutomationTargetContext<'_>,
    allocation: &AllocationBatch,
    plans: &ProjectPatternAutomationPlans,
    lane: synth_project_v2::identity::AutomationLaneId,
) -> Result<ProjectedAutomationTarget, Error> {
    let plan = plans
        .lanes()
        .iter()
        .find(|plan| plan.id() == lane)
        .ok_or(Error::Context)?;
    context.check(allocation, plans, plan)?;
    let mut result = ProjectedAutomationTarget {
        target: None,
        omission: None,
        capabilities: Vec::new(),
        unknown: Vec::new(),
    };
    let record = plan.source().record().ok_or(Error::Context)?;
    let field = record.field("target")?.ok_or(Error::Context)?;
    let tag = ProjectSourceRecord::capture(
        record.source().clone(),
        field.path().clone(),
        ProjectRecordKind::ModTargetKind,
        plan.source().field_limit(),
    )?;
    let resolved = resolve(
        &context,
        allocation,
        &tag,
        plan.source().field_limit(),
        &mut result,
    )?;
    match resolved {
        Ok(target) => result.target = Some(target),
        Err(reason) => result.omission = Some(reason),
    }
    Ok(result)
}

fn resolve(
    context: &ProjectAutomationTargetContext<'_>,
    allocation: &AllocationBatch,
    tag: &ProjectSourceRecord,
    fields: SourceRecordFieldCount,
    result: &mut ProjectedAutomationTarget,
) -> Result<Resolution, Error> {
    if let Some(global) = tag.field("Global")? {
        return if serde_json::from_str::<LegacyModGlobalParameter>(global.raw()).is_ok() {
            result
                .capabilities
                .push("v1_automation_master_volume_writes_stored_state");
            Ok(Ok(absolute(
                TargetOwner::Bus(context.candidate.master.id),
                "volume",
            )?))
        } else {
            Ok(Err(Omission::InvalidValue))
        };
    }
    for (key, kind) in [
        ("Track", ProjectRecordKind::ModTrackTarget),
        ("Instrument", ProjectRecordKind::ModInstrumentTarget),
        ("Module", ProjectRecordKind::ModModuleTarget),
    ] {
        let Some(field) = tag.field(key)? else {
            continue;
        };
        if !field.raw().starts_with(['{', '[']) {
            return Ok(Err(Omission::InvalidValue));
        }
        let body =
            ProjectSourceRecord::capture(tag.source().clone(), field.path().clone(), kind, fields)?;
        result.unknown.extend(body.unknown_fields().cloned());
        return match key {
            "Track" => track(context, allocation, &body),
            "Instrument" => instrument(context, allocation, &body, result),
            _ => explicit_module(context, allocation, &body, result),
        };
    }
    Ok(Err(Omission::InvalidValue))
}
fn track(
    context: &ProjectAutomationTargetContext<'_>,
    allocation: &AllocationBatch,
    body: &ProjectSourceRecord,
) -> Result<Resolution, Error> {
    let key = body.field("track")?.and_then(|field| {
        serde_json::from_str::<
            crate::authoring::copy::legacy_modules::library::instruments::mixer::LegacyTrackKey,
        >(field.raw())
        .ok()
    });
    let parameter = body
        .field("param")?
        .and_then(|field| serde_json::from_str::<LegacyModTrackParameter>(field.raw()).ok());
    let (Some(key), Some(parameter)) = (key, parameter) else {
        return Ok(Err(Omission::InvalidValue));
    };
    let owner = match context.owner(allocation, ProjectOwnerKey::Track(key))? {
        Ok(ReservedProjectOwner::Track(id))
            if context
                .candidate
                .tracks
                .iter()
                .any(|track| matches!(track, Track::Instrument(track) if track.id == id)) =>
        {
            id
        }
        Ok(ReservedProjectOwner::Track(_)) => return Ok(Err(Omission::DependentOmission)),
        Err(reason) => return Ok(Err(reason)),
        _ => return Err(Error::Context),
    };
    let key = match parameter {
        LegacyModTrackParameter::Volume => "volume",
        LegacyModTrackParameter::Pan => "pan",
        LegacyModTrackParameter::Mute => "mute",
        LegacyModTrackParameter::Pitch => "pitch",
    };
    Ok(Ok(absolute(TargetOwner::Track(owner), key)?))
}
fn instrument_owner(
    context: &ProjectAutomationTargetContext<'_>,
    allocation: &AllocationBatch,
    body: &ProjectSourceRecord,
) -> Result<Result<(ProjectOwnerKey, ReservedInstrumentOwner), Omission>, Error> {
    let Some(instrument) = body
        .field("instrument")?
        .and_then(|field| serde_json::from_str::<synth_core::InstrumentId>(field.raw()).ok())
    else {
        return Ok(Err(Omission::InvalidIdentity));
    };
    let key = ProjectOwnerKey::Instrument(instrument);
    Ok(match context.owner(allocation, key)? {
        Ok(ReservedProjectOwner::Instrument(owner))
            if context
                .candidate
                .instruments
                .iter()
                .any(|native| native.id == owner.instrument()) =>
        {
            Ok((key, owner))
        }
        Ok(ReservedProjectOwner::Instrument(_)) => Err(Omission::DependentOmission),
        Err(reason) => Err(reason),
        _ => return Err(Error::Context),
    })
}
fn instrument(
    context: &ProjectAutomationTargetContext<'_>,
    allocation: &AllocationBatch,
    body: &ProjectSourceRecord,
    result: &mut ProjectedAutomationTarget,
) -> Result<Resolution, Error> {
    let (key, owner) = match instrument_owner(context, allocation, body)? {
        Ok(owner) => owner,
        Err(reason) => return Ok(Err(reason)),
    };
    let Some(parameter) = body
        .field("param")?
        .and_then(|field| serde_json::from_str::<LegacyModInstrumentParameter>(field.raw()).ok())
    else {
        return Ok(Err(Omission::InvalidValue));
    };
    use LegacyModInstrumentParameter as P;
    let (kind, parameter) = match parameter {
        P::Volume | P::Pan => {
            result
                .capabilities
                .push("v1_automation_instrument_mix_writes_stored_state");
            return Ok(Ok(absolute(
                TargetOwner::Channel(owner.channel()),
                if parameter == P::Volume {
                    "volume"
                } else {
                    "pan"
                },
            )?));
        }
        P::FilterCutoff => (ModuleType::Filter, "cutoff"),
        P::FilterResonance => (ModuleType::Filter, "resonance"),
        P::Attack => (ModuleType::Envelope, "attack"),
        P::Decay => (ModuleType::Envelope, "decay"),
        P::Sustain => (ModuleType::Envelope, "sustain"),
        P::Release => (ModuleType::Envelope, "release"),
    };
    let bindings = context.bindings.get(&key).ok_or(Error::Context)?;
    let address = match bindings.source_voice_winner(kind) {
        crate::conversion::graph_parts::SourceVoiceWinner::Address(address) => address,
        crate::conversion::graph_parts::SourceVoiceWinner::Missing => {
            return Ok(Err(Omission::InvalidIdentity));
        }
        crate::conversion::graph_parts::SourceVoiceWinner::SessionDependent => {
            result
                .capabilities
                .push("v1_automation_instrument_headless_gui_winner_unrepresented");
            return Ok(Err(Omission::UnsupportedKind));
        }
    };
    module(
        context,
        key,
        owner,
        &address.to_string(),
        parameter,
        Some(kind),
        result,
    )
}
fn explicit_module(
    context: &ProjectAutomationTargetContext<'_>,
    allocation: &AllocationBatch,
    body: &ProjectSourceRecord,
    result: &mut ProjectedAutomationTarget,
) -> Result<Resolution, Error> {
    let (key, owner) = match instrument_owner(context, allocation, body)? {
        Ok(owner) => owner,
        Err(reason) => return Ok(Err(reason)),
    };
    let kind = body
        .field("module_type")?
        .and_then(|field| serde_json::from_str::<ModuleType>(field.raw()).ok());
    let instance = body
        .field("instance")?
        .and_then(|field| serde_json::from_str::<u16>(field.raw()).ok());
    let parameter = body
        .field("param_id")?
        .and_then(|field| serde_json::from_str::<String>(field.raw()).ok());
    let (Some(kind), Some(instance), Some(parameter)) = (kind, instance, parameter) else {
        return Ok(Err(Omission::InvalidValue));
    };
    module(
        context,
        key,
        owner,
        &format!("{}-{instance}", kind.prefix()),
        &parameter,
        None,
        result,
    )
}
fn module(
    context: &ProjectAutomationTargetContext<'_>,
    key: ProjectOwnerKey,
    owner: ReservedInstrumentOwner,
    address: &str,
    parameter: &str,
    instrument_kind: Option<ModuleType>,
    result: &mut ProjectedAutomationTarget,
) -> Result<Resolution, Error> {
    let bindings = context.bindings.get(&key).ok_or(Error::Context)?;
    let binding =
        match bindings.resolve(context.owners.census().source(), bindings.scope(), address)? {
            ModuleResolution::Retained(binding) => binding,
            ModuleResolution::Omitted => return Ok(Err(Omission::DependentOmission)),
            _ => return Ok(Err(Omission::InvalidIdentity)),
        };
    let native = context
        .candidate
        .instruments
        .iter()
        .find(|native| native.id == owner.instrument())
        .ok_or(Error::Context)?;
    let graph = if binding.graph() == native.patch.graph.id {
        &native.patch.graph
    } else if binding.graph() == native.channel.inserts.id {
        result
            .capabilities
            .push("v1_automation_effect_chain_target_was_inactive");
        &native.channel.inserts
    } else {
        return Err(Error::Context);
    };
    let node = graph
        .nodes
        .iter()
        .find(|node| node.id == binding.node())
        .ok_or(Error::Context)?;
    let parameter = match ParameterKey::try_from(parameter.to_owned()) {
        Ok(parameter) => parameter,
        Err(_) => return Ok(Err(Omission::InvalidValue)),
    };
    let mismatch = instrument_kind.is_some_and(|kind| kind != binding.kind());
    if mismatch {
        result
            .capabilities
            .push("v1_automation_instrument_descriptor_target_was_inactive");
    }
    let address_kind = address
        .parse::<crate::authoring::copy::legacy_modules::LegacyModuleAddress>()
        .map_err(|_| Error::Context)?
        .kind();
    if binding.kind() == ModuleType::SignalMonitor
        || address_kind == ModuleType::SignalMonitor
        || binding.kind().is_visualizer()
        || address_kind.is_visualizer()
    {
        result
            .capabilities
            .push("v1_automation_signal_monitor_visualizer_session_dispatch_not_qualified");
    }
    let parameter = match &node.definition {
        NodeDefinition::Script(script) => {
            if mismatch {
                return Ok(Err(Omission::SourceIgnored));
            }
            let Some(id) = script.parameters().get(&parameter) else {
                result
                    .capabilities
                    .push("v1_automation_script_parameter_target_unreserved");
                return Ok(Err(Omission::InvalidIdentity));
            };
            result
                .capabilities
                .push("v1_automation_script_parameter_activation_not_qualified");
            ParameterSelector::Script(id)
        }
        NodeDefinition::Sampler(_) if parameter.as_str() == "sample_select" => {
            result
                .capabilities
                .push("v1_automation_sample_identity_target_unrepresented");
            return Ok(Err(Omission::SourceIgnored));
        }
        NodeDefinition::ModMatrix(matrix) => {
            use synth_project_v2::mod_matrix::ModMatrixParameter as P;
            for slot in matrix.slots() {
                if parameter == slot.position.parameter_key(P::Source)?
                    || parameter == slot.position.parameter_key(P::Destination)?
                {
                    result
                        .capabilities
                        .push("v1_automation_routing_selector_target_unrepresented");
                    return Ok(Err(Omission::SourceIgnored));
                }
            }
            ParameterSelector::Native(parameter)
        }
        _ => ParameterSelector::Native(parameter),
    };
    result
        .capabilities
        .push("v1_automation_module_descriptor_admission_not_qualified");
    Ok(Ok(AbsoluteTarget {
        owner: TargetOwner::Node(binding.node()),
        parameter,
    }))
}
