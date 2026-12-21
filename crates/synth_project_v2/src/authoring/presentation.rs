//! What an editor says about a module: its name and category, and for each
//! field a label, a short caption, a description and the group it belongs to.
//! Limits, units and defaults stay in the field register.
use crate::graph::NodeDefinition;
use thiserror::Error;

mod effects;
pub mod filter;
mod generators;
pub mod grid_ports;
pub mod lfo;
pub mod mod_grid;
mod modulators;
pub mod note_grid;
mod ports;
mod processors;
mod table;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Category {
    Oscillator,
    Sampler,
    Filter,
    Envelope,
    Modulator,
    Spatial,
    Mixer,
    Effect,
    Utility,
    Analysis,
    Output,
}

impl Category {
    pub const ALL: [Self; 11] = [
        Self::Oscillator,
        Self::Sampler,
        Self::Filter,
        Self::Envelope,
        Self::Modulator,
        Self::Spatial,
        Self::Mixer,
        Self::Effect,
        Self::Utility,
        Self::Analysis,
        Self::Output,
    ];

    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Oscillator => "Oscillator",
            Self::Sampler => "Sampler",
            Self::Filter => "Filter",
            Self::Envelope => "Envelope",
            Self::Modulator => "Modulator",
            Self::Spatial => "Spatial",
            Self::Mixer => "Mixer",
            Self::Effect => "Effect",
            Self::Utility => "Utility",
            Self::Analysis => "Analysis",
            Self::Output => "Output",
        }
    }

    /// The branch of a module browser the category belongs to.
    #[must_use]
    pub const fn branch(self) -> &'static str {
        match self {
            Self::Oscillator | Self::Sampler => "Generators",
            Self::Envelope | Self::Modulator => "Modulators",
            Self::Filter | Self::Spatial | Self::Mixer | Self::Effect | Self::Utility => {
                "Processors"
            }
            Self::Analysis | Self::Output => "Outputs",
        }
    }
}

/// How prominent a group is. Advanced groups may start closed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tier {
    Primary,
    Advanced,
}

/// A field's text. An array's fields share one entry, `segments/*/time`.
#[derive(Debug)]
#[must_use]
pub struct FieldText {
    pub key: &'static str,
    pub label: &'static str,
    /// For a card, where the group's title supplies the context.
    pub caption: &'static str,
    pub description: &'static str,
}

/// Fields shown together, in order. A group without a title opens the card.
#[derive(Debug)]
#[must_use]
pub struct Group {
    pub title: &'static str,
    pub tier: Tier,
    pub fields: &'static [FieldText],
}

/// Static type information, available before creating a project instance.
#[derive(Debug)]
#[must_use]
pub struct ModulePresentation {
    pub variant: &'static str,
    pub name: &'static str,
    pub short_name: &'static str,
    pub description: &'static str,
    pub category: Category,
    pub tags: &'static [&'static str],
    pub groups: &'static [Group],
}

/// Where a field's text was found.
#[must_use]
pub struct Placed {
    pub group: usize,
    /// The position among all of the module's entries.
    pub order: usize,
    pub text: &'static FieldText,
}

impl ModulePresentation {
    /// The text for a field address, `/attack` or `/segments/2/time`.
    #[must_use]
    pub fn field(&self, path: &str) -> Option<Placed> {
        let key = path.trim_start_matches('/');
        let mut order = 0;
        for (group, entry) in self.groups.iter().enumerate() {
            for text in entry.fields {
                if matches_address(text.key, key) {
                    return Some(Placed { group, order, text });
                }
                order += 1;
            }
        }
        None
    }
}

fn matches_address(pattern: &str, key: &str) -> bool {
    let mut pattern = pattern.split('/');
    let mut key = key.split('/');
    loop {
        match (pattern.next(), key.next()) {
            (None, None) => return true,
            (Some("*"), Some(_)) => {}
            (Some(expected), Some(part)) if expected == part => {}
            _ => return false,
        }
    }
}

/// Every DSP module type with a presentation. Note Grid has its own catalogue.
pub fn modules() -> impl Iterator<Item = &'static ModulePresentation> {
    [
        generators::MODULES,
        modulators::MODULES,
        processors::MODULES,
        effects::MODULES,
    ]
    .into_iter()
    .flatten()
}

