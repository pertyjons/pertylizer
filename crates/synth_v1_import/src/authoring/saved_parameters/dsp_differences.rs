//! Potentially audible V1-to-V2 DSP execution differences on converted modules.
//!
//! These diagnostics report where V2 fixes a V1 DSP defect or aligns
//! algorithmic latency while preserving the authored fields verbatim. No
//! runtime admission is implied.

use synth_project_v2::{
    choices::{
        DistortionMode, GrainSource, MathAlgo, NoiseType, ReverseGateTrigger, Waveform,
        WaveshaperCurve,
    },
    graph::NodeDefinition,
};

/// Potentially audible V1 execution differences, separate from faithfully
/// storing each module's authored fields. No runtime admission is implied.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[must_use]
pub enum DspPlaybackDifference {
    /// `Convolver` declares its 511-frame algorithmic block latency and delays
    /// the dry path by 511 frames to align partial wet/dry mixes.
    ConvolverDryAlignmentLatency,
    /// `Convolver` uses linked stereo dynamic RMS, sample-rate-scaled 2 s IR
    /// bounds, and a sample-rate-scaled brightness filter.
    ConvolverStereoRmsAndSampleRate,
    /// `PhaseVocoder` declares its `N - 1`-frame STFT latency and delays the
    /// dry path by `N - 1` frames to align partial wet/dry mixes.
    PhaseVocoderDryAlignmentLatency,
    /// `PhaseVocoder` uses rounded true-frequency bin mapping with collision-safe
    /// single-advance phase accumulation and phase-advancing freeze.
    PhaseVocoderPhaseAndFreeze,
    /// `SpectralBlur` declares its `N - 1`-frame STFT latency and delays the
    /// dry path by `N - 1` frames to align partial wet/dry mixes.
    SpectralBlurDryAlignmentLatency,
    /// `SpectralBlur` authored with `freeze: true` captures the first full FFT
    /// window before locking instead of outputting permanent wet silence.
    SpectralBlurInitialFreezeCapture,
    /// `GranularFx` positions grains behind the capture write cursor inside
    /// captured history and resets RNG deterministically on `RESET`.
    GranularFxCursorRelativePositionAndReset,
    /// `GranularFx` authored with `freeze: true` captures one full ring buffer
    /// before locking instead of outputting permanent wet silence.
    GranularFxInitialFreezeCapture,
    /// `SpatialPanner` snaps all level, pan, and head-shadow smoothers on cold
    /// start and `RESET` instead of gliding from V1's fixed startup defaults.
    SpatialPannerColdStartSnap,
    /// `SpatialPanner` expands ITD headroom for 192 kHz, scales absorption and
    /// head-shadow filters relative to 48 kHz, and evaluates patched CVs per sample.
    SpatialPannerSampleRateAndCv,
    /// `Reverb` scales its per-sample damping filter relative to 48 kHz so
    /// non-48 kHz sample rates preserve the 48 kHz decay timbre.
    ReverbSampleRateScaledDamping,
    /// `VoiceSynth` removes the erroneous `sin(omega)` narrowing factor from its
    /// formant filter bandwidth calculation.
    VoiceSynthFormantBandwidth,
    /// `VoiceSynth` updates `block_norm` immediately when `vowel_cv` changes
    /// mid-quantum instead of retaining the prior block's normalization.
    VoiceSynthMidQuantumBlockNorm,
    /// Tempo-synced global `Lfo` with `retrigger: true` and an external
    /// `retrigger` connection latches a new transport origin on rising edges
    /// rather than immediately overwriting phase from transport beat position.
    LfoTempoSyncExternalRetrigger,
    /// `PadSynth` snaps its fundamental harmonic bin to an integer and scales
    /// playback phase by `tuned / (base_bin * rate)` for exact voice pitch.
    PadSynthPitchScaling,
    /// `BeatDetector` applies `(1 - coeff)` in its one-pole envelope smoother
    /// rather than V1's inverted `coeff`.
    BeatDetectorEnvelopeFilter,
    /// `PitchTracker` computes Blackman-windowed Goertzel tonal confidence
    /// normalized by `sqrt(2 * 0.3046 / (0.42^2 * N))` against windowed signal
    /// energy, clears `gate` on silence, and snaps `smoothed` pitch on first lock.
    PitchTrackerConfidenceAndGate,
    /// `FrequencyShifter` implements Niemitalo's 2nd-order Hilbert allpass
    /// network with branch-0 `z^-1` delay for true single-sideband image rejection.
    FrequencyShifterHilbertOrder,
    /// `FormantFilter` uses modulation-stable TPT SVF bandpass bands with exact
    /// `-3 dB` bandwidth and applies `vowel_cv` relative to authored `vowel`.
    FormantFilterBandwidthAndCv,
    /// `Fooglers` sums note triggers into the delay feedback write and applies
    /// true low-pass damping at high `damping` values.
    FooglersTriggerAndDamping,
    /// `Euclidean` plays step 0 on the first clock advance after reset/trigger
    /// without skipping to step 1 and advances its gate pulse timer under external clock.
    EuclideanStepOrderAndExternalGate,
    /// `TuringMachine` preserves the full two-octave `[0, 2]` 1V/oct CV range
    /// and advances its gate pulse timer under external clock.
    TuringMachineRangeAndExternalGate,
    /// `BodyResonance` places `-b0 * dry` in TDF-II `state[1]` to realize the
    /// exact RBJ bandpass `1 - z^-2` transfer function with Nyquist zero.
    BodyResonanceBandpassZeros,
    /// `Compressor` initializes and resets its detector envelope to `-120 dBFS`
    /// instead of V1's `0 dBFS` startup gain-reduction transient.
    CompressorSilenceEnvelopeInit,
    /// `ShimmerReverb` uses a click-free dual-head delay-line pitch shifter with
    /// sample-rate-scaled grain/ring buffers and damping.
    ShimmerReverbPitchShifterAndSampleRate,
    /// `BbdDelay` adds `+0.5 ms` modulation headroom at `time = 1.0 s` and resets
    /// its clock-noise RNG deterministically on `RESET`.
    BbdDelayHeadroomAndReset,
    /// `MathOscillator::Logistic` starts at `0.3` and reseeds on absorbing
    /// endpoints (`0.0`/`1.0`) and unstable fixed points (`1 - 1/r`) so `a = 1.0`
    /// and modulated `a` never deadlock to DC.
    MathOscillatorLogisticInit,
    /// `MathOscillator::SuperSaw` runs independently detuned PolyBLEP sawtooth
    /// voices and suppresses voices at or above Nyquist instead of static phase
    /// offsets at identical frequency.
    MathOscillatorSuperSawDetune,
    /// `SidOscillator` scales pure triangle PolyBLAMP by `8.0` instead of `4.0`
    /// to cancel the full `+4 -> -4` slope discontinuity.
    SidOscillatorTriangleBlamp,
    /// `Flanger` rounds its delay buffer up with headroom so non-integer sample
    /// rates do not wrap to 0-sample feedback.
    FlangerDelayLineHeadroom,
    /// `WaveshaperCurve::Chebyshev` removes the `-1` DC offset on silence.
    WaveshaperChebyshevZeroDc,
    /// `Foldback` uses analytical `O(1)` triangle folding for arbitrary drive
    /// rather than V1's 16-iteration hard-clipping cap.
    FoldbackAnalyticalFolding,
    /// `VocalTract` clocks its physical waveguide at an invariant 96 kHz
    /// equivalent across sample rates and removes the snap-glide quantum ramp.
    VocalTractSampleRateAndPitchSnap,
    /// `Vocoder` scales its maximum LPC analysis window with sample rate up to
    /// 50 ms instead of V1's fixed 2048-sample cap.
    VocoderSampleRateWindow,
    /// `ReverseGateReverb` uses linked stereo RMS and a sample-rate-scaled
    /// 1.33 ms RMS window instead of V1's mono-summed 64-sample detector.
    ReverseGateStereoRmsAndWindow,
    /// `NoiseType::Brown` scales its leaky integrator pole and input gain
    /// relative to 48 kHz.
    BrownNoiseSampleRateScaling,
    /// `MechanicalNoise` includes the `2*pi` cutoff factor and requires a held
    /// key before triggering `KeyUp`.
    MechanicalNoiseCutoffAndKeyUp,
    /// `KineticModulator` negates `vel` during reverse `PingPong` travel and
    /// zeroes `vel`/`acc` while stopped.
    KineticModulatorVelocityAndIdle,
    /// `RingMod` with `DsfSaw` uses a band-limited DSF sawtooth carrier instead
    /// of V1's naive aliasing sawtooth.
    RingModBandlimitedDsfSaw,
    /// `RingMod` suppresses carriers whose instantaneous frequency reaches or
    /// exceeds Nyquist instead of aliasing back into the audible band as in V1.
    RingModNyquistCarrierSuppression,
    /// `SubOscillator` suppresses fundamentals at or above Nyquist instead of
    /// aliasing back into the audible band as in V1.
    SubOscillatorNyquistSuppression,
    /// `AmFormant` suppresses modulators whose frequency reaches or exceeds
    /// Nyquist instead of aliasing back into the audible band as in V1.
    AmFormantNyquistModulatorSuppression,
    /// `AmFormant` evaluates connected `vowel_cv` per sample rather than once
    /// per processing block.
    AmFormantPerSampleVowelCv,
    /// `WavetableOscillator` suppresses fundamentals at or above Nyquist instead
    /// of aliasing back into the audible band as in V1.
    WavetableNyquistSuppression,
    /// `GranularOsc` averages its panned left/right grain channels as `(L + R) * 0.5`
    /// for mono output (-3.01 dB centered pan law) instead of V1's direct mono sum.
    GranularOscMonoPanNormalization,
    /// `GranularOsc` suppresses periodic-source grains whose effective playback
    /// fundamental reaches or exceeds Nyquist instead of aliasing back into the
    /// audible band as in V1.
    GranularOscNyquistSuppression,
    /// `GranularOsc` authored with `freeze: true` holds its playhead fixed across
    /// grains instead of V1's unconditional playhead advance.
    GranularOscFreezePlayhead,
    /// 1V/octave pitch CV consumers (`SubOscillator`, `AdditiveOsc`, `AmFormant`,
    /// `RingMod`, `WavetableOscillator`, `PadSynth`, `FractalOsc`, `GranularOsc`)
    /// preserve an extended `[-8, 8]` octave range instead of V1's `[-1, 1]` saturation.
    ExtendedPitchCvRange,
}

