//! Explicit, deliberately bounded saved native DSP subset; no value clamping.
use super::*;
use synth_core::params::{AntiAliasMode, FilterMode, FilterModel, FmMode, Waveform};
use synth_engine_v2::{
    output::OutputLimiting,
    quantities::{CutoffFrequency, Frequency, Resonance},
};

pub(super) fn kind(node: &synth_project_v2::graph::GraphNode) -> Result<Option<IrNodeKind>> {
    Ok(Some(match &node.definition {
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