/// The presentation of a native node variant.
#[must_use]
pub fn module(variant: &str) -> Option<&'static ModulePresentation> {
    modules().find(|module| module.variant == variant)
}

/// The presentation of a node's type.
pub fn module_type(
    node: &NodeDefinition,
) -> Result<Option<&'static ModulePresentation>, super::parameter_fields::FieldError> {
    let variant = super::parameter_fields::ParameterOwner::Native(node).variant()?;
    Ok(module(&variant))
}

/// Type of port.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum PortType {
    /// Audio signal (typically -1 to +1).
    Audio,
    /// Control signal (typically 0 to 1 or -1 to +1).
    Control,
    /// Gate/trigger signal (0 or 1).
    Gate,
    /// MIDI data.
    Midi,
}

impl PortType {
    /// Every signal type in stable catalog order.
    pub const ALL: [Self; 4] = [Self::Audio, Self::Control, Self::Gate, Self::Midi];

    /// Stable lowercase identifier used by schemas and discovery.
    #[must_use]
    pub const fn id(self) -> &'static str {
        match self {
            Self::Audio => "audio",
            Self::Control => "control",
            Self::Gate => "gate",
            Self::Midi => "midi",
        }
    }

    /// Canonical port-compatibility contract: whether a signal leaving an
    /// output port of `self` may drive an input port of type `dest`.
    #[must_use]
    pub fn can_drive(self, dest: Self) -> bool {
        matches!(
            (self, dest),
            (Self::Audio, Self::Audio)
                | (Self::Audio, Self::Control)
                | (Self::Control, Self::Audio)
                | (Self::Control, Self::Control)
                | (Self::Control, Self::Gate)
                | (Self::Gate, Self::Gate)
                | (Self::Gate, Self::Control)
                | (Self::Midi, Self::Midi)
        )
    }
}

impl std::fmt::Display for PortType {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(self.id())
    }
}

/// Direction of a port.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum PortDirection {
    Input,
    Output,
}

impl PortDirection {
    /// Stable lowercase identifier used by descriptor catalogs.
    #[must_use]
    pub const fn id(self) -> &'static str {
        match self {
            Self::Input => "input",
            Self::Output => "output",
        }
    }
}

/// Value semantics for a module port.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum PortValueDomain {
    /// Any finite audio sample; nominal linear amplitude is -1 to +1.
    Audio,
    /// Any finite control value with no narrower universal nominal range.
    Control,
    /// Any finite normalized control value; nominal range is 0 to 1.
    Unipolar,
    /// Any finite normalized control value; nominal range is -1 to +1.
    Bipolar,
    /// Any finite gate value, thresholded at 0.5; conventional values are 0/1.
    Gate,
    /// Pitch measured in octaves (+1 doubles frequency); per-module clamped.
    Octaves,
    /// Pitch measured in semitones (+12 doubles frequency); per-module clamped.
    Semitones,
    /// Any finite additive offset in SID frequency-register units.
    SidFrequencyRegisterOffset,
    /// Any finite additive offset in SID pulse-width-register units.
    SidPulseWidthRegisterOffset,
    /// MIDI channel/system messages rather than numeric sample values.
    Midi,
}

impl PortValueDomain {
    /// Stable lowercase identifier used by descriptor catalogs.
    #[must_use]
    pub const fn id(self) -> &'static str {
        match self {
            Self::Audio => "audio",
            Self::Control => "control",
            Self::Unipolar => "unipolar",
            Self::Bipolar => "bipolar",
            Self::Gate => "gate",
            Self::Octaves => "octaves",
            Self::Semitones => "semitones",
            Self::SidFrequencyRegisterOffset => "sid_frequency_register_offset",
            Self::SidPulseWidthRegisterOffset => "sid_pulse_width_register_offset",
            Self::Midi => "midi",
        }
    }
}

