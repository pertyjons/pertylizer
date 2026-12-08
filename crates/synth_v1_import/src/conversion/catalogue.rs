//! Frozen current-loader knowledge for V1 1.0 and 1.1 project import.
use std::collections::{BTreeMap, BTreeSet};

use crate::authoring::saved_parameters::LegacyParameterLookup;
use serde::Deserialize;
use synth_core::{
    ModuleParam, ModuleTypeId, PortDirection, PortName, PortType, PortValueDomain, ResponseCurve,
    ValueRange,
    params::{ModuleType, Param},
};
use synth_project_v2::format::LegacyProjectVersion;

/// Validated embedded constructor and descriptor knowledge. No V1 runtime edge.
#[derive(Debug)]
#[must_use]
pub struct Catalogue(WireCatalogue);
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct WireCatalogue {
    format_version: u32,
    source_revision: String,
    source_versions: Vec<String>,
    source_hashes: BTreeMap<String, String>,
    build_snapshot_hashes: BTreeMap<String, String>,
    modules: Vec<WireModule>,
}
/// One covered source module; ranges describe metadata, not setter behavior.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct WireModule {
    kind: ModuleType,
    type_id: ModuleTypeId,
    constructor: Vec<Param>,
    parameters: Vec<WireParameter>,
    ports: Vec<WirePort>,
}
/// Ordered lookup and choice information from the pinned descriptor.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct WireParameter {
    type_id: String,
    name: String,
    template: Param,
    // Internal table encoding: exact IEEE-754 binary32 bits, not source numbers.
    advertised_range_bits: [u32; 3],
    response_curve: ResponseCurve,
    choices: Vec<String>,
}
/// Source port contract, preserving descriptor order.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct WirePort {
    name: PortName,
    port_type: PortType,
    direction: PortDirection,
    value_domain: PortValueDomain,
}
/// Immutable validated module view, constructed only by a catalogue.
#[derive(Debug, Clone, Copy)]
#[must_use]
pub struct Module<'a> {
    wire: &'a WireModule,
    version: LegacyProjectVersion,
    revision: &'a str,
}
/// Validated source-knowledge identity, never a native entity identity.
#[derive(Debug, Clone, PartialEq, Eq)]
#[must_use]
pub struct ModuleProvenance {
    kind: ModuleType,
    version: LegacyProjectVersion,
    revision: String,
}
impl ModuleProvenance {
    pub const fn kind(&self) -> ModuleType {
        self.kind
    }
    pub const fn version(&self) -> LegacyProjectVersion {
        self.version
    }
    pub fn revision(&self) -> &str {
        &self.revision
    }
}
/// Immutable validated parameter view.
#[derive(Debug, Clone, Copy)]
#[must_use]
pub struct Parameter<'a> {
    wire: &'a WireParameter,
    module: Module<'a>,
}
/// Immutable validated port view.
#[derive(Debug, Clone, Copy)]
#[must_use]
pub struct Port<'a>(&'a WirePort);
#[derive(Debug, thiserror::Error)]
pub enum CatalogueError {
    #[error("invalid embedded V1 catalogue JSON: {0}")]
    Json(#[from] serde_json::Error),
    #[error("invalid embedded V1 catalogue: {0}")]
    Invalid(&'static str),
}
impl Catalogue {
    /// Load and validate the built-in table. This never reads source files.
    pub fn builtin() -> Result<Self, CatalogueError> {
        Self::parse(include_str!("catalogue.json"))
    }
    fn parse(text: &str) -> Result<Self, CatalogueError> {
        synth_project_v2::json::check_depth(text, synth_project_v2::json::CanonicalJsonDepth::MAX)
            .map_err(|_| CatalogueError::Invalid("JSON object structure"))?;
        let mut decoder = serde_json::Deserializer::from_str(text);
        let wire = WireCatalogue::deserialize(synth_project_v2::json::Strict(&mut decoder))?;
        decoder.end()?;
        if wire.format_version != 2
            || wire.source_versions != ["1.0", "1.1"]
            || wire.source_revision.len() != 64
            || !hex(&wire.source_revision)
            || wire.source_hashes.is_empty()
            || wire
                .build_snapshot_hashes
                .keys()
                .map(String::as_str)
                .collect::<Vec<_>>()
                != ["Cargo.lock", "Cargo.toml"]
            || wire
                .build_snapshot_hashes
                .values()
                .any(|hash| hash.len() != 64 || !hex(hash))
            || wire
                .source_hashes
                .values()
                .any(|hash| hash.len() != 64 || !hex(hash))
        {
            return Err(CatalogueError::Invalid("source qualification header"));
        }
        use sha2::{Digest, Sha256};
        let inventory = serde_json::to_vec(&(&wire.source_hashes, &wire.build_snapshot_hashes))?;
        let revision: String = Sha256::digest(inventory)
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect();
        if wire.source_revision != revision {
            return Err(CatalogueError::Invalid("source inventory revision"));
        }
        if wire.modules.len() != 75 {
            return Err(CatalogueError::Invalid("qualified module coverage"));
        }
        let mut kinds = BTreeSet::new();
        let mut ids = BTreeSet::new();
        for module in &wire.modules {
            if !kinds.insert(format!("{:?}", module.kind)) || !ids.insert(module.type_id.as_str()) {
                return Err(CatalogueError::Invalid("duplicate module"));
            }
            let expected_id = match module.kind {
                ModuleType::Amplifier => "amplifier",
                ModuleType::AudioInput => "audio_input",
                ModuleType::Chorus => "chorus",
                ModuleType::Compressor => "compressor",
                ModuleType::Delay => "delay",
                ModuleType::Waveshaper => "waveshaper",
                ModuleType::Phaser => "phaser",
                ModuleType::Univibe => "univibe",
                ModuleType::Flanger => "flanger",
                ModuleType::EnsembleChorus => "ensemble_chorus",
                ModuleType::TransientShaper => "transient_shaper",
                ModuleType::CrossoverSplitter => "crossover_splitter",
                ModuleType::FrequencyShifter => "frequency_shifter",
                ModuleType::ModalResonator => "modal_resonator",
                ModuleType::BbdDelay => "bbd_delay",
                ModuleType::ReverseGateReverb => "reverse_gate_reverb",
                ModuleType::GranularFx => "granular_fx",
                ModuleType::ShimmerReverb => "shimmer_reverb",
                ModuleType::Vocoder => "vocoder",
                ModuleType::SubOscillator => "sub_osc",
                ModuleType::AdditiveOsc => "additive_osc",
                ModuleType::AmFormant => "am_formant",
                ModuleType::MechanicalNoise => "mechanical_noise",
                ModuleType::RingMod => "ring_mod",
                ModuleType::LadderFilter => "ladder_filter",
                ModuleType::FormantFilter => "formant_filter",
                ModuleType::BodyResonance => "body_resonance",
                ModuleType::EnvelopeFollower => "envelope_follower",
                ModuleType::DriftGenerator => "drift_generator",
                ModuleType::MidSide => "mid_side",
                ModuleType::TiltEq => "tilt_eq",
                ModuleType::Distortion => "distortion",
                ModuleType::Envelope => "envelope",
                ModuleType::Eq => "eq",
                ModuleType::Filter => "filter",
                ModuleType::Lfo => "lfo",
                ModuleType::Limiter => "limiter",
                ModuleType::Mixer => "mixer",
                ModuleType::Mseg => "mseg",
                ModuleType::Noise => "noise",
                ModuleType::Oscillator => "oscillator",
                ModuleType::Reverb => "reverb",
                ModuleType::Sampler => "sampler",
                ModuleType::Script => "script",
                ModuleType::AudioScript => "audio_script",
                ModuleType::ModMatrix => "mod_matrix",
                ModuleType::LevelMeter => "level_meter",
                ModuleType::Oscilloscope => "oscilloscope",
                ModuleType::SignalMonitor => "signal_monitor",
                ModuleType::SpectrumAnalyzer => "spectrum_analyzer",
                ModuleType::StereoOutput => "stereo_output",
                ModuleType::WavetableOsc => "wavetable_osc",
                ModuleType::BeatDetector => "beat_detector",
                ModuleType::ChaoticOsc => "chaotic_osc",
                ModuleType::Convolver => "convolver",
                ModuleType::Euclidean => "euclidean",
                ModuleType::Fof => "fof",
                ModuleType::Fooglers => "fooglers",
                ModuleType::FractalOsc => "fractal_osc",
                ModuleType::GranularOsc => "granular_osc",
                ModuleType::KeyboardPanner => "keyboard_panner",
                ModuleType::KineticModulator => "kinetic_modulator",
                ModuleType::LaSynth => "la_synth",
                ModuleType::MathOscillator => "math_oscillator",
                ModuleType::PadSynth => "padsynth",
                ModuleType::PhaseVocoder => "phase_vocoder",
                ModuleType::PitchTracker => "pitch_tracker",
                ModuleType::RandomGates => "random_gates",
                ModuleType::SidOscillator => "sid_oscillator",
                ModuleType::SpatialPanner => "spatial_panner",
                ModuleType::SpectralBlur => "spectral_blur",
                ModuleType::TuringMachine => "turing_machine",
                ModuleType::VectorMixer => "vector_mixer",
                ModuleType::VocalTract => "vocal_tract",
                ModuleType::VoiceSynth => "voice_synth",
            };
            if module.type_id.as_str() != expected_id {
                return Err(CatalogueError::Invalid("module type ID"));
            }
            for (index, parameter) in module.constructor.iter().enumerate() {
                if !parameter.as_f32().is_finite()
                    || !parameter_belongs(module.kind, parameter)
                    || module.constructor[..index]
                        .iter()
                        .any(|previous| previous.same_kind(parameter))
                {
                    return Err(CatalogueError::Invalid("constructor parameter identity"));
                }
            }
            let mut ports = BTreeSet::new();
            for port in &module.ports {
                if !ports.insert(port.name) {
                    return Err(CatalogueError::Invalid("duplicate port"));
                }
            }
            let mut parameters = BTreeSet::new();
            for parameter in &module.parameters {
                let [min, max, default] = parameter.advertised_range_bits.map(f32::from_bits);
                if min > max
                    || default < min
                    || default > max
                    || !parameter_belongs(module.kind, &parameter.template)
                    || parameter.type_id.is_empty()
                    || !parameters.insert(&parameter.type_id)
                    || parameter
                        .advertised_range_bits
                        .iter()
                        .any(|bits| !f32::from_bits(*bits).is_finite())
                    || parameter.choices.iter().collect::<BTreeSet<_>>().len()
                        != parameter.choices.len()
                {
                    return Err(CatalogueError::Invalid("parameter metadata"));
                }
            }
        }
        Ok(Self(wire))
    }
    #[must_use]
    pub fn module(&self, version: LegacyProjectVersion, kind: ModuleType) -> Option<Module<'_>> {
        match version {
            LegacyProjectVersion::V1_0 | LegacyProjectVersion::V1_1 => self
                .0
                .modules
                .iter()
                .find(|module| module.kind == kind)
                .map(|wire| Module {
                    wire,
                    version,
                    revision: &self.0.source_revision,
                }),
        }
    }
    #[must_use]
    pub fn source_revision(&self) -> &str {
        &self.0.source_revision
    }
}
fn parameter_belongs(kind: ModuleType, parameter: &Param) -> bool {
    use synth_core::params::{AmplifierParam, MixerParam};
    match kind {
        ModuleType::LadderFilter => matches!(
            parameter,
            Param::Filter(
                synth_core::FilterParam::Cutoff(_)
                    | synth_core::FilterParam::Resonance(_)
                    | synth_core::FilterParam::Drive(_)
            )
        ),
        ModuleType::AudioInput => matches!(parameter, Param::Amplifier(AmplifierParam::Level(_))),
        ModuleType::StereoOutput => matches!(
            parameter,
            Param::Mixer(
                MixerParam::Master(_)
                    | MixerParam::Mute(_)
                    | MixerParam::Limit(_)
                    | MixerParam::Dither(_)
            ) | Param::Amplifier(AmplifierParam::Pan(_))
        ),
        _ => parameter.module_type() == kind,
    }
}
fn hex(text: &str) -> bool {
    text.bytes()
        .all(|byte| byte.is_ascii_hexdigit() && !byte.is_ascii_uppercase())
}
impl<'a> Module<'a> {
    pub fn provenance(&self) -> ModuleProvenance {
        ModuleProvenance {
            kind: self.kind(),
            version: self.version,
            revision: self.revision.to_owned(),
        }
    }
    #[must_use]
    pub const fn kind(&self) -> ModuleType {
        self.wire.kind
    }
    pub fn parameters(&self) -> impl Iterator<Item = Parameter<'a>> {
        self.wire.parameters.iter().map(|wire| Parameter {
            wire,
            module: *self,
        })
    }
    #[must_use]
    pub fn constructor(&self) -> &'a [Param] {
        &self.wire.constructor
    }
    pub fn ports(&self) -> impl Iterator<Item = Port<'a>> {
        self.wire.ports.iter().map(Port)
    }
    #[must_use]
    pub fn parameter(&self, key: &str, lookup: LegacyParameterLookup) -> Option<Parameter<'a>> {
        let parameters = &self.wire.parameters;
        let found = match lookup {
            LegacyParameterLookup::GlobalEffect => {
                parameters.iter().find(|parameter| parameter.type_id == key)
            }
            LegacyParameterLookup::Patch => {
                let normalize = |text: &str| text.to_lowercase().replace('_', " ");
                let key = normalize(key);
                parameters
                    .iter()
                    .find(|parameter| normalize(&parameter.type_id) == key)
                    .or_else(|| {
                        parameters
                            .iter()
                            .find(|parameter| normalize(&parameter.name) == key)
                    })
            }
        };
        found.map(|wire| Parameter {
            wire,
            module: *self,
        })
    }
}
impl<'a> Parameter<'a> {
    pub fn provenance(&self) -> ModuleProvenance {
        self.module.provenance()
    }
    #[must_use]
    pub fn type_id(&self) -> &'a str {
        &self.wire.type_id
    }
    /// Descriptor identity placeholder for interpreting an explicit source value.
    /// Its payload is neither a constructor default nor a setter normalization law.
    #[must_use]
    pub const fn template(&self) -> &'a Param {
        &self.wire.template
    }
    /// Checked source descriptor range, distinct from native setter/value domains.
    pub fn advertised_range(&self) -> ValueRange {
        ValueRange::new(
            f32::from_bits(self.wire.advertised_range_bits[0]),
            f32::from_bits(self.wire.advertised_range_bits[1]),
            f32::from_bits(self.wire.advertised_range_bits[2]),
        )
    }
    #[must_use]
    pub const fn response_curve(&self) -> ResponseCurve {
        self.wire.response_curve
    }
    #[must_use]
    pub fn choices(&self) -> &'a [String] {
        &self.wire.choices
    }
}
impl<'a> Port<'a> {
    #[must_use]
    pub const fn name(&self) -> &'a PortName {
        &self.0.name
    }
    #[must_use]
    pub const fn port_type(&self) -> &'a PortType {
        &self.0.port_type
    }
    #[must_use]
    pub const fn direction(&self) -> &'a PortDirection {
        &self.0.direction
    }
    #[must_use]
    pub const fn value_domain(&self) -> &'a PortValueDomain {
        &self.0.value_domain
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn value() -> serde_json::Value {
        let value = serde_json::from_str(include_str!("catalogue.json")).unwrap();
        assert!(Catalogue::parse(&serde_json::to_string(&value).unwrap()).is_ok());
        value
    }
    fn refuses(value: &serde_json::Value) {
        assert!(Catalogue::parse(&serde_json::to_string(value).unwrap()).is_err());
    }
    #[test]
    fn descriptor_curve_is_required_and_old_internal_table_versions_refuse() {
        let mut changed = value();
        changed["modules"][0]["parameters"][0]
            .as_object_mut()
            .unwrap()
            .remove("response_curve");
        refuses(&changed);
        let mut changed = value();
        changed["modules"][0]["parameters"][0]["response_curve"] = "Unknown".into();
        refuses(&changed);
        let mut changed = value();
        changed["modules"][0]["parameters"][0]["advertised_range_bits"] =
            serde_json::json!([1.0f32.to_bits(), 0.0f32.to_bits(), 0.5f32.to_bits()]);
        refuses(&changed);
        let mut changed = value();
        changed["format_version"] = 1.into();
        refuses(&changed);
    }
    #[test]
    fn closed_header_and_records_refuse_unknown_missing_and_duplicate_ids() {
        for key in [
            "format_version",
            "source_revision",
            "source_versions",
            "source_hashes",
            "build_snapshot_hashes",
            "modules",
        ] {
            let mut changed = value();
            changed.as_object_mut().unwrap().remove(key);
            refuses(&changed);
        }
        for pointer in [
            "",
            "/modules/0",
            "/modules/0/parameters/0",
            "/modules/0/ports/0",
        ] {
            let mut changed = value();
            changed
                .pointer_mut(pointer)
                .unwrap()
                .as_object_mut()
                .unwrap()
                .insert("unexpected".into(), true.into());
            refuses(&changed);
        }
        let mut changed = value();
        let duplicate = changed["modules"][0].clone();
        changed["modules"].as_array_mut().unwrap().push(duplicate);
        refuses(&changed);
        let mut changed = value();
        let duplicate = changed["modules"][0]["parameters"][0].clone();
        changed["modules"][0]["parameters"]
            .as_array_mut()
            .unwrap()
            .push(duplicate);
        refuses(&changed);
    }
    #[test]
    fn refuses_wrong_module_parameter_port_and_hash_identities() {
        let mut changed = value();
        changed["modules"][0]["kind"] = "sampler".into();
        refuses(&changed);
        let mut changed = value();
        changed["modules"][0]["type_id"] = "different".into();
        refuses(&changed);
        for field in ["constructor", "ports"] {
            let mut changed = value();
            let duplicate = changed["modules"][0][field][0].clone();
            changed["modules"][0][field]
                .as_array_mut()
                .unwrap()
                .push(duplicate);
            refuses(&changed);
        }
        let mut changed = value();
        changed["modules"][0]["constructor"][0] = changed["modules"][4]["constructor"][0].clone();
        refuses(&changed);
        let mut changed = value();
        changed["modules"][0]["parameters"][0]["template"] =
            changed["modules"][4]["parameters"][0]["template"].clone();
        refuses(&changed);
        let text = serde_json::to_string(&value()).unwrap();
        let parsed = value();
        let (key, hash) = parsed["source_hashes"]
            .as_object()
            .unwrap()
            .iter()
            .next()
            .unwrap();
        let entry = format!(
            "{}:{}",
            serde_json::to_string(key).unwrap(),
            serde_json::to_string(hash).unwrap()
        );
        let duplicate_hash = text.replacen(&entry, &format!("{entry},{entry}"), 1);
        assert!(Catalogue::parse(&duplicate_hash).is_err());
    }
}
