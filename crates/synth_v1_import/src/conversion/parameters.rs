//! Off-thread effective V1 parameter state for the frozen reference-free catalogue.
//!
//! This models stored getter values, not DSP execution or native field policy.
use super::catalogue::Module;
use synth_core::{ModuleParam, params::*};

#[derive(Debug, thiserror::Error)]
pub enum ParameterError {
    #[error("parameter does not belong to the frozen module state")]
    Unknown,
    #[error("effective parameter remains nonfinite after the V1 setter law")]
    Nonfinite,
}
/// Disposition of a typed V1 request on a reference-free module.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ParameterDisposition {
    Applied,
    IgnoredForeignSampleIdentity,
}
/// One stored identity affected by an assignment, including unchanged targets.
#[derive(Debug)]
#[must_use]
pub struct ParameterChange {
    before: Param,
    after: Param,
}
impl ParameterChange {
    #[must_use]
    pub const fn before(&self) -> &Param {
        &self.before
    }
    #[must_use]
    pub const fn after(&self) -> &Param {
        &self.after
    }
}
/// Request, getter outcome and every affected stored field for reporting.
#[derive(Debug)]
#[must_use]
pub struct AppliedParameter {
    requested: Param,
    effective: Option<Param>,
    disposition: ParameterDisposition,
    changes: Vec<ParameterChange>,
}
impl AppliedParameter {
    #[must_use]
    pub const fn requested(&self) -> &Param {
        &self.requested
    }
    #[must_use]
    pub const fn effective(&self) -> Option<&Param> {
        self.effective.as_ref()
    }
    #[must_use]
    pub const fn disposition(&self) -> ParameterDisposition {
        self.disposition
    }
    #[must_use]
    pub fn changes(&self) -> &[ParameterChange] {
        &self.changes
    }
    #[must_use]
    pub fn setter_changed_value(&self) -> bool {
        self.effective.as_ref().is_some_and(|value| {
            !self.requested.same_kind(value)
                || self.requested.as_f32().to_bits() != value.as_f32().to_bits()
        })
    }
}
/// A constructor-seeded, owned effective snapshot. No V1 module is instantiated.
#[derive(Debug)]
#[must_use]
pub struct ModuleValues {
    kind: ModuleType,
    values: Vec<Param>,
}
impl ModuleValues {
    pub fn new(module: Module<'_>) -> Self {
        Self {
            kind: module.kind(),
            values: module.constructor().to_vec(),
        }
    }
    #[must_use]
    pub fn values(&self) -> &[Param] {
        &self.values
    }
    /// Apply one recognized assignment atomically, including Delay's link-both alias.
    pub fn apply(&mut self, parameter: Param) -> Result<AppliedParameter, ParameterError> {
        if matches!(parameter, Param::Sampler(SamplerParam::SampleSelect(_))) {
            if self.kind == ModuleType::Sampler {
                let value = self
                    .values
                    .iter_mut()
                    .find(|value| value.same_kind(&parameter))
                    .ok_or(ParameterError::Unknown)?;
                let before = *value;
                *value = parameter;
                return Ok(AppliedParameter {
                    requested: parameter,
                    // The V1 scalar getter explicitly returns None for IDs.
                    effective: None,
                    disposition: ParameterDisposition::Applied,
                    changes: vec![ParameterChange {
                        before,
                        after: parameter,
                    }],
                });
            }
            return Ok(AppliedParameter {
                requested: parameter,
                effective: None,
                disposition: ParameterDisposition::IgnoredForeignSampleIdentity,
                changes: Vec::new(),
            });
        }
        if let (ModuleType::Delay, Param::Delay(DelayParam::Time(time))) = (self.kind, &parameter) {
            let time = synth_core::Seconds::new(time.as_f32().clamp(0.001, 2.0));
            if !time.as_f32().is_finite() {
                return Err(ParameterError::Nonfinite);
            }
            // Both targets are checked before either is changed.
            let left = self
                .values
                .iter()
                .position(|p| matches!(p, Param::Delay(DelayParam::TimeLeft(_))))
                .ok_or(ParameterError::Unknown)?;
            let right = self
                .values
                .iter()
                .position(|p| matches!(p, Param::Delay(DelayParam::TimeRight(_))))
                .ok_or(ParameterError::Unknown)?;
            let changes = vec![
                ParameterChange {
                    before: self.values[left],
                    after: Param::Delay(DelayParam::TimeLeft(time)),
                },
                ParameterChange {
                    before: self.values[right],
                    after: Param::Delay(DelayParam::TimeRight(time)),
                },
            ];
            self.values[left] = changes[0].after;
            self.values[right] = changes[1].after;
            return Ok(AppliedParameter {
                requested: parameter,
                effective: Some(Param::Delay(DelayParam::Time(time))),
                disposition: ParameterDisposition::Applied,
                changes,
            });
        }
        let mut effective = normalize(self.kind, parameter);
        let index = self
            .values
            .iter()
            .position(|value| value.same_kind(&effective))
            .ok_or(ParameterError::Unknown)?;
        if let (
            Param::Convolver(ConvolverParam::DecayTrim(old)),
            Param::Convolver(ConvolverParam::DecayTrim(new)),
        ) = (self.values[index], effective)
            && (new.as_f32() - old.as_f32()).abs() <= 0.01
        {
            effective = self.values[index];
        }
        if !effective.as_f32().is_finite() {
            return Err(ParameterError::Nonfinite);
        }
        let changes = vec![ParameterChange {
            before: self.values[index],
            after: effective,
        }];
        self.values[index] = effective;
        Ok(AppliedParameter {
            requested: parameter,
            effective: Some(effective),
            disposition: ParameterDisposition::Applied,
            changes,
        })
    }
}
// These are inspected setter/getter laws. Descriptor ranges are not consulted.
fn normalize(kind: ModuleType, parameter: Param) -> Param {
    use synth_core::{Cents, Gain, Hertz, Milliseconds, NormalizedValue, Octaves, Seconds};
    match parameter {
        Param::Phaser(PhaserParam::Rate(value)) => Param::Phaser(PhaserParam::Rate(
            synth_core::Hertz::new(value.as_f32().clamp(0.05, 5.0)),
        )),
        Param::Phaser(PhaserParam::Feedback(value)) => Param::Phaser(PhaserParam::Feedback(
            synth_core::BipolarValue::new(value.as_f32().clamp(-0.95, 0.95)),
        )),
        Param::Phaser(PhaserParam::CenterFreq(value)) => Param::Phaser(PhaserParam::CenterFreq(
            synth_core::Hertz::new(value.as_f32().clamp(100.0, 4000.0)),
        )),
        Param::Univibe(UnivibeParam::Rate(value)) => Param::Univibe(UnivibeParam::Rate(
            synth_core::Hertz::new(value.as_f32().clamp(0.1, 10.0)),
        )),
        Param::Univibe(UnivibeParam::Feedback(value)) => Param::Univibe(UnivibeParam::Feedback(
            synth_core::NormalizedValue::new(value.as_f32().clamp(0.0, 0.95)),
        )),
        Param::Flanger(FlangerParam::Rate(value)) => Param::Flanger(FlangerParam::Rate(
            synth_core::Hertz::new(value.as_f32().clamp(0.05, 5.0)),
        )),
        Param::Flanger(FlangerParam::Feedback(value)) => Param::Flanger(FlangerParam::Feedback(
            synth_core::BipolarValue::new(value.as_f32().clamp(-0.95, 0.95)),
        )),
        Param::Flanger(FlangerParam::Delay(value)) => Param::Flanger(FlangerParam::Delay(
            synth_core::Milliseconds::new(value.as_f32().clamp(0.1, 10.0)),
        )),
        Param::EnsembleChorus(EnsembleChorusParam::Rate(value)) => Param::EnsembleChorus(
            EnsembleChorusParam::Rate(synth_core::Hertz::new(value.as_f32().clamp(0.2, 1.5))),
        ),
        Param::EnsembleChorus(EnsembleChorusParam::Depth(value)) => {
            Param::EnsembleChorus(EnsembleChorusParam::Depth(synth_core::Milliseconds::new(
                value.as_f32().clamp(0.2, 2.5),
            )))
        }
        Param::EnsembleChorus(EnsembleChorusParam::BaseDelay(value)) => {
            Param::EnsembleChorus(EnsembleChorusParam::BaseDelay(
                synth_core::Milliseconds::new(value.as_f32().clamp(5.0, 20.0)),
            ))
        }
        Param::EnsembleChorus(EnsembleChorusParam::Voices(value)) => Param::EnsembleChorus(
            EnsembleChorusParam::Voices(synth_core::VoiceCount::new(value.as_u8().clamp(2, 3))),
        ),
        Param::TransientShaper(TransientShaperParam::Attack(value)) => {
            Param::TransientShaper(TransientShaperParam::Attack(synth_core::Decibels::new(
                value.as_f32().clamp(-24.0, 24.0),
            )))
        }
        Param::TransientShaper(TransientShaperParam::Sustain(value)) => {
            Param::TransientShaper(TransientShaperParam::Sustain(synth_core::Decibels::new(
                value.as_f32().clamp(-24.0, 24.0),
            )))
        }
        Param::TransientShaper(TransientShaperParam::Window(value)) => {
            Param::TransientShaper(TransientShaperParam::Window(synth_core::Milliseconds::new(
                value.as_f32().clamp(1.0, 50.0),
            )))
        }
        Param::Crossover(CrossoverParam::Frequency(value)) => Param::Crossover(
            CrossoverParam::Frequency(synth_core::Hertz::new(value.as_f32().clamp(20.0, 20000.0))),
        ),
        Param::FrequencyShifter(FrequencyShifterParam::Shift(value)) => {
            Param::FrequencyShifter(FrequencyShifterParam::Shift(synth_core::Hertz::new(
                value.as_f32().clamp(-1000.0, 1000.0),
            )))
        }
        Param::ModalResonator(ModalResonatorParam::BaseNote(value)) => Param::ModalResonator(
            ModalResonatorParam::BaseNote(synth_core::MidiNote::new(value.as_u8().clamp(24, 96))),
        ),
        Param::ModalResonator(ModalResonatorParam::Modes(value)) => Param::ModalResonator(
            ModalResonatorParam::Modes(synth_core::VoiceCount::new(value.as_u8().clamp(4, 16))),
        ),
        Param::BbdDelay(BbdDelayParam::Time(value)) => Param::BbdDelay(BbdDelayParam::Time(
            synth_core::Seconds::new(value.as_f32().clamp(0.01, 1.0)),
        )),
        Param::BbdDelay(BbdDelayParam::Feedback(value)) => {
            Param::BbdDelay(BbdDelayParam::Feedback(synth_core::NormalizedValue::new(
                value.as_f32().clamp(0.0, 0.95),
            )))
        }
        Param::ReverseGateReverb(ReverseGateReverbParam::WindowTime(value)) => {
            Param::ReverseGateReverb(ReverseGateReverbParam::WindowTime(
                synth_core::Milliseconds::new(value.as_f32().clamp(100.0, 2000.0)),
            ))
        }
        Param::ReverseGateReverb(ReverseGateReverbParam::Threshold(value)) => {
            Param::ReverseGateReverb(ReverseGateReverbParam::Threshold(
                synth_core::Decibels::new(value.as_f32().clamp(-60.0, 0.0)),
            ))
        }
        Param::ReverseGateReverb(ReverseGateReverbParam::GateTime(value)) => {
            Param::ReverseGateReverb(ReverseGateReverbParam::GateTime(
                synth_core::Milliseconds::new(value.as_f32().clamp(20.0, 500.0)),
            ))
        }
        Param::GranularFx(GranularFxParam::BufferTime(value)) => Param::GranularFx(
            GranularFxParam::BufferTime(synth_core::Seconds::new(value.as_f32().clamp(0.5, 4.0))),
        ),
        Param::GranularFx(GranularFxParam::GrainSize(value)) => {
            Param::GranularFx(GranularFxParam::GrainSize(synth_core::Milliseconds::new(
                value.as_f32().clamp(10.0, 120.0),
            )))
        }
        Param::ShimmerReverb(ShimmerReverbParam::PreDelay(value)) => Param::ShimmerReverb(
            ShimmerReverbParam::PreDelay(synth_core::Seconds::new(value.as_f32().clamp(0.0, 0.5))),
        ),
        Param::ShimmerReverb(ShimmerReverbParam::PitchSemitones(value)) => {
            Param::ShimmerReverb(ShimmerReverbParam::PitchSemitones(
                synth_core::Semitones::new(value.as_f32().clamp(-12.0, 24.0)),
            ))
        }
        Param::SubOsc(SubOscParam::Level(value)) => Param::SubOsc(SubOscParam::Level(
            synth_core::Gain::new(value.as_f32().clamp(0.0, 1.0)),
        )),
        Param::SubOsc(SubOscParam::GlideTime(value)) => Param::SubOsc(SubOscParam::GlideTime(
            synth_core::Seconds::new(value.as_f32().max(0.0)),
        )),
        Param::AdditiveOsc(AdditiveParam::GlideTime(value)) => Param::AdditiveOsc(
            AdditiveParam::GlideTime(synth_core::Seconds::new(value.as_f32().max(0.0))),
        ),
        Param::RingMod(RingModParam::CarrierFreq(value)) => Param::RingMod(
            RingModParam::CarrierFreq(synth_core::Hertz::new(value.as_f32().clamp(0.1, 20000.0))),
        ),
        Param::FormantFilter(FormantFilterParam::Cutoff(value)) => Param::FormantFilter(
            FormantFilterParam::Cutoff(synth_core::Hertz::new(value.as_f32().clamp(200.0, 5000.0))),
        ),
        Param::EnvelopeFollower(EnvelopeFollowerParam::Attack(value)) => {
            Param::EnvelopeFollower(EnvelopeFollowerParam::Attack(
                synth_core::Milliseconds::new(value.as_f32().clamp(0.1, 100.0)),
            ))
        }
        Param::EnvelopeFollower(EnvelopeFollowerParam::Release(value)) => {
            Param::EnvelopeFollower(EnvelopeFollowerParam::Release(
                synth_core::Milliseconds::new(value.as_f32().clamp(1.0, 1000.0)),
            ))
        }
        Param::DriftGenerator(DriftGeneratorParam::Rate(value)) => Param::DriftGenerator(
            DriftGeneratorParam::Rate(synth_core::Hertz::new(value.as_f32().clamp(0.01, 5.0))),
        ),
        Param::BeatDetector(BeatDetectorParam::FilterFreq(value)) => {
            Param::BeatDetector(BeatDetectorParam::FilterFreq(synth_core::Hertz::new(
                value.as_f32().clamp(20.0, 1000.0),
            )))
        }
        Param::BeatDetector(BeatDetectorParam::HoldTime(value)) => {
            Param::BeatDetector(BeatDetectorParam::HoldTime(synth_core::Milliseconds::new(
                value.as_f32().clamp(1.0, 500.0),
            )))
        }
        Param::ChaoticOsc(ChaoticOscParam::Rate(value)) => Param::ChaoticOsc(
            ChaoticOscParam::Rate(synth_core::Hertz::new(value.as_f32().clamp(0.01, 20.0))),
        ),
        Param::Euclidean(EuclideanParam::Steps(value)) => Param::Euclidean(EuclideanParam::Steps(
            synth_core::StepCount::new(value.as_u8().clamp(1, 32)),
        )),
        Param::Euclidean(EuclideanParam::Pulses(value)) => Param::Euclidean(
            EuclideanParam::Pulses(synth_core::StepCount::new(value.as_u8().min(32))),
        ),
        Param::Euclidean(EuclideanParam::Rotation(value)) => Param::Euclidean(
            EuclideanParam::Rotation(synth_core::StepCount::new(value.as_u8().min(31))),
        ),
        Param::Fooglers(FooglersParam::Tap1(value)) => Param::Fooglers(FooglersParam::Tap1(
            synth_core::NormalizedValue::new(value.as_f32().clamp(0.01, 1.0)),
        )),
        Param::Fooglers(FooglersParam::Tap2(value)) => Param::Fooglers(FooglersParam::Tap2(
            synth_core::NormalizedValue::new(value.as_f32().clamp(0.01, 1.0)),
        )),
        Param::Fooglers(FooglersParam::Feedback(value)) => {
            Param::Fooglers(FooglersParam::Feedback(synth_core::NormalizedValue::new(
                value.as_f32().clamp(0.0, 0.99),
            )))
        }
        Param::FractalOsc(FractalOscParam::GlideTime(value)) => Param::FractalOsc(
            FractalOscParam::GlideTime(synth_core::Seconds::new(value.as_f32().max(0.0))),
        ),
        Param::GranularOsc(GranularParam::GlideTime(value)) => Param::GranularOsc(
            GranularParam::GlideTime(synth_core::Seconds::new(value.as_f32().max(0.0))),
        ),
        Param::Kinetic(KineticParam::Duration(value)) => Param::Kinetic(KineticParam::Duration(
            synth_core::Seconds::new(value.as_f32().clamp(0.01, 10.0)),
        )),
        Param::LaSynth(LaSynthParam::AttackTime(value)) => {
            Param::LaSynth(LaSynthParam::AttackTime(synth_core::Milliseconds::new(
                value.as_f32().clamp(1.0, 200.0),
            )))
        }
        Param::LaSynth(LaSynthParam::CrossfadeTime(value)) => {
            Param::LaSynth(LaSynthParam::CrossfadeTime(synth_core::Milliseconds::new(
                value.as_f32().clamp(1.0, 500.0),
            )))
        }
        Param::MathOscillator(MathOscillatorParam::Frequency(value)) => {
            Param::MathOscillator(MathOscillatorParam::Frequency(synth_core::Hertz::new(
                value.as_f32().clamp(20.0, 20000.0),
            )))
        }
        Param::MathOscillator(MathOscillatorParam::GlideTime(value)) => Param::MathOscillator(
            MathOscillatorParam::GlideTime(synth_core::Seconds::new(value.as_f32().max(0.0))),
        ),
        Param::PitchTracker(PitchTrackerParam::MinFreq(value)) => Param::PitchTracker(
            PitchTrackerParam::MinFreq(synth_core::Hertz::new(value.as_f32().clamp(20.0, 500.0))),
        ),
        Param::PitchTracker(PitchTrackerParam::MaxFreq(value)) => Param::PitchTracker(
            PitchTrackerParam::MaxFreq(synth_core::Hertz::new(value.as_f32().clamp(200.0, 8000.0))),
        ),
        Param::SidOscillator(SidOscillatorParam::FreqReg(value)) => {
            Param::SidOscillator(SidOscillatorParam::FreqReg(value.min(65535)))
        }
        Param::SidOscillator(SidOscillatorParam::PulseWidthReg(value)) => {
            Param::SidOscillator(SidOscillatorParam::PulseWidthReg(value.min(4095)))
        }
        Param::SidOscillator(SidOscillatorParam::GlideTime(value)) => Param::SidOscillator(
            SidOscillatorParam::GlideTime(synth_core::Seconds::new(value.as_f32().max(0.0))),
        ),
        Param::SidOscillator(SidOscillatorParam::SeqLength(value)) => {
            Param::SidOscillator(SidOscillatorParam::SeqLength(value.min(16)))
        }
        Param::SidOscillator(SidOscillatorParam::SeqRate(value)) => {
            Param::SidOscillator(SidOscillatorParam::SeqRate(value.clamp(1, 16)))
        }
        Param::SidOscillator(SidOscillatorParam::SeqStep(slot, value)) => {
            Param::SidOscillator(SidOscillatorParam::SeqStep(slot, value & 15))
        }
        Param::SidOscillator(SidOscillatorParam::SeqFreqMask(value)) => {
            Param::SidOscillator(SidOscillatorParam::SeqFreqMask(value.min(65535)))
        }
        Param::SidOscillator(SidOscillatorParam::SeqStepFreq(slot, value)) => {
            Param::SidOscillator(SidOscillatorParam::SeqStepFreq(slot, value.min(65535)))
        }
        Param::TuringMachine(TuringMachineParam::Length(value)) => {
            Param::TuringMachine(TuringMachineParam::Length(synth_core::StepCount::new(
                if value.as_u8() > 12 { 16 } else { 8 },
            )))
        }
        Param::MidSide(MidSideParam::MidGain(value)) => Param::MidSide(MidSideParam::MidGain(
            synth_core::Decibels::new(value.as_f32().clamp(-12.0, 12.0)),
        )),
        Param::MidSide(MidSideParam::SideGain(value)) => Param::MidSide(MidSideParam::SideGain(
            synth_core::Decibels::new(value.as_f32().clamp(-12.0, 12.0)),
        )),
        Param::TiltEq(TiltEqParam::CenterFreq(value)) => Param::TiltEq(TiltEqParam::CenterFreq(
            Hertz::new(value.as_f32().clamp(100.0, 8000.0)),
        )),
        Param::Sampler(SamplerParam::Level(level)) => Param::Sampler(SamplerParam::Level(
            Gain::new(level.as_f32().clamp(0.0, 1.0)),
        )),
        Param::Amplifier(AmplifierParam::Level(level)) => Param::Amplifier(AmplifierParam::Level(
            Gain::new(if kind == ModuleType::AudioInput {
                level.as_f32().clamp(0.0, 1.0)
            } else {
                Gain::MIXER_RANGE.clamp(level.as_f32())
            }),
        )),
        Param::Mixer(MixerParam::Master(level)) => Param::Mixer(MixerParam::Master(Gain::new(
            if kind == ModuleType::StereoOutput {
                level.as_f32().clamp(0.0, 1.0)
            } else {
                Gain::MIXER_RANGE.clamp(level.as_f32())
            },
        ))),
        Param::Noise(NoiseParam::Level(level)) => {
            Param::Noise(NoiseParam::Level(Gain::new(level.as_f32().clamp(0.0, 1.0))))
        }
        Param::Filter(FilterParam::Cutoff(value)) => {
            Param::Filter(FilterParam::Cutoff(value.clamp_filter()))
        }
        Param::Lfo(LfoParam::Rate(value)) => Param::Lfo(LfoParam::Rate(Hertz::new(
            Hertz::LFO_RANGE.clamp(value.as_f32()),
        ))),
        Param::Oscillator(value) => Param::Oscillator(oscillator(value)),
        Param::WavetableOsc(value) => Param::WavetableOsc(match value {
            WavetableParam::Detune(v) => {
                WavetableParam::Detune(Cents::new(v.as_f32().clamp(-100.0, 100.0)))
            }
            WavetableParam::Octave(v) => {
                WavetableParam::Octave(Octaves::new(v.as_i32().clamp(-2, 2)))
            }
            WavetableParam::Level(v) => {
                WavetableParam::Level(Gain::new(v.as_f32().clamp(0.0, 1.0)))
            }
            WavetableParam::GlideTime(v) => {
                WavetableParam::GlideTime(Seconds::new(v.as_f32().max(0.0)))
            }
            other => other,
        }),
        Param::Chorus(value) => Param::Chorus(match value {
            ChorusParam::Rate(v) => ChorusParam::Rate(Hertz::new(v.as_f32().clamp(0.1, 5.0))),
            ChorusParam::Voices(v) => ChorusParam::Voices(v.clamp_chorus()),
            other => other,
        }),
        Param::Compressor(value) => Param::Compressor(compressor(value)),
        Param::Delay(value) => Param::Delay(match value {
            DelayParam::TimeLeft(v) => {
                DelayParam::TimeLeft(Seconds::new(v.as_f32().clamp(0.001, 2.0)))
            }
            DelayParam::TimeRight(v) => {
                DelayParam::TimeRight(Seconds::new(v.as_f32().clamp(0.001, 2.0)))
            }
            DelayParam::Feedback(v) => {
                DelayParam::Feedback(NormalizedValue::new(v.as_f32().clamp(0.0, 0.95)))
            }
            DelayParam::Damping(v) => DelayParam::Damping(NormalizedValue::new(
                ((200.0 + v.as_f32() * 19800.0) - 200.0) / 19800.0,
            )),
            other => other,
        }),
        Param::Envelope(value) => Param::Envelope(match value {
            EnvelopeParam::Attack(v) => EnvelopeParam::Attack(Seconds::new(v.as_f32().max(0.0))),
            EnvelopeParam::Decay(v) => EnvelopeParam::Decay(Seconds::new(v.as_f32().max(0.0))),
            EnvelopeParam::Release(v) => EnvelopeParam::Release(Seconds::new(v.as_f32().max(0.0))),
            other => other,
        }),
        Param::Eq(value) => Param::Eq(eq(value)),
        Param::Limiter(value) => Param::Limiter(match value {
            LimiterParam::Ceiling(v) => {
                LimiterParam::Ceiling(synth_core::Decibels::new(v.as_f32().clamp(-12.0, 0.0)))
            }
            LimiterParam::LookAhead(v) => {
                LimiterParam::LookAhead(Milliseconds::new(v.as_f32().clamp(0.5, 5.0)))
            }
            LimiterParam::Release(v) => {
                LimiterParam::Release(Milliseconds::new(v.as_f32().clamp(10.0, 500.0)))
            }
            other => other,
        }),
        Param::Mseg(value) => Param::Mseg(match value {
            MsegParam::SegmentCount(v) => MsegParam::SegmentCount(v.clamp(1, 16)),
            MsegParam::SustainSegment(v) => MsegParam::SustainSegment(v.min(15)),
            MsegParam::LoopStart(v) => MsegParam::LoopStart(v.min(15)),
            MsegParam::LoopEnd(v) => MsegParam::LoopEnd(v.min(15)),
            MsegParam::SegmentTime(i, v) => {
                MsegParam::SegmentTime(i.min(15), Seconds::new(v.as_f32().max(0.0)))
            }
            MsegParam::SegmentLevel(i, value) => MsegParam::SegmentLevel(i.min(15), value),
            MsegParam::SegmentCurve(i, value) => MsegParam::SegmentCurve(i.min(15), value),
            other => other,
        }),
        Param::Reverb(value) => Param::Reverb(match value {
            ReverbParam::PreDelay(v) => {
                ReverbParam::PreDelay(Seconds::new(v.as_f32().clamp(0.0, 0.5)))
            }
            ReverbParam::LowCut(v) => {
                ReverbParam::LowCut(Hertz::new(v.as_f32().clamp(20.0, 500.0)))
            }
            other => other,
        }),
        other => other,
    }
}
fn oscillator(value: OscillatorParam) -> OscillatorParam {
    use synth_core::{Cents, Hertz, Seconds};
    match value {
        OscillatorParam::Frequency(v) => {
            OscillatorParam::Frequency(Hertz::new(Hertz::OSC_RANGE.clamp(v.as_f32())))
        }
        OscillatorParam::Detune(v) => OscillatorParam::Detune(v.clamp_detune()),
        OscillatorParam::UnisonVoices(v) => OscillatorParam::UnisonVoices(v.clamp(1, 7)),
        OscillatorParam::UnisonDetune(v) => {
            OscillatorParam::UnisonDetune(Cents::new(Cents::UNISON_DETUNE_RANGE.clamp(v.as_f32())))
        }
        OscillatorParam::GlideTime(v) => {
            OscillatorParam::GlideTime(Seconds::new(v.as_f32().max(0.0)))
        }
        other => other,
    }
}
fn compressor(value: CompressorParam) -> CompressorParam {
    use synth_core::{Decibels, Hertz, Milliseconds};
    match value {
        CompressorParam::Threshold(v) => {
            CompressorParam::Threshold(Decibels::new(v.as_f32().clamp(-60.0, 0.0)))
        }
        CompressorParam::Ratio(v) => CompressorParam::Ratio(v.clamp_typical()),
        CompressorParam::Attack(v) => {
            CompressorParam::Attack(Milliseconds::new(v.as_f32().clamp(0.1, 100.0)))
        }
        CompressorParam::Release(v) => {
            CompressorParam::Release(Milliseconds::new(v.as_f32().clamp(10.0, 1000.0)))
        }
        CompressorParam::Makeup(v) => {
            CompressorParam::Makeup(Decibels::new(v.as_f32().clamp(0.0, 24.0)))
        }
        CompressorParam::SidechainFilter(v) => {
            CompressorParam::SidechainFilter(Hertz::new(v.as_f32().clamp(20.0, 500.0)))
        }
        other => other,
    }
}
fn eq(value: EqParam) -> EqParam {
    use synth_core::{Decibels, Hertz};
    match value {
        EqParam::LowFreq(v) => EqParam::LowFreq(Hertz::new(v.as_f32().clamp(20.0, 500.0))),
        EqParam::MidFreq(v) => EqParam::MidFreq(Hertz::new(v.as_f32().clamp(200.0, 5000.0))),
        EqParam::HighFreq(v) => EqParam::HighFreq(Hertz::new(v.as_f32().clamp(1000.0, 16000.0))),
        EqParam::LowGain(v) => EqParam::LowGain(Decibels::new(v.as_f32().clamp(-12.0, 12.0))),
        EqParam::MidGain(v) => EqParam::MidGain(Decibels::new(v.as_f32().clamp(-12.0, 12.0))),
        EqParam::HighGain(v) => EqParam::HighGain(Decibels::new(v.as_f32().clamp(-12.0, 12.0))),
        EqParam::MidQ(v) => EqParam::MidQ(synth_core::NormalizedValue::new(
            v.as_f32().clamp(0.1, 10.0),
        )),
        other => other,
    }
}

