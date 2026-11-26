//! Native wire identities for choices, including representative settings of
//! normalized selectors. Other authored normalized values remain valid.
use super::ParameterDomain;
use serde::Serialize;
use serde_json::Value;
use synth_core::{params::*, types::Polarity};

type Choices = Vec<(Value, String)>;

fn encoded<T: Serialize + std::fmt::Debug>(items: &[T]) -> Result<Choices, serde_json::Error> {
    items
        .iter()
        .map(|item| Ok((serde_json::to_value(item)?, format!("{item:?}"))))
        .collect()
}

impl ParameterDomain {
    pub fn choices(&self) -> Result<Vec<(Value, String)>, serde_json::Error> {
        macro_rules! enums {
            ($($ty:ident),+) => {
                match self.authored_type {
                    $(stringify!($ty) => encoded(&$ty::ALL),)+
                    "PlayDirection" => encoded(&[PlayDirection::Forward, PlayDirection::Reverse, PlayDirection::PingPong]),
                    "SamplerPlayMode" => encoded(&[SamplerPlayMode::OneShot, SamplerPlayMode::Sustain, SamplerPlayMode::Loop]),
                    "Polarity" => encoded(&[Polarity::Normal, Polarity::Inverted]),
                    "TuringLength" => encoded(&[8_u8, 16]),
                    "bool" => encoded(&[false, true]),
                    _ => self.normalized_choices(),
                }
            };
        }
        enums!(
            AntiAliasMode,
            ChaoticSystem,
            DelayMode,
            DistortionMode,
            EasingCurve,
            FftSizeOption,
            FilterMode,
            FilterModel,
            FmMode,
            GrainSource,
            GrainWindow,
            ImpulseResponse,
            KineticLoopMode,
            LfoWaveform,
            MathAlgo,
            MechanicalNoiseType,
            ModMatrixGridSize,
            NoiseType,
            ReverseGateMode,
            ReverseGateTrigger,
            SidClock,
            SidModel,
            SidQuality,
            SubOscOctave,
            SubOscWaveform,
            TuringScale,
            Waveform,
            WaveshaperCurve,
            WavetableSelect
        )
    }

    fn normalized_choices(&self) -> Result<Choices, serde_json::Error> {
        let choices: Vec<(f32, String)> = match (self.variant, self.path) {
            ("frequency_shifter", "/mode") => vec![
                (0.0, "Up".into()),
                (0.5, "Down".into()),
                (1.0, "Stereo".into()),
            ],
            ("la_synth", "/attack_type") => vec![
                (0.0, "Click".into()),
                (0.33, "Noise burst".into()),
                (0.66, "Pluck".into()),
                (1.0, "Hammer".into()),
            ],
            ("fof" | "voice_synth", "/unison_voices") => (1_u8..=16)
                .map(|n| (f32::from(n - 1) / 15.0, n.to_string()))
                .collect(),
            // Interior points avoid binary32 rounding below a truncation threshold.
            ("vocoder", "/order") => (4_u8..=32)
                .map(|n| {
                    let value = match n {
                        4 => 0.0,
                        32 => 1.0,
                        _ => (f32::from(n - 4) + 0.5) / 28.0,
                    };
                    (value, n.to_string())
                })
                .collect(),
            _ => Vec::new(),
        };
        choices
            .into_iter()
            .map(|(value, label)| {
                Ok((
                    serde_json::from_str(&serde_json::to_string(&value)?)?,
                    label,
                ))
            })
            .collect()
    }
}
