//! Provisional Application conversion of complete typed V1 snapshots, not wire import.
//! Constructors and legacy loading remain the host's responsibility. No defaults
//! or audio-fidelity disposition are invented by this value boundary.
use serde::Serialize;
use serde_json::{Value, json};
use std::collections::BTreeSet;
use synth_core::params::*;
use synth_project_v2::{graph::NodeDefinition, identity::NodeId};
use thiserror::Error;

#[derive(Debug, Error)]
pub enum NativeParameterError {
    #[error("node {owner}: {module:?} requires a separate qualified conversion boundary")]
    Module { owner: NodeId, module: ModuleType },
    #[error("node {owner}: {module:?} has an unqualified or foreign parameter {parameter:?}")]
    Parameter {
        owner: NodeId,
        module: ModuleType,
        parameter: Param,
    },
    #[error("node {owner}: duplicate canonical field {field}")]
    Duplicate { owner: NodeId, field: String },
    #[error("node {owner}: missing canonical field {field}")]
    Missing { owner: NodeId, field: String },
    #[error("node {owner}: invalid value at {field}")]
    Value { owner: NodeId, field: String },
    #[error("node {owner}: canonical parameter decoding failed at {field}: {source}")]
    Canonical {
        owner: NodeId,
        field: String,
        #[source]
        source: serde_json::Error,
    },
}
type Result<T> = std::result::Result<T, NativeParameterError>;
fn encoded<T: Serialize>(owner: NodeId, field: &str, value: T) -> Result<Value> {
    let value = serde_json::to_value(value).map_err(|source| NativeParameterError::Canonical {
        owner,
        field: field.to_owned(),
        source,
    })?;
    if value.is_null() {
        return Err(NativeParameterError::Value {
            owner,
            field: field.to_owned(),
        });
    }
    Ok(value)
}
fn missing(value: &Value, path: &str) -> Option<String> {
    match value {
        Value::Null => Some(path.to_owned()),
        Value::Object(values) => values
            .iter()
            .find_map(|(key, value)| missing(value, &format!("{path}/{key}"))),
        Value::Array(values) => values
            .iter()
            .enumerate()
            .find_map(|(index, value)| missing(value, &format!("{path}/{index}"))),
        _ => None,
    }
}
/// Convert a complete materialized typed snapshot. Duplicate fields, missing
/// inactive values, aliases and unqualified module/reference families refuse.
/// The returned configuration still needs graph/project and renderer admission.
pub fn convert_native_parameters(
    owner: NodeId,
    module: ModuleType,
    parameters: &[Param],
) -> Result<NodeDefinition> {
    let (variant, mut fields) = match module {
        ModuleType::LevelMeter => ("level_meter", json!({"peak_hold": null})),
        ModuleType::Oscilloscope => (
            "oscilloscope",
            json!({"time_scale":null,"gain":null,"trigger_level":null,"initially_frozen":null}),
        ),
        ModuleType::SignalMonitor => (
            "signal_monitor",
            json!({"time_scale":null,"gain":null,"trigger_level":null,"initially_frozen":null}),
        ),
        ModuleType::SpectrumAnalyzer => ("spectrum_analyzer", json!({"gain":null})),
        ModuleType::Amplifier => (
            "amplifier",
            json!({"level": null, "pan": null, "cv_bipolar": null}),
        ),
        ModuleType::AudioInput => ("audio_input", json!({"level": null})),
        ModuleType::Oscillator => (
            "oscillator",
            json!({"waveform": null, "frequency": null, "detune": null, "octave": null, "pulse_width": null, "level": null, "phase": null, "fm_mode": null, "fm_amount": null, "unison_voices": null, "unison_detune": null, "unison_spread": null, "unison_phase_random": null, "cross_mod_amount": null, "anti_alias": null, "glide_time": null}),
        ),
        ModuleType::Envelope => (
            "envelope",
            json!({"attack": null, "decay": null, "sustain": null, "release": null, "time_scale": null, "attack_curve": null, "decay_curve": null, "release_curve": null, "velocity_sensitivity": null}),
        ),
        ModuleType::Filter => (
            "filter",
            json!({"mode": null, "cutoff": null, "resonance": null, "key_tracking": null, "drive": null, "envelope_amount": null, "cutoff_mod": null, "model": null, "morph": null}),
        ),
        ModuleType::Lfo => (
            "lfo",
            json!({"waveform": null, "rate": null, "depth": null, "phase": null, "tempo_sync": null, "sync_division": null, "retrigger": null}),
        ),
        ModuleType::Noise => ("noise", json!({"noise_type": null, "level": null})),
        ModuleType::WavetableOsc => (
            "wavetable_oscillator",
            json!({"table": null, "position": null, "detune": null, "octave": null, "level": null, "glide_time": null}),
        ),
        ModuleType::Chorus => (
            "chorus",
            json!({"rate": null, "depth": null, "mix": null, "voices": null}),
        ),
        ModuleType::Compressor => (
            "compressor",
            json!({"threshold": null, "ratio": null, "attack": null, "release": null, "makeup": null, "mix": null, "sidechain_enabled": null, "sidechain_filter": null}),
        ),
        ModuleType::Delay => (
            "delay",
            json!({"mode": null, "time_left": null, "time_right": null, "feedback": null, "mix": null, "high_cut_position": null, "tempo_sync": null, "sync_division": null}),
        ),
        ModuleType::Waveshaper => (
            "waveshaper",
            json!({"curve": null, "drive": null, "bias": null, "symmetry": null, "mix": null}),
        ),
        ModuleType::Phaser => (
            "phaser",
            json!({"rate": null, "depth": null, "feedback": null, "center_freq": null, "mix": null}),
        ),
        ModuleType::Univibe => (
            "univibe",
            json!({"rate": null, "depth": null, "feedback": null, "mix": null}),
        ),
        ModuleType::Flanger => (
            "flanger",
            json!({"rate": null, "depth": null, "feedback": null, "delay": null, "mix": null}),
        ),
        ModuleType::EnsembleChorus => (
            "ensemble_chorus",
            json!({"rate": null, "depth": null, "base_delay": null, "mix": null, "tone": null, "noise": null, "stereo_width": null, "voices": null}),
        ),
        ModuleType::TransientShaper => (
            "transient_shaper",
            json!({"attack": null, "sustain": null, "sensitivity": null, "window": null, "mix": null}),
        ),
        ModuleType::CrossoverSplitter => (
            "crossover_splitter",
            json!({"frequency": null, "low_gain": null, "high_gain": null, "mix": null}),
        ),
        ModuleType::FrequencyShifter => (
            "frequency_shifter",
            json!({"shift": null, "mix": null, "mode": null}),
        ),
        ModuleType::ModalResonator => (
            "modal_resonator",
            json!({"base_note": null, "spread": null, "modes": null, "decay": null, "brightness": null, "mix": null}),
        ),
        ModuleType::BbdDelay => (
            "bbd_delay",
            json!({"time": null, "feedback": null, "tone": null, "wow_flutter": null, "clock_noise": null, "mix": null}),
        ),
        ModuleType::ReverseGateReverb => (
            "reverse_gate_reverb",
            json!({"window": null, "mode": null, "trigger": null, "threshold": null, "gate_time": null, "mix": null}),
        ),
        ModuleType::GranularFx => (
            "granular_fx",
            json!({"buffer": null, "grain_size": null, "density": null, "position": null, "pos_spread": null, "pitch_spread": null, "pan_spread": null, "freeze": null, "mix": null}),
        ),
        ModuleType::ShimmerReverb => (
            "shimmer_reverb",
            json!({"room_size": null, "decay": null, "damping": null, "pre_delay": null, "pitch": null, "shimmer": null, "mix": null}),
        ),
        ModuleType::Vocoder => (
            "vocoder",
            json!({"order": null, "window_size": null, "mix": null}),
        ),
        ModuleType::SubOscillator => (
            "sub_oscillator",
            json!({"waveform": null, "octave": null, "level": null, "glide_time": null}),
        ),
        ModuleType::AdditiveOsc => (
            "additive_osc",
            json!({"tilt": null, "odd_even": null, "brightness": null, "stretch": null, "randomize": null, "level": null, "glide_time": null}),
        ),
        ModuleType::AmFormant => (
            "am_formant",
            json!({"vowel": null, "carrier_ratio": null, "depth": null, "level": null}),
        ),
        ModuleType::MechanicalNoise => (
            "mechanical_noise",
            json!({"noise_type": null, "duration": null, "cutoff": null, "vel_sens": null, "level": null}),
        ),
        ModuleType::RingMod => (
            "ring_mod",
            json!({"carrier_freq": null, "carrier_wave": null, "mix": null, "freq_ratio": null, "key_track": null}),
        ),
        ModuleType::LadderFilter => (
            "ladder_filter",
            json!({"cutoff": null, "resonance": null, "drive": null}),
        ),
        ModuleType::FormantFilter => (
            "formant_filter",
            json!({"vowel": null, "cutoff": null, "resonance": null, "mix": null}),
        ),
        ModuleType::BodyResonance => (
            "body_resonance",
            json!({"freq": null, "resonance": null, "size": null, "bright": null, "mix": null}),
        ),
        ModuleType::EnvelopeFollower => (
            "envelope_follower",
            json!({"attack": null, "release": null, "sensitivity": null}),
        ),
        ModuleType::DriftGenerator => (
            "drift_generator",
            json!({"rate": null, "depth": null, "smoothness": null}),
        ),
        ModuleType::BeatDetector => (
            "beat_detector",
            json!({"sensitivity": null, "filter_freq": null, "hold_time": null}),
        ),
        ModuleType::ChaoticOsc => (
            "chaotic_osc",
            json!({"system": null, "rate": null, "chaos": null, "depth": null}),
        ),
        ModuleType::Convolver => (
            "convolver",
            json!({"ir_type": null, "mix": null, "pre_delay": null, "decay": null, "brightness": null, "dynamic": null}),
        ),
        ModuleType::Euclidean => (
            "euclidean",
            json!({"steps": null, "pulses": null, "rotation": null, "swing": null}),
        ),
        ModuleType::Fof => (
            "fof",
            json!({"vowel": null, "formant_shift": null, "skirt": null, "bandwidth": null, "breathiness": null, "vibrato_rate": null, "vibrato_depth": null, "unison_voices": null, "unison_detune": null, "unison_spread": null, "level": null}),
        ),
        ModuleType::Fooglers => (
            "fooglers",
            json!({"tap1": null, "tap2": null, "feedback": null, "damping": null, "level": null}),
        ),
        ModuleType::FractalOsc => (
            "fractal_osc",
            json!({"roughness": null, "spacing": null, "dispersion": null, "spread": null, "level": null, "glide_time": null}),
        ),
        ModuleType::GranularOsc => (
            "granular_osc",
            json!({"grain_size": null, "density": null, "position": null, "pos_spread": null, "pitch_spread": null, "pan_spread": null, "freeze": null, "window": null, "source": null, "level": null, "glide_time": null}),
        ),
        ModuleType::KeyboardPanner => (
            "keyboard_panner",
            json!({"spread": null, "center": null, "curve": null, "invert": null}),
        ),
        ModuleType::KineticModulator => (
            "kinetic_modulator",
            json!({"duration": null, "curve": null, "overshoot": null, "loop_mode": null, "bipolar": null, "retrigger": null}),
        ),
        ModuleType::LaSynth => (
            "la_synth",
            json!({"attack_type": null, "attack_time": null, "attack_level": null, "x_fade_time": null, "brightness": null}),
        ),
        ModuleType::MathOscillator => (
            "math_oscillator",
            json!({"algorithm": null, "frequency": null, "param_a": null, "param_b": null, "param_c": null, "level": null, "glide_time": null}),
        ),
        ModuleType::PadSynth => (
            "pad_synth",
            json!({"bandwidth": null, "tilt": null, "detune": null, "base_freq": null, "level": null}),
        ),
        ModuleType::PhaseVocoder => (
            "phase_vocoder",
            json!({"pitch_shift": null, "freeze": null, "fft_size": null, "mix": null}),
        ),
        ModuleType::PitchTracker => (
            "pitch_tracker",
            json!({"sensitivity": null, "min_freq": null, "max_freq": null, "smoothing": null}),
        ),
        ModuleType::RandomGates => (
            "random_gates",
            json!({"density": null, "seed": null, "burst": null, "gate_len": null}),
        ),
        ModuleType::SidOscillator => (
            "sid_oscillator",
            json!({"noise_seed": null, "triangle": null, "sawtooth": null, "pulse": null, "noise": null, "freq_reg": null, "track_pitch": null, "pw_reg": null, "test": null, "ring_mod": null, "hard_sync": null, "model": null, "clock": null, "quality": null, "dc_block": null, "level": null, "glide_time": null, "seq_len": null, "seq_rate": null, "seq_loop": null, "waveform_steps": [null, null, null, null, null, null, null, null, null, null, null, null, null, null, null, null], "seq_freq_mask": null, "frequency_steps": [null, null, null, null, null, null, null, null, null, null, null, null, null, null, null, null]}),
        ),
        ModuleType::SpatialPanner => (
            "spatial_panner",
            json!({"x": null, "y": null, "z": null, "diffusion": null, "er_level": null, "direct_level": null, "absorption": null, "air_absorption": null, "distance": null}),
        ),
        ModuleType::SpectralBlur => (
            "spectral_blur",
            json!({"fft_size": null, "blur_time": null, "blur_freq": null, "freeze": null, "mix": null}),
        ),
        ModuleType::TuringMachine => (
            "turing_machine",
            json!({"mutation": null, "range": null, "scale": null, "length": null}),
        ),
        ModuleType::VectorMixer => ("vector_mixer", json!({"x": null, "y": null})),
        ModuleType::VocalTract => (
            "vocal_tract",
            json!({"tongue": null, "constriction": null, "lips": null, "length": null, "nasality": null, "breathiness": null, "level": null}),
        ),
        ModuleType::VoiceSynth => (
            "voice_synth",
            json!({"vowel": null, "formant_shift": null, "breathiness": null, "open_quotient": null, "tilt": null, "vibrato_rate": null, "vibrato_depth": null, "unison_voices": null, "unison_detune": null, "unison_spread": null, "level": null}),
        ),
        ModuleType::MidSide => (
            "mid_side",
            json!({"width":null,"mid_gain":null,"side_gain":null,"rotation":null,"mix":null}),
        ),
        ModuleType::TiltEq => (
            "tilt_eq",
            json!({"tilt":null,"center_freq":null,"mix":null}),
        ),
        ModuleType::Distortion => (
            "distortion",
            json!({"mode": null, "drive": null, "tone": null, "mix": null, "bit_depth": null}),
        ),
        ModuleType::Eq => (
            "eq",
            json!({"low_frequency": null, "low_gain": null, "mid_frequency": null, "mid_gain": null, "mid_q": null, "high_frequency": null, "high_gain": null, "mix": null}),
        ),
        ModuleType::Limiter => (
            "limiter",
            json!({"ceiling": null, "look_ahead": null, "release": null, "mix": null}),
        ),
        ModuleType::Reverb => (
            "reverb",
            json!({"room_size": null, "pre_delay": null, "damping": null, "width": null, "mix": null, "decay": null, "diffusion": null, "low_cut": null}),
        ),
        ModuleType::Mixer => (
            "mixer",
            json!({"master": null, "mute": null, "limiter_enabled": null, "input_levels": [null, null, null, null, null, null, null, null]}),
        ),
        ModuleType::Mseg => (
            "mseg",
            json!({"active_count": null, "sustain_segment": null, "loop_start": null, "loop_end": null, "loop_enabled": null, "time_scale": null, "segments": [{"slot": 0, "time": null, "level": null, "curve": null}, {"slot": 1, "time": null, "level": null, "curve": null}, {"slot": 2, "time": null, "level": null, "curve": null}, {"slot": 3, "time": null, "level": null, "curve": null}, {"slot": 4, "time": null, "level": null, "curve": null}, {"slot": 5, "time": null, "level": null, "curve": null}, {"slot": 6, "time": null, "level": null, "curve": null}, {"slot": 7, "time": null, "level": null, "curve": null}, {"slot": 8, "time": null, "level": null, "curve": null}, {"slot": 9, "time": null, "level": null, "curve": null}, {"slot": 10, "time": null, "level": null, "curve": null}, {"slot": 11, "time": null, "level": null, "curve": null}, {"slot": 12, "time": null, "level": null, "curve": null}, {"slot": 13, "time": null, "level": null, "curve": null}, {"slot": 14, "time": null, "level": null, "curve": null}, {"slot": 15, "time": null, "level": null, "curve": null}]}),
        ),
        ModuleType::StereoOutput => (
            "stereo_output",
            json!({"level": null, "mute": null, "limiter_enabled": null, "dither": null, "pan": null}),
        ),
        _ => return Err(NativeParameterError::Module { owner, module }),
    };
    let mut seen = BTreeSet::new();
    for parameter in parameters {
        let (path, value) = native_parameter_assignment(owner, module, *parameter)?;
        if !seen.insert(path.clone()) {
            return Err(NativeParameterError::Duplicate { owner, field: path });
        }
        let target = fields
            .pointer_mut(&path)
            .ok_or(NativeParameterError::Value { owner, field: path })?;
        *target = value;
    }
    if let Some(field) = missing(&fields, "") {
        return Err(NativeParameterError::Missing { owner, field });
    }
    let document = json!({variant: fields});
    serde_path_to_error::deserialize(document).map_err(|error| NativeParameterError::Canonical {
        owner,
        field: error.path().to_string(),
        source: error.into_inner(),
    })
}

