//! Real V1 values, independently read back from typed canonical configurations.
use serde::{Serialize, de::DeserializeOwned};
use serde_json::json;
use synth_core::{ModuleParam, params::*};
use synth_project_v2::{
    authoring::native_parameters::{NativeParameterError, convert_native_parameters},
    graph::NodeDefinition,
    identity::NodeId,
};

#[path = "support/legacy_module_oracle.rs"]
mod legacy_module_oracle;
use legacy_module_oracle::{KINDS, Legacy};
fn owner() -> NodeId {
    NodeId::try_from(9_u64).unwrap()
}
fn matrix_value_source(
    parameters: Option<&str>,
) -> std::sync::Arc<synth_project_v2::conversion::source::SourceDocument> {
    use synth_project_v2::{conversion::source::*, format::FormatReadLimits};
    let member = parameters
        .map(|raw| format!(",\"parameters\":{raw}"))
        .unwrap_or_default();
    std::sync::Arc::new(SourceDocument::decode(std::sync::Arc::from(format!(r#"{{"file_type":"project","version":"1.1","patch":{{"modules":[{{"id":"env-6","type":"envelope"}},{{"id":"env-5","type":"envelope"}},{{"id":"flt-8","type":"filter"}},{{"id":"flt-7","type":"filter"}},{{"id":"mmx-1","type":"mod_matrix"{member}}}]}}}}"#)),SourceLimits {
        envelope:FormatReadLimits::DEFAULT,values:JsonValueCount::new(1000),pointer_bytes:JsonPointerBytes::new(100_000),
    }).unwrap())
}

#[test]
fn matrix_source_role_replay_matches_actual_constructors_and_numeric_setters() {
    use synth_project_v2::{
        authoring::saved_modules::SavedModuleCount,
        conversion::{catalogue::Catalogue, matrix::*, source::JsonPointer},
        format::LegacyProjectVersion,
    };
    let catalogue = Catalogue::builtin().unwrap();
    let module = catalogue
        .module(LegacyProjectVersion::V1_1, ModuleType::ModMatrix)
        .unwrap();
    let descriptor = Legacy::new(ModuleType::ModMatrix).descriptor();
    let mut checked = 0;
    for parameter in descriptor.parameters {
        for (raw, scalar) in [
            ("-1.5", -1.5),
            ("4.75", 4.75),
            ("true", 1.0),
            ("1e39", f32::INFINITY),
        ] {
            let object = format!(
                "{{{}:{raw}}}",
                serde_json::to_string(&parameter.type_id).unwrap()
            );
            let source = matrix_value_source(Some(&object));
            let census = MatrixReferenceCensus::capture(
                source,
                JsonPointer::parse("/patch".into()).unwrap(),
                SavedModuleCount::new(5),
            )
            .unwrap();
            let values = census
                .prepare_values(
                    JsonPointer::parse("/patch/modules/4".into()).unwrap(),
                    module,
                )
                .unwrap();
            let mut actual = Legacy::new(ModuleType::ModMatrix);
            actual.set(parameter.id.with_f32(scalar));
            assert_eq!(
                serde_json::to_string(values.values()).unwrap(),
                serde_json::to_string(&actual.params()).unwrap(),
                "{} {raw}",
                parameter.type_id
            );
            assert_eq!(values.values().len(), 65);
            assert_eq!(values.events().len(), 1);
            assert_eq!(
                values.events()[0].disposition(),
                MatrixValueDisposition::Applied
            );
            checked += 1;
        }
    }
    assert_eq!(checked, 260);
}

fn grid_matrix_values(
    version: &str,
    body: &str,
    bound: usize,
) -> Result<
    synth_project_v2::conversion::matrix::PreparedMatrixValues,
    synth_project_v2::conversion::matrix::MatrixValueError,
> {
    use synth_project_v2::{
        authoring::saved_mod_pool::LegacyModParameterCount,
        conversion::{
            catalogue::Catalogue, matrix::prepare_mod_grid_matrix_values,
            parameter_object::ModGridParameterLimits, project::SourceRecordFieldCount, source::*,
        },
        format::FormatReadLimits,
    };
    let source = std::sync::Arc::new(
        SourceDocument::decode(
            std::sync::Arc::from(format!(
                r#"{{"file_type":"project","version":"{version}","node":{body}}}"#
            )),
            SourceLimits {
                envelope: FormatReadLimits::DEFAULT,
                values: JsonValueCount::new(1000),
                pointer_bytes: JsonPointerBytes::new(100_000),
            },
        )
        .unwrap(),
    );
    let catalogue = Catalogue::builtin().unwrap();
    let module = catalogue
        .module(source.version(), ModuleType::ModMatrix)
        .unwrap();
    prepare_mod_grid_matrix_values(
        source,
        JsonPointer::parse("/node".into()).unwrap(),
        module,
        ModGridParameterLimits {
            fields: SourceRecordFieldCount::new(100),
            entries: LegacyModParameterCount::new(bound),
        },
    )
}

#[test]
fn hosted_matrix_numeric_roles_match_actual_factory_setters_in_both_versions() {
    use synth_project_v2::conversion::matrix::MatrixValueDisposition;
    let descriptor = Legacy::new(ModuleType::ModMatrix).descriptor();
    for version in ["1.0", "1.1"] {
        for parameter in &descriptor.parameters {
            for raw in ["-1.5", "0", "0.5", "0.5000001", "4.75", "1e-50", "1e39"] {
                let body = format!(
                    r#"{{"module_type":"mod_matrix","params":{{{}:{raw}}}}}"#,
                    serde_json::to_string(&parameter.type_id).unwrap()
                );
                let values = grid_matrix_values(version, &body, 65).unwrap();
                let mut actual = Legacy::new(ModuleType::ModMatrix);
                let decoded = serde_json::from_str::<f32>(raw);
                if let Ok(scalar) = &decoded {
                    actual.set(parameter.id.with_f32(*scalar));
                }
                assert_eq!(
                    serde_json::to_string(values.values()).unwrap(),
                    serde_json::to_string(&actual.params()).unwrap(),
                    "{version} {} {raw}",
                    parameter.type_id
                );
                assert_eq!(values.values().len(), 65);
                assert_eq!(values.events().len(), 1);
                assert_eq!(
                    values.events()[0].disposition(),
                    if decoded.is_ok() {
                        MatrixValueDisposition::Applied
                    } else {
                        MatrixValueDisposition::DeclaredDefault
                    }
                );
                assert!(values.events()[0].reference_interpretation().is_none());
            }
        }
    }
}

#[test]
fn hosted_matrix_profile_bounds_raw_input_and_never_imports_patch_aliases_or_programs() {
    use synth_project_v2::conversion::{matrix::*, parameter_object::ParameterObjectError};
    for version in ["1.0", "1.1"] {
        for body in [
            r#"{"module_type":"mod_matrix"}"#,
            r#"["mod_matrix"]"#,
            r#"{"module_type":"mod_matrix","params":null}"#,
            r#"{"module_type":"mod_matrix","params":{"SLOT_1_AMOUNT":0.75}}"#,
            r#"{"module_type":"mod_matrix","params":{"slot_1_amount":true}}"#,
            r#"{"module_type":"mod_matrix","params":{"slot_1_amount":"0.75"}}"#,
            r#"{"module_type":"mod_matrix","params":{"slot_1_source":"env2"}}"#,
            r#"{"module_type":"mod_matrix","params":{"slot_1_source":{"sample_id":1}}}"#,
            r#"{"module_type":"mod_matrix","params":{},"scripts":{"1":"out = 0.5"}}"#,
        ] {
            let values = grid_matrix_values(version, body, 65).unwrap();
            assert_eq!(
                serde_json::to_string(values.values()).unwrap(),
                serde_json::to_string(&Legacy::new(ModuleType::ModMatrix).params()).unwrap(),
                "{body}"
            );
            let programs = values.prepare_programs().unwrap();
            assert!(programs.programs().is_empty());
            assert!(programs.diagnostics().is_empty());
        }
        for params in [r#"{"unknown":0}"#, "[0]"] {
            let body = format!(r#"{{"module_type":"mod_matrix","params":{params}}}"#);
            assert!(matches!(
                grid_matrix_values(version, &body, 0),
                Err(MatrixValueError::ModGrid(ParameterObjectError::Limit))
            ));
        }
        assert!(matches!(
            grid_matrix_values(version, r#"{"module_type":"lfo","params":{}}"#, 65),
            Err(MatrixValueError::ModGrid(ParameterObjectError::Location))
        ));
    }
}

#[test]
fn matrix_source_defaults_alias_order_foreign_ids_and_context_failures_are_explicit() {
    use synth_project_v2::{
        authoring::saved_modules::SavedModuleCount,
        conversion::{catalogue::Catalogue, matrix::*, source::JsonPointer},
        format::LegacyProjectVersion,
    };
    let catalogue = Catalogue::builtin().unwrap();
    let module = catalogue
        .module(LegacyProjectVersion::V1_1, ModuleType::ModMatrix)
        .unwrap();
    for (raw, expected) in [
        (None, MatrixObjectDisposition::Missing),
        (Some("null"), MatrixObjectDisposition::Invalid),
        (Some("{}"), MatrixObjectDisposition::Present),
    ] {
        let source = matrix_value_source(raw);
        let census = MatrixReferenceCensus::capture(
            source,
            JsonPointer::parse("/patch".into()).unwrap(),
            SavedModuleCount::new(5),
        )
        .unwrap();
        let values = census
            .prepare_values(
                JsonPointer::parse("/patch/modules/4".into()).unwrap(),
                module,
            )
            .unwrap();
        assert_eq!(values.object_disposition(), expected);
        assert!(values.events().is_empty());
        assert_eq!(
            serde_json::to_string(values.values()).unwrap(),
            serde_json::to_string(&Legacy::new(ModuleType::ModMatrix).params()).unwrap()
        );
    }
    let source = matrix_value_source(Some(
        r#"{"SLOT_1_AMOUNT":0.75,"slot_1_amount":null,"slot_1_source":{"sample_id":18446744073709551615},"unknown":true}"#,
    ));
    let census = MatrixReferenceCensus::capture(
        source.clone(),
        JsonPointer::parse("/patch".into()).unwrap(),
        SavedModuleCount::new(5),
    )
    .unwrap();
    let values = census
        .prepare_values(
            JsonPointer::parse("/patch/modules/4".into()).unwrap(),
            module,
        )
        .unwrap();
    assert!(std::sync::Arc::ptr_eq(values.source(), &source));
    assert!(values.events()[0].shadowed());
    assert_eq!(
        values.events()[1].disposition(),
        MatrixValueDisposition::DeclaredDefault
    );
    assert!(values.events()[1].failure().is_some());
    assert_eq!(
        values.events()[2].disposition(),
        MatrixValueDisposition::ForeignSampleIdentity
    );
    let Param::Sampler(SamplerParam::SampleSelect(id)) = values.events()[2].requested().unwrap()
    else {
        panic!("exact foreign identity")
    };
    assert_eq!(id.as_u64(), u64::MAX);
    assert_eq!(
        values.events()[3].disposition(),
        MatrixValueDisposition::UnknownField
    );
    assert_eq!(
        serde_json::to_string(values.values()).unwrap(),
        serde_json::to_string(&Legacy::new(ModuleType::ModMatrix).params()).unwrap()
    );
    assert!(matches!(
        census.prepare_values(
            JsonPointer::parse("/patch/modules/0".into()).unwrap(),
            module
        ),
        Err(MatrixValueError::SourceContext)
    ));
    assert!(matches!(
        census.prepare_values(
            JsonPointer::parse("/patch/modules/4".into()).unwrap(),
            catalogue
                .module(LegacyProjectVersion::V1_0, ModuleType::ModMatrix)
                .unwrap()
        ),
        Err(MatrixValueError::SourceContext)
    ));
}
/// Refuse any normalization by the reverse reader itself. In particular a
/// normalized V1 wrapper must not hide a mistaken larger canonical value.
fn exact<T: Serialize + DeserializeOwned>(value: impl Serialize) -> T {
    let source = serde_json::to_value(value).unwrap();
    let result: T = serde_json::from_value(source.clone()).unwrap();
    assert_eq!(
        serde_json::to_string(&serde_json::to_value(&result).unwrap()).unwrap(),
        serde_json::to_string(&source).unwrap()
    );
    result
}
/// Independent concrete field reads: no forward table or field inventory.
fn read(configuration: &NodeDefinition) -> Vec<Param> {
    match configuration {
        NodeDefinition::LevelMeter(v) => vec![Param::LevelMeter(LevelMeterParam::PeakHold(exact(
            v.peak_hold,
        )))],
        NodeDefinition::Oscilloscope(v) => vec![
            Param::Oscilloscope(OscilloscopeParam::Time(exact(v.time_scale))),
            Param::Oscilloscope(OscilloscopeParam::Gain(exact(v.gain))),
            Param::Oscilloscope(OscilloscopeParam::Trigger(exact(v.trigger_level))),
            Param::Oscilloscope(OscilloscopeParam::Frozen(v.initially_frozen)),
        ],
        NodeDefinition::SignalMonitor(v) => vec![
            Param::SignalMonitor(SignalMonitorParam::Time(exact(v.time_scale))),
            Param::SignalMonitor(SignalMonitorParam::Gain(exact(v.gain))),
            Param::SignalMonitor(SignalMonitorParam::Trigger(exact(v.trigger_level))),
            Param::SignalMonitor(SignalMonitorParam::Frozen(v.initially_frozen)),
        ],
        NodeDefinition::SpectrumAnalyzer(v) => vec![Param::SpectrumAnalyzer(
            SpectrumAnalyzerParam::Gain(exact(v.gain)),
        )],

        NodeDefinition::Amplifier(v) => vec![
            Param::Amplifier(AmplifierParam::Level(exact(v.level))),
            Param::Amplifier(AmplifierParam::Pan(exact(v.pan))),
            Param::Amplifier(AmplifierParam::CvBipolar(v.cv_bipolar)),
        ],
        NodeDefinition::AudioInput(v) => {
            vec![Param::Amplifier(AmplifierParam::Level(exact(v.level)))]
        }
        NodeDefinition::Envelope(v) => vec![
            Param::Envelope(EnvelopeParam::Attack(exact(v.attack))),
            Param::Envelope(EnvelopeParam::Decay(exact(v.decay))),
            Param::Envelope(EnvelopeParam::Sustain(exact(v.sustain))),
            Param::Envelope(EnvelopeParam::Release(exact(v.release))),
            Param::Envelope(EnvelopeParam::TimeScale(exact(v.time_scale))),
            Param::Envelope(EnvelopeParam::VelocitySensitivity(exact(
                v.velocity_sensitivity,
            ))),
            Param::Envelope(EnvelopeParam::AttackCurve(exact(v.attack_curve))),
            Param::Envelope(EnvelopeParam::DecayCurve(exact(v.decay_curve))),
            Param::Envelope(EnvelopeParam::ReleaseCurve(exact(v.release_curve))),
        ],
        NodeDefinition::Filter(v) => vec![
            Param::Filter(FilterParam::Mode(v.mode)),
            Param::Filter(FilterParam::Cutoff(exact(v.cutoff))),
            Param::Filter(FilterParam::Resonance(exact(v.resonance))),
            Param::Filter(FilterParam::KeyTracking(exact(v.key_tracking))),
            Param::Filter(FilterParam::Drive(exact(v.drive))),
            Param::Filter(FilterParam::EnvAmount(exact(v.envelope_amount))),
            Param::Filter(FilterParam::CutoffMod(exact(v.cutoff_mod))),
            Param::Filter(FilterParam::Model(v.model)),
            Param::Filter(FilterParam::Morph(exact(v.morph))),
        ],
        NodeDefinition::Lfo(v) => vec![
            Param::Lfo(LfoParam::Waveform(v.waveform)),
            Param::Lfo(LfoParam::Rate(exact(v.rate))),
            Param::Lfo(LfoParam::Depth(exact(v.depth))),
            Param::Lfo(LfoParam::Phase(exact(v.phase))),
            Param::Lfo(LfoParam::TempoSync(v.tempo_sync)),
            Param::Lfo(LfoParam::SyncDivision(exact(v.sync_division))),
            Param::Lfo(LfoParam::Retrigger(v.retrigger)),
        ],
        NodeDefinition::Noise(v) => vec![
            Param::Noise(NoiseParam::Type(v.noise_type)),
            Param::Noise(NoiseParam::Level(exact(v.level))),
        ],
        NodeDefinition::Oscillator(v) => vec![
            Param::Oscillator(OscillatorParam::Waveform(v.waveform)),
            Param::Oscillator(OscillatorParam::Frequency(exact(v.frequency))),
            Param::Oscillator(OscillatorParam::Detune(exact(v.detune))),
            Param::Oscillator(OscillatorParam::Octave(exact(v.octave))),
            Param::Oscillator(OscillatorParam::PulseWidth(exact(v.pulse_width))),
            Param::Oscillator(OscillatorParam::Level(exact(v.level))),
            Param::Oscillator(OscillatorParam::Phase(exact(v.phase))),
            Param::Oscillator(OscillatorParam::FmMode(v.fm_mode)),
            Param::Oscillator(OscillatorParam::FmAmount(exact(v.fm_amount))),
            Param::Oscillator(OscillatorParam::UnisonVoices(exact(v.unison_voices))),
            Param::Oscillator(OscillatorParam::UnisonDetune(exact(v.unison_detune))),
            Param::Oscillator(OscillatorParam::UnisonSpread(exact(v.unison_spread))),
            Param::Oscillator(OscillatorParam::UnisonPhaseRandom(exact(
                v.unison_phase_random,
            ))),
            Param::Oscillator(OscillatorParam::CrossModAmount(exact(v.cross_mod_amount))),
            Param::Oscillator(OscillatorParam::AntiAlias(v.anti_alias)),
            Param::Oscillator(OscillatorParam::GlideTime(exact(v.glide_time))),
        ],
        NodeDefinition::WavetableOscillator(v) => vec![
            Param::WavetableOsc(WavetableParam::Table(v.table)),
            Param::WavetableOsc(WavetableParam::Position(exact(v.position))),
            Param::WavetableOsc(WavetableParam::Detune(exact(v.detune))),
            Param::WavetableOsc(WavetableParam::Octave(v.octave)),
            Param::WavetableOsc(WavetableParam::Level(exact(v.level))),
            Param::WavetableOsc(WavetableParam::GlideTime(exact(v.glide_time))),
        ],
        NodeDefinition::Chorus(v) => vec![
            Param::Chorus(ChorusParam::Rate(exact(v.rate))),
            Param::Chorus(ChorusParam::Depth(exact(v.depth))),
            Param::Chorus(ChorusParam::Mix(exact(v.mix))),
            Param::Chorus(ChorusParam::Voices(exact(v.voices))),
        ],
        NodeDefinition::Compressor(v) => vec![
            Param::Compressor(CompressorParam::Threshold(exact(v.threshold))),
            Param::Compressor(CompressorParam::Ratio(exact(v.ratio))),
            Param::Compressor(CompressorParam::Attack(exact(v.attack))),
            Param::Compressor(CompressorParam::Release(exact(v.release))),
            Param::Compressor(CompressorParam::Makeup(exact(v.makeup))),
            Param::Compressor(CompressorParam::Mix(exact(v.mix))),
            Param::Compressor(CompressorParam::SidechainEnabled(v.sidechain_enabled)),
            Param::Compressor(CompressorParam::SidechainFilter(exact(v.sidechain_filter))),
        ],
        NodeDefinition::Delay(v) => vec![
            Param::Delay(DelayParam::Mode(v.mode)),
            Param::Delay(DelayParam::TimeLeft(exact(v.time_left))),
            Param::Delay(DelayParam::TimeRight(exact(v.time_right))),
            Param::Delay(DelayParam::Feedback(exact(v.feedback))),
            Param::Delay(DelayParam::Mix(exact(v.mix))),
            Param::Delay(DelayParam::Damping(exact(v.high_cut_position))),
            Param::Delay(DelayParam::TempoSync(v.tempo_sync)),
            Param::Delay(DelayParam::SyncDivision(exact(v.sync_division))),
        ],
        NodeDefinition::Waveshaper(x) => vec![
            Param::Waveshaper(WaveshaperParam::Curve(x.curve)),
            Param::Waveshaper(WaveshaperParam::Drive(x.drive.as_normalized())),
            Param::Waveshaper(WaveshaperParam::Bias(x.bias.as_bipolar())),
            Param::Waveshaper(WaveshaperParam::Symmetry(x.symmetry.as_bipolar())),
            Param::Waveshaper(WaveshaperParam::Mix(x.mix.as_normalized())),
        ],
        NodeDefinition::Phaser(x) => vec![
            Param::Phaser(PhaserParam::Rate(x.rate.as_hertz())),
            Param::Phaser(PhaserParam::Depth(x.depth.as_normalized())),
            Param::Phaser(PhaserParam::Feedback(x.feedback.as_bipolar())),
            Param::Phaser(PhaserParam::CenterFreq(x.center_freq.as_hertz())),
            Param::Phaser(PhaserParam::Mix(x.mix.as_normalized())),
        ],
        NodeDefinition::Univibe(x) => vec![
            Param::Univibe(UnivibeParam::Rate(x.rate.as_hertz())),
            Param::Univibe(UnivibeParam::Depth(x.depth.as_normalized())),
            Param::Univibe(UnivibeParam::Feedback(x.feedback.as_normalized())),
            Param::Univibe(UnivibeParam::Mix(x.mix.as_normalized())),
        ],
        NodeDefinition::Flanger(x) => vec![
            Param::Flanger(FlangerParam::Rate(x.rate.as_hertz())),
            Param::Flanger(FlangerParam::Depth(x.depth.as_normalized())),
            Param::Flanger(FlangerParam::Feedback(x.feedback.as_bipolar())),
            Param::Flanger(FlangerParam::Delay(x.delay.as_milliseconds())),
            Param::Flanger(FlangerParam::Mix(x.mix.as_normalized())),
        ],
        NodeDefinition::EnsembleChorus(x) => vec![
            Param::EnsembleChorus(EnsembleChorusParam::Rate(x.rate.as_hertz())),
            Param::EnsembleChorus(EnsembleChorusParam::Depth(x.depth.as_milliseconds())),
            Param::EnsembleChorus(EnsembleChorusParam::BaseDelay(
                x.base_delay.as_milliseconds(),
            )),
            Param::EnsembleChorus(EnsembleChorusParam::Mix(x.mix.as_normalized())),
            Param::EnsembleChorus(EnsembleChorusParam::Tone(x.tone.as_normalized())),
            Param::EnsembleChorus(EnsembleChorusParam::Noise(x.noise.as_normalized())),
            Param::EnsembleChorus(EnsembleChorusParam::StereoWidth(
                x.stereo_width.as_normalized(),
            )),
            Param::EnsembleChorus(EnsembleChorusParam::Voices(synth_core::VoiceCount::new(
                x.voices.as_u8(),
            ))),
        ],
        NodeDefinition::TransientShaper(x) => vec![
            Param::TransientShaper(TransientShaperParam::Attack(x.attack.as_decibels())),
            Param::TransientShaper(TransientShaperParam::Sustain(x.sustain.as_decibels())),
            Param::TransientShaper(TransientShaperParam::Sensitivity(
                x.sensitivity.as_normalized(),
            )),
            Param::TransientShaper(TransientShaperParam::Window(x.window.as_milliseconds())),
            Param::TransientShaper(TransientShaperParam::Mix(x.mix.as_normalized())),
        ],
        NodeDefinition::CrossoverSplitter(x) => vec![
            Param::Crossover(CrossoverParam::Frequency(x.frequency.as_hertz())),
            Param::Crossover(CrossoverParam::LowGain(x.low_gain.as_normalized())),
            Param::Crossover(CrossoverParam::HighGain(x.high_gain.as_normalized())),
            Param::Crossover(CrossoverParam::Mix(x.mix.as_normalized())),
        ],
        NodeDefinition::FrequencyShifter(x) => vec![
            Param::FrequencyShifter(FrequencyShifterParam::Shift(x.shift.as_hertz())),
            Param::FrequencyShifter(FrequencyShifterParam::Mix(x.mix.as_normalized())),
            Param::FrequencyShifter(FrequencyShifterParam::Mode(x.mode.as_normalized())),
        ],
        NodeDefinition::ModalResonator(x) => vec![
            Param::ModalResonator(ModalResonatorParam::BaseNote(synth_core::MidiNote::new(
                x.base_note.as_u8(),
            ))),
            Param::ModalResonator(ModalResonatorParam::Spread(x.spread.as_normalized())),
            Param::ModalResonator(ModalResonatorParam::Modes(synth_core::VoiceCount::new(
                x.modes.as_u8(),
            ))),
            Param::ModalResonator(ModalResonatorParam::Decay(x.decay.as_normalized())),
            Param::ModalResonator(ModalResonatorParam::Brightness(
                x.brightness.as_normalized(),
            )),
            Param::ModalResonator(ModalResonatorParam::Mix(x.mix.as_normalized())),
        ],
        NodeDefinition::BbdDelay(x) => vec![
            Param::BbdDelay(BbdDelayParam::Time(x.time.as_seconds())),
            Param::BbdDelay(BbdDelayParam::Feedback(x.feedback.as_normalized())),
            Param::BbdDelay(BbdDelayParam::Tone(x.tone.as_normalized())),
            Param::BbdDelay(BbdDelayParam::WowFlutter(x.wow_flutter.as_normalized())),
            Param::BbdDelay(BbdDelayParam::ClockNoise(x.clock_noise.as_normalized())),
            Param::BbdDelay(BbdDelayParam::Mix(x.mix.as_normalized())),
        ],
        NodeDefinition::ReverseGateReverb(x) => vec![
            Param::ReverseGateReverb(ReverseGateReverbParam::WindowTime(
                x.window.as_milliseconds(),
            )),
            Param::ReverseGateReverb(ReverseGateReverbParam::Mode(x.mode)),
            Param::ReverseGateReverb(ReverseGateReverbParam::Trigger(x.trigger)),
            Param::ReverseGateReverb(ReverseGateReverbParam::Threshold(x.threshold.as_decibels())),
            Param::ReverseGateReverb(ReverseGateReverbParam::GateTime(
                x.gate_time.as_milliseconds(),
            )),
            Param::ReverseGateReverb(ReverseGateReverbParam::Mix(x.mix.as_normalized())),
        ],
        NodeDefinition::GranularFx(x) => vec![
            Param::GranularFx(GranularFxParam::BufferTime(x.buffer.as_seconds())),
            Param::GranularFx(GranularFxParam::GrainSize(x.grain_size.as_milliseconds())),
            Param::GranularFx(GranularFxParam::Density(x.density.as_normalized())),
            Param::GranularFx(GranularFxParam::Position(x.position.as_normalized())),
            Param::GranularFx(GranularFxParam::PositionSpread(
                x.pos_spread.as_normalized(),
            )),
            Param::GranularFx(GranularFxParam::PitchSpread(x.pitch_spread.as_normalized())),
            Param::GranularFx(GranularFxParam::PanSpread(x.pan_spread.as_normalized())),
            Param::GranularFx(GranularFxParam::Freeze(x.freeze)),
            Param::GranularFx(GranularFxParam::Mix(x.mix.as_normalized())),
        ],
        NodeDefinition::ShimmerReverb(x) => vec![
            Param::ShimmerReverb(ShimmerReverbParam::RoomSize(x.room_size.as_normalized())),
            Param::ShimmerReverb(ShimmerReverbParam::Decay(x.decay.as_normalized())),
            Param::ShimmerReverb(ShimmerReverbParam::Damping(x.damping.as_normalized())),
            Param::ShimmerReverb(ShimmerReverbParam::PreDelay(x.pre_delay.as_seconds())),
            Param::ShimmerReverb(ShimmerReverbParam::PitchSemitones(x.pitch.as_semitones())),
            Param::ShimmerReverb(ShimmerReverbParam::ShimmerMix(x.shimmer.as_normalized())),
            Param::ShimmerReverb(ShimmerReverbParam::Mix(x.mix.as_normalized())),
        ],
        NodeDefinition::Vocoder(x) => vec![
            Param::Vocoder(VocoderParam::Order(x.order.as_normalized())),
            Param::Vocoder(VocoderParam::WindowSize(x.window_size.as_milliseconds())),
            Param::Vocoder(VocoderParam::Mix(x.mix.as_normalized())),
        ],
        NodeDefinition::SubOscillator(x) => vec![
            Param::SubOsc(SubOscParam::Waveform(x.waveform)),
            Param::SubOsc(SubOscParam::Octave(x.octave)),
            Param::SubOsc(SubOscParam::Level(x.level.as_gain())),
            Param::SubOsc(SubOscParam::GlideTime(x.glide_time.as_seconds())),
        ],
        NodeDefinition::AdditiveOsc(x) => vec![
            Param::AdditiveOsc(AdditiveParam::Tilt(x.tilt.as_normalized())),
            Param::AdditiveOsc(AdditiveParam::OddEven(x.odd_even.as_normalized())),
            Param::AdditiveOsc(AdditiveParam::Brightness(x.brightness.as_normalized())),
            Param::AdditiveOsc(AdditiveParam::Stretch(x.stretch.as_normalized())),
            Param::AdditiveOsc(AdditiveParam::Randomize(x.randomize.as_normalized())),
            Param::AdditiveOsc(AdditiveParam::Level(x.level.as_normalized())),
            Param::AdditiveOsc(AdditiveParam::GlideTime(x.glide_time.as_seconds())),
        ],
        NodeDefinition::AmFormant(x) => vec![
            Param::AmFormant(AmFormantParam::Vowel(x.vowel.as_normalized())),
            Param::AmFormant(AmFormantParam::CarrierRatio(
                x.carrier_ratio.as_normalized(),
            )),
            Param::AmFormant(AmFormantParam::Depth(x.depth.as_normalized())),
            Param::AmFormant(AmFormantParam::Level(x.level.as_normalized())),
        ],
        NodeDefinition::MechanicalNoise(x) => vec![
            Param::MechanicalNoise(MechanicalNoiseParam::NoiseType(x.noise_type)),
            Param::MechanicalNoise(MechanicalNoiseParam::Duration(x.duration.as_milliseconds())),
            Param::MechanicalNoise(MechanicalNoiseParam::Cutoff(x.cutoff.as_hertz())),
            Param::MechanicalNoise(MechanicalNoiseParam::VelocitySens(
                x.vel_sens.as_normalized(),
            )),
            Param::MechanicalNoise(MechanicalNoiseParam::Level(x.level.as_gain())),
        ],
        NodeDefinition::RingMod(x) => vec![
            Param::RingMod(RingModParam::CarrierFreq(x.carrier_freq.as_hertz())),
            Param::RingMod(RingModParam::CarrierWaveform(x.carrier_wave)),
            Param::RingMod(RingModParam::Mix(x.mix.as_normalized())),
            Param::RingMod(RingModParam::FreqRatio(x.freq_ratio.as_normalized())),
            Param::RingMod(RingModParam::TrackKeyboard(x.key_track.as_normalized())),
        ],
        NodeDefinition::LadderFilter(x) => vec![
            Param::Filter(FilterParam::Cutoff(x.cutoff.as_hertz())),
            Param::Filter(FilterParam::Resonance(x.resonance.as_normalized())),
            Param::Filter(FilterParam::Drive(x.drive.as_gain())),
        ],
        NodeDefinition::FormantFilter(x) => vec![
            Param::FormantFilter(FormantFilterParam::Vowel(x.vowel.as_normalized())),
            Param::FormantFilter(FormantFilterParam::Cutoff(x.cutoff.as_hertz())),
            Param::FormantFilter(FormantFilterParam::Resonance(x.resonance.as_normalized())),
            Param::FormantFilter(FormantFilterParam::Mix(x.mix.as_normalized())),
        ],
        NodeDefinition::BodyResonance(x) => vec![
            Param::BodyResonance(BodyResonanceParam::Frequency(x.freq.as_hertz())),
            Param::BodyResonance(BodyResonanceParam::Resonance(x.resonance.as_normalized())),
            Param::BodyResonance(BodyResonanceParam::Size(x.size.as_normalized())),
            Param::BodyResonance(BodyResonanceParam::Brightness(x.bright.as_normalized())),
            Param::BodyResonance(BodyResonanceParam::Mix(x.mix.as_normalized())),
        ],
        NodeDefinition::EnvelopeFollower(x) => vec![
            Param::EnvelopeFollower(EnvelopeFollowerParam::Attack(x.attack.as_milliseconds())),
            Param::EnvelopeFollower(EnvelopeFollowerParam::Release(x.release.as_milliseconds())),
            Param::EnvelopeFollower(EnvelopeFollowerParam::Sensitivity(
                x.sensitivity.as_normalized(),
            )),
        ],
        NodeDefinition::DriftGenerator(x) => vec![
            Param::DriftGenerator(DriftGeneratorParam::Rate(x.rate.as_hertz())),
            Param::DriftGenerator(DriftGeneratorParam::Depth(x.depth.as_normalized())),
            Param::DriftGenerator(DriftGeneratorParam::Smoothness(
                x.smoothness.as_normalized(),
            )),
        ],
        NodeDefinition::BeatDetector(x) => vec![
            Param::BeatDetector(BeatDetectorParam::Sensitivity(
                x.sensitivity.as_normalized(),
            )),
            Param::BeatDetector(BeatDetectorParam::FilterFreq(x.filter_freq.as_hertz())),
            Param::BeatDetector(BeatDetectorParam::HoldTime(x.hold_time.as_milliseconds())),
        ],
        NodeDefinition::ChaoticOsc(x) => vec![
            Param::ChaoticOsc(ChaoticOscParam::System(x.system)),
            Param::ChaoticOsc(ChaoticOscParam::Rate(x.rate.as_hertz())),
            Param::ChaoticOsc(ChaoticOscParam::Chaos(x.chaos.as_normalized())),
            Param::ChaoticOsc(ChaoticOscParam::Depth(x.depth.as_normalized())),
        ],
        NodeDefinition::Convolver(x) => vec![
            Param::Convolver(ConvolverParam::Ir(x.ir_type)),
            Param::Convolver(ConvolverParam::Mix(x.mix.as_normalized())),
            Param::Convolver(ConvolverParam::PreDelay(x.pre_delay.as_milliseconds())),
            Param::Convolver(ConvolverParam::DecayTrim(x.decay.as_trim())),
            Param::Convolver(ConvolverParam::Brightness(x.brightness.as_normalized())),
            Param::Convolver(ConvolverParam::DynamicMode(x.dynamic.as_normalized())),
        ],
        NodeDefinition::Euclidean(x) => vec![
            Param::Euclidean(EuclideanParam::Steps(synth_core::StepCount::new(
                x.steps.as_u8(),
            ))),
            Param::Euclidean(EuclideanParam::Pulses(synth_core::StepCount::new(
                x.pulses.as_u8(),
            ))),
            Param::Euclidean(EuclideanParam::Rotation(synth_core::StepCount::new(
                x.rotation.as_u8(),
            ))),
            Param::Euclidean(EuclideanParam::Swing(x.swing.as_normalized())),
        ],
        NodeDefinition::Fof(x) => vec![
            Param::Fof(FofParam::Vowel(x.vowel.as_normalized())),
            Param::Fof(FofParam::FormantShift(x.formant_shift.as_normalized())),
            Param::Fof(FofParam::Skirt(x.skirt.as_normalized())),
            Param::Fof(FofParam::Bandwidth(x.bandwidth.as_normalized())),
            Param::Fof(FofParam::Breathiness(x.breathiness.as_normalized())),
            Param::Fof(FofParam::VibratoRate(x.vibrato_rate.as_hertz())),
            Param::Fof(FofParam::VibratoDepth(x.vibrato_depth.as_cents())),
            Param::Fof(FofParam::UnisonVoices(x.unison_voices.as_normalized())),
            Param::Fof(FofParam::UnisonDetune(x.unison_detune.as_cents())),
            Param::Fof(FofParam::UnisonSpread(x.unison_spread.as_normalized())),
            Param::Fof(FofParam::Level(x.level.as_normalized())),
        ],
        NodeDefinition::Fooglers(x) => vec![
            Param::Fooglers(FooglersParam::Tap1(x.tap1.as_normalized())),
            Param::Fooglers(FooglersParam::Tap2(x.tap2.as_normalized())),
            Param::Fooglers(FooglersParam::Feedback(x.feedback.as_normalized())),
            Param::Fooglers(FooglersParam::Damping(x.damping.as_normalized())),
            Param::Fooglers(FooglersParam::Level(x.level.as_normalized())),
        ],
        NodeDefinition::FractalOsc(x) => vec![
            Param::FractalOsc(FractalOscParam::Roughness(x.roughness.as_normalized())),
            Param::FractalOsc(FractalOscParam::FractalSpacing(x.spacing.as_normalized())),
            Param::FractalOsc(FractalOscParam::Dispersion(x.dispersion.as_normalized())),
            Param::FractalOsc(FractalOscParam::Spread(x.spread.as_normalized())),
            Param::FractalOsc(FractalOscParam::Level(x.level.as_normalized())),
            Param::FractalOsc(FractalOscParam::GlideTime(x.glide_time.as_seconds())),
        ],
        NodeDefinition::GranularOsc(x) => vec![
            Param::GranularOsc(GranularParam::GrainSize(x.grain_size.as_milliseconds())),
            Param::GranularOsc(GranularParam::Density(x.density.as_normalized())),
            Param::GranularOsc(GranularParam::Position(x.position.as_normalized())),
            Param::GranularOsc(GranularParam::PositionSpread(x.pos_spread.as_normalized())),
            Param::GranularOsc(GranularParam::PitchSpread(x.pitch_spread.as_normalized())),
            Param::GranularOsc(GranularParam::PanSpread(x.pan_spread.as_normalized())),
            Param::GranularOsc(GranularParam::Freeze(x.freeze)),
            Param::GranularOsc(GranularParam::Window(x.window)),
            Param::GranularOsc(GranularParam::Source(x.source)),
            Param::GranularOsc(GranularParam::Level(x.level.as_gain())),
            Param::GranularOsc(GranularParam::GlideTime(x.glide_time.as_seconds())),
        ],
        NodeDefinition::KeyboardPanner(x) => vec![
            Param::KeyboardPanner(KeyboardPannerParam::Spread(x.spread.as_normalized())),
            Param::KeyboardPanner(KeyboardPannerParam::CenterNote(synth_core::MidiNote::new(
                x.center.as_u8(),
            ))),
            Param::KeyboardPanner(KeyboardPannerParam::Curve(x.curve.as_bipolar())),
            Param::KeyboardPanner(KeyboardPannerParam::Invert(x.invert)),
        ],
        NodeDefinition::KineticModulator(x) => vec![
            Param::Kinetic(KineticParam::Duration(x.duration.as_seconds())),
            Param::Kinetic(KineticParam::CurveType(x.curve)),
            Param::Kinetic(KineticParam::Overshoot(x.overshoot.as_normalized())),
            Param::Kinetic(KineticParam::LoopMode(x.loop_mode)),
            Param::Kinetic(KineticParam::Bipolar(x.bipolar)),
            Param::Kinetic(KineticParam::Retrigger(x.retrigger)),
        ],
        NodeDefinition::LaSynth(x) => vec![
            Param::LaSynth(LaSynthParam::AttackType(x.attack_type.as_normalized())),
            Param::LaSynth(LaSynthParam::AttackTime(x.attack_time.as_milliseconds())),
            Param::LaSynth(LaSynthParam::AttackLevel(x.attack_level.as_normalized())),
            Param::LaSynth(LaSynthParam::CrossfadeTime(x.x_fade_time.as_milliseconds())),
            Param::LaSynth(LaSynthParam::Brightness(x.brightness.as_normalized())),
        ],
        NodeDefinition::MathOscillator(x) => vec![
            Param::MathOscillator(MathOscillatorParam::Algorithm(x.algorithm)),
            Param::MathOscillator(MathOscillatorParam::Frequency(x.frequency.as_hertz())),
            Param::MathOscillator(MathOscillatorParam::ParamA(x.param_a.as_normalized())),
            Param::MathOscillator(MathOscillatorParam::ParamB(x.param_b.as_normalized())),
            Param::MathOscillator(MathOscillatorParam::ParamC(x.param_c.as_normalized())),
            Param::MathOscillator(MathOscillatorParam::Level(x.level.as_gain())),
            Param::MathOscillator(MathOscillatorParam::GlideTime(x.glide_time.as_seconds())),
        ],
        NodeDefinition::PadSynth(x) => vec![
            Param::PadSynth(PadSynthParam::Bandwidth(x.bandwidth.as_normalized())),
            Param::PadSynth(PadSynthParam::Tilt(x.tilt.as_normalized())),
            Param::PadSynth(PadSynthParam::Detune(x.detune.as_normalized())),
            Param::PadSynth(PadSynthParam::BaseFreq(x.base_freq.as_hertz())),
            Param::PadSynth(PadSynthParam::Level(x.level.as_normalized())),
        ],
        NodeDefinition::PhaseVocoder(x) => vec![
            Param::PhaseVocoder(PhaseVocoderParam::PitchShift(x.pitch_shift.as_semitones())),
            Param::PhaseVocoder(PhaseVocoderParam::Freeze(x.freeze)),
            Param::PhaseVocoder(PhaseVocoderParam::FftSize(x.fft_size)),
            Param::PhaseVocoder(PhaseVocoderParam::Mix(x.mix.as_normalized())),
        ],
        NodeDefinition::PitchTracker(x) => vec![
            Param::PitchTracker(PitchTrackerParam::Sensitivity(
                x.sensitivity.as_normalized(),
            )),
            Param::PitchTracker(PitchTrackerParam::MinFreq(x.min_freq.as_hertz())),
            Param::PitchTracker(PitchTrackerParam::MaxFreq(x.max_freq.as_hertz())),
            Param::PitchTracker(PitchTrackerParam::Smoothing(x.smoothing.as_normalized())),
        ],
        NodeDefinition::RandomGates(x) => vec![
            Param::RandomGates(RandomGatesParam::Density(x.density.as_normalized())),
            Param::RandomGates(RandomGatesParam::Seed(x.seed.as_u32())),
            Param::RandomGates(RandomGatesParam::BurstProbability(x.burst.as_normalized())),
            Param::RandomGates(RandomGatesParam::GateLength(x.gate_len.as_normalized())),
        ],
        NodeDefinition::SidOscillator(x) => vec![
            Param::SidOscillator(SidOscillatorParam::NoiseSeed(
                synth_core::SidNoiseSeed::new(x.noise_seed.as_u32()),
            )),
            Param::SidOscillator(SidOscillatorParam::Triangle(x.triangle)),
            Param::SidOscillator(SidOscillatorParam::Sawtooth(x.sawtooth)),
            Param::SidOscillator(SidOscillatorParam::Pulse(x.pulse)),
            Param::SidOscillator(SidOscillatorParam::Noise(x.noise)),
            Param::SidOscillator(SidOscillatorParam::FreqReg(x.freq_reg.as_u32())),
            Param::SidOscillator(SidOscillatorParam::TrackVoicePitch(x.track_pitch)),
            Param::SidOscillator(SidOscillatorParam::PulseWidthReg(x.pw_reg.as_u32())),
            Param::SidOscillator(SidOscillatorParam::Test(x.test)),
            Param::SidOscillator(SidOscillatorParam::RingMod(x.ring_mod)),
            Param::SidOscillator(SidOscillatorParam::HardSync(x.hard_sync)),
            Param::SidOscillator(SidOscillatorParam::Model(x.model)),
            Param::SidOscillator(SidOscillatorParam::Clock(x.clock)),
            Param::SidOscillator(SidOscillatorParam::Quality(x.quality)),
            Param::SidOscillator(SidOscillatorParam::DcBlock(x.dc_block)),
            Param::SidOscillator(SidOscillatorParam::Level(x.level.as_gain())),
            Param::SidOscillator(SidOscillatorParam::GlideTime(x.glide_time.as_seconds())),
            Param::SidOscillator(SidOscillatorParam::SeqLength(x.seq_len.as_u8())),
            Param::SidOscillator(SidOscillatorParam::SeqRate(x.seq_rate.as_u8())),
            Param::SidOscillator(SidOscillatorParam::SeqLoop(x.seq_loop)),
            Param::SidOscillator(SidOscillatorParam::SeqStep(0, x.waveform_steps[0].as_u8())),
            Param::SidOscillator(SidOscillatorParam::SeqStep(1, x.waveform_steps[1].as_u8())),
            Param::SidOscillator(SidOscillatorParam::SeqStep(2, x.waveform_steps[2].as_u8())),
            Param::SidOscillator(SidOscillatorParam::SeqStep(3, x.waveform_steps[3].as_u8())),
            Param::SidOscillator(SidOscillatorParam::SeqStep(4, x.waveform_steps[4].as_u8())),
            Param::SidOscillator(SidOscillatorParam::SeqStep(5, x.waveform_steps[5].as_u8())),
            Param::SidOscillator(SidOscillatorParam::SeqStep(6, x.waveform_steps[6].as_u8())),
            Param::SidOscillator(SidOscillatorParam::SeqStep(7, x.waveform_steps[7].as_u8())),
            Param::SidOscillator(SidOscillatorParam::SeqStep(8, x.waveform_steps[8].as_u8())),
            Param::SidOscillator(SidOscillatorParam::SeqStep(9, x.waveform_steps[9].as_u8())),
            Param::SidOscillator(SidOscillatorParam::SeqStep(
                10,
                x.waveform_steps[10].as_u8(),
            )),
            Param::SidOscillator(SidOscillatorParam::SeqStep(
                11,
                x.waveform_steps[11].as_u8(),
            )),
            Param::SidOscillator(SidOscillatorParam::SeqStep(
                12,
                x.waveform_steps[12].as_u8(),
            )),
            Param::SidOscillator(SidOscillatorParam::SeqStep(
                13,
                x.waveform_steps[13].as_u8(),
            )),
            Param::SidOscillator(SidOscillatorParam::SeqStep(
                14,
                x.waveform_steps[14].as_u8(),
            )),
            Param::SidOscillator(SidOscillatorParam::SeqStep(
                15,
                x.waveform_steps[15].as_u8(),
            )),
            Param::SidOscillator(SidOscillatorParam::SeqFreqMask(x.seq_freq_mask.as_u32())),
            Param::SidOscillator(SidOscillatorParam::SeqStepFreq(
                0,
                x.frequency_steps[0].as_u32(),
            )),
            Param::SidOscillator(SidOscillatorParam::SeqStepFreq(
                1,
                x.frequency_steps[1].as_u32(),
            )),
            Param::SidOscillator(SidOscillatorParam::SeqStepFreq(
                2,
                x.frequency_steps[2].as_u32(),
            )),
            Param::SidOscillator(SidOscillatorParam::SeqStepFreq(
                3,
                x.frequency_steps[3].as_u32(),
            )),
            Param::SidOscillator(SidOscillatorParam::SeqStepFreq(
                4,
                x.frequency_steps[4].as_u32(),
            )),
            Param::SidOscillator(SidOscillatorParam::SeqStepFreq(
                5,
                x.frequency_steps[5].as_u32(),
            )),
            Param::SidOscillator(SidOscillatorParam::SeqStepFreq(
                6,
                x.frequency_steps[6].as_u32(),
            )),
            Param::SidOscillator(SidOscillatorParam::SeqStepFreq(
                7,
                x.frequency_steps[7].as_u32(),
            )),
            Param::SidOscillator(SidOscillatorParam::SeqStepFreq(
                8,
                x.frequency_steps[8].as_u32(),
            )),
            Param::SidOscillator(SidOscillatorParam::SeqStepFreq(
                9,
                x.frequency_steps[9].as_u32(),
            )),
            Param::SidOscillator(SidOscillatorParam::SeqStepFreq(
                10,
                x.frequency_steps[10].as_u32(),
            )),
            Param::SidOscillator(SidOscillatorParam::SeqStepFreq(
                11,
                x.frequency_steps[11].as_u32(),
            )),
            Param::SidOscillator(SidOscillatorParam::SeqStepFreq(
                12,
                x.frequency_steps[12].as_u32(),
            )),
            Param::SidOscillator(SidOscillatorParam::SeqStepFreq(
                13,
                x.frequency_steps[13].as_u32(),
            )),
            Param::SidOscillator(SidOscillatorParam::SeqStepFreq(
                14,
                x.frequency_steps[14].as_u32(),
            )),
            Param::SidOscillator(SidOscillatorParam::SeqStepFreq(
                15,
                x.frequency_steps[15].as_u32(),
            )),
        ],
        NodeDefinition::SpatialPanner(x) => vec![
            Param::SpatialPanner(SpatialPannerParam::X(x.x.as_bipolar())),
            Param::SpatialPanner(SpatialPannerParam::Y(x.y.as_bipolar())),
            Param::SpatialPanner(SpatialPannerParam::Z(x.z.as_bipolar())),
            Param::SpatialPanner(SpatialPannerParam::Diffusion(x.diffusion.as_normalized())),
            Param::SpatialPanner(SpatialPannerParam::ErLevel(x.er_level.as_normalized())),
            Param::SpatialPanner(SpatialPannerParam::DirectLevel(
                x.direct_level.as_normalized(),
            )),
            Param::SpatialPanner(SpatialPannerParam::Absorption(x.absorption.as_normalized())),
            Param::SpatialPanner(SpatialPannerParam::AirAbsorption(
                x.air_absorption.as_normalized(),
            )),
            Param::SpatialPanner(SpatialPannerParam::Distance(x.distance.as_normalized())),
        ],
        NodeDefinition::SpectralBlur(x) => vec![
            Param::SpectralBlur(SpectralBlurParam::FftSize(x.fft_size)),
            Param::SpectralBlur(SpectralBlurParam::BlurTime(x.blur_time.as_normalized())),
            Param::SpectralBlur(SpectralBlurParam::BlurFreq(x.blur_freq.as_normalized())),
            Param::SpectralBlur(SpectralBlurParam::Freeze(x.freeze)),
            Param::SpectralBlur(SpectralBlurParam::Mix(x.mix.as_normalized())),
        ],
        NodeDefinition::TuringMachine(x) => vec![
            Param::TuringMachine(TuringMachineParam::MutationRate(x.mutation.as_normalized())),
            Param::TuringMachine(TuringMachineParam::Range(x.range.as_normalized())),
            Param::TuringMachine(TuringMachineParam::Scale(x.scale)),
            Param::TuringMachine(TuringMachineParam::Length(synth_core::StepCount::new(
                x.length.as_u8(),
            ))),
        ],
        NodeDefinition::VectorMixer(x) => vec![
            Param::VectorMixer(VectorMixerParam::X(x.x.as_bipolar())),
            Param::VectorMixer(VectorMixerParam::Y(x.y.as_bipolar())),
        ],
        NodeDefinition::VocalTract(x) => vec![
            Param::VocalTract(VocalTractParam::Tongue(x.tongue.as_normalized())),
            Param::VocalTract(VocalTractParam::Constriction(
                x.constriction.as_normalized(),
            )),
            Param::VocalTract(VocalTractParam::Lips(x.lips.as_normalized())),
            Param::VocalTract(VocalTractParam::Length(x.length.as_normalized())),
            Param::VocalTract(VocalTractParam::Nasality(x.nasality.as_normalized())),
            Param::VocalTract(VocalTractParam::Breathiness(x.breathiness.as_normalized())),
            Param::VocalTract(VocalTractParam::Level(x.level.as_normalized())),
        ],
        NodeDefinition::VoiceSynth(x) => vec![
            Param::VoiceSynth(VoiceSynthParam::Vowel(x.vowel.as_normalized())),
            Param::VoiceSynth(VoiceSynthParam::FormantShift(
                x.formant_shift.as_normalized(),
            )),
            Param::VoiceSynth(VoiceSynthParam::Breathiness(x.breathiness.as_normalized())),
            Param::VoiceSynth(VoiceSynthParam::OpenQuotient(
                x.open_quotient.as_normalized(),
            )),
            Param::VoiceSynth(VoiceSynthParam::Tilt(x.tilt.as_normalized())),
            Param::VoiceSynth(VoiceSynthParam::VibratoRate(x.vibrato_rate.as_hertz())),
            Param::VoiceSynth(VoiceSynthParam::VibratoDepth(x.vibrato_depth.as_cents())),
            Param::VoiceSynth(VoiceSynthParam::UnisonVoices(
                x.unison_voices.as_normalized(),
            )),
            Param::VoiceSynth(VoiceSynthParam::UnisonDetune(x.unison_detune.as_cents())),
            Param::VoiceSynth(VoiceSynthParam::UnisonSpread(
                x.unison_spread.as_normalized(),
            )),
            Param::VoiceSynth(VoiceSynthParam::Level(x.level.as_normalized())),
        ],
        NodeDefinition::MidSide(v) => vec![
            Param::MidSide(MidSideParam::Width(v.width.as_normalized())),
            Param::MidSide(MidSideParam::MidGain(v.mid_gain.as_decibels())),
            Param::MidSide(MidSideParam::SideGain(v.side_gain.as_decibels())),
            Param::MidSide(MidSideParam::Rotation(v.rotation.as_bipolar())),
            Param::MidSide(MidSideParam::Mix(v.mix.as_normalized())),
        ],
        NodeDefinition::TiltEq(v) => vec![
            Param::TiltEq(TiltEqParam::Tilt(v.tilt.as_bipolar())),
            Param::TiltEq(TiltEqParam::CenterFreq(v.center_freq.as_hertz())),
            Param::TiltEq(TiltEqParam::Mix(v.mix.as_normalized())),
        ],
        NodeDefinition::Distortion(v) => vec![
            Param::Distortion(DistortionParam::Mode(v.mode)),
            Param::Distortion(DistortionParam::Drive(exact(v.drive))),
            Param::Distortion(DistortionParam::Tone(exact(v.tone))),
            Param::Distortion(DistortionParam::Mix(exact(v.mix))),
            Param::Distortion(DistortionParam::BitDepth(exact(v.bit_depth))),
        ],
        NodeDefinition::Eq(v) => vec![
            Param::Eq(EqParam::LowFreq(exact(v.low_frequency))),
            Param::Eq(EqParam::LowGain(exact(v.low_gain))),
            Param::Eq(EqParam::MidFreq(exact(v.mid_frequency))),
            Param::Eq(EqParam::MidGain(exact(v.mid_gain))),
            Param::Eq(EqParam::MidQ(exact(v.mid_q))),
            Param::Eq(EqParam::HighFreq(exact(v.high_frequency))),
            Param::Eq(EqParam::HighGain(exact(v.high_gain))),
            Param::Eq(EqParam::Mix(exact(v.mix))),
        ],
        NodeDefinition::Limiter(v) => vec![
            Param::Limiter(LimiterParam::Ceiling(exact(v.ceiling))),
            Param::Limiter(LimiterParam::LookAhead(exact(v.look_ahead))),
            Param::Limiter(LimiterParam::Release(exact(v.release))),
            Param::Limiter(LimiterParam::Mix(exact(v.mix))),
        ],
        NodeDefinition::Reverb(v) => vec![
            Param::Reverb(ReverbParam::RoomSize(exact(v.room_size))),
            Param::Reverb(ReverbParam::PreDelay(exact(v.pre_delay))),
            Param::Reverb(ReverbParam::Damping(exact(v.damping))),
            Param::Reverb(ReverbParam::Width(exact(v.width))),
            Param::Reverb(ReverbParam::Mix(exact(v.mix))),
            Param::Reverb(ReverbParam::Decay(exact(v.decay))),
            Param::Reverb(ReverbParam::Diffusion(exact(v.diffusion))),
            Param::Reverb(ReverbParam::LowCut(exact(v.low_cut))),
        ],
        NodeDefinition::Mixer(v) => vec![
            Param::Mixer(MixerParam::Master(exact(v.master))),
            Param::Mixer(MixerParam::Mute(v.mute)),
            Param::Mixer(MixerParam::Limit(v.limiter_enabled)),
            Param::Mixer(MixerParam::Input1(exact(v.input_levels[0]))),
            Param::Mixer(MixerParam::Input2(exact(v.input_levels[1]))),
            Param::Mixer(MixerParam::Input3(exact(v.input_levels[2]))),
            Param::Mixer(MixerParam::Input4(exact(v.input_levels[3]))),
            Param::Mixer(MixerParam::Input5(exact(v.input_levels[4]))),
            Param::Mixer(MixerParam::Input6(exact(v.input_levels[5]))),
            Param::Mixer(MixerParam::Input7(exact(v.input_levels[6]))),
            Param::Mixer(MixerParam::Input8(exact(v.input_levels[7]))),
        ],
        NodeDefinition::StereoOutput(v) => vec![
            Param::Mixer(MixerParam::Master(exact(v.level))),
            Param::Mixer(MixerParam::Mute(v.mute)),
            Param::Mixer(MixerParam::Limit(v.limiter_enabled)),
            Param::Mixer(MixerParam::Dither(v.dither)),
            Param::Amplifier(AmplifierParam::Pan(exact(v.pan))),
        ],
        NodeDefinition::Mseg(v) => {
            let mut result = vec![
                Param::Mseg(MsegParam::SegmentCount(v.active_count().as_u8())),
                Param::Mseg(MsegParam::SustainSegment(v.sustain_segment().as_u8())),
                Param::Mseg(MsegParam::LoopStart(v.loop_start().as_u8())),
                Param::Mseg(MsegParam::LoopEnd(v.loop_end().as_u8())),
                Param::Mseg(MsegParam::LoopEnabled(v.loop_enabled())),
                Param::Mseg(MsegParam::TimeScale(exact(v.time_scale()))),
            ];
            for segment in v.segments() {
                result.push(Param::Mseg(MsegParam::SegmentTime(
                    segment.slot.as_u8(),
                    exact(segment.time),
                )));
                result.push(Param::Mseg(MsegParam::SegmentLevel(
                    segment.slot.as_u8(),
                    exact(segment.level),
                )));
                result.push(Param::Mseg(MsegParam::SegmentCurve(
                    segment.slot.as_u8(),
                    exact(segment.curve),
                )));
            }
            result
        }
        _ => panic!("not a reference-free configuration"),
    }
}
fn check(kind: ModuleType, source: &[Param]) -> NodeDefinition {
    let configuration = convert_native_parameters(owner(), kind, source)
        .unwrap_or_else(|error| panic!("{kind:?}: {error}"));
    let restored = read(&configuration);
    assert_eq!(restored.len(), source.len(), "{kind:?}");
    for original in source {
        let matches: Vec<_> = restored
            .iter()
            .filter(|value| value.same_kind(original))
            .collect();
        assert_eq!(matches.len(), 1, "{kind:?}: {original:?}");
        assert_eq!(
            serde_json::to_string(matches[0]).unwrap(),
            serde_json::to_string(&canonical_zero(*original)).unwrap(),
            "{kind:?}: {original:?}"
        );
    }
    configuration
}
/// Existing canonical zero policy, independent of the forward assignment table.
fn canonical_zero(parameter: Param) -> Param {
    match parameter {
        Param::Oscillator(
            OscillatorParam::Detune(_)
            | OscillatorParam::Octave(_)
            | OscillatorParam::UnisonDetune(_),
        )
        | Param::Fooglers(FooglersParam::Feedback(_))
        | Param::Fof(FofParam::VibratoDepth(_) | FofParam::UnisonDetune(_))
        | Param::VoiceSynth(VoiceSynthParam::VibratoDepth(_) | VoiceSynthParam::UnisonDetune(_))
        | Param::WavetableOsc(WavetableParam::Detune(_))
        | Param::TransientShaper(TransientShaperParam::Attack(_))
        | Param::TransientShaper(TransientShaperParam::Sustain(_))
        | Param::FrequencyShifter(FrequencyShifterParam::Shift(_))
        | Param::BbdDelay(BbdDelayParam::Feedback(_))
        | Param::ReverseGateReverb(ReverseGateReverbParam::Threshold(_))
        | Param::ShimmerReverb(ShimmerReverbParam::PreDelay(_))
        | Param::ShimmerReverb(ShimmerReverbParam::PitchSemitones(_))
        | Param::SubOsc(SubOscParam::Level(_))
        | Param::MidSide(MidSideParam::MidGain(_) | MidSideParam::SideGain(_))
        | Param::Phaser(PhaserParam::Feedback(_))
        | Param::Flanger(FlangerParam::Feedback(_))
        | Param::Univibe(UnivibeParam::Feedback(_)) => parameter,
        _ if parameter.as_f32().to_bits() == (-0.0_f32).to_bits() => parameter.with_f32(0.0),
        _ => parameter,
    }
}
/// Recorded floating leaves represent binary32 source quantities. Normalize
/// their JSON parser's wider intermediate, preserving sign and rejecting
/// non-finite values or nonzero values that disappear during narrowing.
fn recorded_binary32(value: &mut serde_json::Value) {
    match value {
        serde_json::Value::Number(number) if number.is_f64() => {
            let raw = number.as_f64().unwrap();
            let narrow: f32 = serde_json::from_value(value.clone()).unwrap();
            assert!(narrow.is_finite() && (raw == 0.0 || narrow != 0.0));
            *value = json!(narrow);
        }
        serde_json::Value::Array(values) => {
            for value in values {
                recorded_binary32(value);
            }
        }
        serde_json::Value::Object(values) => {
            for value in values.values_mut() {
                recorded_binary32(value);
            }
        }
        _ => {}
    }
}
#[test]
fn every_actual_reference_free_constructor_has_complete_exact_canonical_reconstruction() {
    let mut snapshots = Vec::new();
    for kind in KINDS {
        let mut legacy = Legacy::new(kind);
        let descriptor = legacy.descriptor();
        let mut source = legacy.materialize(kind);
        let mut ordered = source.clone();
        ordered.sort_by_cached_key(|parameter| {
            serde_json::to_string(&parameter.with_f32(0.0)).unwrap()
        });
        let differences: std::collections::BTreeMap<_, _> = descriptor.parameters.iter().filter_map(|field| {
            let actual = source.iter().find(|parameter| parameter.same_kind(&field.id))?;
            (actual.as_f32().to_bits() != field.id.as_f32().to_bits() || actual.as_f32().to_bits() != field.range.default.to_bits()).then(|| (field.type_id.clone(), json!({"constructor":actual,"descriptor_id":field.id,"descriptor_range_default":field.range.default})))
        }).collect();
        snapshots.push(json!({"kind":descriptor.type_id.as_str(), "parameters":ordered,"descriptor_default_differences":differences}));
        let original = check(kind, &source);
        source.reverse();
        let reversed = check(kind, &source);
        assert_eq!(
            serde_json::to_string(&original).unwrap(),
            serde_json::to_string(&reversed).unwrap()
        );
    }
    let mut recorded: serde_json::Value = serde_json::from_str(include_str!(
        "../../../plans/v2/inventories/native-parameter-defaults.json"
    ))
    .unwrap();
    assert_eq!(recorded["format_version"], 1);
    assert_eq!(
        recorded
            .as_object()
            .unwrap()
            .keys()
            .map(String::as_str)
            .collect::<std::collections::BTreeSet<_>>(),
        ["format_version", "scope", "source", "modules"]
            .into_iter()
            .collect()
    );
    recorded_binary32(&mut recorded["modules"]);
    let mut snapshots = serde_json::Value::Array(snapshots);
    // Object insertion order is not data. Serialized number leaves still retain
    // signed zero and integer/float distinctions after sorting only object keys.
    snapshots.sort_all_objects();
    recorded["modules"].sort_all_objects();
    assert_eq!(
        serde_json::to_string(&snapshots).unwrap(),
        serde_json::to_string(&recorded["modules"]).unwrap()
    );
}

#[test]
fn live_oracle_catalogue_covers_every_retained_reference_free_kind() {
    let inventory: serde_json::Value = serde_json::from_str(include_str!(
        "../../../plans/v2/inventories/module-parameter-fields.json"
    ))
    .unwrap();
    let expected: std::collections::BTreeSet<_> = inventory["modules"]
        .as_object()
        .unwrap()
        .iter()
        .filter(|(kind, value)| {
            value["disposition"] == "retained"
                && !["script", "audio_script", "sampler", "mod_matrix"].contains(&kind.as_str())
        })
        .map(|(kind, _)| kind.clone())
        .collect();
    let actual: std::collections::BTreeSet<_> = KINDS
        .into_iter()
        .map(|kind| {
            let descriptor = Legacy::new(kind).descriptor();
            if kind == ModuleType::PadSynth {
                assert_eq!(descriptor.type_id.as_str(), "padsynth");
                "pad_synth".into()
            } else if kind == ModuleType::SubOscillator {
                assert_eq!(descriptor.type_id.as_str(), "sub_osc");
                "sub_oscillator".to_owned()
            } else {
                descriptor.type_id.as_str().to_owned()
            }
        })
        .collect();
    assert_eq!(actual, expected);
}
#[test]
fn every_descriptor_choice_boolean_boundary_and_interior_value_reconstructs_its_actual_effective_state()
 {
    let mut observed = 0;
    let mut field_count = 0;
    let mut choice_count = 0;
    for kind in KINDS {
        let descriptor = Legacy::new(kind).descriptor();
        for field in descriptor.parameters {
            field_count += 1;
            let mut values = field.choices.as_ref().map_or_else(
                || {
                    vec![
                        field.range.min,
                        field.range.max,
                        field.range.min + (field.range.max - field.range.min) * 0.375,
                    ]
                },
                |choices| {
                    (0..choices.len())
                        .map(|index| f32::from(u16::try_from(index).unwrap()))
                        .collect()
                },
            );
            choice_count += field.choices.as_ref().map_or(0, Vec::len);
            if field.choices.is_none() && field.range.min <= 0.0 && field.range.max >= 0.0 {
                values.push(-0.0);
            }
            for raw in values {
                let mut source = Legacy::new(kind);
                source.set(field.id.with_f32(raw));
                let materialized = source.materialize(kind);
                if field.choices.is_some() {
                    let actual = materialized
                        .iter()
                        .find(|value| value.same_kind(&field.id))
                        .unwrap();
                    let requested = field.choice_for_value(raw).unwrap();
                    assert_eq!(
                        field.choice_for_value(actual.as_f32()).unwrap().id,
                        requested.id
                    );
                }
                check(kind, &materialized);
                observed += 1;
            }
        }
    }
    assert!(
        observed > 500,
        "unexpectedly small descriptor corpus: {observed}"
    );
    println!(
        "native_value_corpus kinds={} descriptor_fields={field_count} choice_requests={choice_count} total_requests={observed}",
        KINDS.len()
    );
}

#[test]
fn zero_policies_and_fixed_role_bounds_are_explicit() {
    let mut source = Legacy::new(ModuleType::Oscillator).materialize(ModuleType::Oscillator);
    let pitch = source
        .iter_mut()
        .find(|value| matches!(value, Param::Oscillator(OscillatorParam::Detune(_))))
        .unwrap();
    *pitch = Param::Oscillator(OscillatorParam::Detune(synth_core::Cents::new(-0.0)));
    assert_eq!(pitch.as_f32().to_bits(), (-0.0_f32).to_bits());
    let NodeDefinition::Oscillator(value) = check(ModuleType::Oscillator, &source) else {
        unreachable!()
    };
    assert_eq!(
        value.detune.as_cents().as_f32().to_bits(),
        (-0.0_f32).to_bits()
    );
    let mut source = Legacy::new(ModuleType::Amplifier).materialize(ModuleType::Amplifier);
    let pan = source
        .iter_mut()
        .find(|value| matches!(value, Param::Amplifier(AmplifierParam::Pan(_))))
        .unwrap();
    *pan = Param::Amplifier(AmplifierParam::Pan(synth_core::BipolarValue::new(-0.0)));
    let NodeDefinition::Amplifier(value) = check(ModuleType::Amplifier, &source) else {
        unreachable!()
    };
    assert_eq!(value.pan.as_f32().to_bits(), 0.0_f32.to_bits());
    let mut source = Legacy::new(ModuleType::Mseg).materialize(ModuleType::Mseg);
    source.push(Param::Mseg(MsegParam::SegmentTime(
        16,
        synth_core::Seconds::new(1.0),
    )));
    assert!(matches!(
        convert_native_parameters(owner(), ModuleType::Mseg, &source),
        Err(NativeParameterError::Value { .. })
    ));
}
#[test]
fn incomplete_mseg_snapshots_refuse_and_the_explicit_materializer_preserves_dormant_edits() {
    let mut source = Legacy::new(ModuleType::Mseg);
    assert!(matches!(
        convert_native_parameters(owner(), ModuleType::Mseg, &source.params()),
        Err(NativeParameterError::Missing { .. })
    ));
    source.set(Param::Mseg(MsegParam::SegmentTime(
        15,
        synth_core::Seconds::new(3.25),
    )));
    source.set(Param::Mseg(MsegParam::SegmentLevel(
        15,
        synth_core::NormalizedValue::new(0.375),
    )));
    source.set(Param::Mseg(MsegParam::SegmentCurve(
        15,
        synth_core::BipolarValue::new(-0.625),
    )));
    let before = source.params();
    let configuration = check(ModuleType::Mseg, &source.materialize(ModuleType::Mseg));
    assert_eq!(
        source.params(),
        before,
        "materialization changed active state"
    );
    let NodeDefinition::Mseg(value) = configuration else {
        unreachable!()
    };
    assert_eq!(value.segments()[15].time.as_seconds().as_f32(), 3.25);
    assert_eq!(value.segments()[15].level.as_normalized().as_f32(), 0.375);
}
#[test]
fn incomplete_duplicate_foreign_alias_and_reference_bearing_inputs_refuse_atomically() {
    for kind in KINDS {
        let mut source = Legacy::new(kind).materialize(kind);
        let original = source.clone();
        source.pop().unwrap();
        assert!(matches!(
            convert_native_parameters(owner(), kind, &source),
            Err(NativeParameterError::Missing { .. })
        ));
        source = original.clone();
        source.push(source[0]);
        assert!(matches!(
            convert_native_parameters(owner(), kind, &source),
            Err(NativeParameterError::Duplicate { .. })
        ));
        source = original.clone();
        source.push(Param::sample_select(u64::MAX));
        assert!(matches!(
            convert_native_parameters(owner(), kind, &source),
            Err(NativeParameterError::Parameter { .. })
        ));
        check(kind, &original);
    }
    for kind in [
        ModuleType::Sampler,
        ModuleType::ModMatrix,
        ModuleType::Script,
        ModuleType::AudioScript,
    ] {
        assert!(matches!(
            convert_native_parameters(owner(), kind, &[]),
            Err(NativeParameterError::Module { .. })
        ));
    }
    let mut source = Legacy::new(ModuleType::Delay).materialize(ModuleType::Delay);
    source.push(Param::Delay(DelayParam::Time(synth_core::Seconds::new(
        0.25,
    ))));
    assert!(matches!(
        convert_native_parameters(owner(), ModuleType::Delay, &source),
        Err(NativeParameterError::Parameter { .. })
    ));
}
#[test]
fn reverse_reader_never_hides_legacy_clamping_and_nonfinite_values_never_become_defaults() {
    let mut source = Legacy::new(ModuleType::Eq).materialize(ModuleType::Eq);
    let canonical = check(ModuleType::Eq, &source);
    let NodeDefinition::Eq(mut changed) = canonical else {
        unreachable!()
    };
    changed.mid_q = serde_json::from_value(json!(9.0)).unwrap();
    assert!(std::panic::catch_unwind(|| read(&NodeDefinition::Eq(changed))).is_err());
    source = Legacy::new(ModuleType::Oscillator).materialize(ModuleType::Oscillator);
    let frequency = source
        .iter_mut()
        .find(|parameter| matches!(parameter, Param::Oscillator(OscillatorParam::Frequency(_))))
        .unwrap();
    *frequency = Param::Oscillator(OscillatorParam::Frequency(synth_core::Hertz::new(f32::NAN)));
    assert!(convert_native_parameters(owner(), ModuleType::Oscillator, &source).is_err());
}

#[test]
fn canonical_domain_failure_reports_the_actual_owner_and_field() {
    let mut source = Legacy::new(ModuleType::Eq).materialize(ModuleType::Eq);
    let q = source
        .iter_mut()
        .find(|value| matches!(value, Param::Eq(EqParam::MidQ(_))))
        .unwrap();
    *q = Param::Eq(EqParam::MidQ(synth_core::NormalizedValue::MIN));
    let error = convert_native_parameters(owner(), ModuleType::Eq, &source).unwrap_err();
    assert!(
        matches!(error, NativeParameterError::Canonical { owner: found, ref field, .. } if found == owner() && field.contains("mid_q")),
        "{error}"
    );
}

#[test]
fn recorded_binary32_width_preserves_integer_roles_and_signed_zero_but_refuses_disappearing_values()
{
    let mut value = json!({"float":-0.0,"integer":u64::MAX});
    recorded_binary32(&mut value);
    assert_eq!(serde_json::to_string(&value["float"]).unwrap(), "-0.0");
    assert_eq!(value["integer"].as_u64(), Some(u64::MAX));
    assert!(std::panic::catch_unwind(|| recorded_binary32(&mut json!(1e-100))).is_err());
    assert!(std::panic::catch_unwind(|| recorded_binary32(&mut json!(1e100))).is_err());
}

#[test]
fn observation_settings_match_actual_constructors_and_setters_without_runtime_state() {
    let mut checked = 0;
    for kind in [
        ModuleType::LevelMeter,
        ModuleType::Oscilloscope,
        ModuleType::SignalMonitor,
        ModuleType::SpectrumAnalyzer,
    ] {
        let mut original = Legacy::new(kind);
        check(kind, &original.materialize(kind));
        let descriptor = original.descriptor();
        for field in descriptor.parameters {
            for scalar in [
                field.range.min,
                field.range.max,
                field.range.min + (field.range.max - field.range.min) * 0.375,
            ] {
                let mut actual = Legacy::new(kind);
                actual.set(field.id.with_f32(scalar));
                let native = check(kind, &actual.materialize(kind));
                let encoded = serde_json::to_string(&native).unwrap();
                for absent in [
                    "buffer",
                    "subscriber",
                    "capture_count",
                    "sample_rate",
                    "prev_sample",
                    "peak_value",
                ] {
                    assert!(!encoded.contains(absent));
                }
                checked += 1;
            }
        }
    }
    assert_eq!(checked, 30);
    let mut nonfinite = Legacy::new(ModuleType::SpectrumAnalyzer);
    nonfinite.set(Param::SpectrumAnalyzer(SpectrumAnalyzerParam::Gain(
        synth_core::Gain::new(f32::INFINITY),
    )));
    let actual = nonfinite.params();
    assert!(
        actual[0].as_f32().is_infinite(),
        "V1 stores the nonfinite value rather than refusing its setter"
    );
    assert!(convert_native_parameters(owner(), ModuleType::SpectrumAnalyzer, &actual).is_err());
    assert!(
        convert_native_parameters(
            owner(),
            ModuleType::LevelMeter,
            &[Param::LevelMeter(LevelMeterParam::DecayRate(
                synth_core::NormalizedValue::CENTER
            ))]
        )
        .is_err()
    );
}

#[test]
fn every_covered_unhosted_kind_admits_actual_constructor_data_in_both_source_versions() {
    use synth_project_v2::{
        authoring::saved_mod_pool::LegacyModParameterCount,
        conversion::{
            catalogue::Catalogue, parameter_object::*, project::SourceRecordFieldCount, source::*,
        },
        format::FormatReadLimits,
        identity::GraphId,
    };
    let kinds: Vec<_> = KINDS
        .into_iter()
        .filter(|kind| !kind.is_voice_module())
        .chain([
            ModuleType::LevelMeter,
            ModuleType::Oscilloscope,
            ModuleType::SpectrumAnalyzer,
        ])
        .collect();
    assert_eq!(kinds.len(), 29);
    let catalogue = Catalogue::builtin().unwrap();
    for version in ["1.0", "1.1"] {
        for &kind in &kinds {
            let source = std::sync::Arc::new(SourceDocument::decode(std::sync::Arc::from(
                json!({"file_type":"project","version":version,"module":{"module_type":kind}}).to_string()),
                SourceLimits {envelope:FormatReadLimits::DEFAULT, values:JsonValueCount::new(100),
                    pointer_bytes:JsonPointerBytes::new(10000)}).unwrap());
            let converted = convert_mod_grid_parameters(
                source.clone(),
                JsonPointer::parse("/module".into()).unwrap(),
                ParameterTarget {
                    graph: GraphId::try_from(8).unwrap(),
                    node: owner(),
                },
                catalogue.module(source.version(), kind).unwrap(),
                ModGridParameterLimits {
                    fields: SourceRecordFieldCount::new(100),
                    entries: LegacyModParameterCount::new(100),
                },
            )
            .unwrap();
            let mut actual = Legacy::new(kind);
            let expected = check(kind, &actual.materialize(kind));
            assert_eq!(
                serde_json::to_value(converted.definition()).unwrap(),
                serde_json::to_value(expected).unwrap(),
                "{version} {kind:?}"
            );
        }
    }
}
