use super::*;
use crate::authoring::copy::legacy_modules::{
    LegacyModuleAddress, LegacyModuleInstance, library::instruments::mixer::LegacyTrackKey,
};
use synth_project_v2::{
    automation::{AbsoluteTarget, TargetOwner},
    parameter_reference::ParameterSelector,
    timeline::{MixParameter, RelativeTarget},
    values::ParameterKey,
};
pub(super) fn validate_context(
    context: &ProjectModGridContext<'_>,
    allocation: &AllocationBatch,
) -> Result<(), ProjectModGridError> {
    let reserved = context
        .owners
        .reserved_ordinals(allocation, context.authority)?;
    if reserved.contains(&context.candidate.master.id.ordinal())
        || context.candidate.master.id.ordinal().as_u64()
            > context.owners.allocation().high_water().as_u64()
    {
        return Err(ProjectModGridError::Context);
    }
    let mut tracks = BTreeSet::new();
    for track in &context.candidate.tracks {
        if !tracks.insert(track.id()) {
            return Err(ProjectModGridError::Context);
        }
        if matches!(track, Track::Automation(_)) {
            if reserved.contains(&track.id().ordinal()) {
                return Err(ProjectModGridError::Context);
            }
            continue;
        }
        let mut found = false;
        for (kind, pool) in context.owners.census().pools() {
            if kind != ProjectOwnerKind::Track {
                continue;
            }
            for entry in pool.entries() {
                if let Some(key) = entry.key()
                    && matches!(context.owners.resolve(context.owners.census().source(),allocation,context.authority,key)?,ReservedOwnerResolution::Reserved(ReservedProjectOwner::Track(id)) if *id==track.id())
                {
                    found = true;
                }
            }
        }
        if !found {
            return Err(ProjectModGridError::Context);
        }
    }
    if context.bindings.len() != context.candidate.instruments.len() {
        return Err(ProjectModGridError::Context);
    }
    for (key, bindings) in context.bindings {
        let ReservedOwnerResolution::Reserved(ReservedProjectOwner::Instrument(owner)) =
            context.owners.resolve(
                context.owners.census().source(),
                allocation,
                context.authority,
                *key,
            )?
        else {
            return Err(ProjectModGridError::Context);
        };
        let Some((_, pool)) = context
            .owners
            .census()
            .pools()
            .find(|(kind, _)| *kind == ProjectOwnerKind::Instrument)
        else {
            return Err(ProjectModGridError::Context);
        };
        let entry = pool
            .entries()
            .iter()
            .find(|entry| entry.key() == Some(*key))
            .ok_or(ProjectModGridError::Context)?;
        let scope = graph_field_path(
            context.owners.census().source(),
            entry.path(),
            ProjectRecordKind::Instrument,
            "patch",
        );
        if !bindings.binds_source(context.owners.census().source(), &scope)
            || bindings.targets() != Some(owner.graphs())
            || !context
                .candidate
                .instruments
                .iter()
                .any(|instrument| super::super::track_controls::matches_owner(instrument, *owner))
        {
            return Err(ProjectModGridError::Context);
        }
    }
    Ok(())
}
fn owner(
    context: &ProjectModGridContext<'_>,
    allocation: &AllocationBatch,
    key: ProjectOwnerKey,
) -> Result<Result<ReservedProjectOwner, Omission>, ProjectModGridError> {
    Ok(
        match context.owners.resolve(
            context.owners.census().source(),
            allocation,
            context.authority,
            key,
        )? {
            ReservedOwnerResolution::Reserved(owner) => Ok(*owner),
            ReservedOwnerResolution::Ambiguous(_)
            | ReservedOwnerResolution::Undeclared
            | ReservedOwnerResolution::AbsentPool(_) => Err(Omission::InvalidIdentity),
            ReservedOwnerResolution::UnavailablePool(_) => Err(Omission::DependentOmission),
        },
    )
}
pub(super) fn track(
    context: &ProjectModGridContext<'_>,
    allocation: &AllocationBatch,
    key: LegacyTrackKey,
) -> Result<Result<synth_project_v2::identity::TrackId, Omission>, ProjectModGridError> {
    Ok(
        match owner(context, allocation, ProjectOwnerKey::Track(key))? {
            Ok(ReservedProjectOwner::Track(id)) => {
                if context
                    .candidate
                    .tracks
                    .iter()
                    .any(|t| matches!(t,Track::Instrument(track) if track.id==id))
                {
                    Ok(id)
                } else {
                    Err(Omission::DependentOmission)
                }
            }
            Ok(_) => return Err(ProjectModGridError::Context),
            Err(reason) => Err(reason),
        },
    )
}
pub(super) fn assignments(
    context: &ProjectModGridContext<'_>,
    allocation: &AllocationBatch,
    state: &mut State,
    record: &ProjectSourceRecord,
    paths: &[JsonPointer],
) -> Result<Vec<synth_project_v2::identity::TrackId>, ProjectModGridError> {
    let mut result = vec![];
    for path in paths {
        let source = state
            .source
            .value(path)
            .and_then(|raw| serde_json::from_str::<LegacyTrackKey>(raw).ok());
        let resolved = match source {
            Some(source) => track(context, allocation, source)?,
            None => Err(Omission::InvalidIdentity),
        };
        match resolved {
            Ok(id) => {
                state.rows.push(Row::Field {
                    origin: FieldOrigin::Source,
                    source: path.clone(),
                    destination: format!("/assigned_tracks/{}", result.len()),
                    reason: Some(Normalization::SourceType),
                    policy: "v1_mod_grid_assignment_to_reserved_track_v1",
                });
                result.push(id);
            }
            Err(reason) => state.omitted(path.clone(), reason),
        }
    }
    let field = record.field("assigned_tracks")?;
    if let Some(field) = &field
        && !field.raw().starts_with('[')
    {
        state.rows.push(Row::RejectedValue(field.path().clone()));
    }
    state.field(
        record,
        "assigned_tracks",
        "/assigned_tracks".into(),
        Some(if field.is_none() {
            Normalization::SourceDefault
        } else if field.is_some_and(|f| f.raw().starts_with('[')) {
            Normalization::SourceType
        } else {
            Normalization::NativeDefault
        }),
        "v1_mod_grid_assignment_sequence_v1",
    )?;
    Ok(result)
}
fn absolute(owner: TargetOwner, key: &str) -> Result<ModGridTarget, ProjectModGridError> {
    Ok(ModGridTarget::Absolute(AbsoluteTarget {
        owner,
        parameter: ParameterSelector::Native(ParameterKey::try_from(key.to_owned())?),
    }))
}
fn module_address(
    kind: ModuleType,
    instance: LegacyModuleInstance,
) -> Result<LegacyModuleAddress, ProjectModGridError> {
    format!("{}-{}", kind.prefix(), instance.as_u16())
        .parse()
        .map_err(|_| ProjectModGridError::Context)
}
fn module_target(
    context: &ProjectModGridContext<'_>,
    allocation: &AllocationBatch,
    state: &mut State,
    instrument: synth_core::InstrumentId,
    address: LegacyModuleAddress,
    key: &str,
) -> Result<Result<ModGridTarget, Omission>, ProjectModGridError> {
    let resolved = owner(context, allocation, ProjectOwnerKey::Instrument(instrument))?;
    let owner = match resolved {
        Ok(ReservedProjectOwner::Instrument(owner)) => owner,
        Ok(_) => return Err(ProjectModGridError::Context),
        Err(reason) => return Ok(Err(reason)),
    };
    let Some(native) = context
        .candidate
        .instruments
        .iter()
        .find(|i| i.id == owner.instrument())
    else {
        return Ok(Err(Omission::DependentOmission));
    };
    let bindings = context
        .bindings
        .get(&ProjectOwnerKey::Instrument(instrument))
        .ok_or(ProjectModGridError::Context)?;
    let address = format!(
        "{}-{}",
        address.kind().prefix(),
        address.instance().as_u16()
    );
    let resolved =
        bindings.resolve(context.owners.census().source(), bindings.scope(), &address)?;
    let binding = match resolved {
        ModuleResolution::Retained(binding) => binding,
        ModuleResolution::Omitted => return Ok(Err(Omission::DependentOmission)),
        ModuleResolution::Undeclared | ModuleResolution::InvalidAddress => {
            return Ok(Err(Omission::InvalidIdentity));
        }
    };
    let graph = if binding.graph() == native.patch.graph.id {
        &native.patch.graph
    } else if binding.graph() == native.channel.inserts.id {
        &native.channel.inserts
    } else {
        return Err(ProjectModGridError::Context);
    };
    let Some(node) = graph.nodes.iter().find(|node| node.id == binding.node()) else {
        return Err(ProjectModGridError::Context);
    };
    let key = match ParameterKey::try_from(key.to_owned()) {
        Ok(key) => key,
        Err(_) => return Ok(Err(Omission::InvalidValue)),
    };
    let parameter = match &node.definition {
        synth_project_v2::graph::NodeDefinition::Script(script) => {
            let Some(parameter) = script.parameters().get(&key) else {
                state.capability(
                    bindings.scope().clone(),
                    binding.node(),
                    "v1_mod_grid_script_parameter_target_unreserved",
                );
                return Ok(Err(Omission::InvalidIdentity));
            };
            ParameterSelector::Script(parameter)
        }
        synth_project_v2::graph::NodeDefinition::Sampler(_) if key.as_str() == "sample_select" => {
            state.capability(
                bindings.scope().clone(),
                binding.node(),
                "v1_mod_grid_sample_identity_target_unrepresented",
            );
            return Ok(Err(Omission::SourceIgnored));
        }
        synth_project_v2::graph::NodeDefinition::ModMatrix(matrix) => {
            use synth_project_v2::mod_matrix::ModMatrixParameter;
            for slot in matrix.slots() {
                if key == slot.position.parameter_key(ModMatrixParameter::Source)?
                    || key
                        == slot
                            .position
                            .parameter_key(ModMatrixParameter::Destination)?
                {
                    state.capability(
                        bindings.scope().clone(),
                        binding.node(),
                        "v1_mod_grid_routing_selector_target_unrepresented",
                    );
                    return Ok(Err(Omission::SourceIgnored));
                }
            }
            ParameterSelector::Native(key)
        }
        _ => ParameterSelector::Native(key),
    };
    if binding.graph() == native.channel.inserts.id {
        state.capability(
            bindings.scope().clone(),
            binding.node(),
            "v1_mod_grid_effect_chain_target_was_inactive",
        );
    }
    Ok(Ok(ModGridTarget::Absolute(AbsoluteTarget {
        owner: TargetOwner::Node(binding.node()),
        parameter,
    })))
}

