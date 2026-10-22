# Phase 0B: Catalog Source Coverage and Selection Boundary

Date: 2026-10-21. Source: `064cd8bc337589ffe49dd52f625448cac4a03759`.
Status: **Source catalog enumerated; product selection pending**.

ModuleType's declared catalog, the module factory and GUI/session paths establish
V1 catalog membership. Membership is distinct from native V2 lowering support.
The registered census compares every variant/patch/template name with its CAP
entry, so a replacement at the same count cannot be hidden.

The three `ModuleType::is_visualizer` cases (Oscilloscope, LevelMeter and
SpectrumAnalyzer) are declared GUI-only by the discovery catalog and explicitly
refused by the MCP add-module bridge. SignalMonitor has separate insertion and
observation behavior; do not infer its semantics from that three-case predicate.
Other module capabilities require their own DSP/parameter/seed/fidelity consumer
before claiming complete V2 support. Existing named lowerer refusals remain.

The table below records static ModuleType references in each programmatic patch
or template source, with comments/literals excluded by the census lexer. These
are **source references**, not executed graphs, complete transitive dependencies,
a render test, module ownership or proof of converter parity. A helper call can
add content beyond these direct references. That limitation is why product
selection and actual per-item conversion/render fixtures remain 0B-07/10D work.
No catalog item is removed, silently converted or marked Verified by this pass.

The existing 68 patch IDs and twelve template member IDs stay stable. Select
Migrate/Replace/Remove/Defer explicitly for each retained/excluded product item;
a family approval must identify its member list and exceptions. Until then the
ledger records Investigating and a concrete proposed owner, rather than implying
that an unapproved smaller catalog has already passed Phase 0B.