/// Connection flags needed for connection-dependent DSP execution differences.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
#[must_use]
pub struct ModuleConnectionContext {
    pub vowel_cv_connected: bool,
    /// True when the node's 1V/octave pitch input (`pitch_cv`, `freq_cv`, or `fm`)
    /// has an incoming connection.
    pub pitch_cv_connected: bool,
    /// True when the node's external `clock` input has an incoming connection.
    pub clock_connected: bool,
    /// True only when an external `retrigger` edge feeds a **global-scoped**
    /// (e.g. Mod Grid) LFO; voice-scoped LFOs do not use transport beat-lock.
    pub global_retrigger_connected: bool,
}

impl DspPlaybackDifference {
    #[must_use]
    pub const fn capability_id(self) -> &'static str {
        match self {
            Self::ConvolverDryAlignmentLatency => "v1_convolver_dry_alignment_latency",
            Self::ConvolverStereoRmsAndSampleRate => "v1_convolver_stereo_rms_and_sample_rate",
            Self::PhaseVocoderDryAlignmentLatency => "v1_phase_vocoder_dry_alignment_latency",
            Self::PhaseVocoderPhaseAndFreeze => "v1_phase_vocoder_phase_and_freeze",
            Self::SpectralBlurDryAlignmentLatency => "v1_spectral_blur_dry_alignment_latency",
            Self::SpectralBlurInitialFreezeCapture => "v1_spectral_blur_initial_freeze_capture",
            Self::GranularFxCursorRelativePositionAndReset => {
                "v1_granular_fx_cursor_relative_position_and_reset"
            }
            Self::GranularFxInitialFreezeCapture => "v1_granular_fx_initial_freeze_capture",
            Self::SpatialPannerColdStartSnap => "v1_spatial_panner_cold_start_snap",
            Self::SpatialPannerSampleRateAndCv => "v1_spatial_panner_sample_rate_and_cv",
            Self::ReverbSampleRateScaledDamping => "v1_reverb_sample_rate_scaled_damping",
            Self::VoiceSynthFormantBandwidth => "v1_voice_synth_formant_bandwidth",
            Self::VoiceSynthMidQuantumBlockNorm => "v1_voice_synth_mid_quantum_block_norm",
            Self::LfoTempoSyncExternalRetrigger => "v1_lfo_tempo_sync_external_retrigger",
            Self::PadSynthPitchScaling => "v1_pad_synth_pitch_scaling",
            Self::BeatDetectorEnvelopeFilter => "v1_beat_detector_envelope_filter",
            Self::PitchTrackerConfidenceAndGate => "v1_pitch_tracker_confidence_and_gate",
            Self::FrequencyShifterHilbertOrder => "v1_frequency_shifter_hilbert_order",
            Self::FormantFilterBandwidthAndCv => "v1_formant_filter_bandwidth_and_cv",
            Self::FooglersTriggerAndDamping => "v1_fooglers_trigger_and_damping",
            Self::EuclideanStepOrderAndExternalGate => "v1_euclidean_step_order_and_external_gate",
            Self::TuringMachineRangeAndExternalGate => "v1_turing_machine_range_and_external_gate",
            Self::BodyResonanceBandpassZeros => "v1_body_resonance_bandpass_zeros",
            Self::CompressorSilenceEnvelopeInit => "v1_compressor_silence_envelope_init",
            Self::ShimmerReverbPitchShifterAndSampleRate => {
                "v1_shimmer_reverb_pitch_shifter_and_sample_rate"
            }
            Self::BbdDelayHeadroomAndReset => "v1_bbd_delay_headroom_and_reset",
            Self::MathOscillatorLogisticInit => "v1_math_oscillator_logistic_init",
            Self::MathOscillatorSuperSawDetune => "v1_math_oscillator_super_saw_detune",
            Self::SidOscillatorTriangleBlamp => "v1_sid_oscillator_triangle_blamp",
            Self::FlangerDelayLineHeadroom => "v1_flanger_delay_line_headroom",
            Self::WaveshaperChebyshevZeroDc => "v1_waveshaper_chebyshev_zero_dc",
            Self::FoldbackAnalyticalFolding => "v1_foldback_analytical_folding",
            Self::VocalTractSampleRateAndPitchSnap => "v1_vocal_tract_sample_rate_and_pitch_snap",
            Self::VocoderSampleRateWindow => "v1_vocoder_sample_rate_window",
            Self::ReverseGateStereoRmsAndWindow => "v1_reverse_gate_stereo_rms_and_window",
            Self::BrownNoiseSampleRateScaling => "v1_brown_noise_sample_rate_scaling",
            Self::MechanicalNoiseCutoffAndKeyUp => "v1_mechanical_noise_cutoff_and_key_up",
            Self::KineticModulatorVelocityAndIdle => "v1_kinetic_modulator_velocity_and_idle",
            Self::RingModBandlimitedDsfSaw => "v1_ring_mod_bandlimited_dsf_saw",
            Self::RingModNyquistCarrierSuppression => "v1_ring_mod_nyquist_carrier_suppression",
            Self::SubOscillatorNyquistSuppression => "v1_sub_oscillator_nyquist_suppression",
            Self::AmFormantNyquistModulatorSuppression => {
                "v1_am_formant_nyquist_modulator_suppression"
            }
            Self::AmFormantPerSampleVowelCv => "v1_am_formant_per_sample_vowel_cv",
            Self::WavetableNyquistSuppression => "v1_wavetable_nyquist_suppression",
            Self::GranularOscMonoPanNormalization => "v1_granular_osc_mono_pan_normalization",
            Self::GranularOscNyquistSuppression => "v1_granular_osc_nyquist_suppression",
            Self::GranularOscFreezePlayhead => "v1_granular_osc_freeze_playhead",
            Self::ExtendedPitchCvRange => "v1_pitch_cv_extended_octave_range",
        }
    }

    #[must_use]
    pub const fn message(self) -> &'static str {
        match self {
            Self::ConvolverDryAlignmentLatency => {
                "V2 Convolver declares its 511-frame algorithmic block latency and delays the dry path by 511 frames to align partial wet/dry mixes; V1 left the dry path undelayed."
            }
            Self::ConvolverStereoRmsAndSampleRate => {
                "V2 Convolver computes dynamic RMS across linked stereo channels, scales the 2 s IR ceiling to the active sample rate, and scales its brightness filter relative to 48 kHz; V1 used left-only RMS, a 96,000-sample cap, and an unscaled filter."
            }
            Self::PhaseVocoderDryAlignmentLatency => {
                "V2 PhaseVocoder declares its N-1 frame STFT latency and delays the dry path by N-1 frames to align partial wet/dry mixes; V1 left the dry path undelayed."
            }
            Self::PhaseVocoderPhaseAndFreeze => {
                "V2 PhaseVocoder uses rounded true-frequency synthesis bin mapping with collision-safe single-advance phase accumulation and phase-advancing freeze instead of V1's truncated/colliding phase advance and static freeze."
            }
            Self::SpectralBlurDryAlignmentLatency => {
                "V2 SpectralBlur declares its N-1 frame STFT latency and delays the dry path by N-1 frames to align partial wet/dry mixes; V1 left the dry path undelayed."
            }
            Self::SpectralBlurInitialFreezeCapture => {
                "V2 SpectralBlur authored with freeze=true captures the first full FFT window before locking instead of outputting permanent wet silence as in V1."
            }
            Self::GranularFxCursorRelativePositionAndReset => {
                "V2 GranularFx positions grains behind the capture write cursor inside captured audio and resets its RNG deterministically on RESET instead of V1's absolute buffer-0 positioning."
            }
            Self::GranularFxInitialFreezeCapture => {
                "V2 GranularFx authored with freeze=true captures one full ring buffer before locking instead of outputting permanent wet silence as in V1."
            }
            Self::SpatialPannerColdStartSnap => {
                "V2 SpatialPanner snaps level, pan, and head-shadow smoothers to authored targets on cold start and RESET instead of gliding from V1's fixed startup defaults."
            }
            Self::SpatialPannerSampleRateAndCv => {
                "V2 SpatialPanner expands ITD headroom for 192 kHz, scales wall/air absorption and head-shadow filters relative to 48 kHz, and evaluates patched position CVs per sample."
            }
            Self::ReverbSampleRateScaledDamping => {
                "V2 Reverb scales its per-sample damping coefficient relative to 48 kHz so non-48 kHz sample rates (such as 44.1, 96, or 192 kHz) preserve the 48 kHz damping response rather than shifting with sample rate as in V1."
            }
            Self::VoiceSynthFormantBandwidth => {
                "V2 VoiceSynth removes the erroneous sin(omega) narrowing factor from formant filter bandwidth computation so formant resonances match their authored bandwidths."
            }
            Self::VoiceSynthMidQuantumBlockNorm => {
                "V2 VoiceSynth updates formant gain normalization immediately when vowel_cv changes mid-quantum rather than holding the prior block's normalization until the next block boundary as in V1."
            }
            Self::LfoTempoSyncExternalRetrigger => {
                "V2 tempo-synced global LFOs latch a new transport cycle origin on external retrigger rising edges instead of immediately overwriting phase with the transport beat position as in V1."
            }
            Self::PadSynthPitchScaling => {
                "V2 PadSynth snaps its fundamental harmonic bin to an integer and advances playback phase by tuned / (base_bin * rate) for exact pitch instead of V1's unscaled tuned / rate."
            }
            Self::BeatDetectorEnvelopeFilter => {
                "V2 BeatDetector uses (1 - coeff) in its one-pole envelope smoother instead of V1's inverted coeff."
            }
            Self::PitchTrackerConfidenceAndGate => {
                "V2 PitchTracker computes Blackman-windowed Goertzel tonal confidence normalized by sqrt(2 * 0.3046 / (0.42^2 * N)) against windowed signal energy, clears gate on silence, and snaps smoothed pitch on first lock instead of V1's ~0.125 confidence ceiling and stuck gate."
            }
            Self::FrequencyShifterHilbertOrder => {
                "V2 FrequencyShifter implements Niemitalo's 2nd-order Hilbert allpass network with branch-0 z^-1 delay for true single-sideband image rejection instead of V1's 1st-order approximation."
            }
            Self::FormantFilterBandwidthAndCv => {
                "V2 FormantFilter realizes its formant bands with modulation-stable TPT SVF bandpass filters at exact authored -3 dB bandwidth and evaluates vowel_cv relative to authored vowel instead of V1's narrowed Direct Form I biquads and per-sample CV runaway."
            }
            Self::FooglersTriggerAndDamping => {
                "V2 Fooglers sums note triggers into the delay feedback write and applies true low-pass damping at high damping instead of V1's overwritten trigger and bypassed damping=1.0."
            }
            Self::EuclideanStepOrderAndExternalGate => {
                "V2 Euclidean plays step 0 on the first clock advance after reset or trigger instead of skipping to step 1 and advances its gate pulse timer under external clock."
            }
            Self::TuringMachineRangeAndExternalGate => {
                "V2 TuringMachine preserves the full 2-octave [0, 2] 1V/oct CV span when range > 0.5 and advances its gate pulse timer under external clock."
            }
            Self::BodyResonanceBandpassZeros => {
                "V2 BodyResonance places -b0 * dry in TDF-II state[1] to realize the RBJ bandpass 1 - z^-2 transfer function with Nyquist zero instead of V1's 1 - z^-1."
            }
            Self::CompressorSilenceEnvelopeInit => {
                "V2 Compressor initializes and resets its detector envelope to -120 dBFS instead of V1's 0 dBFS startup gain-reduction transient."
            }
            Self::ShimmerReverbPitchShifterAndSampleRate => {
                "V2 ShimmerReverb uses a click-free dual-head delay-line pitch shifter with sample-rate-scaled grain/ring buffers and damping instead of V1's colliding read/write heads and fixed 44.1 kHz counts."
            }
            Self::BbdDelayHeadroomAndReset => {
                "V2 BbdDelay adds +0.5 ms modulation headroom at time=1.0 s and resets its clock-noise RNG deterministically on RESET."
            }
            Self::MathOscillatorLogisticInit => {
                "V2 MathOscillator Logistic mode starts at 0.3 and reseeds on absorbing endpoints (0.0/1.0) and unstable fixed points (1 - 1/r) so a=1.0 and modulated param_a remain chaotic instead of deadlocking to permanent DC."
            }
            Self::MathOscillatorSuperSawDetune => {
                "V2 MathOscillator SuperSaw integrates independently detuned PolyBLEP sawtooth voices and suppresses voices at or above Nyquist instead of V1's static phase offsets at identical frequency."
            }
            Self::SidOscillatorTriangleBlamp => {
                "V2 SidOscillator scales pure triangle PolyBLAMP by 8.0 instead of V1's 4.0 to cancel the full +4 to -4 slope discontinuity."
            }
            Self::FlangerDelayLineHeadroom => {
                "V2 Flanger rounds its delay buffer length up with headroom so non-integer sample rates (such as 32,768 Hz) do not wrap to 0-sample feedback."
            }
            Self::WaveshaperChebyshevZeroDc => {
                "V2 Waveshaper Chebyshev mode removes the -1 even-harmonic DC offset on digital silence."
            }
            Self::FoldbackAnalyticalFolding => {
                "V2 Foldback uses analytical O(1) triangle folding for arbitrary drive instead of V1's 16-iteration hard-clipping cap."
            }
            Self::VocalTractSampleRateAndPitchSnap => {
                "V2 VocalTract clocks its physical waveguide at an invariant 96 kHz equivalent across sample rates and snaps pitch immediately on snap glide instead of V1's quantum-length ramp."
            }
            Self::VocoderSampleRateWindow => {
                "V2 Vocoder scales its maximum LPC analysis window with sample rate up to 50 ms instead of V1's fixed 2048-sample cap."
            }
            Self::ReverseGateStereoRmsAndWindow => {
                "V2 ReverseGateReverb uses linked stereo RMS and a sample-rate-scaled 1.33 ms RMS window instead of V1's mono-summed 64-sample detector."
            }
            Self::BrownNoiseSampleRateScaling => {
                "V2 Brown noise scales its leaky-integrator pole and input gain relative to 48 kHz so corner frequency and RMS stay consistent across sample rates."
            }
            Self::MechanicalNoiseCutoffAndKeyUp => {
                "V2 MechanicalNoise includes the 2*pi cutoff factor in its one-pole filter and requires a held key before triggering KeyUp."
            }
            Self::KineticModulatorVelocityAndIdle => {
                "V2 KineticModulator negates vel during reverse PingPong travel and outputs zero vel/acc while stopped."
            }
            Self::RingModBandlimitedDsfSaw => {
                "V2 RingMod DsfSaw mode uses a band-limited DSF sawtooth carrier instead of V1's naive aliasing sawtooth."
            }
            Self::RingModNyquistCarrierSuppression => {
                "V2 RingMod suppresses carriers at or above Nyquist instead of aliasing back into the audible band as in V1."
            }
            Self::SubOscillatorNyquistSuppression => {
                "V2 SubOscillator suppresses fundamentals at or above Nyquist instead of aliasing back into the audible band as in V1."
            }
            Self::AmFormantNyquistModulatorSuppression => {
                "V2 AmFormant suppresses modulators at or above Nyquist instead of aliasing back into the audible band as in V1."
            }
            Self::AmFormantPerSampleVowelCv => {
                "V2 AmFormant evaluates connected vowel_cv per sample instead of once per processing block as in V1."
            }
            Self::WavetableNyquistSuppression => {
                "V2 WavetableOscillator suppresses fundamentals at or above Nyquist instead of aliasing back into the audible band as in V1."
            }
            Self::GranularOscMonoPanNormalization => {
                "V2 GranularOsc sums its panned left/right channels as (L + R) * 0.5 for mono output (-3.01 dB centered pan law) instead of V1's direct mono grain sum."
            }
            Self::GranularOscNyquistSuppression => {
                "V2 GranularOsc suppresses periodic-source grains whose effective playback fundamental reaches or exceeds Nyquist instead of aliasing back into the audible band as in V1."
            }
            Self::GranularOscFreezePlayhead => {
                "V2 GranularOsc authored with freeze=true stops advancing its playhead across grains instead of V1's unconditional playhead advance."
            }
            Self::ExtendedPitchCvRange => {
                "V2 preserves multi-octave 1V/oct pitch CV ([-8, 8] octaves) on connected pitch inputs instead of V1's [-1, 1] saturation."
            }
        }
    }
}