pub(super) fn target(
    context: &ProjectModGridContext<'_>,
    allocation: &AllocationBatch,
    state: &mut State,
    body: &ProjectSourceRecord,
    destination: &str,
    id: NodeId,
) -> Result<Option<ModGridTarget>, ProjectModGridError> {
    let Some(field) = body.field("target")? else {
        state.omitted(body.path().clone(), Omission::InvalidValue);
        return Ok(None);
    };
    let Some(tag) = source::record(state, field.path(), ProjectRecordKind::ModTargetKind)? else {
        state.omitted(field.path().clone(), Omission::InvalidValue);
        return Ok(None);
    };
    if tag.shape() != SourceRecordShape::Object {
        state.omitted(tag.path().clone(), Omission::InvalidValue);
        return Ok(None);
    }
    state.unknown(&tag);
    let mut variants = vec![];
    for name in ["Instrument", "Track", "Global", "Module"] {
        if let Some(field) = tag.field(name)? {
            variants.push((name, field));
        }
    }
    if variants.len() != 1 || tag.unknown_fields().next().is_some() {
        state.omitted(tag.path().clone(), Omission::InvalidValue);
        return Ok(None);
    }
    let (name, field) = variants.pop().ok_or(ProjectModGridError::Context)?;
    let resolved = if name == "Global" {
        if serde_json::from_str::<LegacyModGlobalParameter>(field.raw()).is_ok() {
            Ok(absolute(
                TargetOwner::Bus(context.candidate.master.id),
                "volume",
            )?)
        } else {
            Err(Omission::InvalidValue)
        }
    } else {
        let kind = match name {
            "Instrument" => ProjectRecordKind::ModInstrumentTarget,
            "Track" => ProjectRecordKind::ModTrackTarget,
            _ => ProjectRecordKind::ModModuleTarget,
        };
        let Some(record) = source::record(state, field.path(), kind)? else {
            state.omitted(field.path().clone(), Omission::InvalidValue);
            return Ok(None);
        };
        state.unknown(&record);
        if name == "Track" {
            let param = record
                .field("param")?
                .and_then(|f| serde_json::from_str::<LegacyModTrackParameter>(f.raw()).ok());
            let target = match record.field("track")? {
                None => Some(None),
                Some(f) => serde_json::from_str::<Option<LegacyTrackKey>>(f.raw()).ok(),
            };
            match (param, target) {
                (Some(param), Some(track_source)) => {
                    use LegacyModTrackParameter as P;
                    let key = match param {
                        P::Volume => "volume",
                        P::Pan => "pan",
                        P::Mute => "mute",
                        P::Pitch => "pitch",
                    };
                    match track_source {
                        Some(source) => match track(context, allocation, source)? {
                            Ok(id) => Ok(absolute(TargetOwner::Track(id), key)?),
                            Err(reason) => Err(reason),
                        },
                        None => Ok(ModGridTarget::Relative(match param {
                            P::Volume => {
                                RelativeTarget::ThisTrackPerformanceMix(MixParameter::Volume)
                            }
                            P::Pan => RelativeTarget::ThisTrackPerformanceMix(MixParameter::Pan),
                            P::Mute => RelativeTarget::ThisTrackPerformanceMix(MixParameter::Mute),
                            P::Pitch => RelativeTarget::ThisTrackPitch,
                        })),
                    }
                }
                _ => Err(Omission::InvalidValue),
            }
        } else {
            let instrument = record
                .field("instrument")?
                .and_then(|f| serde_json::from_str::<synth_core::InstrumentId>(f.raw()).ok());
            if let Some(instrument) = instrument {
                if name == "Instrument" {
                    let param = record.field("param")?.and_then(|f| {
                        serde_json::from_str::<LegacyModInstrumentParameter>(f.raw()).ok()
                    });
                    use LegacyModInstrumentParameter as P;
                    match param {
                        Some(P::Volume | P::Pan) => {
                            match owner(
                                context,
                                allocation,
                                ProjectOwnerKey::Instrument(instrument),
                            )? {
                                Ok(ReservedProjectOwner::Instrument(owner)) => {
                                    if context
                                        .candidate
                                        .instruments
                                        .iter()
                                        .any(|i| i.id == owner.instrument())
                                    {
                                        Ok(absolute(
                                            TargetOwner::Channel(owner.channel()),
                                            if param == Some(P::Volume) {
                                                "volume"
                                            } else {
                                                "pan"
                                            },
                                        )?)
                                    } else {
                                        Err(Omission::DependentOmission)
                                    }
                                }
                                Ok(_) => return Err(ProjectModGridError::Context),
                                Err(reason) => Err(reason),
                            }
                        }
                        Some(param) => {
                            let (kind, key) = match param {
                                P::FilterCutoff => (ModuleType::Filter, "cutoff"),
                                P::FilterResonance => (ModuleType::Filter, "resonance"),
                                P::Attack => (ModuleType::Envelope, "attack"),
                                P::Decay => (ModuleType::Envelope, "decay"),
                                P::Sustain => (ModuleType::Envelope, "sustain"),
                                P::Release => (ModuleType::Envelope, "release"),
                                P::Volume | P::Pan => return Err(ProjectModGridError::Context),
                            };
                            module_target(
                                context,
                                allocation,
                                state,
                                instrument,
                                module_address(kind, LegacyModuleInstance::new(1))?,
                                key,
                            )?
                        }
                        None => Err(Omission::InvalidValue),
                    }
                } else {
                    let kind = record
                        .field("module_type")?
                        .and_then(|f| serde_json::from_str::<ModuleType>(f.raw()).ok());
                    let instance = record
                        .field("instance")?
                        .and_then(|f| serde_json::from_str::<u16>(f.raw()).ok());
                    let key = record
                        .field("param_id")?
                        .and_then(|f| serde_json::from_str::<String>(f.raw()).ok());
                    match (kind, instance, key) {
                        (Some(kind), Some(instance), Some(key)) => module_target(
                            context,
                            allocation,
                            state,
                            instrument,
                            module_address(kind, LegacyModuleInstance::new(instance))?,
                            &key,
                        )?,
                        _ => Err(Omission::InvalidValue),
                    }
                }
            } else {
                Err(Omission::InvalidIdentity)
            }
        }
    };
    match resolved {
        Ok(target) => {
            if matches!(&target, ModGridTarget::Absolute(target)
                if matches!(target.parameter, ParameterSelector::Script(_)))
            {
                state.capability(
                    body.path().clone(),
                    id,
                    "v1_mod_grid_script_parameter_target_activation_not_qualified",
                );
            }

            // The resolved typed target determines each selector's finest
            // concrete destination. Source fields are never covered by the
            // aggregate target row alone.
            let (owner_path, parameter_path) = projection_paths(&target, destination)?;
            if name == "Global" {
                state.unit_at::<LegacyModGlobalParameter>(
                    &field,
                    parameter_path.clone(),
                    "v1_mod_grid_target_owner_projection_v1",
                );
                state.project_at(
                    field.path().clone(),
                    parameter_path,
                    "v1_mod_grid_target_owner_projection_v1",
                );
            } else {
                let kind = match name {
                    "Instrument" => ProjectRecordKind::ModInstrumentTarget,
                    "Track" => ProjectRecordKind::ModTrackTarget,
                    _ => ProjectRecordKind::ModModuleTarget,
                };
                let record = source::record(state, field.path(), kind)?
                    .ok_or(ProjectModGridError::Context)?;
                match name {
                    "Instrument" => state.unit_projection::<LegacyModInstrumentParameter>(
                        &record,
                        "param",
                        parameter_path.clone(),
                        "v1_mod_grid_target_owner_projection_v1",
                    )?,
                    "Track" => state.unit_projection::<LegacyModTrackParameter>(
                        &record,
                        "param",
                        parameter_path.clone(),
                        "v1_mod_grid_target_owner_projection_v1",
                    )?,
                    _ => state.unit_projection::<ModuleType>(
                        &record,
                        "module_type",
                        owner_path.clone(),
                        "v1_mod_grid_target_owner_projection_v1",
                    )?,
                }
                match name {
                    "Instrument" => {
                        state.projection(
                            &record,
                            "instrument",
                            owner_path,
                            "v1_mod_grid_target_owner_projection_v1",
                        )?;
                        state.projection(
                            &record,
                            "param",
                            parameter_path,
                            "v1_mod_grid_target_owner_projection_v1",
                        )?;
                    }
                    "Track" => {
                        state.projection(
                            &record,
                            "track",
                            owner_path,
                            "v1_mod_grid_target_owner_projection_v1",
                        )?;
                        state.projection(
                            &record,
                            "param",
                            parameter_path,
                            "v1_mod_grid_target_owner_projection_v1",
                        )?;
                    }
                    _ => {
                        for key in ["instrument", "module_type", "instance"] {
                            state.projection(
                                &record,
                                key,
                                owner_path.clone(),
                                "v1_mod_grid_target_owner_projection_v1",
                            )?;
                        }
                        state.projection(
                            &record,
                            "param_id",
                            parameter_path,
                            "v1_mod_grid_target_owner_projection_v1",
                        )?;
                    }
                }
            }
            state.field(
                body,
                "target",
                destination.into(),
                Some(Normalization::SourceType),
                "v1_mod_grid_target_owner_projection_v1",
            )?;
            state.capability(
                body.path().clone(),
                id,
                "v1_mod_grid_target_dispatch_not_qualified",
            );
            Ok(Some(target))
        }
        Err(reason) => {
            state.omitted(tag.path().clone(), reason);
            Ok(None)
        }
    }
}

fn projection_paths(
    target: &ModGridTarget,
    destination: &str,
) -> Result<(String, String), ProjectModGridError> {
    Ok(match target {
        ModGridTarget::Absolute(target) => {
            let owner = match target.owner {
                TargetOwner::Track(_) => "track",
                TargetOwner::Channel(_) => "channel",
                TargetOwner::Instance(_) => "instance",
                TargetOwner::Patch(_) => "patch",
                TargetOwner::Bus(_) => "bus",
                TargetOwner::Node(_) => "node",
            };
            let parameter = match target.parameter {
                ParameterSelector::Native(_) => "native",
                ParameterSelector::Script(_) => "script",
            };
            (
                format!("{destination}/absolute/owner/{owner}"),
                format!("{destination}/absolute/parameter/{parameter}"),
            )
        }
        ModGridTarget::Relative(target) => {
            let owner = format!("{destination}/relative");
            let parameter = match target {
                RelativeTarget::ThisTrackPerformanceMix(_) => {
                    format!("{owner}/this_track_performance_mix")
                }
                RelativeTarget::ThisTrackPitch => owner.clone(),
                _ => return Err(ProjectModGridError::Context),
            };
            (owner, parameter)
        }
    })
}
