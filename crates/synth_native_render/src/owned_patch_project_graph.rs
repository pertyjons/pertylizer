//! One project IR, assembled from uncompiled instrument descriptions and one master.
use super::*;
use synth_engine_v2::{
    compile::storage::{
        NativeCompilationStorageQuote, NativeCompilationStorageShape, NativeSamplerStorageShape,
        PreparationEntries,
    },
    identity::ProducerId,
    ir::{BusTag, IrStorageEntries, IrStorageQuote, IrStorageShape, VoiceGroup, VoiceGroupGrant},
    sample::{SampleMap, SampleMapRef, SampleRef, SampleSelectionPolicy, SampleZone},
};
use synth_project_v2::{authoring::recording::RuntimeBytes, identity::BusId};

/// A borrowed, validated request set. Iteration uses stable canonical IDs, not
/// document order or the order in which callers happened to collect requests.
#[derive(Clone, Copy)]
pub(super) struct ProjectBindings<'a> {
    snapshot: &'a ProjectSnapshot,
    requests: &'a [PlacementSourceRequest],
}
pub(super) fn requested_instance(
    snapshot: &ProjectSnapshot,
    request: &PlacementSourceRequest,
) -> Result<InstrumentId> {
    let placed = source_placement(snapshot, request)?;
    let track = snapshot
        .document()
        .data()
        .tracks
        .iter()
        .find_map(|track| match track {
            Track::Instrument(track) if track.id == placed.track => Some(track),
            _ => None,
        })
        .ok_or_else(|| unsupported(placed.id, "instrument track binding"))?;
    track
        .instrument
        .ok_or_else(|| unsupported(track.id, "unbound instrument"))
}
impl<'a> ProjectBindings<'a> {
    pub(super) fn prepare(
        snapshot: &'a ProjectSnapshot,
        requests: &'a [PlacementSourceRequest],
        limits: &NativeLimits,
    ) -> Result<Self> {
        if requests.len() > limits.passes.get() {
            return Err(Fault::Passes {
                required: SourcePassCount::new(requests.len()),
                limit: limits.passes,
            });
        }
        let first = requests.first();
        if first.is_none() {
            let data = snapshot.document().data();
            if !data.instruments.is_empty() || !data.placements.is_empty() {
                return Err(Fault::Project {
                    namespace: data.allocation.namespace(),
                    field: "empty note source request",
                });
            }
        }
        for request in requests {
            if first.is_some_and(|first| request.stop() != first.stop()) {
                return Err(unsupported(
                    request.placement(),
                    "program stop disagreement",
                ));
            }
            let placed = source_placement(snapshot, request)?;
            let _ = requested_instance(snapshot, request)?;
            if placed.transpose.as_semitones().as_f32().abs() > 127.0 {
                return Err(unsupported(
                    placed.id,
                    "transpose outside supported keyboard-offset domain",
                ));
            }
            let _pattern = snapshot
                .document()
                .data()
                .patterns
                .iter()
                .find(|p| p.id == placed.pattern)
                .ok_or_else(|| unsupported(placed.id, "pattern"))?;
        }
        let value = Self { snapshot, requests };
        for binding in value.iter() {
            let _ = binding?;
        }
        Ok(value)
    }
    pub(super) fn iter(self) -> BindingIter<'a> {
        BindingIter {
            input: self,
            after: None,
            done: false,
        }
    }
}
pub(super) struct BindingIter<'a> {
    input: ProjectBindings<'a>,
    after: Option<InstrumentId>,
    done: bool,
}
impl<'a> Iterator for BindingIter<'a> {
    type Item = Result<Binding<'a>>;
    fn next(&mut self) -> Option<Self::Item> {
        if self.done {
            return None;
        }
        let next = (|| {
            let mut selected = None;
            for request in self.input.requests {
                let id = requested_instance(self.input.snapshot, request)?;
                if self.after.is_none_or(|after| id > after) && selected.is_none_or(|old| id < old)
                {
                    selected = Some(id);
                }
            }
            selected
                .map(|id| bind_instance(self.input.snapshot, id))
                .transpose()
        })();
        match next {
            Ok(Some(binding)) => {
                self.after = Some(binding.instance.id);
                Some(Ok(binding))
            }
            Ok(None) => {
                self.done = true;
                None
            }
            Err(error) => {
                self.done = true;
                Some(Err(error))
            }
        }
    }
}
fn entries(value: usize) -> SourceStorageEntries {
    SourceStorageEntries::new(value)
}
fn sum(a: usize, b: usize, field: &'static str) -> Result<usize> {
    a.checked_add(b).ok_or(Fault::Overflow(field))
}
fn amount<T>(n: usize, field: &'static str) -> Result<RuntimeBytes> {
    source_storage::bytes::<T>(entries(n), field)
}
fn add(a: RuntimeBytes, b: RuntimeBytes) -> Result<RuntimeBytes> {
    source_storage::add(a, b)
}

fn references_sample(
    input: ProjectBindings<'_>,
    sample: synth_project_v2::identity::SampleId,
) -> Result<bool> {
    let data = input.snapshot.document().data();
    for binding in input.iter() {
        for node in &binding?.instance.patch.graph.nodes {
            if let NodeDefinition::Sampler(sampler) = &node.definition
                && let Some(map) = data
                    .sampling
                    .maps()
                    .iter()
                    .find(|map| map.id() == sampler.map)
                && map.zones().iter().any(|zone| zone.sample() == sample)
            {
                return Ok(true);
            }
        }
    }
    Ok(false)
}

/// Borrowed upper bound over identical-rate unique full-source images and
/// differing-rate authored zone images in sampler maps.
/// Inactive samplers may overcharge; this is deliberately checked before any
/// decoding or staging allocation. PCM Arc bodies belong to the backing quote,
/// whereas this material limit counts only interleaved f32 payload bytes.
fn check_pcm_upper_bound(
    input: ProjectBindings<'_>,
    limit: PreparedBytes,
    profile: synth_project_v2::assets::PcmPreparationProfile,
) -> Result<()> {
    use synth_project_v2::assets::AssetEncoding;
    let data = input.snapshot.document().data();
    let mut total = 0u64;
    for (index, sample) in data.sampling.samples().iter().enumerate() {
        if !references_sample(input, sample.id())? {
            continue;
        }
        let mut duplicate = false;
        for previous in &data.sampling.samples()[..index] {
            if previous.pcm() == sample.pcm() && references_sample(input, previous.id())? {
                duplicate = true;
                break;
            }
        }
        if duplicate {
            continue;
        }
        let asset = input
            .snapshot
            .assets()
            .get(sample.pcm(), AssetEncoding::PcmF32LeV1)
            .map_err(|_| sampler_core_bridge::BridgeError::Unsupported("project PCM asset"))?;
        let shape = asset
            .pcm_shape()
            .ok_or(sampler_core_bridge::BridgeError::Unsupported(
                "project PCM shape",
            ))?;
        if shape.rate().as_device_rate() != profile.rate() {
            // Differing-rate crops need independent images. Counting every
            // authored zone is conservative even when equal crops later share
            // a cache image or equal prepared bytes merge globally.
            for binding in input.iter() {
                for node in &binding?.instance.patch.graph.nodes {
                    let NodeDefinition::Sampler(sampler) = &node.definition else {
                        continue;
                    };
                    let Some(map) = data
                        .sampling
                        .maps()
                        .iter()
                        .find(|map| map.id() == sampler.map)
                    else {
                        continue;
                    };
                    for zone in map.zones() {
                        let Some(zone_source) = data
                            .sampling
                            .samples()
                            .iter()
                            .find(|source| source.id() == zone.sample())
                        else {
                            continue;
                        };
                        if zone_source.pcm() != sample.pcm() {
                            continue;
                        }
                        let geometry = sampler_core_bridge::source_geometry(
                            shape,
                            zone.settings().region(),
                            profile,
                        )?;
                        let bytes = u64::try_from(geometry.frames().as_usize())
                            .ok()
                            .and_then(|frames| {
                                frames.checked_mul(u64::from(shape.channels().as_u32()))
                            })
                            .and_then(|values| values.checked_mul(4))
                            .ok_or(Fault::Overflow("project prepared PCM payload upper bound"))?;
                        total = total
                            .checked_add(bytes)
                            .ok_or(Fault::Overflow("project prepared PCM payload upper bound"))?;
                    }
                }
            }
            continue;
        }
        let bytes = shape
            .frames()
            .as_u64()
            .checked_mul(u64::from(shape.channels().as_u32()))
            .and_then(|n| n.checked_mul(size_of::<f32>() as u64))
            .ok_or(Fault::Overflow("project prepared PCM payload upper bound"))?;
        total = total
            .checked_add(bytes)
            .ok_or(Fault::Overflow("project prepared PCM payload upper bound"))?;
    }
    if total > limit.get() {
        return Err(Fault::ProjectPcmUpperBound {
            required: PreparedBytes::measured(total),
            limit,
        });
    }
    Ok(())
}