// Read numeric tokens directly: untagged Content cannot carry JSON's private
// arbitrary-precision Number map. The numeric decoder keeps V1's integer-first
// and f64-before-f32 paths, with the active float_roundtrip parsing algorithm.
#[derive(Debug, thiserror::Error)]
pub enum InterpretationError {
    #[error("invalid V1 parameter value: {0}")]
    Json(#[from] serde_json::Error),
    #[error("unsupported V1 parameter shape")]
    Shape,
    #[error("choice catalogue is too large for an exact ordinal")]
    Choices,
}
/// Source numeric intermediates may overflow; only a finite effective state is
/// admitted after the documented V1 parameter and setter normalization laws.
#[derive(Debug)]
#[must_use]
pub struct InterpretedParameter {
    provenance: super::catalogue::ModuleProvenance,
    source: String,
    scalar: Option<f32>,
    requested: Param,
    unknown_choice: bool,
    numeric_changed: bool,
}
impl InterpretedParameter {
    /// Decode a bounded source leaf, retaining all stages needed by the report.
    pub fn decode(
        parameter: super::catalogue::Parameter<'_>,
        source: &str,
    ) -> Result<Self, InterpretationError> {
        let raw: &serde_json::value::RawValue = serde_json::from_str(source)?;
        let text = raw.get();
        let mut unknown_choice = false;
        let scalar = match text.as_bytes().first() {
            Some(b'-' | b'0'..=b'9') => numeric(text)?,
            Some(b't' | b'f') => f32::from(u8::from(serde_json::from_str::<bool>(text)?)),
            Some(b'"') => {
                let choice: String = serde_json::from_str(text)?;
                let position = parameter.choices().iter().position(|id| *id == choice);
                unknown_choice = position.is_none();
                f32::from(
                    u16::try_from(position.unwrap_or(0))
                        .map_err(|_| InterpretationError::Choices)?,
                )
            }
            Some(b'{') => {
                // V1 accepts additive fields here. Their report belongs to the
                // source walker; the full raw source leaf is retained below.
                #[derive(serde::Deserialize)]
                struct Sample {
                    sample_id: u64,
                }
                let sample: Sample = serde_json::from_str(text)?;
                return Ok(Self {
                    provenance: parameter.provenance(),
                    source: source.to_owned(),
                    scalar: None,
                    requested: Param::sample_select(sample.sample_id),
                    unknown_choice: false,
                    numeric_changed: false,
                });
            }
            _ => return Err(InterpretationError::Shape),
        };
        let numeric_changed = matches!(text.as_bytes().first(), Some(b'-' | b'0'..=b'9'))
            && decimal_changed(text, scalar);
        Ok(Self {
            provenance: parameter.provenance(),
            source: source.to_owned(),
            scalar: Some(scalar),
            requested: parameter.template().with_f32(scalar),
            unknown_choice,
            numeric_changed,
        })
    }
    /// Mod Grid stores f32 directly, without ParamValue buffering, Boolean or choice forms.
    pub fn decode_mod_grid(
        parameter: super::catalogue::Parameter<'_>,
        source: &str,
    ) -> Result<Self, InterpretationError> {
        let raw: &serde_json::value::RawValue = serde_json::from_str(source)?;
        if !matches!(raw.get().as_bytes().first(), Some(b'-' | b'0'..=b'9')) {
            return Err(InterpretationError::Shape);
        }
        let scalar: f32 = serde_json::from_str(raw.get())?;
        Ok(Self {
            provenance: parameter.provenance(),
            source: source.to_owned(),
            scalar: Some(scalar),
            requested: parameter.template().with_f32(scalar),
            unknown_choice: false,
            numeric_changed: decimal_changed(raw.get(), scalar),
        })
    }
    #[must_use]
    pub const fn provenance(&self) -> &super::catalogue::ModuleProvenance {
        &self.provenance
    }
    #[must_use]
    pub fn source(&self) -> &str {
        &self.source
    }
    /// None for a lossless foreign sample identity, which has no numeric route.
    #[must_use]
    pub const fn scalar(&self) -> Option<f32> {
        self.scalar
    }
    #[must_use]
    pub const fn requested(&self) -> &Param {
        &self.requested
    }
    #[must_use]
    pub const fn unknown_choice_fell_back_to_zero(&self) -> bool {
        self.unknown_choice
    }
    #[must_use]
    pub const fn source_numeric_changed_value(&self) -> bool {
        self.numeric_changed
    }
    #[must_use]
    pub fn parameter_type_changed_value(&self) -> bool {
        self.scalar
            .is_some_and(|value| value.to_bits() != self.requested.as_f32().to_bits())
    }
}
pub(crate) fn numeric(text: &str) -> Result<f32, InterpretationError> {
    use serde::Deserialize;
    // Integer Content narrows directly; decimal Content narrows from binary64.
    if serde_json::from_str::<i64>(text).is_ok() || serde_json::from_str::<u64>(text).is_ok() {
        return text.parse().map_err(|_| InterpretationError::Shape);
    }
    let value: f64 = serde_json::from_str(text)?;
    Ok(f32::deserialize(serde::de::value::F64Deserializer::<
        serde_json::Error,
    >::new(value))?)
}
pub(crate) fn decimal_changed(text: &str, value: f32) -> bool {
    if !value.is_finite() {
        return true;
    }
    // Every finite binary32 is an integer multiple of 2^-149. Fixed 149-place
    // formatting therefore gives its exact decimal value, without a big-int edge.
    decimal(text) != decimal(&format!("{value:.149}"))
}
fn decimal(text: &str) -> Option<(bool, String, i64)> {
    let negative = text.starts_with('-');
    let text = text.strip_prefix('-').unwrap_or(text);
    let (mantissa, exponent) = text.split_once(['e', 'E']).unwrap_or((text, "0"));
    let mut digits: String = mantissa
        .bytes()
        .filter(|byte| *byte != b'.')
        .map(char::from)
        .collect();
    digits = digits.trim_start_matches('0').to_owned();
    if digits.is_empty() {
        return Some((negative, String::new(), 0));
    }
    let fractional = mantissa
        .split_once('.')
        .map_or(0, |(_, fraction)| fraction.len());
    let trailing = digits.len() - digits.trim_end_matches('0').len();
    let exponent = exponent
        .parse::<i64>()
        .ok()?
        .checked_sub(i64::try_from(fractional).ok()?)?
        .checked_add(i64::try_from(trailing).ok()?)?;
    digits.truncate(digits.len() - trailing);
    Some((negative, digits, exponent))
}
