//! Real V1 values, independently read back from typed canonical configurations.
use serde::{Serialize, de::DeserializeOwned};
use serde_json::json;
use synth_core::{ModuleParam, params::*};
use synth_project_v2::{graph::NodeDefinition, identity::NodeId};
use synth_v1_import::authoring::native_parameters::{
    NativeParameterError, convert_native_parameters,
};

#[path = "support/legacy_module_oracle.rs"]
mod legacy_module_oracle;
use legacy_module_oracle::{KINDS, Legacy};
fn owner() -> NodeId {
    NodeId::try_from(9_u64).unwrap()
}
fn matrix_value_source(
    parameters: Option<&str>,
) -> std::sync::Arc<synth_v1_import::conversion::source::SourceDocument> {
    use synth_project_v2::format::FormatReadLimits;
    use synth_v1_import::conversion::source::*;
    let member = parameters
        .map(|raw| format!(",\"parameters\":{raw}"))
        .unwrap_or_default();
    std::sync::Arc::new(SourceDocument::decode(std::sync::Arc::from(format!(r#"{{"file_type":"project","version":"1.1","patch":{{"modules":[{{"id":"env-6","type":"envelope"}},{{"id":"env-5","type":"envelope"}},{{"id":"flt-8","type":"filter"}},{{"id":"flt-7","type":"filter"}},{{"id":"mmx-1","type":"mod_matrix"{member}}}]}}}}"#)),SourceLimits {
        envelope:FormatReadLimits::DEFAULT,values:JsonValueCount::new(1000),pointer_bytes:JsonPointerBytes::new(100_000),
    }).unwrap())
}

#[test]
fn matrix_source_role_replay_matches_actual_constructors_and_numeric_setters() {
    use synth_project_v2::format::LegacyProjectVersion;
    use synth_v1_import::{
        authoring::saved_modules::SavedModuleCount,
        conversion::{catalogue::Catalogue, matrix::*, source::JsonPointer},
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
    synth_v1_import::conversion::matrix::PreparedMatrixValues,
    synth_v1_import::conversion::matrix::MatrixValueError,
> {
    use synth_project_v2::format::FormatReadLimits;
    use synth_v1_import::{
        authoring::saved_mod_pool::LegacyModParameterCount,
        conversion::{
            catalogue::Catalogue, matrix::prepare_mod_grid_matrix_values,
            parameter_object::ModGridParameterLimits, project::SourceRecordFieldCount, source::*,
        },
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
    use synth_v1_import::conversion::matrix::MatrixValueDisposition;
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
    use synth_v1_import::conversion::{matrix::*, parameter_object::ParameterObjectError};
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
    use synth_project_v2::format::LegacyProjectVersion;
    use synth_v1_import::{
        authoring::saved_modules::SavedModuleCount,
        conversion::{catalogue::Catalogue, matrix::*, source::JsonPointer},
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
            Param::Filter(FilterParam::Mode(exact(v.mode))),
            Param::Filter(FilterParam::Cutoff(exact(v.cutoff))),
            Param::Filter(FilterParam::Resonance(exact(v.resonance))),
            Param::Filter(FilterParam::KeyTracking(exact(v.key_tracking))),
            Param::Filter(FilterParam::Drive(exact(v.drive))),
            Param::Filter(FilterParam::EnvAmount(exact(v.envelope_amount))),
            Param::Filter(FilterParam::CutoffMod(exact(v.cutoff_mod))),
            Param::Filter(FilterParam::Model(exact(v.model))),
            Param::Filter(FilterParam::Morph(exact(v.morph))),
        ],
        NodeDefinition::Lfo(v) => vec![
            Param::Lfo(LfoParam::Waveform(exact(v.waveform))),
            Param::Lfo(LfoParam::Rate(exact(v.rate))),
            Param::Lfo(LfoParam::Depth(exact(v.depth))),
            Param::Lfo(LfoParam::Phase(exact(v.phase))),
            Param::Lfo(LfoParam::TempoSync(v.tempo_sync)),
            Param::Lfo(LfoParam::SyncDivision(exact(v.sync_division))),
            Param::Lfo(LfoParam::Retrigger(v.retrigger)),
        ],
        NodeDefinition::Noise(v) => vec![
            Param::Noise(NoiseParam::Type(exact(v.noise_type))),
            Param::Noise(NoiseParam::Level(exact(v.level))),
        ],
        NodeDefinition::Oscillator(v) => vec![
            Param::Oscillator(OscillatorParam::Waveform(exact(v.waveform))),
            Param::Oscillator(OscillatorParam::Frequency(exact(v.frequency))),
            Param::Oscillator(OscillatorParam::Detune(exact(v.detune))),
            Param::Oscillator(OscillatorParam::Octave(exact(v.octave))),
            Param::Oscillator(OscillatorParam::PulseWidth(exact(v.pulse_width))),
            Param::Oscillator(OscillatorParam::Level(exact(v.level))),
            Param::Oscillator(OscillatorParam::Phase(exact(v.phase))),
            Param::Oscillator(OscillatorParam::FmMode(exact(v.fm_mode))),
            Param::Oscillator(OscillatorParam::FmAmount(exact(v.fm_amount))),
            Param::Oscillator(OscillatorParam::UnisonVoices(exact(v.unison_voices))),
            Param::Oscillator(OscillatorParam::UnisonDetune(exact(v.unison_detune))),
            Param::Oscillator(OscillatorParam::UnisonSpread(exact(v.unison_spread))),
            Param::Oscillator(OscillatorParam::UnisonPhaseRandom(exact(
                v.unison_phase_random,
            ))),
            Param::Oscillator(OscillatorParam::CrossModAmount(exact(v.cross_mod_amount))),
            Param::Oscillator(OscillatorParam::AntiAlias(exact(v.anti_alias))),
            Param::Oscillator(OscillatorParam::GlideTime(exact(v.glide_time))),
        ],
        NodeDefinition::WavetableOscillator(v) => vec![
            Param::WavetableOsc(WavetableParam::Table(exact(v.table))),
            Param::WavetableOsc(WavetableParam::Position(exact(v.position))),
            Param::WavetableOsc(WavetableParam::Detune(exact(v.detune))),
            Param::WavetableOsc(WavetableParam::Octave(exact(v.octave))),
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
            Param::Delay(DelayParam::Mode(exact(v.mode))),
            Param::Delay(DelayParam::TimeLeft(exact(v.time_left))),
            Param::Delay(DelayParam::TimeRight(exact(v.time_right))),
            Param::Delay(DelayParam::Feedback(exact(v.feedback))),
            Param::Delay(DelayParam::Mix(exact(v.mix))),
            Param::Delay(DelayParam::Damping(exact(v.high_cut_position))),
            Param::Delay(DelayParam::TempoSync(v.tempo_sync)),
            Param::Delay(DelayParam::SyncDivision(exact(v.sync_division))),
        ],
        NodeDefinition::Waveshaper(x) => vec![
            Param::Waveshaper(WaveshaperParam::Curve(exact(x.curve))),
            Param::Waveshaper(WaveshaperParam::Drive(synth_core::NormalizedValue::new(
                x.drive.as_normalized().as_f32(),
            ))),
            Param::Waveshaper(WaveshaperParam::Bias(synth_core::BipolarValue::new(
                x.bias.as_bipolar().as_f32(),
            ))),
            Param::Waveshaper(WaveshaperParam::Symmetry(synth_core::BipolarValue::new(
                x.symmetry.as_bipolar().as_f32(),
            ))),
            Param::Waveshaper(WaveshaperParam::Mix(synth_core::NormalizedValue::new(
                x.mix.as_normalized().as_f32(),
            ))),
        ],
        NodeDefinition::Phaser(x) => vec![
            Param::Phaser(PhaserParam::Rate(synth_core::Hertz::new(
                x.rate.as_hertz().as_f32(),
            ))),
            Param::Phaser(PhaserParam::Depth(synth_core::NormalizedValue::new(
                x.depth.as_normalized().as_f32(),
            ))),
            Param::Phaser(PhaserParam::Feedback(synth_core::BipolarValue::new(
                x.feedback.as_bipolar().as_f32(),
            ))),
            Param::Phaser(PhaserParam::CenterFreq(synth_core::Hertz::new(
                x.center_freq.as_hertz().as_f32(),
            ))),
            Param::Phaser(PhaserParam::Mix(synth_core::NormalizedValue::new(
                x.mix.as_normalized().as_f32(),
            ))),
        ],
        NodeDefinition::Univibe(x) => vec![
            Param::Univibe(UnivibeParam::Rate(synth_core::Hertz::new(
                x.rate.as_hertz().as_f32(),
            ))),
            Param::Univibe(UnivibeParam::Depth(synth_core::NormalizedValue::new(
                x.depth.as_normalized().as_f32(),
            ))),
            Param::Univibe(UnivibeParam::Feedback(synth_core::NormalizedValue::new(
                x.feedback.as_normalized().as_f32(),
            ))),
            Param::Univibe(UnivibeParam::Mix(synth_core::NormalizedValue::new(
                x.mix.as_normalized().as_f32(),
            ))),
        ],
        NodeDefinition::Flanger(x) => vec![
            Param::Flanger(FlangerParam::Rate(synth_core::Hertz::new(
                x.rate.as_hertz().as_f32(),
            ))),
            Param::Flanger(FlangerParam::Depth(synth_core::NormalizedValue::new(
                x.depth.as_normalized().as_f32(),
            ))),
            Param::Flanger(FlangerParam::Feedback(synth_core::BipolarValue::new(
                x.feedback.as_bipolar().as_f32(),
            ))),
            Param::Flanger(FlangerParam::Delay(synth_core::Milliseconds::new(
                x.delay.as_milliseconds().as_f32(),
            ))),
            Param::Flanger(FlangerParam::Mix(synth_core::NormalizedValue::new(
                x.mix.as_normalized().as_f32(),
            ))),
        ],
        NodeDefinition::EnsembleChorus(x) => vec![
            Param::EnsembleChorus(EnsembleChorusParam::Rate(synth_core::Hertz::new(
                x.rate.as_hertz().as_f32(),
            ))),
            Param::EnsembleChorus(EnsembleChorusParam::Depth(synth_core::Milliseconds::new(
                x.depth.as_milliseconds().as_f32(),
            ))),
            Param::EnsembleChorus(EnsembleChorusParam::BaseDelay(
                synth_core::Milliseconds::new(x.base_delay.as_milliseconds().as_f32()),
            )),
            Param::EnsembleChorus(EnsembleChorusParam::Mix(synth_core::NormalizedValue::new(
                x.mix.as_normalized().as_f32(),
            ))),
            Param::EnsembleChorus(EnsembleChorusParam::Tone(synth_core::NormalizedValue::new(
                x.tone.as_normalized().as_f32(),
            ))),
            Param::EnsembleChorus(EnsembleChorusParam::Noise(
                synth_core::NormalizedValue::new(x.noise.as_normalized().as_f32()),
            )),
            Param::EnsembleChorus(EnsembleChorusParam::StereoWidth(
                synth_core::NormalizedValue::new(x.stereo_width.as_normalized().as_f32()),
            )),
            Param::EnsembleChorus(EnsembleChorusParam::Voices(synth_core::VoiceCount::new(
                x.voices.as_u8(),
            ))),
        ],
        NodeDefinition::TransientShaper(x) => vec![
            Param::TransientShaper(TransientShaperParam::Attack(synth_core::Decibels::new(
                x.attack.as_decibels().as_f32(),
            ))),
            Param::TransientShaper(TransientShaperParam::Sustain(synth_core::Decibels::new(
                x.sustain.as_decibels().as_f32(),
            ))),
            Param::TransientShaper(TransientShaperParam::Sensitivity(
                synth_core::NormalizedValue::new(x.sensitivity.as_normalized().as_f32()),
            )),
            Param::TransientShaper(TransientShaperParam::Window(synth_core::Milliseconds::new(
                x.window.as_milliseconds().as_f32(),
            ))),
            Param::TransientShaper(TransientShaperParam::Mix(synth_core::NormalizedValue::new(
                x.mix.as_normalized().as_f32(),
            ))),
        ],
        NodeDefinition::CrossoverSplitter(x) => vec![
            Param::Crossover(CrossoverParam::Frequency(synth_core::Hertz::new(
                x.frequency.as_hertz().as_f32(),
            ))),
            Param::Crossover(CrossoverParam::LowGain(synth_core::NormalizedValue::new(
                x.low_gain.as_normalized().as_f32(),
            ))),
            Param::Crossover(CrossoverParam::HighGain(synth_core::NormalizedValue::new(
                x.high_gain.as_normalized().as_f32(),
            ))),
            Param::Crossover(CrossoverParam::Mix(synth_core::NormalizedValue::new(
                x.mix.as_normalized().as_f32(),
            ))),
        ],
        NodeDefinition::FrequencyShifter(x) => vec![
            Param::FrequencyShifter(FrequencyShifterParam::Shift(synth_core::Hertz::new(
                x.shift.as_hertz().as_f32(),
            ))),
            Param::FrequencyShifter(FrequencyShifterParam::Mix(
                synth_core::NormalizedValue::new(x.mix.as_normalized().as_f32()),
            )),
            Param::FrequencyShifter(FrequencyShifterParam::Mode(
                synth_core::NormalizedValue::new(x.mode.as_normalized().as_f32()),
            )),
        ],
        NodeDefinition::ModalResonator(x) => vec![
            Param::ModalResonator(ModalResonatorParam::BaseNote(synth_core::MidiNote::new(
                x.base_note.as_u8(),
            ))),
            Param::ModalResonator(ModalResonatorParam::Spread(
                synth_core::NormalizedValue::new(x.spread.as_normalized().as_f32()),
            )),
            Param::ModalResonator(ModalResonatorParam::Modes(synth_core::VoiceCount::new(
                x.modes.as_u8(),
            ))),
            Param::ModalResonator(ModalResonatorParam::Decay(
                synth_core::NormalizedValue::new(x.decay.as_normalized().as_f32()),
            )),
            Param::ModalResonator(ModalResonatorParam::Brightness(
                synth_core::NormalizedValue::new(x.brightness.as_normalized().as_f32()),
            )),
            Param::ModalResonator(ModalResonatorParam::Mix(synth_core::NormalizedValue::new(
                x.mix.as_normalized().as_f32(),
            ))),
        ],
        NodeDefinition::BbdDelay(x) => vec![
            Param::BbdDelay(BbdDelayParam::Time(synth_core::Seconds::new(
                x.time.as_seconds().as_f32(),
            ))),
            Param::BbdDelay(BbdDelayParam::Feedback(synth_core::NormalizedValue::new(
                x.feedback.as_normalized().as_f32(),
            ))),
            Param::BbdDelay(BbdDelayParam::Tone(synth_core::NormalizedValue::new(
                x.tone.as_normalized().as_f32(),
            ))),
            Param::BbdDelay(BbdDelayParam::WowFlutter(synth_core::NormalizedValue::new(
                x.wow_flutter.as_normalized().as_f32(),
            ))),
            Param::BbdDelay(BbdDelayParam::ClockNoise(synth_core::NormalizedValue::new(
                x.clock_noise.as_normalized().as_f32(),
            ))),
            Param::BbdDelay(BbdDelayParam::Mix(synth_core::NormalizedValue::new(
                x.mix.as_normalized().as_f32(),
            ))),
        ],
        NodeDefinition::ReverseGateReverb(x) => vec![
            Param::ReverseGateReverb(ReverseGateReverbParam::WindowTime(
                synth_core::Milliseconds::new(x.window.as_milliseconds().as_f32()),
            )),
            Param::ReverseGateReverb(ReverseGateReverbParam::Mode(exact(x.mode))),
            Param::ReverseGateReverb(ReverseGateReverbParam::Trigger(exact(x.trigger))),
            Param::ReverseGateReverb(ReverseGateReverbParam::Threshold(
                synth_core::Decibels::new(x.threshold.as_decibels().as_f32()),
            )),
            Param::ReverseGateReverb(ReverseGateReverbParam::GateTime(
                synth_core::Milliseconds::new(x.gate_time.as_milliseconds().as_f32()),
            )),
            Param::ReverseGateReverb(ReverseGateReverbParam::Mix(
                synth_core::NormalizedValue::new(x.mix.as_normalized().as_f32()),
            )),
        ],
        NodeDefinition::GranularFx(x) => vec![
            Param::GranularFx(GranularFxParam::BufferTime(synth_core::Seconds::new(
                x.buffer.as_seconds().as_f32(),
            ))),
            Param::GranularFx(GranularFxParam::GrainSize(synth_core::Milliseconds::new(
                x.grain_size.as_milliseconds().as_f32(),
            ))),
            Param::GranularFx(GranularFxParam::Density(synth_core::NormalizedValue::new(
                x.density.as_normalized().as_f32(),
            ))),
            Param::GranularFx(GranularFxParam::Position(synth_core::NormalizedValue::new(
                x.position.as_normalized().as_f32(),
            ))),
            Param::GranularFx(GranularFxParam::PositionSpread(
                synth_core::NormalizedValue::new(x.pos_spread.as_normalized().as_f32()),
            )),
            Param::GranularFx(GranularFxParam::PitchSpread(
                synth_core::NormalizedValue::new(x.pitch_spread.as_normalized().as_f32()),
            )),
            Param::GranularFx(GranularFxParam::PanSpread(
                synth_core::NormalizedValue::new(x.pan_spread.as_normalized().as_f32()),
            )),
            Param::GranularFx(GranularFxParam::Freeze(x.freeze)),
            Param::GranularFx(GranularFxParam::Mix(synth_core::NormalizedValue::new(
                x.mix.as_normalized().as_f32(),
            ))),
        ],
        NodeDefinition::ShimmerReverb(x) => vec![
            Param::ShimmerReverb(ShimmerReverbParam::RoomSize(
                synth_core::NormalizedValue::new(x.room_size.as_normalized().as_f32()),
            )),
            Param::ShimmerReverb(ShimmerReverbParam::Decay(synth_core::NormalizedValue::new(
                x.decay.as_normalized().as_f32(),
            ))),
            Param::ShimmerReverb(ShimmerReverbParam::Damping(
                synth_core::NormalizedValue::new(x.damping.as_normalized().as_f32()),
            )),
            Param::ShimmerReverb(ShimmerReverbParam::PreDelay(synth_core::Seconds::new(
                x.pre_delay.as_seconds().as_f32(),
            ))),
            Param::ShimmerReverb(ShimmerReverbParam::PitchSemitones(
                synth_core::Semitones::new(x.pitch.as_semitones().as_f32()),
            )),
            Param::ShimmerReverb(ShimmerReverbParam::ShimmerMix(
                synth_core::NormalizedValue::new(x.shimmer.as_normalized().as_f32()),
            )),
            Param::ShimmerReverb(ShimmerReverbParam::Mix(synth_core::NormalizedValue::new(
                x.mix.as_normalized().as_f32(),
            ))),
        ],
        NodeDefinition::Vocoder(x) => vec![
            Param::Vocoder(VocoderParam::Order(synth_core::NormalizedValue::new(
                x.order.as_normalized().as_f32(),
            ))),
            Param::Vocoder(VocoderParam::WindowSize(synth_core::Milliseconds::new(
                x.window_size.as_milliseconds().as_f32(),
            ))),
            Param::Vocoder(VocoderParam::Mix(synth_core::NormalizedValue::new(
                x.mix.as_normalized().as_f32(),
            ))),
        ],
        NodeDefinition::SubOscillator(x) => vec![
            Param::SubOsc(SubOscParam::Waveform(exact(x.waveform))),
            Param::SubOsc(SubOscParam::Octave(exact(x.octave))),
            Param::SubOsc(SubOscParam::Level(synth_core::Gain::new(
                x.level.as_gain().as_f32(),
            ))),
            Param::SubOsc(SubOscParam::GlideTime(synth_core::Seconds::new(
                x.glide_time.as_seconds().as_f32(),
            ))),
        ],
        NodeDefinition::AdditiveOsc(x) => vec![
            Param::AdditiveOsc(AdditiveParam::Tilt(synth_core::NormalizedValue::new(
                x.tilt.as_normalized().as_f32(),
            ))),
            Param::AdditiveOsc(AdditiveParam::OddEven(synth_core::NormalizedValue::new(
                x.odd_even.as_normalized().as_f32(),
            ))),
            Param::AdditiveOsc(AdditiveParam::Brightness(synth_core::NormalizedValue::new(
                x.brightness.as_normalized().as_f32(),
            ))),
            Param::AdditiveOsc(AdditiveParam::Stretch(synth_core::NormalizedValue::new(
                x.stretch.as_normalized().as_f32(),
            ))),
            Param::AdditiveOsc(AdditiveParam::Randomize(synth_core::NormalizedValue::new(
                x.randomize.as_normalized().as_f32(),
            ))),
            Param::AdditiveOsc(AdditiveParam::Level(synth_core::NormalizedValue::new(
                x.level.as_normalized().as_f32(),
            ))),
            Param::AdditiveOsc(AdditiveParam::GlideTime(synth_core::Seconds::new(
                x.glide_time.as_seconds().as_f32(),
            ))),
        ],
        NodeDefinition::AmFormant(x) => vec![
            Param::AmFormant(AmFormantParam::Vowel(synth_core::NormalizedValue::new(
                x.vowel.as_normalized().as_f32(),
            ))),
            Param::AmFormant(AmFormantParam::CarrierRatio(
                synth_core::NormalizedValue::new(x.carrier_ratio.as_normalized().as_f32()),
            )),
            Param::AmFormant(AmFormantParam::Depth(synth_core::NormalizedValue::new(
                x.depth.as_normalized().as_f32(),
            ))),
            Param::AmFormant(AmFormantParam::Level(synth_core::NormalizedValue::new(
                x.level.as_normalized().as_f32(),
            ))),
        ],
        NodeDefinition::MechanicalNoise(x) => vec![
            Param::MechanicalNoise(MechanicalNoiseParam::NoiseType(exact(x.noise_type))),
            Param::MechanicalNoise(MechanicalNoiseParam::Duration(
                synth_core::Milliseconds::new(x.duration.as_milliseconds().as_f32()),
            )),
            Param::MechanicalNoise(MechanicalNoiseParam::Cutoff(synth_core::Hertz::new(
                x.cutoff.as_hertz().as_f32(),
            ))),
            Param::MechanicalNoise(MechanicalNoiseParam::VelocitySens(
                synth_core::NormalizedValue::new(x.vel_sens.as_normalized().as_f32()),
            )),
            Param::MechanicalNoise(MechanicalNoiseParam::Level(synth_core::Gain::new(
                x.level.as_gain().as_f32(),
            ))),
        ],
        NodeDefinition::RingMod(x) => vec![
            Param::RingMod(RingModParam::CarrierFreq(synth_core::Hertz::new(
                x.carrier_freq.as_hertz().as_f32(),
            ))),
            Param::RingMod(RingModParam::CarrierWaveform(exact(x.carrier_wave))),
            Param::RingMod(RingModParam::Mix(synth_core::NormalizedValue::new(
                x.mix.as_normalized().as_f32(),
            ))),
            Param::RingMod(RingModParam::FreqRatio(synth_core::NormalizedValue::new(
                x.freq_ratio.as_normalized().as_f32(),
            ))),
            Param::RingMod(RingModParam::TrackKeyboard(
                synth_core::NormalizedValue::new(x.key_track.as_normalized().as_f32()),
            )),
        ],
        NodeDefinition::LadderFilter(x) => vec![
            Param::Filter(FilterParam::Cutoff(synth_core::Hertz::new(
                x.cutoff.as_hertz().as_f32(),
            ))),
            Param::Filter(FilterParam::Resonance(synth_core::NormalizedValue::new(
                x.resonance.as_normalized().as_f32(),
            ))),
            Param::Filter(FilterParam::Drive(synth_core::Gain::new(
                x.drive.as_gain().as_f32(),
            ))),
        ],
        NodeDefinition::FormantFilter(x) => vec![
            Param::FormantFilter(FormantFilterParam::Vowel(synth_core::NormalizedValue::new(
                x.vowel.as_normalized().as_f32(),
            ))),
            Param::FormantFilter(FormantFilterParam::Cutoff(synth_core::Hertz::new(
                x.cutoff.as_hertz().as_f32(),
            ))),
            Param::FormantFilter(FormantFilterParam::Resonance(
                synth_core::NormalizedValue::new(x.resonance.as_normalized().as_f32()),
            )),
            Param::FormantFilter(FormantFilterParam::Mix(synth_core::NormalizedValue::new(
                x.mix.as_normalized().as_f32(),
            ))),
        ],
        NodeDefinition::BodyResonance(x) => vec![
            Param::BodyResonance(BodyResonanceParam::Frequency(synth_core::Hertz::new(
                x.freq.as_hertz().as_f32(),
            ))),
            Param::BodyResonance(BodyResonanceParam::Resonance(
                synth_core::NormalizedValue::new(x.resonance.as_normalized().as_f32()),
            )),
            Param::BodyResonance(BodyResonanceParam::Size(synth_core::NormalizedValue::new(
                x.size.as_normalized().as_f32(),
            ))),
            Param::BodyResonance(BodyResonanceParam::Brightness(
                synth_core::NormalizedValue::new(x.bright.as_normalized().as_f32()),
            )),
            Param::BodyResonance(BodyResonanceParam::Mix(synth_core::NormalizedValue::new(
                x.mix.as_normalized().as_f32(),
            ))),
        ],
        NodeDefinition::EnvelopeFollower(x) => vec![
            Param::EnvelopeFollower(EnvelopeFollowerParam::Attack(
                synth_core::Milliseconds::new(x.attack.as_milliseconds().as_f32()),
            )),
            Param::EnvelopeFollower(EnvelopeFollowerParam::Release(
                synth_core::Milliseconds::new(x.release.as_milliseconds().as_f32()),
            )),
            Param::EnvelopeFollower(EnvelopeFollowerParam::Sensitivity(
                synth_core::NormalizedValue::new(x.sensitivity.as_normalized().as_f32()),
            )),
        ],
        NodeDefinition::DriftGenerator(x) => vec![
            Param::DriftGenerator(DriftGeneratorParam::Rate(synth_core::Hertz::new(
                x.rate.as_hertz().as_f32(),
            ))),
            Param::DriftGenerator(DriftGeneratorParam::Depth(
                synth_core::NormalizedValue::new(x.depth.as_normalized().as_f32()),
            )),
            Param::DriftGenerator(DriftGeneratorParam::Smoothness(
                synth_core::NormalizedValue::new(x.smoothness.as_normalized().as_f32()),
            )),
        ],
        NodeDefinition::BeatDetector(x) => vec![
            Param::BeatDetector(BeatDetectorParam::Sensitivity(
                synth_core::NormalizedValue::new(x.sensitivity.as_normalized().as_f32()),
            )),
            Param::BeatDetector(BeatDetectorParam::FilterFreq(synth_core::Hertz::new(
                x.filter_freq.as_hertz().as_f32(),
            ))),
            Param::BeatDetector(BeatDetectorParam::HoldTime(synth_core::Milliseconds::new(
                x.hold_time.as_milliseconds().as_f32(),
            ))),
        ],
        NodeDefinition::ChaoticOsc(x) => vec![
            Param::ChaoticOsc(ChaoticOscParam::System(exact(x.system))),
            Param::ChaoticOsc(ChaoticOscParam::Rate(synth_core::Hertz::new(
                x.rate.as_hertz().as_f32(),
            ))),
            Param::ChaoticOsc(ChaoticOscParam::Chaos(synth_core::NormalizedValue::new(
                x.chaos.as_normalized().as_f32(),
            ))),
            Param::ChaoticOsc(ChaoticOscParam::Depth(synth_core::NormalizedValue::new(
                x.depth.as_normalized().as_f32(),
            ))),
        ],
        NodeDefinition::Convolver(x) => vec![
            Param::Convolver(ConvolverParam::Ir(exact(x.ir_type))),
            Param::Convolver(ConvolverParam::Mix(synth_core::NormalizedValue::new(
                x.mix.as_normalized().as_f32(),
            ))),
            Param::Convolver(ConvolverParam::PreDelay(synth_core::Milliseconds::new(
                x.pre_delay.as_milliseconds().as_f32(),
            ))),
            Param::Convolver(ConvolverParam::DecayTrim(synth_core::DecayTrim::new(
                x.decay.as_f32(),
            ))),
            Param::Convolver(ConvolverParam::Brightness(
                synth_core::NormalizedValue::new(x.brightness.as_normalized().as_f32()),
            )),
            Param::Convolver(ConvolverParam::DynamicMode(
                synth_core::NormalizedValue::new(x.dynamic.as_normalized().as_f32()),
            )),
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
            Param::Euclidean(EuclideanParam::Swing(synth_core::NormalizedValue::new(
                x.swing.as_normalized().as_f32(),
            ))),
        ],
        NodeDefinition::Fof(x) => vec![
            Param::Fof(FofParam::Vowel(synth_core::NormalizedValue::new(
                x.vowel.as_normalized().as_f32(),
            ))),
            Param::Fof(FofParam::FormantShift(synth_core::NormalizedValue::new(
                x.formant_shift.as_normalized().as_f32(),
            ))),
            Param::Fof(FofParam::Skirt(synth_core::NormalizedValue::new(
                x.skirt.as_normalized().as_f32(),
            ))),
            Param::Fof(FofParam::Bandwidth(synth_core::NormalizedValue::new(
                x.bandwidth.as_normalized().as_f32(),
            ))),
            Param::Fof(FofParam::Breathiness(synth_core::NormalizedValue::new(
                x.breathiness.as_normalized().as_f32(),
            ))),
            Param::Fof(FofParam::VibratoRate(synth_core::Hertz::new(
                x.vibrato_rate.as_hertz().as_f32(),
            ))),
            Param::Fof(FofParam::VibratoDepth(synth_core::Cents::new(
                x.vibrato_depth.as_cents().as_f32(),
            ))),
            Param::Fof(FofParam::UnisonVoices(synth_core::NormalizedValue::new(
                x.unison_voices.as_normalized().as_f32(),
            ))),
            Param::Fof(FofParam::UnisonDetune(synth_core::Cents::new(
                x.unison_detune.as_cents().as_f32(),
            ))),
            Param::Fof(FofParam::UnisonSpread(synth_core::NormalizedValue::new(
                x.unison_spread.as_normalized().as_f32(),
            ))),
            Param::Fof(FofParam::Level(synth_core::NormalizedValue::new(
                x.level.as_normalized().as_f32(),
            ))),
        ],
        NodeDefinition::Fooglers(x) => vec![
            Param::Fooglers(FooglersParam::Tap1(synth_core::NormalizedValue::new(
                x.tap1.as_normalized().as_f32(),
            ))),
            Param::Fooglers(FooglersParam::Tap2(synth_core::NormalizedValue::new(
                x.tap2.as_normalized().as_f32(),
            ))),
            Param::Fooglers(FooglersParam::Feedback(synth_core::NormalizedValue::new(
                x.feedback.as_normalized().as_f32(),
            ))),
            Param::Fooglers(FooglersParam::Damping(synth_core::NormalizedValue::new(
                x.damping.as_normalized().as_f32(),
            ))),
            Param::Fooglers(FooglersParam::Level(synth_core::NormalizedValue::new(
                x.level.as_normalized().as_f32(),
            ))),
        ],
        NodeDefinition::FractalOsc(x) => vec![
            Param::FractalOsc(FractalOscParam::Roughness(
                synth_core::NormalizedValue::new(x.roughness.as_normalized().as_f32()),
            )),
            Param::FractalOsc(FractalOscParam::FractalSpacing(
                synth_core::NormalizedValue::new(x.spacing.as_normalized().as_f32()),
            )),
            Param::FractalOsc(FractalOscParam::Dispersion(
                synth_core::NormalizedValue::new(x.dispersion.as_normalized().as_f32()),
            )),
            Param::FractalOsc(FractalOscParam::Spread(synth_core::NormalizedValue::new(
                x.spread.as_normalized().as_f32(),
            ))),
            Param::FractalOsc(FractalOscParam::Level(synth_core::NormalizedValue::new(
                x.level.as_normalized().as_f32(),
            ))),
            Param::FractalOsc(FractalOscParam::GlideTime(synth_core::Seconds::new(
                x.glide_time.as_seconds().as_f32(),
            ))),
        ],
        NodeDefinition::GranularOsc(x) => vec![
            Param::GranularOsc(GranularParam::GrainSize(synth_core::Milliseconds::new(
                x.grain_size.as_milliseconds().as_f32(),
            ))),
            Param::GranularOsc(GranularParam::Density(synth_core::NormalizedValue::new(
                x.density.as_normalized().as_f32(),
            ))),
            Param::GranularOsc(GranularParam::Position(synth_core::NormalizedValue::new(
                x.position.as_normalized().as_f32(),
            ))),
            Param::GranularOsc(GranularParam::PositionSpread(
                synth_core::NormalizedValue::new(x.pos_spread.as_normalized().as_f32()),
            )),
            Param::GranularOsc(GranularParam::PitchSpread(
                synth_core::NormalizedValue::new(x.pitch_spread.as_normalized().as_f32()),
            )),
            Param::GranularOsc(GranularParam::PanSpread(synth_core::NormalizedValue::new(
                x.pan_spread.as_normalized().as_f32(),
            ))),
            Param::GranularOsc(GranularParam::Freeze(x.freeze)),
            Param::GranularOsc(GranularParam::Window(exact(x.window))),
            Param::GranularOsc(GranularParam::Source(exact(x.source))),
            Param::GranularOsc(GranularParam::Level(synth_core::Gain::new(
                x.level.as_gain().as_f32(),
            ))),
            Param::GranularOsc(GranularParam::GlideTime(synth_core::Seconds::new(
                x.glide_time.as_seconds().as_f32(),
            ))),
        ],
        NodeDefinition::KeyboardPanner(x) => vec![
            Param::KeyboardPanner(KeyboardPannerParam::Spread(
                synth_core::NormalizedValue::new(x.spread.as_normalized().as_f32()),
            )),
            Param::KeyboardPanner(KeyboardPannerParam::CenterNote(synth_core::MidiNote::new(
                x.center.as_u8(),
            ))),
            Param::KeyboardPanner(KeyboardPannerParam::Curve(synth_core::BipolarValue::new(
                x.curve.as_bipolar().as_f32(),
            ))),
            Param::KeyboardPanner(KeyboardPannerParam::Invert(exact(x.invert))),
        ],
        NodeDefinition::KineticModulator(x) => vec![
            Param::Kinetic(KineticParam::Duration(synth_core::Seconds::new(
                x.duration.as_seconds().as_f32(),
            ))),
            Param::Kinetic(KineticParam::CurveType(exact(x.curve))),
            Param::Kinetic(KineticParam::Overshoot(synth_core::NormalizedValue::new(
                x.overshoot.as_normalized().as_f32(),
            ))),
            Param::Kinetic(KineticParam::LoopMode(exact(x.loop_mode))),
            Param::Kinetic(KineticParam::Bipolar(x.bipolar)),
            Param::Kinetic(KineticParam::Retrigger(x.retrigger)),
        ],
        NodeDefinition::LaSynth(x) => vec![
            Param::LaSynth(LaSynthParam::AttackType(synth_core::NormalizedValue::new(
                x.attack_type.as_normalized().as_f32(),
            ))),
            Param::LaSynth(LaSynthParam::AttackTime(synth_core::Milliseconds::new(
                x.attack_time.as_milliseconds().as_f32(),
            ))),
            Param::LaSynth(LaSynthParam::AttackLevel(synth_core::NormalizedValue::new(
                x.attack_level.as_normalized().as_f32(),
            ))),
            Param::LaSynth(LaSynthParam::CrossfadeTime(synth_core::Milliseconds::new(
                x.x_fade_time.as_milliseconds().as_f32(),
            ))),
            Param::LaSynth(LaSynthParam::Brightness(synth_core::NormalizedValue::new(
                x.brightness.as_normalized().as_f32(),
            ))),
        ],
        NodeDefinition::MathOscillator(x) => vec![
            Param::MathOscillator(MathOscillatorParam::Algorithm(exact(x.algorithm))),
            Param::MathOscillator(MathOscillatorParam::Frequency(synth_core::Hertz::new(
                x.frequency.as_hertz().as_f32(),
            ))),
            Param::MathOscillator(MathOscillatorParam::ParamA(
                synth_core::NormalizedValue::new(x.param_a.as_normalized().as_f32()),
            )),
            Param::MathOscillator(MathOscillatorParam::ParamB(
                synth_core::NormalizedValue::new(x.param_b.as_normalized().as_f32()),
            )),
            Param::MathOscillator(MathOscillatorParam::ParamC(
                synth_core::NormalizedValue::new(x.param_c.as_normalized().as_f32()),
            )),
            Param::MathOscillator(MathOscillatorParam::Level(synth_core::Gain::new(
                x.level.as_gain().as_f32(),
            ))),
            Param::MathOscillator(MathOscillatorParam::GlideTime(synth_core::Seconds::new(
                x.glide_time.as_seconds().as_f32(),
            ))),
        ],
        NodeDefinition::PadSynth(x) => vec![
            Param::PadSynth(PadSynthParam::Bandwidth(synth_core::NormalizedValue::new(
                x.bandwidth.as_normalized().as_f32(),
            ))),
            Param::PadSynth(PadSynthParam::Tilt(synth_core::NormalizedValue::new(
                x.tilt.as_normalized().as_f32(),
            ))),
            Param::PadSynth(PadSynthParam::Detune(synth_core::NormalizedValue::new(
                x.detune.as_normalized().as_f32(),
            ))),
            Param::PadSynth(PadSynthParam::BaseFreq(synth_core::Hertz::new(
                x.base_freq.as_hertz().as_f32(),
            ))),
            Param::PadSynth(PadSynthParam::Level(synth_core::NormalizedValue::new(
                x.level.as_normalized().as_f32(),
            ))),
        ],
        NodeDefinition::PhaseVocoder(x) => vec![
            Param::PhaseVocoder(PhaseVocoderParam::PitchShift(synth_core::Semitones::new(
                x.pitch_shift.as_semitones().as_f32(),
            ))),
            Param::PhaseVocoder(PhaseVocoderParam::Freeze(x.freeze)),
            Param::PhaseVocoder(PhaseVocoderParam::FftSize(exact(x.fft_size))),
            Param::PhaseVocoder(PhaseVocoderParam::Mix(synth_core::NormalizedValue::new(
                x.mix.as_normalized().as_f32(),
            ))),
        ],
        NodeDefinition::PitchTracker(x) => vec![
            Param::PitchTracker(PitchTrackerParam::Sensitivity(
                synth_core::NormalizedValue::new(x.sensitivity.as_normalized().as_f32()),
            )),
            Param::PitchTracker(PitchTrackerParam::MinFreq(synth_core::Hertz::new(
                x.min_freq.as_hertz().as_f32(),
            ))),
            Param::PitchTracker(PitchTrackerParam::MaxFreq(synth_core::Hertz::new(
                x.max_freq.as_hertz().as_f32(),
            ))),
            Param::PitchTracker(PitchTrackerParam::Smoothing(
                synth_core::NormalizedValue::new(x.smoothing.as_normalized().as_f32()),
            )),
        ],
        NodeDefinition::RandomGates(x) => vec![
            Param::RandomGates(RandomGatesParam::Density(synth_core::NormalizedValue::new(
                x.density.as_normalized().as_f32(),
            ))),
            Param::RandomGates(RandomGatesParam::Seed(x.seed.as_u32())),
            Param::RandomGates(RandomGatesParam::BurstProbability(
                synth_core::NormalizedValue::new(x.burst.as_normalized().as_f32()),
            )),
            Param::RandomGates(RandomGatesParam::GateLength(
                synth_core::NormalizedValue::new(x.gate_len.as_normalized().as_f32()),
            )),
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
            Param::SidOscillator(SidOscillatorParam::Model(exact(x.model))),
            Param::SidOscillator(SidOscillatorParam::Clock(exact(x.clock))),
            Param::SidOscillator(SidOscillatorParam::Quality(exact(x.quality))),
            Param::SidOscillator(SidOscillatorParam::DcBlock(x.dc_block)),
            Param::SidOscillator(SidOscillatorParam::Level(synth_core::Gain::new(
                x.level.as_gain().as_f32(),
            ))),
            Param::SidOscillator(SidOscillatorParam::GlideTime(synth_core::Seconds::new(
                x.glide_time.as_seconds().as_f32(),
            ))),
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
            Param::SpatialPanner(SpatialPannerParam::X(synth_core::BipolarValue::new(
                x.x.as_bipolar().as_f32(),
            ))),
            Param::SpatialPanner(SpatialPannerParam::Y(synth_core::BipolarValue::new(
                x.y.as_bipolar().as_f32(),
            ))),
            Param::SpatialPanner(SpatialPannerParam::Z(synth_core::BipolarValue::new(
                x.z.as_bipolar().as_f32(),
            ))),
            Param::SpatialPanner(SpatialPannerParam::Diffusion(
                synth_core::NormalizedValue::new(x.diffusion.as_normalized().as_f32()),
            )),
            Param::SpatialPanner(SpatialPannerParam::ErLevel(
                synth_core::NormalizedValue::new(x.er_level.as_normalized().as_f32()),
            )),
            Param::SpatialPanner(SpatialPannerParam::DirectLevel(
                synth_core::NormalizedValue::new(x.direct_level.as_normalized().as_f32()),
            )),
            Param::SpatialPanner(SpatialPannerParam::Absorption(
                synth_core::NormalizedValue::new(x.absorption.as_normalized().as_f32()),
            )),
            Param::SpatialPanner(SpatialPannerParam::AirAbsorption(
                synth_core::NormalizedValue::new(x.air_absorption.as_normalized().as_f32()),
            )),
            Param::SpatialPanner(SpatialPannerParam::Distance(
                synth_core::NormalizedValue::new(x.distance.as_normalized().as_f32()),
            )),
        ],
        NodeDefinition::SpectralBlur(x) => vec![
            Param::SpectralBlur(SpectralBlurParam::FftSize(exact(x.fft_size))),
            Param::SpectralBlur(SpectralBlurParam::BlurTime(
                synth_core::NormalizedValue::new(x.blur_time.as_normalized().as_f32()),
            )),
            Param::SpectralBlur(SpectralBlurParam::BlurFreq(
                synth_core::NormalizedValue::new(x.blur_freq.as_normalized().as_f32()),
            )),
            Param::SpectralBlur(SpectralBlurParam::Freeze(x.freeze)),
            Param::SpectralBlur(SpectralBlurParam::Mix(synth_core::NormalizedValue::new(
                x.mix.as_normalized().as_f32(),
            ))),
        ],
        NodeDefinition::TuringMachine(x) => vec![
            Param::TuringMachine(TuringMachineParam::MutationRate(
                synth_core::NormalizedValue::new(x.mutation.as_normalized().as_f32()),
            )),
            Param::TuringMachine(TuringMachineParam::Range(synth_core::NormalizedValue::new(
                x.range.as_normalized().as_f32(),
            ))),
            Param::TuringMachine(TuringMachineParam::Scale(exact(x.scale))),
            Param::TuringMachine(TuringMachineParam::Length(synth_core::StepCount::new(
                x.length.as_u8(),
            ))),
        ],
        NodeDefinition::VectorMixer(x) => vec![
            Param::VectorMixer(VectorMixerParam::X(synth_core::BipolarValue::new(
                x.x.as_bipolar().as_f32(),
            ))),
            Param::VectorMixer(VectorMixerParam::Y(synth_core::BipolarValue::new(
                x.y.as_bipolar().as_f32(),
            ))),
        ],
        NodeDefinition::VocalTract(x) => vec![
            Param::VocalTract(VocalTractParam::Tongue(synth_core::NormalizedValue::new(
                x.tongue.as_normalized().as_f32(),
            ))),
            Param::VocalTract(VocalTractParam::Constriction(
                synth_core::NormalizedValue::new(x.constriction.as_normalized().as_f32()),
            )),
            Param::VocalTract(VocalTractParam::Lips(synth_core::NormalizedValue::new(
                x.lips.as_normalized().as_f32(),
            ))),
            Param::VocalTract(VocalTractParam::Length(synth_core::NormalizedValue::new(
                x.length.as_normalized().as_f32(),
            ))),
            Param::VocalTract(VocalTractParam::Nasality(synth_core::NormalizedValue::new(
                x.nasality.as_normalized().as_f32(),
            ))),
            Param::VocalTract(VocalTractParam::Breathiness(
                synth_core::NormalizedValue::new(x.breathiness.as_normalized().as_f32()),
            )),
            Param::VocalTract(VocalTractParam::Level(synth_core::NormalizedValue::new(
                x.level.as_normalized().as_f32(),
            ))),
        ],
        NodeDefinition::VoiceSynth(x) => vec![
            Param::VoiceSynth(VoiceSynthParam::Vowel(synth_core::NormalizedValue::new(
                x.vowel.as_normalized().as_f32(),
            ))),
            Param::VoiceSynth(VoiceSynthParam::FormantShift(
                synth_core::NormalizedValue::new(x.formant_shift.as_normalized().as_f32()),
            )),
            Param::VoiceSynth(VoiceSynthParam::Breathiness(
                synth_core::NormalizedValue::new(x.breathiness.as_normalized().as_f32()),
            )),
            Param::VoiceSynth(VoiceSynthParam::OpenQuotient(
                synth_core::NormalizedValue::new(x.open_quotient.as_normalized().as_f32()),
            )),
            Param::VoiceSynth(VoiceSynthParam::Tilt(synth_core::NormalizedValue::new(
                x.tilt.as_normalized().as_f32(),
            ))),
            Param::VoiceSynth(VoiceSynthParam::VibratoRate(synth_core::Hertz::new(
                x.vibrato_rate.as_hertz().as_f32(),
            ))),
            Param::VoiceSynth(VoiceSynthParam::VibratoDepth(synth_core::Cents::new(
                x.vibrato_depth.as_cents().as_f32(),
            ))),
            Param::VoiceSynth(VoiceSynthParam::UnisonVoices(
                synth_core::NormalizedValue::new(x.unison_voices.as_normalized().as_f32()),
            )),
            Param::VoiceSynth(VoiceSynthParam::UnisonDetune(synth_core::Cents::new(
                x.unison_detune.as_cents().as_f32(),
            ))),
            Param::VoiceSynth(VoiceSynthParam::UnisonSpread(
                synth_core::NormalizedValue::new(x.unison_spread.as_normalized().as_f32()),
            )),
            Param::VoiceSynth(VoiceSynthParam::Level(synth_core::NormalizedValue::new(
                x.level.as_normalized().as_f32(),
            ))),
        ],
        NodeDefinition::MidSide(v) => vec![
            Param::MidSide(MidSideParam::Width(synth_core::NormalizedValue::new(
                v.width.as_normalized().as_f32(),
            ))),
            Param::MidSide(MidSideParam::MidGain(synth_core::Decibels::new(
                v.mid_gain.as_decibels().as_f32(),
            ))),
            Param::MidSide(MidSideParam::SideGain(synth_core::Decibels::new(
                v.side_gain.as_decibels().as_f32(),
            ))),
            Param::MidSide(MidSideParam::Rotation(synth_core::BipolarValue::new(
                v.rotation.as_bipolar().as_f32(),
            ))),
            Param::MidSide(MidSideParam::Mix(synth_core::NormalizedValue::new(
                v.mix.as_normalized().as_f32(),
            ))),
        ],
        NodeDefinition::TiltEq(v) => vec![
            Param::TiltEq(TiltEqParam::Tilt(synth_core::BipolarValue::new(
                v.tilt.as_bipolar().as_f32(),
            ))),
            Param::TiltEq(TiltEqParam::CenterFreq(synth_core::Hertz::new(
                v.center_freq.as_hertz().as_f32(),
            ))),
            Param::TiltEq(TiltEqParam::Mix(synth_core::NormalizedValue::new(
                v.mix.as_normalized().as_f32(),
            ))),
        ],
        NodeDefinition::Distortion(v) => vec![
            Param::Distortion(DistortionParam::Mode(exact(v.mode))),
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
    use synth_project_v2::{format::FormatReadLimits, identity::GraphId};
    use synth_v1_import::{
        authoring::saved_mod_pool::LegacyModParameterCount,
        conversion::{
            catalogue::Catalogue, parameter_object::*, project::SourceRecordFieldCount, source::*,
        },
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