#[derive(Clone, Copy)]
pub(super) struct ProjectGraphQuote {
    pub(super) shape: IrStorageShape,
    pub(super) core: NativeCompilationStorageQuote,
    pub(super) groups: SourceStorageEntries,
    pub(super) outputs: SourceStorageEntries,
    pub(super) returns: BindingEntries,
    pub(super) authored: BindingEntries,
    pub(super) derived: BindingEntries,
    pub(super) dispositions: SourceStorageEntries,
    modulation_records: SourceStorageEntries,
    pub(super) construction: RuntimeBytes,
    pub(super) retained: RuntimeBytes,
    pub(super) pcm: RuntimeBytes,
    pub(super) voices: VoiceCount,
    pub(super) stealing: StealingPolicy,
    mod_grids: mod_grids::ModGridQuote,
}
impl ProjectGraphQuote {
    pub(super) fn for_compiler(
        input: ProjectBindings<'_>,
        limits: &NativeLimits,
        policy: MixPolicy,
        ownership: VoiceOwnership,
    ) -> Result<Self> {
        match ownership {
            VoiceOwnership::Exclusive => Self::prepare(input, limits, policy),
            #[cfg(all(test, feature = "mixed-source-rehearsal"))]
            VoiceOwnership::Mixed(_) => Err(Fault::Project {
                namespace: input.snapshot.document().data().allocation.namespace(),
                field: "multi-instrument live binding and source grants",
            }),
        }
    }
    pub(super) fn prepare(
        input: ProjectBindings<'_>,
        limits: &NativeLimits,
        policy: MixPolicy,
    ) -> Result<Self> {
        check_pcm_upper_bound(input, limits.pcm, limits.pcm_profile)?;
        let mut shape = IrStorageShape::default();
        let mut count = 0usize;
        let mut voices = 0u32;
        let mut stealing = StealingPolicy::None;
        let mut authored = 0usize;
        let mut derived = 1usize; // The one master input sum.
        let mut dispositions = 0usize;
        let mut zone_entries = 0usize;
        let mut max_zones = 0usize;
        let mut construction = RuntimeBytes::new(0);
        let mut pcm = RuntimeBytes::new(0);
        let data = input.snapshot.document().data();
        let mut raw_nodes = data.master.effects.nodes.len();
        let mut raw_edges = sum(
            data.master.effects.edges.len(),
            data.master.effects.nodes.len(),
            "master effect edges",
        )?;
        for binding in input.iter() {
            let binding = binding?;
            let policy_for_grant = stealing_policy(binding.instance, VoiceOwnership::Exclusive)?;
            if policy_for_grant.fade() > stealing.fade() {
                stealing = policy_for_grant;
            }
            count = sum(count, 1, "instrument groups")?;
            voices = voices
                .checked_add(binding.instance.performance.max_voices.as_u32())
                .ok_or(Fault::Overflow("project voices"))?;
            let graph = NativeGraphArrayStorageQuote::for_binding(
                input.snapshot,
                &binding,
                policy,
                VoiceOwnership::Exclusive,
            )?;
            let g = graph.ir_quote().shape();
            shape.nodes =
                IrStorageEntries::new(sum(shape.nodes.get(), g.nodes.get(), "project IR nodes")?);
            shape.edges =
                IrStorageEntries::new(sum(shape.edges.get(), g.edges.get(), "project IR edges")?);
            shape.tunings =
                IrStorageEntries::new(sum(shape.tunings.get(), 1, "project IR tunings")?);
            shape.samples = IrStorageEntries::new(sum(
                shape.samples.get(),
                g.samples.get(),
                "project IR samples",
            )?);
            shape.maps =
                IrStorageEntries::new(sum(shape.maps.get(), g.maps.get(), "project IR maps")?);
            shape.modulations = IrStorageEntries::new(sum(
                shape.modulations.get(),
                g.modulations.get(),
                "project IR modulations",
            )?);
            shape.scripts = IrStorageEntries::new(sum(
                shape.scripts.get(),
                g.scripts.get(),
                "project IR scripts",
            )?);
            shape.declared_programs = IrStorageEntries::new(sum(
                shape.declared_programs.get(),
                g.declared_programs.get(),
                "project IR declared programs",
            )?);
            let b = BindingTableQuote::for_binding(input.snapshot, &binding, limits, policy)?;
            authored = sum(authored, b.authored.get(), "project authored bindings")?;
            derived = sum(derived, b.derived.get(), "project derived bindings")?;
            dispositions = sum(
                dispositions,
                graph.disposition_entries().get(),
                "project dispositions",
            )?;
            construction = add(construction, graph.construction_backing_bound())?;
            let bank = sampler_core_bridge::SamplerProgramStorageQuote::for_nodes(
                input.snapshot,
                &binding.instance.patch.graph.nodes,
                limits.pcm_profile,
            )?;
            construction = add(
                construction,
                RuntimeBytes::new(bank.construction_backing_bound().get()),
            )?;
            pcm = add(pcm, RuntimeBytes::new(bank.pcm_backing_bound().get()))?;
            raw_nodes = sum(
                raw_nodes,
                sum(
                    binding.instance.patch.graph.nodes.len(),
                    binding.instance.channel.inserts.nodes.len(),
                    "instrument authored nodes",
                )?,
                "project authored nodes",
            )?;
            raw_edges = sum(
                raw_edges,
                sum(
                    binding.instance.patch.graph.edges.len(),
                    sum(
                        binding.instance.channel.inserts.edges.len(),
                        binding.instance.channel.inserts.nodes.len(),
                        "channel effect edges",
                    )?,
                    "instrument authored edges",
                )?,
                "project authored edges",
            )?;
            raw_edges = sum(
                raw_edges,
                effects::detector_edge_count(binding.instance),
                "project sidechain edges",
            )?;
            let track_sends = binding.track.sends.len();
            if track_sends > 0 {
                shape.nodes =
                    IrStorageEntries::new(sum(shape.nodes.get(), track_sends, "track send nodes")?);
                shape.edges = IrStorageEntries::new(sum(
                    shape.edges.get(),
                    sum(track_sends, track_sends, "track send edges")?,
                    "track send edges",
                )?);
                derived = sum(derived, track_sends, "track send derived bindings")?;
            }
            for node in &binding.instance.patch.graph.nodes {
                if let NodeDefinition::Sampler(sampler) = &node.definition {
                    let zones = data
                        .sampling
                        .maps()
                        .iter()
                        .find(|m| m.id() == sampler.map)
                        .map_or(0, |m| m.zones().len());
                    zone_entries = sum(zone_entries, zones, "project sample zones")?;
                    max_zones = max_zones.max(zones);
                }
            }
        }
        let return_count = data.returns.len();
        if return_count > usize::from(u16::MAX) + 1 {
            return Err(Fault::Overflow("project return bus grouping key"));
        }
        let return_limiter = usize::from(policy == MixPolicy::V1Saturation);
        for bus in &data.returns {
            let bus_effects = bus.effect_order.len();
            let bus_sends = bus.sends.len();
            shape.nodes = IrStorageEntries::new(sum(
                shape.nodes.get(),
                sum(
                    sum(bus_effects, 2 + return_limiter, "return bus nodes")?,
                    bus_sends,
                    "return bus send nodes",
                )?,
                "return bus nodes",
            )?);
            shape.edges = IrStorageEntries::new(sum(
                shape.edges.get(),
                sum(
                    sum(bus_effects, 2 + return_limiter, "return bus edges")?,
                    sum(bus_sends, bus_sends, "return bus send edges")?,
                    "return bus edges",
                )?,
                "return bus edges",
            )?);
            authored = sum(authored, bus_effects, "return bus authored bindings")?;
            derived = sum(
                derived,
                sum(2 + return_limiter, bus_sends, "return bus derived bindings")?,
                "return bus derived bindings",
            )?;
            dispositions = sum(dispositions, bus_effects, "return bus dispositions")?;
            raw_nodes = sum(raw_nodes, bus.effects.nodes.len(), "return bus raw nodes")?;
            raw_edges = sum(
                raw_edges,
                sum(
                    bus.effects.edges.len(),
                    bus.effects.nodes.len(),
                    "return bus raw edges",
                )?,
                "return bus raw edges",
            )?;
            construction = add(
                construction,
                effects::EffectStorageQuote::for_entries(entries(bus_effects))?.backing,
            )?;
            construction = add(
                construction,
                amount::<effects::PreparedChain>(1, "prepared return bus effects")?,
            )?;
        }
        let output_count = sum(count, return_count, "project mix outputs")?;
        let mg = mod_grids::quote(input.snapshot)?;
        raw_nodes = sum(raw_nodes, mg.nodes, "mod grid raw nodes")?;
        raw_edges = sum(
            raw_edges,
            sum(mg.edges, mg.modulations, "mod grid raw edges")?,
            "mod grid raw edges",
        )?;
        let node_count = NodeCount::measured(
            u32::try_from(raw_nodes).map_err(|_| Fault::Overflow("project authored nodes"))?,
        );
        if node_count > limits.graph_nodes {
            return Err(Fault::Graph {
                required: node_count,
                limit: limits.graph_nodes,
            });
        }
        let edge_count = EdgeCount::measured(
            u32::try_from(raw_edges).map_err(|_| Fault::Overflow("project authored edges"))?,
        );
        if edge_count > limits.graph_edges {
            return Err(Fault::GraphEdges {
                required: edge_count,
                limit: limits.graph_edges,
            });
        }
        shape.nodes = IrStorageEntries::new(sum(shape.nodes.get(), 1, "master sum node")?);
        shape.edges = IrStorageEntries::new(sum(
            shape.edges.get(),
            sum(count, 1, "master sum cables")?,
            "master sum cables",
        )?);
        if count == 0 {
            let effects = data.master.effect_order.len();
            let limiter = usize::from(policy == MixPolicy::V1Saturation);
            shape.nodes = IrStorageEntries::new(sum(
                shape.nodes.get(),
                sum(effects, 3 + limiter, "empty master nodes")?,
                "empty master nodes",
            )?);
            shape.edges = IrStorageEntries::new(sum(
                shape.edges.get(),
                sum(effects, 2 + limiter, "empty master edges")?,
                "empty master edges",
            )?);
            authored = sum(authored, effects, "empty master authored bindings")?;
            derived = sum(derived, 3 + limiter, "empty master derived bindings")?;
            dispositions = sum(
                dispositions,
                sum(effects, 2, "empty master dispositions")?,
                "empty master dispositions",
            )?;
            construction = add(
                construction,
                effects::EffectStorageQuote::for_entries(entries(effects))?.backing,
            )?;
            construction = add(
                construction,
                amount::<effects::PreparedChain>(1, "empty prepared master effects")?,
            )?;
        }
        if mg.nodes > 0 || mg.edges > 0 || mg.modulations > 0 {
            shape.nodes =
                IrStorageEntries::new(sum(shape.nodes.get(), mg.nodes, "project mod grid nodes")?);
            shape.edges =
                IrStorageEntries::new(sum(shape.edges.get(), mg.edges, "project mod grid edges")?);
            shape.modulations = IrStorageEntries::new(sum(
                shape.modulations.get(),
                mg.modulations,
                "project mod grid modulations",
            )?);
            construction = add(construction, mg.scratch_bytes)?;
        }
        // Physical address domains must fit before any merged or part owner is built.
        if count > usize::from(u16::MAX) + 1 {
            return Err(Fault::Overflow("project channel grouping key"));
        }
        for (value, field) in [
            (shape.nodes.get(), "project Core node address"),
            (shape.samples.get(), "project sample index"),
            (shape.maps.get(), "project sampler map address"),
        ] {
            let _address = u32::try_from(value).map_err(|_| Fault::Overflow(field))?;
        }
        let ir = IrStorageQuote::for_shape(shape)?;
        let core_shape = NativeCompilationStorageShape::new(
            shape,
            // Core renders a note-free graph once without creating an identity.
            VoiceCount::measured(voices.max(1)),
            PreparationEntries::new(1),
            PreparationEntries::new(0),
            NativeSamplerStorageShape::new(
                PreparationEntries::new(shape.maps.get()),
                SamplerZoneCount::measured(
                    u32::try_from(max_zones)
                        .map_err(|_| Fault::Overflow("project Core zone count"))?,
                ),
            ),
        )
        .with_voice_group_grants(PreparationEntries::new(count));
        let core = if shape.scripts.get() > 0 {
            NativeCompilationStorageQuote::for_script_shape(core_shape)?
        } else {
            NativeCompilationStorageQuote::for_shape(core_shape)?
        };
        let mut retained = RuntimeBytes::new(ir.retained_backing_bound().get());
        for term in [
            amount::<ProjectGraphIr>(1, "project IR owner header")?,
            NativeBindings::<NodeId, CoreNode>::required_heap(BindingEntries::new(authored))?,
            NativeBindings::<DerivedNodeIdentity, CoreNode>::required_heap(BindingEntries::new(
                derived,
            ))?,
            NativeBindings::<InstrumentId, CoreNode>::required_heap(BindingEntries::new(count))?,
            amount::<Disposition>(dispositions, "project dispositions")?,
            amount::<CoreNode>(output_count, "project channel outputs")?,
            amount::<NativeModulationIdentity>(
                shape.modulations.get(),
                "project modulation identities",
            )?,
            amount::<synth_engine_v2::sample::SampleZone>(zone_entries, "relocated sample zones")?,
            amount::<synth_engine_v2::sample::PreparedSample>(
                shape.samples.get(),
                "project PCM references",
            )?,
            amount::<synth_engine_v2::ir::VoiceGroup>(count, "project voice groups")?,
            amount::<synth_engine_v2::ir::VoiceGroupGrant>(count, "project voice grants")?,
            amount::<NoteProducerDeclaration>(1, "project compiled producer")?,
            amount::<synth_engine_v2::ir::IrNode>(shape.nodes.get(), "project lowered nodes")?,
            amount::<synth_engine_v2::ir::IrEdge>(shape.edges.get(), "project lowered edges")?,
            amount::<LoweredModulation>(shape.modulations.get(), "project lowered modulations")?,
        ] {
            retained = add(retained, term)?;
        }
        construction = add(construction, retained)?;
        construction = add(
            construction,
            add(
                amount::<GraphIrProduct>(1, "uncompiled instrument owner header")?,
                add(
                    NativeBindings::<InstrumentId, NoteSlot>::required_heap(BindingEntries::new(
                        count,
                    ))?,
                    amount::<GraphProduct<NativeBindings<InstrumentId, NoteSlot>>>(
                        1,
                        "compiled project owner header",
                    )?,
                )?,
            )?,
        )?;
        construction = add(
            construction,
            RuntimeBytes::new(ir.construction_backing_bound().get()),
        )?;
        // Node and sample relocation tables are temporary and may coexist with a part.
        construction = add(
            construction,
            NativeBindings::<CoreNode, CoreNode>::required_heap(BindingEntries::new(
                shape.nodes.get(),
            ))?,
        )?;
        construction = add(
            construction,
            NativeBindings::<SampleRef, SampleRef>::required_heap(BindingEntries::new(
                shape.samples.get(),
            ))?,
        )?;
        construction = add(
            construction,
            NativeBindings::<BusId, CoreNode>::required_heap(BindingEntries::new(return_count))?,
        )?;
        construction = add(
            construction,
            amount::<NativeBindings<BusId, CoreNode>>(1, "return bus sum table owner")?,
        )?;
        for _ in 0..4 {
            construction = add(construction, pcm)?;
        }
        // Only one part's bank is live at a time. Its captured snapshot is a
        // full independent logical view even though cloning it allocates nothing.
        construction = add(
            construction,
            RuntimeBytes::new(input.snapshot.retained_storage_bytes()?.as_u64()),
        )?;
        for term in [
            amount::<SamplerResourceBank>(1, "temporary sampler bank owner")?,
            amount::<synth_engine_v2::ir::GraphIrBuilder>(1, "merged IR builder owner")?,
            amount::<NativeBindings<CoreNode, CoreNode>>(1, "node relocation owner")?,
            amount::<NativeBindings<SampleRef, SampleRef>>(1, "sample relocation owner")?,
            amount::<Vec<VoiceGroup>>(1, "voice group array owner")?,
            amount::<Vec<VoiceGroupGrant>>(1, "voice grant array owner")?,
            amount::<Vec<CoreNode>>(1, "channel output array owner")?,
            amount::<Vec<synth_engine_v2::sample::PreparedSample>>(1, "PCM cache owner")?,
            amount::<Vec<NativeModulationIdentity>>(1, "modulation identity array owner")?,
            amount::<Vec<NoteProducerDeclaration>>(1, "producer array owner")?,
        ] {
            construction = add(construction, term)?;
        }
        // This quote prices Core as well; raw-IR assembly does not run it.
        construction = add(
            construction,
            RuntimeBytes::new(core.construction_backing_bound().get()),
        )?;
        retained = add(
            retained,
            RuntimeBytes::new(core.retained_backing_bound().get()),
        )?;
        retained = add(retained, pcm)?;
        Ok(Self {
            shape,
            core,
            groups: entries(count),
            outputs: entries(output_count),
            returns: BindingEntries::new(return_count),
            stealing,
            authored: BindingEntries::new(authored),
            derived: BindingEntries::new(derived),
            dispositions: entries(dispositions),
            modulation_records: entries(shape.modulations.get()),
            construction,
            retained,
            pcm,
            voices: VoiceCount::measured(voices),
            mod_grids: mg,
        })
    }
}

