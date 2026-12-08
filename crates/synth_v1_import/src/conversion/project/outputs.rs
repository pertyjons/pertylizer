//! Mono projection and separate stereo evidence for an instrument's V1 source.
//! This owns no allocation, runtime plan, document publication or save path.
use super::{
    ProjectOwnerKey, ProjectOwnerResolution, ProjectRecordKind, ProjectReservationError,
    ProjectSourceRecord, ReservedInstrumentOwner, ReservedOwnerResolution, ReservedProjectOwner,
    ReservedProjectOwners, SourceRecordError, SourceRecordFieldCount, graph_field_path,
    graph_record_fields, output_source::*,
};
use crate::{
    authoring::copy::legacy_modules::LegacyModuleAddress,
    conversion::{
        catalogue::Catalogue,
        graph_parts::{GraphConversionError, GraphParts, InstrumentGraphTargets, ModuleResolution},
        report::{
            CapabilityId, Normalization, PolicyId, ReportAction, ReportBuilder, ReportDestination,
            ReportError, ReportOwner, SnapshotFieldPath,
        },
        source::{ConversionSourceKind, JsonPointer, StandaloneSourceKind},
    },
};
use serde_json::value::RawValue;
use std::collections::BTreeMap;
use synth_core::{InstrumentId as LegacyInstrumentId, ModuleType, PortDirection};
use synth_project_v2::{
    authoring::{AllocationAuthority, AllocationBatch},
    document::InstrumentInstance,
    graph::{GraphDefinition, GraphEndpoint, NodeDefinition},
    identity::NodeId,
    scripts::ScriptDomain,
    values::{PortKey, ValueError},
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OutputLoss {
    AmbiguousDeclaration,
    SourceOnlyKind,
    OmittedNativeOwner,
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OutputEndpointBinding {
    Absent,
    Retained(GraphEndpoint),
    Omitted(OutputLoss),
}
impl OutputEndpointBinding {
    pub fn endpoint(&self) -> Option<&GraphEndpoint> {
        match self {
            Self::Retained(endpoint) => Some(endpoint),
            _ => None,
        }
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OutputTerminalBinding {
    Absent,
    Retained(NodeId),
    Omitted(OutputLoss),
}
#[derive(Debug, thiserror::Error)]
pub enum OutputBindingError {
    #[error(transparent)]
    Reservation(#[from] ProjectReservationError),
    #[error(transparent)]
    Record(#[from] SourceRecordError),
    #[error(transparent)]
    Graph(#[from] GraphConversionError),
    #[error(transparent)]
    Json(#[from] serde_json::Error),
    #[error(transparent)]
    Value(#[from] ValueError),
    #[error("instrument output source, reservation, binding or native graph differs")]
    Context,
}
/// The original live allocation book is checked before interpreting any binding.
#[derive(Debug, Clone, Copy)]
pub struct OutputBindingContext<'a> {
    pub owners: &'a ReservedProjectOwners,
    pub allocation: &'a AllocationBatch,
    pub authority: &'a AllocationAuthority,
    pub source_id: LegacyInstrumentId,
    pub catalogue: &'a Catalogue,
    pub fields: SourceRecordFieldCount,
}
#[derive(Debug)]
#[must_use]
pub struct ConvertedInstrumentOutputs {
    owner: ReservedInstrumentOwner,
    fields: BoundVoiceOutputs,
}
#[derive(Debug)]
struct BoundVoiceOutputs {
    source: SourceVoiceOutputs,
    targets: InstrumentGraphTargets,
    revision: String,
    mono: OutputEndpointBinding,
    terminal: OutputTerminalBinding,
    left: OutputEndpointBinding,
    right: OutputEndpointBinding,
    voice: GraphDefinition,
}
impl ConvertedInstrumentOutputs {
    pub fn source_outputs(&self) -> &SourceVoiceOutputs {
        &self.fields.source
    }
    pub const fn owner(&self) -> ReservedInstrumentOwner {
        self.owner
    }
    pub fn mono(&self) -> &OutputEndpointBinding {
        &self.fields.mono
    }
    pub const fn terminal(&self) -> OutputTerminalBinding {
        self.fields.terminal
    }
    pub fn left(&self) -> &OutputEndpointBinding {
        &self.fields.left
    }
    pub fn right(&self) -> &OutputEndpointBinding {
        &self.fields.right
    }
    fn matches_owner(&self, instrument: &InstrumentInstance) -> bool {
        instrument.id == self.owner.instrument()
            && instrument.patch.id == self.owner.patch()
            && instrument.channel.id == self.owner.channel()
            && instrument.patch.graph.id == self.owner.graphs().voice()
            && instrument.channel.inserts.id == self.owner.graphs().effects()
            && instrument.channel.inserts.output.is_none()
    }
    /// Apply only to the original complete graph. Reordering declarations is safe.
    /// A changed graph is an error rather than a new implicit output choice.
    pub fn apply_to(&self, instrument: &mut InstrumentInstance) -> Result<(), OutputBindingError> {
        if !self.matches_owner(instrument) {
            return Err(OutputBindingError::Context);
        }
        self.fields.apply_to(instrument)
    }
    /// Keep this data-only receipt available alongside the final flat report.
    pub fn emit_report(&self, report: &mut ReportBuilder<'_>) -> Result<(), ReportError> {
        self.emit_checked(report)
            .map_err(|error| report.reject(error))
    }
    fn emit_checked(&self, report: &mut ReportBuilder<'_>) -> Result<(), ReportError> {
        if report.version() < 4 {
            return Err(ReportError::Version);
        }
        if !report.binds_source(self.fields.source.source())
            || !report.binds_catalogue(&self.fields.revision)
        {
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
        let mut actual = instrument.patch.graph.clone();
        actual.canonicalize();
        if !self.matches_owner(instrument) || actual != self.fields.voice {
            return Err(ReportError::Destination);
        }
        self.fields.emit_rows(
            report,
            &format!("/instruments/{index}"),
            "v1_project_file_admission_unchecked",
        )
    }
}
impl BoundVoiceOutputs {
    fn matches_graphs(&self, instrument: &InstrumentInstance) -> bool {
        instrument.patch.graph.id == self.targets.voice()
            && instrument.channel.inserts.id == self.targets.effects()
            && instrument.channel.inserts.output.is_none()
    }
    fn apply_to(&self, instrument: &mut InstrumentInstance) -> Result<(), OutputBindingError> {
        if !self.matches_graphs(instrument) {
            return Err(OutputBindingError::Context);
        }
        if instrument.patch.graph.output.is_some()
            && instrument.patch.graph.output != self.voice.output
        {
            return Err(OutputBindingError::Context);
        }
        let mut actual = instrument.patch.graph.clone();
        actual.output.clone_from(&self.voice.output);
        actual.canonicalize();
        if actual != self.voice {
            return Err(OutputBindingError::Context);
        }
        instrument.patch.graph.output.clone_from(&self.voice.output);
        Ok(())
    }
    fn emit_rows(
        &self,
        report: &mut ReportBuilder<'_>,
        prefix: &str,
        admission: &str,
    ) -> Result<(), ReportError> {
        report.record_interpreted(
            self.source.scope().clone(),
            ReportAction::Normalized {
                destination: ReportDestination::SnapshotField {
                    field: SnapshotFieldPath::parse(format!("{prefix}/patch/graph/output"))?,
                },
                reason: if self.mono.endpoint().is_some() {
                    Normalization::SourceSetter
                } else {
                    Normalization::NativeAbsence
                },
                policy: PolicyId::new("v1_mono_output_projection_v1".into())?,
                evidence: None,
            },
        )?;
        // Row decoding is a local witness, never whole-ProjectFile admission.
        let mut capabilities = vec![admission];
        if self.source.knowledge() == SourceOutputKnowledge::RepairedGraphRows {
            capabilities.push("v1_output_topology_repaired_rows");
        }
        if self.source.left() != self.source.mono() || self.source.right() != self.source.mono() {
            capabilities.push("v1_independent_stereo_output_selection");
        }
        for loss in [&self.mono, &self.left, &self.right]
            .into_iter()
            .filter_map(|binding| match binding {
                OutputEndpointBinding::Omitted(loss) => Some(*loss),
                _ => None,
            })
            .chain(match self.terminal {
                OutputTerminalBinding::Omitted(loss) => Some(loss),
                _ => None,
            })
        {
            capabilities.push(match loss {
                OutputLoss::AmbiguousDeclaration => "v1_selected_output_declaration_ambiguous",
                OutputLoss::SourceOnlyKind => "v1_selected_output_kind_source_only",
                OutputLoss::OmittedNativeOwner => "v1_selected_output_native_owner_omitted",
            });
        }
        capabilities.sort_unstable();
        capabilities.dedup();
        for capability in capabilities {
            report.record_interpreted(
                self.source.scope().clone(),
                ReportAction::Unqualified {
                    owner: ReportOwner::entity(self.targets.voice()),
                    capability: CapabilityId::new(capability.into())?,
                },
            )?;
        }
        Ok(())
    }
}
/// Source-qualified output receipt for an actual standalone patch destination.
#[derive(Debug)]
#[must_use]
pub struct ConvertedStandaloneOutputs {
    fields: BoundVoiceOutputs,
}
impl ConvertedStandaloneOutputs {
    pub fn source_outputs(&self) -> &SourceVoiceOutputs {
        &self.fields.source
    }
    pub fn mono(&self) -> &OutputEndpointBinding {
        &self.fields.mono
    }
    pub fn left(&self) -> &OutputEndpointBinding {
        &self.fields.left
    }
    pub fn right(&self) -> &OutputEndpointBinding {
        &self.fields.right
    }
    pub const fn terminal(&self) -> OutputTerminalBinding {
        self.fields.terminal
    }
    pub fn apply_to(&self, instrument: &mut InstrumentInstance) -> Result<(), OutputBindingError> {
        self.fields.apply_to(instrument)
    }
    pub fn emit_report(&self, report: &mut ReportBuilder<'_>) -> Result<(), ReportError> {
        self.emit_checked(report)
            .map_err(|error| report.reject(error))
    }
    fn emit_checked(&self, report: &mut ReportBuilder<'_>) -> Result<(), ReportError> {
        if !report.binds_source(self.fields.source.source())
            || !report.binds_catalogue(&self.fields.revision)
        {
            return Err(ReportError::Source);
        }
        let instrument = report.target().standalone_instrument()?;
        let mut actual = instrument.patch.graph.clone();
        actual.canonicalize();
        if !self.fields.matches_graphs(instrument) || actual != self.fields.voice {
            return Err(ReportError::Destination);
        }
        self.fields.emit_rows(
            report,
            "/content/instrument",
            "v1_standalone_patch_loader_admission_unchecked",
        )
    }
}
pub fn bind_standalone_outputs(
    source: SourceVoiceOutputs,
    catalogue: &Catalogue,
    parts: &GraphParts,
) -> Result<ConvertedStandaloneOutputs, OutputBindingError> {
    if source.source().kind() != ConversionSourceKind::Standalone(StandaloneSourceKind::Patch)
        || source.scope() != &JsonPointer::root()
    {
        return Err(OutputBindingError::Context);
    }
    Ok(ConvertedStandaloneOutputs {
        fields: bind_outputs(source, catalogue, parts)?,
    })
}
/// Bind both selectors, but project only mono `out` into the native field, as the
/// strict adapter already does. Selected omissions never choose a replacement.
pub fn bind_instrument_outputs(
    source: SourceVoiceOutputs,
    context: OutputBindingContext<'_>,
    parts: &GraphParts,
) -> Result<ConvertedInstrumentOutputs, OutputBindingError> {
    let key = ProjectOwnerKey::Instrument(context.source_id);
    let ReservedOwnerResolution::Reserved(ReservedProjectOwner::Instrument(owner)) = context
        .owners
        .resolve(source.source(), context.allocation, context.authority, key)?
    else {
        return Err(OutputBindingError::Context);
    };
    let owner = *owner;
    let ProjectOwnerResolution::Unique(path) = context
        .owners
        .census()
        .resolve(source.source(), key)
        .map_err(ProjectReservationError::from)?
    else {
        return Err(OutputBindingError::Context);
    };
    let instrument = ProjectSourceRecord::capture(
        source.source().clone(),
        path.clone(),
        ProjectRecordKind::Instrument,
        context.fields,
    )?;
    let patch = instrument
        .field("patch")?
        .ok_or(OutputBindingError::Context)?;
    if patch.path() != source.scope() || parts.bindings.targets() != Some(owner.graphs()) {
        return Err(OutputBindingError::Context);
    }
    Ok(ConvertedInstrumentOutputs {
        owner,
        fields: bind_outputs(source, context.catalogue, parts)?,
    })
}
fn bind_outputs(
    source: SourceVoiceOutputs,
    catalogue: &Catalogue,
    parts: &GraphParts,
) -> Result<BoundVoiceOutputs, OutputBindingError> {
    if !parts.bindings.binds_source(source.source(), source.scope())
        || parts.voice.id
            != parts
                .bindings
                .targets()
                .ok_or(OutputBindingError::Context)?
                .voice()
        || parts.effects.id
            != parts
                .bindings
                .targets()
                .ok_or(OutputBindingError::Context)?
                .effects()
        || parts.voice.output.is_some()
        || parts.effects.output.is_some()
    {
        return Err(OutputBindingError::Context);
    }
    let selected: Vec<_> = [source.mono(), source.left(), source.right()]
        .into_iter()
        .flatten()
        .map(|endpoint| endpoint.module())
        .chain(source.terminal())
        .collect();
    let mut declarations = BTreeMap::new();
    let mut kinds = BTreeMap::new();
    let modules = graph_field_path(
        source.source(),
        source.scope(),
        ProjectRecordKind::Patch,
        "modules",
    );
    // This exact immutable pool was already admitted and row-bounded by the
    // private SourceVoiceOutputs constructor. No fresh external pool is read.
    let rows: Vec<&RawValue> = serde_json::from_str(
        source
            .source()
            .value(&modules)
            .ok_or(OutputBindingError::Context)?,
    )?;
    for row in rows {
        let Some(fields) = graph_record_fields(row.get(), ProjectRecordKind::Module) else {
            continue;
        };
        let address = fields
            .get("id")
            .and_then(|raw| serde_json::from_str::<String>(raw.get()).ok())
            .and_then(|id| id.parse::<LegacyModuleAddress>().ok());
        let Some(address) = address.filter(|address| selected.contains(address)) else {
            continue;
        };
        *declarations.entry(address).or_insert(0usize) += 1;
        if let Some(kind) = fields
            .get("type")
            .and_then(|raw| serde_json::from_str::<ModuleType>(raw.get()).ok())
            .filter(|kind| source_voice_descriptor(source.source().version(), *kind).is_some())
        {
            kinds.insert(address, kind);
        }
    }
    let resolve =
        |address: LegacyModuleAddress| -> Result<Result<NodeId, OutputLoss>, OutputBindingError> {
            let kind = *kinds.get(&address).ok_or(OutputBindingError::Context)?;
            match parts
                .bindings
                .resolve(source.source(), source.scope(), &address.to_string())?
            {
                ModuleResolution::Retained(binding) => {
                    let node = parts
                        .voice
                        .nodes
                        .iter()
                        .find(|node| node.id == binding.node())
                        .ok_or(OutputBindingError::Context)?;
                    if binding.graph() != parts.voice.id
                        || binding.kind() != kind
                        || native_kind(&node.definition) != Some(kind)
                    {
                        return Err(OutputBindingError::Context);
                    }
                    Ok(Ok(binding.node()))
                }
                ModuleResolution::Omitted => Ok(Err(
                    if declarations.get(&address).is_some_and(|count| *count > 1) {
                        OutputLoss::AmbiguousDeclaration
                    } else if catalogue.module(source.source().version(), kind).is_none() {
                        OutputLoss::SourceOnlyKind
                    } else {
                        OutputLoss::OmittedNativeOwner
                    },
                )),
                _ => Err(OutputBindingError::Context),
            }
        };
    let endpoint = |endpoint:Option<SourceOutputEndpoint>| -> Result<OutputEndpointBinding,OutputBindingError> {
        let Some(endpoint) = endpoint else {return Ok(OutputEndpointBinding::Absent);};
        match resolve(endpoint.module())? {
            Err(loss)=>Ok(OutputEndpointBinding::Omitted(loss)),
            Ok(node)=>{
                let kind = *kinds.get(&endpoint.module()).ok_or(OutputBindingError::Context)?;
                let module = catalogue.module(source.source().version(),kind).ok_or(OutputBindingError::Context)?;
                if !module.ports().any(|port|*port.name() == endpoint.port() && *port.direction() == PortDirection::Output) {return Err(OutputBindingError::Context);}
                Ok(OutputEndpointBinding::Retained(GraphEndpoint {node,port:PortKey::try_from(endpoint.port().as_str().to_owned())?}))
            }
        }
    };
    let mono = endpoint(source.mono())?;
    let left = endpoint(source.left())?;
    let right = endpoint(source.right())?;
    let terminal = match source.terminal().map(resolve).transpose()? {
        None => OutputTerminalBinding::Absent,
        Some(Ok(node)) => OutputTerminalBinding::Retained(node),
        Some(Err(loss)) => OutputTerminalBinding::Omitted(loss),
    };
    let mut voice = parts.voice.clone();
    voice.output = mono.endpoint().cloned();
    voice.canonicalize();
    Ok(BoundVoiceOutputs {
        source,
        targets: parts
            .bindings
            .targets()
            .ok_or(OutputBindingError::Context)?,
        revision: catalogue.source_revision().to_owned(),
        mono,
        terminal,
        left,
        right,
        voice,
    })
}

pub(super) fn native_kind(definition: &NodeDefinition) -> Option<ModuleType> {
    Some(match definition {
        NodeDefinition::LevelMeter(_) => ModuleType::LevelMeter,
        NodeDefinition::Oscilloscope(_) => ModuleType::Oscilloscope,
        NodeDefinition::SignalMonitor(_) => ModuleType::SignalMonitor,
        NodeDefinition::SpectrumAnalyzer(_) => ModuleType::SpectrumAnalyzer,
        NodeDefinition::Script(script) => match script.domain() {
            ScriptDomain::Control => ModuleType::Script,
            ScriptDomain::AudioStereo => ModuleType::AudioScript,
            // Root AudioScript conversion preserves its structural stereo
            // ports even for a mono program. AudioMono is another native shape.
            ScriptDomain::AudioMono => return None,
        },
        NodeDefinition::Oscillator(_) => ModuleType::Oscillator,
        NodeDefinition::Amplifier(_) => ModuleType::Amplifier,
        NodeDefinition::Sampler(_) => ModuleType::Sampler,
        NodeDefinition::ModMatrix(_) => ModuleType::ModMatrix,
        NodeDefinition::AudioInput(_) => ModuleType::AudioInput,
        NodeDefinition::Chorus(_) => ModuleType::Chorus,
        NodeDefinition::Compressor(_) => ModuleType::Compressor,
        NodeDefinition::Delay(_) => ModuleType::Delay,
        NodeDefinition::Waveshaper(_) => ModuleType::Waveshaper,
        NodeDefinition::Phaser(_) => ModuleType::Phaser,
        NodeDefinition::Univibe(_) => ModuleType::Univibe,
        NodeDefinition::Flanger(_) => ModuleType::Flanger,
        NodeDefinition::EnsembleChorus(_) => ModuleType::EnsembleChorus,
        NodeDefinition::TransientShaper(_) => ModuleType::TransientShaper,
        NodeDefinition::CrossoverSplitter(_) => ModuleType::CrossoverSplitter,
        NodeDefinition::FrequencyShifter(_) => ModuleType::FrequencyShifter,
        NodeDefinition::ModalResonator(_) => ModuleType::ModalResonator,
        NodeDefinition::BbdDelay(_) => ModuleType::BbdDelay,
        NodeDefinition::ReverseGateReverb(_) => ModuleType::ReverseGateReverb,
        NodeDefinition::GranularFx(_) => ModuleType::GranularFx,
        NodeDefinition::ShimmerReverb(_) => ModuleType::ShimmerReverb,
        NodeDefinition::Vocoder(_) => ModuleType::Vocoder,
        NodeDefinition::SubOscillator(_) => ModuleType::SubOscillator,
        NodeDefinition::AdditiveOsc(_) => ModuleType::AdditiveOsc,
        NodeDefinition::AmFormant(_) => ModuleType::AmFormant,
        NodeDefinition::MechanicalNoise(_) => ModuleType::MechanicalNoise,
        NodeDefinition::RingMod(_) => ModuleType::RingMod,
        NodeDefinition::LadderFilter(_) => ModuleType::LadderFilter,
        NodeDefinition::FormantFilter(_) => ModuleType::FormantFilter,
        NodeDefinition::BodyResonance(_) => ModuleType::BodyResonance,
        NodeDefinition::EnvelopeFollower(_) => ModuleType::EnvelopeFollower,
        NodeDefinition::DriftGenerator(_) => ModuleType::DriftGenerator,
        NodeDefinition::BeatDetector(_) => ModuleType::BeatDetector,
        NodeDefinition::ChaoticOsc(_) => ModuleType::ChaoticOsc,
        NodeDefinition::Convolver(_) => ModuleType::Convolver,
        NodeDefinition::Euclidean(_) => ModuleType::Euclidean,
        NodeDefinition::Fof(_) => ModuleType::Fof,
        NodeDefinition::Fooglers(_) => ModuleType::Fooglers,
        NodeDefinition::FractalOsc(_) => ModuleType::FractalOsc,
        NodeDefinition::GranularOsc(_) => ModuleType::GranularOsc,
        NodeDefinition::KeyboardPanner(_) => ModuleType::KeyboardPanner,
        NodeDefinition::KineticModulator(_) => ModuleType::KineticModulator,
        NodeDefinition::LaSynth(_) => ModuleType::LaSynth,
        NodeDefinition::MathOscillator(_) => ModuleType::MathOscillator,
        NodeDefinition::PadSynth(_) => ModuleType::PadSynth,
        NodeDefinition::PhaseVocoder(_) => ModuleType::PhaseVocoder,
        NodeDefinition::PitchTracker(_) => ModuleType::PitchTracker,
        NodeDefinition::RandomGates(_) => ModuleType::RandomGates,
        NodeDefinition::SidOscillator(_) => ModuleType::SidOscillator,
        NodeDefinition::SpatialPanner(_) => ModuleType::SpatialPanner,
        NodeDefinition::SpectralBlur(_) => ModuleType::SpectralBlur,
        NodeDefinition::TuringMachine(_) => ModuleType::TuringMachine,
        NodeDefinition::VectorMixer(_) => ModuleType::VectorMixer,
        NodeDefinition::VocalTract(_) => ModuleType::VocalTract,
        NodeDefinition::VoiceSynth(_) => ModuleType::VoiceSynth,
        NodeDefinition::MidSide(_) => ModuleType::MidSide,
        NodeDefinition::TiltEq(_) => ModuleType::TiltEq,
        NodeDefinition::Distortion(_) => ModuleType::Distortion,
        NodeDefinition::Envelope(_) => ModuleType::Envelope,
        NodeDefinition::Eq(_) => ModuleType::Eq,
        NodeDefinition::Filter(_) => ModuleType::Filter,
        NodeDefinition::Lfo(_) => ModuleType::Lfo,
        NodeDefinition::Limiter(_) => ModuleType::Limiter,
        NodeDefinition::Mixer(_) => ModuleType::Mixer,
        NodeDefinition::Mseg(_) => ModuleType::Mseg,
        NodeDefinition::Noise(_) => ModuleType::Noise,
        NodeDefinition::Reverb(_) => ModuleType::Reverb,
        NodeDefinition::StereoOutput(_) => ModuleType::StereoOutput,
        NodeDefinition::WavetableOscillator(_) => ModuleType::WavetableOsc,
    })
}
