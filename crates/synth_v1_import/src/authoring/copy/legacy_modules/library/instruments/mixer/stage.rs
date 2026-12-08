use super::source::{Entry, field, read};
use super::*;
use std::collections::BTreeSet;
use synth_core::{BipolarValue, NormalizedValue};
use synth_project_v2::{
    document::{
        InstrumentTrack, ReturnBus, ReturnSend, Track, TrackMetadata, TrackPerformanceMix,
        TrackSendBinding,
    },
    sampling::UnitValue,
    timeline::Placement,
    values::{GlideTime, LinearGain, Pan, ProjectColor},
};
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Rgb {
    r: u8,
    g: u8,
    b: u8,
}
#[derive(Deserialize)]
enum Mode {
    Polyphonic,
}
const LEGACY_RESOLVED_CHANNEL_SENDS: LegacySendCount = LegacySendCount::new(16);
fn record<T: Serialize>(
    rows: &mut Vec<LegacyMixerFieldResolution>,
    path: &str,
    raw: Option<&str>,
    projected: &T,
    disposition: LegacyMixerFieldDisposition,
) -> MixerResult<()> {
    rows.push(LegacyMixerFieldResolution {
        field: path.to_owned(),
        raw: raw.map(str::to_owned),
        projected: serde_json::to_string(projected).map_err(|e| invalid(path, e.to_string()))?,
        disposition: if raw.is_none() && disposition != LegacyMixerFieldDisposition::NativeDefault {
            LegacyMixerFieldDisposition::Defaulted
        } else {
            disposition
        },
    });
    Ok(())
}
fn value<T: serde::de::DeserializeOwned>(
    entry: &Entry,
    key: &str,
    default: &str,
    path: &str,
) -> MixerResult<T> {
    read(
        entry.field(key).unwrap_or(default),
        &format!("{path}.{key}"),
    )
}
fn scalar(raw: &str, path: &str) -> MixerResult<f32> {
    crate::legacy_json::parse_legacy_scalar(raw).map_err(|e| invalid(path, e.to_string()))
}
fn unit(raw: &str, path: &str) -> MixerResult<UnitValue> {
    UnitValue::try_from(NormalizedValue::new(scalar(raw, path)?).as_f32())
        .map_err(|e| invalid(path, e.to_string()))
}
fn pan(raw: &str, path: &str) -> MixerResult<Pan> {
    Pan::try_from(BipolarValue::new(scalar(raw, path)?).as_f32())
        .map_err(|e| invalid(path, e.to_string()))
}
fn metadata(
    entry: &Entry,
    path: &str,
    rows: &mut Vec<LegacyMixerFieldResolution>,
) -> MixerResult<TrackMetadata> {
    use LegacyMixerFieldDisposition::{InterpretedV1, Retained};
    let name: String = value(entry, "name", "\"\"", path)?;
    record(
        rows,
        &format!("{path}.name"),
        entry.field("name"),
        &name,
        Retained,
    )?;
    let description: String = value(entry, "description", "\"\"", path)?;
    record(
        rows,
        &format!("{path}.description"),
        entry.field("description"),
        &description,
        Retained,
    )?;
    let rgb: Rgb = value(entry, "color", r#"{"r":100,"g":100,"b":255}"#, path)?;
    let color = ProjectColor::new([rgb.r, rgb.g, rgb.b, 255]);
    record(
        rows,
        &format!("{path}.color"),
        entry.field("color"),
        &color,
        InterpretedV1,
    )?;
    Ok(TrackMetadata {
        name,
        description,
        color,
    })
}
fn mix(
    entry: &Entry,
    path: &str,
    rows: &mut Vec<LegacyMixerFieldResolution>,
) -> MixerResult<TrackPerformanceMix> {
    use LegacyMixerFieldDisposition::{InterpretedV1, RemovedSession, Retained};
    let volume = unit(
        entry
            .field("volume")
            .ok_or_else(|| invalid(path, "required volume absent"))?,
        &format!("{path}.volume"),
    )?;
    record(
        rows,
        &format!("{path}.volume"),
        entry.field("volume"),
        &volume,
        InterpretedV1,
    )?;
    let pan = pan(
        entry
            .field("pan")
            .ok_or_else(|| invalid(path, "required pan absent"))?,
        &format!("{path}.pan"),
    )?;
    record(
        rows,
        &format!("{path}.pan"),
        entry.field("pan"),
        &pan,
        InterpretedV1,
    )?;
    let mute: bool = value(entry, "mute", "false", path)?;
    record(
        rows,
        &format!("{path}.mute"),
        entry.field("mute"),
        &mute,
        Retained,
    )?;
    let _solo: bool = value(entry, "solo", "false", path)?;
    record(
        rows,
        &format!("{path}.solo"),
        entry.field("solo"),
        &Option::<bool>::None,
        RemovedSession,
    )?;
    Ok(TrackPerformanceMix { volume, pan, mute })
}
fn empty_graph(id: GraphId) -> GraphDefinition {
    GraphDefinition {
        id,
        nodes: Vec::new(),
        edges: Vec::new(),
        output: None,
    }
}
struct Route {
    target: LegacyReturnKey,
    level: UnitValue,
    enabled: bool,
    pre_fader: bool,
}
enum RouteKind {
    Track,
    Return,
}
fn routes(
    entry: &Entry,
    path: &str,
    returns: &BTreeMap<LegacyReturnKey, LegacyReturnBinding>,
    rows: &mut Vec<LegacyMixerFieldResolution>,
    kind: RouteKind,
) -> MixerResult<Vec<Route>> {
    use LegacyMixerFieldDisposition::{InterpretedV1, RemappedIdentity, Retained};
    let mut seen = BTreeSet::new();
    let mut routes = Vec::new();
    for (index, fields) in entry.sends.iter().enumerate() {
        let path = format!("{path}.sends[{index}]");
        let target: LegacyReturnKey = read(
            field(fields, "target").ok_or_else(|| invalid(&path, "required target absent"))?,
            &path,
        )?;
        let binding = returns
            .get(&target)
            .ok_or_else(|| invalid(&path, "send target is absent from captured returns"))?;
        if !seen.insert(target) {
            return Err(invalid(
                &path,
                "duplicate send target is unqualified by native unique-target contract",
            ));
        }
        record(
            rows,
            &format!("{path}.target"),
            field(fields, "target"),
            &binding.bus,
            RemappedIdentity,
        )?;
        let level = unit(
            field(fields, "level").ok_or_else(|| invalid(&path, "required level absent"))?,
            &path,
        )?;
        record(
            rows,
            &format!("{path}.level"),
            field(fields, "level"),
            &level,
            InterpretedV1,
        )?;
        let enabled: bool = read(field(fields, "enabled").unwrap_or("true"), &path)?;
        record(
            rows,
            &format!("{path}.enabled"),
            field(fields, "enabled"),
            &enabled,
            Retained,
        )?;
        let pre_fader: bool = read(field(fields, "pre_fader").unwrap_or("false"), &path)?;
        if matches!(kind, RouteKind::Track) {
            record(
                rows,
                &format!("{path}.pre_fader"),
                field(fields, "pre_fader"),
                &pre_fader,
                Retained,
            )?;
        }
        routes.push(Route {
            target,
            level,
            enabled,
            pre_fader,
        });
    }
    Ok(routes)
}
fn check_active_routes(
    routes: &BTreeMap<LegacyReturnKey, Vec<LegacyReturnKey>>,
) -> MixerResult<()> {
    // Every key is a validated source identity; positions never identify buses.
    let mut indegree: BTreeMap<_, usize> = routes.keys().map(|key| (*key, 0)).collect();
    for targets in routes.values() {
        for target in targets {
            let count = indegree
                .get_mut(target)
                .ok_or_else(|| invalid("return_busses.sends", "active target is absent"))?;
            *count = count
                .checked_add(1)
                .ok_or_else(|| invalid("return_busses.sends", "route count overflow"))?;
        }
    }
    let mut ready: Vec<_> = indegree
        .iter()
        .filter_map(|(key, count)| (*count == 0).then_some(*key))
        .collect();
    let mut visited = 0;
    while let Some(key) = ready.pop() {
        visited += 1;
        if let Some(targets) = routes.get(&key) {
            for target in targets {
                let count = indegree
                    .get_mut(target)
                    .ok_or_else(|| invalid("return_busses.sends", "active target is absent"))?;
                *count = count
                    .checked_sub(1)
                    .ok_or_else(|| invalid("return_busses.sends", "invalid route degree"))?;
                if *count == 0 {
                    ready.push(*target);
                }
            }
        }
    }
    if visited != routes.len() {
        return Err(invalid(
            "return_busses.sends",
            "active return routing cycle or self-send is unqualified",
        ));
    }
    Ok(())
}
fn graph_source(
    graph: GraphId,
    raw: &str,
    limits: SavedModuleLimits,
) -> MixerResult<(SavedNativeModules, ExtraGraphOrder)> {
    let source = SavedNativeModules::parse(graph, raw, limits)
        .map_err(|e| invalid("global.effects", e.to_string()))?;
    let order = source
        .declarations()
        .map_err(|e| invalid("global.effects", e.to_string()))?
        .into_iter()
        .map(|(key, _)| key)
        .collect();
    Ok((source, ExtraGraphOrder { graph, order }))
}
pub(super) fn append(
    candidate: &mut ProjectCandidate,
    source: SavedLegacyMixer,
    placements: Vec<LegacyMixerPlacementJoin>,
    instruments: &LegacyInstrumentImportReport,
    limits: LegacyMixerImportLimits,
) -> MixerResult<(Vec<SavedNativeModules>, LegacyMixerImportReport)> {
    use LegacyMixerFieldDisposition::{
        InterpretedV1, NativeDefault, RemappedIdentity, RemovedConstant, RemovedSetting,
    };
    if !candidate.master.effects.nodes.is_empty()
        || !candidate.master.effects.edges.is_empty()
        || candidate.master.effects.output.is_some()
        || !candidate.master.effect_order.is_empty()
    {
        return Err(invalid(
            "master",
            "destination master graph and order must be empty",
        ));
    }
    if placements.len() > limits.placements.get() {
        return Err(LegacyMixerError::Count {
            field: "placement joins".into(),
            required: LegacyMixerEntryCount::new(placements.len()),
            limit: LegacyMixerEntryCount::new(limits.placements.get()),
        });
    }
    let authority = AllocationAuthority::open(candidate.allocation.clone());
    let mut batch = authority.begin();
    let mut return_map = BTreeMap::new();
    let sorted: BTreeMap<_, _> = source
        .returns
        .iter()
        .enumerate()
        .map(|(index, (key, _))| (*key, index))
        .collect();
    for (key, index) in sorted {
        let binding = LegacyReturnBinding {
            source: key,
            bus: batch.allocate()?,
            graph: batch.allocate()?,
            source_index: LegacyMixerSourceIndex::new(index),
        };
        let _previous = return_map.insert(key, binding);
    }
    for key in source.carriers.keys() {
        if !return_map.contains_key(key) {
            return Err(invalid(
                "global.return_bus_effects",
                "effect carrier names no captured return",
            ));
        }
    }
    let instrument_map: BTreeMap<_, _> = instruments
        .instruments
        .iter()
        .map(|report| (OrderedInstrument(report.binding.source), report.binding))
        .collect();
    let mut track_map = BTreeMap::new();
    let sorted: BTreeMap<_, _> = source
        .tracks
        .iter()
        .enumerate()
        .map(|(index, (key, entry))| (*key, (index, entry)))
        .collect();
    for (key, (index, entry)) in sorted {
        let legacy: LegacyId = value(entry, "instrument", "0", &format!("tracks[{}]", key.get()))?;
        let instrument = instrument_map
            .get(&OrderedInstrument(legacy))
            .ok_or_else(|| {
                invalid(
                    "tracks.instrument",
                    "target is absent from captured instruments",
                )
            })?
            .instance;
        let binding = LegacyTrackBinding {
            source: key,
            track: batch.allocate()?,
            instrument,
            source_index: LegacyMixerSourceIndex::new(index),
        };
        let _previous = track_map.insert(key, binding);
    }
    let mut fields = Vec::new();
    let mut graph_sources = Vec::new();
    let mut extra = Vec::new();
    let mut return_bindings = Vec::new();
    let mut active = BTreeMap::new();
    for (index, (key, entry)) in source.returns.iter().enumerate() {
        let path = format!("return_busses[{index}]");
        let binding = *return_map
            .get(key)
            .ok_or_else(|| invalid(&path, "captured return binding absent"))?;
        record(
            &mut fields,
            &format!("{path}.id"),
            entry.field("id"),
            &binding.bus,
            RemappedIdentity,
        )?;
        let metadata = metadata(entry, &path, &mut fields)?;
        let mix = mix(entry, &path, &mut fields)?;
        let raw_routes = routes(entry, &path, &return_map, &mut fields, RouteKind::Return)?;
        let _previous = active.insert(
            *key,
            raw_routes
                .iter()
                .filter_map(|r| r.enabled.then_some(r.target))
                .collect(),
        );
        let sends = raw_routes
            .into_iter()
            .map(|route| {
                Ok(ReturnSend {
                    target: return_map
                        .get(&route.target)
                        .ok_or_else(|| invalid(&path, "send target absent"))?
                        .bus,
                    level: route.level,
                    enabled: route.enabled,
                })
            })
            .collect::<MixerResult<Vec<_>>>()?;
        record(
            &mut fields,
            &format!("{path}.sends"),
            entry.field("sends"),
            &sends,
            RemappedIdentity,
        )?;
        let raw = source
            .carriers
            .get(key)
            .and_then(|(_, fields)| field(fields, "effects"))
            .unwrap_or("[]");
        let (modules, order) = graph_source(binding.graph, raw, limits.instruments.modules)?;
        graph_sources.push(modules);
        extra.push(order);
        if let Some((index, carrier)) = source.carriers.get(key) {
            record(
                &mut fields,
                &format!("global.return_bus_effects[{}].id", index.get()),
                field(carrier, "id"),
                &binding.bus,
                RemappedIdentity,
            )?;
            record(
                &mut fields,
                &format!("global.return_bus_effects[{}].effects", index.get()),
                field(carrier, "effects"),
                &binding.graph,
                RemappedIdentity,
            )?;
        }
        candidate.returns.push(ReturnBus {
            id: binding.bus,
            metadata,
            mix,
            effects: empty_graph(binding.graph),
            effect_order: Vec::new(),
            sends,
        });
        return_bindings.push(binding);
    }
    check_active_routes(&active)?;
    let mut track_bindings = Vec::new();
    let mut shared: BTreeMap<InstrumentId, (TrackPerformanceMix, Vec<TrackSendBinding>)> =
        BTreeMap::new();
    for (index, (key, entry)) in source.tracks.iter().enumerate() {
        let path = format!("tracks[{index}]");
        let binding = *track_map
            .get(key)
            .ok_or_else(|| invalid(&path, "captured track binding absent"))?;
        record(
            &mut fields,
            &format!("{path}.id"),
            entry.field("id"),
            &binding.track,
            RemappedIdentity,
        )?;
        record(
            &mut fields,
            &format!("{path}.instrument"),
            entry.field("instrument"),
            &binding.instrument,
            RemappedIdentity,
        )?;
        let metadata = metadata(entry, &path, &mut fields)?;
        let mix = mix(entry, &path, &mut fields)?;
        let _mode: Mode = value(entry, "mode", "\"Polyphonic\"", &path)?;
        record(
            &mut fields,
            &format!("{path}.mode"),
            entry.field("mode"),
            &Option::<String>::None,
            RemovedConstant,
        )?;
        let routes = routes(entry, &path, &return_map, &mut fields, RouteKind::Track)?;
        if routes.iter().filter(|route| route.enabled).count() > LEGACY_RESOLVED_CHANNEL_SENDS.get()
        {
            return Err(invalid(
                &path,
                "more than sixteen resolved enabled sends is unqualified V1 truncation",
            ));
        }
        let sends = routes
            .into_iter()
            .map(|route| {
                Ok(TrackSendBinding {
                    target: return_map
                        .get(&route.target)
                        .ok_or_else(|| invalid(&path, "send target absent"))?
                        .bus,
                    level: route.level,
                    enabled: route.enabled,
                    pre_fader: route.pre_fader,
                })
            })
            .collect::<MixerResult<Vec<_>>>()?;
        if let Some((previous_mix, previous_sends)) = shared.get(&binding.instrument) {
            if previous_mix != &mix || previous_sends != &sends {
                return Err(invalid(
                    &path,
                    "differing shared-instrument track controls or sends are unqualified for ordinary V1 import",
                ));
            }
        } else {
            let _previous = shared.insert(binding.instrument, (mix.clone(), sends.clone()));
        }
        record(
            &mut fields,
            &format!("{path}.sends"),
            entry.field("sends"),
            &sends,
            RemappedIdentity,
        )?;
        record(
            &mut fields,
            &format!("{path}.native.automation"),
            None,
            &Vec::<String>::new(),
            NativeDefault,
        )?;
        candidate.tracks.push(Track::Instrument(InstrumentTrack {
            id: binding.track,
            metadata,
            instrument: Some(binding.instrument),
            mix,
            sends,
            automation: Vec::new(),
        }));
        track_bindings.push(binding);
    }
    let raw = field(&source.global, "master_volume");
    let volume = scalar(raw.unwrap_or("0.8"), "global.master_volume")?.clamp(0.0, 2.0);
    let volume_gain = synth_core_v2::Gain::new(volume)
        .map_err(|e| invalid("global.master_volume", e.to_string()))?;
    candidate.master.volume = LinearGain::try_from(volume_gain)
        .map_err(|e| invalid("global.master_volume", e.to_string()))?;
    record(
        &mut fields,
        "global.master_volume",
        raw,
        &candidate.master.volume,
        InterpretedV1,
    )?;
    let raw = field(&source.global, "glide_time");
    let glide = scalar(raw.unwrap_or("0.0"), "global.glide_time")?.clamp(0.0, 5.0);
    let glide_seconds = synth_core_v2::Seconds::new(glide)
        .map_err(|e| invalid("global.glide_time", e.to_string()))?;
    candidate.default_glide = GlideTime::try_from(glide_seconds)
        .map_err(|e| invalid("global.glide_time", e.to_string()))?;
    record(
        &mut fields,
        "global.glide_time",
        raw,
        &candidate.default_glide,
        InterpretedV1,
    )?;
    let _octave: i32 = read(
        field(&source.global, "octave_offset").unwrap_or("0"),
        "global.octave_offset",
    )?;
    record(
        &mut fields,
        "global.octave_offset",
        field(&source.global, "octave_offset"),
        &Option::<i32>::None,
        RemovedSetting,
    )?;
    let raw = field(&source.global, "master_effects");
    let (modules, order) = graph_source(
        candidate.master.effects.id,
        raw.unwrap_or("[]"),
        limits.instruments.modules,
    )?;
    graph_sources.push(modules);
    extra.push(order);
    record(
        &mut fields,
        "global.master_effects",
        raw,
        &candidate.master.effects.id,
        RemappedIdentity,
    )?;
    record(
        &mut fields,
        "global.return_bus_effects",
        field(&source.global, "return_bus_effects"),
        &return_bindings.iter().map(|b| b.graph).collect::<Vec<_>>(),
        RemappedIdentity,
    )?;
    record(
        &mut fields,
        "tracks",
        field(&source.root, "tracks"),
        &track_bindings.iter().map(|b| b.track).collect::<Vec<_>>(),
        RemappedIdentity,
    )?;
    record(
        &mut fields,
        "return_busses",
        field(&source.root, "return_busses"),
        &return_bindings.iter().map(|b| b.bus).collect::<Vec<_>>(),
        RemappedIdentity,
    )?;
    record(
        &mut fields,
        "global",
        field(&source.root, "global"),
        &candidate.master.id,
        InterpretedV1,
    )?;
    let mut seen = BTreeSet::new();
    let mut joined = Vec::new();
    for join in placements {
        if !seen.insert(join.placement) {
            return Err(invalid("placement joins", "duplicate native placement"));
        }
        let target = track_map
            .get(&join.track)
            .ok_or_else(|| invalid("placement joins", "source TrackId absent"))?
            .track;
        let placement = candidate
            .placements
            .iter_mut()
            .find(|p| p.id() == join.placement)
            .ok_or_else(|| invalid("placement joins", "native placement absent"))?;
        let Placement::Pattern(placement) = placement else {
            return Err(invalid(
                "placement joins",
                "native placement is not Pattern kind",
            ));
        };
        joined.push(LegacyMixerPlacementResolution {
            placement: join.placement,
            source: join.track,
            original: placement.track,
            imported: target,
        });
        placement.track = target;
    }
    candidate.allocation = batch.candidate_snapshot(&authority)?;
    Ok((
        graph_sources,
        LegacyMixerImportReport {
            source,
            tracks: track_bindings,
            returns: return_bindings,
            placements: joined,
            fields,
            extra,
        },
    ))
}
pub(super) fn check_placement_scopes(plan: &LegacyMixerImportPlan) -> MixerResult<()> {
    let first = plan
        .graphs()
        .next()
        .ok_or_else(|| invalid("graphs", "master identity plan absent"))?;
    let original = first.destination().document().data();
    for join in &plan.mixer.placements {
        let track = plan
            .mixer
            .tracks
            .iter()
            .find(|t| t.track == join.imported)
            .ok_or_else(|| invalid("placement joins", "imported track absent"))?;
        let instrument = plan
            .instruments
            .bindings()
            .find(|b| b.instance == track.instrument)
            .ok_or_else(|| invalid("placement joins", "imported instrument absent"))?;
        let owned: BTreeSet<_> = plan
            .graphs()
            .filter(|graph| {
                graph.graph() == instrument.voice || graph.graph() == instrument.effects
            })
            .flat_map(|graph| graph.bindings().map(|b| b.node()))
            .collect();
        let placed = original
            .placements
            .iter()
            .find_map(|p| match p {
                Placement::Pattern(p) if p.id == join.placement => Some(p),
                _ => None,
            })
            .ok_or_else(|| invalid("placement joins", "original Pattern placement absent"))?;
        if placed
            .node_bindings
            .iter()
            .any(|binding| binding.node.is_some_and(|node| !owned.contains(&node)))
        {
            return Err(invalid(
                "placement joins",
                "retained node binding is outside imported instrument owned graphs",
            ));
        }
    }
    Ok(())
}