pub(crate) struct ProjectGraphIr {
    pub(crate) ir: GraphIr,
    pub(crate) gates: NativeBindings<InstrumentId, CoreNode>,
    pub(crate) authored: NativeBindings<NodeId, CoreNode>,
    pub(crate) derived: NativeBindings<DerivedNodeIdentity, CoreNode>,
    pub(crate) modulations: Vec<LoweredModulation>,
    pub(crate) dispositions: Vec<Disposition>,
    quote: ProjectGraphQuote,
}
impl ProjectGraphIr {
    /// One complete returned raw owner; no Core plan or captured bank survives.
    fn retained_backing_bytes(&self) -> Result<RuntimeBytes> {
        let mut total = amount::<Self>(1, "project IR owner header")?;
        for term in [
            RuntimeBytes::new(self.ir.storage_backing_bytes()?.get()),
            self.gates.heap_bytes()?,
            self.authored.heap_bytes()?,
            self.derived.heap_bytes()?,
            amount::<LoweredModulation>(self.modulations.capacity(), "project modulation records")?,
            amount::<Disposition>(self.dispositions.capacity(), "project dispositions")?,
            amount::<VoiceGroup>(
                self.ir.declarations().voice_groups.capacity(),
                "project voice groups",
            )?,
            amount::<VoiceGroupGrant>(
                self.ir.declarations().voice_group_grants.capacity(),
                "project voice grants",
            )?,
            amount::<NoteProducerDeclaration>(
                self.ir.declarations().note_producers.capacity(),
                "project compiled producer",
            )?,
        ] {
            total = add(total, term)?;
        }
        for map in self.ir.maps() {
            total = add(total, RuntimeBytes::new(map.storage_backing_bytes()?.get()))?;
        }
        for sample in self.ir.samples() {
            total = add(
                total,
                RuntimeBytes::new(sample.storage_backing_bytes()?.get()),
            )?;
        }
        Ok(total)
    }
    #[cfg(test)]
    pub(crate) const fn construction_backing_bound(&self) -> RuntimeBytes {
        self.quote.construction
    }
    #[cfg(test)]
    pub(crate) const fn retained_backing_bound(&self) -> RuntimeBytes {
        self.quote.retained
    }
}
fn relocated_map(
    map: &SampleMap,
    samples: &NativeBindings<SampleRef, SampleRef>,
) -> Result<SampleMap> {
    let mut zones = source_storage::reserve(entries(map.zones().len()), "relocated sampler zones")?;
    for zone in map.zones() {
        let sample = samples
            .get(&zone.sample())
            .copied()
            .ok_or(Fault::ProjectGraph("project sample reference"))?;
        let mut copy = SampleZone::new(sample, zone.root(), zone.region())
            .selected_by_keys(zone.keys())
            .selected_by_velocities(zone.velocities())
            .tuned_by(zone.fine_tune())
            .at_gain(zone.gain());
        if let Some(region) = zone.loop_region() {
            copy = copy.looping(region);
        }
        source_storage::push(&mut zones, copy, "relocated sampler zones")?;
    }
    Ok(match map.selection_policy() {
        SampleSelectionPolicy::Singleton => SampleMap::new(zones),
        SampleSelectionPolicy::FirstMatch => SampleMap::first_match(zones),
    })
}
/// Builds one IR only. No Core compilation, renderer, minter or source execution.
pub(crate) fn prepare(
    snapshot: &ProjectSnapshot,
    requests: &[PlacementSourceRequest],
    host: HostProfile,
    limits: &NativeLimits,
    policy: MixPolicy,
) -> Result<ProjectGraphIr> {
    check_pcm_profile(host, limits)?;
    if host.capabilities().channel_layout() != ChannelLayout::Stereo {
        return Err(Fault::Project {
            namespace: snapshot.document().data().allocation.namespace(),
            field: "stereo program layout",
        });
    }
    let input = ProjectBindings::prepare(snapshot, requests, limits)?;
    let quote = ProjectGraphQuote::prepare(input, limits, policy)?;
    let mut builder = GraphIr::builder_with_storage(quote.shape)?;
    let mut authored = NativeBindings::prepare(quote.authored, "project authored bindings")?;
    let mut derived = NativeBindings::prepare(quote.derived, "project derived bindings")?;
    let mut gates = NativeBindings::prepare(
        BindingEntries::new(quote.groups.get()),
        "project instrument gates",
    )?;
    let mut groups = source_storage::reserve(quote.groups, "project voice groups")?;
    let mut grants = source_storage::reserve(quote.groups, "project voice grants")?;
    let mut outputs = source_storage::reserve(quote.outputs, "project channel outputs")?;
    let mut samples =
        source_storage::reserve(entries(quote.shape.samples.get()), "project PCM references")?;
    let mut modulations =
        source_storage::reserve(quote.modulation_records, "project modulation identities")?;
    let mut dispositions = source_storage::reserve(quote.dispositions, "project dispositions")?;
    let mut next = 1u32;
    let mut map_base = 0usize;
    let mut master_input = None;
    let mut voices = 0u32;
    let mut maximum = VoiceCount::NONE;
    let mut payload_bytes = 0u64;
    for (ordinal, binding) in input.iter().enumerate() {
        let binding = binding?;
        let part = lower_graph_ir(
            snapshot,
            &binding,
            host,
            limits,
            policy,
            VoiceOwnership::Exclusive,
        )?;
        let instrument =
            LogicalInstrumentIdentity::new(namespace(snapshot), binding.instance.id.as_u64())?;
        let scope = ExecutionScope::InstrumentVoice(instrument);
        let channel = ChannelTag::new(
            u16::try_from(ordinal).map_err(|_| Fault::Overflow("project channel grouping key"))?,
        );
        let group_voices = VoiceCount::measured(binding.instance.performance.max_voices.as_u32());
        maximum = maximum.max(group_voices);
        voices = voices
            .checked_add(group_voices.get())
            .ok_or(Fault::Overflow("project voices"))?;
        source_storage::push(
            &mut groups,
            VoiceGroup::new(instrument, group_voices)?,
            "project voice groups",
        )?;
        source_storage::push(
            &mut grants,
            VoiceGroupGrant::new(
                instrument,
                ProducerId::new(0),
                HeldNoteCount::measured(group_voices.get()),
            )?
            .with_stealing(stealing_policy(
                binding.instance,
                VoiceOwnership::Exclusive,
            )?),
            "project voice grants",
        )?;
        let mut remap = NativeBindings::prepare(
            BindingEntries::new(part.ir.nodes().len()),
            "project node relocation",
        )?;
        let mut sample_remap = NativeBindings::prepare(
            BindingEntries::new(part.ir.samples().len()),
            "project sample relocation",
        )?;
        for (index, sample) in part.ir.samples().iter().enumerate() {
            let existing =
                samples
                    .iter()
                    .position(|old: &synth_engine_v2::sample::PreparedSample| {
                        old.digest() == sample.digest()
                            && old.channels() == sample.channels()
                            && old.rate() == sample.rate()
                            && old.frames().len() == sample.frames().len()
                            && old
                                .frames()
                                .iter()
                                .zip(sample.frames())
                                .all(|(a, b)| a.to_bits() == b.to_bits())
                    });
            let global = match existing {
                Some(index) => index,
                None => {
                    let bytes = sample
                        .frames()
                        .len()
                        .checked_mul(size_of::<f32>())
                        .and_then(|n| u64::try_from(n).ok())
                        .ok_or(Fault::Overflow("project decoded PCM"))?;
                    payload_bytes = payload_bytes
                        .checked_add(bytes)
                        .ok_or(Fault::Overflow("project decoded PCM"))?;
                    if payload_bytes > limits.pcm.get() {
                        return Err(Fault::ProjectPcmLimit {
                            required: PreparedBytes::measured(payload_bytes),
                            limit: limits.pcm,
                        });
                    }
                    let index = samples.len();
                    source_storage::push(&mut samples, sample.clone(), "project PCM references")?;
                    builder = builder.sample(sample.clone());
                    index
                }
            };
            if sample_remap
                .insert(
                    SampleRef::new(
                        u32::try_from(index).map_err(|_| Fault::Overflow("part sample index"))?,
                    ),
                    SampleRef::new(
                        u32::try_from(global)
                            .map_err(|_| Fault::Overflow("project sample index"))?,
                    ),
                )?
                .is_some()
            {
                return Err(Fault::ProjectGraph("duplicate part sample index"));
            }
        }
        for map in part.ir.maps() {
            builder = builder.sample_map(relocated_map(map, &sample_remap)?);
        }
        for node in part.ir.nodes() {
            if ordinal > 0 && node.scope() == ExecutionScope::Global {
                continue;
            }
            let id = CoreNode::new(next);
            next = next
                .checked_add(1)
                .ok_or(Fault::Overflow("project Core node address"))?;
            if remap.insert(node.id(), id)?.is_some() {
                return Err(Fault::ProjectGraph("duplicate part node address"));
            }
            if matches!(
                node.kind(),
                IrNodeKind::Script { .. }
                    | IrNodeKind::AudioScript { .. }
                    | IrNodeKind::NoteScript { .. }
            ) {
                continue;
            }
            let scope = match node.scope() {
                ExecutionScope::Voice => scope,
                ExecutionScope::Channel(_) => ExecutionScope::Channel(channel),
                other => other,
            };
            let mut kind = node.kind();
            if let IrNodeKind::Sampler { map, .. } | IrNodeKind::NoteSampler { map, .. } = &mut kind
            {
                *map = SampleMapRef::new(
                    u32::try_from(sum(map_base, map.index(), "project sampler map address")?)
                        .map_err(|_| Fault::Overflow("project sampler map address"))?,
                );
            }
            builder = match (node.logical_identity(), node.derived_identity()) {
                (Some(logical), None) => builder.logical_node(id, logical, kind, scope),
                (None, Some(logical)) => builder.derived_node(id, logical, kind, scope),
                (None, None) => builder.node(id, kind, scope),
                _ => return Err(Fault::ProjectGraph("conflicting project node identities")),
            };
        }
        for program in part.ir.scripts() {
            let relocated = program
                .remap_nodes(|old| remap.get(&old).copied())
                .ok_or(Fault::ProjectGraph("project script relocation"))?;
            builder = builder.script(relocated, scope);
        }
        let address = |node| {
            remap
                .get(&node)
                .copied()
                .ok_or(Fault::ProjectGraph("project node relocation"))
        };
        let mut output = None;
        for edge in part.ir.edges() {
            let from = part
                .ir
                .node(edge.from().0)
                .ok_or(Fault::ProjectGraph("part edge source"))?;
            let to = part
                .ir
                .node(edge.to().0)
                .ok_or(Fault::ProjectGraph("part edge target"))?;
            if matches!(
                to.kind(),
                IrNodeKind::Script { .. }
                    | IrNodeKind::AudioScript { .. }
                    | IrNodeKind::NoteScript { .. }
            ) {
                continue;
            }
            if from.scope() != ExecutionScope::Global && to.scope() == ExecutionScope::Global {
                if output.replace(address(from.id())?).is_some() {
                    return Err(Fault::ProjectGraph("multiple instrument outputs"));
                }
                if ordinal == 0 {
                    master_input = Some(address(to.id())?);
                }
                continue;
            }
            if ordinal > 0
                && (from.scope() == ExecutionScope::Global || to.scope() == ExecutionScope::Global)
            {
                continue;
            }
            builder = builder.connect(
                (address(edge.from().0)?, edge.from().1),
                (address(edge.to().0)?, edge.to().1),
                edge.domain(),
            );
        }
        source_storage::push(
            &mut outputs,
            output.ok_or(Fault::ProjectGraph("missing instrument output"))?,
            "project channel outputs",
        )?;
        for route in &part.modulations {
            let ir = route.ir();
            builder = match ir.source_kind() {
                synth_engine_v2::ir::IrModulationSource::Signal { node, port, timing } => builder
                    .modulate_with_timing(
                        (address(node)?, port),
                        (address(ir.target().0)?, ir.target().1),
                        ir.depth(),
                        timing,
                    ),
                synth_engine_v2::ir::IrModulationSource::Parameter {
                    node,
                    parameter,
                    read,
                } => builder.modulate_from_parameter(
                    (address(node)?, parameter),
                    read,
                    (address(ir.target().0)?, ir.target().1),
                    ir.depth(),
                ),
            };
            source_storage::push(
                &mut modulations,
                route.identity(),
                "project modulation identities",
            )?;
        }
        for (key, value) in part.authored.iter() {
            if let Some(value) = remap.get(value).copied()
                && authored.insert(*key, value)?.is_some()
            {
                return Err(unsupported(*key, "duplicate project authored identity"));
            }
            if remap.get(value).is_none()
                && !(ordinal > 0
                    && part
                        .ir
                        .node(*value)
                        .is_some_and(|node| node.scope() == ExecutionScope::Global))
            {
                return Err(Fault::ProjectGraph("missing authored node relocation"));
            }
        }
        for (key, value) in part.derived.iter() {
            if let Some(value) = remap.get(value).copied()
                && derived.insert(*key, value)?.is_some()
            {
                return Err(unsupported(
                    binding.instance.id,
                    "duplicate project derived identity",
                ));
            }
            if remap.get(value).is_none()
                && !(ordinal > 0
                    && part
                        .ir
                        .node(*value)
                        .is_some_and(|node| node.scope() == ExecutionScope::Global))
            {
                return Err(Fault::ProjectGraph("missing derived node relocation"));
            }
        }
        if gates
            .insert(binding.instance.id, address(part.gate)?)?
            .is_some()
        {
            return Err(unsupported(
                binding.instance.id,
                "duplicate instrument target",
            ));
        }
        let tuning = part
            .ir
            .tuning_of(ExecutionScope::Voice)
            .ok_or_else(|| unsupported(binding.instance.id, "instrument tuning"))?;
        let glide = part.ir.scope_glide(ExecutionScope::Voice);
        builder = builder.instrument_performance(
            scope,
            tuning.clone(),
            glide,
            part.ir.scope_rate(ExecutionScope::Voice),
            part.ir.scope_allocation(ExecutionScope::Voice),
        );
        for disposition in part.dispositions {
            if !dispositions.contains(&disposition) {
                source_storage::push(&mut dispositions, disposition, "project dispositions")?;
            }
        }
        map_base = sum(map_base, part.ir.maps().len(), "project sampler map base")?;
    }
    let data = snapshot.document().data();
    let ns = namespace(snapshot);
    let mut return_sums =
        NativeBindings::<BusId, CoreNode>::prepare(quote.returns, "project return bus sums")?;
    for (bus_ordinal, bus) in data.returns.iter().enumerate() {
        let bus_tag = BusTag::new(
            u16::try_from(bus_ordinal)
                .map_err(|_| Fault::Overflow("project return bus grouping key"))?,
        );
        let owner = LogicalBusIdentity::new(ns, bus.id.as_u64())?;
        let sum_identity = DerivedNodeIdentity::new(DerivedNodeRole::ReturnInputSum { owner })?;
        let sum_node = CoreNode::new(next);
        next = next
            .checked_add(1)
            .ok_or(Fault::Overflow("return bus sum node address"))?;
        builder = builder.derived_node(
            sum_node,
            sum_identity,
            IrNodeKind::Mix,
            ExecutionScope::Bus(bus_tag),
        );
        if derived.insert(sum_identity, sum_node)?.is_some() {
            return Err(unsupported(bus.id, "duplicate return bus sum identity"));
        }
        if return_sums.insert(bus.id, sum_node)?.is_some() {
            return Err(unsupported(bus.id, "duplicate return bus identity"));
        }
    }
    for (bus_ordinal, bus) in data.returns.iter().enumerate() {
        let bus_tag = BusTag::new(
            u16::try_from(bus_ordinal)
                .map_err(|_| Fault::Overflow("project return bus grouping key"))?,
        );
        let bus_scope = ExecutionScope::Bus(bus_tag);
        let owner = LogicalBusIdentity::new(ns, bus.id.as_u64())?;
        let sum_node = *return_sums
            .get(&bus.id)
            .ok_or_else(|| unsupported(bus.id, "missing return bus sum"))?;
        let chain =
            effects::PreparedChain::prepare(&bus.effects, &bus.effect_order, bus_scope, ns)?;
        let (next_builder, previous) = chain.emit(builder, sum_node, &mut next, &mut authored)?;
        builder = next_builder;
        for item in chain.dispositions() {
            if !dispositions.contains(item) {
                source_storage::push(&mut dispositions, item.clone(), "project dispositions")?;
            }
        }
        let mix_identity = DerivedNodeIdentity::new(DerivedNodeRole::ReturnMix { owner })?;
        let mix_node = CoreNode::new(next);
        next = next
            .checked_add(1)
            .ok_or(Fault::Overflow("return bus mix node address"))?;
        builder = builder
            .derived_node(
                mix_node,
                mix_identity,
                IrNodeKind::Channel {
                    fader: amplitude(bus.mix.volume.as_normalized().as_f32())?,
                    pan: pan(bus.mix.pan.as_f32())?,
                    muted: bus.mix.mute,
                },
                bus_scope,
            )
            .connect(
                (previous, PortId::FIRST),
                (mix_node, PortId::FIRST),
                SignalDomain::Audio,
            );
        if derived.insert(mix_identity, mix_node)?.is_some() {
            return Err(unsupported(bus.id, "duplicate return bus mix identity"));
        }
        let terminal = if policy == MixPolicy::V1Saturation {
            let limiter_identity =
                DerivedNodeIdentity::new(DerivedNodeRole::ReturnLimiter { owner })?;
            let limiter_node = CoreNode::new(next);
            next = next
                .checked_add(1)
                .ok_or(Fault::Overflow("return bus limiter node address"))?;
            builder = builder
                .derived_node(
                    limiter_node,
                    limiter_identity,
                    IrNodeKind::SoftClip,
                    bus_scope,
                )
                .connect(
                    (mix_node, PortId::FIRST),
                    (limiter_node, PortId::FIRST),
                    SignalDomain::Audio,
                );
            if derived.insert(limiter_identity, limiter_node)?.is_some() {
                return Err(unsupported(bus.id, "duplicate return bus limiter identity"));
            }
            limiter_node
        } else {
            mix_node
        };
        source_storage::push(&mut outputs, terminal, "project channel outputs")?;
        for send in &bus.sends {
            let target_sum = *return_sums
                .get(&send.target)
                .ok_or_else(|| unsupported(send.target, "return send target bus"))?;
            let target_owner = LogicalBusIdentity::new(ns, send.target.as_u64())?;
            let send_identity = DerivedNodeIdentity::new(DerivedNodeRole::ReturnSend {
                owner,
                target: target_owner,
            })?;
            let send_node = CoreNode::new(next);
            next = next
                .checked_add(1)
                .ok_or(Fault::Overflow("return send node address"))?;
            builder = builder
                .derived_node(
                    send_node,
                    send_identity,
                    IrNodeKind::Send {
                        level: amplitude(send.level.as_normalized().as_f32())?,
                        muted: !send.enabled,
                    },
                    bus_scope,
                )
                .connect(
                    (terminal, PortId::FIRST),
                    (send_node, PortId::FIRST),
                    SignalDomain::Audio,
                )
                .connect(
                    (send_node, PortId::FIRST),
                    (target_sum, PortId::FIRST),
                    SignalDomain::Audio,
                );
            if derived.insert(send_identity, send_node)?.is_some() {
                return Err(unsupported(bus.id, "duplicate return send identity"));
            }
        }
    }
    for (ordinal, binding) in input.iter().enumerate() {
        let binding = binding?;
        if binding.track.sends.is_empty() {
            continue;
        }
        let channel = ChannelTag::new(
            u16::try_from(ordinal).map_err(|_| Fault::Overflow("project channel grouping key"))?,
        );
        let pre_strip = if let Some(last) = binding.instance.channel.insert_order.last() {
            *authored
                .get(last)
                .ok_or_else(|| unsupported(*last, "send pre-fader channel insert"))?
        } else {
            let owner = LogicalInstrumentIdentity::new(ns, binding.instance.id.as_u64())?;
            let identity = DerivedNodeIdentity::new(DerivedNodeRole::InstanceTrim { owner })?;
            *derived
                .get(&identity)
                .ok_or_else(|| unsupported(binding.instance.id, "send pre-fader instance trim"))?
        };
        let track_owner = LogicalTrackIdentity::new(ns, binding.track.id.as_u64())?;
        for send in &binding.track.sends {
            let target_sum = *return_sums
                .get(&send.target)
                .ok_or_else(|| unsupported(send.target, "track send target bus"))?;
            let target_owner = LogicalBusIdentity::new(ns, send.target.as_u64())?;
            let send_identity = DerivedNodeIdentity::new(DerivedNodeRole::TrackSend {
                owner: track_owner,
                target: target_owner,
            })?;
            let send_node = CoreNode::new(next);
            next = next
                .checked_add(1)
                .ok_or(Fault::Overflow("track send node address"))?;
            let kind = if send.pre_fader {
                IrNodeKind::Send {
                    level: amplitude(send.level.as_normalized().as_f32())?,
                    muted: !send.enabled,
                }
            } else {
                IrNodeKind::PostFaderSend {
                    fader: amplitude(binding.instance.channel.mix.volume.as_normalized().as_f32())?,
                    pan: pan(binding.instance.channel.mix.pan.as_f32())?,
                    muted: binding.instance.channel.mix.mute || !send.enabled,
                    level: amplitude(send.level.as_normalized().as_f32())?,
                }
            };
            builder = builder
                .derived_node(
                    send_node,
                    send_identity,
                    kind,
                    ExecutionScope::Channel(channel),
                )
                .connect(
                    (pre_strip, PortId::FIRST),
                    (send_node, PortId::FIRST),
                    SignalDomain::Audio,
                )
                .connect(
                    (send_node, PortId::FIRST),
                    (target_sum, PortId::FIRST),
                    SignalDomain::Audio,
                );
            if derived.insert(send_identity, send_node)?.is_some() {
                return Err(unsupported(
                    binding.track.id,
                    "duplicate track send identity",
                ));
            }
        }
    }
    for binding in input.iter() {
        let instance = binding?.instance;
        if instance.performance.sidechain.as_ref().is_some_and(|tap| {
            tap.owner != synth_project_v2::document::AudioTapOwner::Channel(instance.channel.id)
        }) {
            builder = effects::connect_detectors(builder, snapshot, instance, &authored, &derived)?;
        }
    }
    let master = LogicalBusIdentity::new(
        namespace(snapshot),
        snapshot.document().data().master.id.as_u64(),
    )?;
    let sum_identity = DerivedNodeIdentity::new(DerivedNodeRole::MasterInputSum { owner: master })?;
    let sum_node = CoreNode::new(next);
    next = next
        .checked_add(1)
        .ok_or(Fault::Overflow("master sum node address"))?;
    builder = builder.derived_node(
        sum_node,
        sum_identity,
        IrNodeKind::Mix,
        ExecutionScope::Global,
    );
    for output in outputs {
        builder = builder.connect(
            (output, PortId::FIRST),
            (sum_node, PortId::FIRST),
            SignalDomain::Audio,
        );
    }
    if let Some(master_input) = master_input {
        builder = builder.connect(
            (sum_node, PortId::FIRST),
            (master_input, PortId::FIRST),
            SignalDomain::Audio,
        );
    } else {
        builder = empty_master(
            builder,
            sum_node,
            &mut next,
            snapshot,
            policy,
            (&mut authored, &mut derived),
            &mut dispositions,
        )?;
    }
    if derived.insert(sum_identity, sum_node)?.is_some() {
        return Err(Fault::ProjectGraph("duplicate project master sum"));
    }
    builder = mod_grids::emit(
        builder,
        &mut next,
        snapshot,
        &authored,
        &derived,
        &mut modulations,
        quote.mod_grids,
    )?;
    let mut producers = source_storage::reserve(entries(1), "project compiled producer")?;
    source_storage::push(
        &mut producers,
        NoteProducerDeclaration {
            compiled: true,
            simultaneous_notes: HeldNoteCount::measured(voices),
            simultaneous_holds: EventCount::NONE,
        },
        "project compiled producer",
    )?;
    let delay_clock = if builder.needs_delay_clock() {
        Some(std::sync::Arc::new(sources::tempo(
            snapshot,
            host,
            limits.clock,
        )?))
    } else {
        None
    };
    let ir = ir_storage::checked_ir(
        builder
            .declaring(PlanDeclarations {
                delay_clock,
                note_producers: producers,
                held_notes: HeldNoteCount::measured(voices),
                voices_per_instrument: maximum,
                stealing: quote.stealing,
                voice_groups: groups,
                voice_group_grants: grants,
                ..PlanDeclarations::default()
            })
            .build(),
    )?;
    if quote.core.shape().ir().scripts.get() > 0 {
        quote.core.check_graph_allowing_scripts(&ir)?;
    } else {
        quote.core.check_graph(&ir)?;
    }
    #[cfg(test)]
    {
        let actual = synth_engine_v2::compile::storage::CompilationStorageQuote::for_graph(&ir)?;
        assert!(
            quote.core.construction_backing_bound().get()
                >= actual.construction_backing_bound().get()
        );
        assert!(quote.core.retained_backing_bound().get() >= actual.retained_backing_bound().get());
    }
    if modulations.len() != ir.modulations().len() {
        return Err(Fault::ProjectGraph("project modulation metadata"));
    }
    let mut lowered =
        source_storage::reserve(quote.modulation_records, "project lowered modulations")?;
    for (identity, route) in modulations.into_iter().zip(ir.modulations()) {
        source_storage::push(
            &mut lowered,
            LoweredModulation::new(identity, *route),
            "project lowered modulations",
        )?;
    }
    let result = ProjectGraphIr {
        ir,
        gates,
        authored,
        derived,
        modulations: lowered,
        dispositions,
        quote,
    };
    if result.retained_backing_bytes()?.as_u64() > quote.retained.as_u64() {
        return Err(Fault::ProjectGraph("returned IR backing exceeds quote"));
    }
    Ok(result)
}