/// The three-letter YAMS lexical module prefix for a native node variant name.
#[must_use]
pub fn script_module_prefix(variant: &str) -> Option<&'static str> {
    Some(match variant {
        "oscillator" => "osc",
        "math_oscillator" => "mth",
        "sub_oscillator" => "sub",
        "noise" => "nse",
        "filter" => "flt",
        "envelope" => "env",
        "lfo" => "lfo",
        "amplifier" => "amp",
        "mixer" => "mix",
        "stereo_output" => "out",
        "delay" => "dly",
        "reverb" => "rev",
        "distortion" => "dst",
        "chorus" => "chr",
        "phaser" => "phs",
        "flanger" => "fln",
        "compressor" => "cmp",
        "eq" => "equ",
        "waveshaper" => "wsh",
        "oscilloscope" => "scp",
        "level_meter" => "mtr",
        "spectrum_analyzer" => "spa",
        "mod_matrix" => "mmx",
        "ring_mod" => "rng",
        "envelope_follower" => "efl",
        "wavetable_oscillator" | "wavetable_osc" => "wtb",
        "mseg" => "msg",
        "additive_osc" => "add",
        "bbd_delay" => "bbd",
        "mid_side" => "mds",
        "limiter" => "lmt",
        "euclidean" => "euc",
        "turing_machine" => "tur",
        "random_gates" => "rgt",
        "keyboard_panner" => "kbp",
        "body_resonance" => "bdy",
        "mechanical_noise" => "mec",
        "granular_osc" => "grn",
        "convolver" => "cnv",
        "phase_vocoder" => "pvc",
        "kinetic_modulator" => "kin",
        "signal_monitor" => "smn",
        "frequency_shifter" => "fsf",
        "vector_mixer" => "vec",
        "la_synth" => "las",
        "pitch_tracker" => "ptr",
        "ensemble_chorus" => "enc",
        "shimmer_reverb" => "shr",
        "granular_fx" => "gfx",
        "spectral_blur" => "sbl",
        "modal_resonator" => "mdr",
        "reverse_gate_reverb" => "rgr",
        "fractal_osc" => "frc",
        "sampler" => "sam",
        "audio_input" => "ain",
        "ladder_filter" => "ldr",
        "drift_generator" => "drf",
        "chaotic_osc" => "cha",
        "formant_filter" => "fmt",
        "fooglers" => "fog",
        "beat_detector" => "btd",
        "pad_synth" => "pad",
        "am_formant" => "amf",
        "tilt_eq" => "teq",
        "univibe" => "uvb",
        "crossover_splitter" => "cxo",
        "vocoder" => "vcd",
        "transient_shaper" => "tsh",
        "voice_synth" => "vox",
        "vocal_tract" => "vtr",
        "fof" => "fof",
        "script" => "scr",
        "audio_script" => "asc",
        "sid_oscillator" => "sid",
        "spatial_panner" => "spp",
        _ => return None,
    })
}

/// A socket of a module type, in display order. A project may hold a cable on
/// a socket that a renderer cannot execute; the socket still means this.
#[derive(Debug)]
#[must_use]
pub struct PortPresentation {
    pub key: &'static str,
    pub name: &'static str,
    pub short_name: &'static str,
    pub description: &'static str,
    pub direction: PortDirection,
    pub signal: PortType,
    /// The values the socket expects or produces.
    pub domain: PortValueDomain,
    /// The field an input modulates, `/cutoff`.
    pub parameter: Option<&'static str>,
}

/// The sockets of a native node variant. Empty for a type without sockets,
/// such as an insert effect that runs in chain order.
#[must_use]
pub fn ports(variant: &str) -> &'static [PortPresentation] {
    ports::PORTS
        .iter()
        .find(|(name, _)| *name == variant)
        .map_or(&[], |(_, ports)| ports)
}

/// Every variant with sockets, and its sockets.
pub fn all_ports() -> impl Iterator<Item = (&'static str, &'static [PortPresentation])> {
    ports::PORTS.iter().copied()
}

/// A single-voice sine source for creating an authored audio chain.
pub fn oscillator_preset() -> Result<crate::graph::OscillatorDefinition, PresetError> {
    use crate::choices::{AntiAliasMode, FmMode, Waveform};
    use synth_core_v2::{Cents, Gain, Hertz, Seconds, Semitones};
    Ok(crate::graph::OscillatorDefinition {
        waveform: Waveform::Sine,
        frequency: Hertz::A4.try_into()?,
        detune: Cents::ZERO.try_into()?,
        octave: Semitones::ZERO.try_into()?,
        pulse_width: 0.5.try_into()?,
        level: Gain::new(0.5)
            .map_err(|_| crate::values::ValueError::Range)?
            .try_into()?,
        phase: 0.0.try_into()?,
        fm_mode: FmMode::Exponential,
        fm_amount: 1.0.try_into()?,
        unison_voices: 1.try_into()?,
        unison_detune: Cents::new(10.)
            .map_err(|_| crate::values::ValueError::Range)?
            .try_into()?,
        unison_spread: 0.5.try_into()?,
        unison_phase_random: 0.0.try_into()?,
        cross_mod_amount: 0.0.try_into()?,
        anti_alias: AntiAliasMode::PolyBlep,
        glide_time: Seconds::ZERO.try_into()?,
    })
}