/// A bounded, allocation-free part of the V1 conversion report. It reports
/// deliberate V2 DSP bug fixes and latency alignment differences while leaving
/// every authored parameter value untouched.
pub fn playback_differences(
    definition: &NodeDefinition,
) -> impl Iterator<Item = DspPlaybackDifference> {
    playback_differences_with_connections(definition, ModuleConnectionContext::default())
}

/// Like [`playback_differences`], also reporting connection-dependent DSP
/// execution differences such as connected `vowel_cv` on `VoiceSynth` / `AmFormant`
/// or connected `retrigger` on a tempo-synced global `Lfo`.
pub fn playback_differences_with_connections(
    definition: &NodeDefinition,
    connections: ModuleConnectionContext,
) -> impl Iterator<Item = DspPlaybackDifference> {
    let entries = match definition {
        NodeDefinition::Convolver(_) => [
            Some(DspPlaybackDifference::ConvolverDryAlignmentLatency),
            Some(DspPlaybackDifference::ConvolverStereoRmsAndSampleRate),
            None,
        ],
        NodeDefinition::PhaseVocoder(_) => [
            Some(DspPlaybackDifference::PhaseVocoderDryAlignmentLatency),
            Some(DspPlaybackDifference::PhaseVocoderPhaseAndFreeze),
            None,
        ],
        NodeDefinition::SpectralBlur(blur) => [
            Some(DspPlaybackDifference::SpectralBlurDryAlignmentLatency),
            blur.freeze
                .then_some(DspPlaybackDifference::SpectralBlurInitialFreezeCapture),
            None,
        ],
        NodeDefinition::GranularFx(fx) => [
            Some(DspPlaybackDifference::GranularFxCursorRelativePositionAndReset),
            fx.freeze
                .then_some(DspPlaybackDifference::GranularFxInitialFreezeCapture),
            None,
        ],
        NodeDefinition::SpatialPanner(_) => [
            Some(DspPlaybackDifference::SpatialPannerColdStartSnap),
            Some(DspPlaybackDifference::SpatialPannerSampleRateAndCv),
            None,
        ],
        NodeDefinition::Reverb(_) => [
            Some(DspPlaybackDifference::ReverbSampleRateScaledDamping),
            None,
            None,
        ],
        NodeDefinition::VoiceSynth(_) => [
            Some(DspPlaybackDifference::VoiceSynthFormantBandwidth),
            connections
                .vowel_cv_connected
                .then_some(DspPlaybackDifference::VoiceSynthMidQuantumBlockNorm),
            None,
        ],
        NodeDefinition::Lfo(lfo)
            if lfo.tempo_sync && lfo.retrigger && connections.global_retrigger_connected =>
        {
            [
                Some(DspPlaybackDifference::LfoTempoSyncExternalRetrigger),
                None,
                None,
            ]
        }
        NodeDefinition::PadSynth(_) => [
            Some(DspPlaybackDifference::PadSynthPitchScaling),
            connections
                .pitch_cv_connected
                .then_some(DspPlaybackDifference::ExtendedPitchCvRange),
            None,
        ],
        NodeDefinition::BeatDetector(_) => [
            Some(DspPlaybackDifference::BeatDetectorEnvelopeFilter),
            None,
            None,
        ],
        NodeDefinition::PitchTracker(_) => [
            Some(DspPlaybackDifference::PitchTrackerConfidenceAndGate),
            None,
            None,
        ],
        NodeDefinition::FrequencyShifter(_) => [
            Some(DspPlaybackDifference::FrequencyShifterHilbertOrder),
            None,
            None,
        ],
        NodeDefinition::FormantFilter(_) => [
            Some(DspPlaybackDifference::FormantFilterBandwidthAndCv),
            None,
            None,
        ],
        NodeDefinition::Fooglers(_) => [
            Some(DspPlaybackDifference::FooglersTriggerAndDamping),
            None,
            None,
        ],
        NodeDefinition::Euclidean(_) => [
            Some(DspPlaybackDifference::EuclideanStepOrderAndExternalGate),
            None,
            None,
        ],
        NodeDefinition::TuringMachine(tm)
            if tm.range.as_normalized().as_f32() > 0.5 || connections.clock_connected =>
        {
            [
                Some(DspPlaybackDifference::TuringMachineRangeAndExternalGate),
                None,
                None,
            ]
        }
        NodeDefinition::BodyResonance(_) => [
            Some(DspPlaybackDifference::BodyResonanceBandpassZeros),
            None,
            None,
        ],
        NodeDefinition::Compressor(_) => [
            Some(DspPlaybackDifference::CompressorSilenceEnvelopeInit),
            None,
            None,
        ],
        NodeDefinition::ShimmerReverb(_) => [
            Some(DspPlaybackDifference::ShimmerReverbPitchShifterAndSampleRate),
            None,
            None,
        ],
        NodeDefinition::BbdDelay(_) => [
            Some(DspPlaybackDifference::BbdDelayHeadroomAndReset),
            None,
            None,
        ],
        NodeDefinition::MathOscillator(math) => match math.algorithm {
            MathAlgo::Logistic => [
                Some(DspPlaybackDifference::MathOscillatorLogisticInit),
                None,
                None,
            ],
            MathAlgo::SuperSaw => [
                Some(DspPlaybackDifference::MathOscillatorSuperSawDetune),
                None,
                None,
            ],
            _ => [None, None, None],
        },
        NodeDefinition::SidOscillator(sid) => {
            let seq_len = usize::from(sid.seq_len.as_u8()).min(sid.waveform_steps.len());
            let pure_triangle = if seq_len > 0 {
                sid.waveform_steps[..seq_len]
                    .iter()
                    .any(|step| (step.as_u8() & 0xF) == 1)
            } else {
                sid.triangle && !sid.sawtooth && !sid.pulse && !sid.noise
            };
            [
                pure_triangle.then_some(DspPlaybackDifference::SidOscillatorTriangleBlamp),
                None,
                None,
            ]
        }
        NodeDefinition::Flanger(_) => [
            Some(DspPlaybackDifference::FlangerDelayLineHeadroom),
            None,
            None,
        ],
        NodeDefinition::Waveshaper(ws) => match ws.curve {
            WaveshaperCurve::Chebyshev => [
                Some(DspPlaybackDifference::WaveshaperChebyshevZeroDc),
                None,
                None,
            ],
            WaveshaperCurve::Fold => [
                Some(DspPlaybackDifference::FoldbackAnalyticalFolding),
                None,
                None,
            ],
            _ => [None, None, None],
        },
        NodeDefinition::Distortion(dist) if dist.mode == DistortionMode::Foldback => [
            Some(DspPlaybackDifference::FoldbackAnalyticalFolding),
            None,
            None,
        ],
        NodeDefinition::VocalTract(_) => [
            Some(DspPlaybackDifference::VocalTractSampleRateAndPitchSnap),
            None,
            None,
        ],
        NodeDefinition::Vocoder(voc)
            if ((voc.window_size.as_milliseconds().as_f32() * 0.001 * 192_000.0) as usize)
                > 2048 =>
        {
            [
                Some(DspPlaybackDifference::VocoderSampleRateWindow),
                None,
                None,
            ]
        }
        NodeDefinition::ReverseGateReverb(rgr) if rgr.trigger == ReverseGateTrigger::Threshold => [
            Some(DspPlaybackDifference::ReverseGateStereoRmsAndWindow),
            None,
            None,
        ],
        NodeDefinition::Noise(noise) if noise.noise_type == NoiseType::Brown => [
            Some(DspPlaybackDifference::BrownNoiseSampleRateScaling),
            None,
            None,
        ],
        NodeDefinition::MechanicalNoise(_) => [
            Some(DspPlaybackDifference::MechanicalNoiseCutoffAndKeyUp),
            None,
            None,
        ],
        NodeDefinition::KineticModulator(_) => [
            Some(DspPlaybackDifference::KineticModulatorVelocityAndIdle),
            None,
            None,
        ],
        NodeDefinition::RingMod(ring) => {
            let dsf = (ring.carrier_wave == Waveform::DsfSaw)
                .then_some(DspPlaybackDifference::RingModBandlimitedDsfSaw);
            let pitch = connections
                .pitch_cv_connected
                .then_some(DspPlaybackDifference::ExtendedPitchCvRange);
            [
                Some(DspPlaybackDifference::RingModNyquistCarrierSuppression),
                dsf,
                pitch,
            ]
        }
        NodeDefinition::SubOscillator(_) => [
            Some(DspPlaybackDifference::SubOscillatorNyquistSuppression),
            connections
                .pitch_cv_connected
                .then_some(DspPlaybackDifference::ExtendedPitchCvRange),
            None,
        ],
        NodeDefinition::AmFormant(_) => [
            Some(DspPlaybackDifference::AmFormantNyquistModulatorSuppression),
            connections
                .vowel_cv_connected
                .then_some(DspPlaybackDifference::AmFormantPerSampleVowelCv),
            connections
                .pitch_cv_connected
                .then_some(DspPlaybackDifference::ExtendedPitchCvRange),
        ],
        NodeDefinition::WavetableOscillator(_) => [
            Some(DspPlaybackDifference::WavetableNyquistSuppression),
            connections
                .pitch_cv_connected
                .then_some(DspPlaybackDifference::ExtendedPitchCvRange),
            None,
        ],
        NodeDefinition::GranularOsc(osc) => [
            Some(DspPlaybackDifference::GranularOscMonoPanNormalization),
            (osc.source != GrainSource::Noise)
                .then_some(DspPlaybackDifference::GranularOscNyquistSuppression),
            osc.freeze
                .then_some(DspPlaybackDifference::GranularOscFreezePlayhead),
        ],
        NodeDefinition::AdditiveOsc(_) | NodeDefinition::FractalOsc(_)
            if connections.pitch_cv_connected =>
        {
            [
                Some(DspPlaybackDifference::ExtendedPitchCvRange),
                None,
                None,
            ]
        }
        _ => [None, None, None],
    };
    let granular_pitch_cv = (matches!(definition, NodeDefinition::GranularOsc(_))
        && connections.pitch_cv_connected)
        .then_some(DspPlaybackDifference::ExtendedPitchCvRange);
    [entries[0], entries[1], entries[2], granular_pitch_cv]
        .into_iter()
        .flatten()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn phase2_modules_report_expected_dsp_playback_differences() {
        let convolver: NodeDefinition = serde_json::from_value(json!({
            "convolver": {
                "ir_type": "Room",
                "mix": 0.5,
                "pre_delay": 0.0,
                "decay": 0.5,
                "brightness": 0.8,
                "dynamic": 0.0
            }
        }))
        .unwrap();
        assert_eq!(
            playback_differences(&convolver).collect::<Vec<_>>(),
            vec![
                DspPlaybackDifference::ConvolverDryAlignmentLatency,
                DspPlaybackDifference::ConvolverStereoRmsAndSampleRate,
            ]
        );

        let vocoder: NodeDefinition = serde_json::from_value(json!({
            "phase_vocoder": {
                "pitch_shift": 0.0,
                "freeze": false,
                "fft_size": "Fft1024",
                "mix": 0.5
            }
        }))
        .unwrap();
        assert_eq!(
            playback_differences(&vocoder).collect::<Vec<_>>(),
            vec![
                DspPlaybackDifference::PhaseVocoderDryAlignmentLatency,
                DspPlaybackDifference::PhaseVocoderPhaseAndFreeze,
            ]
        );

        let blur_unfrozen: NodeDefinition = serde_json::from_value(json!({
            "spectral_blur": {
                "fft_size": "Fft1024",
                "blur_time": 0.4,
                "blur_freq": 0.1,
                "freeze": false,
                "mix": 0.5
            }
        }))
        .unwrap();
        assert_eq!(
            playback_differences(&blur_unfrozen).collect::<Vec<_>>(),
            vec![DspPlaybackDifference::SpectralBlurDryAlignmentLatency]
        );

        let blur_frozen: NodeDefinition = serde_json::from_value(json!({
            "spectral_blur": {
                "fft_size": "Fft1024",
                "blur_time": 0.4,
                "blur_freq": 0.1,
                "freeze": true,
                "mix": 0.5
            }
        }))
        .unwrap();
        assert_eq!(
            playback_differences(&blur_frozen).collect::<Vec<_>>(),
            vec![
                DspPlaybackDifference::SpectralBlurDryAlignmentLatency,
                DspPlaybackDifference::SpectralBlurInitialFreezeCapture,
            ]
        );

        let granular_unfrozen: NodeDefinition = serde_json::from_value(json!({
            "granular_fx": {
                "buffer": 1.0,
                "grain_size": 50.0,
                "density": 0.5,
                "position": 0.5,
                "pos_spread": 0.1,
                "pitch_spread": 0.0,
                "pan_spread": 0.5,
                "freeze": false,
                "mix": 0.5
            }
        }))
        .unwrap();
        assert_eq!(
            playback_differences(&granular_unfrozen).collect::<Vec<_>>(),
            vec![DspPlaybackDifference::GranularFxCursorRelativePositionAndReset]
        );

        let granular_frozen: NodeDefinition = serde_json::from_value(json!({
            "granular_fx": {
                "buffer": 1.0,
                "grain_size": 50.0,
                "density": 0.5,
                "position": 0.5,
                "pos_spread": 0.1,
                "pitch_spread": 0.0,
                "pan_spread": 0.5,
                "freeze": true,
                "mix": 0.5
            }
        }))
        .unwrap();
        assert_eq!(
            playback_differences(&granular_frozen).collect::<Vec<_>>(),
            vec![
                DspPlaybackDifference::GranularFxCursorRelativePositionAndReset,
                DspPlaybackDifference::GranularFxInitialFreezeCapture,
            ]
        );

        let panner: NodeDefinition = serde_json::from_value(json!({
            "spatial_panner": {
                "x": 0.0,
                "y": 0.4,
                "z": 0.0,
                "diffusion": 0.3,
                "er_level": 0.4,
                "direct_level": 1.0,
                "absorption": 0.4,
                "air_absorption": 0.1,
                "distance": 1.0
            }
        }))
        .unwrap();
        assert_eq!(
            playback_differences(&panner).collect::<Vec<_>>(),
            vec![
                DspPlaybackDifference::SpatialPannerColdStartSnap,
                DspPlaybackDifference::SpatialPannerSampleRateAndCv,
            ]
        );

        let reverb: NodeDefinition = serde_json::from_value(json!({
            "reverb": {
                "room_size": 0.5,
                "pre_delay": 0.0,
                "damping": 0.5,
                "width": 1.0,
                "mix": 0.3,
                "decay": 0.7,
                "diffusion": 0.5,
                "low_cut": 20.0
            }
        }))
        .unwrap();
        assert_eq!(
            playback_differences(&reverb).collect::<Vec<_>>(),
            vec![DspPlaybackDifference::ReverbSampleRateScaledDamping]
        );

        let voice_synth: NodeDefinition = serde_json::from_value(json!({
            "voice_synth": {
                "vowel": 0.3,
                "formant_shift": 0.5,
                "open_quotient": 0.5,
                "tilt": 0.5,
                "breathiness": 0.1,
                "vibrato_rate": 5.0,
                "vibrato_depth": 0.0,
                "unison_voices": 0.0,
                "unison_detune": 0.0,
                "unison_spread": 0.0,
                "level": 0.8
            }
        }))
        .unwrap();
        assert_eq!(
            playback_differences_with_connections(&voice_synth, ModuleConnectionContext::default())
                .collect::<Vec<_>>(),
            vec![DspPlaybackDifference::VoiceSynthFormantBandwidth]
        );
        assert_eq!(
            playback_differences_with_connections(
                &voice_synth,
                ModuleConnectionContext {
                    vowel_cv_connected: true,
                    ..Default::default()
                }
            )
            .collect::<Vec<_>>(),
            vec![
                DspPlaybackDifference::VoiceSynthFormantBandwidth,
                DspPlaybackDifference::VoiceSynthMidQuantumBlockNorm,
            ]
        );

        let synced_lfo: NodeDefinition = serde_json::from_value(json!({
            "lfo": {
                "waveform": "Sine",
                "rate": 1.0,
                "depth": 1.0,
                "phase": 0.0,
                "tempo_sync": true,
                "sync_division": 1.0,
                "retrigger": true
            }
        }))
        .unwrap();
        assert_eq!(
            playback_differences_with_connections(&synced_lfo, ModuleConnectionContext::default())
                .collect::<Vec<_>>(),
            vec![]
        );
        assert_eq!(
            playback_differences_with_connections(
                &synced_lfo,
                ModuleConnectionContext {
                    global_retrigger_connected: true,
                    ..Default::default()
                }
            )
            .collect::<Vec<_>>(),
            vec![DspPlaybackDifference::LfoTempoSyncExternalRetrigger]
        );
    }

    #[test]
    fn phase3_modules_report_expected_dsp_playback_differences() {
        let cases: &[(&str, serde_json::Value, &[DspPlaybackDifference])] = &[
            (
                "pad_synth",
                json!({"pad_synth":{"bandwidth":0.5,"tilt":0.5,"detune":0.0,"base_freq":261.63,"level":0.8}}),
                &[DspPlaybackDifference::PadSynthPitchScaling],
            ),
            (
                "beat_detector",
                json!({"beat_detector":{"sensitivity":0.5,"filter_freq":150.0,"hold_time":50.0}}),
                &[DspPlaybackDifference::BeatDetectorEnvelopeFilter],
            ),
            (
                "pitch_tracker",
                json!({"pitch_tracker":{"sensitivity":0.5,"min_freq":50.0,"max_freq":2000.0,"smoothing":0.5}}),
                &[DspPlaybackDifference::PitchTrackerConfidenceAndGate],
            ),
            (
                "frequency_shifter",
                json!({"frequency_shifter":{"shift":100.0,"mix":1.0,"mode":0.0}}),
                &[DspPlaybackDifference::FrequencyShifterHilbertOrder],
            ),
            (
                "formant_filter",
                json!({"formant_filter":{"vowel":0.3,"resonance":0.5,"cutoff":1000.0,"mix":1.0}}),
                &[DspPlaybackDifference::FormantFilterBandwidthAndCv],
            ),
            (
                "fooglers",
                json!({"fooglers":{"tap1":0.2,"tap2":0.7,"feedback":0.7,"damping":0.5,"level":0.8}}),
                &[DspPlaybackDifference::FooglersTriggerAndDamping],
            ),
            (
                "euclidean",
                json!({"euclidean":{"steps":16,"pulses":4,"rotation":0,"swing":0.0}}),
                &[DspPlaybackDifference::EuclideanStepOrderAndExternalGate],
            ),
            (
                "turing_machine",
                json!({"turing_machine":{"mutation":0.1,"range":1.0,"scale":"Chromatic","length":8}}),
                &[DspPlaybackDifference::TuringMachineRangeAndExternalGate],
            ),
            (
                "body_resonance",
                json!({"body_resonance":{"freq":400.0,"size":0.5,"bright":0.5,"resonance":0.5,"mix":0.8}}),
                &[DspPlaybackDifference::BodyResonanceBandpassZeros],
            ),
            (
                "compressor",
                json!({"compressor":{"threshold":-20.0,"ratio":4.0,"attack":5.0,"release":50.0,"makeup":0.0,"mix":1.0,"sidechain_enabled":false,"sidechain_filter":80.0}}),
                &[DspPlaybackDifference::CompressorSilenceEnvelopeInit],
            ),
            (
                "shimmer_reverb",
                json!({"shimmer_reverb":{"room_size":0.5,"decay":0.6,"damping":0.5,"pre_delay":0.0,"pitch":12.0,"shimmer":0.5,"mix":0.5}}),
                &[DspPlaybackDifference::ShimmerReverbPitchShifterAndSampleRate],
            ),
            (
                "bbd_delay",
                json!({"bbd_delay":{"time":0.25,"feedback":0.5,"tone":0.5,"wow_flutter":0.2,"clock_noise":0.1,"mix":0.5}}),
                &[DspPlaybackDifference::BbdDelayHeadroomAndReset],
            ),
            (
                "math_logistic",
                json!({"math_oscillator":{"algorithm":"Logistic","frequency":440.0,"param_a":1.0,"param_b":0.5,"param_c":0.5,"level":0.8,"glide_time":0.0}}),
                &[DspPlaybackDifference::MathOscillatorLogisticInit],
            ),
            (
                "math_supersaw",
                json!({"math_oscillator":{"algorithm":"SuperSaw","frequency":440.0,"param_a":0.5,"param_b":0.5,"param_c":0.5,"level":0.8,"glide_time":0.0}}),
                &[DspPlaybackDifference::MathOscillatorSuperSawDetune],
            ),
            (
                "math_sine_fm_unaffected",
                json!({"math_oscillator":{"algorithm":"SineFM","frequency":440.0,"param_a":0.5,"param_b":0.5,"param_c":0.5,"level":0.8,"glide_time":0.0}}),
                &[],
            ),
            (
                "flanger",
                json!({"flanger":{"rate":0.5,"depth":0.5,"feedback":0.4,"delay":5.0,"mix":0.5}}),
                &[DspPlaybackDifference::FlangerDelayLineHeadroom],
            ),
            (
                "waveshaper_chebyshev",
                json!({"waveshaper":{"curve":"Chebyshev","drive":0.5,"bias":0.0,"symmetry":0.0,"mix":1.0}}),
                &[DspPlaybackDifference::WaveshaperChebyshevZeroDc],
            ),
            (
                "waveshaper_fold",
                json!({"waveshaper":{"curve":"Fold","drive":0.5,"bias":0.0,"symmetry":0.0,"mix":1.0}}),
                &[DspPlaybackDifference::FoldbackAnalyticalFolding],
            ),
            (
                "waveshaper_softclip_unaffected",
                json!({"waveshaper":{"curve":"SoftClip","drive":0.5,"bias":0.0,"symmetry":0.0,"mix":1.0}}),
                &[],
            ),
            (
                "distortion_foldback",
                json!({"distortion":{"mode":"Foldback","drive":0.8,"tone":0.5,"mix":1.0,"bit_depth":8.0}}),
                &[DspPlaybackDifference::FoldbackAnalyticalFolding],
            ),
            (
                "distortion_tube_unaffected",
                json!({"distortion":{"mode":"Tube","drive":0.8,"tone":0.5,"mix":1.0,"bit_depth":8.0}}),
                &[],
            ),
            (
                "vocal_tract",
                json!({"vocal_tract":{"tongue":0.5,"constriction":0.5,"lips":0.5,"length":0.5,"nasality":0.0,"breathiness":0.0,"level":0.8}}),
                &[DspPlaybackDifference::VocalTractSampleRateAndPitchSnap],
            ),
            (
                "vocoder",
                json!({"vocoder":{"order":0.5,"window_size":20.0,"mix":1.0}}),
                &[DspPlaybackDifference::VocoderSampleRateWindow],
            ),
            (
                "vocoder_short_window_unaffected",
                json!({"vocoder":{"order":0.5,"window_size":5.0,"mix":1.0}}),
                &[],
            ),
            (
                "vocoder_truncating_to_2048_unaffected",
                json!({"vocoder":{"order":0.5,"window_size":10.67,"mix":1.0}}),
                &[],
            ),
            (
                "reverse_gate_reverb",
                json!({"reverse_gate_reverb":{"window":100.0,"mode":"Reverse","trigger":"Threshold","threshold":-30.0,"gate_time":30.0,"mix":0.8}}),
                &[DspPlaybackDifference::ReverseGateStereoRmsAndWindow],
            ),
            (
                "reverse_gate_reverb_periodic_unaffected",
                json!({"reverse_gate_reverb":{"window":100.0,"mode":"Reverse","trigger":"Periodic","threshold":-30.0,"gate_time":30.0,"mix":0.8}}),
                &[],
            ),
            (
                "noise_brown",
                json!({"noise":{"noise_type":"Brown","level":0.5}}),
                &[DspPlaybackDifference::BrownNoiseSampleRateScaling],
            ),
            (
                "noise_white_unaffected",
                json!({"noise":{"noise_type":"White","level":0.5}}),
                &[],
            ),
            (
                "mechanical_noise",
                json!({"mechanical_noise":{"noise_type":"KeyUp","duration":20.0,"cutoff":2000.0,"vel_sens":0.5,"level":0.5}}),
                &[DspPlaybackDifference::MechanicalNoiseCutoffAndKeyUp],
            ),
            (
                "kinetic_modulator",
                json!({"kinetic_modulator":{"curve":"CubicOut","duration":0.2,"loop_mode":"PingPong","overshoot":0.0,"bipolar":false,"retrigger":true}}),
                &[DspPlaybackDifference::KineticModulatorVelocityAndIdle],
            ),
            (
                "ring_mod_dsf_saw",
                json!({"ring_mod":{"carrier_freq":200.0,"carrier_wave":"DsfSaw","mix":1.0,"freq_ratio":0.5,"key_track":0.0}}),
                &[
                    DspPlaybackDifference::RingModNyquistCarrierSuppression,
                    DspPlaybackDifference::RingModBandlimitedDsfSaw,
                ],
            ),
            (
                "ring_mod_sine_nyquist",
                json!({"ring_mod":{"carrier_freq":200.0,"carrier_wave":"Sine","mix":1.0,"freq_ratio":0.5,"key_track":0.0}}),
                &[DspPlaybackDifference::RingModNyquistCarrierSuppression],
            ),
        ];
        for (name, value, expected) in cases {
            let def: NodeDefinition =
                serde_json::from_value(value.clone()).unwrap_or_else(|e| panic!("{name}: {e}"));
            assert_eq!(
                playback_differences(&def).collect::<Vec<_>>(),
                expected.to_vec(),
                "mismatch for {name}"
            );
        }

        let sid_tri: NodeDefinition = serde_json::from_value(json!({
            "sid_oscillator": {
                "noise_seed": 1,
                "triangle": true,
                "sawtooth": false,
                "pulse": false,
                "noise": false,
                "freq_reg": 4096,
                "track_pitch": true,
                "pw_reg": 2048,
                "test": false,
                "ring_mod": false,
                "hard_sync": false,
                "model": "Mos8580",
                "clock": "Pal",
                "quality": "Fast",
                "dc_block": false,
                "level": 0.8,
                "glide_time": 0.0,
                "seq_len": 0,
                "seq_rate": 1,
                "seq_loop": true,
                "waveform_steps": [0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0],
                "seq_freq_mask": 0,
                "frequency_steps": [0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0]
            }
        }))
        .unwrap();
        assert_eq!(
            playback_differences(&sid_tri).collect::<Vec<_>>(),
            vec![DspPlaybackDifference::SidOscillatorTriangleBlamp]
        );
        // When seq_len > 0, static waveform flags are unreachable; only active sequence steps apply.
        let sid_seq_saw_only: NodeDefinition = serde_json::from_value(json!({
            "sid_oscillator": {
                "noise_seed": 1,
                "triangle": true,
                "sawtooth": false,
                "pulse": false,
                "noise": false,
                "freq_reg": 4096,
                "track_pitch": true,
                "pw_reg": 2048,
                "test": false,
                "ring_mod": false,
                "hard_sync": false,
                "model": "Mos8580",
                "clock": "Pal",
                "quality": "Fast",
                "dc_block": false,
                "level": 0.8,
                "glide_time": 0.0,
                "seq_len": 2,
                "seq_rate": 1,
                "seq_loop": false,
                "waveform_steps": [2,4,1,0,0,0,0,0,0,0,0,0,0,0,0,0],
                "seq_freq_mask": 0,
                "frequency_steps": [0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0]
            }
        }))
        .unwrap();
        assert_eq!(
            playback_differences(&sid_seq_saw_only).collect::<Vec<_>>(),
            vec![]
        );

        let am_formant: NodeDefinition = serde_json::from_value(json!({
            "am_formant": {"vowel": 0.5, "carrier_ratio": 0.5, "depth": 0.5, "level": 0.8}
        }))
        .unwrap();
        assert_eq!(
            playback_differences_with_connections(&am_formant, ModuleConnectionContext::default())
                .collect::<Vec<_>>(),
            vec![DspPlaybackDifference::AmFormantNyquistModulatorSuppression]
        );
        assert_eq!(
            playback_differences_with_connections(
                &am_formant,
                ModuleConnectionContext {
                    vowel_cv_connected: true,
                    ..Default::default()
                }
            )
            .collect::<Vec<_>>(),
            vec![
                DspPlaybackDifference::AmFormantNyquistModulatorSuppression,
                DspPlaybackDifference::AmFormantPerSampleVowelCv,
            ]
        );
        let wavetable: NodeDefinition = serde_json::from_value(json!({
            "wavetable_oscillator": {
                "table": synth_project_v2::choices::WavetableSelect::default(),
                "position": 0.0,
                "detune": 0.0,
                "octave": 0,
                "level": 0.8,
                "glide_time": 0.0
            }
        }))
        .unwrap();
        assert_eq!(
            playback_differences_with_connections(&wavetable, ModuleConnectionContext::default())
                .collect::<Vec<_>>(),
            vec![DspPlaybackDifference::WavetableNyquistSuppression]
        );
        assert_eq!(
            playback_differences_with_connections(
                &wavetable,
                ModuleConnectionContext {
                    pitch_cv_connected: true,
                    ..Default::default()
                }
            )
            .collect::<Vec<_>>(),
            vec![
                DspPlaybackDifference::WavetableNyquistSuppression,
                DspPlaybackDifference::ExtendedPitchCvRange,
            ]
        );
        let sub_osc: NodeDefinition = serde_json::from_value(json!({
            "sub_oscillator": {"octave":"MinusOne","waveform":"Sine","level":0.8,"glide_time":0.0}
        }))
        .unwrap();
        assert_eq!(
            playback_differences_with_connections(&sub_osc, ModuleConnectionContext::default())
                .collect::<Vec<_>>(),
            vec![DspPlaybackDifference::SubOscillatorNyquistSuppression]
        );
        assert_eq!(
            playback_differences_with_connections(
                &sub_osc,
                ModuleConnectionContext {
                    pitch_cv_connected: true,
                    ..Default::default()
                }
            )
            .collect::<Vec<_>>(),
            vec![
                DspPlaybackDifference::SubOscillatorNyquistSuppression,
                DspPlaybackDifference::ExtendedPitchCvRange
            ]
        );
        let tm_low_range: NodeDefinition = serde_json::from_value(json!({
            "turing_machine": {"mutation":0.0,"range":0.5,"scale":"Chromatic","length":8}
        }))
        .unwrap();
        assert_eq!(
            playback_differences_with_connections(
                &tm_low_range,
                ModuleConnectionContext::default()
            )
            .collect::<Vec<_>>(),
            vec![]
        );
        assert_eq!(
            playback_differences_with_connections(
                &tm_low_range,
                ModuleConnectionContext {
                    clock_connected: true,
                    ..Default::default()
                }
            )
            .collect::<Vec<_>>(),
            vec![DspPlaybackDifference::TuringMachineRangeAndExternalGate]
        );
        let granular_unfrozen: NodeDefinition = serde_json::from_value(json!({
            "granular_osc": {
                "grain_size": 30.0,
                "density": 0.5,
                "position": 0.5,
                "pos_spread": 0.0,
                "pitch_spread": 0.0,
                "pan_spread": 0.0,
                "freeze": false,
                "window": "Hann",
                "source": "Saw",
                "level": 0.8,
                "glide_time": 0.0
            }
        }))
        .unwrap();
        assert_eq!(
            playback_differences_with_connections(
                &granular_unfrozen,
                ModuleConnectionContext::default()
            )
            .collect::<Vec<_>>(),
            vec![
                DspPlaybackDifference::GranularOscMonoPanNormalization,
                DspPlaybackDifference::GranularOscNyquistSuppression,
            ]
        );
        let granular_frozen: NodeDefinition = serde_json::from_value(json!({
            "granular_osc": {
                "grain_size": 30.0,
                "density": 0.5,
                "position": 0.5,
                "pos_spread": 0.0,
                "pitch_spread": 0.0,
                "pan_spread": 0.0,
                "freeze": true,
                "window": "Hann",
                "source": "Saw",
                "level": 0.8,
                "glide_time": 0.0
            }
        }))
        .unwrap();
        assert_eq!(
            playback_differences_with_connections(
                &granular_frozen,
                ModuleConnectionContext::default()
            )
            .collect::<Vec<_>>(),
            vec![
                DspPlaybackDifference::GranularOscMonoPanNormalization,
                DspPlaybackDifference::GranularOscNyquistSuppression,
                DspPlaybackDifference::GranularOscFreezePlayhead,
            ]
        );
        let granular_noise: NodeDefinition = serde_json::from_value(json!({
            "granular_osc": {
                "grain_size": 30.0,
                "density": 0.5,
                "position": 0.5,
                "pos_spread": 0.0,
                "pitch_spread": 0.0,
                "pan_spread": 0.0,
                "freeze": false,
                "window": "Hann",
                "source": "Noise",
                "level": 0.8,
                "glide_time": 0.0
            }
        }))
        .unwrap();
        assert_eq!(
            playback_differences_with_connections(
                &granular_noise,
                ModuleConnectionContext::default()
            )
            .collect::<Vec<_>>(),
            vec![DspPlaybackDifference::GranularOscMonoPanNormalization]
        );
    }
}