// An empty arrangement still has its real authored master. No voice, instrument
// or note target is manufactured to keep the device clock and recording alive.
fn empty_master(
    builder: synth_engine_v2::ir::GraphIrBuilder,
    input: CoreNode,
    next: &mut u32,
    snapshot: &ProjectSnapshot,
    policy: MixPolicy,
    bindings: (
        &mut NativeBindings<NodeId, CoreNode>,
        &mut NativeBindings<DerivedNodeIdentity, CoreNode>,
    ),
    dispositions: &mut Vec<Disposition>,
) -> Result<synth_engine_v2::ir::GraphIrBuilder> {
    let (authored, derived) = bindings;
    let data = snapshot.document().data();
    let owner = LogicalBusIdentity::new(namespace(snapshot), data.master.id.as_u64())?;
    let chain = effects::PreparedChain::prepare(
        &data.master.effects,
        &data.master.effect_order,
        ExecutionScope::Global,
        namespace(snapshot),
    )?;
    let (mut builder, mut previous) = chain.emit(builder, input, next, authored)?;
    let (gain, disposition) = master_gain(snapshot)?;
    source_storage::push(
        dispositions,
        Disposition::UnqualifiedWholePerformance,
        "empty master dispositions",
    )?;
    for item in chain.dispositions() {
        source_storage::push(dispositions, item.clone(), "empty master dispositions")?;
    }
    if let Some(item) = disposition {
        source_storage::push(dispositions, item, "empty master dispositions")?;
    }
    for stage in performance_stages(policy) {
        let (role, kind) = match stage {
            PerformanceStage::MasterFader => (
                DerivedNodeRole::MasterFader { owner },
                if mod_grids::targets_master_volume_runtime(snapshot) {
                    IrNodeKind::MasterGain { level: gain }
                } else {
                    IrNodeKind::Trim { level: gain }
                },
            ),
            PerformanceStage::MasterLimiter => (
                DerivedNodeRole::MasterLimiter { owner },
                IrNodeKind::HardClamp,
            ),
            PerformanceStage::MasterMonitor => (
                DerivedNodeRole::MasterMonitor { owner },
                IrNodeKind::StereoMonitor,
            ),
            PerformanceStage::Output => (
                DerivedNodeRole::GraphOutput {
                    owner: LogicalGraphIdentity::new(
                        namespace(snapshot),
                        data.master.effects.id.as_u64(),
                    )?,
                },
                IrNodeKind::Output,
            ),
            _ => continue,
        };
        let id = CoreNode::new(*next);
        *next = next
            .checked_add(1)
            .ok_or(Fault::Overflow("empty master node address"))?;
        let identity = DerivedNodeIdentity::new(role)?;
        builder = builder
            .derived_node(id, identity, kind, ExecutionScope::Global)
            .connect(
                (previous, PortId::FIRST),
                (id, PortId::FIRST),
                SignalDomain::Audio,
            );
        if derived.insert(identity, id)?.is_some() {
            return Err(Fault::ProjectGraph("duplicate empty master identity"));
        }
        previous = id;
    }
    Ok(builder)
}