/// Typed fixed-field assignment shared by complete snapshots and wire preparation.
pub(crate) fn native_parameter_assignment(
    owner: NodeId,
    module: ModuleType,
    parameter: Param,
) -> Result<(String, Value)> {
    Ok(match (module, parameter) {
        (ModuleType::LevelMeter, Param::LevelMeter(LevelMeterParam::PeakHold(value))) => (
            "/peak_hold".to_owned(),
            encoded(owner, "/peak_hold", value)?,
        ),
        (ModuleType::Oscilloscope, Param::Oscilloscope(OscilloscopeParam::Time(value))) => (
            "/time_scale".to_owned(),
            encoded(owner, "/time_scale", value)?,
        ),
        (ModuleType::Oscilloscope, Param::Oscilloscope(OscilloscopeParam::Gain(value))) => {
            ("/gain".to_owned(), encoded(owner, "/gain", value)?)
        }
        (ModuleType::Oscilloscope, Param::Oscilloscope(OscilloscopeParam::Trigger(value))) => (
            "/trigger_level".to_owned(),
            encoded(owner, "/trigger_level", value)?,
        ),
        (ModuleType::Oscilloscope, Param::Oscilloscope(OscilloscopeParam::Frozen(value))) => (
            "/initially_frozen".to_owned(),
            encoded(owner, "/initially_frozen", value)?,
        ),
        (ModuleType::SignalMonitor, Param::SignalMonitor(SignalMonitorParam::Time(value))) => (
            "/time_scale".to_owned(),
            encoded(owner, "/time_scale", value)?,
        ),
        (ModuleType::SignalMonitor, Param::SignalMonitor(SignalMonitorParam::Gain(value))) => {
            ("/gain".to_owned(), encoded(owner, "/gain", value)?)
        }
        (ModuleType::SignalMonitor, Param::SignalMonitor(SignalMonitorParam::Trigger(value))) => (
            "/trigger_level".to_owned(),
            encoded(owner, "/trigger_level", value)?,
        ),
        (ModuleType::SignalMonitor, Param::SignalMonitor(SignalMonitorParam::Frozen(value))) => (
            "/initially_frozen".to_owned(),
            encoded(owner, "/initially_frozen", value)?,
        ),
        (
            ModuleType::SpectrumAnalyzer,
            Param::SpectrumAnalyzer(SpectrumAnalyzerParam::Gain(value)),
        ) => ("/gain".to_owned(), encoded(owner, "/gain", value)?),
        (ModuleType::Sampler, Param::Sampler(SamplerParam::PitchTracking(value))) => (
            "/pitch_tracking".to_owned(),
            encoded(owner, "/pitch_tracking", value)?,
        ),
        (ModuleType::Sampler, Param::Sampler(SamplerParam::Level(value))) => {
            ("/level".to_owned(), encoded(owner, "/level", value)?)
        }
        (ModuleType::Sampler, Param::Sampler(SamplerParam::PlayMode(value))) => (
            "/play_mode".to_owned(),
            encoded(owner, "/play_mode", value)?,
        ),
        (ModuleType::Sampler, Param::Sampler(SamplerParam::Direction(value))) => (
            "/direction".to_owned(),
            encoded(owner, "/direction", value)?,
        ),
        (ModuleType::Sampler, Param::Sampler(SamplerParam::VelocitySensitivity(value))) => (
            "/velocity_sensitivity".to_owned(),
            encoded(owner, "/velocity_sensitivity", value)?,
        ),
        (ModuleType::Sampler, Param::Sampler(SamplerParam::FineTune(value))) => (
            "/fine_tune".to_owned(),
            encoded(owner, "/fine_tune", value)?,
        ),
        (ModuleType::Sampler, Param::Sampler(SamplerParam::StartOffset(value))) => (
            "/start_offset".to_owned(),
            encoded(owner, "/start_offset", value)?,
        ),
        (ModuleType::Amplifier, Param::Amplifier(AmplifierParam::Level(value))) => {
            ("/level".to_owned(), encoded(owner, "/level", value)?)
        }
        (ModuleType::Amplifier, Param::Amplifier(AmplifierParam::Pan(value))) => {
            ("/pan".to_owned(), encoded(owner, "/pan", value)?)
        }
        (ModuleType::Amplifier, Param::Amplifier(AmplifierParam::CvBipolar(value))) => (
            "/cv_bipolar".to_owned(),
            encoded(owner, "/cv_bipolar", value)?,
        ),
        (ModuleType::AudioInput, Param::Amplifier(AmplifierParam::Level(value))) => {
            ("/level".to_owned(), encoded(owner, "/level", value)?)
        }
        (ModuleType::Oscillator, Param::Oscillator(OscillatorParam::Waveform(value))) => {
            ("/waveform".to_owned(), encoded(owner, "/waveform", value)?)
        }
        (ModuleType::Oscillator, Param::Oscillator(OscillatorParam::Frequency(value))) => (
            "/frequency".to_owned(),
            encoded(owner, "/frequency", value)?,
        ),
        (ModuleType::Oscillator, Param::Oscillator(OscillatorParam::Detune(value))) => {
            ("/detune".to_owned(), encoded(owner, "/detune", value)?)
        }
        (ModuleType::Oscillator, Param::Oscillator(OscillatorParam::Octave(value))) => {
            ("/octave".to_owned(), encoded(owner, "/octave", value)?)
        }
        (ModuleType::Oscillator, Param::Oscillator(OscillatorParam::PulseWidth(value))) => (
            "/pulse_width".to_owned(),
            encoded(owner, "/pulse_width", value)?,
        ),
        (ModuleType::Oscillator, Param::Oscillator(OscillatorParam::Level(value))) => {
            ("/level".to_owned(), encoded(owner, "/level", value)?)
        }
        (ModuleType::Oscillator, Param::Oscillator(OscillatorParam::Phase(value))) => {
            ("/phase".to_owned(), encoded(owner, "/phase", value)?)
        }
        (ModuleType::Oscillator, Param::Oscillator(OscillatorParam::FmMode(value))) => {
            ("/fm_mode".to_owned(), encoded(owner, "/fm_mode", value)?)
        }
        (ModuleType::Oscillator, Param::Oscillator(OscillatorParam::FmAmount(value))) => (
            "/fm_amount".to_owned(),
            encoded(owner, "/fm_amount", value)?,
        ),
        (ModuleType::Oscillator, Param::Oscillator(OscillatorParam::UnisonVoices(value))) => (
            "/unison_voices".to_owned(),
            encoded(owner, "/unison_voices", value)?,
        ),
        (ModuleType::Oscillator, Param::Oscillator(OscillatorParam::UnisonDetune(value))) => (
            "/unison_detune".to_owned(),
            encoded(owner, "/unison_detune", value)?,
        ),
        (ModuleType::Oscillator, Param::Oscillator(OscillatorParam::UnisonSpread(value))) => (
            "/unison_spread".to_owned(),
            encoded(owner, "/unison_spread", value)?,
        ),
        (ModuleType::Oscillator, Param::Oscillator(OscillatorParam::UnisonPhaseRandom(value))) => (
            "/unison_phase_random".to_owned(),
            encoded(owner, "/unison_phase_random", value)?,
        ),
        (ModuleType::Oscillator, Param::Oscillator(OscillatorParam::CrossModAmount(value))) => (
            "/cross_mod_amount".to_owned(),
            encoded(owner, "/cross_mod_amount", value)?,
        ),
        (ModuleType::Oscillator, Param::Oscillator(OscillatorParam::AntiAlias(value))) => (
            "/anti_alias".to_owned(),
            encoded(owner, "/anti_alias", value)?,
        ),
        (ModuleType::Oscillator, Param::Oscillator(OscillatorParam::GlideTime(value))) => (
            "/glide_time".to_owned(),
            encoded(owner, "/glide_time", value)?,
        ),
        (ModuleType::Envelope, Param::Envelope(EnvelopeParam::Attack(value))) => {
            ("/attack".to_owned(), encoded(owner, "/attack", value)?)
        }
        (ModuleType::Envelope, Param::Envelope(EnvelopeParam::Decay(value))) => {
            ("/decay".to_owned(), encoded(owner, "/decay", value)?)
        }
        (ModuleType::Envelope, Param::Envelope(EnvelopeParam::Sustain(value))) => {
            ("/sustain".to_owned(), encoded(owner, "/sustain", value)?)
        }
        (ModuleType::Envelope, Param::Envelope(EnvelopeParam::Release(value))) => {
            ("/release".to_owned(), encoded(owner, "/release", value)?)
        }
        (ModuleType::Envelope, Param::Envelope(EnvelopeParam::TimeScale(value))) => (
            "/time_scale".to_owned(),
            encoded(owner, "/time_scale", value)?,
        ),
        (ModuleType::Envelope, Param::Envelope(EnvelopeParam::AttackCurve(value))) => (
            "/attack_curve".to_owned(),
            encoded(owner, "/attack_curve", value)?,
        ),
        (ModuleType::Envelope, Param::Envelope(EnvelopeParam::DecayCurve(value))) => (
            "/decay_curve".to_owned(),
            encoded(owner, "/decay_curve", value)?,
        ),
        (ModuleType::Envelope, Param::Envelope(EnvelopeParam::ReleaseCurve(value))) => (
            "/release_curve".to_owned(),
            encoded(owner, "/release_curve", value)?,
        ),
        (ModuleType::Envelope, Param::Envelope(EnvelopeParam::VelocitySensitivity(value))) => (
            "/velocity_sensitivity".to_owned(),
            encoded(owner, "/velocity_sensitivity", value)?,
        ),
        (ModuleType::Filter, Param::Filter(FilterParam::Mode(value))) => {
            ("/mode".to_owned(), encoded(owner, "/mode", value)?)
        }
        (ModuleType::Filter, Param::Filter(FilterParam::Cutoff(value))) => {
            ("/cutoff".to_owned(), encoded(owner, "/cutoff", value)?)
        }
        (ModuleType::Filter, Param::Filter(FilterParam::Resonance(value))) => (
            "/resonance".to_owned(),
            encoded(owner, "/resonance", value)?,
        ),
        (ModuleType::Filter, Param::Filter(FilterParam::KeyTracking(value))) => (
            "/key_tracking".to_owned(),
            encoded(owner, "/key_tracking", value)?,
        ),
        (ModuleType::Filter, Param::Filter(FilterParam::Drive(value))) => {
            ("/drive".to_owned(), encoded(owner, "/drive", value)?)
        }
        (ModuleType::Filter, Param::Filter(FilterParam::EnvAmount(value))) => (
            "/envelope_amount".to_owned(),
            encoded(owner, "/envelope_amount", value)?,
        ),
        (ModuleType::Filter, Param::Filter(FilterParam::CutoffMod(value))) => (
            "/cutoff_mod".to_owned(),
            encoded(owner, "/cutoff_mod", value)?,
        ),
        (ModuleType::Filter, Param::Filter(FilterParam::Model(value))) => {
            ("/model".to_owned(), encoded(owner, "/model", value)?)
        }
        (ModuleType::Filter, Param::Filter(FilterParam::Morph(value))) => {
            ("/morph".to_owned(), encoded(owner, "/morph", value)?)
        }
        (ModuleType::Lfo, Param::Lfo(LfoParam::Waveform(value))) => {
            ("/waveform".to_owned(), encoded(owner, "/waveform", value)?)
        }
        (ModuleType::Lfo, Param::Lfo(LfoParam::Rate(value))) => {
            ("/rate".to_owned(), encoded(owner, "/rate", value)?)
        }
        (ModuleType::Lfo, Param::Lfo(LfoParam::Depth(value))) => {
            ("/depth".to_owned(), encoded(owner, "/depth", value)?)
        }
        (ModuleType::Lfo, Param::Lfo(LfoParam::Phase(value))) => {
            ("/phase".to_owned(), encoded(owner, "/phase", value)?)
        }
        (ModuleType::Lfo, Param::Lfo(LfoParam::TempoSync(value))) => (
            "/tempo_sync".to_owned(),
            encoded(owner, "/tempo_sync", value)?,
        ),
        (ModuleType::Lfo, Param::Lfo(LfoParam::SyncDivision(value))) => (
            "/sync_division".to_owned(),
            encoded(owner, "/sync_division", value)?,
        ),
        (ModuleType::Lfo, Param::Lfo(LfoParam::Retrigger(value))) => (
            "/retrigger".to_owned(),
            encoded(owner, "/retrigger", value)?,
        ),
        (ModuleType::Noise, Param::Noise(NoiseParam::Type(value))) => (
            "/noise_type".to_owned(),
            encoded(owner, "/noise_type", value)?,
        ),
        (ModuleType::Noise, Param::Noise(NoiseParam::Level(value))) => {
            ("/level".to_owned(), encoded(owner, "/level", value)?)
        }
        (ModuleType::WavetableOsc, Param::WavetableOsc(WavetableParam::Table(value))) => {
            ("/table".to_owned(), encoded(owner, "/table", value)?)
        }
        (ModuleType::WavetableOsc, Param::WavetableOsc(WavetableParam::Position(value))) => {
            ("/position".to_owned(), encoded(owner, "/position", value)?)
        }
        (ModuleType::WavetableOsc, Param::WavetableOsc(WavetableParam::Detune(value))) => {
            ("/detune".to_owned(), encoded(owner, "/detune", value)?)
        }
        (ModuleType::WavetableOsc, Param::WavetableOsc(WavetableParam::Octave(value))) => {
            ("/octave".to_owned(), encoded(owner, "/octave", value)?)
        }
        (ModuleType::WavetableOsc, Param::WavetableOsc(WavetableParam::Level(value))) => {
            ("/level".to_owned(), encoded(owner, "/level", value)?)
        }
        (ModuleType::WavetableOsc, Param::WavetableOsc(WavetableParam::GlideTime(value))) => (
            "/glide_time".to_owned(),
            encoded(owner, "/glide_time", value)?,
        ),
        (ModuleType::Chorus, Param::Chorus(ChorusParam::Rate(value))) => {
            ("/rate".to_owned(), encoded(owner, "/rate", value)?)
        }
        (ModuleType::Chorus, Param::Chorus(ChorusParam::Depth(value))) => {
            ("/depth".to_owned(), encoded(owner, "/depth", value)?)
        }
        (ModuleType::Chorus, Param::Chorus(ChorusParam::Mix(value))) => {
            ("/mix".to_owned(), encoded(owner, "/mix", value)?)
        }
        (ModuleType::Chorus, Param::Chorus(ChorusParam::Voices(value))) => {
            ("/voices".to_owned(), encoded(owner, "/voices", value)?)
        }
        (ModuleType::Compressor, Param::Compressor(CompressorParam::Threshold(value))) => (
            "/threshold".to_owned(),
            encoded(owner, "/threshold", value)?,
        ),
        (ModuleType::Compressor, Param::Compressor(CompressorParam::Ratio(value))) => {
            ("/ratio".to_owned(), encoded(owner, "/ratio", value)?)
        }
        (ModuleType::Compressor, Param::Compressor(CompressorParam::Attack(value))) => {
            ("/attack".to_owned(), encoded(owner, "/attack", value)?)
        }
        (ModuleType::Compressor, Param::Compressor(CompressorParam::Release(value))) => {
            ("/release".to_owned(), encoded(owner, "/release", value)?)
        }
        (ModuleType::Compressor, Param::Compressor(CompressorParam::Makeup(value))) => {
            ("/makeup".to_owned(), encoded(owner, "/makeup", value)?)
        }
        (ModuleType::Compressor, Param::Compressor(CompressorParam::Mix(value))) => {
            ("/mix".to_owned(), encoded(owner, "/mix", value)?)
        }
        (ModuleType::Compressor, Param::Compressor(CompressorParam::SidechainEnabled(value))) => (
            "/sidechain_enabled".to_owned(),
            encoded(owner, "/sidechain_enabled", value)?,
        ),
        (ModuleType::Compressor, Param::Compressor(CompressorParam::SidechainFilter(value))) => (
            "/sidechain_filter".to_owned(),
            encoded(owner, "/sidechain_filter", value)?,
        ),
        (ModuleType::Delay, Param::Delay(DelayParam::Mode(value))) => {
            ("/mode".to_owned(), encoded(owner, "/mode", value)?)
        }
        (ModuleType::Delay, Param::Delay(DelayParam::TimeLeft(value))) => (
            "/time_left".to_owned(),
            encoded(owner, "/time_left", value)?,
        ),
        (ModuleType::Delay, Param::Delay(DelayParam::TimeRight(value))) => (
            "/time_right".to_owned(),
            encoded(owner, "/time_right", value)?,
        ),
        (ModuleType::Delay, Param::Delay(DelayParam::Feedback(value))) => {
            ("/feedback".to_owned(), encoded(owner, "/feedback", value)?)
        }
        (ModuleType::Delay, Param::Delay(DelayParam::Mix(value))) => {
            ("/mix".to_owned(), encoded(owner, "/mix", value)?)
        }
        (ModuleType::Delay, Param::Delay(DelayParam::Damping(value))) => (
            "/high_cut_position".to_owned(),
            encoded(owner, "/high_cut_position", value)?,
        ),
        (ModuleType::Delay, Param::Delay(DelayParam::TempoSync(value))) => (
            "/tempo_sync".to_owned(),
            encoded(owner, "/tempo_sync", value)?,
        ),
        (ModuleType::Delay, Param::Delay(DelayParam::SyncDivision(value))) => (
            "/sync_division".to_owned(),
            encoded(owner, "/sync_division", value)?,
        ),
        (ModuleType::Waveshaper, Param::Waveshaper(WaveshaperParam::Curve(value))) => {
            ("/curve".to_owned(), encoded(owner, "/curve", value)?)
        }
        (ModuleType::Waveshaper, Param::Waveshaper(WaveshaperParam::Drive(value))) => {
            ("/drive".to_owned(), encoded(owner, "/drive", value)?)
        }
        (ModuleType::Waveshaper, Param::Waveshaper(WaveshaperParam::Bias(value))) => {
            ("/bias".to_owned(), encoded(owner, "/bias", value)?)
        }
        (ModuleType::Waveshaper, Param::Waveshaper(WaveshaperParam::Symmetry(value))) => {
            ("/symmetry".to_owned(), encoded(owner, "/symmetry", value)?)
        }
        (ModuleType::Waveshaper, Param::Waveshaper(WaveshaperParam::Mix(value))) => {
            ("/mix".to_owned(), encoded(owner, "/mix", value)?)
        }
        (ModuleType::Phaser, Param::Phaser(PhaserParam::Rate(value))) => {
            ("/rate".to_owned(), encoded(owner, "/rate", value)?)
        }
        (ModuleType::Phaser, Param::Phaser(PhaserParam::Depth(value))) => {
            ("/depth".to_owned(), encoded(owner, "/depth", value)?)
        }
        (ModuleType::Phaser, Param::Phaser(PhaserParam::Feedback(value))) => {
            ("/feedback".to_owned(), encoded(owner, "/feedback", value)?)
        }
        (ModuleType::Phaser, Param::Phaser(PhaserParam::CenterFreq(value))) => (
            "/center_freq".to_owned(),
            encoded(owner, "/center_freq", value)?,
        ),
        (ModuleType::Phaser, Param::Phaser(PhaserParam::Mix(value))) => {
            ("/mix".to_owned(), encoded(owner, "/mix", value)?)
        }
        (ModuleType::Univibe, Param::Univibe(UnivibeParam::Rate(value))) => {
            ("/rate".to_owned(), encoded(owner, "/rate", value)?)
        }
        (ModuleType::Univibe, Param::Univibe(UnivibeParam::Depth(value))) => {
            ("/depth".to_owned(), encoded(owner, "/depth", value)?)
        }
        (ModuleType::Univibe, Param::Univibe(UnivibeParam::Feedback(value))) => {
            ("/feedback".to_owned(), encoded(owner, "/feedback", value)?)
        }
        (ModuleType::Univibe, Param::Univibe(UnivibeParam::Mix(value))) => {
            ("/mix".to_owned(), encoded(owner, "/mix", value)?)
        }
        (ModuleType::Flanger, Param::Flanger(FlangerParam::Rate(value))) => {
            ("/rate".to_owned(), encoded(owner, "/rate", value)?)
        }
        (ModuleType::Flanger, Param::Flanger(FlangerParam::Depth(value))) => {
            ("/depth".to_owned(), encoded(owner, "/depth", value)?)
        }
        (ModuleType::Flanger, Param::Flanger(FlangerParam::Feedback(value))) => {
            ("/feedback".to_owned(), encoded(owner, "/feedback", value)?)
        }
        (ModuleType::Flanger, Param::Flanger(FlangerParam::Delay(value))) => {
            ("/delay".to_owned(), encoded(owner, "/delay", value)?)
        }
        (ModuleType::Flanger, Param::Flanger(FlangerParam::Mix(value))) => {
            ("/mix".to_owned(), encoded(owner, "/mix", value)?)
        }
        (ModuleType::EnsembleChorus, Param::EnsembleChorus(EnsembleChorusParam::Rate(value))) => {
            ("/rate".to_owned(), encoded(owner, "/rate", value)?)
        }
        (ModuleType::EnsembleChorus, Param::EnsembleChorus(EnsembleChorusParam::Depth(value))) => {
            ("/depth".to_owned(), encoded(owner, "/depth", value)?)
        }
        (
            ModuleType::EnsembleChorus,
            Param::EnsembleChorus(EnsembleChorusParam::BaseDelay(value)),
        ) => (
            "/base_delay".to_owned(),
            encoded(owner, "/base_delay", value)?,
        ),
        (ModuleType::EnsembleChorus, Param::EnsembleChorus(EnsembleChorusParam::Mix(value))) => {
            ("/mix".to_owned(), encoded(owner, "/mix", value)?)
        }
        (ModuleType::EnsembleChorus, Param::EnsembleChorus(EnsembleChorusParam::Tone(value))) => {
            ("/tone".to_owned(), encoded(owner, "/tone", value)?)
        }
        (ModuleType::EnsembleChorus, Param::EnsembleChorus(EnsembleChorusParam::Noise(value))) => {
            ("/noise".to_owned(), encoded(owner, "/noise", value)?)
        }
        (
            ModuleType::EnsembleChorus,
            Param::EnsembleChorus(EnsembleChorusParam::StereoWidth(value)),
        ) => (
            "/stereo_width".to_owned(),
            encoded(owner, "/stereo_width", value)?,
        ),
        (ModuleType::EnsembleChorus, Param::EnsembleChorus(EnsembleChorusParam::Voices(value))) => {
            ("/voices".to_owned(), encoded(owner, "/voices", value)?)
        }
        (
            ModuleType::TransientShaper,
            Param::TransientShaper(TransientShaperParam::Attack(value)),
        ) => ("/attack".to_owned(), encoded(owner, "/attack", value)?),
        (
            ModuleType::TransientShaper,
            Param::TransientShaper(TransientShaperParam::Sustain(value)),
        ) => ("/sustain".to_owned(), encoded(owner, "/sustain", value)?),
        (
            ModuleType::TransientShaper,
            Param::TransientShaper(TransientShaperParam::Sensitivity(value)),
        ) => (
            "/sensitivity".to_owned(),
            encoded(owner, "/sensitivity", value)?,
        ),
        (
            ModuleType::TransientShaper,
            Param::TransientShaper(TransientShaperParam::Window(value)),
        ) => ("/window".to_owned(), encoded(owner, "/window", value)?),
        (ModuleType::TransientShaper, Param::TransientShaper(TransientShaperParam::Mix(value))) => {
            ("/mix".to_owned(), encoded(owner, "/mix", value)?)
        }
        (ModuleType::CrossoverSplitter, Param::Crossover(CrossoverParam::Frequency(value))) => (
            "/frequency".to_owned(),
            encoded(owner, "/frequency", value)?,
        ),
        (ModuleType::CrossoverSplitter, Param::Crossover(CrossoverParam::LowGain(value))) => {
            ("/low_gain".to_owned(), encoded(owner, "/low_gain", value)?)
        }
        (ModuleType::CrossoverSplitter, Param::Crossover(CrossoverParam::HighGain(value))) => (
            "/high_gain".to_owned(),
            encoded(owner, "/high_gain", value)?,
        ),
        (ModuleType::CrossoverSplitter, Param::Crossover(CrossoverParam::Mix(value))) => {
            ("/mix".to_owned(), encoded(owner, "/mix", value)?)
        }
        (
            ModuleType::FrequencyShifter,
            Param::FrequencyShifter(FrequencyShifterParam::Shift(value)),
        ) => ("/shift".to_owned(), encoded(owner, "/shift", value)?),
        (
            ModuleType::FrequencyShifter,
            Param::FrequencyShifter(FrequencyShifterParam::Mix(value)),
        ) => ("/mix".to_owned(), encoded(owner, "/mix", value)?),
        (
            ModuleType::FrequencyShifter,
            Param::FrequencyShifter(FrequencyShifterParam::Mode(value)),
        ) => ("/mode".to_owned(), encoded(owner, "/mode", value)?),
        (
            ModuleType::ModalResonator,
            Param::ModalResonator(ModalResonatorParam::BaseNote(value)),
        ) => (
            "/base_note".to_owned(),
            encoded(owner, "/base_note", value)?,
        ),
        (ModuleType::ModalResonator, Param::ModalResonator(ModalResonatorParam::Spread(value))) => {
            ("/spread".to_owned(), encoded(owner, "/spread", value)?)
        }
        (ModuleType::ModalResonator, Param::ModalResonator(ModalResonatorParam::Modes(value))) => {
            ("/modes".to_owned(), encoded(owner, "/modes", value)?)
        }
        (ModuleType::ModalResonator, Param::ModalResonator(ModalResonatorParam::Decay(value))) => {
            ("/decay".to_owned(), encoded(owner, "/decay", value)?)
        }
        (
            ModuleType::ModalResonator,
            Param::ModalResonator(ModalResonatorParam::Brightness(value)),
        ) => (
            "/brightness".to_owned(),
            encoded(owner, "/brightness", value)?,
        ),
        (ModuleType::ModalResonator, Param::ModalResonator(ModalResonatorParam::Mix(value))) => {
            ("/mix".to_owned(), encoded(owner, "/mix", value)?)
        }
        (ModuleType::BbdDelay, Param::BbdDelay(BbdDelayParam::Time(value))) => {
            let token = synth_project_v2::native::BbdSecondsToken::try_new(value.as_f32())
                .map_err(|_| NativeParameterError::Value {
                    owner,
                    field: "/time".to_owned(),
                })?;
            ("/time".to_owned(), encoded(owner, "/time", token)?)
        }
        (ModuleType::BbdDelay, Param::BbdDelay(BbdDelayParam::Feedback(value))) => {
            ("/feedback".to_owned(), encoded(owner, "/feedback", value)?)
        }
        (ModuleType::BbdDelay, Param::BbdDelay(BbdDelayParam::Tone(value))) => {
            ("/tone".to_owned(), encoded(owner, "/tone", value)?)
        }
        (ModuleType::BbdDelay, Param::BbdDelay(BbdDelayParam::WowFlutter(value))) => (
            "/wow_flutter".to_owned(),
            encoded(owner, "/wow_flutter", value)?,
        ),
        (ModuleType::BbdDelay, Param::BbdDelay(BbdDelayParam::ClockNoise(value))) => (
            "/clock_noise".to_owned(),
            encoded(owner, "/clock_noise", value)?,
        ),
        (ModuleType::BbdDelay, Param::BbdDelay(BbdDelayParam::Mix(value))) => {
            ("/mix".to_owned(), encoded(owner, "/mix", value)?)
        }
        (
            ModuleType::ReverseGateReverb,
            Param::ReverseGateReverb(ReverseGateReverbParam::WindowTime(value)),
        ) => ("/window".to_owned(), encoded(owner, "/window", value)?),
        (
            ModuleType::ReverseGateReverb,
            Param::ReverseGateReverb(ReverseGateReverbParam::Mode(value)),
        ) => ("/mode".to_owned(), encoded(owner, "/mode", value)?),
        (
            ModuleType::ReverseGateReverb,
            Param::ReverseGateReverb(ReverseGateReverbParam::Trigger(value)),
        ) => ("/trigger".to_owned(), encoded(owner, "/trigger", value)?),
        (
            ModuleType::ReverseGateReverb,
            Param::ReverseGateReverb(ReverseGateReverbParam::Threshold(value)),
        ) => (
            "/threshold".to_owned(),
            encoded(owner, "/threshold", value)?,
        ),
        (
            ModuleType::ReverseGateReverb,
            Param::ReverseGateReverb(ReverseGateReverbParam::GateTime(value)),
        ) => (
            "/gate_time".to_owned(),
            encoded(owner, "/gate_time", value)?,
        ),
        (
            ModuleType::ReverseGateReverb,
            Param::ReverseGateReverb(ReverseGateReverbParam::Mix(value)),
        ) => ("/mix".to_owned(), encoded(owner, "/mix", value)?),
        (ModuleType::GranularFx, Param::GranularFx(GranularFxParam::BufferTime(value))) => {
            ("/buffer".to_owned(), encoded(owner, "/buffer", value)?)
        }
        (ModuleType::GranularFx, Param::GranularFx(GranularFxParam::GrainSize(value))) => (
            "/grain_size".to_owned(),
            encoded(owner, "/grain_size", value)?,
        ),
        (ModuleType::GranularFx, Param::GranularFx(GranularFxParam::Density(value))) => {
            ("/density".to_owned(), encoded(owner, "/density", value)?)
        }
        (ModuleType::GranularFx, Param::GranularFx(GranularFxParam::Position(value))) => {
            ("/position".to_owned(), encoded(owner, "/position", value)?)
        }
        (ModuleType::GranularFx, Param::GranularFx(GranularFxParam::PositionSpread(value))) => (
            "/pos_spread".to_owned(),
            encoded(owner, "/pos_spread", value)?,
        ),
        (ModuleType::GranularFx, Param::GranularFx(GranularFxParam::PitchSpread(value))) => (
            "/pitch_spread".to_owned(),
            encoded(owner, "/pitch_spread", value)?,
        ),
        (ModuleType::GranularFx, Param::GranularFx(GranularFxParam::PanSpread(value))) => (
            "/pan_spread".to_owned(),
            encoded(owner, "/pan_spread", value)?,
        ),
        (ModuleType::GranularFx, Param::GranularFx(GranularFxParam::Freeze(value))) => {
            ("/freeze".to_owned(), encoded(owner, "/freeze", value)?)
        }
        (ModuleType::GranularFx, Param::GranularFx(GranularFxParam::Mix(value))) => {
            ("/mix".to_owned(), encoded(owner, "/mix", value)?)
        }
        (ModuleType::ShimmerReverb, Param::ShimmerReverb(ShimmerReverbParam::RoomSize(value))) => (
            "/room_size".to_owned(),
            encoded(owner, "/room_size", value)?,
        ),
        (ModuleType::ShimmerReverb, Param::ShimmerReverb(ShimmerReverbParam::Decay(value))) => {
            ("/decay".to_owned(), encoded(owner, "/decay", value)?)
        }
        (ModuleType::ShimmerReverb, Param::ShimmerReverb(ShimmerReverbParam::Damping(value))) => {
            ("/damping".to_owned(), encoded(owner, "/damping", value)?)
        }
        (ModuleType::ShimmerReverb, Param::ShimmerReverb(ShimmerReverbParam::PreDelay(value))) => (
            "/pre_delay".to_owned(),
            encoded(owner, "/pre_delay", value)?,
        ),
        (
            ModuleType::ShimmerReverb,
            Param::ShimmerReverb(ShimmerReverbParam::PitchSemitones(value)),
        ) => ("/pitch".to_owned(), encoded(owner, "/pitch", value)?),
        (
            ModuleType::ShimmerReverb,
            Param::ShimmerReverb(ShimmerReverbParam::ShimmerMix(value)),
        ) => ("/shimmer".to_owned(), encoded(owner, "/shimmer", value)?),
        (ModuleType::ShimmerReverb, Param::ShimmerReverb(ShimmerReverbParam::Mix(value))) => {
            ("/mix".to_owned(), encoded(owner, "/mix", value)?)
        }
        (ModuleType::Vocoder, Param::Vocoder(VocoderParam::Order(value))) => {
            ("/order".to_owned(), encoded(owner, "/order", value)?)
        }
        (ModuleType::Vocoder, Param::Vocoder(VocoderParam::WindowSize(value))) => (
            "/window_size".to_owned(),
            encoded(owner, "/window_size", value)?,
        ),
        (ModuleType::Vocoder, Param::Vocoder(VocoderParam::Mix(value))) => {
            ("/mix".to_owned(), encoded(owner, "/mix", value)?)
        }
        (ModuleType::SubOscillator, Param::SubOsc(SubOscParam::Waveform(value))) => {
            ("/waveform".to_owned(), encoded(owner, "/waveform", value)?)
        }
        (ModuleType::SubOscillator, Param::SubOsc(SubOscParam::Octave(value))) => {
            ("/octave".to_owned(), encoded(owner, "/octave", value)?)
        }
        (ModuleType::SubOscillator, Param::SubOsc(SubOscParam::Level(value))) => {
            ("/level".to_owned(), encoded(owner, "/level", value)?)
        }
        (ModuleType::SubOscillator, Param::SubOsc(SubOscParam::GlideTime(value))) => (
            "/glide_time".to_owned(),
            encoded(owner, "/glide_time", value)?,
        ),
        (ModuleType::AdditiveOsc, Param::AdditiveOsc(AdditiveParam::Tilt(value))) => {
            ("/tilt".to_owned(), encoded(owner, "/tilt", value)?)
        }
        (ModuleType::AdditiveOsc, Param::AdditiveOsc(AdditiveParam::OddEven(value))) => {
            ("/odd_even".to_owned(), encoded(owner, "/odd_even", value)?)
        }
        (ModuleType::AdditiveOsc, Param::AdditiveOsc(AdditiveParam::Brightness(value))) => (
            "/brightness".to_owned(),
            encoded(owner, "/brightness", value)?,
        ),
        (ModuleType::AdditiveOsc, Param::AdditiveOsc(AdditiveParam::Stretch(value))) => {
            ("/stretch".to_owned(), encoded(owner, "/stretch", value)?)
        }
        (ModuleType::AdditiveOsc, Param::AdditiveOsc(AdditiveParam::Randomize(value))) => (
            "/randomize".to_owned(),
            encoded(owner, "/randomize", value)?,
        ),
        (ModuleType::AdditiveOsc, Param::AdditiveOsc(AdditiveParam::Level(value))) => {
            ("/level".to_owned(), encoded(owner, "/level", value)?)
        }
        (ModuleType::AdditiveOsc, Param::AdditiveOsc(AdditiveParam::GlideTime(value))) => (
            "/glide_time".to_owned(),
            encoded(owner, "/glide_time", value)?,
        ),
        (ModuleType::AmFormant, Param::AmFormant(AmFormantParam::Vowel(value))) => {
            ("/vowel".to_owned(), encoded(owner, "/vowel", value)?)
        }
        (ModuleType::AmFormant, Param::AmFormant(AmFormantParam::CarrierRatio(value))) => (
            "/carrier_ratio".to_owned(),
            encoded(owner, "/carrier_ratio", value)?,
        ),
        (ModuleType::AmFormant, Param::AmFormant(AmFormantParam::Depth(value))) => {
            ("/depth".to_owned(), encoded(owner, "/depth", value)?)
        }
        (ModuleType::AmFormant, Param::AmFormant(AmFormantParam::Level(value))) => {
            ("/level".to_owned(), encoded(owner, "/level", value)?)
        }
        (
            ModuleType::MechanicalNoise,
            Param::MechanicalNoise(MechanicalNoiseParam::NoiseType(value)),
        ) => (
            "/noise_type".to_owned(),
            encoded(owner, "/noise_type", value)?,
        ),
        (
            ModuleType::MechanicalNoise,
            Param::MechanicalNoise(MechanicalNoiseParam::Duration(value)),
        ) => ("/duration".to_owned(), encoded(owner, "/duration", value)?),
        (
            ModuleType::MechanicalNoise,
            Param::MechanicalNoise(MechanicalNoiseParam::Cutoff(value)),
        ) => ("/cutoff".to_owned(), encoded(owner, "/cutoff", value)?),
        (
            ModuleType::MechanicalNoise,
            Param::MechanicalNoise(MechanicalNoiseParam::VelocitySens(value)),
        ) => ("/vel_sens".to_owned(), encoded(owner, "/vel_sens", value)?),
        (
            ModuleType::MechanicalNoise,
            Param::MechanicalNoise(MechanicalNoiseParam::Level(value)),
        ) => ("/level".to_owned(), encoded(owner, "/level", value)?),
        (ModuleType::RingMod, Param::RingMod(RingModParam::CarrierFreq(value))) => (
            "/carrier_freq".to_owned(),
            encoded(owner, "/carrier_freq", value)?,
        ),
        (ModuleType::RingMod, Param::RingMod(RingModParam::CarrierWaveform(value))) => (
            "/carrier_wave".to_owned(),
            encoded(owner, "/carrier_wave", value)?,
        ),
        (ModuleType::RingMod, Param::RingMod(RingModParam::Mix(value))) => {
            ("/mix".to_owned(), encoded(owner, "/mix", value)?)
        }
        (ModuleType::RingMod, Param::RingMod(RingModParam::FreqRatio(value))) => (
            "/freq_ratio".to_owned(),
            encoded(owner, "/freq_ratio", value)?,
        ),
        (ModuleType::RingMod, Param::RingMod(RingModParam::TrackKeyboard(value))) => (
            "/key_track".to_owned(),
            encoded(owner, "/key_track", value)?,
        ),
        (ModuleType::LadderFilter, Param::Filter(FilterParam::Cutoff(value))) => {
            ("/cutoff".to_owned(), encoded(owner, "/cutoff", value)?)
        }
        (ModuleType::LadderFilter, Param::Filter(FilterParam::Resonance(value))) => (
            "/resonance".to_owned(),
            encoded(owner, "/resonance", value)?,
        ),
        (ModuleType::LadderFilter, Param::Filter(FilterParam::Drive(value))) => {
            ("/drive".to_owned(), encoded(owner, "/drive", value)?)
        }
        (ModuleType::FormantFilter, Param::FormantFilter(FormantFilterParam::Vowel(value))) => {
            ("/vowel".to_owned(), encoded(owner, "/vowel", value)?)
        }
        (ModuleType::FormantFilter, Param::FormantFilter(FormantFilterParam::Cutoff(value))) => {
            ("/cutoff".to_owned(), encoded(owner, "/cutoff", value)?)
        }
        (ModuleType::FormantFilter, Param::FormantFilter(FormantFilterParam::Resonance(value))) => {
            (
                "/resonance".to_owned(),
                encoded(owner, "/resonance", value)?,
            )
        }
        (ModuleType::FormantFilter, Param::FormantFilter(FormantFilterParam::Mix(value))) => {
            ("/mix".to_owned(), encoded(owner, "/mix", value)?)
        }
        (ModuleType::BodyResonance, Param::BodyResonance(BodyResonanceParam::Frequency(value))) => {
            ("/freq".to_owned(), encoded(owner, "/freq", value)?)
        }
        (ModuleType::BodyResonance, Param::BodyResonance(BodyResonanceParam::Resonance(value))) => {
            (
                "/resonance".to_owned(),
                encoded(owner, "/resonance", value)?,
            )
        }
        (ModuleType::BodyResonance, Param::BodyResonance(BodyResonanceParam::Size(value))) => {
            ("/size".to_owned(), encoded(owner, "/size", value)?)
        }
        (
            ModuleType::BodyResonance,
            Param::BodyResonance(BodyResonanceParam::Brightness(value)),
        ) => ("/bright".to_owned(), encoded(owner, "/bright", value)?),
        (ModuleType::BodyResonance, Param::BodyResonance(BodyResonanceParam::Mix(value))) => {
            ("/mix".to_owned(), encoded(owner, "/mix", value)?)
        }
        (
            ModuleType::EnvelopeFollower,
            Param::EnvelopeFollower(EnvelopeFollowerParam::Attack(value)),
        ) => ("/attack".to_owned(), encoded(owner, "/attack", value)?),
        (
            ModuleType::EnvelopeFollower,
            Param::EnvelopeFollower(EnvelopeFollowerParam::Release(value)),
        ) => ("/release".to_owned(), encoded(owner, "/release", value)?),
        (
            ModuleType::EnvelopeFollower,
            Param::EnvelopeFollower(EnvelopeFollowerParam::Sensitivity(value)),
        ) => (
            "/sensitivity".to_owned(),
            encoded(owner, "/sensitivity", value)?,
        ),
        (ModuleType::DriftGenerator, Param::DriftGenerator(DriftGeneratorParam::Rate(value))) => {
            let token = synth_project_v2::native::DriftHertzToken::try_new(value.as_f32())
                .map_err(|_| NativeParameterError::Value {
                    owner,
                    field: "/rate".to_owned(),
                })?;
            ("/rate".to_owned(), encoded(owner, "/rate", token)?)
        }
        (ModuleType::DriftGenerator, Param::DriftGenerator(DriftGeneratorParam::Depth(value))) => {
            ("/depth".to_owned(), encoded(owner, "/depth", value)?)
        }
        (
            ModuleType::DriftGenerator,
            Param::DriftGenerator(DriftGeneratorParam::Smoothness(value)),
        ) => (
            "/smoothness".to_owned(),
            encoded(owner, "/smoothness", value)?,
        ),
        (ModuleType::BeatDetector, Param::BeatDetector(BeatDetectorParam::Sensitivity(value))) => (
            "/sensitivity".to_owned(),
            encoded(owner, "/sensitivity", value)?,
        ),
        (ModuleType::BeatDetector, Param::BeatDetector(BeatDetectorParam::FilterFreq(value))) => (
            "/filter_freq".to_owned(),
            encoded(owner, "/filter_freq", value)?,
        ),
        (ModuleType::BeatDetector, Param::BeatDetector(BeatDetectorParam::HoldTime(value))) => (
            "/hold_time".to_owned(),
            encoded(owner, "/hold_time", value)?,
        ),
        (ModuleType::ChaoticOsc, Param::ChaoticOsc(ChaoticOscParam::System(value))) => {
            ("/system".to_owned(), encoded(owner, "/system", value)?)
        }
        (ModuleType::ChaoticOsc, Param::ChaoticOsc(ChaoticOscParam::Rate(value))) => {
            let path = "/rate".to_owned();
            let token = synth_project_v2::native::DriftHertzToken::try_new(value.as_f32())
                .map_err(|_| NativeParameterError::Value {
                    owner,
                    field: path.clone(),
                })?;
            let encoded = encoded(owner, &path, token)?;
            (path, encoded)
        }
        (ModuleType::ChaoticOsc, Param::ChaoticOsc(ChaoticOscParam::Chaos(value))) => {
            ("/chaos".to_owned(), encoded(owner, "/chaos", value)?)
        }
        (ModuleType::ChaoticOsc, Param::ChaoticOsc(ChaoticOscParam::Depth(value))) => {
            ("/depth".to_owned(), encoded(owner, "/depth", value)?)
        }
        (ModuleType::Convolver, Param::Convolver(ConvolverParam::Ir(value))) => {
            ("/ir_type".to_owned(), encoded(owner, "/ir_type", value)?)
        }
        (ModuleType::Convolver, Param::Convolver(ConvolverParam::Mix(value))) => {
            ("/mix".to_owned(), encoded(owner, "/mix", value)?)
        }
        (ModuleType::Convolver, Param::Convolver(ConvolverParam::PreDelay(value))) => (
            "/pre_delay".to_owned(),
            encoded(owner, "/pre_delay", value)?,
        ),
        (ModuleType::Convolver, Param::Convolver(ConvolverParam::DecayTrim(value))) => {
            ("/decay".to_owned(), encoded(owner, "/decay", value)?)
        }
        (ModuleType::Convolver, Param::Convolver(ConvolverParam::Brightness(value))) => (
            "/brightness".to_owned(),
            encoded(owner, "/brightness", value)?,
        ),
        (ModuleType::Convolver, Param::Convolver(ConvolverParam::DynamicMode(value))) => {
            ("/dynamic".to_owned(), encoded(owner, "/dynamic", value)?)
        }
        (ModuleType::Euclidean, Param::Euclidean(EuclideanParam::Steps(value))) => {
            ("/steps".to_owned(), encoded(owner, "/steps", value)?)
        }
        (ModuleType::Euclidean, Param::Euclidean(EuclideanParam::Pulses(value))) => {
            ("/pulses".to_owned(), encoded(owner, "/pulses", value)?)
        }
        (ModuleType::Euclidean, Param::Euclidean(EuclideanParam::Rotation(value))) => {
            ("/rotation".to_owned(), encoded(owner, "/rotation", value)?)
        }
        (ModuleType::Euclidean, Param::Euclidean(EuclideanParam::Swing(value))) => {
            ("/swing".to_owned(), encoded(owner, "/swing", value)?)
        }
        (ModuleType::Fof, Param::Fof(FofParam::Vowel(value))) => {
            ("/vowel".to_owned(), encoded(owner, "/vowel", value)?)
        }
        (ModuleType::Fof, Param::Fof(FofParam::FormantShift(value))) => (
            "/formant_shift".to_owned(),
            encoded(owner, "/formant_shift", value)?,
        ),
        (ModuleType::Fof, Param::Fof(FofParam::Skirt(value))) => {
            ("/skirt".to_owned(), encoded(owner, "/skirt", value)?)
        }
        (ModuleType::Fof, Param::Fof(FofParam::Bandwidth(value))) => (
            "/bandwidth".to_owned(),
            encoded(owner, "/bandwidth", value)?,
        ),
        (ModuleType::Fof, Param::Fof(FofParam::Breathiness(value))) => (
            "/breathiness".to_owned(),
            encoded(owner, "/breathiness", value)?,
        ),
        (ModuleType::Fof, Param::Fof(FofParam::VibratoRate(value))) => (
            "/vibrato_rate".to_owned(),
            encoded(owner, "/vibrato_rate", value)?,
        ),
        (ModuleType::Fof, Param::Fof(FofParam::VibratoDepth(value))) => (
            "/vibrato_depth".to_owned(),
            encoded(owner, "/vibrato_depth", value)?,
        ),
        (ModuleType::Fof, Param::Fof(FofParam::UnisonVoices(value))) => (
            "/unison_voices".to_owned(),
            encoded(owner, "/unison_voices", value)?,
        ),
        (ModuleType::Fof, Param::Fof(FofParam::UnisonDetune(value))) => (
            "/unison_detune".to_owned(),
            encoded(owner, "/unison_detune", value)?,
        ),
        (ModuleType::Fof, Param::Fof(FofParam::UnisonSpread(value))) => (
            "/unison_spread".to_owned(),
            encoded(owner, "/unison_spread", value)?,
        ),
        (ModuleType::Fof, Param::Fof(FofParam::Level(value))) => {
            ("/level".to_owned(), encoded(owner, "/level", value)?)
        }
        (ModuleType::Fooglers, Param::Fooglers(FooglersParam::Tap1(value))) => {
            let path = "/tap1".to_owned();
            let token = synth_project_v2::native::FooglersFractionToken::try_new(value.as_f32())
                .map_err(|_| NativeParameterError::Value {
                    owner,
                    field: path.clone(),
                })?;
            let encoded = encoded(owner, &path, token)?;
            (path, encoded)
        }
        (ModuleType::Fooglers, Param::Fooglers(FooglersParam::Tap2(value))) => {
            let path = "/tap2".to_owned();
            let token = synth_project_v2::native::FooglersFractionToken::try_new(value.as_f32())
                .map_err(|_| NativeParameterError::Value {
                    owner,
                    field: path.clone(),
                })?;
            let encoded = encoded(owner, &path, token)?;
            (path, encoded)
        }
        (ModuleType::Fooglers, Param::Fooglers(FooglersParam::Feedback(value))) => {
            let token = synth_project_v2::native::FooglersFractionToken::try_new(value.as_f32())
                .map_err(|_| NativeParameterError::Value {
                    owner,
                    field: "/feedback".to_owned(),
                })?;
            ("/feedback".to_owned(), encoded(owner, "/feedback", token)?)
        }
        (ModuleType::Fooglers, Param::Fooglers(FooglersParam::Damping(value))) => {
            ("/damping".to_owned(), encoded(owner, "/damping", value)?)
        }
        (ModuleType::Fooglers, Param::Fooglers(FooglersParam::Level(value))) => {
            ("/level".to_owned(), encoded(owner, "/level", value)?)
        }
        (ModuleType::FractalOsc, Param::FractalOsc(FractalOscParam::Roughness(value))) => (
            "/roughness".to_owned(),
            encoded(owner, "/roughness", value)?,
        ),
        (ModuleType::FractalOsc, Param::FractalOsc(FractalOscParam::FractalSpacing(value))) => {
            ("/spacing".to_owned(), encoded(owner, "/spacing", value)?)
        }
        (ModuleType::FractalOsc, Param::FractalOsc(FractalOscParam::Dispersion(value))) => (
            "/dispersion".to_owned(),
            encoded(owner, "/dispersion", value)?,
        ),
        (ModuleType::FractalOsc, Param::FractalOsc(FractalOscParam::Spread(value))) => {
            ("/spread".to_owned(), encoded(owner, "/spread", value)?)
        }
        (ModuleType::FractalOsc, Param::FractalOsc(FractalOscParam::Level(value))) => {
            ("/level".to_owned(), encoded(owner, "/level", value)?)
        }
        (ModuleType::FractalOsc, Param::FractalOsc(FractalOscParam::GlideTime(value))) => (
            "/glide_time".to_owned(),
            encoded(owner, "/glide_time", value)?,
        ),
        (ModuleType::GranularOsc, Param::GranularOsc(GranularParam::GrainSize(value))) => (
            "/grain_size".to_owned(),
            encoded(owner, "/grain_size", value)?,
        ),
        (ModuleType::GranularOsc, Param::GranularOsc(GranularParam::Density(value))) => {
            ("/density".to_owned(), encoded(owner, "/density", value)?)
        }
        (ModuleType::GranularOsc, Param::GranularOsc(GranularParam::Position(value))) => {
            ("/position".to_owned(), encoded(owner, "/position", value)?)
        }
        (ModuleType::GranularOsc, Param::GranularOsc(GranularParam::PositionSpread(value))) => (
            "/pos_spread".to_owned(),
            encoded(owner, "/pos_spread", value)?,
        ),
        (ModuleType::GranularOsc, Param::GranularOsc(GranularParam::PitchSpread(value))) => (
            "/pitch_spread".to_owned(),
            encoded(owner, "/pitch_spread", value)?,
        ),
        (ModuleType::GranularOsc, Param::GranularOsc(GranularParam::PanSpread(value))) => (
            "/pan_spread".to_owned(),
            encoded(owner, "/pan_spread", value)?,
        ),
        (ModuleType::GranularOsc, Param::GranularOsc(GranularParam::Freeze(value))) => {
            ("/freeze".to_owned(), encoded(owner, "/freeze", value)?)
        }
        (ModuleType::GranularOsc, Param::GranularOsc(GranularParam::Window(value))) => {
            ("/window".to_owned(), encoded(owner, "/window", value)?)
        }
        (ModuleType::GranularOsc, Param::GranularOsc(GranularParam::Source(value))) => {
            ("/source".to_owned(), encoded(owner, "/source", value)?)
        }
        (ModuleType::GranularOsc, Param::GranularOsc(GranularParam::Level(value))) => {
            ("/level".to_owned(), encoded(owner, "/level", value)?)
        }
        (ModuleType::GranularOsc, Param::GranularOsc(GranularParam::GlideTime(value))) => (
            "/glide_time".to_owned(),
            encoded(owner, "/glide_time", value)?,
        ),
        (ModuleType::KeyboardPanner, Param::KeyboardPanner(KeyboardPannerParam::Spread(value))) => {
            ("/spread".to_owned(), encoded(owner, "/spread", value)?)
        }
        (
            ModuleType::KeyboardPanner,
            Param::KeyboardPanner(KeyboardPannerParam::CenterNote(value)),
        ) => ("/center".to_owned(), encoded(owner, "/center", value)?),
        (ModuleType::KeyboardPanner, Param::KeyboardPanner(KeyboardPannerParam::Curve(value))) => {
            ("/curve".to_owned(), encoded(owner, "/curve", value)?)
        }
        (ModuleType::KeyboardPanner, Param::KeyboardPanner(KeyboardPannerParam::Invert(value))) => {
            ("/invert".to_owned(), encoded(owner, "/invert", value)?)
        }
        (ModuleType::KineticModulator, Param::Kinetic(KineticParam::Duration(value))) => {
            let path = "/duration".to_owned();
            let token = synth_project_v2::native::BbdSecondsToken::try_new(value.as_f32())
                .map_err(|_| NativeParameterError::Value {
                    owner,
                    field: path.clone(),
                })?;
            let encoded = encoded(owner, &path, token)?;
            (path, encoded)
        }
        (ModuleType::KineticModulator, Param::Kinetic(KineticParam::CurveType(value))) => {
            ("/curve".to_owned(), encoded(owner, "/curve", value)?)
        }
        (ModuleType::KineticModulator, Param::Kinetic(KineticParam::Overshoot(value))) => (
            "/overshoot".to_owned(),
            encoded(owner, "/overshoot", value)?,
        ),
        (ModuleType::KineticModulator, Param::Kinetic(KineticParam::LoopMode(value))) => (
            "/loop_mode".to_owned(),
            encoded(owner, "/loop_mode", value)?,
        ),
        (ModuleType::KineticModulator, Param::Kinetic(KineticParam::Bipolar(value))) => {
            ("/bipolar".to_owned(), encoded(owner, "/bipolar", value)?)
        }
        (ModuleType::KineticModulator, Param::Kinetic(KineticParam::Retrigger(value))) => (
            "/retrigger".to_owned(),
            encoded(owner, "/retrigger", value)?,
        ),
        (ModuleType::LaSynth, Param::LaSynth(LaSynthParam::AttackType(value))) => (
            "/attack_type".to_owned(),
            encoded(owner, "/attack_type", value)?,
        ),
        (ModuleType::LaSynth, Param::LaSynth(LaSynthParam::AttackTime(value))) => (
            "/attack_time".to_owned(),
            encoded(owner, "/attack_time", value)?,
        ),
        (ModuleType::LaSynth, Param::LaSynth(LaSynthParam::AttackLevel(value))) => (
            "/attack_level".to_owned(),
            encoded(owner, "/attack_level", value)?,
        ),
        (ModuleType::LaSynth, Param::LaSynth(LaSynthParam::CrossfadeTime(value))) => (
            "/x_fade_time".to_owned(),
            encoded(owner, "/x_fade_time", value)?,
        ),
        (ModuleType::LaSynth, Param::LaSynth(LaSynthParam::Brightness(value))) => (
            "/brightness".to_owned(),
            encoded(owner, "/brightness", value)?,
        ),
        (
            ModuleType::MathOscillator,
            Param::MathOscillator(MathOscillatorParam::Algorithm(value)),
        ) => (
            "/algorithm".to_owned(),
            encoded(owner, "/algorithm", value)?,
        ),
        (
            ModuleType::MathOscillator,
            Param::MathOscillator(MathOscillatorParam::Frequency(value)),
        ) => (
            "/frequency".to_owned(),
            encoded(owner, "/frequency", value)?,
        ),
        (ModuleType::MathOscillator, Param::MathOscillator(MathOscillatorParam::ParamA(value))) => {
            ("/param_a".to_owned(), encoded(owner, "/param_a", value)?)
        }
        (ModuleType::MathOscillator, Param::MathOscillator(MathOscillatorParam::ParamB(value))) => {
            ("/param_b".to_owned(), encoded(owner, "/param_b", value)?)
        }
        (ModuleType::MathOscillator, Param::MathOscillator(MathOscillatorParam::ParamC(value))) => {
            ("/param_c".to_owned(), encoded(owner, "/param_c", value)?)
        }
        (ModuleType::MathOscillator, Param::MathOscillator(MathOscillatorParam::Level(value))) => {
            ("/level".to_owned(), encoded(owner, "/level", value)?)
        }
        (
            ModuleType::MathOscillator,
            Param::MathOscillator(MathOscillatorParam::GlideTime(value)),
        ) => (
            "/glide_time".to_owned(),
            encoded(owner, "/glide_time", value)?,
        ),
        (ModuleType::PadSynth, Param::PadSynth(PadSynthParam::Bandwidth(value))) => (
            "/bandwidth".to_owned(),
            encoded(owner, "/bandwidth", value)?,
        ),
        (ModuleType::PadSynth, Param::PadSynth(PadSynthParam::Tilt(value))) => {
            ("/tilt".to_owned(), encoded(owner, "/tilt", value)?)
        }
        (ModuleType::PadSynth, Param::PadSynth(PadSynthParam::Detune(value))) => {
            ("/detune".to_owned(), encoded(owner, "/detune", value)?)
        }
        (ModuleType::PadSynth, Param::PadSynth(PadSynthParam::BaseFreq(value))) => (
            "/base_freq".to_owned(),
            encoded(owner, "/base_freq", value)?,
        ),
        (ModuleType::PadSynth, Param::PadSynth(PadSynthParam::Level(value))) => {
            ("/level".to_owned(), encoded(owner, "/level", value)?)
        }
        (ModuleType::PhaseVocoder, Param::PhaseVocoder(PhaseVocoderParam::PitchShift(value))) => (
            "/pitch_shift".to_owned(),
            encoded(owner, "/pitch_shift", value)?,
        ),
        (ModuleType::PhaseVocoder, Param::PhaseVocoder(PhaseVocoderParam::Freeze(value))) => {
            ("/freeze".to_owned(), encoded(owner, "/freeze", value)?)
        }
        (ModuleType::PhaseVocoder, Param::PhaseVocoder(PhaseVocoderParam::FftSize(value))) => {
            ("/fft_size".to_owned(), encoded(owner, "/fft_size", value)?)
        }
        (ModuleType::PhaseVocoder, Param::PhaseVocoder(PhaseVocoderParam::Mix(value))) => {
            ("/mix".to_owned(), encoded(owner, "/mix", value)?)
        }
        (ModuleType::PitchTracker, Param::PitchTracker(PitchTrackerParam::Sensitivity(value))) => (
            "/sensitivity".to_owned(),
            encoded(owner, "/sensitivity", value)?,
        ),
        (ModuleType::PitchTracker, Param::PitchTracker(PitchTrackerParam::MinFreq(value))) => {
            ("/min_freq".to_owned(), encoded(owner, "/min_freq", value)?)
        }
        (ModuleType::PitchTracker, Param::PitchTracker(PitchTrackerParam::MaxFreq(value))) => {
            ("/max_freq".to_owned(), encoded(owner, "/max_freq", value)?)
        }
        (ModuleType::PitchTracker, Param::PitchTracker(PitchTrackerParam::Smoothing(value))) => (
            "/smoothing".to_owned(),
            encoded(owner, "/smoothing", value)?,
        ),
        (ModuleType::RandomGates, Param::RandomGates(RandomGatesParam::Density(value))) => {
            ("/density".to_owned(), encoded(owner, "/density", value)?)
        }
        (ModuleType::RandomGates, Param::RandomGates(RandomGatesParam::Seed(value))) => {
            ("/seed".to_owned(), encoded(owner, "/seed", value)?)
        }
        (
            ModuleType::RandomGates,
            Param::RandomGates(RandomGatesParam::BurstProbability(value)),
        ) => ("/burst".to_owned(), encoded(owner, "/burst", value)?),
        (ModuleType::RandomGates, Param::RandomGates(RandomGatesParam::GateLength(value))) => {
            ("/gate_len".to_owned(), encoded(owner, "/gate_len", value)?)
        }
        (ModuleType::SidOscillator, Param::SidOscillator(SidOscillatorParam::NoiseSeed(value))) => {
            (
                "/noise_seed".to_owned(),
                encoded(owner, "/noise_seed", value)?,
            )
        }
        (ModuleType::SidOscillator, Param::SidOscillator(SidOscillatorParam::Triangle(value))) => {
            ("/triangle".to_owned(), encoded(owner, "/triangle", value)?)
        }
        (ModuleType::SidOscillator, Param::SidOscillator(SidOscillatorParam::Sawtooth(value))) => {
            ("/sawtooth".to_owned(), encoded(owner, "/sawtooth", value)?)
        }
        (ModuleType::SidOscillator, Param::SidOscillator(SidOscillatorParam::Pulse(value))) => {
            ("/pulse".to_owned(), encoded(owner, "/pulse", value)?)
        }
        (ModuleType::SidOscillator, Param::SidOscillator(SidOscillatorParam::Noise(value))) => {
            ("/noise".to_owned(), encoded(owner, "/noise", value)?)
        }
        (ModuleType::SidOscillator, Param::SidOscillator(SidOscillatorParam::FreqReg(value))) => {
            ("/freq_reg".to_owned(), encoded(owner, "/freq_reg", value)?)
        }
        (
            ModuleType::SidOscillator,
            Param::SidOscillator(SidOscillatorParam::TrackVoicePitch(value)),
        ) => (
            "/track_pitch".to_owned(),
            encoded(owner, "/track_pitch", value)?,
        ),
        (
            ModuleType::SidOscillator,
            Param::SidOscillator(SidOscillatorParam::PulseWidthReg(value)),
        ) => ("/pw_reg".to_owned(), encoded(owner, "/pw_reg", value)?),
        (ModuleType::SidOscillator, Param::SidOscillator(SidOscillatorParam::Test(value))) => {
            ("/test".to_owned(), encoded(owner, "/test", value)?)
        }
        (ModuleType::SidOscillator, Param::SidOscillator(SidOscillatorParam::RingMod(value))) => {
            ("/ring_mod".to_owned(), encoded(owner, "/ring_mod", value)?)
        }
        (ModuleType::SidOscillator, Param::SidOscillator(SidOscillatorParam::HardSync(value))) => (
            "/hard_sync".to_owned(),
            encoded(owner, "/hard_sync", value)?,
        ),
        (ModuleType::SidOscillator, Param::SidOscillator(SidOscillatorParam::Model(value))) => {
            ("/model".to_owned(), encoded(owner, "/model", value)?)
        }
        (ModuleType::SidOscillator, Param::SidOscillator(SidOscillatorParam::Clock(value))) => {
            ("/clock".to_owned(), encoded(owner, "/clock", value)?)
        }
        (ModuleType::SidOscillator, Param::SidOscillator(SidOscillatorParam::Quality(value))) => {
            ("/quality".to_owned(), encoded(owner, "/quality", value)?)
        }
        (ModuleType::SidOscillator, Param::SidOscillator(SidOscillatorParam::DcBlock(value))) => {
            ("/dc_block".to_owned(), encoded(owner, "/dc_block", value)?)
        }
        (ModuleType::SidOscillator, Param::SidOscillator(SidOscillatorParam::Level(value))) => {
            ("/level".to_owned(), encoded(owner, "/level", value)?)
        }
        (ModuleType::SidOscillator, Param::SidOscillator(SidOscillatorParam::GlideTime(value))) => {
            (
                "/glide_time".to_owned(),
                encoded(owner, "/glide_time", value)?,
            )
        }
        (ModuleType::SidOscillator, Param::SidOscillator(SidOscillatorParam::SeqLength(value))) => {
            ("/seq_len".to_owned(), encoded(owner, "/seq_len", value)?)
        }
        (ModuleType::SidOscillator, Param::SidOscillator(SidOscillatorParam::SeqRate(value))) => {
            ("/seq_rate".to_owned(), encoded(owner, "/seq_rate", value)?)
        }
        (ModuleType::SidOscillator, Param::SidOscillator(SidOscillatorParam::SeqLoop(value))) => {
            ("/seq_loop".to_owned(), encoded(owner, "/seq_loop", value)?)
        }
        (
            ModuleType::SidOscillator,
            Param::SidOscillator(SidOscillatorParam::SeqStep(slot, value)),
        ) => {
            let path = format!("/waveform_steps/{slot}");
            let encoded = encoded(owner, &path, value)?;
            (path, encoded)
        }
        (
            ModuleType::SidOscillator,
            Param::SidOscillator(SidOscillatorParam::SeqFreqMask(value)),
        ) => (
            "/seq_freq_mask".to_owned(),
            encoded(owner, "/seq_freq_mask", value)?,
        ),
        (
            ModuleType::SidOscillator,
            Param::SidOscillator(SidOscillatorParam::SeqStepFreq(slot, value)),
        ) => {
            let path = format!("/frequency_steps/{slot}");
            let encoded = encoded(owner, &path, value)?;
            (path, encoded)
        }
        (ModuleType::SpatialPanner, Param::SpatialPanner(SpatialPannerParam::X(value))) => {
            ("/x".to_owned(), encoded(owner, "/x", value)?)
        }
        (ModuleType::SpatialPanner, Param::SpatialPanner(SpatialPannerParam::Y(value))) => {
            ("/y".to_owned(), encoded(owner, "/y", value)?)
        }
        (ModuleType::SpatialPanner, Param::SpatialPanner(SpatialPannerParam::Z(value))) => {
            ("/z".to_owned(), encoded(owner, "/z", value)?)
        }
        (ModuleType::SpatialPanner, Param::SpatialPanner(SpatialPannerParam::Diffusion(value))) => {
            (
                "/diffusion".to_owned(),
                encoded(owner, "/diffusion", value)?,
            )
        }
        (ModuleType::SpatialPanner, Param::SpatialPanner(SpatialPannerParam::ErLevel(value))) => {
            ("/er_level".to_owned(), encoded(owner, "/er_level", value)?)
        }
        (
            ModuleType::SpatialPanner,
            Param::SpatialPanner(SpatialPannerParam::DirectLevel(value)),
        ) => (
            "/direct_level".to_owned(),
            encoded(owner, "/direct_level", value)?,
        ),
        (
            ModuleType::SpatialPanner,
            Param::SpatialPanner(SpatialPannerParam::Absorption(value)),
        ) => (
            "/absorption".to_owned(),
            encoded(owner, "/absorption", value)?,
        ),
        (
            ModuleType::SpatialPanner,
            Param::SpatialPanner(SpatialPannerParam::AirAbsorption(value)),
        ) => (
            "/air_absorption".to_owned(),
            encoded(owner, "/air_absorption", value)?,
        ),
        (ModuleType::SpatialPanner, Param::SpatialPanner(SpatialPannerParam::Distance(value))) => {
            ("/distance".to_owned(), encoded(owner, "/distance", value)?)
        }
        (ModuleType::SpectralBlur, Param::SpectralBlur(SpectralBlurParam::FftSize(value))) => {
            ("/fft_size".to_owned(), encoded(owner, "/fft_size", value)?)
        }
        (ModuleType::SpectralBlur, Param::SpectralBlur(SpectralBlurParam::BlurTime(value))) => (
            "/blur_time".to_owned(),
            encoded(owner, "/blur_time", value)?,
        ),
        (ModuleType::SpectralBlur, Param::SpectralBlur(SpectralBlurParam::BlurFreq(value))) => (
            "/blur_freq".to_owned(),
            encoded(owner, "/blur_freq", value)?,
        ),
        (ModuleType::SpectralBlur, Param::SpectralBlur(SpectralBlurParam::Freeze(value))) => {
            ("/freeze".to_owned(), encoded(owner, "/freeze", value)?)
        }
        (ModuleType::SpectralBlur, Param::SpectralBlur(SpectralBlurParam::Mix(value))) => {
            ("/mix".to_owned(), encoded(owner, "/mix", value)?)
        }
        (
            ModuleType::TuringMachine,
            Param::TuringMachine(TuringMachineParam::MutationRate(value)),
        ) => ("/mutation".to_owned(), encoded(owner, "/mutation", value)?),
        (ModuleType::TuringMachine, Param::TuringMachine(TuringMachineParam::Range(value))) => {
            ("/range".to_owned(), encoded(owner, "/range", value)?)
        }
        (ModuleType::TuringMachine, Param::TuringMachine(TuringMachineParam::Scale(value))) => {
            ("/scale".to_owned(), encoded(owner, "/scale", value)?)
        }
        (ModuleType::TuringMachine, Param::TuringMachine(TuringMachineParam::Length(value))) => {
            ("/length".to_owned(), encoded(owner, "/length", value)?)
        }
        (ModuleType::VectorMixer, Param::VectorMixer(VectorMixerParam::X(value))) => {
            ("/x".to_owned(), encoded(owner, "/x", value)?)
        }
        (ModuleType::VectorMixer, Param::VectorMixer(VectorMixerParam::Y(value))) => {
            ("/y".to_owned(), encoded(owner, "/y", value)?)
        }
        (ModuleType::VocalTract, Param::VocalTract(VocalTractParam::Tongue(value))) => {
            ("/tongue".to_owned(), encoded(owner, "/tongue", value)?)
        }
        (ModuleType::VocalTract, Param::VocalTract(VocalTractParam::Constriction(value))) => (
            "/constriction".to_owned(),
            encoded(owner, "/constriction", value)?,
        ),
        (ModuleType::VocalTract, Param::VocalTract(VocalTractParam::Lips(value))) => {
            ("/lips".to_owned(), encoded(owner, "/lips", value)?)
        }
        (ModuleType::VocalTract, Param::VocalTract(VocalTractParam::Length(value))) => {
            ("/length".to_owned(), encoded(owner, "/length", value)?)
        }
        (ModuleType::VocalTract, Param::VocalTract(VocalTractParam::Nasality(value))) => {
            ("/nasality".to_owned(), encoded(owner, "/nasality", value)?)
        }
        (ModuleType::VocalTract, Param::VocalTract(VocalTractParam::Breathiness(value))) => (
            "/breathiness".to_owned(),
            encoded(owner, "/breathiness", value)?,
        ),
        (ModuleType::VocalTract, Param::VocalTract(VocalTractParam::Level(value))) => {
            ("/level".to_owned(), encoded(owner, "/level", value)?)
        }
        (ModuleType::VoiceSynth, Param::VoiceSynth(VoiceSynthParam::Vowel(value))) => {
            ("/vowel".to_owned(), encoded(owner, "/vowel", value)?)
        }
        (ModuleType::VoiceSynth, Param::VoiceSynth(VoiceSynthParam::FormantShift(value))) => (
            "/formant_shift".to_owned(),
            encoded(owner, "/formant_shift", value)?,
        ),
        (ModuleType::VoiceSynth, Param::VoiceSynth(VoiceSynthParam::Breathiness(value))) => (
            "/breathiness".to_owned(),
            encoded(owner, "/breathiness", value)?,
        ),
        (ModuleType::VoiceSynth, Param::VoiceSynth(VoiceSynthParam::OpenQuotient(value))) => (
            "/open_quotient".to_owned(),
            encoded(owner, "/open_quotient", value)?,
        ),
        (ModuleType::VoiceSynth, Param::VoiceSynth(VoiceSynthParam::Tilt(value))) => {
            ("/tilt".to_owned(), encoded(owner, "/tilt", value)?)
        }
        (ModuleType::VoiceSynth, Param::VoiceSynth(VoiceSynthParam::VibratoRate(value))) => (
            "/vibrato_rate".to_owned(),
            encoded(owner, "/vibrato_rate", value)?,
        ),
        (ModuleType::VoiceSynth, Param::VoiceSynth(VoiceSynthParam::VibratoDepth(value))) => (
            "/vibrato_depth".to_owned(),
            encoded(owner, "/vibrato_depth", value)?,
        ),
        (ModuleType::VoiceSynth, Param::VoiceSynth(VoiceSynthParam::UnisonVoices(value))) => (
            "/unison_voices".to_owned(),
            encoded(owner, "/unison_voices", value)?,
        ),
        (ModuleType::VoiceSynth, Param::VoiceSynth(VoiceSynthParam::UnisonDetune(value))) => (
            "/unison_detune".to_owned(),
            encoded(owner, "/unison_detune", value)?,
        ),
        (ModuleType::VoiceSynth, Param::VoiceSynth(VoiceSynthParam::UnisonSpread(value))) => (
            "/unison_spread".to_owned(),
            encoded(owner, "/unison_spread", value)?,
        ),
        (ModuleType::VoiceSynth, Param::VoiceSynth(VoiceSynthParam::Level(value))) => {
            ("/level".to_owned(), encoded(owner, "/level", value)?)
        }
        (ModuleType::MidSide, Param::MidSide(MidSideParam::Width(value))) => {
            ("/width".to_owned(), encoded(owner, "/width", value)?)
        }
        (ModuleType::MidSide, Param::MidSide(MidSideParam::MidGain(value))) => {
            ("/mid_gain".to_owned(), encoded(owner, "/mid_gain", value)?)
        }
        (ModuleType::MidSide, Param::MidSide(MidSideParam::SideGain(value))) => (
            "/side_gain".to_owned(),
            encoded(owner, "/side_gain", value)?,
        ),
        (ModuleType::MidSide, Param::MidSide(MidSideParam::Rotation(value))) => {
            ("/rotation".to_owned(), encoded(owner, "/rotation", value)?)
        }
        (ModuleType::MidSide, Param::MidSide(MidSideParam::Mix(value))) => {
            ("/mix".to_owned(), encoded(owner, "/mix", value)?)
        }
        (ModuleType::TiltEq, Param::TiltEq(TiltEqParam::Tilt(value))) => {
            ("/tilt".to_owned(), encoded(owner, "/tilt", value)?)
        }
        (ModuleType::TiltEq, Param::TiltEq(TiltEqParam::CenterFreq(value))) => (
            "/center_freq".to_owned(),
            encoded(owner, "/center_freq", value)?,
        ),
        (ModuleType::TiltEq, Param::TiltEq(TiltEqParam::Mix(value))) => {
            ("/mix".to_owned(), encoded(owner, "/mix", value)?)
        }
        (ModuleType::Distortion, Param::Distortion(DistortionParam::Mode(value))) => {
            ("/mode".to_owned(), encoded(owner, "/mode", value)?)
        }
        (ModuleType::Distortion, Param::Distortion(DistortionParam::Drive(value))) => {
            ("/drive".to_owned(), encoded(owner, "/drive", value)?)
        }
        (ModuleType::Distortion, Param::Distortion(DistortionParam::Tone(value))) => {
            ("/tone".to_owned(), encoded(owner, "/tone", value)?)
        }
        (ModuleType::Distortion, Param::Distortion(DistortionParam::Mix(value))) => {
            ("/mix".to_owned(), encoded(owner, "/mix", value)?)
        }
        (ModuleType::Distortion, Param::Distortion(DistortionParam::BitDepth(value))) => (
            "/bit_depth".to_owned(),
            encoded(owner, "/bit_depth", value)?,
        ),
        (ModuleType::Eq, Param::Eq(EqParam::LowFreq(value))) => (
            "/low_frequency".to_owned(),
            encoded(owner, "/low_frequency", value)?,
        ),
        (ModuleType::Eq, Param::Eq(EqParam::LowGain(value))) => {
            ("/low_gain".to_owned(), encoded(owner, "/low_gain", value)?)
        }
        (ModuleType::Eq, Param::Eq(EqParam::MidFreq(value))) => (
            "/mid_frequency".to_owned(),
            encoded(owner, "/mid_frequency", value)?,
        ),
        (ModuleType::Eq, Param::Eq(EqParam::MidGain(value))) => {
            ("/mid_gain".to_owned(), encoded(owner, "/mid_gain", value)?)
        }
        (ModuleType::Eq, Param::Eq(EqParam::MidQ(value))) => {
            ("/mid_q".to_owned(), encoded(owner, "/mid_q", value)?)
        }
        (ModuleType::Eq, Param::Eq(EqParam::HighFreq(value))) => (
            "/high_frequency".to_owned(),
            encoded(owner, "/high_frequency", value)?,
        ),
        (ModuleType::Eq, Param::Eq(EqParam::HighGain(value))) => (
            "/high_gain".to_owned(),
            encoded(owner, "/high_gain", value)?,
        ),
        (ModuleType::Eq, Param::Eq(EqParam::Mix(value))) => {
            ("/mix".to_owned(), encoded(owner, "/mix", value)?)
        }
        (ModuleType::Limiter, Param::Limiter(LimiterParam::Ceiling(value))) => {
            ("/ceiling".to_owned(), encoded(owner, "/ceiling", value)?)
        }
        (ModuleType::Limiter, Param::Limiter(LimiterParam::LookAhead(value))) => (
            "/look_ahead".to_owned(),
            encoded(owner, "/look_ahead", value)?,
        ),
        (ModuleType::Limiter, Param::Limiter(LimiterParam::Release(value))) => {
            ("/release".to_owned(), encoded(owner, "/release", value)?)
        }
        (ModuleType::Limiter, Param::Limiter(LimiterParam::Mix(value))) => {
            ("/mix".to_owned(), encoded(owner, "/mix", value)?)
        }
        (ModuleType::Reverb, Param::Reverb(ReverbParam::RoomSize(value))) => (
            "/room_size".to_owned(),
            encoded(owner, "/room_size", value)?,
        ),
        (ModuleType::Reverb, Param::Reverb(ReverbParam::PreDelay(value))) => (
            "/pre_delay".to_owned(),
            encoded(owner, "/pre_delay", value)?,
        ),
        (ModuleType::Reverb, Param::Reverb(ReverbParam::Damping(value))) => {
            ("/damping".to_owned(), encoded(owner, "/damping", value)?)
        }
        (ModuleType::Reverb, Param::Reverb(ReverbParam::Width(value))) => {
            ("/width".to_owned(), encoded(owner, "/width", value)?)
        }
        (ModuleType::Reverb, Param::Reverb(ReverbParam::Mix(value))) => {
            ("/mix".to_owned(), encoded(owner, "/mix", value)?)
        }
        (ModuleType::Reverb, Param::Reverb(ReverbParam::Decay(value))) => {
            ("/decay".to_owned(), encoded(owner, "/decay", value)?)
        }
        (ModuleType::Reverb, Param::Reverb(ReverbParam::Diffusion(value))) => (
            "/diffusion".to_owned(),
            encoded(owner, "/diffusion", value)?,
        ),
        (ModuleType::Reverb, Param::Reverb(ReverbParam::LowCut(value))) => {
            ("/low_cut".to_owned(), encoded(owner, "/low_cut", value)?)
        }
        (ModuleType::Mixer, Param::Mixer(MixerParam::Master(value))) => {
            ("/master".to_owned(), encoded(owner, "/master", value)?)
        }
        (ModuleType::Mixer, Param::Mixer(MixerParam::Mute(value))) => {
            ("/mute".to_owned(), encoded(owner, "/mute", value)?)
        }
        (ModuleType::Mixer, Param::Mixer(MixerParam::Limit(value))) => (
            "/limiter_enabled".to_owned(),
            encoded(owner, "/limiter_enabled", value)?,
        ),
        (ModuleType::Mixer, Param::Mixer(MixerParam::Input1(value))) => (
            "/input_levels/0".to_owned(),
            encoded(owner, "/input_levels/0", value)?,
        ),
        (ModuleType::Mixer, Param::Mixer(MixerParam::Input2(value))) => (
            "/input_levels/1".to_owned(),
            encoded(owner, "/input_levels/1", value)?,
        ),
        (ModuleType::Mixer, Param::Mixer(MixerParam::Input3(value))) => (
            "/input_levels/2".to_owned(),
            encoded(owner, "/input_levels/2", value)?,
        ),
        (ModuleType::Mixer, Param::Mixer(MixerParam::Input4(value))) => (
            "/input_levels/3".to_owned(),
            encoded(owner, "/input_levels/3", value)?,
        ),
        (ModuleType::Mixer, Param::Mixer(MixerParam::Input5(value))) => (
            "/input_levels/4".to_owned(),
            encoded(owner, "/input_levels/4", value)?,
        ),
        (ModuleType::Mixer, Param::Mixer(MixerParam::Input6(value))) => (
            "/input_levels/5".to_owned(),
            encoded(owner, "/input_levels/5", value)?,
        ),
        (ModuleType::Mixer, Param::Mixer(MixerParam::Input7(value))) => (
            "/input_levels/6".to_owned(),
            encoded(owner, "/input_levels/6", value)?,
        ),
        (ModuleType::Mixer, Param::Mixer(MixerParam::Input8(value))) => (
            "/input_levels/7".to_owned(),
            encoded(owner, "/input_levels/7", value)?,
        ),
        (ModuleType::Mseg, Param::Mseg(MsegParam::SegmentCount(value))) => (
            "/active_count".to_owned(),
            encoded(owner, "/active_count", value)?,
        ),
        (ModuleType::Mseg, Param::Mseg(MsegParam::SustainSegment(value))) => (
            "/sustain_segment".to_owned(),
            encoded(owner, "/sustain_segment", value)?,
        ),
        (ModuleType::Mseg, Param::Mseg(MsegParam::LoopStart(value))) => (
            "/loop_start".to_owned(),
            encoded(owner, "/loop_start", value)?,
        ),
        (ModuleType::Mseg, Param::Mseg(MsegParam::LoopEnd(value))) => {
            ("/loop_end".to_owned(), encoded(owner, "/loop_end", value)?)
        }
        (ModuleType::Mseg, Param::Mseg(MsegParam::LoopEnabled(value))) => (
            "/loop_enabled".to_owned(),
            encoded(owner, "/loop_enabled", value)?,
        ),
        (ModuleType::Mseg, Param::Mseg(MsegParam::TimeScale(value))) => (
            "/time_scale".to_owned(),
            encoded(owner, "/time_scale", value)?,
        ),
        (ModuleType::StereoOutput, Param::Mixer(MixerParam::Master(value))) => {
            ("/level".to_owned(), encoded(owner, "/level", value)?)
        }
        (ModuleType::StereoOutput, Param::Mixer(MixerParam::Mute(value))) => {
            ("/mute".to_owned(), encoded(owner, "/mute", value)?)
        }
        (ModuleType::StereoOutput, Param::Mixer(MixerParam::Limit(value))) => (
            "/limiter_enabled".to_owned(),
            encoded(owner, "/limiter_enabled", value)?,
        ),
        (ModuleType::StereoOutput, Param::Mixer(MixerParam::Dither(value))) => {
            ("/dither".to_owned(), encoded(owner, "/dither", value)?)
        }
        (ModuleType::StereoOutput, Param::Amplifier(AmplifierParam::Pan(value))) => {
            ("/pan".to_owned(), encoded(owner, "/pan", value)?)
        }
        (ModuleType::Mseg, Param::Mseg(MsegParam::SegmentTime(slot, value))) => {
            let slot = synth_project_v2::native::MsegSegmentSlot::try_from(slot).map_err(|_| {
                NativeParameterError::Value {
                    owner,
                    field: format!("/segments/{slot}/time"),
                }
            })?;
            let path = format!("/segments/{}/time", slot.as_u8());
            let value = encoded(owner, &path, value)?;
            (path, value)
        }
        (ModuleType::Mseg, Param::Mseg(MsegParam::SegmentLevel(slot, value))) => {
            let slot = synth_project_v2::native::MsegSegmentSlot::try_from(slot).map_err(|_| {
                NativeParameterError::Value {
                    owner,
                    field: format!("/segments/{slot}/level"),
                }
            })?;
            let path = format!("/segments/{}/level", slot.as_u8());
            let value = encoded(owner, &path, value)?;
            (path, value)
        }
        (ModuleType::Mseg, Param::Mseg(MsegParam::SegmentCurve(slot, value))) => {
            let slot = synth_project_v2::native::MsegSegmentSlot::try_from(slot).map_err(|_| {
                NativeParameterError::Value {
                    owner,
                    field: format!("/segments/{slot}/curve"),
                }
            })?;
            let path = format!("/segments/{}/curve", slot.as_u8());
            let value = encoded(owner, &path, value)?;
            (path, value)
        }
        _ => {
            return Err(NativeParameterError::Parameter {
                owner,
                module,
                parameter,
            });
        }
    })
}