| Capability key | Source | Direct ModuleType references (not full dependency closure) |
|---|---|---|
| `patch_acid_bass` | `crates/pertylizer/src/patches/acid_bass.rs` | `Amplifier`, `Distortion`, `Envelope`, `Filter`, `ModMatrix`, `Oscillator`, `StereoOutput` |
| `patch_aggressive_bass` | `crates/pertylizer/src/patches/aggressive_bass.rs` | `Amplifier`, `Distortion`, `Envelope`, `Filter`, `Oscillator`, `Oscilloscope`, `StereoOutput`, `SubOscillator` |
| `patch_ambient_keys` | `crates/pertylizer/src/patches/ambient_keys.rs` | `Amplifier`, `Chorus`, `Envelope`, `Filter`, `Lfo`, `Oscillator`, `Oscilloscope`, `Reverb`, `StereoOutput` |
| `patch_analog_dream_machine` | `crates/pertylizer/src/patches/analog_dream_machine.rs` | `Amplifier`, `BbdDelay`, `Compressor`, `Envelope`, `Filter`, `Flanger`, `Mixer`, `ModMatrix`, `Mseg`, `Oscillator`, `Phaser`, `StereoOutput` |
| `patch_auto_wah_bass` | `crates/pertylizer/src/patches/auto_wah_bass.rs` | `Amplifier`, `Envelope`, `EnvelopeFollower`, `Filter`, `ModMatrix`, `Oscillator`, `StereoOutput` |
| `patch_brown_drone` | `crates/pertylizer/src/patches/brown_drone.rs` | `Amplifier`, `Envelope`, `Filter`, `Lfo`, `Noise`, `Oscilloscope`, `Reverb`, `StereoOutput` |
| `patch_bytebeat_glitch` | `crates/pertylizer/src/patches/bytebeat_glitch.rs` | `Amplifier`, `Delay`, `Envelope`, `Filter`, `MathOscillator`, `Oscilloscope`, `StereoOutput` |
| `patch_chaos_drone` | `crates/pertylizer/src/patches/chaos_drone.rs` | `Amplifier`, `ChaoticOsc`, `Envelope`, `Filter`, `Lfo`, `MathOscillator`, `Oscilloscope`, `Reverb`, `StereoOutput` |
| `patch_choir` | `crates/pertylizer/src/patches/choir.rs` | `Amplifier`, `Envelope`, `Lfo`, `MidSide`, `Reverb`, `StereoOutput`, `VoiceSynth` |
| `patch_deep_space_pad` | `crates/pertylizer/src/patches/deep_space_pad.rs` | `Amplifier`, `Chorus`, `DriftGenerator`, `Envelope`, `Filter`, `Lfo`, `Mixer`, `Oscillator`, `Oscilloscope`, `Reverb`, `StereoOutput` |
| `patch_digital_chime` | `crates/pertylizer/src/patches/digital_chime.rs` | `Amplifier`, `Chorus`, `Envelope`, `Filter`, `Reverb`, `StereoOutput`, `WavetableOsc` |
| `patch_drum_hihat` | `crates/pertylizer/src/patches/drum_hihat.rs` | `Amplifier`, `Envelope`, `Filter`, `Noise`, `Oscilloscope`, `StereoOutput` |
| `patch_drum_kick` | `crates/pertylizer/src/patches/drum_kick.rs` | `Amplifier`, `Distortion`, `Envelope`, `Oscillator`, `Oscilloscope`, `StereoOutput` |
| `patch_drum_snare` | `crates/pertylizer/src/patches/drum_snare.rs` | `Amplifier`, `Envelope`, `Filter`, `Mixer`, `Noise`, `Oscillator`, `Oscilloscope`, `StereoOutput` |
| `patch_ethereal_shimmer_pad` | `crates/pertylizer/src/patches/ethereal_shimmer_pad.rs` | `AdditiveOsc`, `Amplifier`, `EnsembleChorus`, `Envelope`, `Eq`, `Filter`, `Lfo`, `MidSide`, `ShimmerReverb`, `StereoOutput` |
| `patch_euclidean_texture` | `crates/pertylizer/src/patches/euclidean_texture.rs` | `Amplifier`, `Envelope`, `Euclidean`, `Filter`, `Lfo`, `Oscillator`, `PhaseVocoder`, `RandomGates`, `ReverseGateReverb`, `StereoOutput`, `TuringMachine` |
| `patch_expressive_lead` | `crates/pertylizer/src/patches/expressive_lead.rs` | `Amplifier`, `Delay`, `Envelope`, `Filter`, `Lfo`, `ModMatrix`, `Oscillator`, `StereoOutput` |
| `patch_fluid_keys` | `crates/pertylizer/src/patches/fluid_keys.rs` | `Amplifier`, `Chorus`, `Envelope`, `Filter`, `ModMatrix`, `Oscillator`, `StereoOutput` |
| `patch_fluid_pad` | `crates/pertylizer/src/patches/fluid_pad.rs` | `Amplifier`, `Envelope`, `Filter`, `Lfo`, `ModMatrix`, `Oscillator`, `Reverb`, `StereoOutput` |
| `patch_fm_bell` | `crates/pertylizer/src/patches/fm_bell.rs` | `Amplifier`, `Envelope`, `Oscillator`, `Oscilloscope`, `Reverb`, `StereoOutput` |
| `patch_fof_choir` | `crates/pertylizer/src/patches/fof_choir.rs` | `Amplifier`, `Envelope`, `Fof`, `Lfo`, `MidSide`, `Reverb`, `StereoOutput` |
| `patch_formant_voice` | `crates/pertylizer/src/patches/formant_voice.rs` | `Amplifier`, `Chorus`, `Envelope`, `Filter`, `Lfo`, `MathOscillator`, `Oscilloscope`, `Reverb`, `StereoOutput` |
| `patch_fractal_cosmos` | `crates/pertylizer/src/patches/fractal_cosmos.rs` | `Amplifier`, `Chorus`, `Delay`, `Envelope`, `Filter`, `FractalOsc`, `Lfo`, `Reverb`, `StereoOutput` |
| `patch_glitch_pad` | `crates/pertylizer/src/patches/glitch_pad.rs` | `Amplifier`, `Envelope`, `Filter`, `Lfo`, `ModMatrix`, `Oscillator`, `StereoOutput`, `Waveshaper` |
| `patch_grand_piano` | `crates/pertylizer/src/patches/grand_piano.rs` | `Amplifier`, `Envelope`, `Filter`, `KeyboardPanner`, `Mixer`, `Noise`, `Oscillator`, `StereoOutput`, `SubOscillator` |
| `patch_granular_cathedral` | `crates/pertylizer/src/patches/granular_cathedral.rs` | `Amplifier`, `Convolver`, `Envelope`, `Filter`, `GranularFx`, `GranularOsc`, `Lfo`, `Limiter`, `SpectralBlur`, `StereoOutput` |
| `patch_granular_storm` | `crates/pertylizer/src/patches/granular_storm.rs` | `Amplifier`, `Compressor`, `Envelope`, `Filter`, `GranularFx`, `GranularOsc`, `Lfo`, `MidSide`, `Phaser`, `StereoOutput` |
| `patch_harmonic_lead` | `crates/pertylizer/src/patches/harmonic_lead.rs` | `Amplifier`, `Delay`, `Envelope`, `Filter`, `StereoOutput`, `WavetableOsc` |
| `patch_hybrid_resonator` | `crates/pertylizer/src/patches/hybrid_resonator.rs` | `Amplifier`, `BodyResonance`, `Envelope`, `Filter`, `KeyboardPanner`, `Lfo`, `MathOscillator`, `Mixer`, `Noise`, `Oscillator`, `RingMod`, `StereoOutput`, `SubOscillator`, `WavetableOsc` |
| `patch_karplus_guitar` | `crates/pertylizer/src/patches/karplus_guitar.rs` | `Amplifier`, `Chorus`, `Envelope`, `MathOscillator`, `Oscilloscope`, `Reverb`, `StereoOutput` |
| `patch_kinetic_pad` | `crates/pertylizer/src/patches/kinetic_pad.rs` | `Amplifier`, `Envelope`, `Filter`, `KineticModulator`, `Mixer`, `ModMatrix`, `Oscillator`, `StereoOutput` |
| `patch_kinetic_pluck` | `crates/pertylizer/src/patches/kinetic_pluck.rs` | `Amplifier`, `Envelope`, `Filter`, `KineticModulator`, `ModMatrix`, `Oscillator`, `StereoOutput` |
| `patch_la_synth_pluck` | `crates/pertylizer/src/patches/la_synth_pluck.rs` | `Amplifier`, `Envelope`, `Filter`, `LaSynth`, `Lfo`, `Oscillator`, `Reverb`, `StereoOutput` |
| `patch_metallic_bell` | `crates/pertylizer/src/patches/metallic_bell.rs` | `Amplifier`, `Envelope`, `Filter`, `Reverb`, `RingMod`, `StereoOutput`, `WavetableOsc` |
| `patch_moog_resonant_sweep` | `crates/pertylizer/src/patches/moog_resonant_sweep.rs` | `Amplifier`, `Chorus`, `Envelope`, `Filter`, `Lfo`, `Mixer`, `Oscillator`, `Reverb`, `StereoOutput`, `SubOscillator` |
| `patch_mseg_crystal_lead` | `crates/pertylizer/src/patches/mseg_crystal_lead.rs` | `AdditiveOsc`, `Amplifier`, `BbdDelay`, `Compressor`, `Envelope`, `Filter`, `Flanger`, `Mixer`, `Mseg`, `Oscillator`, `StereoOutput` |
| `patch_noise_sweep` | `crates/pertylizer/src/patches/noise_sweep.rs` | `Amplifier`, `Distortion`, `Envelope`, `Filter`, `Lfo`, `Noise`, `Oscilloscope`, `Reverb`, `StereoOutput` |
| `patch_pitch_following_drone` | `crates/pertylizer/src/patches/pitch_following_drone.rs` | `Amplifier`, `EnsembleChorus`, `Envelope`, `Filter`, `GranularOsc`, `Mixer`, `ModalResonator`, `Oscillator`, `PitchTracker`, `StereoOutput` |
| `patch_pluck_synth` | `crates/pertylizer/src/patches/pluck_synth.rs` | `Amplifier`, `Delay`, `Envelope`, `Filter`, `Oscillator`, `Oscilloscope`, `StereoOutput` |
| `patch_punchy_stab` | `crates/pertylizer/src/patches/punchy_stab.rs` | `Amplifier`, `Distortion`, `Envelope`, `Filter`, `Oscillator`, `Oscilloscope`, `StereoOutput` |
| `patch_pwm_epiano` | `crates/pertylizer/src/patches/pwm_epiano.rs` | `Amplifier`, `Chorus`, `Envelope`, `Filter`, `ModMatrix`, `Reverb`, `StereoOutput`, `WavetableOsc` |
| `patch_resonant_percussion` | `crates/pertylizer/src/patches/resonant_percussion.rs` | `Amplifier`, `Envelope`, `Eq`, `MechanicalNoise`, `Mixer`, `ModalResonator`, `Noise`, `ReverseGateReverb`, `StereoOutput` |
| `patch_ring_mod_drone` | `crates/pertylizer/src/patches/ring_mod_drone.rs` | `Amplifier`, `Envelope`, `Filter`, `Lfo`, `Oscillator`, `Reverb`, `RingMod`, `StereoOutput` |
| `patch_satb_alto` | `crates/pertylizer/src/patches/satb_alto.rs` | `Amplifier`, `Envelope`, `Lfo`, `Reverb`, `StereoOutput`, `VocalTract` |
| `patch_satb_bass` | `crates/pertylizer/src/patches/satb_bass.rs` | `Amplifier`, `Envelope`, `Lfo`, `Reverb`, `StereoOutput`, `VocalTract` |
| `patch_satb_soprano` | `crates/pertylizer/src/patches/satb_soprano.rs` | `Amplifier`, `Envelope`, `Lfo`, `Reverb`, `StereoOutput`, `VocalTract` |
| `patch_satb_tenor` | `crates/pertylizer/src/patches/satb_tenor.rs` | `Amplifier`, `Envelope`, `Lfo`, `Reverb`, `StereoOutput`, `VocalTract` |
| `patch_screamer_lead` | `crates/pertylizer/src/patches/screamer_lead.rs` | `Amplifier`, `Envelope`, `Filter`, `ModMatrix`, `Oscillator`, `StereoOutput`, `TiltEq` |
| `patch_shepard_riser` | `crates/pertylizer/src/patches/shepard_riser.rs` | `Amplifier`, `Envelope`, `Filter`, `Lfo`, `MathOscillator`, `Oscilloscope`, `StereoOutput` |
| `patch_solo_voice` | `crates/pertylizer/src/patches/solo_voice.rs` | `Amplifier`, `Envelope`, `Reverb`, `StereoOutput`, `VoiceSynth` |
| `patch_spacey_bass` | `crates/pertylizer/src/patches/spacey_bass.rs` | `Amplifier`, `Envelope`, `Filter`, `Lfo`, `Oscillator`, `StereoOutput` |
| `patch_spectral_drone` | `crates/pertylizer/src/patches/spectral_drone.rs` | `Amplifier`, `ChaoticOsc`, `Envelope`, `Filter`, `FrequencyShifter`, `Mixer`, `Oscillator`, `Reverb`, `StereoOutput` |
| `patch_spectral_freeze_pad` | `crates/pertylizer/src/patches/spectral_freeze_pad.rs` | `AdditiveOsc`, `Amplifier`, `CrossoverSplitter`, `Envelope`, `Filter`, `Limiter`, `PhaseVocoder`, `ShimmerReverb`, `SpectralBlur`, `StereoOutput` |
| `patch_stereo_unison_pad` | `crates/pertylizer/src/patches/stereo_unison_pad.rs` | `Amplifier`, `Envelope`, `Lfo`, `MidSide`, `Oscillator`, `Reverb`, `StereoOutput` |
| `patch_string_ensemble` | `crates/pertylizer/src/patches/string_ensemble.rs` | `Amplifier`, `Chorus`, `Envelope`, `Filter`, `Lfo`, `MathOscillator`, `Mixer`, `Oscillator`, `Oscilloscope`, `Reverb`, `StereoOutput`, `Univibe` |
| `patch_sub_bass` | `crates/pertylizer/src/patches/sub_bass.rs` | `Amplifier`, `Distortion`, `Envelope`, `Filter`, `Oscillator`, `Oscilloscope`, `StereoOutput`, `SubOscillator` |
| `patch_unison_pwm_strings` | `crates/pertylizer/src/patches/unison_pwm_strings.rs` | `Amplifier`, `Chorus`, `Envelope`, `Filter`, `Lfo`, `ModMatrix`, `Oscillator`, `Reverb`, `StereoOutput` |
| `patch_unison_supersaw` | `crates/pertylizer/src/patches/unison_supersaw.rs` | `Amplifier`, `Chorus`, `Envelope`, `Filter`, `ModMatrix`, `Oscillator`, `StereoOutput` |
| `patch_unison_sync_lead` | `crates/pertylizer/src/patches/unison_sync_lead.rs` | `Amplifier`, `Envelope`, `Filter`, `ModMatrix`, `Oscillator`, `StereoOutput`, `Waveshaper` |
| `patch_vector_pad` | `crates/pertylizer/src/patches/vector_pad.rs` | `Amplifier`, `Envelope`, `Filter`, `Lfo`, `Oscillator`, `Reverb`, `StereoOutput`, `VectorMixer` |
| `patch_velocity_pad` | `crates/pertylizer/src/patches/velocity_pad.rs` | `Amplifier`, `Envelope`, `Filter`, `Lfo`, `ModMatrix`, `Oscillator`, `StereoOutput` |
| `patch_vintage_electric_piano` | `crates/pertylizer/src/patches/vintage_electric_piano.rs` | `Amplifier`, `BbdDelay`, `Compressor`, `Convolver`, `EnsembleChorus`, `Envelope`, `Eq`, `Filter`, `MechanicalNoise`, `Mixer`, `Oscillator`, `StereoOutput` |
| `patch_vintage_lead` | `crates/pertylizer/src/patches/vintage_lead.rs` | `Amplifier`, `Delay`, `DriftGenerator`, `Envelope`, `Filter`, `Lfo`, `Mixer`, `Oscillator`, `Oscilloscope`, `StereoOutput` |
| `patch_vocal_pad` | `crates/pertylizer/src/patches/vocal_pad.rs` | `Amplifier`, `Envelope`, `Filter`, `FormantFilter`, `Lfo`, `Reverb`, `StereoOutput`, `WavetableOsc` |
| `patch_vocal_tract` | `crates/pertylizer/src/patches/vocal_tract.rs` | `Amplifier`, `Envelope`, `Lfo`, `Reverb`, `StereoOutput`, `VocalTract` |
| `patch_warm_evolving` | `crates/pertylizer/src/patches/warm_evolving.rs` | `Amplifier`, `Envelope`, `Filter`, `Lfo`, `Reverb`, `StereoOutput`, `WavetableOsc` |
| `patch_wave_folder_bass` | `crates/pertylizer/src/patches/wave_folder_bass.rs` | `Amplifier`, `Distortion`, `Envelope`, `Filter`, `MathOscillator`, `Oscilloscope`, `StereoOutput` |
| `patch_waveshaper_lead` | `crates/pertylizer/src/patches/waveshaper_lead.rs` | `Amplifier`, `Envelope`, `Filter`, `ModMatrix`, `Oscillator`, `StereoOutput`, `Waveshaper` |
| `template::am_synthesis` | `crates/pertylizer/src/group_templates/am_synthesis.rs` | `Amplifier`, `Envelope`, `Oscillator`, `RingMod` |
| `template::basic_synth_voice` | `crates/pertylizer/src/group_templates/basic_synth_voice.rs` | `Amplifier`, `Envelope`, `Filter`, `Oscillator` |
| `template::chorus_reverb` | `crates/pertylizer/src/group_templates/chorus_reverb.rs` | `Chorus`, `Reverb` |
| `template::delay_reverb` | `crates/pertylizer/src/group_templates/delay_reverb.rs` | `Delay`, `Reverb` |
| `template::distortion_eq` | `crates/pertylizer/src/group_templates/distortion_eq.rs` | `Distortion`, `Eq` |
| `template::dual_envelope` | `crates/pertylizer/src/group_templates/dual_envelope.rs` | `Envelope` |
| `template::dual_oscillator_voice` | `crates/pertylizer/src/group_templates/dual_oscillator_voice.rs` | `Amplifier`, `Envelope`, `Filter`, `Mixer`, `Oscillator` |
| `template::filter_sweep` | `crates/pertylizer/src/group_templates/filter_sweep.rs` | `Envelope`, `Filter` |
| `template::fm_pair` | `crates/pertylizer/src/group_templates/fm_pair.rs` | `Amplifier`, `Envelope`, `Oscillator` |
| `template::slow_modulation` | `crates/pertylizer/src/group_templates/slow_modulation.rs` | `Lfo` |
| `template::subtractive_101` | `crates/pertylizer/src/group_templates/subtractive_101.rs` | `Amplifier`, `Envelope`, `Filter`, `Oscillator`, `StereoOutput` |
| `template::vibrato_lfo` | `crates/pertylizer/src/group_templates/vibrato_lfo.rs` | `Lfo` |
