use super::*;
use serde::Deserialize;
use synth_project_v2::{sampling::UnitValue, values::CanvasCoordinate};
pub(super) fn scope(
    state: &mut State,
    record: &ProjectSourceRecord,
) -> Result<ModGridScope, ProjectModGridError> {
    #[derive(Deserialize)]
    enum Source {
        Global,
        Track,
    }
    let field = record.field("scope")?;
    let parsed = field
        .as_ref()
        .and_then(|f| serde_json::from_str::<Source>(f.raw()).ok());
    if parsed.is_none()
        && let Some(field) = &field
    {
        state.rows.push(Row::RejectedValue(field.path().clone()));
    }
    let reason = Some(if field.is_none() {
        Normalization::SourceDefault
    } else if parsed.is_some() {
        Normalization::SourceType
    } else {
        Normalization::NativeDefault
    });
    state.field(
        record,
        "scope",
        "/scope".into(),
        reason,
        "v1_mod_grid_scope_v1",
    )?;
    state.unit_projection::<Source>(record, "scope", "/scope".into(), "v1_mod_grid_scope_v1")?;
    Ok(if matches!(parsed, Some(Source::Track)) {
        ModGridScope::Track
    } else {
        ModGridScope::Global
    })
}
pub(super) fn color(
    state: &mut State,
    record: &ProjectSourceRecord,
) -> Result<Option<ProjectColor>, ProjectModGridError> {
    #[derive(Deserialize)]
    struct Color {
        r: u8,
        g: u8,
        b: u8,
    }
    let field = record.field("color")?;
    let parsed = field
        .as_ref()
        .and_then(|f| serde_json::from_str::<Option<Color>>(f.raw()).ok());
    if let Some(field) = &field
        && let Some(color) = source::record(state, field.path(), ProjectRecordKind::NoteColor)?
    {
        state.unknown(&color);
    }
    if parsed.is_none()
        && let Some(field) = &field
    {
        state.rows.push(Row::RejectedValue(field.path().clone()));
    }
    let reason = Some(if field.is_none() {
        Normalization::SourceDefault
    } else if parsed.is_some() {
        Normalization::SourceType
    } else {
        Normalization::NativeDefault
    });
    if let Some(Some(_)) = &parsed
        && let Some(field) = &field
        && let Some(color) = source::record(state, field.path(), ProjectRecordKind::NoteColor)?
    {
        for (index, key) in ["r", "g", "b"].iter().enumerate() {
            state.projection(
                &color,
                key,
                format!("/color/{index}"),
                "v1_mod_grid_rgb_color_v1",
            )?;
        }
    }
    state.field(
        record,
        "color",
        "/color".into(),
        reason,
        "v1_mod_grid_rgb_color_v1",
    )?;
    Ok(parsed
        .flatten()
        .map(|c| ProjectColor::new([c.r, c.g, c.b, 255])))
}
fn scalar<T: DeserializeOwned + Serialize>(
    state: &mut State,
    record: &ProjectSourceRecord,
    key: &str,
    destination: String,
    default: &str,
) -> Result<T, ProjectModGridError> {
    let field = record.field(key)?;
    let source = field
        .as_ref()
        .and_then(|f| serde_json::from_str::<f32>(f.raw()).ok());
    let value = source
        .filter(|v| v.is_finite())
        .and_then(|v| serde_json::to_string(&v).ok())
        .and_then(|raw| serde_json::from_str::<T>(&raw).ok());
    let defaulted = value.is_none();
    if defaulted && let Some(field) = &field {
        state.rows.push(Row::RejectedValue(field.path().clone()));
    }
    let value = match value {
        Some(v) => v,
        None => serde_json::from_str(default)?,
    };
    if field
        .as_ref()
        .zip(source)
        .is_some_and(|(f, v)| crate::conversion::parameters::decimal_changed(f.raw(), v))
    {
        state.field(
            record,
            key,
            destination.clone(),
            Some(Normalization::SourceNumeric),
            "v1_mod_grid_direct_f32_decode_v1",
        )?;
    }
    state.field(
        record,
        key,
        destination,
        if defaulted {
            Some(if field.is_none() {
                Normalization::SourceDefault
            } else {
                Normalization::NativeDefault
            })
        } else {
            Some(Normalization::SourceType)
        },
        "v1_mod_grid_scalar_v1",
    )?;
    Ok(value)
}
pub(super) fn node(
    context: &ProjectModGridContext<'_>,
    allocation: &mut AllocationBatch,
    state: &mut State,
    body: &ProjectSourceRecord,
    tag: &str,
    target: ParameterTarget,
    path: &str,
) -> Result<Option<(ModGridConfig, Option<ModuleTrace>)>, ProjectModGridError> {
    let ParameterTarget { graph, node: id } = target;
    state.unknown(body);
    let (config, trace) = match tag {
        "Module" => {
            let kind = body
                .field("module_type")?
                .and_then(|f| serde_json::from_str::<ModuleType>(f.raw()).ok());
            let Some(kind) = kind else {
                state.omitted(body.path().clone(), Omission::InvalidValue);
                return Ok(None);
            };
            if kind == ModuleType::AudioScript {
                let scope = body
                    .path()
                    .parent()
                    .and_then(|node| node.parent())
                    .and_then(|nodes| nodes.parent())
                    .ok_or(ProjectModGridError::Context)?;
                state.capability(
                    scope,
                    graph,
                    "v1_mod_grid_audio_script_domain_unrepresented",
                );
                state.omitted(body.path().clone(), Omission::UnsupportedKind);
                return Ok(None);
            }
            let Some(module) = context.catalogue.module(state.source.version(), kind) else {
                state.omitted(body.path().clone(), Omission::UnsupportedKind);
                return Ok(None);
            };
            let (definition, trace) = if kind == ModuleType::Script {
                let trace = scripts::ModScriptTrace::prepare(
                    body,
                    id,
                    allocation.allocate()?,
                    context.limits.parameters_per_module,
                )?;
                (
                    trace.definition(),
                    Some(ModuleTrace::Script(Box::new(trace))),
                )
            } else if kind == ModuleType::ModMatrix {
                let trace = crate::conversion::matrix::nodes::MatrixNodeTrace::stage_mod_grid(
                    state.source.clone(),
                    body.path().clone(),
                    ParameterTarget { graph, node: id },
                    module,
                    ModGridParameterLimits {
                        fields: state.fields,
                        entries: context.limits.parameters_per_module,
                    },
                    allocation,
                )?;
                (
                    trace.definition().clone(),
                    Some(ModuleTrace::Matrix(Box::new(trace))),
                )
            } else if kind == ModuleType::Sampler {
                let resources = context
                    .resources
                    .as_ref()
                    .ok_or(ProjectModGridError::Context)?;
                let converted = crate::conversion::sampler::convert_mod_grid_sampler_node(
                    resources.capture().clone(),
                    body.path().clone(),
                    ParameterTarget { graph, node: id },
                    module,
                    resources.clone(),
                    ModGridParameterLimits {
                        fields: state.fields,
                        entries: context.limits.parameters_per_module,
                    },
                )?;
                state.resources.push(converted.trace);
                let Some(definition) = converted.definition else {
                    return Ok(None);
                };
                (definition, None)
            } else {
                let converted = convert_mod_grid_parameters(
                    state.source.clone(),
                    body.path().clone(),
                    ParameterTarget { graph, node: id },
                    module,
                    ModGridParameterLimits {
                        fields: state.fields,
                        entries: context.limits.parameters_per_module,
                    },
                )?;
                let (definition, trace) = converted.into_parts();
                (definition, Some(ModuleTrace::Scalar(Box::new(trace))))
            };
            let seed = state
                .value::<Option<u64>>(
                    body,
                    "seed",
                    format!("{path}/config/module/seed"),
                    "null",
                    true,
                )?
                .map(ModModuleSeed::new);
            state.transform(
                &format!("{path}/config/module/seed"),
                "v1_mod_grid_seed_request_v1",
            );
            let definition_destination = if kind == ModuleType::Script {
                format!("{path}/config/module/definition/script/domain")
            } else if kind == ModuleType::ModMatrix {
                format!("{path}/config/module/definition/mod_matrix/grid_size")
            } else {
                format!("{path}/config/module/definition")
            };
            state.field(
                body,
                "module_type",
                definition_destination.clone(),
                Some(Normalization::SourceType),
                "v1_mod_grid_module_definition_v1",
            )?;
            state.unit_projection::<ModuleType>(
                body,
                "module_type",
                definition_destination,
                "v1_mod_grid_module_definition_v1",
            )?;
            state.capability(
                body.path().clone(),
                id,
                if kind.is_voice_module() {
                    "v1_mod_grid_host_seed_salt_not_qualified"
                } else {
                    "v1_mod_grid_unhosted_seed_not_applied"
                },
            );
            (
                ModGridConfig::Module {
                    definition: Box::new(definition),
                    seed,
                },
                trace,
            )
        }
        "Macro" => (
            ModGridConfig::Macro {
                name: state.value(
                    body,
                    "name",
                    format!("{path}/config/macro/name"),
                    "\"\"",
                    false,
                )?,
                value: scalar::<UnitValue>(
                    state,
                    body,
                    "value",
                    format!("{path}/config/macro/value"),
                    "0.0",
                )?,
            },
            None,
        ),
        "Transport" => {
            #[derive(Deserialize)]
            enum Source {
                BeatPhase,
                BarPhase,
                Tempo,
                PositionBeats,
            }
            let field = body.field("source")?;
            let parsed = field
                .as_ref()
                .and_then(|f| serde_json::from_str::<Source>(f.raw()).ok());
            if parsed.is_none()
                && let Some(field) = &field
            {
                state.rows.push(Row::RejectedValue(field.path().clone()));
            }
            let source = match parsed {
                Some(Source::BarPhase) => ModTransportSource::BarPhase,
                Some(Source::Tempo) => ModTransportSource::Tempo,
                Some(Source::PositionBeats) => ModTransportSource::PositionBeats,
                _ => ModTransportSource::BeatPhase,
            };
            state.field(
                body,
                "source",
                format!("{path}/config/transport/source"),
                Some(if field.is_none() {
                    Normalization::SourceDefault
                } else if parsed.is_some() {
                    Normalization::SourceType
                } else {
                    Normalization::NativeDefault
                }),
                "v1_mod_grid_transport_source_v1",
            )?;
            state.unit_projection::<Source>(
                body,
                "source",
                format!("{path}/config/transport/source"),
                "v1_mod_grid_transport_source_v1",
            )?;
            (ModGridConfig::Transport { source }, None)
        }
        "MidiCc" => {
            let cc = state.value::<synth_core::MidiCcNumber>(
                body,
                "cc",
                format!("{path}/config/midi_cc/cc"),
                "0",
                true,
            )?;
            let channel = state
                .value::<Option<u8>>(
                    body,
                    "channel",
                    format!("{path}/config/midi_cc/channel"),
                    "null",
                    true,
                )?
                .map_or(ModMidiChannelSelection::Omni {}, |channel| {
                    ModMidiChannelSelection::ChannelRequest(ModMidiChannelRequest::new(channel))
                });
            state.transform(
                &format!("{path}/config/midi_cc/channel"),
                "v1_mod_grid_midi_channel_request_v1",
            );
            (
                ModGridConfig::MidiCc {
                    version: ModMidiCcVersion,
                    cc: synth_core_v2::MidiCcNumber::new(cc.as_u8()).map_err(|_| {
                        ProjectModGridError::Value(synth_project_v2::values::ValueError::Range)
                    })?,
                    channel,
                },
                None,
            )
        }
        "Target" => {
            let Some(target) = targets::target(
                context,
                allocation,
                state,
                body,
                &format!("{path}/config/target/target"),
                id,
            )?
            else {
                if !state
                    .rows
                    .iter()
                    .any(|row| matches!(row,Row::OmittedValue(path,_) if path==body.path()))
                {
                    state.omitted(body.path().clone(), Omission::DependentOmission);
                }
                return Ok(None);
            };
            let amount = scalar(
                state,
                body,
                "amount",
                format!("{path}/config/target/amount"),
                "0.0",
            )?;
            let field = body.field("combine")?;
            #[derive(Deserialize)]
            enum SourceCombine {
                Add,
            }
            let valid = field
                .as_ref()
                .is_some_and(|field| serde_json::from_str::<SourceCombine>(field.raw()).is_ok());
            if !valid && let Some(field) = &field {
                state.rows.push(Row::RejectedValue(field.path().clone()));
            }
            state.field(
                body,
                "combine",
                format!("{path}/config/target/combine"),
                Some(if field.is_none() {
                    Normalization::SourceDefault
                } else if valid {
                    Normalization::SourceType
                } else {
                    Normalization::NativeDefault
                }),
                "v1_mod_grid_additive_combine_v1",
            )?;
            state.unit_projection::<SourceCombine>(
                body,
                "combine",
                format!("{path}/config/target/combine"),
                "v1_mod_grid_additive_combine_v1",
            )?;
            (
                ModGridConfig::Target {
                    target,
                    amount,
                    combine: ModCombine::Add,
                },
                None,
            )
        }
        "AudioTap" => {
            let Some(source) = taps::convert(context, allocation, state, body, id, path)? else {
                return Ok(None);
            };
            (ModGridConfig::AudioTap { source }, None)
        }
        _ => {
            state.omitted(body.path().clone(), Omission::UnsupportedKind);
            return Ok(None);
        }
    };
    if body.is_empty() {
        let fields: &[&str] = match tag {
            "Macro" => &["macro/name", "macro/value"],
            "Transport" => &["transport/source"],
            "MidiCc" => &["midi_cc/cc", "midi_cc/channel"],
            _ => &[],
        };
        for field in fields {
            state.empty_default(body, format!("{path}/config/{field}"));
        }
    }
    Ok(Some((config, trace)))
}
pub(super) fn description(
    state: &mut State,
    graph: &ProjectSourceRecord,
    key: LegacyModNodeKey,
    paths: &[JsonPointer],
    destination: String,
) -> Result<String, ProjectModGridError> {
    let matching: Vec<_> = paths
        .iter()
        .filter(|path| source::key(path) == Some(key))
        .collect();
    let Some(path) = matching.first().filter(|_| matching.len() == 1) else {
        for path in &matching {
            state.omitted((*path).clone(), Omission::InvalidIdentity);
        }
        let valid_map = graph
            .field("node_descriptions")?
            .is_none_or(|field| field.raw().starts_with('{'));
        state.field(
            graph,
            "node_descriptions",
            destination,
            Some(if matching.is_empty() && valid_map {
                Normalization::SourceDefault
            } else {
                Normalization::NativeDefault
            }),
            "v1_mod_grid_node_description_default_v1",
        )?;
        return Ok(String::new());
    };
    let parsed = state
        .source
        .value(path)
        .and_then(|raw| serde_json::from_str::<String>(raw).ok());
    state.rows.push(Row::Field {
        origin: FieldOrigin::Source,
        source: (*path).clone(),
        destination,
        reason: parsed.is_none().then_some(Normalization::NativeDefault),
        policy: "v1_mod_grid_node_description_v1",
    });
    if parsed.is_none() {
        state.rows.push(Row::RejectedValue((*path).clone()));
    }
    Ok(parsed.unwrap_or_default())
}
pub(super) fn layout(
    state: &mut State,
    id: synth_project_v2::identity::EditorLayoutId,
    graph: GraphId,
    keys: &BTreeMap<LegacyModNodeKey, NodeId>,
    positions: &[JsonPointer],
    declared: &BTreeSet<LegacyModNodeKey>,
) -> Result<GraphLayout, ProjectModGridError> {
    let mut nodes = vec![];
    let mut counts = BTreeMap::new();
    for path in positions {
        if let Some(key) = source::key(path) {
            *counts.entry(key).or_insert(0usize) += 1;
        }
    }
    let mut ordered: Vec<_> = positions.iter().collect();
    ordered.sort_by_key(|path| source::key(path).and_then(|key| keys.get(&key)).copied());
    for path in ordered {
        let Some(key) = source::key(path) else {
            state.omitted(path.clone(), Omission::InvalidIdentity);
            continue;
        };
        if counts.get(&key) != Some(&1) {
            state.omitted(path.clone(), Omission::InvalidIdentity);
            continue;
        }
        let Some(node) = keys.get(&key) else {
            state.omitted(
                path.clone(),
                if declared.contains(&key) {
                    Omission::DependentOmission
                } else {
                    Omission::InvalidIdentity
                },
            );
            continue;
        };
        let Some(position) = source::record(state, path, ProjectRecordKind::NotePosition)? else {
            state.omitted(path.clone(), Omission::InvalidValue);
            continue;
        };
        let index = nodes.len();
        let x = scalar::<CanvasCoordinate>(
            state,
            &position,
            "x",
            format!("@layout/nodes/{index}/position/x"),
            "0.0",
        )?;
        let y = scalar::<CanvasCoordinate>(
            state,
            &position,
            "y",
            format!("@layout/nodes/{index}/position/y"),
            "0.0",
        )?;
        if position.is_empty() {
            for component in ["x", "y"] {
                state.empty_default(
                    &position,
                    format!("@layout/nodes/{index}/position/{component}"),
                );
            }
        }
        state.unknown(&position);
        nodes.push(NodeLayout {
            node: *node,
            position: CanvasPosition { x, y },
        });
    }
    Ok(GraphLayout {
        version: EditorLayoutVersion,
        id,
        scope: EditorLayoutScope::Graph { graph },
        nodes,
        groups: vec![],
        viewport: None,
    })
}