#[cfg(test)]
#[path = "../../synth_project_v2/tests/support/owned_patch_project_graph_tests.rs"]
mod tests;

/// The actual whole-project compiler enters Core once, then resolves a bounded
/// table of instrument-qualified note slots. No per-instrument plan is built.
pub(super) fn compile(
    snapshot: &ProjectSnapshot,
    requests: &[PlacementSourceRequest],
    host: HostProfile,
    limits: &NativeLimits,
    policy: MixPolicy,
) -> Result<GraphProduct<NativeBindings<InstrumentId, NoteSlot>>> {
    let raw = prepare(snapshot, requests, host, limits, policy)?;
    #[cfg(test)]
    core_storage::hooks::core_entry();
    let plan = compile_core(&raw.ir, &RenderConfig::new(host)).into_plan()?;
    let mut targets = NativeBindings::prepare(
        BindingEntries::new(raw.quote.groups.get()),
        "project note targets",
    )?;
    for (instrument, gate) in raw.gates.iter() {
        let slot = plan
            .resolve_note(*gate)
            .ok_or_else(|| unsupported(*instrument, "compiled instrument note address"))?;
        if targets.insert(*instrument, slot)?.is_some() {
            return Err(unsupported(
                *instrument,
                "duplicate compiled instrument target",
            ));
        }
    }
    let mut lowered_nodes = source_storage::reserve(
        entries(raw.quote.shape.nodes.get()),
        "project lowered nodes",
    )?;
    for node in raw.ir.nodes() {
        source_storage::push(&mut lowered_nodes, *node, "project lowered nodes")?;
    }
    let mut lowered_edges = source_storage::reserve(
        entries(raw.quote.shape.edges.get()),
        "project lowered edges",
    )?;
    for edge in raw.ir.edges() {
        source_storage::push(&mut lowered_edges, *edge, "project lowered edges")?;
    }
    Ok(GraphProduct {
        plan,
        target: targets,
        authored: raw.authored,
        derived: raw.derived,
        lowered_nodes,
        lowered_edges,
        modulations: raw.modulations,
        dispositions: raw.dispositions,
    })
}