#[derive(Debug, Error)]
pub enum PresetError {
    #[error(transparent)]
    Value(#[from] crate::values::ValueError),
    #[error(transparent)]
    Sampling(#[from] crate::sampling::SamplingError),
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::authoring::parameter_domains::REGISTER;
    use serde_json::json;
    use std::collections::BTreeSet;

    #[test]
    fn creation_presets_hold_the_authored_values() {
        assert_eq!(
            serde_json::to_value(lfo::creation_preset().unwrap()).unwrap(),
            json!({"waveform":"Sine","rate":1.0,"depth":1.0,"phase":0.0,"tempo_sync":false,"sync_division":1.0,"retrigger":false})
        );
        let expected = json!({"mode":"Lowpass","model":"Standard","cutoff":2400.0,"resonance":0.24,"key_tracking":0.0,"drive":1.0,"envelope_amount":0.0,"cutoff_mod":0.0,"morph":0.0});
        assert_eq!(
            filter::creation_preset().unwrap(),
            serde_json::from_value(expected).unwrap()
        );
    }

    #[test]
    fn every_registered_type_and_field_has_one_text() {
        let mut variants: BTreeSet<_> = REGISTER.iter().map(|field| field.variant).collect();
        variants.insert("script");
        let described: Vec<_> = modules().map(|module| module.variant).collect();
        assert_eq!(described.len(), variants.len());
        assert_eq!(described.into_iter().collect::<BTreeSet<_>>(), variants);
        let mut used = BTreeSet::new();
        for field in REGISTER {
            let module = module(field.variant).unwrap();
            let matching = module
                .groups
                .iter()
                .flat_map(|group| group.fields)
                .filter(|text| matches_address(text.key, field.path.trim_start_matches('/')))
                .count();
            assert_eq!(matching, 1, "{}{}", field.variant, field.path);
            let placed = module.field(field.path).unwrap();
            used.insert((field.variant, placed.text.key));
        }
        // No text survives the field it described.
        for module in modules() {
            for text in module.groups.iter().flat_map(|group| group.fields) {
                assert!(
                    used.contains(&(module.variant, text.key)),
                    "{} {}",
                    module.variant,
                    text.key
                );
            }
        }
    }

    #[test]
    fn texts_are_complete_sentences_and_captions_are_distinct() {
        for module in modules().chain(note_grid::MODULES) {
            let at = module.variant;
            assert!(module.description.ends_with('.'), "{at}");
            assert!(!module.tags.is_empty(), "{at}");
            for (index, group) in module.groups.iter().enumerate() {
                // Only the opening group may go without a title.
                assert!(index == 0 || !group.title.is_empty(), "{at}");
                assert!(!group.fields.is_empty(), "{at} {}", group.title);
                let mut captions = BTreeSet::new();
                for text in group.fields {
                    let at = format!("{at} {}", text.key);
                    assert!(text.description.ends_with('.'), "{at}");
                    assert!(captions.insert(text.caption), "{at}: {}", text.caption);
                    for words in [text.label, text.caption] {
                        assert!(words.starts_with(|c: char| c.is_uppercase()), "{at}");
                        assert!(!words.contains('_'), "{at}");
                    }
                }
            }
            assert!(
                module
                    .groups
                    .first()
                    .is_none_or(|group| group.tier == Tier::Primary),
                "{at} opens with an advanced group"
            );
            let labels: Vec<_> = module
                .groups
                .iter()
                .flat_map(|g| g.fields)
                .map(|f| f.label)
                .collect();
            assert_eq!(
                labels.len(),
                labels.iter().collect::<BTreeSet<_>>().len(),
                "{at} labels"
            );
        }
    }
}
