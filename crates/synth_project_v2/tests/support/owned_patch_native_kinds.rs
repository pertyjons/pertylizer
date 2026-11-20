//! Explicit, deliberately bounded saved native DSP subset; no value clamping.
use super::*;
use synth_core::params::{AntiAliasMode, FilterMode, FilterModel, FmMode, Waveform};
use synth_engine_v2::{
    output::OutputLimiting,
    quantities::{CutoffFrequency, Frequency, Resonance},
};

pub(super) fn kind(node: &synth_project_v2::graph::GraphNode) -> Result<Option<IrNodeKind>> {
    Ok(Some(match &node.definition {
        NodeDefinition::BodyResonance(value) => IrNodeKind::BodyResonance {
            settings: synth_engine_v2::voice::BodyResonanceSettings {
                freq: value.freq.as_hertz(),
                resonance: value.resonance.as_normalized(),
                size: value.size.as_normalized(),
                bright: value.bright.as_normalized(),
                mix: value.mix.as_normalized(),
            },
        },
        NodeDefinition::LadderFilter(value) => IrNodeKind::LadderFilter {
            settings: synth_engine_v2::voice::LadderFilterSettings {
                cutoff: value.cutoff.as_hertz(),
                resonance: value.resonance.as_normalized(),
                drive: value.drive.as_gain(),
            },
        },
        NodeDefinition::FormantFilter(value) => IrNodeKind::FormantFilter {
            settings: synth_engine_v2::voice::FormantFilterSettings {
                vowel: value.vowel.as_normalized(),
                cutoff: value.cutoff.as_hertz(),
                resonance: value.resonance.as_normalized(),
                mix: value.mix.as_normalized(),
            },
        },
        NodeDefinition::DriftGenerator(value) => IrNodeKind::DriftGenerator {
            settings: synth_engine_v2::voice::DriftGeneratorSettings {
                seed: synth_engine_v2::voice::VoiceNoiseSeed::from_identity(node.id.as_u64()),
                rate: value.rate.as_hertz(),
                depth: value.depth.as_normalized(),
                smoothness: value.smoothness.as_normalized(),
            },
        },
        NodeDefinition::SubOscillator(value) => {
            if value.glide_time.as_seconds().as_f32() != 0.0 {
                return Err(unsupported(node.id, "glide_time"));
            }
            IrNodeKind::SubOscillator {
                settings: synth_engine_v2::voice::SubOscillatorSettings {
                    waveform: value.waveform,
                    octave: value.octave,
                    level: value.level.as_gain(),
                    glide_time: value.glide_time.as_seconds(),
                },
            }
        }
        NodeDefinition::AdditiveOsc(value) => {
            if value.glide_time.as_seconds().as_f32() != 0.0 {
                return Err(unsupported(node.id, "glide_time"));
            }
            IrNodeKind::AdditiveOsc {
                settings: synth_engine_v2::voice::AdditiveOscSettings {
                    tilt: value.tilt.as_normalized(),
                    odd_even: value.odd_even.as_normalized(),
                    brightness: value.brightness.as_normalized(),
                    stretch: value.stretch.as_normalized(),
                    randomize: value.randomize.as_normalized(),
                    level: value.level.as_normalized(),
                    glide_time: value.glide_time.as_seconds(),
                },
            }
        }
        NodeDefinition::AmFormant(value) => IrNodeKind::AmFormant {
            settings: synth_engine_v2::voice::AmFormantSettings {
                vowel: value.vowel.as_normalized(),
                carrier_ratio: value.carrier_ratio.as_normalized(),
                depth: value.depth.as_normalized(),
                level: value.level.as_normalized(),
            },
        },
        NodeDefinition::RingMod(value) => IrNodeKind::RingMod {
            settings: synth_engine_v2::voice::RingModSettings {
                carrier_freq: value.carrier_freq.as_hertz(),
                carrier_wave: value.carrier_wave,
                mix: value.mix.as_normalized(),
                freq_ratio: value.freq_ratio.as_normalized(),
                key_track: value.key_track.as_normalized(),
            },
        },
        NodeDefinition::MechanicalNoise(value) => IrNodeKind::MechanicalNoise {
            settings: synth_engine_v2::voice::MechanicalNoiseSettings {
                seed: synth_engine_v2::voice::VoiceNoiseSeed::from_identity(node.id.as_u64()),
                noise_type: value.noise_type,
                duration: value.duration.as_milliseconds(),
                cutoff: value.cutoff.as_hertz(),
                vel_sens: value.vel_sens.as_normalized(),
                level: value.level.as_gain(),
            },
        },
        NodeDefinition::EnvelopeFollower(value) => IrNodeKind::EnvelopeFollower {
            settings: synth_engine_v2::voice::EnvelopeFollowerSettings {
                attack: value.attack.as_milliseconds(),
                release: value.release.as_milliseconds(),
                sensitivity: value.sensitivity.as_normalized(),
            },
        },
        NodeDefinition::Oscillator(osc) => {
            for (field, actual, expected) in [
                ("frequency", osc.frequency.as_hertz().as_f32(), 440.0),
                ("detune", osc.detune.as_cents().as_f32(), 0.0),
                ("octave", osc.octave.as_semitones().as_f32(), 0.0),
                ("pulse_width", osc.pulse_width.as_normalized().as_f32(), 0.5),
                ("phase", osc.phase.as_normalized().as_f32(), 0.0),
                ("fm_amount", osc.fm_amount.as_bipolar().as_f32(), 1.0),
                ("unison_detune", osc.unison_detune.as_cents().as_f32(), 10.0),
                (
                    "unison_spread",
                    osc.unison_spread.as_normalized().as_f32(),
                    0.5,
                ),
                (
                    "unison_phase_random",
                    osc.unison_phase_random.as_normalized().as_f32(),
                    0.0,
                ),
                (
                    "cross_mod_amount",
                    osc.cross_mod_amount.as_normalized().as_f32(),
                    0.0,
                ),
                ("glide_time", osc.glide_time.as_seconds().as_f32(), 0.0),
            ] {
                if actual != expected {
                    return Err(unsupported(node.id, field));
                }
            }
            if osc.unison_voices.as_u32() != 1 {
                return Err(unsupported(node.id, "unison_voices"));
            }
            if osc.fm_mode != FmMode::Exponential {
                return Err(unsupported(node.id, "fm_mode"));
            }
            if osc.anti_alias != AntiAliasMode::PolyBlep {
                return Err(unsupported(node.id, "anti_alias"));
            }
            let frequency = checked(Frequency::new(osc.frequency.as_hertz().as_f32()))?;
            let amplitude = amplitude(osc.level.as_gain().as_f32())?;
            match osc.waveform {
                Waveform::Sine => IrNodeKind::Sine {
                    frequency,
                    amplitude,
                },
                Waveform::Sawtooth => IrNodeKind::Saw {
                    frequency,
                    amplitude,
                },
                _ => return Err(unsupported(node.id, "waveform")),
            }
        }
        NodeDefinition::Filter(filter) => {
            if filter.mode != FilterMode::Lowpass {
                return Err(unsupported(node.id, "mode"));
            }
            if filter.model != FilterModel::Standard {
                return Err(unsupported(node.id, "model"));
            }
            for (field, actual, expected) in [
                (
                    "key_tracking",
                    filter.key_tracking.as_normalized().as_f32(),
                    0.0,
                ),
                ("drive", filter.drive.as_gain().as_f32(), 1.0),
                (
                    "envelope_amount",
                    filter.envelope_amount.as_bipolar().as_f32(),
                    0.25,
                ),
                ("cutoff_mod", filter.cutoff_mod.as_bipolar().as_f32(), 1.0),
                ("morph", filter.morph.as_normalized().as_f32(), 0.0),
            ] {
                if actual != expected {
                    return Err(unsupported(node.id, field));
                }
            }
            let r = filter.resonance.as_normalized().as_f32();
            if r > 0.99 {
                return Err(unsupported(node.id, "resonance"));
            }
            IrNodeKind::Filter {
                cutoff: checked(CutoffFrequency::new(filter.cutoff.as_hertz().as_f32()))?,
                resonance: checked(Resonance::new(1.0 / (2.0 - 2.0 * r)))?,
            }
        }
        NodeDefinition::Lfo(lfo) => {
            use synth_engine_v2::ir::{LfoPolarity, LfoWaveform};
            if lfo.tempo_sync {
                return Err(unsupported(node.id, "tempo_sync"));
            }
            if lfo.retrigger {
                return Err(unsupported(node.id, "retrigger"));
            }
            if lfo.sync_division.as_beat_division().as_f32() != 1.0 {
                return Err(unsupported(node.id, "sync_division"));
            }
            if lfo.rate.as_hertz().as_f32() == 0.0 {
                return Err(unsupported(node.id, "rate"));
            }
            let waveform = match lfo.waveform {
                synth_core::LfoWaveform::Sine => LfoWaveform::Sine,
                synth_core::LfoWaveform::Triangle => LfoWaveform::Triangle,
                synth_core::LfoWaveform::Sawtooth => LfoWaveform::Sawtooth,
                synth_core::LfoWaveform::Square => LfoWaveform::Square,
                _ => return Err(unsupported(node.id, "waveform")),
            };
            IrNodeKind::Lfo {
                waveform,
                rate: checked(Frequency::new(lfo.rate.as_hertz().as_f32()))?,
                depth: unit(lfo.depth.as_normalized().as_f32())?,
                phase_offset: checked(synth_engine_v2::quantities::PhaseOffset::new(
                    lfo.phase.as_f32(),
                ))?,
                polarity: LfoPolarity::Bipolar,
            }
        }
        NodeDefinition::StereoOutput(output) => {
            if output.dither {
                return Err(unsupported(node.id, "dither"));
            }
            IrNodeKind::VoiceOutput {
                master: unit(output.level.as_gain().as_f32())?,
                pan: pan(output.pan.as_f32())?,
                muted: output.mute,
                limiting: if output.limiter_enabled {
                    OutputLimiting::SoftKnee
                } else {
                    OutputLimiting::HardClamp
                },
            }
        }
        _ => return Err(unsupported(node.id, "node kind")),
    }))
}
