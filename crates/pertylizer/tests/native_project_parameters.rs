//! Real V1 wire values and factory/set/get behavior against canonical preparation.
use pertylizer::{
    module_factory,
    patch::{ModuleState, ParamValue},
};
use serde_json::json;
use synth_core::{AudioEffect, ModuleDescriptor, ModuleParam, PolyModule, params::*};
use synth_project_v2::{graph::NodeDefinition, identity::NodeId};
use synth_v1_import::authoring::saved_parameters::{
    LegacyParameterLookup, SavedNativeParameterDraft, SavedNativeParameters, SavedParameterBytes,
    SavedParameterCount, SavedParameterError, SavedParameterLimits, SavedValueEncoding,
    prepare_saved_native_parameters,
};
#[allow(unused_imports)]
use synth_v1_import::prelude::*;

const KINDS: [ModuleType; 67] = [
    ModuleType::Amplifier,
    ModuleType::AudioInput,
    ModuleType::Chorus,
    ModuleType::Compressor,
    ModuleType::Delay,
    ModuleType::Distortion,
    ModuleType::Envelope,
    ModuleType::Eq,
    ModuleType::Filter,
    ModuleType::Lfo,
    ModuleType::Limiter,
    ModuleType::Waveshaper,
    ModuleType::Phaser,
    ModuleType::Univibe,
    ModuleType::Flanger,
    ModuleType::EnsembleChorus,
    ModuleType::TransientShaper,
    ModuleType::CrossoverSplitter,
    ModuleType::FrequencyShifter,
    ModuleType::ModalResonator,
    ModuleType::BbdDelay,
    ModuleType::ReverseGateReverb,
    ModuleType::GranularFx,
    ModuleType::ShimmerReverb,
    ModuleType::Vocoder,
    ModuleType::SubOscillator,
    ModuleType::AdditiveOsc,
    ModuleType::AmFormant,
    ModuleType::MechanicalNoise,
    ModuleType::RingMod,
    ModuleType::LadderFilter,
    ModuleType::FormantFilter,
    ModuleType::BodyResonance,
    ModuleType::EnvelopeFollower,
    ModuleType::DriftGenerator,
    ModuleType::BeatDetector,
    ModuleType::ChaoticOsc,
    ModuleType::Convolver,
    ModuleType::Euclidean,
    ModuleType::Fof,
    ModuleType::Fooglers,
    ModuleType::FractalOsc,
    ModuleType::GranularOsc,
    ModuleType::KeyboardPanner,
    ModuleType::KineticModulator,
    ModuleType::LaSynth,
    ModuleType::MathOscillator,
    ModuleType::PadSynth,
    ModuleType::PhaseVocoder,
    ModuleType::PitchTracker,
    ModuleType::RandomGates,
    ModuleType::SidOscillator,
    ModuleType::SpatialPanner,
    ModuleType::SpectralBlur,
    ModuleType::TuringMachine,
    ModuleType::VectorMixer,
    ModuleType::VocalTract,
    ModuleType::VoiceSynth,
    ModuleType::MidSide,
    ModuleType::Mixer,
    ModuleType::Mseg,
    ModuleType::Noise,
    ModuleType::Oscillator,
    ModuleType::Reverb,
    ModuleType::StereoOutput,
    ModuleType::TiltEq,
    ModuleType::WavetableOsc,
];
fn owner() -> NodeId {
    NodeId::try_from(91_u64).unwrap()
}
fn limits() -> SavedParameterLimits {
    SavedParameterLimits {
        bytes: SavedParameterBytes::new(65_536),
        entries: SavedParameterCount::new(256),
    }
}
enum Host {
    Module(Box<dyn PolyModule>),
    Effect(Box<dyn AudioEffect>),
}
impl Host {
    fn new(kind: ModuleType) -> (Self, ModuleDescriptor) {
        if kind.is_effect() {
            let (module, descriptor) = module_factory::create_effect(kind).unwrap();
            (Self::Effect(module), descriptor)
        } else {
            let (module, descriptor) = module_factory::create_voice_module(kind).unwrap();
            (Self::Module(module), descriptor)
        }
    }
    fn snapshot(&mut self, kind: ModuleType) -> Vec<Param> {
        let mut parameters = match self {
            Self::Module(value) => value.get_params(),
            Self::Effect(value) => value.get_params(),
        };
        if kind == ModuleType::Mseg {
            parameters.retain(|parameter| {
                !matches!(
                    parameter,
                    Param::Mseg(
                        MsegParam::SegmentTime(..)
                            | MsegParam::SegmentLevel(..)
                            | MsegParam::SegmentCurve(..)
                    )
                )
            });
            let Self::Module(module) = self else {
                unreachable!()
            };
            for slot in 0..16_u8 {
                for template in [
                    Param::Mseg(MsegParam::SegmentTime(slot, synth_core::Seconds::ZERO)),
                    Param::Mseg(MsegParam::SegmentLevel(
                        slot,
                        synth_core::NormalizedValue::MIN,
                    )),
                    Param::Mseg(MsegParam::SegmentCurve(
                        slot,
                        synth_core::BipolarValue::CENTER,
                    )),
                ] {
                    let raw = module.get_param(&template).unwrap();
                    assert!(raw.is_finite());
                    let typed = template.with_f32(raw);
                    assert_eq!(typed.as_f32().to_bits(), raw.to_bits());
                    parameters.push(typed);
                }
            }
        }
        parameters
    }
    /// Invoke the actual V1 scalar/choice decoder and setter. Lookup and map
    /// iteration mirror the independently inspected session/project_apply paths.
    fn load(
        &mut self,
        module: &ModuleState,
        descriptor: &ModuleDescriptor,
        lookup: LegacyParameterLookup,
    ) {
        for (key, value) in &module.parameters {
            let declaration = match lookup {
                LegacyParameterLookup::Patch => descriptor.find_parameter(key),
                LegacyParameterLookup::GlobalEffect => descriptor
                    .parameters
                    .iter()
                    .find(|parameter| parameter.type_id == *key),
            }
            .unwrap();
            let parameter = value.to_param(declaration);
            match self {
                Self::Module(value) => value.set_param(parameter),
                Self::Effect(value) => value.set_param(parameter),
            }
        }
    }
    fn set(&mut self, parameter: Param) {
        match self {
            Self::Module(value) => value.set_param(parameter),
            Self::Effect(value) => value.set_param(parameter),
        }
    }
    fn saved_values(
        &self,
        descriptor: &ModuleDescriptor,
    ) -> std::collections::BTreeMap<String, ParamValue> {
        let values = match self {
            Self::Module(value) => value.get_params(),
            Self::Effect(value) => value.get_params(),
        };
        descriptor
            .parameters
            .iter()
            .filter_map(|declaration| {
                values
                    .iter()
                    .find(|parameter| parameter.same_kind(&declaration.id))
                    .map(|parameter| {
                        (
                            declaration.type_id.clone(),
                            ParamValue::from_param(parameter, declaration),
                        )
                    })
            })
            .collect()
    }
}
fn source(kind: ModuleType, parameters: &str) -> ModuleState {
    serde_json::from_str(&format!("{{\"id\":\"{}-1\",\"type\":{},\"position\":{{\"x\":0.0,\"y\":0.0}},\"parameters\":{parameters}}}", kind.prefix(), serde_json::to_string(&kind).unwrap())).unwrap()
}
fn prepare(
    kind: ModuleType,
    text: &str,
    lookup: LegacyParameterLookup,
) -> Result<(SavedNativeParameterDraft, Vec<Param>), SavedParameterError> {
    let (mut host, descriptor) = Host::new(kind);
    let constructor = host.snapshot(kind);
    let saved = SavedNativeParameters::parse(owner(), text, limits())?;
    let draft =
        prepare_saved_native_parameters(owner(), kind, &constructor, &descriptor, &saved, lookup)?;
    host.load(&source(kind, text), &descriptor, lookup);
    Ok((draft, host.snapshot(kind)))
}
fn admit(draft: &SavedNativeParameterDraft, effective: &[Param]) {
    let admitted = draft.admit(effective).unwrap();
    assert_eq!(
        serde_json::to_string(admitted.definition()).unwrap(),
        serde_json::to_string(draft.definition()).unwrap()
    );
    assert_eq!(admitted.defaulted_fields(), draft.defaulted_fields());
    assert_eq!(admitted.resolutions().len(), draft.resolutions().len());
    let consumed = admitted.into_definition();
    assert_eq!(
        serde_json::to_string(&consumed).unwrap(),
        serde_json::to_string(draft.definition()).unwrap()
    );
}
#[test]
fn every_empty_saved_parameter_object_reconstructs_actual_constructor_state_and_admits() {
    for kind in KINDS {
        let (draft, effective) = prepare(kind, "{}", LegacyParameterLookup::Patch).unwrap();
        assert!(draft.resolutions().is_empty());
        assert!(!draft.defaulted_fields().is_empty());
        admit(&draft, &effective);
        if kind.is_effect() {
            let (draft, effective) =
                prepare(kind, "{}", LegacyParameterLookup::GlobalEffect).unwrap();
            admit(&draft, &effective);
        }
    }
    let (draft, _) = prepare(ModuleType::Delay, "{}", LegacyParameterLookup::Patch).unwrap();
    let NodeDefinition::Delay(value) = draft.definition() else {
        unreachable!()
    };
    assert_eq!(
        value.high_cut_position.as_normalized().as_f32(),
        0.393_939_4
    );
    assert_ne!(value.high_cut_position.as_normalized().as_f32(), 0.4);
}
#[test]
fn saved_physical_and_wide_integer_intent_survives_while_unqualified_v1_clamps_refuse_admission() {
    for (kind, text, field) in [
        (ModuleType::Eq, r#"{"mid_q":9.0}"#, "mid_q"),
        (ModuleType::Chorus, r#"{"voices":9}"#, "voices"),
        (ModuleType::Oscillator, r#"{"unison":200}"#, "unison_voices"),
    ] {
        let (draft, effective) = prepare(kind, text, LegacyParameterLookup::Patch).unwrap();
        let encoded = serde_json::to_value(draft.definition()).unwrap();
        let fields = encoded.as_object().unwrap().values().next().unwrap();
        assert_eq!(
            fields[field],
            if kind == ModuleType::Oscillator {
                json!(200)
            } else if kind == ModuleType::Eq {
                json!(9.0)
            } else {
                json!(9)
            }
        );
        let error = draft.admit(&effective).unwrap_err();
        assert!(
            matches!(&error, SavedParameterError::Fidelity { differences, .. } if differences.iter().any(|value| value.field().ends_with(field))),
            "{error}"
        );
        assert_eq!(
            draft.resolutions()[0].raw(),
            if kind == ModuleType::Eq {
                "9.0"
            } else if kind == ModuleType::Chorus {
                "9"
            } else {
                "200"
            }
        );
        assert_eq!(
            serde_json::to_value(draft.definition()).unwrap(),
            encoded,
            "failed admission destroyed authored draft"
        );
    }
}
#[test]
fn source_btree_order_and_legacy_patch_lookup_drive_delay_alias_resolution() {
    for text in [
        r#"{"time":0.125,"time_left":0.25}"#,
        r#"{"TIME_RIGHT":0.375,"time":0.125}"#,
        r#"{"time_right":0.375,"TIME":0.125}"#,
        r#"{"Time Right":0.375,"time":0.125}"#,
        r#"{"Time R":0.375,"time":0.125}"#,
    ] {
        let (draft, effective) =
            prepare(ModuleType::Delay, text, LegacyParameterLookup::Patch).unwrap();
        admit(&draft, &effective);
        assert_eq!(draft.resolutions().len(), 2);
        assert!(
            draft
                .resolutions()
                .iter()
                .any(|row| !row.shadowed_paths().is_empty())
        );
        assert_eq!(draft.defaulted_fields().len(), 6);
    }
    let (draft, _) = prepare(
        ModuleType::Delay,
        r#"{"TIME_RIGHT":0.375,"time":0.125}"#,
        LegacyParameterLookup::Patch,
    )
    .unwrap();
    let NodeDefinition::Delay(value) = draft.definition() else {
        unreachable!()
    };
    assert_eq!(
        value.time_right.as_seconds().as_f32(),
        0.125,
        "later macro must beat upper-case side key"
    );
    assert!(
        prepare(
            ModuleType::Delay,
            r#"{"TIME_RIGHT":0.375}"#,
            LegacyParameterLookup::GlobalEffect
        )
        .is_err()
    );
    let (draft, effective) = prepare(
        ModuleType::Delay,
        r#"{"time":0.125,"time_right":0.375}"#,
        LegacyParameterLookup::GlobalEffect,
    )
    .unwrap();
    admit(&draft, &effective);
    let (reversed, _) = prepare(
        ModuleType::Delay,
        r#"{"time_right":0.375,"time":0.125}"#,
        LegacyParameterLookup::GlobalEffect,
    )
    .unwrap();
    assert_eq!(
        serde_json::to_string(draft.definition()).unwrap(),
        serde_json::to_string(reversed.definition()).unwrap()
    );
    assert!(
        prepare(
            ModuleType::Delay,
            r#"{"Time R":0.375}"#,
            LegacyParameterLookup::GlobalEffect
        )
        .is_err()
    );
}
#[test]
fn legacy_numeric_boolean_integer_and_choice_encodings_are_explicit_and_match_actual_v1() {
    for (kind, text, encoding) in [
        (
            ModuleType::Amplifier,
            r#"{"cv_bipolar":0.75}"#,
            SavedValueEncoding::LegacyNumericBoolean,
        ),
        (
            ModuleType::Oscillator,
            r#"{"unison":2.7}"#,
            SavedValueEncoding::LegacyNumericInteger,
        ),
        (
            ModuleType::Oscillator,
            r#"{"waveform":1.0}"#,
            SavedValueEncoding::LegacyNumericChoice,
        ),
        (
            ModuleType::Oscillator,
            r#"{"waveform":10.000e-1}"#,
            SavedValueEncoding::LegacyNumericChoice,
        ),
        (
            ModuleType::WavetableOsc,
            r#"{"octave":-1.5}"#,
            SavedValueEncoding::LegacyNumericInteger,
        ),
    ] {
        let (draft, effective) = prepare(kind, text, LegacyParameterLookup::Patch).unwrap();
        assert_eq!(draft.resolutions()[0].encoding(), encoding);
        admit(&draft, &effective);
    }
    let (draft, effective) = prepare(
        ModuleType::Amplifier,
        r#"{"cv_bipolar":false}"#,
        LegacyParameterLookup::Patch,
    )
    .unwrap();
    admit(&draft, &effective);
}
#[test]
fn raw_parameter_midpoints_follow_actual_untagged_v1_before_boolean_integer_and_continuous_use() {
    for (kind, text) in [
        (
            ModuleType::Amplifier,
            r#"{"cv_bipolar":0.5000000298023224}"#,
        ),
        (ModuleType::Oscillator, r#"{"unison":1.4999999403953553}"#),
        (ModuleType::Amplifier, r#"{"level":0.5000000298023224}"#),
    ] {
        let (draft, effective) = prepare(kind, text, LegacyParameterLookup::Patch).unwrap();
        admit(&draft, &effective);
    }
    let source: ParamValue = serde_json::from_str("0.5000000298023224").unwrap();
    assert!(matches!(source,ParamValue::Float(value) if value==0.5));
    for text in [
        r#"{"sustain":1.00000000000000001}"#,
        r#"{"sustain":-0.00000000000000001}"#,
        r#"{"attack":1e-100}"#,
    ] {
        assert!(prepare(ModuleType::Envelope, text, LegacyParameterLookup::Patch).is_err());
    }
}
#[test]
fn original_decimal_tokens_are_checked_before_narrowing_or_alias_shadowing() {
    for text in [
        r#"{"sustain":1.00000000000000001}"#,
        r#"{"attack":1e-100}"#,
        r#"{"attack":1e1000}"#,
        r#"{"sustain":"0.5"}"#,
    ] {
        assert!(
            prepare(ModuleType::Envelope, text, LegacyParameterLookup::Patch).is_err(),
            "{text}"
        );
    }
    assert!(
        prepare(
            ModuleType::Delay,
            r#"{"TIME":-1,"time":0.25}"#,
            LegacyParameterLookup::Patch
        )
        .is_err()
    );
    let (draft, effective) = prepare(
        ModuleType::Oscillator,
        r#"{"detune":-0.0}"#,
        LegacyParameterLookup::Patch,
    )
    .unwrap();
    let NodeDefinition::Oscillator(value) = draft.definition() else {
        unreachable!()
    };
    assert_eq!(
        value.detune.as_cents().as_f32().to_bits(),
        (-0.0_f32).to_bits()
    );
    admit(&draft, &effective);
}
#[test]
fn malformed_unknown_reference_and_duplicate_inputs_refuse_without_an_admitted_candidate() {
    for text in [
        r#"{"cutof":20}"#,
        r#"{"waveform":"not_a_waveform"}"#,
        r#"{"waveform":-1}"#,
        r#"{"waveform":0.5}"#,
        r#"{"waveform":0.999999999999999999}"#,
        r#"{"waveform":2.0000000000000000001}"#,
        r#"{"waveform":999}"#,
        r#"{"frequency":{"sample_id":18446744073709551615}}"#,
    ] {
        assert!(
            prepare(ModuleType::Oscillator, text, LegacyParameterLookup::Patch).is_err(),
            "{text}"
        );
    }
    assert!(matches!(
        SavedNativeParameters::parse(owner(), r#"{"level":1,"level":2}"#, limits()),
        Err(SavedParameterError::Duplicate { .. })
    ));
    assert!(SavedNativeParameters::parse(owner(), "[]", limits()).is_err());
    assert!(SavedNativeParameters::parse(owner(), "{} true", limits()).is_err());
    for kind in [
        ModuleType::Sampler,
        ModuleType::ModMatrix,
        ModuleType::Script,
        ModuleType::AudioScript,
    ] {
        assert!(prepare(kind, "{}", LegacyParameterLookup::Patch).is_err());
    }
    assert!(
        prepare(
            ModuleType::Envelope,
            "{}",
            LegacyParameterLookup::GlobalEffect
        )
        .is_err()
    );
}

#[test]
fn exact_integer_authored_counts_do_not_pass_through_the_legacy_float_route() {
    let (draft, effective) = prepare(
        ModuleType::Oscillator,
        r#"{"unison":20000001}"#,
        LegacyParameterLookup::Patch,
    )
    .unwrap();
    let NodeDefinition::Oscillator(value) = draft.definition() else {
        unreachable!()
    };
    assert_eq!(value.unison_voices.as_u32(), 20_000_001);
    assert!(matches!(
        draft.admit(&effective),
        Err(SavedParameterError::Fidelity { .. })
    ));
}
#[test]
fn exact_parser_capacities_and_one_over_limits_are_enforced() {
    let text = r#"{"level":0.5}"#;
    let exact = SavedParameterLimits {
        bytes: SavedParameterBytes::new(text.len()),
        entries: SavedParameterCount::new(1),
    };
    let _exact = SavedNativeParameters::parse(owner(), text, exact).unwrap();
    assert!(matches!(
        SavedNativeParameters::parse(
            owner(),
            text,
            SavedParameterLimits {
                bytes: SavedParameterBytes::new(text.len() - 1),
                ..exact
            }
        ),
        Err(SavedParameterError::Bytes { .. })
    ));
    assert!(matches!(
        SavedNativeParameters::parse(
            owner(),
            text,
            SavedParameterLimits {
                entries: SavedParameterCount::new(0),
                ..exact
            }
        ),
        Err(SavedParameterError::Entries { .. })
    ));
}
#[test]
fn incomplete_effective_snapshots_refuse_and_dormant_saved_mseg_values_survive() {
    let (draft, effective) = prepare(
        ModuleType::Mseg,
        r#"{"segments":1,"seg15_time":3.25,"seg15_level":0.375}"#,
        LegacyParameterLookup::Patch,
    )
    .unwrap();
    let NodeDefinition::Mseg(value) = draft.definition() else {
        unreachable!()
    };
    assert_eq!(value.active_count().as_u8(), 1);
    assert_eq!(value.segments()[15].time.as_seconds().as_f32(), 3.25);
    admit(&draft, &effective);
    assert!(draft.admit(&effective[..effective.len() - 1]).is_err());
}

#[test]
fn getter_derived_v1_wire_values_cross_all_reference_free_kinds_and_descriptor_controls() {
    let mut cases = 0;
    let mut admitted = 0;
    let mut refused = Vec::new();
    for kind in KINDS {
        let (_, descriptor) = Host::new(kind);
        for declaration in &descriptor.parameters {
            let controls = declaration.choices.as_ref().map_or_else(
                || {
                    vec![
                        declaration.range.min,
                        declaration.range.max,
                        declaration.range.min
                            + (declaration.range.max - declaration.range.min) * 0.375,
                    ]
                },
                |choices| {
                    (0..choices.len())
                        .map(|index| f32::from(u16::try_from(index).unwrap()))
                        .collect()
                },
            );
            for requested in controls {
                let (mut host, descriptor) = Host::new(kind);
                host.set(declaration.id.with_f32(requested));
                let saved = serde_json::to_string(&host.saved_values(&descriptor)).unwrap();
                let (draft, effective) =
                    prepare(kind, &saved, LegacyParameterLookup::Patch).unwrap();
                match draft.admit(&effective) {
                    Ok(qualified) => {
                        assert_eq!(
                            qualified.resolutions().len(),
                            source(kind, &saved).parameters.len()
                        );
                        admitted += 1;
                    }
                    Err(SavedParameterError::Fidelity { differences, .. }) => {
                        refused.push(format!(
                            "{kind:?}.{} {requested}: {differences:?}",
                            declaration.type_id
                        ))
                    }
                    Err(error) => panic!("{kind:?}.{} {requested}: {error}", declaration.type_id),
                }
                cases += 1;
            }
        }
    }
    println!(
        "saved_value_corpus cases={cases} admitted={admitted} value_fidelity_refusals={}",
        refused.len()
    );
    assert!(cases > 500);
    assert!(
        refused.is_empty(),
        "non-idempotent V1 emitted parameter values: {refused:#?}"
    );
}

#[test]
fn the_real_session_control_snapshot_is_not_an_effective_delay_macro_load_snapshot() {
    use pertylizer::{InstrumentId, ModuleId, SynthEngine, patch::Patch, session::SynthSession};
    use std::sync::Arc;
    use synth_core::{
        AudioCallbackContext, AudioProcessor, BufferSize, ChannelCount, StreamInfo,
        audio::DeviceSampleRate,
    };
    for text in [
        r#"{"TIME_RIGHT":0.375,"time":0.125}"#,
        r#"{"time":0.125,"time_left":0.25}"#,
    ] {
        let (mut engine, handle) = SynthEngine::new();
        engine.on_stream_start(&StreamInfo {
            sample_rate: DeviceSampleRate::CD_QUALITY,
            buffer_size: BufferSize::new(64),
            channels: ChannelCount::Stereo,
            output_latency: std::time::Duration::ZERO,
            input_latency: None,
        });
        let session = SynthSession::new(handle.command_sender(), Arc::clone(&handle.state));
        session
            .add_instrument_with_id(InstrumentId::FIRST, "Saved value conformance")
            .unwrap();
        let module = source(ModuleType::Delay, text);
        let module_id: ModuleId = module.id.parse().unwrap();
        let mut patch = Patch::new("Actual loader control");
        patch.add_module(module);
        let loaded = session.apply_patch(InstrumentId::FIRST, &patch);
        assert!(loaded.errors.is_empty(), "{:?}", loaded.errors);
        let context = AudioCallbackContext {
            sample_rate: DeviceSampleRate::CD_QUALITY,
            frames: 64,
            channels: 2,
            stream_time: 0.0,
            sample_position: 0,
            output_latency: synth_core::Seconds::ZERO,
        };
        let mut output = [0.0; 128];
        for _ in 0..4 {
            engine.process(&mut output, &context);
        }
        assert_eq!(session.dropped_commands(), 0);
        let loaded = handle
            .state
            .shared_graph
            .get_module(InstrumentId::FIRST, module_id)
            .unwrap();
        let (draft, actual_private_effect) =
            prepare(ModuleType::Delay, text, LegacyParameterLookup::Patch).unwrap();
        admit(&draft, &actual_private_effect);
        assert!(
            matches!(
                draft.admit(&loaded.parameters),
                Err(SavedParameterError::Fidelity { .. })
            ),
            "a control cache must not stand in for actual effect getter state"
        );
        assert!(session.wait_for_pending_commands(0));
        let song = Arc::new(synth_sequencer::SharedSong::new(
            synth_sequencer::Song::new("Actual saved parameters"),
        ));
        let library = Arc::new(std::sync::RwLock::new(
            synth_sampler::SampleLibrary::default(),
        ));
        let saved = pertylizer::project_apply::build_project_from_engine(
            &session,
            &song,
            &library,
            Default::default(),
        );
        let saved_module = saved
            .instruments
            .iter()
            .find(|instrument| instrument.id == InstrumentId::FIRST)
            .unwrap()
            .patch
            .modules
            .iter()
            .find(|module| module.id.parse::<ModuleId>().unwrap() == module_id)
            .unwrap();
        let (saved_draft, reloaded_effective) = prepare(
            ModuleType::Delay,
            &serde_json::to_string(&saved_module.parameters).unwrap(),
            LegacyParameterLookup::Patch,
        )
        .unwrap();
        admit(&saved_draft, &reloaded_effective);
        assert_ne!(
            serde_json::to_string(saved_draft.definition()).unwrap(),
            serde_json::to_string(draft.definition()).unwrap(),
            "an already lost alias update cannot be recovered from saved cache values"
        );
    }
}

#[test]
fn an_old_save_that_omits_dormant_mseg_edits_reconstructs_defaults_without_claiming_recovery() {
    let (mut host, descriptor) = Host::new(ModuleType::Mseg);
    host.set(Param::Mseg(MsegParam::SegmentTime(
        15,
        synth_core::Seconds::new(3.25),
    )));
    let saved = host.saved_values(&descriptor);
    assert!(!saved.contains_key("seg15_time"));
    let (draft, effective) = prepare(
        ModuleType::Mseg,
        &serde_json::to_string(&saved).unwrap(),
        LegacyParameterLookup::Patch,
    )
    .unwrap();
    let NodeDefinition::Mseg(value) = draft.definition() else {
        unreachable!()
    };
    assert_eq!(value.segments()[15].time.as_seconds().as_f32(), 0.1);
    assert!(
        draft
            .defaulted_fields()
            .iter()
            .any(|field| field == "/segments/15/time")
    );
    admit(&draft, &effective);
    assert!(
        draft.admit(&host.snapshot(ModuleType::Mseg)).is_err(),
        "pre-save runtime state is not a load snapshot"
    );
}

mod whole_modules {
    use super::*;
    use synth_project_v2::identity::GraphId;
    use synth_v1_import::authoring::saved_modules::{
        DefaultedModuleField, SavedModuleBytes, SavedModuleCount, SavedModuleError,
        SavedModuleLimits, SavedModuleSourceKey, SavedNativeModuleBatchDraft,
        SavedNativeModuleContext, SavedNativeModuleEffective, SavedNativeModules,
    };

    fn graph() -> GraphId {
        GraphId::try_from(88_u64).unwrap()
    }
    fn node(value: u64) -> NodeId {
        NodeId::try_from(value).unwrap()
    }
    pub(super) fn key(value: &str) -> SavedModuleSourceKey {
        SavedModuleSourceKey::try_from(value.to_owned()).unwrap()
    }
    pub(super) fn module_limits() -> SavedModuleLimits {
        SavedModuleLimits {
            bytes: SavedModuleBytes::new(262_144),
            modules: SavedModuleCount::new(KINDS.len() + 2),
            parameters: limits(),
        }
    }
    pub(super) fn context(kind: ModuleType, source: &str, target: u64) -> SavedNativeModuleContext {
        let (mut host, descriptor) = Host::new(kind);
        SavedNativeModuleContext {
            source: key(source),
            node: node(target),
            kind,
            constructor: host.snapshot(kind),
            descriptor,
        }
    }
    pub(super) fn declaration(context: &SavedNativeModuleContext, params: &str) -> ModuleState {
        let mut state = source(context.kind, params);
        state.id = context.source.as_str().to_owned();
        state.description = format!("  saved {:?}: α\n\\\"  ", context.kind);
        state.position = pertylizer::patch::Position::new(-173.125, 4096.25);
        state
    }
    /// The actual ModuleState decoder and actual private factory/load/get path.
    /// This is a module-value oracle; it does not invoke legacy ID/graph loading.
    pub(super) fn loaded(
        text: &str,
        contexts: &[SavedNativeModuleContext],
    ) -> Vec<SavedNativeModuleEffective> {
        let modules: Vec<ModuleState> = serde_json::from_str(text).unwrap();
        modules
            .iter()
            .map(|state| {
                let context = contexts
                    .iter()
                    .find(|context| context.source.as_str() == state.id)
                    .unwrap();
                assert_eq!(context.kind, state.module_type);
                let (mut host, descriptor) = Host::new(context.kind);
                host.load(state, &descriptor, LegacyParameterLookup::Patch);
                SavedNativeModuleEffective {
                    node: context.node,
                    parameters: host.snapshot(context.kind),
                }
            })
            .collect()
    }
    fn prepare(
        text: &str,
        contexts: &[SavedNativeModuleContext],
    ) -> Result<SavedNativeModuleBatchDraft, SavedModuleError> {
        SavedNativeModules::parse(graph(), text, module_limits())?.prepare(contexts)
    }
    fn materialized(text: &str, contexts: &[SavedNativeModuleContext]) -> serde_json::Value {
        let draft = prepare(text, contexts).unwrap();
        assert_eq!(draft.graph(), graph());
        let admitted = draft.admit(&loaded(text, contexts)).unwrap();
        assert_eq!(admitted.graph(), graph());
        let (owner, nodes, layouts) = admitted.into_parts();
        assert_eq!(owner, graph());
        json!({"nodes":nodes,"positions":layouts})
    }
    #[test]
    fn all_reference_free_module_objects_keep_actual_metadata_and_parameters() {
        let contexts: Vec<_> = KINDS
            .iter()
            .enumerate()
            .map(|(index, kind)| {
                context(
                    *kind,
                    &format!("opaque-source-{index}"),
                    100 + u64::try_from(index).unwrap(),
                )
            })
            .collect();
        let mut states: Vec<_> = contexts
            .iter()
            .map(|context| declaration(context, "{}"))
            .collect();
        for (state, context) in states.iter_mut().zip(&contexts) {
            let (host, _) = Host::new(context.kind);
            state.parameters = host.saved_values(&context.descriptor);
        }
        let text = serde_json::to_string(&states).unwrap();
        let draft = prepare(&text, &contexts).unwrap();
        assert_eq!(draft.modules().len(), KINDS.len());
        for module in draft.modules() {
            let source = states
                .iter()
                .find(|state| state.id == module.source().as_str())
                .unwrap();
            assert_eq!(module.kind(), source.module_type);
            assert_eq!(module.description(), source.description);
            assert_eq!(module.position().x.as_f32(), source.position.x);
            assert_eq!(module.position().y.as_f32(), source.position.y);
            assert!(!module.parameters().resolutions().is_empty());
            assert!(
                module
                    .defaulted_fields()
                    .contains(&DefaultedModuleField::Scripts)
            );
        }
        let actual = materialized(&text, &contexts);
        assert_eq!(actual["nodes"].as_array().unwrap().len(), KINDS.len());
        assert_eq!(actual["positions"].as_array().unwrap().len(), KINDS.len());
        for (index, state) in states.iter().enumerate() {
            assert_eq!(actual["nodes"][index]["description"], state.description);
            assert_eq!(
                actual["positions"][index]["node"],
                actual["nodes"][index]["id"]
            );
        }
    }
    #[test]
    fn explicit_binding_is_independent_of_order_prefixes_and_source_spelling() {
        // Deliberately misleading prefixes and equal source-local ordinals.
        let mut contexts = vec![
            context(ModuleType::Amplifier, "osc-1", 303),
            context(ModuleType::Oscillator, "amp-1", 101),
        ];
        let mut states: Vec<_> = contexts
            .iter()
            .map(|context| declaration(context, "{}"))
            .collect();
        let first = materialized(&serde_json::to_string(&states).unwrap(), &contexts);
        contexts.reverse();
        states.reverse();
        assert_eq!(
            first,
            materialized(&serde_json::to_string(&states).unwrap(), &contexts)
        );
        contexts[0].source = key("renamed / opaque α");
        states[0].id = contexts[0].source.as_str().to_owned();
        assert_eq!(
            first,
            materialized(&serde_json::to_string(&states).unwrap(), &contexts)
        );
        assert_eq!(
            first["nodes"][0]["id"],
            serde_json::to_value(node(101)).unwrap()
        );
        assert_eq!(
            first["nodes"][1]["id"],
            serde_json::to_value(node(303)).unwrap()
        );
    }
    #[test]
    fn missing_optional_legacy_fields_are_distinct_from_explicit_empty_and_null() {
        let contexts = [context(ModuleType::Envelope, "env-1", 101)];
        let base = r#"{"id":"env-1","type":"envelope","position":{"x":0,"y":-0.0}}"#;
        let omitted = format!("[{base}]");
        let explicit = format!(
            "[{},\"description\":\"\",\"parameters\":{{}},\"scripts\":{{}}}}]",
            &base[..base.len() - 1]
        );
        let missing = prepare(&omitted, &contexts).unwrap();
        assert_eq!(
            missing.modules()[0].defaulted_fields(),
            [
                DefaultedModuleField::Description,
                DefaultedModuleField::Parameters,
                DefaultedModuleField::Scripts
            ]
        );
        assert!(
            prepare(&explicit, &contexts).unwrap().modules()[0]
                .defaulted_fields()
                .is_empty()
        );
        assert_eq!(
            materialized(&omitted, &contexts),
            materialized(&explicit, &contexts)
        );
        for field in ["description", "parameters", "scripts"] {
            let text = format!("[{},\"{field}\":null}}]", &base[..base.len() - 1]);
            assert!(prepare(&text, &contexts).is_err(), "{text}");
        }
    }
    #[test]
    fn module_boundaries_and_every_unknown_duplicate_or_missing_field_refuse() {
        let contexts = [context(ModuleType::Amplifier, "amp-1", 101)];
        let base = r#"{"id":"amp-1","type":"amplifier","position":{"x":1.25,"y":2.5}}"#;
        for extra in [
            r#""id":"amp-1""#,
            r#""type":"amplifier""#,
            r#""position":{"x":1,"y":2}"#,
            r#""description":"a","description":"b""#,
            r#""parameters":{},"parameters":{}"#,
            r#""scripts":{},"scripts":{}"#,
            r#""hover":true"#,
            r#""scripts":{"1":"out=1;"}"#,
        ] {
            let text = format!("[{},{} }}]", &base[..base.len() - 1], extra);
            assert!(prepare(&text, &contexts).is_err(), "{text}");
        }
        let mut value: serde_json::Value = serde_json::from_str(base).unwrap();
        for field in ["id", "type", "position"] {
            let mut missing = value.clone();
            missing.as_object_mut().unwrap().remove(field);
            assert!(prepare(&serde_json::to_string(&vec![missing]).unwrap(), &contexts).is_err());
        }
        for position in [
            r#"{"x":1e-100,"y":0}"#,
            r#"{"x":1e1000,"y":0}"#,
            r#"{"x":0,"y":0,"z":0}"#,
            r#"{"x":0,"x":1,"y":0}"#,
        ] {
            let text = format!(r#"[{{"id":"amp-1","type":"amplifier","position":{position}}}]"#);
            assert!(prepare(&text, &contexts).is_err(), "{text}");
        }
        value["type"] = json!("unknown");
        assert!(prepare(&serde_json::to_string(&vec![value]).unwrap(), &contexts).is_err());
        let duplicate_params = r#"[{"id":"amp-1","type":"amplifier","position":{"x":0,"y":0},"parameters":{"level":0.5,"level":0.75}}]"#;
        assert!(matches!(
            prepare(duplicate_params, &contexts),
            Err(SavedModuleError::Parameters(
                SavedParameterError::Duplicate { .. }
            ))
        ));
    }
    #[test]
    fn missing_extra_duplicate_and_mismatched_identity_bindings_refuse_atomically() {
        let context = context(ModuleType::Amplifier, "amp-1", 101);
        let state = declaration(&context, "{}");
        let text = serde_json::to_string(&vec![&state]).unwrap();
        assert!(prepare(&text, &[]).is_err());
        assert!(prepare(&text, &[context.clone(), context.clone()]).is_err());
        let mut reused = context.clone();
        reused.source = key("another-source");
        assert!(prepare(&text, &[context.clone(), reused.clone()]).is_err());
        reused.node = node(102);
        assert!(prepare(&text, &[context.clone(), reused]).is_err());
        let mut wrong = context.clone();
        wrong.kind = ModuleType::Oscillator;
        assert!(prepare(&text, &[wrong]).is_err());
        assert!(
            prepare(
                &serde_json::to_string(&vec![&state, &state]).unwrap(),
                &[context]
            )
            .is_err()
        );
        assert!(SavedModuleSourceKey::try_from(String::new()).is_err());
        for kind in [
            ModuleType::Sampler,
            ModuleType::ModMatrix,
            ModuleType::Script,
            ModuleType::AudioScript,
        ] {
            let (mut host, descriptor) = Host::new(ModuleType::Amplifier);
            let context = SavedNativeModuleContext {
                source: key("source"),
                node: node(101),
                kind,
                constructor: host.snapshot(ModuleType::Amplifier),
                descriptor,
            };
            let text = serde_json::to_string(&vec![declaration(&context, "{}")]).unwrap();
            assert!(prepare(&text, &[context]).is_err(), "{kind:?}");
        }
    }
    #[test]
    fn batch_admission_refuses_later_value_loss_and_missing_foreign_duplicate_snapshots() {
        let contexts = [
            context(ModuleType::Amplifier, "amp-1", 101),
            context(ModuleType::Eq, "equ-1", 202),
        ];
        let states = [
            declaration(&contexts[0], r#"{"level":0.5}"#),
            declaration(&contexts[1], r#"{"mid_q":9.0}"#),
        ];
        let text = serde_json::to_string(&states).unwrap();
        let draft = prepare(&text, &contexts).unwrap();
        let effective = loaded(&text, &contexts);
        assert!(
            matches!(draft.admit(&effective),Err(SavedModuleError::Parameters(SavedParameterError::Fidelity{owner,..})) if owner==node(202))
        );
        assert_eq!(draft.modules().len(), 2);
        assert_eq!(
            serde_json::to_value(draft.modules()[1].parameters().definition()).unwrap()["eq"]["mid_q"],
            json!(9.0)
        );
        assert!(draft.admit(&effective[..1]).is_err());
        assert!(
            draft
                .admit(&[effective[0].clone(), effective[0].clone()])
                .is_err()
        );
        let mut foreign = effective[0].clone();
        foreign.node = node(404);
        assert!(draft.admit(&[foreign]).is_err());
        let empty = SavedNativeModules::parse(graph(), "[]", module_limits())
            .unwrap()
            .prepare(&[])
            .unwrap();
        let (_, nodes, positions) = empty.admit(&[]).unwrap().into_parts();
        assert!(nodes.is_empty() && positions.is_empty());
    }
    #[test]
    fn raw_array_and_nested_parameter_caps_are_exact_and_checked_before_payload_decode() {
        let context = context(ModuleType::Amplifier, "amp-1", 101);
        let text = serde_json::to_string(&vec![declaration(&context, "{}")]).unwrap();
        let mut capacities = module_limits();
        capacities.bytes = SavedModuleBytes::new(text.len());
        capacities.modules = SavedModuleCount::new(1);
        assert!(
            SavedNativeModules::parse(graph(), &text, capacities)
                .unwrap()
                .prepare(std::slice::from_ref(&context))
                .is_ok()
        );
        capacities.bytes = SavedModuleBytes::new(text.len() - 1);
        assert!(matches!(
            SavedNativeModules::parse(graph(), &text, capacities),
            Err(SavedModuleError::Bytes { .. })
        ));
        capacities.bytes = SavedModuleBytes::new(262_144);
        capacities.modules = SavedModuleCount::new(0);
        assert!(matches!(
            SavedNativeModules::parse(graph(), "[{}]", capacities),
            Err(SavedModuleError::Count { .. })
        ));
        assert!(SavedNativeModules::parse(graph(), "[]", capacities).is_ok());
        capacities.modules = SavedModuleCount::new(1);
        assert!(matches!(
            SavedNativeModules::parse(graph(), "[{},{}]", capacities),
            Err(SavedModuleError::Count { .. })
        ));
        capacities.parameters.entries = SavedParameterCount::new(0);
        let populated =
            serde_json::to_string(&vec![declaration(&context, r#"{"level":0.5}"#)]).unwrap();
        assert!(matches!(
            SavedNativeModules::parse(graph(), &populated, capacities)
                .unwrap()
                .prepare(std::slice::from_ref(&context)),
            Err(SavedModuleError::Parameters(
                SavedParameterError::Entries { .. }
            ))
        ));
        capacities.parameters.entries = SavedParameterCount::new(1);
        capacities.parameters.bytes = SavedParameterBytes::new(1);
        assert!(matches!(
            SavedNativeModules::parse(graph(), &text, capacities)
                .unwrap()
                .prepare(&[context]),
            Err(SavedModuleError::Parameters(
                SavedParameterError::Bytes { .. }
            ))
        ));
        for invalid in ["{}", "null", "[{}] trailing", "[null]"] {
            let parsed = SavedNativeModules::parse(graph(), invalid, module_limits());
            assert!(
                parsed.is_err() || parsed.unwrap().prepare(&[]).is_err(),
                "{invalid}"
            );
        }
    }
}

#[path = "../../synth_project_v2/tests/support/note_rack_fixture.rs"]
mod legacy_identity_fixture;
mod legacy_module_identities {
    use super::whole_modules::{context, declaration, key, loaded, module_limits};
    use super::*;
    use synth_project_v2::{
        authoring::revision::{
            DocumentRevisionOwner, OpenInstanceCount, OpenInstanceRegistry, SnapshotEffect,
        },
        identity::{GraphId, NodeId, ProjectNamespace},
    };
    use synth_v1_import::authoring::{
        copy::legacy_modules::{
            LegacyModuleAddress, LegacyModuleIdentityError, LegacyModuleIdentityPlan,
        },
        saved_modules::{SavedNativeModuleContext, SavedNativeModules},
    };
    pub(super) fn owner(token: u8, namespace: u8, floor: u64) -> DocumentRevisionOwner {
        let (mut candidate, assets) = legacy_identity_fixture::fixture();
        candidate.allocation = serde_json::from_value(json!({
            "namespace": ProjectNamespace::from_bytes([namespace;16]),
            "high_water": floor.max(candidate.allocation.high_water().as_u64()).to_string()
        }))
        .unwrap();
        OpenInstanceRegistry::new(OpenInstanceCount::new(8))
            .open_with(candidate, assets, |bytes| {
                bytes.fill(token);
                Ok(())
            })
            .unwrap()
    }
    pub(super) fn graph(owner: &DocumentRevisionOwner) -> GraphId {
        owner.snapshot().document().data().master.effects.id
    }
    pub(super) fn input(owner: &DocumentRevisionOwner, text: &str) -> SavedNativeModules {
        SavedNativeModules::parse(graph(owner), text, module_limits()).unwrap()
    }
    fn text(kind: ModuleType, source: &str) -> String {
        serde_json::to_string(&vec![declaration(&context(kind, source, 1), "{}")]).unwrap()
    }
    pub(super) fn contexts(plan: &LegacyModuleIdentityPlan) -> Vec<SavedNativeModuleContext> {
        plan.bindings()
            .map(|binding| {
                let mut result = context(binding.address().kind(), binding.source().as_str(), 1);
                result.node = binding.node();
                result
            })
            .collect()
    }
    #[test]
    fn actual_v1_parser_agrees_for_all_types_aliases_invalid_forms_and_every_u16() {
        fn compare(text: &str) {
            let actual = text.parse::<synth_engine::ModuleId>();
            let converted = text.parse::<LegacyModuleAddress>();
            match (actual, converted) {
                (Ok(actual), Ok(converted)) => {
                    assert_eq!(actual.module_type, converted.kind(), "{text}");
                    assert_eq!(actual.instance, converted.instance().as_u16(), "{text}");
                    assert_eq!(actual.to_string(), converted.to_string(), "{text}");
                }
                (Err(_), Err(_)) => {}
                (actual, converted) => panic!("{text:?}: V1={actual:?}, converted={converted:?}"),
            }
        }
        let mut cases = 0;
        let kinds: Vec<_> = ModuleType::all().collect();
        assert_eq!(kinds.len(), 75);
        for kind in kinds {
            for suffix in [
                "0", "00", "+0", "1", "01", "+1", "65535", "065535", "+65535", "65536", "-1", "",
                "1.0", " 1", "1 ", "0x1", "١", "++1",
            ] {
                compare(&format!("{}-{suffix}", kind.prefix()));
                cases += 1;
            }
            for spelling in [
                format!("{}-1", kind.prefix().to_uppercase()),
                format!("{}-1", kind.name()),
                format!("{}-1-extra", kind.prefix()),
                kind.prefix().to_owned(),
            ] {
                compare(&spelling);
                cases += 1;
            }
        }
        for instance in 0..=u16::MAX {
            for spelling in [
                format!("osc-{instance}"),
                format!("osc-0{instance}"),
                format!("osc-+{instance}"),
            ] {
                compare(&spelling);
                cases += 1;
            }
        }
        for invalid in [
            "",
            "-",
            "-1",
            "unknown-1",
            "limiter-1",
            " osc-1",
            "osc--1",
            "osc-+",
            "osc-1-",
            "osc-6553500000000000000",
            "osc-\n1",
        ] {
            compare(invalid);
            cases += 1;
        }
        println!(
            "legacy_module_identity_parser cases={cases} kinds=75 exhaustive_u16_spellings=196608"
        );
        assert_eq!(cases, 198_269);
    }
    #[test]
    fn normalized_alias_references_share_one_fresh_id_and_source_order_does_not_mint_identity() {
        let owner = owner(1, 9, 100);
        let states = [
            declaration(&context(ModuleType::Oscillator, "osc-01", 1), "{}"),
            declaration(&context(ModuleType::Envelope, "env-+1", 1), "{}"),
        ];
        let first = owner
            .plan_legacy_module_identities(input(&owner, &serde_json::to_string(&states).unwrap()))
            .unwrap();
        let second = owner
            .plan_legacy_module_identities(input(
                &owner,
                &serde_json::to_string(&[&states[1], &states[0]]).unwrap(),
            ))
            .unwrap();
        assert_eq!(first.graph(), graph(&owner));
        assert_eq!(
            first.candidate_allocation().namespace(),
            ProjectNamespace::from_bytes([9; 16])
        );
        assert_eq!(first.candidate_allocation().high_water().as_u64(), 102);
        let mappings: Vec<_> = first.bindings().map(|b| (b.address(), b.node())).collect();
        assert_eq!(
            mappings,
            second
                .bindings()
                .map(|b| (b.address(), b.node()))
                .collect::<Vec<_>>()
        );
        for alias in ["osc-1", "osc-01", "osc-+1", "osc-0001"] {
            let source = first.qualify(&key(alias)).unwrap();
            let cloned = source.clone();
            assert_eq!(first.remap(&source).unwrap(), first.remap(&cloned).unwrap());
            assert_eq!(
                first.remap(&source).unwrap(),
                NodeId::try_from(101_u64).unwrap()
            );
        }
        assert_eq!(
            owner
                .snapshot()
                .document()
                .data()
                .allocation
                .high_water()
                .as_u64(),
            100
        );
        assert!(first.check_destination(&owner).is_ok());
    }
    #[test]
    fn duplicate_normalized_declarations_mismatched_kinds_and_malformed_ids_refuse_before_allocation()
     {
        let owner = owner(2, 9, 100);
        let before = owner.snapshot();
        for pair in [
            ("osc-1", "osc-1"),
            ("osc-1", "osc-01"),
            ("osc-+1", "osc-001"),
        ] {
            let states = [
                declaration(&context(ModuleType::Oscillator, pair.0, 1), "{}"),
                declaration(&context(ModuleType::Oscillator, pair.1, 2), "{}"),
            ];
            assert!(matches!(
                owner.plan_legacy_module_identities(input(
                    &owner,
                    &serde_json::to_string(&states).unwrap()
                )),
                Err(LegacyModuleIdentityError::Duplicate { .. })
            ));
        }
        assert!(matches!(
            owner.plan_legacy_module_identities(input(
                &owner,
                &text(ModuleType::Oscillator, "amp-1")
            )),
            Err(LegacyModuleIdentityError::KindMismatch { .. })
        ));
        for invalid in ["oscillator-1", "OSC-1", "osc-65536", "osc--1", "osc-1-x"] {
            assert!(matches!(
                owner.plan_legacy_module_identities(input(
                    &owner,
                    &text(ModuleType::Oscillator, invalid)
                )),
                Err(LegacyModuleIdentityError::Parse { .. })
            ));
        }
        let foreign =
            SavedNativeModules::parse(GraphId::try_from(999_u64).unwrap(), "[]", module_limits())
                .unwrap();
        assert!(matches!(
            owner.plan_legacy_module_identities(foreign),
            Err(LegacyModuleIdentityError::DestinationGraph { .. })
        ));
        assert_eq!(owner.snapshot().revision(), before.revision());
        assert_eq!(
            serde_json::to_string(owner.snapshot().document()).unwrap(),
            serde_json::to_string(before.document()).unwrap()
        );
    }
    #[test]
    fn equal_ordinals_in_distinct_captures_and_namespaces_cannot_exchange_source_tokens() {
        let owner_a = owner(3, 9, 100);
        let owner_b = owner(3, 10, 100);
        let bytes = text(ModuleType::Oscillator, "osc-1");
        let first = owner_a
            .plan_legacy_module_identities(input(&owner_a, &bytes))
            .unwrap();
        let second = owner_a
            .plan_legacy_module_identities(input(&owner_a, &bytes))
            .unwrap();
        let foreign = owner_b
            .plan_legacy_module_identities(input(&owner_b, &bytes))
            .unwrap();
        let source = first.qualify(&key("osc-01")).unwrap();
        assert_eq!(
            first.bindings().next().unwrap().node(),
            foreign.bindings().next().unwrap().node()
        );
        assert_ne!(
            first.candidate_allocation().namespace(),
            foreign.candidate_allocation().namespace()
        );
        for other in [&second, &foreign] {
            assert!(matches!(
                other.remap(&source),
                Err(LegacyModuleIdentityError::ForeignSourceToken)
            ));
        }
        assert!(matches!(
            first.qualify(&key("env-1")),
            Err(LegacyModuleIdentityError::Missing { .. })
        ));
        assert!(matches!(
            first.qualify(&key("not-an-id")),
            Err(LegacyModuleIdentityError::Parse { .. })
        ));
        assert!(matches!(
            first.check_destination(&owner_b),
            Err(LegacyModuleIdentityError::DestinationNotCurrent)
        ));
    }
    #[test]
    fn content_only_publication_distinct_equal_token_owner_and_reopen_invalidate_destination_checks()
     {
        let mut owner_a = owner(4, 9, 100);
        let equal_token_owner = owner(4, 9, 100);
        assert_eq!(
            owner_a.snapshot().revision(),
            equal_token_owner.snapshot().revision()
        );
        let plan = owner_a
            .plan_legacy_module_identities(input(&owner_a, &text(ModuleType::Delay, "dly-1")))
            .unwrap();
        assert!(matches!(
            plan.check_destination(&equal_token_owner),
            Err(LegacyModuleIdentityError::DestinationNotCurrent)
        ));
        let mut changed = owner_a.snapshot().document().data().clone();
        changed.metadata.name = "content-only edit".into();
        let prepared = owner_a
            .prepare(
                owner_a.snapshot().revision().expected(),
                changed,
                owner_a.snapshot().assets().clone(),
            )
            .unwrap();
        assert_eq!(
            owner_a.commit(prepared).unwrap().effect(),
            SnapshotEffect::Published
        );
        assert!(matches!(
            plan.check_destination(&owner_a),
            Err(LegacyModuleIdentityError::DestinationNotCurrent)
        ));
        let reopened = owner(5, 9, 100);
        assert!(matches!(
            plan.check_destination(&reopened),
            Err(LegacyModuleIdentityError::DestinationNotCurrent)
        ));
    }
    #[test]
    fn all_reference_free_value_hosts_use_planned_bindings_and_foreign_contexts_refuse() {
        let owner = owner(6, 9, 100);
        let states: Vec<_> = KINDS
            .iter()
            .map(|kind| declaration(&context(*kind, &format!("{}-01", kind.prefix()), 1), "{}"))
            .collect();
        let bytes = serde_json::to_string(&states).unwrap();
        let plan = owner
            .plan_legacy_module_identities(input(&owner, &bytes))
            .unwrap();
        let contexts = contexts(&plan);
        let draft = plan.prepare_modules(&contexts).unwrap();
        let (_, nodes, positions) = draft
            .admit(&loaded(&bytes, &contexts))
            .unwrap()
            .into_parts();
        assert_eq!(nodes.len(), KINDS.len());
        assert_eq!(positions.len(), KINDS.len());
        for (node, position) in nodes.iter().zip(&positions) {
            assert_eq!(node.id, position.node);
            assert!(plan.bindings().any(|b| b.node() == node.id));
        }
        let mut wrong = contexts.clone();
        wrong[0].node = NodeId::try_from(900_u64).unwrap();
        assert!(matches!(
            plan.prepare_modules(&wrong),
            Err(LegacyModuleIdentityError::Context { .. })
        ));
        wrong = contexts.clone();
        wrong[0].kind = ModuleType::Sampler;
        assert!(matches!(
            plan.prepare_modules(&wrong),
            Err(LegacyModuleIdentityError::Context { .. })
        ));
        wrong = contexts.clone();
        wrong[0].source = key("foreign-1");
        assert!(matches!(
            plan.prepare_modules(&wrong),
            Err(LegacyModuleIdentityError::Context { .. })
        ));
        assert!(plan.prepare_modules(&contexts[..17]).is_err());
        assert!(
            plan.prepare_modules(&[contexts[0].clone(), contexts[0].clone()])
                .is_err()
        );
    }
    #[test]
    fn exhaustion_empty_plan_and_actual_validated_publication_keep_allocation_transactional() {
        let exhausted = owner(7, 9, u64::MAX - 1);
        let states = [
            declaration(&context(ModuleType::Delay, "dly-1", 1), "{}"),
            declaration(&context(ModuleType::Reverb, "rev-1", 2), "{}"),
        ];
        let before = exhausted.snapshot();
        assert!(matches!(
            exhausted.plan_legacy_module_identities(input(
                &exhausted,
                &serde_json::to_string(&states).unwrap()
            )),
            Err(LegacyModuleIdentityError::Allocation(_))
        ));
        assert_eq!(before.revision(), exhausted.snapshot().revision());
        assert_eq!(
            before.document().data().allocation,
            exhausted.snapshot().document().data().allocation
        );
        let empty = exhausted
            .plan_legacy_module_identities(input(&exhausted, "[]"))
            .unwrap();
        assert_eq!(
            empty.candidate_allocation(),
            &before.document().data().allocation
        );
        assert_eq!(empty.bindings().len(), 0);
        let mut owner = owner(8, 9, 100);
        let bytes = text(ModuleType::Delay, "dly-01");
        let plan = owner
            .plan_legacy_module_identities(input(&owner, &bytes))
            .unwrap();
        let contexts = contexts(&plan);
        let (_, nodes, _) = plan
            .prepare_modules(&contexts)
            .unwrap()
            .admit(&loaded(&bytes, &contexts))
            .unwrap()
            .into_parts();
        let id = nodes[0].id;
        let mut candidate = owner.snapshot().document().data().clone();
        candidate.allocation = plan.candidate_allocation().clone();
        candidate.master.effects.nodes = nodes;
        candidate.master.effect_order = vec![id];
        plan.check_destination(&owner).unwrap();
        let prepared = owner
            .prepare(
                plan.destination().revision().expected(),
                candidate,
                owner.snapshot().assets().clone(),
            )
            .unwrap();
        assert_eq!(
            owner.commit(prepared).unwrap().effect(),
            SnapshotEffect::Published
        );
        assert_eq!(
            owner.snapshot().document().data().master.effects.nodes[0].id,
            id
        );
        assert_eq!(
            owner
                .snapshot()
                .document()
                .data()
                .allocation
                .high_water()
                .as_u64(),
            101
        );
        assert!(plan.check_destination(&owner).is_err());
    }
}

mod legacy_voice_graph {
    use super::legacy_module_identities::{contexts, owner};
    use super::whole_modules::{context, declaration, module_limits};
    use super::*;
    use synth_core::{AudioBuffer, PortName, ProcessContext, SampleCount};
    use synth_project_v2::{
        authoring::revision::DocumentRevisionOwner,
        graph::GraphEndpoint,
        identity::{GraphId, NodeId},
    };
    use synth_v1_import::authoring::{
        copy::legacy_modules::{
            LegacyModuleIdentityPlan,
            connections::{
                LegacyConnectionBytes, LegacyConnectionCount, LegacyConnectionDisposition,
                LegacyConnectionError, LegacyConnectionLimits, PreparedLegacyVoiceTopology,
                SavedLegacyConnections,
            },
        },
        saved_modules::SavedNativeModules,
    };
    fn limits() -> LegacyConnectionLimits {
        LegacyConnectionLimits {
            bytes: LegacyConnectionBytes::new(262_144),
            connections: LegacyConnectionCount::new(4096),
        }
    }
    fn plan(
        owner: &DocumentRevisionOwner,
        kinds: &[(ModuleType, u16)],
    ) -> (
        LegacyModuleIdentityPlan,
        Vec<synth_v1_import::authoring::saved_modules::SavedNativeModuleContext>,
    ) {
        let modules: Vec<_> = kinds
            .iter()
            .map(|(kind, index)| {
                declaration(
                    &context(*kind, &format!("{}-{index}", kind.prefix()), 1),
                    "{}",
                )
            })
            .collect();
        let graph = owner.snapshot().document().data().master.effects.id;
        let source = SavedNativeModules::parse(
            graph,
            &serde_json::to_string(&modules).unwrap(),
            module_limits(),
        )
        .unwrap();
        let plan = owner.plan_legacy_module_identities(source).unwrap();
        let ctx = contexts(&plan);
        (plan, ctx)
    }
    fn prepare(
        plan: &LegacyModuleIdentityPlan,
        ctx: &[synth_v1_import::authoring::saved_modules::SavedNativeModuleContext],
        text: &str,
    ) -> Result<PreparedLegacyVoiceTopology, LegacyConnectionError> {
        plan.prepare_voice_connections(
            &SavedLegacyConnections::parse(plan.graph(), text, limits())?,
            ctx,
        )
    }
    fn oracle(
        ctx: &[synth_v1_import::authoring::saved_modules::SavedNativeModuleContext],
    ) -> synth_engine::ModuleGraph {
        let mut graph = synth_engine::ModuleGraph::new();
        for context in ctx {
            let (module, _) = module_factory::create_voice_module(context.kind).unwrap();
            graph.add_module_with_id(context.source.as_str().parse().unwrap(), module);
        }
        graph
    }
    fn canonical_node(plan: &LegacyModuleIdentityPlan, id: synth_engine::ModuleId) -> NodeId {
        plan.remap(
            &plan
                .qualify(&super::whole_modules::key(&id.to_string()))
                .unwrap(),
        )
        .unwrap()
    }
    fn source_node(plan: &LegacyModuleIdentityPlan, node: NodeId) -> synth_engine::ModuleId {
        plan.bindings()
            .find(|binding| binding.node() == node)
            .unwrap()
            .source()
            .as_str()
            .parse()
            .unwrap()
    }
    #[test]
    fn every_native_voice_descriptor_port_pair_matches_actual_graph_validation_and_order() {
        let owner = owner(1, 29, 100);
        let kinds: Vec<_> = KINDS
            .into_iter()
            .filter(ModuleType::is_voice_module)
            .collect();
        assert_eq!(kinds.len(), 41);
        let mut cases = 0;
        let mut admitted = 0;
        for from in &kinds {
            for to in &kinds {
                let (plan, ctx) = plan(&owner, &[(*from, 1), (*to, 2)]);
                let from_ctx = ctx
                    .iter()
                    .find(|c| c.source.as_str() == format!("{}-1", from.prefix()))
                    .unwrap();
                let to_ctx = ctx
                    .iter()
                    .find(|c| c.source.as_str() == format!("{}-2", to.prefix()))
                    .unwrap();
                for source in &from_ctx.descriptor.ports {
                    for target in &to_ctx.descriptor.ports {
                        let row = json!([{"from":[from_ctx.source.as_str(),source.name.as_str()],"to":[to_ctx.source.as_str(),target.name.as_str()]}]);
                        let converted = prepare(&plan, &ctx, &serde_json::to_string(&row).unwrap());
                        let mut actual = oracle(&ctx);
                        let result = actual.connect(
                            from_ctx.source.as_str().parse().unwrap(),
                            source.name.as_str(),
                            to_ctx.source.as_str().parse().unwrap(),
                            target.name.as_str(),
                        );
                        assert_eq!(
                            converted.is_ok(),
                            result.is_ok(),
                            "{from:?}.{} -> {to:?}.{}: converted={converted:?}, V1={result:?}",
                            source.name,
                            target.name
                        );
                        if let Ok(converted) = converted {
                            admitted += 1;
                            assert_eq!(converted.edges().len(), 1);
                            assert_eq!(converted.candidate_allocation().high_water().as_u64(), 103);
                            let mut output = AudioBuffer::new(16);
                            actual.process(
                                &mut output,
                                &ProcessContext {
                                    samples: SampleCount::new(16),
                                    ..Default::default()
                                },
                            );
                            let order: Vec<_> = actual
                                .processing_order()
                                .iter()
                                .map(|id| canonical_node(&plan, *id))
                                .collect();
                            assert_eq!(converted.processing_order(), order);
                            assert_eq!(
                                converted.edges()[0].from.port.as_str(),
                                source.name.as_str()
                            );
                            assert_eq!(converted.edges()[0].to.port.as_str(), target.name.as_str());
                        }
                        cases += 1;
                    }
                }
            }
        }
        println!(
            "legacy_voice_ports cases={cases} admitted={admitted} kinds={}",
            kinds.len()
        );
        assert!(cases > 1000);
        assert!(admitted > 100);
    }
    #[test]
    fn aliases_stereo_migration_and_duplicate_rows_keep_every_source_disposition() {
        let owner = owner(2, 29, 100);
        let (plan, ctx) = plan(
            &owner,
            &[(ModuleType::Amplifier, 1), (ModuleType::StereoOutput, 1)],
        );
        let rows = r#"[{"from":["amp-01","left"],"to":["out-1","in_l"]},{"from":["amp-+1","out_l"],"to":["out-01","in_l"]},{"from":["amp-1","right"],"to":["out-1","in_r"]}]"#;
        let prepared = prepare(&plan, &ctx, rows).unwrap();
        assert_eq!(prepared.edges().len(), 2);
        assert_eq!(prepared.resolutions().len(), 3);
        assert_eq!(
            prepared.resolutions()[0].edge(),
            prepared.resolutions()[1].edge()
        );
        assert_eq!(
            prepared.resolutions()[1].disposition(),
            LegacyConnectionDisposition::Duplicate
        );
        assert!(prepared.resolutions()[0].source_port_migrated());
        assert!(!prepared.resolutions()[1].source_port_migrated());
        assert!(prepared.resolutions()[2].source_port_migrated());
        assert_eq!(prepared.resolutions()[0].from(), ("amp-01", "left"));
        assert_eq!(prepared.resolutions()[1].to(), ("out-01", "in_l"));
        assert_eq!(
            prepared.resolutions()[0].disposition(),
            LegacyConnectionDisposition::Added
        );
        let mut reversed: Vec<serde_json::Value> = serde_json::from_str(rows).unwrap();
        reversed.reverse();
        let reordered = prepare(&plan, &ctx, &serde_json::to_string(&reversed).unwrap()).unwrap();
        assert_eq!(prepared.edges(), reordered.edges());
        assert_eq!(prepared.output(), reordered.output());
        assert_eq!(prepared.processing_order(), reordered.processing_order());
        let mut actual = oracle(&ctx);
        for edge in prepared.edges() {
            actual
                .connect(
                    source_node(&plan, edge.from.node),
                    edge.from.port.as_str(),
                    source_node(&plan, edge.to.node),
                    edge.to.port.as_str(),
                )
                .unwrap();
        }
        assert_eq!(actual.connections().count(), 2);
        assert_eq!(prepared.candidate_allocation().high_water().as_u64(), 104);
    }
    #[test]
    fn actual_loader_migrates_old_source_stereo_names_before_graph_commands() {
        use pertylizer::{InstrumentId, SynthEngine, patch::Patch, session::SynthSession};
        use std::sync::Arc;
        use synth_core::{
            AudioCallbackContext, AudioProcessor, BufferSize, ChannelCount, StreamInfo,
            audio::DeviceSampleRate,
        };
        for kind in [ModuleType::Amplifier, ModuleType::StereoOutput] {
            let (mut engine, handle) = SynthEngine::new();
            engine.on_stream_start(&StreamInfo {
                sample_rate: DeviceSampleRate::CD_QUALITY,
                buffer_size: BufferSize::new(32),
                channels: ChannelCount::Stereo,
                output_latency: std::time::Duration::ZERO,
                input_latency: None,
            });
            let session = SynthSession::new(handle.command_sender(), Arc::clone(&handle.state));
            session
                .add_instrument_with_id(InstrumentId::FIRST, "Port migration")
                .unwrap();
            let mut patch = Patch::new("Actual source migration");
            patch.add_module(declaration(
                &context(kind, &format!("{}-1", kind.prefix()), 1),
                "{}",
            ));
            patch.add_module(declaration(
                &context(ModuleType::Amplifier, "amp-2", 2),
                "{}",
            ));
            patch.add_connection(&format!("{}-1", kind.prefix()), "left", "amp-2", "in");
            assert!(
                session
                    .apply_patch(InstrumentId::FIRST, &patch)
                    .errors
                    .is_empty()
            );
            let mut output = [0.0; 64];
            let callback = AudioCallbackContext {
                sample_rate: DeviceSampleRate::CD_QUALITY,
                frames: 32,
                channels: 2,
                stream_time: 0.0,
                sample_position: 0,
                output_latency: synth_core::Seconds::ZERO,
            };
            for _ in 0..4 {
                engine.process(&mut output, &callback);
            }
            assert!(session.wait_for_pending_commands(0));
            assert_eq!(session.dropped_commands(), 0);
            let connections = handle
                .state
                .shared_graph
                .get_connections_for_instrument(InstrumentId::FIRST);
            assert_eq!(connections.len(), 1);
            assert_eq!(connections[0].from_port, PortName::OUT_L);
        }
    }
    #[test]
    fn fanin_is_preserved_and_cycles_missing_nodes_and_ports_refuse_atomically() {
        let owner = owner(3, 29, 100);
        let (plan, ctx) = plan(
            &owner,
            &[
                (ModuleType::Amplifier, 1),
                (ModuleType::Amplifier, 2),
                (ModuleType::Amplifier, 3),
            ],
        );
        let rows = r#"[{"from":["amp-1","out"],"to":["amp-3","in"]},{"from":["amp-2","out"],"to":["amp-3","in"]}]"#;
        let prepared = prepare(&plan, &ctx, rows).unwrap();
        assert_eq!(prepared.edges().len(), 2);
        let cycle = r#"[{"from":["amp-1","out"],"to":["amp-2","in"]},{"from":["amp-2","out"],"to":["amp-1","in"]}]"#;
        assert!(prepare(&plan, &ctx, cycle).is_err());
        let mut actual = oracle(&ctx);
        actual
            .connect(
                "amp-1".parse().unwrap(),
                "out",
                "amp-2".parse().unwrap(),
                "in",
            )
            .unwrap();
        assert!(
            actual
                .connect(
                    "amp-2".parse().unwrap(),
                    "out",
                    "amp-1".parse().unwrap(),
                    "in"
                )
                .is_err()
        );
        for (from, port, to, input) in [
            ("amp-1", "out", "amp-1", "in"),
            ("amp-1", "out", "amp-99", "in"),
            ("amp-1", "label", "amp-2", "in"),
            ("amp-1", "in", "amp-2", "out"),
            ("amp-1", "out", "amp-2", "left"),
        ] {
            assert!(
                prepare(
                    &plan,
                    &ctx,
                    &json!([{"from":[from,port],"to":[to,input]}]).to_string()
                )
                .is_err()
            );
        }
        assert_eq!(
            owner
                .snapshot()
                .document()
                .data()
                .allocation
                .high_water()
                .as_u64(),
            100
        );
    }
    fn selected_buffer<'a>(
        graph: &'a synth_engine::ModuleGraph,
        plan: &LegacyModuleIdentityPlan,
        endpoint: Option<&GraphEndpoint>,
    ) -> Option<&'a [f32]> {
        endpoint.map(|endpoint| {
            graph
                .get_module_output(
                    source_node(plan, endpoint.node),
                    PortName::intern(endpoint.port.as_str()),
                )
                .unwrap()
                .as_slice()
        })
    }
    #[test]
    fn actual_graph_mono_and_voice_stereo_select_distinct_nonzero_candidate_buffers() {
        for terminal in [false, true] {
            let owner = owner(4, 29, 100);
            let mut kinds = vec![
                (ModuleType::Amplifier, 1),
                (ModuleType::Amplifier, 2),
                (ModuleType::Noise, 1),
            ];
            if terminal {
                kinds.push((ModuleType::StereoOutput, 1));
            }
            let (plan, ctx) = plan(&owner, &kinds);
            let topology = prepare(
                &plan,
                &ctx,
                r#"[{"from":["nse-1","out"],"to":["amp-2","in"]}]"#,
            )
            .unwrap();
            let mut graph = oracle(&ctx);
            graph
                .connect(
                    "nse-1".parse().unwrap(),
                    "out",
                    "amp-2".parse().unwrap(),
                    "in",
                )
                .unwrap();
            for (id, port, value) in [("amp-1", "in", 0.25), ("amp-2", "in", 0.75)] {
                let id = id.parse().unwrap();
                let port = PortName::intern(port);
                graph.push_input_injection(id, port);
                graph.set_input_injection_value(id, port, value);
            }
            if terminal {
                for (port, value) in [("in_l", 0.125), ("in_r", 0.625)] {
                    let id = "out-1".parse().unwrap();
                    let port = PortName::intern(port);
                    graph.push_input_injection(id, port);
                    graph.set_input_injection_value(id, port, value);
                }
            }
            let context = ProcessContext {
                samples: SampleCount::new(32),
                ..Default::default()
            };
            let mut mono = AudioBuffer::new(32);
            graph.process(&mut mono, &context);
            assert_eq!(
                Some(mono.as_slice()),
                selected_buffer(&graph, &plan, topology.output())
            );
            let connected = graph
                .get_module_output("amp-2".parse().unwrap(), PortName::OUT)
                .unwrap()
                .as_slice();
            let first = graph
                .get_module_output("amp-1".parse().unwrap(), PortName::OUT)
                .unwrap()
                .as_slice();
            assert_ne!(first, connected);
            assert!(first.iter().any(|sample| *sample != 0.0));
            let mut voice = synth_engine::Voice::from_graph(synth_engine::VoiceId::new(0), graph);
            voice.note_on(
                synth_core::MidiNote::A4,
                synth_core::Velocity::MAX,
                synth_core::SamplePosition::ZERO,
            );
            let mut left = AudioBuffer::new(32);
            let mut right = AudioBuffer::new(32);
            voice.process_audio(&mut left, &mut right, &context);
            assert_eq!(
                Some(left.as_slice()),
                selected_buffer(&voice.graph, &plan, topology.voice_outputs().left())
            );
            assert_eq!(
                Some(right.as_slice()),
                selected_buffer(&voice.graph, &plan, topology.voice_outputs().right())
            );
            let expected: synth_engine::ModuleId =
                if terminal { "out-1" } else { "amp-1" }.parse().unwrap();
            assert_eq!(
                topology.voice_outputs().terminal(),
                Some(canonical_node(&plan, expected))
            );
            if !terminal {
                assert_ne!(
                    topology.output().unwrap().node,
                    topology.voice_outputs().terminal().unwrap()
                );
            } else {
                assert_ne!(left.as_slice(), right.as_slice());
            }
        }
        let owner = owner(5, 29, 100);
        let (plan, ctx) = plan(&owner, &[(ModuleType::Oscillator, 1)]);
        let topology = prepare(&plan, &ctx, "[]").unwrap();
        assert!(topology.output().is_none());
        assert!(topology.voice_outputs().left().is_none());
        assert!(topology.voice_outputs().right().is_none());
    }
    #[test]
    fn closed_source_arrays_bounds_foreign_plans_and_exhaustion_refuse_without_publication() {
        let owner = owner(6, 29, 100);
        let (plan, ctx) = plan(
            &owner,
            &[(ModuleType::Amplifier, 1), (ModuleType::Amplifier, 2)],
        );
        for bad in [
            r#"[{"from":["amp-1","out"],"from":["amp-1","out"],"to":["amp-2","in"]}]"#,
            r#"[{"from":["amp-1","out"],"to":["amp-2","in"],"cache":0}]"#,
            r#"[{"from":["amp-1","out"]}]"#,
            r#"[{"from":["amp-1","out",0],"to":["amp-2","in"]}]"#,
            r#"[{"from":null,"to":["amp-2","in"]}]"#,
            "{}",
            "null",
            "[null]",
            "[] trailing",
        ] {
            assert!(prepare(&plan, &ctx, bad).is_err(), "{bad}");
        }
        let text = r#"[{"from":["amp-1","out"],"to":["amp-2","in"]}]"#;
        let mut capacity = limits();
        capacity.bytes = LegacyConnectionBytes::new(text.len());
        capacity.connections = LegacyConnectionCount::new(1);
        assert!(SavedLegacyConnections::parse(plan.graph(), text, capacity).is_ok());
        capacity.bytes = LegacyConnectionBytes::new(text.len() - 1);
        assert!(matches!(
            SavedLegacyConnections::parse(plan.graph(), text, capacity),
            Err(LegacyConnectionError::Bytes { .. })
        ));
        capacity.bytes = LegacyConnectionBytes::new(100);
        capacity.connections = LegacyConnectionCount::new(0);
        assert!(matches!(
            SavedLegacyConnections::parse(plan.graph(), "[{}]", capacity),
            Err(LegacyConnectionError::Count { .. })
        ));
        assert!(SavedLegacyConnections::parse(plan.graph(), "[]", capacity).is_ok());
        let topology = prepare(&plan, &ctx, text).unwrap();
        topology.check_source(&plan).unwrap();
        topology.check_destination(&owner).unwrap();
        let (other, _) = self::plan(
            &owner,
            &[(ModuleType::Amplifier, 1), (ModuleType::Amplifier, 2)],
        );
        assert!(topology.check_source(&other).is_err());
        let foreign_owner = self::owner(6, 30, 100);
        assert!(topology.check_destination(&foreign_owner).is_err());
        let foreign =
            SavedLegacyConnections::parse(GraphId::try_from(999_u64).unwrap(), "[]", limits())
                .unwrap();
        assert!(plan.prepare_voice_connections(&foreign, &ctx).is_err());
        let exhausted = self::owner(7, 29, u64::MAX - 2);
        let (plan, ctx) = self::plan(
            &exhausted,
            &[(ModuleType::Amplifier, 1), (ModuleType::Amplifier, 2)],
        );
        assert!(matches!(
            prepare(&plan, &ctx, text),
            Err(LegacyConnectionError::Allocation(_))
        ));
        assert_eq!(
            exhausted
                .snapshot()
                .document()
                .data()
                .allocation
                .high_water()
                .as_u64(),
            u64::MAX - 2
        );
        let (effect, ctx) = self::plan(&owner, &[(ModuleType::Delay, 1)]);
        assert!(prepare(&effect, &ctx, "[]").is_err());
    }
}

mod legacy_effect_settings {
    use super::legacy_module_identities::contexts;
    use super::whole_modules::{context, declaration, module_limits};
    use super::*;
    use synth_project_v2::{
        authoring::{
            AllocationAuthority,
            revision::{DocumentRevisionOwner, SnapshotEffect},
        },
        identity::{ChannelId, GraphId, InstrumentId, PatchId},
    };
    use synth_v1_import::authoring::{
        copy::legacy_modules::{
            LegacyModuleIdentityPlan,
            effects::{
                EmbeddedSettingDisposition, EmbeddedSettingField, EmbeddedSettingsBytes,
                EmbeddedSettingsLimits, LegacyEffectOrderCount, LegacyEffectOrderDisposition,
                LegacyEffectSettingsError, SavedEmbeddedPatchSettings,
            },
        },
        saved_modules::SavedNativeModules,
    };
    fn limits() -> EmbeddedSettingsLimits {
        EmbeddedSettingsLimits {
            bytes: EmbeddedSettingsBytes::new(65536),
            order: LegacyEffectOrderCount::new(32),
        }
    }
    pub(super) fn owner(token: u8) -> (DocumentRevisionOwner, InstrumentId) {
        let mut owner = super::legacy_module_identities::owner(token, 49, 100);
        let captured = owner.snapshot();
        let mut data = captured.document().data().clone();
        let authority = AllocationAuthority::open(data.allocation.clone());
        let mut batch = authority.begin();
        let id: InstrumentId = batch.allocate().unwrap();
        let patch: PatchId = batch.allocate().unwrap();
        let voice: GraphId = batch.allocate().unwrap();
        let channel: ChannelId = batch.allocate().unwrap();
        let effects: GraphId = batch.allocate().unwrap();
        let instrument=serde_json::from_value(json!({"id":id,"name":"Existing canonical target","description":"Separate patch and channel","category":"keys","color":null,
            "performance":{"midi_channel":{"omni":{}},"key_range":{"low":0,"high":127},"transpose":0.0,"max_voices":2,"allocation_mode":"polyphonic","stealing_strategy":"none","oversampling":"one","unison_detune":0.0,"unison_spread":0.0,"velocity_amp_sensitivity":1.0,"velocity_filter_sensitivity":0.0,"tuning":{"kind":"project_default"},"preview_octave":0,"glide_override":null,"sidechain":null},
            "trim":1.0,"patch":{"id":patch,"metadata":{"name":"Patch","version":"1","description":null,"notes":null,"author":null,"color":null,"tags":[]},"graph":{"id":voice,"nodes":[],"edges":[],"output":null},"output_trim":1.0},
            "channel":{"id":channel,"mix":{"volume":1.0,"pan":0.0,"mute":false},"inserts":{"id":effects,"nodes":[],"edges":[],"output":null},"insert_order":[]}})).unwrap();
        data.instruments.push(instrument);
        data.allocation = batch.candidate_snapshot(&authority).unwrap();
        let prepared = owner
            .prepare(
                captured.revision().expected(),
                data,
                captured.assets().clone(),
            )
            .unwrap();
        assert_eq!(
            owner.commit(prepared).unwrap().effect(),
            SnapshotEffect::Published
        );
        (owner, id)
    }
    fn plan(
        owner: &DocumentRevisionOwner,
        instrument: InstrumentId,
        states: &[ModuleState],
    ) -> LegacyModuleIdentityPlan {
        let graph = owner
            .snapshot()
            .document()
            .data()
            .instruments
            .iter()
            .find(|i| i.id == instrument)
            .unwrap()
            .patch
            .graph
            .id;
        owner
            .plan_legacy_module_identities(
                SavedNativeModules::parse(
                    graph,
                    &serde_json::to_string(states).unwrap(),
                    module_limits(),
                )
                .unwrap(),
            )
            .unwrap()
    }
    fn setting(
        settings: &SavedEmbeddedPatchSettings,
        field: EmbeddedSettingField,
    ) -> &synth_v1_import::authoring::copy::legacy_modules::effects::EmbeddedSettingResolution {
        settings
            .resolutions()
            .iter()
            .find(|r| r.field() == field)
            .unwrap()
    }
    #[test]
    fn actual_legacy_decode_distinguishes_absent_whole_settings_empty_object_and_null_fields() {
        let id = InstrumentId::try_from(1_u64).unwrap();
        let absent: pertylizer::patch::Patch =
            serde_json::from_value(json!({"name":"old","modules":[],"connections":[]})).unwrap();
        let present: pertylizer::patch::Patch = serde_json::from_value(
            json!({"name":"old","modules":[],"connections":[],"settings":{}}),
        )
        .unwrap();
        assert_eq!(absent.settings.bpm.unwrap().as_f32(), 120.0);
        assert!(present.settings.bpm.is_none());
        for (text, actual) in [(None, absent.settings), (Some("{}"), present.settings)] {
            let converted = SavedEmbeddedPatchSettings::parse(id, text, limits()).unwrap();
            assert_eq!(converted.whole_defaulted(), text.is_none());
            assert_eq!(converted.preview_octave().as_i32(), actual.octave_offset);
            assert_eq!(
                serde_json::from_str::<Option<f32>>(
                    setting(&converted, EmbeddedSettingField::Bpm).raw()
                )
                .unwrap(),
                actual.bpm.map(|b| b.as_f32())
            );
            assert_eq!(
                serde_json::from_str::<f32>(
                    setting(&converted, EmbeddedSettingField::MasterVolume).raw()
                )
                .unwrap(),
                actual.master_volume.as_f32()
            );
            assert_eq!(
                serde_json::from_str::<f32>(
                    setting(&converted, EmbeddedSettingField::GlideTime).raw()
                )
                .unwrap(),
                actual.glide_time.as_f32()
            );
            assert!(converted.resolutions().iter().all(|row| row.defaulted()));
            assert_eq!(converted.resolutions().len(), 6);
        }
        let explicit = SavedEmbeddedPatchSettings::parse(
            id,
            Some(r#"{"bpm":null,"canvas_size":null,"octave_offset":-3}"#),
            limits(),
        )
        .unwrap();
        assert_eq!(explicit.preview_octave().as_i32(), -3);
        assert!(!setting(&explicit, EmbeddedSettingField::Bpm).defaulted());
        assert_eq!(setting(&explicit, EmbeddedSettingField::Bpm).raw(), "null");
        for field in [
            "master_volume",
            "glide_time",
            "octave_offset",
            "effect_chain_order",
        ] {
            assert!(
                SavedEmbeddedPatchSettings::parse(
                    id,
                    Some(&json!({field:null}).to_string()),
                    limits()
                )
                .is_err()
            );
        }
        assert!(SavedEmbeddedPatchSettings::parse(id, Some("null"), limits()).is_err());
    }
    #[test]
    fn removed_embedded_constants_and_canvas_keep_raw_values_and_authorities_without_new_mix_intent()
     {
        let id = InstrumentId::try_from(1_u64).unwrap();
        let text = r#"{"master_volume":0.1234500,"bpm":333.125,"glide_time":9.50,"octave_offset":-2,"canvas_size":{"width":2048.00,"height":-3.25},"effect_chain_order":[]}"#;
        let actual: pertylizer::patch::PatchSettings = serde_json::from_str(text).unwrap();
        let converted = SavedEmbeddedPatchSettings::parse(id, Some(text), limits()).unwrap();
        assert_eq!(converted.preview_octave().as_i32(), actual.octave_offset);
        for (field, raw, authority) in [
            (
                EmbeddedSettingField::MasterVolume,
                "0.1234500",
                "STATE-0035",
            ),
            (EmbeddedSettingField::Bpm, "333.125", "STATE-0034"),
            (EmbeddedSettingField::GlideTime, "9.50", "STATE-0035"),
            (
                EmbeddedSettingField::CanvasSize,
                r#"{"width":2048.00,"height":-3.25}"#,
                "ADR-0018/0B-19",
            ),
        ] {
            let row = setting(&converted, field);
            assert_eq!(row.raw(), raw);
            assert!(!row.defaulted());
            assert_eq!(row.removal_authority(), Some(authority));
            assert!(matches!(
                row.disposition(),
                EmbeddedSettingDisposition::RemovedProjectConstant
                    | EmbeddedSettingDisposition::RemovedCanvasHint
            ));
        }
        assert_eq!(
            setting(&converted, EmbeddedSettingField::OctaveOffset).disposition(),
            EmbeddedSettingDisposition::PreviewOctave
        );
        assert!(
            setting(&converted, EmbeddedSettingField::OctaveOffset)
                .removal_authority()
                .is_none()
        );
    }
    #[test]
    fn bounded_closed_settings_reject_unknown_duplicate_invalid_and_unrepresentable_values() {
        let id = InstrumentId::try_from(1_u64).unwrap();
        for bad in [
            r#"{"bpm":1,"bpm":2}"#,
            r#"{"master_volume":0.2,"master_volume":0.3}"#,
            r#"{"unknown":0}"#,
            r#"{"glide_time":1e-100}"#,
            r#"{"master_volume":1e1000}"#,
            r#"{"octave_offset":1.0}"#,
            r#"{"octave_offset":2147483648}"#,
            r#"{"octave_offset":true}"#,
            r#"{"canvas_size":{"width":1}}"#,
            r#"{"canvas_size":{"width":1,"width":2,"height":3}}"#,
            r#"{"canvas_size":{"width":1,"height":2,"zoom":3}}"#,
            r#"{"canvas_size":{"width":"1","height":2}}"#,
            r#"{"effect_chain_order":null}"#,
            r#"{"effect_chain_order":[0]}"#,
            "[]",
            r#"{"canvas_size":[1,2]}"#,
            "{} trailing",
        ] {
            assert!(
                SavedEmbeddedPatchSettings::parse(id, Some(bad), limits()).is_err(),
                "{bad}"
            );
        }
        let text = r#"{"effect_chain_order":["dly-1"]}"#;
        let mut capacity = limits();
        capacity.bytes = EmbeddedSettingsBytes::new(text.len());
        capacity.order = LegacyEffectOrderCount::new(1);
        assert!(SavedEmbeddedPatchSettings::parse(id, Some(text), capacity).is_ok());
        capacity.bytes = EmbeddedSettingsBytes::new(text.len() - 1);
        assert!(matches!(
            SavedEmbeddedPatchSettings::parse(id, Some(text), capacity),
            Err(LegacyEffectSettingsError::Bytes { .. })
        ));
        capacity.bytes = EmbeddedSettingsBytes::new(100);
        capacity.order = LegacyEffectOrderCount::new(0);
        assert!(matches!(
            SavedEmbeddedPatchSettings::parse(id, Some(text), capacity),
            Err(LegacyEffectSettingsError::OrderCount { .. })
        ));
        assert!(SavedEmbeddedPatchSettings::parse(id, Some("{}"), capacity).is_ok());
    }
    #[test]
    fn all_reference_free_module_ids_partition_once_and_voice_edges_start_after_every_staged_node()
    {
        let (owner, id) = owner(1);
        let base = owner
            .snapshot()
            .document()
            .data()
            .allocation
            .high_water()
            .as_u64();
        let states: Vec<_> = KINDS
            .iter()
            .rev()
            .map(|kind| declaration(&context(*kind, &format!("{}-1", kind.prefix()), 1), "{}"))
            .collect();
        let root = plan(&owner, id, &states);
        let parts = root.partition_instrument_modules(id).unwrap();
        assert_eq!(parts.instrument(), id);
        assert_eq!(parts.voice().bindings().len(), 41);
        assert_eq!(parts.effects().bindings().len(), 26);
        assert_eq!(root.candidate_allocation().high_water().as_u64(), base + 67);
        assert_eq!(
            parts.voice().candidate_allocation(),
            root.candidate_allocation()
        );
        assert_eq!(
            parts.effects().candidate_allocation(),
            root.candidate_allocation()
        );
        let mut nodes = std::collections::BTreeSet::new();
        for part in [parts.voice(), parts.effects()] {
            let ctx = contexts(part);
            let raw: Vec<_> = states
                .iter()
                .filter(|s| {
                    s.module_type.is_voice_module() == (part.graph() == parts.voice().graph())
                })
                .cloned()
                .collect();
            let effective =
                super::whole_modules::loaded(&serde_json::to_string(&raw).unwrap(), &ctx);
            let (_, converted, positions) = part
                .prepare_modules(&ctx)
                .unwrap()
                .admit(&effective)
                .unwrap()
                .into_parts();
            assert_eq!(converted.len(), positions.len());
            for node in converted {
                assert!(nodes.insert(node.id));
                assert!(root.bindings().any(|b| b.node() == node.id));
            }
        }
        assert_eq!(nodes.len(), KINDS.len());
        use synth_v1_import::authoring::copy::legacy_modules::connections::{
            LegacyConnectionBytes, LegacyConnectionCount, LegacyConnectionLimits,
            SavedLegacyConnections,
        };
        let connections = SavedLegacyConnections::parse(
            parts.voice().graph(),
            r#"[{"from":["osc-1","out"],"to":["amp-1","in"]}]"#,
            LegacyConnectionLimits {
                bytes: LegacyConnectionBytes::new(100),
                connections: LegacyConnectionCount::new(1),
            },
        )
        .unwrap();
        let topology = parts
            .voice()
            .prepare_voice_connections(&connections, &contexts(parts.voice()))
            .unwrap();
        assert_eq!(
            topology.candidate_allocation().high_water().as_u64(),
            base + 68
        );
        assert_eq!(
            topology.edges()[0].id,
            synth_project_v2::identity::EdgeId::try_from(base + 68).unwrap()
        );
        let source = root.qualify(&super::whole_modules::key("osc-1")).unwrap();
        assert!(parts.voice().remap(&source).is_err());
        let source = parts
            .voice()
            .qualify(&super::whole_modules::key("osc-1"))
            .unwrap();
        assert!(parts.effects().remap(&source).is_err());
        assert_eq!(
            owner
                .snapshot()
                .document()
                .data()
                .allocation
                .high_water()
                .as_u64(),
            base
        );
    }
    #[test]
    fn actual_effects_match_all_partial_duplicate_and_empty_orders_against_real_chain() {
        let (owner, id) = owner(2);
        let kinds: Vec<_> = KINDS
            .into_iter()
            .filter(ModuleType::is_effect)
            .rev()
            .collect();
        assert_eq!(kinds.len(), 26);
        let states: Vec<_> = kinds
            .iter()
            .map(|kind| declaration(&context(*kind, &format!("{}-1", kind.prefix()), 1), "{}"))
            .collect();
        let root = plan(&owner, id, &states);
        let parts = root.partition_instrument_modules(id).unwrap();
        let effect = parts.effects();
        let ctx = contexts(effect);
        let mut chain = synth_engine::effect_chain::EffectChain::new();
        let mut initial = Vec::new();
        for state in &states {
            let module_id = state.id.parse().unwrap();
            let (processor, _) = module_factory::create_effect(state.module_type).unwrap();
            chain.add_effect(module_id, processor, synth_core::SampleRate::DVD_QUALITY);
            initial.push(module_id);
        }
        let mut cases = 0;
        for length in 0..=4_u32 {
            for encoded in 0..kinds.len().pow(length) {
                let mut rest = encoded;
                let mut requested = Vec::new();
                for _ in 0..length {
                    let mut key = initial[rest % kinds.len()].to_string();
                    if rest % 2 == 0 {
                        key = key.replace("-1", "-01");
                    }
                    requested.push(key);
                    rest /= kinds.len();
                }
                chain.set_slot_order(&initial);
                let raw = json!({"effect_chain_order":requested}).to_string();
                let settings = SavedEmbeddedPatchSettings::parse(id, Some(&raw), limits()).unwrap();
                let converted = effect
                    .prepare_embedded_effect_order(&settings, &ctx)
                    .unwrap();
                chain.set_slot_order(
                    &requested
                        .iter()
                        .map(|key| key.parse().unwrap())
                        .collect::<Vec<_>>(),
                );
                let actual: Vec<_> = chain
                    .slot_order()
                    .iter()
                    .map(|old| {
                        effect
                            .remap(
                                &effect
                                    .qualify(&super::whole_modules::key(&old.to_string()))
                                    .unwrap(),
                            )
                            .unwrap()
                    })
                    .collect();
                assert_eq!(converted.order(), actual);
                assert_eq!(converted.resolutions().len(), requested.len());
                assert_eq!(converted.instrument(), id);
                converted.check_source(effect).unwrap();
                converted.check_destination(&owner).unwrap();
                for (row, key) in converted.resolutions().iter().zip(&requested) {
                    assert_eq!(row.source().as_str(), key);
                    assert!(converted.order().contains(&row.node()));
                }
                assert_eq!(converted.order().len(), kinds.len());
                cases += 1;
            }
        }
        println!("legacy_effect_order cases={cases} kinds={}", kinds.len());
        assert_eq!(cases, 475255);
    }
    #[test]
    fn partial_order_keeps_arrival_intent_full_order_ignores_arrival_and_bad_references_refuse() {
        let (owner, id) = owner(3);
        let mut states = vec![
            declaration(&context(ModuleType::Reverb, "rev-1", 1), "{}"),
            declaration(&context(ModuleType::Delay, "dly-1", 2), "{}"),
            declaration(&context(ModuleType::Chorus, "chr-1", 3), "{}"),
        ];
        let first = plan(&owner, id, &states);
        let a = first.partition_instrument_modules(id).unwrap();
        states.reverse();
        let second = plan(&owner, id, &states);
        let b = second.partition_instrument_modules(id).unwrap();
        let order = |effect: &LegacyModuleIdentityPlan, text: &str| {
            effect
                .prepare_embedded_effect_order(
                    &SavedEmbeddedPatchSettings::parse(id, Some(text), limits()).unwrap(),
                    &contexts(effect),
                )
                .unwrap()
        };
        let empty = order(a.effects(), "{}");
        let reversed = order(b.effects(), "{}");
        assert_ne!(empty.order(), reversed.order());
        assert_eq!(empty.order(), empty.appended_unlisted());
        let complete = r#"{"effect_chain_order":["dly-01","chr-1","rev-1"]}"#;
        assert_eq!(
            order(a.effects(), complete).order(),
            order(b.effects(), complete).order()
        );
        let duplicate = order(a.effects(), r#"{"effect_chain_order":["dly-1","dly-01"]}"#);
        assert_eq!(
            duplicate.resolutions()[1].disposition(),
            LegacyEffectOrderDisposition::Duplicate
        );
        assert_eq!(
            duplicate.resolutions()[0].node(),
            duplicate.resolutions()[1].node()
        );
        assert_eq!(duplicate.appended_unlisted().len(), 2);
        assert!(duplicate.check_source(b.effects()).is_err());
        for key in ["dly-99", "amp-1", "not-an-id"] {
            let settings = SavedEmbeddedPatchSettings::parse(
                id,
                Some(&json!({"effect_chain_order":[key]}).to_string()),
                limits(),
            )
            .unwrap();
            assert!(
                a.effects()
                    .prepare_embedded_effect_order(&settings, &contexts(a.effects()))
                    .is_err()
            );
        }
        assert!(
            first
                .partition_instrument_modules(InstrumentId::try_from(999_u64).unwrap())
                .is_err()
        );
        assert!(a.effects().partition_instrument_modules(id).is_err());
        let same_kind = [
            declaration(
                &context(ModuleType::Delay, "dly-2", 1),
                r#"{"time_left":0.75}"#,
            ),
            declaration(&context(ModuleType::Reverb, "rev-1", 2), "{}"),
            declaration(
                &context(ModuleType::Delay, "dly-1", 3),
                r#"{"time_left":0.25}"#,
            ),
        ];
        let same = plan(&owner, id, &same_kind);
        let same = same.partition_instrument_modules(id).unwrap();
        let effect = same.effects();
        let source = |key: &str| {
            effect
                .remap(&effect.qualify(&super::whole_modules::key(key)).unwrap())
                .unwrap()
        };
        let first = source("dly-1");
        let second = source("dly-2");
        assert_ne!(first, second);
        let requested = ["dly-01", "dly-02", "dly-1"];
        let converted = order(effect, &json!({"effect_chain_order":requested}).to_string());
        assert_eq!(converted.order(), [first, second, source("rev-1")]);
        assert_eq!(
            converted.resolutions()[2].disposition(),
            LegacyEffectOrderDisposition::Duplicate
        );
        let mut chain = synth_engine::effect_chain::EffectChain::new();
        for state in &same_kind {
            let (processor, _) = module_factory::create_effect(state.module_type).unwrap();
            chain.add_effect(
                state.id.parse().unwrap(),
                processor,
                synth_core::SampleRate::DVD_QUALITY,
            );
        }
        chain.set_slot_order(
            &requested
                .iter()
                .map(|key| key.parse().unwrap())
                .collect::<Vec<_>>(),
        );
        assert_eq!(
            converted.order(),
            chain
                .slot_order()
                .iter()
                .map(|id| source(&id.to_string()))
                .collect::<Vec<_>>()
        );
        let ctx = contexts(effect);
        let (_, nodes, _) = effect
            .prepare_modules(&ctx)
            .unwrap()
            .admit(&super::whole_modules::loaded(
                &serde_json::to_string(&same_kind).unwrap(),
                &ctx,
            ))
            .unwrap()
            .into_parts();
        for (id, expected) in [(first, 0.25), (second, 0.75)] {
            let node = nodes.iter().find(|node| node.id == id).unwrap();
            assert_eq!(
                serde_json::to_value(&node.definition).unwrap()["delay"]["time_left"],
                json!(expected)
            );
        }
    }
    #[test]
    fn actual_project_install_uses_global_mix_and_applies_saved_effect_order_then_saves_patch_constants()
     {
        use pertylizer::{
            InstrumentId as OldInstrumentId, SynthEngine,
            patch::{InstrumentState, Patch},
            project::{GlobalProjectState, ProjectFile},
            session::SynthSession,
        };
        use std::sync::Arc;
        use synth_core::{
            AudioCallbackContext, AudioProcessor, BufferSize, ChannelCount, StreamInfo,
            audio::DeviceSampleRate,
        };
        let (mut engine, handle) = SynthEngine::new();
        engine.on_stream_start(&StreamInfo {
            sample_rate: DeviceSampleRate::CD_QUALITY,
            buffer_size: BufferSize::new(32),
            channels: ChannelCount::Stereo,
            output_latency: std::time::Duration::ZERO,
            input_latency: None,
        });
        let session = SynthSession::new(handle.command_sender(), Arc::clone(&handle.state));
        let mut patch = Patch::new("Embedded source settings");
        patch.settings=serde_json::from_str(r#"{"master_volume":0.23,"glide_time":9.0,"bpm":333.0,"octave_offset":-2,"effect_chain_order":["dly-01"]}"#).unwrap();
        for (kind, key) in [
            (ModuleType::Reverb, "rev-1"),
            (ModuleType::Chorus, "chr-1"),
            (ModuleType::Delay, "dly-1"),
        ] {
            patch.add_module(declaration(&context(kind, key, 1), "{}"));
        }
        let instrument:InstrumentState=serde_json::from_value(json!({"id":1,"name":"Legacy install","channel":0,"volume":1.0,"pan":0.0,"muted":false,"solo":false,"patch":patch})).unwrap();
        let song = synth_sequencer::Song::new("Settings path");
        let global = GlobalProjectState {
            master_volume: synth_core::Gain::new(0.61),
            glide_time: synth_core::Seconds::new(0.2),
            ..Default::default()
        };
        let project = ProjectFile::new(vec![instrument], 1, None, song, global);
        let shared_song = Arc::new(synth_sequencer::SharedSong::new(
            synth_sequencer::Song::new("Before"),
        ));
        let library = Arc::new(std::sync::RwLock::new(
            synth_sampler::SampleLibrary::default(),
        ));
        let report =
            pertylizer::project_apply::apply_project(&project, &session, &shared_song, &library)
                .unwrap();
        assert!(report.diagnostics.is_empty(), "{:?}", report.diagnostics);
        let callback = AudioCallbackContext {
            sample_rate: DeviceSampleRate::CD_QUALITY,
            frames: 32,
            channels: 2,
            stream_time: 0.0,
            sample_position: 0,
            output_latency: synth_core::Seconds::ZERO,
        };
        let mut output = [0.0; 64];
        for _ in 0..4 {
            engine.process(&mut output, &callback);
        }
        assert!(session.wait_for_pending_commands(0));
        assert_eq!(session.dropped_commands(), 0);
        assert_eq!(handle.state.master_volume.load(), 0.61);
        let saved = pertylizer::project_apply::build_project_from_engine(
            &session,
            &shared_song,
            &library,
            Default::default(),
        );
        let saved = saved
            .instruments
            .iter()
            .find(|i| i.id == OldInstrumentId::new(1))
            .unwrap();
        assert_eq!(
            saved.patch.settings.effect_chain_order,
            ["dly-1", "rev-1", "chr-1"]
        );
        assert_eq!(saved.patch.settings.master_volume.as_f32(), 0.8);
        assert_eq!(saved.patch.settings.glide_time.as_f32(), 0.0);
        assert_eq!(saved.patch.settings.bpm.unwrap().as_f32(), 120.0);
    }
}

#[test]
fn source_structs_require_named_json_objects_instead_of_serde_positional_arrays() {
    use synth_project_v2::identity::GraphId;
    use synth_v1_import::authoring::{
        copy::legacy_modules::connections::{
            LegacyConnectionBytes, LegacyConnectionCount, LegacyConnectionLimits,
            SavedLegacyConnections,
        },
        saved_modules::SavedNativeModules,
    };
    let (owner_id, ctx) = (
        GraphId::try_from(88_u64).unwrap(),
        vec![whole_modules::context(ModuleType::Amplifier, "amp-1", 101)],
    );
    for text in [
        r#"[["amp-1","amplifier",{"x":0,"y":0}]]"#,
        r#"[{"id":"amp-1","type":"amplifier","position":[0,0]}]"#,
    ] {
        assert!(
            SavedNativeModules::parse(owner_id, text, whole_modules::module_limits())
                .unwrap()
                .prepare(&ctx)
                .is_err(),
            "{text}"
        );
    }
    let owner = legacy_module_identities::owner(10, 29, 100);
    let graph = owner.snapshot().document().data().master.effects.id;
    let states = [
        whole_modules::declaration(
            &whole_modules::context(ModuleType::Amplifier, "amp-1", 1),
            "{}",
        ),
        whole_modules::declaration(
            &whole_modules::context(ModuleType::Amplifier, "amp-2", 2),
            "{}",
        ),
    ];
    let plan = owner
        .plan_legacy_module_identities(
            SavedNativeModules::parse(
                graph,
                &serde_json::to_string(&states).unwrap(),
                whole_modules::module_limits(),
            )
            .unwrap(),
        )
        .unwrap();
    let source = SavedLegacyConnections::parse(
        graph,
        r#"[[["amp-1","out"],["amp-2","in"]]]"#,
        LegacyConnectionLimits {
            bytes: LegacyConnectionBytes::new(100),
            connections: LegacyConnectionCount::new(1),
        },
    )
    .unwrap();
    assert!(
        plan.prepare_voice_connections(&source, &legacy_module_identities::contexts(&plan))
            .is_err()
    );
}

mod saved_patch_metadata {
    use super::*;
    use pertylizer::patch::{Patch, normalize_hex_color, parse_hex_rgba};
    use synth_project_v2::{
        authoring::revision::SnapshotEffect,
        document::{PatchMetadata, ProjectCandidate},
        identity::InstrumentId,
    };
    use synth_v1_import::authoring::saved_metadata::*;
    fn owner() -> InstrumentId {
        InstrumentId::try_from(91_u64).unwrap()
    }
    fn limits() -> SavedMetadataLimits {
        SavedMetadataLimits {
            bytes: SavedMetadataBytes::new(65536),
            tags: SavedMetadataTagCount::new(64),
        }
    }
    fn parse(text: &str) -> SavedPatchMetadata {
        SavedPatchMetadata::parse(owner(), text, limits()).unwrap()
    }
    fn patch(text: &str) -> Patch {
        let inner = text.strip_prefix('{').unwrap().strip_suffix('}').unwrap();
        serde_json::from_str(&format!("{{\"modules\":[],\"connections\":[],{inner}}}")).unwrap()
    }
    fn expected(patch: &Patch) -> PatchMetadata {
        PatchMetadata {
            name: patch.name.clone(),
            version: patch.version.clone(),
            description: patch.description.clone(),
            notes: patch.notes.clone(),
            author: patch
                .author
                .as_ref()
                .map(|author| synth_project_v2::document::Author {
                    name: author.name.clone(),
                    email: author.email.clone(),
                    website: author.website.clone(),
                    license: author.license.clone(),
                }),
            color: patch.color.as_deref().map(|text| {
                let (r, g, b, a) = parse_hex_rgba(text).unwrap();
                synth_project_v2::values::ProjectColor::new([r, g, b, a])
            }),
            tags: patch.tags.clone(),
        }
    }
    fn resolution(
        saved: &SavedPatchMetadata,
        field: SavedMetadataField,
    ) -> &SavedMetadataResolution {
        saved
            .report()
            .iter()
            .find(|row| row.field() == field)
            .unwrap()
    }
    #[test]
    fn real_v1_decoder_defaults_option_presence_empty_strings_and_order_match() {
        let names = [json!(""), json!("Patch Ω\0 script { not executable }")];
        for name in names {
            for author in [
                None,
                Some(json!(null)),
                Some(json!({})),
                Some(json!({"name":"A\0","license":""})),
            ] {
                for version in [None, Some(json!("")), Some(json!("99.λ"))] {
                    for option in [
                        None,
                        Some(json!(null)),
                        Some(json!("")),
                        Some(json!("Ω\n\0")),
                    ] {
                        for tags in [
                            None,
                            Some(json!([])),
                            Some(json!(["second", "", "second", "first"])),
                        ] {
                            let mut fragment = json!({"name":name});
                            for (key, value) in [
                                ("author", author.clone()),
                                ("version", version.clone()),
                                ("description", option.clone()),
                                ("notes", option.clone()),
                                ("tags", tags.clone()),
                            ] {
                                if let Some(value) = value {
                                    fragment[key] = value;
                                }
                            }
                            let text = fragment.to_string();
                            let legacy = patch(&text);
                            let saved = parse(&text);
                            assert_eq!(saved.metadata(), &expected(&legacy));
                            assert_eq!(saved.instrument(), owner());
                            let value = serde_json::to_vec(saved.metadata()).unwrap();
                            assert_eq!(
                                serde_json::from_slice::<PatchMetadata>(&value).unwrap(),
                                *saved.metadata()
                            );
                        }
                    }
                }
            }
        }
    }
    #[test]
    fn every_author_default_is_reported_without_erasing_present_empty_author() {
        for mask in 0_u8..16 {
            let mut author = json!({});
            let fields = [
                ("name", SavedMetadataField::AuthorName),
                ("email", SavedMetadataField::AuthorEmail),
                ("website", SavedMetadataField::AuthorWebsite),
                ("license", SavedMetadataField::AuthorLicense),
            ];
            for (position, (field, _)) in fields.iter().enumerate() {
                if mask & (1 << position) != 0 {
                    author[*field] = json!("");
                }
            }
            let text = json!({"name":"N","author":author}).to_string();
            let saved = parse(&text);
            assert!(saved.metadata().author.is_some());
            assert_eq!(saved.metadata(), &expected(&patch(&text)));
            for (position, (_, field)) in fields.iter().enumerate() {
                let row = resolution(&saved, *field);
                if mask & (1 << position) != 0 {
                    assert_eq!(row.presence(), SavedMetadataPresence::Value);
                    assert_eq!(row.raw(), Some("\"\""));
                    assert_eq!(row.disposition(), SavedMetadataDisposition::Retained);
                } else {
                    assert_eq!(row.presence(), SavedMetadataPresence::Absent);
                    assert_eq!(row.raw(), None);
                    assert_eq!(
                        row.disposition(),
                        SavedMetadataDisposition::DefaultEmptyAuthorMember
                    );
                }
            }
        }
        for text in [r#"{"name":"N"}"#, r#"{"name":"N","author":null}"#] {
            let saved = parse(text);
            assert!(saved.metadata().author.is_none());
            assert_eq!(saved.report().len(), 7);
        }
    }
    #[test]
    fn actual_color_parser_agrees_across_every_byte_position_case_prefix_and_invalid_character() {
        let mut colors = vec![
            "".to_owned(),
            "#".into(),
            "12345".into(),
            "1234567".into(),
            "123456789".into(),
            "+12345".into(),
            "-12345".into(),
            "１２３４５６".into(),
            "ä00000".into(),
            "00 000".into(),
        ];
        for value in 0_u8..=255 {
            for position in 0..4 {
                let mut rgba = [17, 34, 51, 68];
                rgba[position] = value;
                let [r, g, b, a] = rgba;
                for body in [
                    format!("{r:02x}{g:02x}{b:02x}{a:02x}"),
                    format!("{r:02X}{g:02X}{b:02X}"),
                ] {
                    for prefix in ["", "#", "###"] {
                        colors.push(format!(" \t{prefix}{body}\n"));
                    }
                }
            }
        }
        for length in [6, 8] {
            for position in 0..length {
                for byte in 32_u8..=126 {
                    let mut text = vec![b'0'; length];
                    text[position] = byte;
                    colors.push(String::from_utf8(text).unwrap());
                }
            }
        }
        for color in colors {
            let text = json!({"name":"N","color":color}).to_string();
            let legacy = patch(&text);
            assert_eq!(legacy.color.as_deref(), Some(color.as_str()));
            let actual = parse_hex_rgba(&color);
            let result = SavedPatchMetadata::parse(owner(), &text, limits());
            match actual {
                None => assert!(
                    matches!(
                        result,
                        Err(SavedMetadataError::Input { field: "color", .. })
                    ),
                    "{color:?}"
                ),
                Some((r, g, b, a)) => {
                    let saved = result.unwrap();
                    assert_eq!(saved.metadata().color.unwrap().as_rgba(), [r, g, b, a]);
                    assert_eq!(saved.metadata(), &expected(&legacy));
                    assert_eq!(
                        normalize_hex_color(&color),
                        Some(format!("#{r:02X}{g:02X}{b:02X}{a:02X}"))
                    );
                    assert_eq!(
                        resolution(&saved, SavedMetadataField::Color).disposition(),
                        SavedMetadataDisposition::NormalizedColor
                    );
                }
            }
        }
    }
    #[test]
    fn closed_fragments_reject_unknown_duplicate_missing_wrong_type_and_positional_shapes() {
        for text in [
            "{}",
            "null",
            "[]",
            r#"["N","1",null,null,null,null,[]]"#,
            r#"{"name":"N","unknown":true}"#,
            r#"{"name":"N","modules":[]}"#,
            r#"{"name":"N","name":"M"}"#,
            r#"{"name":"N","\u006eame":"M"}"#,
            r#"{"name":"N","author":{"name":"A","name":"B"}}"#,
            r#"{"name":"N","author":{"license":"","unknown":0}}"#,
            r#"{"name":"N","author":["A","","",""]}"#,
            r#"{"name":"N","author":false}"#,
            r#"{"name":"N","author":{"name":null}}"#,
            r#"{"name":"N","author":{"email":0}}"#,
            r#"{"name":"N","author":{"website":[]}}"#,
            r#"{"name":"N","author":{"license":{}}}"#,
            r#"{"name":null}"#,
            r#"{"name":4}"#,
            r#"{"name":"N","version":null}"#,
            r#"{"name":"N","version":1}"#,
            r#"{"name":"N","description":false}"#,
            r#"{"name":"N","notes":[]}"#,
            r#"{"name":"N","color":123456}"#,
            r#"{"name":"N","tags":null}"#,
            r#"{"name":"N","tags":{}}"#,
            r#"{"name":"N","tags":[null]}"#,
            r#"{"name":"N","tags":[1]}"#,
            r#"{"name":"N"} true"#,
        ] {
            assert!(
                SavedPatchMetadata::parse(owner(), text, limits()).is_err(),
                "{text}"
            );
        }
        for field in ["version", "description", "notes", "author", "color", "tags"] {
            let text = format!(r#"{{"name":"N","{field}":null,"{field}":null}}"#);
            assert!(
                SavedPatchMetadata::parse(owner(), &text, limits()).is_err(),
                "{field}"
            );
        }
    }
    #[test]
    fn source_lexemes_presence_and_defaults_remain_separate_from_canonical_values() {
        let absent = parse(r#"{"name":"N"}"#);
        let null =
            parse(r#"{"name":"N","author":null,"description":null,"notes":null,"color":null}"#);
        assert_eq!(absent.metadata(), null.metadata());
        for field in [
            SavedMetadataField::Author,
            SavedMetadataField::Description,
            SavedMetadataField::Notes,
            SavedMetadataField::Color,
        ] {
            assert_eq!(
                resolution(&absent, field).presence(),
                SavedMetadataPresence::Absent
            );
            assert_eq!(
                resolution(&null, field).presence(),
                SavedMetadataPresence::Null
            );
            assert_eq!(resolution(&null, field).raw(), Some("null"));
        }
        assert_eq!(
            resolution(&absent, SavedMetadataField::Version).disposition(),
            SavedMetadataDisposition::DefaultVersion
        );
        assert_eq!(
            resolution(&absent, SavedMetadataField::Tags).disposition(),
            SavedMetadataDisposition::DefaultEmptyTags
        );
        let source = r#"{"name":"\u004e","version":"1.0","color":" \u0023\u0023aAbBcC ","tags":["\u0041","A",""],"notes":""}"#;
        let saved = parse(source);
        assert_eq!(saved.metadata().name, "N");
        assert_eq!(
            resolution(&saved, SavedMetadataField::Name).raw(),
            Some(r#""\u004e""#)
        );
        assert_eq!(
            resolution(&saved, SavedMetadataField::Color).raw(),
            Some(r#"" \u0023\u0023aAbBcC ""#)
        );
        assert_eq!(
            saved.metadata().color.unwrap().as_rgba(),
            [170, 187, 204, 255]
        );
        assert_eq!(saved.metadata().tags, ["A", "A", ""]);
        assert_eq!(
            resolution(&saved, SavedMetadataField::Version).disposition(),
            SavedMetadataDisposition::Retained
        );
    }
    #[test]
    fn byte_and_tag_limits_admit_exact_boundaries_and_count_before_decoding_next_tag() {
        let text = r#"{"name":"Ω","tags":["one","two"]}"#;
        let exact = SavedMetadataLimits {
            bytes: SavedMetadataBytes::new(text.len()),
            tags: SavedMetadataTagCount::new(2),
        };
        assert!(SavedPatchMetadata::parse(owner(), text, exact).is_ok());
        assert!(
            matches!(SavedPatchMetadata::parse(owner(),text,SavedMetadataLimits {bytes:SavedMetadataBytes::new(text.len()-1),..exact}),Err(SavedMetadataError::Bytes {instrument,required,limit}) if instrument==owner()&&required.get()==text.len()&&limit.get()==text.len()-1)
        );
        for text in [
            r#"{"name":"N","tags":["accepted",null]}"#,
            r#"{"name":"N","tags":["accepted",{}]}"#,
            r#"{"name":"N","tags":["accepted","second"]}"#,
        ] {
            assert!(
                matches!(SavedPatchMetadata::parse(owner(),text,SavedMetadataLimits {tags:SavedMetadataTagCount::new(1),..limits()}),Err(SavedMetadataError::Tags {instrument,required,limit}) if instrument==owner()&&required.get()==2&&limit.get()==1)
            );
        }
        for text in [r#"{"name":"N","tags":[]}"#, r#"{"name":"N"}"#] {
            assert!(
                SavedPatchMetadata::parse(
                    owner(),
                    text,
                    SavedMetadataLimits {
                        tags: SavedMetadataTagCount::new(0),
                        ..limits()
                    }
                )
                .is_ok()
            );
        }
        assert!(matches!(
            SavedPatchMetadata::parse(
                owner(),
                r#"{"name":"N","tags":[null]}"#,
                SavedMetadataLimits {
                    tags: SavedMetadataTagCount::new(0),
                    ..limits()
                }
            ),
            Err(SavedMetadataError::Tags { .. })
        ));
        assert!(matches!(
            SavedPatchMetadata::parse(
                owner(),
                "not JSON",
                SavedMetadataLimits {
                    bytes: SavedMetadataBytes::new(0),
                    ..limits()
                }
            ),
            Err(SavedMetadataError::Bytes { .. })
        ));
    }
    #[test]
    fn field_arrival_order_never_changes_metadata_or_source_presence() {
        let fields = [
            r#""name":"N""#,
            r#""version":"""#,
            r#""description":"""#,
            r#""notes":null"#,
            r#""author":{}"#,
            r##""color":"#11223344""##,
            r#""tags":["z","a","z"]"#,
        ];
        let first = parse(&format!("{{{}}}", fields.join(",")));
        for offset in 0..fields.len() {
            let reordered: Vec<_> = fields
                .iter()
                .cycle()
                .skip(offset)
                .take(fields.len())
                .copied()
                .collect();
            for fields in [reordered.clone(), reordered.into_iter().rev().collect()] {
                let saved = parse(&format!("{{{}}}", fields.join(",")));
                assert_eq!(saved.metadata(), first.metadata());
                assert_eq!(
                    saved
                        .report()
                        .iter()
                        .map(|row| (row.field(), row.raw(), row.presence(), row.disposition()))
                        .collect::<Vec<_>>(),
                    first
                        .report()
                        .iter()
                        .map(|row| (row.field(), row.raw(), row.presence(), row.disposition()))
                        .collect::<Vec<_>>()
                );
            }
        }
    }
    #[test]
    fn metadata_publication_keeps_floor_and_copy_reload_preserve_intent() {
        let (mut owner, instrument) = super::legacy_effect_settings::owner(78);
        let source = owner.snapshot();
        let allocation = source.document().data().allocation.clone();
        let before = serde_json::to_vec(source.document()).unwrap();
        for invalid in [
            r#"{"name":"N","color":"broken"}"#,
            r#"{"name":"N","author":["", "", "", ""]}"#,
        ] {
            assert!(SavedPatchMetadata::parse(instrument, invalid, limits()).is_err());
            assert_eq!(
                serde_json::to_vec(owner.snapshot().document()).unwrap(),
                before
            );
            assert_eq!(owner.snapshot().revision(), source.revision());
        }
        let text = r#"{"name":"Ω\u0000 not executable","version":"","author":{},"description":"","notes":"script invalid {","color":" ###aAbBcC00 ","tags":["z","","z","a"]}"#;
        let saved = SavedPatchMetadata::parse(instrument, text, limits()).unwrap();
        let expected = saved.metadata().clone();
        let mut candidate = source.document().candidate();
        candidate
            .instruments
            .iter_mut()
            .find(|target| target.id == instrument)
            .unwrap()
            .patch
            .metadata = saved.into_metadata();
        let prepared = owner
            .prepare(
                source.revision().expected(),
                candidate,
                source.assets().clone(),
            )
            .unwrap();
        let published = owner.commit(prepared).unwrap();
        assert_eq!(published.effect(), SnapshotEffect::Published);
        let current = published.snapshot();
        assert_eq!(current.document().data().allocation, allocation);
        assert_eq!(serde_json::to_vec(source.document()).unwrap(), before);
        let plan = owner
            .plan_instrument_copy(current.clone(), instrument)
            .unwrap();
        let bindings = plan.model_bindings().unwrap();
        let copied = plan.copy_instrument(instrument, &bindings).unwrap();
        assert_eq!(copied.instrument().patch.metadata, expected);
        let (instance, layouts) = copied.into_parts();
        let mut candidate = current.document().candidate();
        candidate.allocation = plan.candidate_allocation().clone();
        candidate.instruments.push(instance);
        candidate.editor.layouts.extend(layouts);
        plan.check_destination(&owner).unwrap();
        let prepared = owner
            .prepare(
                current.revision().expected(),
                candidate,
                current.assets().clone(),
            )
            .unwrap();
        let published = owner.commit(prepared).unwrap();
        let final_snapshot = published.snapshot();
        let restored: ProjectCandidate =
            serde_json::from_slice(&serde_json::to_vec(final_snapshot.document()).unwrap())
                .unwrap();
        let restored = restored.validate(final_snapshot.assets()).unwrap();
        assert_eq!(*final_snapshot.document(), restored);
        for instance in &restored.data().instruments {
            assert_eq!(instance.patch.metadata, expected);
        }
    }
}

use legacy_identity_fixture as canonical_fixture;
#[path = "../../synth_project_v2/tests/support/sample_map_fixture.rs"]
mod legacy_sampler_fixture;

mod saved_sampler {
    //! Saved sampler values and checked source-reference bindings use actual V1 controls.
    use super::*;

    #[test]
    fn actual_v1_sampler_hidden_reference_session_and_hydration_preserve_u64() {
        use pertylizer::session::SynthSession;
        use std::sync::Arc;
        use synth_core::{ChannelCount, MidiNote, SampleId, WidgetHint};
        use synth_engine::SynthEngine;

        let (_engine, handle) = SynthEngine::new();
        let session = SynthSession::new(handle.command_sender(), Arc::clone(&handle.state));
        let instrument = session.add_instrument("Sampler reference control").unwrap();
        let (node, descriptor) = session.add_module(instrument, ModuleType::Sampler).unwrap();
        let reference = descriptor.find_parameter("sample_select").unwrap();
        assert_eq!(reference.widget_hint, WidgetHint::Hidden);
        assert_eq!(reference.id.kind(), synth_core::ParamKind::Reference);
        assert_eq!(descriptor.parameters.len(), 8);
        assert!(descriptor.find_parameter("Sample").is_some());
        let (mut host, _) = Host::new(ModuleType::Sampler);
        assert!(
            host.snapshot(ModuleType::Sampler)
                .contains(&Param::sample_select(0))
        );
        for id in [0, 16_777_217, u64::MAX - 1, u64::MAX] {
            let raw = format!("{{\"sample_select\":{{\"sample_id\":{id}}}}}");
            let saved = source(ModuleType::Sampler, &raw);
            let value = saved.parameters.get("sample_select").unwrap();
            let parameter = value.to_param(reference);
            assert_eq!(
                parameter,
                Param::Sampler(SamplerParam::SampleSelect(SampleId::new(id)))
            );
            session
                .set_parameter(instrument, node, "sample_select", value)
                .unwrap();
            host.load(&saved, &descriptor, LegacyParameterLookup::Patch);
            assert!(host.snapshot(ModuleType::Sampler).contains(&parameter));
            let Host::Module(module) = &mut host else {
                unreachable!()
            };
            module.load_sample_data(
                Arc::from([0.25_f32; 8]),
                ChannelCount::Mono,
                8,
                MidiNote::A4,
            );
            assert!(
                module.get_params().contains(&parameter),
                "PCM hydration must not replace selection"
            );
            // The alias is a valid parameter lookup; the separate project hydration
            // path inspects the exact saved key and cannot infer this assignment.
            let alias = source(
                ModuleType::Sampler,
                &format!("{{\"Sample\":{{\"sample_id\":{id}}}}}"),
            );
            session
                .set_parameter(instrument, node, "Sample", &alias.parameters["Sample"])
                .unwrap();
            assert!(!alias.parameters.contains_key("sample_select"));
        }
    }

    use super::legacy_sampler_fixture as sample_map_fixture;
    use synth_project_v2::{
        authoring::{
            AllocationAuthority,
            revision::{
                DocumentRevisionOwner, OpenInstanceCount, OpenInstanceRegistry, SnapshotEffect,
            },
        },
        identity::SampleMapId,
        sampling::{SampleAsset, SampleMap, SampleZone, SamplingData, ZoneSelection},
    };
    use synth_v1_import::authoring::{copy::legacy_sampler::*, saved_parameters::sampler::*};

    pub(super) fn destination() -> DocumentRevisionOwner {
        let (mut data, assets) = sample_map_fixture::fixture();
        let authority = AllocationAuthority::open(data.allocation.clone());
        let mut batch = authority.begin();
        let empty = SampleMap::new(
            batch.allocate().unwrap(),
            "Explicit unassigned".into(),
            ZoneSelection::FirstMatch,
            Vec::new(),
        )
        .unwrap();
        let mut maps = data.sampling.maps().to_vec();
        maps.push(empty);
        let original = maps.iter().find(|map| map.zones().len() == 1).unwrap();
        let zone = original.zones()[0];
        let multiple = SampleMap::new(
            batch.allocate().unwrap(),
            "Native two-zone map".into(),
            ZoneSelection::FirstMatch,
            vec![
                SampleZone::new(batch.allocate().unwrap(), zone.sample(), zone.settings()),
                SampleZone::new(batch.allocate().unwrap(), zone.sample(), zone.settings()),
            ],
        )
        .unwrap();
        maps.push(multiple);
        let mut samples = data.sampling.samples().to_vec();
        let original = samples[0].clone();
        samples.push(SampleAsset::new(
            batch.allocate().unwrap(),
            "Other explicit sample".into(),
            String::new(),
            original.pcm(),
            original.defaults(),
            original.source().clone(),
        ));
        data.sampling = SamplingData::new(samples, maps).unwrap();
        data.allocation = batch.candidate_snapshot(&authority).unwrap();
        data.editor.layouts.clear();
        OpenInstanceRegistry::new(OpenInstanceCount::new(1))
            .open_with(data, assets, |bytes| {
                bytes.fill(193);
                Ok(())
            })
            .unwrap()
    }
    fn node(owner: &DocumentRevisionOwner) -> NodeId {
        owner.snapshot().document().data().master.effects.nodes[0].id
    }
    pub(super) fn declarations(owner: &DocumentRevisionOwner) -> Vec<LegacySamplerMapBinding> {
        let captured = owner.snapshot();
        let data = &captured.document().data().sampling;
        let map = data
            .maps()
            .iter()
            .find(|map| map.zones().len() == 1)
            .unwrap();
        let empty = data
            .maps()
            .iter()
            .find(|map| map.zones().is_empty())
            .unwrap();
        let mut declarations: Vec<_> = [1, 16_777_217, u64::MAX - 1, u64::MAX]
            .into_iter()
            .map(|id| LegacySamplerMapBinding {
                source: synth_core::SampleId::new(id),
                sample: Some(map.zones()[0].sample()),
                map: map.id(),
            })
            .collect();
        declarations.push(LegacySamplerMapBinding {
            source: synth_core::SampleId::new(0),
            sample: None,
            map: empty.id(),
        });
        declarations
    }
    fn plan(
        owner: &DocumentRevisionOwner,
        text: &str,
    ) -> Result<LegacySamplerBindingPlan, SavedSamplerError> {
        let saved = SavedNativeParameters::parse(node(owner), text, limits())?;
        Ok(owner.plan_legacy_sampler_bindings(
            saved,
            &declarations(owner),
            LegacySamplerBindingCount::new(5),
        )?)
    }
    fn prepare(
        owner: &DocumentRevisionOwner,
        text: &str,
    ) -> Result<
        (
            LegacySamplerBindingPlan,
            SavedSamplerParameterDraft,
            Vec<Param>,
        ),
        SavedSamplerError,
    > {
        let plan = plan(owner, text)?;
        let (mut host, descriptor) = Host::new(ModuleType::Sampler);
        let constructor = host.snapshot(ModuleType::Sampler);
        let draft = plan.prepare_sampler_parameters(node(owner), &constructor, &descriptor)?;
        host.load(
            &source(ModuleType::Sampler, text),
            &descriptor,
            LegacyParameterLookup::Patch,
        );
        Ok((plan, draft, host.snapshot(ModuleType::Sampler)))
    }
    #[test]
    fn seven_saved_sampler_values_choices_legacy_numbers_and_defaults_match_real_v1() {
        let owner = destination();
        let controls = [
            (
                "pitch_tracking",
                vec!["false", "true", "0.25", "0.5", "0.75"],
            ),
            ("level", vec!["0", "0.125", "0.8", "1"]),
            (
                "play_mode",
                vec!["\"one_shot\"", "\"sustain\"", "\"loop\"", "0", "1.0", "2e0"],
            ),
            (
                "direction",
                vec![
                    "\"forward\"",
                    "\"reverse\"",
                    "\"ping_pong\"",
                    "0.0",
                    "1e0",
                    "2",
                ],
            ),
            ("velocity_sensitivity", vec!["0", "0.125", "1"]),
            ("fine_tune", vec!["-1200.5", "-0.0", "0", "99.5", "1200.5"]),
            ("start_offset", vec!["0", "0.5", "1"]),
        ];
        let (_, descriptor) = Host::new(ModuleType::Sampler);
        for (key, values) in controls {
            for value in values {
                for name in [key, descriptor.find_parameter(key).unwrap().name.as_str()] {
                    let text = format!(
                        "{{\"sample_select\":{{\"sample_id\":18446744073709551615}},{name:?}:{value}}}"
                    );
                    let (plan, draft, effective) = prepare(&owner, &text).unwrap();
                    let admitted = draft.admit(&effective).unwrap();
                    assert_eq!(admitted.definition(), draft.definition());
                    assert_eq!(draft.resolutions().len(), 1);
                    assert_eq!(draft.defaulted_fields().len(), 6);
                    assert_eq!(draft.binding().source.as_u64(), u64::MAX);
                    assert_ne!(draft.binding().map.as_u64(), u64::MAX);
                    draft.check_source(&plan).unwrap();
                    draft.check_destination(&owner).unwrap();
                }
            }
        }
        for id in [0, 1, 16_777_217, u64::MAX - 1, u64::MAX] {
            let (_, draft, effective) = prepare(
                &owner,
                &format!("{{\"sample_select\":{{\"sample_id\":{id}}}}}"),
            )
            .unwrap();
            let _admitted = draft.admit(&effective).unwrap();
            assert_eq!(draft.binding().source.as_u64(), id);
            assert_eq!(draft.reference_updates()[0].source().as_u64(), id);
            assert_eq!(draft.defaulted_fields().len(), 7);
            assert!(draft.hydration_raw().is_some());
        }
        let (_, draft, effective) = prepare(&owner, "{}").unwrap();
        let _admitted = draft.admit(&effective).unwrap();
        assert!(draft.hydration_raw().is_none());
        assert!(draft.reference_updates().is_empty());
        assert_eq!(draft.binding().source.as_u64(), 0);
    }
    #[test]
    fn selection_aliases_keep_raw_shadow_history_and_refuse_hydration_disagreement() {
        let owner = destination();
        for text in [
            r#"{"Sample":{"sample_id":1}}"#,
            r#"{"sample":{"sample_id":1}}"#,
        ] {
            assert!(matches!(
                prepare(&owner, text),
                Err(SavedSamplerError::Hydration { .. })
            ));
        }
        let text = r#"{"Sample":{"sample_id":17},"sample_select":{"sample_id":18446744073709551615},"Level":0.2,"level":0.4}"#;
        let (_, draft, effective) = prepare(&owner, text).unwrap();
        let _admitted = draft.admit(&effective).unwrap();
        let updates = draft.reference_updates();
        assert_eq!(updates.len(), 2);
        assert_eq!(updates[0].key(), "Sample");
        assert_eq!(updates[0].raw(), r#"{"sample_id":17}"#);
        assert!(updates[0].is_shadowed());
        assert!(!updates[1].is_shadowed());
        assert_eq!(draft.resolutions()[0].shadowed_paths(), ["/level"]);
        let (_, zero, effective) = prepare(&owner, r#"{"Sample":{"sample_id":0}}"#).unwrap();
        let _admitted = zero.admit(&effective).unwrap();
        assert!(zero.hydration_raw().is_none());
    }
    #[test]
    fn malformed_reference_scalar_and_closed_object_inputs_refuse_before_any_publication() {
        let owner = destination();
        let before = owner.snapshot();
        for raw in [
            "null",
            "true",
            "0",
            "1.0",
            "\"1\"",
            "[]",
            "[1]",
            "{}",
            r#"{"sample_id":null}"#,
            r#"{"sample_id":-1}"#,
            r#"{"sample_id":-0}"#,
            r#"{"sample_id":1.0}"#,
            r#"{"sample_id":1e0}"#,
            r#"{"sample_id":18446744073709551616}"#,
            r#"{"sample_id":1,"other":0}"#,
            r#"{"sample_id":1,"sample_id":2}"#,
            r#"{"sample_id":1,"sample_\u0069d":2}"#,
        ] {
            let text = format!("{{\"sample_select\":{raw}}}");
            assert!(prepare(&owner, &text).is_err(), "{text}");
            let shadowed = format!("{{\"Sample\":{raw},\"sample_select\":{{\"sample_id\":1}}}}");
            assert!(prepare(&owner, &shadowed).is_err(), "{shadowed}");
        }
        for text in [
            r#"{"unknown":0}"#,
            r#"{"level":0.5,"level":0.7}"#,
            r#"{"level":1e10000}"#,
            r#"{"level":1e-10000}"#,
            r#"{"level":-0.00001}"#,
            r#"{"velocity_sensitivity":1.000000001}"#,
            r#"{"start_offset":-0.000000001}"#,
            r#"{"direction":"bad"}"#,
            r#"{"play_mode":3}"#,
            r#"{"play_mode":0.5}"#,
            r#"{"sample_select":{"sample_id":19}}"#,
        ] {
            assert!(prepare(&owner, text).is_err(), "{text}");
        }
        assert_eq!(owner.snapshot().revision(), before.revision());
        assert_eq!(
            serde_json::to_vec(owner.snapshot().document()).unwrap(),
            serde_json::to_vec(before.document()).unwrap()
        );
    }
    #[test]
    fn complete_constructor_and_effective_values_are_required_without_saturation_or_rebinding() {
        let owner = destination();
        let plan = plan(&owner, r#"{"sample_select":{"sample_id":1}}"#).unwrap();
        let (mut host, descriptor) = Host::new(ModuleType::Sampler);
        let constructor = host.snapshot(ModuleType::Sampler);
        assert!(
            prepare_saved_native_parameters(
                node(&owner),
                ModuleType::Sampler,
                &constructor,
                &descriptor,
                &SavedNativeParameters::parse(node(&owner), "{}", limits()).unwrap(),
                LegacyParameterLookup::Patch
            )
            .is_err()
        );
        for index in 0..constructor.len() {
            let mut missing = constructor.clone();
            missing.remove(index);
            assert!(
                plan.prepare_sampler_parameters(node(&owner), &missing, &descriptor)
                    .is_err()
            );
            let mut duplicate = constructor.clone();
            duplicate.push(constructor[index]);
            assert!(
                plan.prepare_sampler_parameters(node(&owner), &duplicate, &descriptor)
                    .is_err()
            );
        }
        let mut not_fresh = constructor.clone();
        *not_fresh
            .iter_mut()
            .find(|p| matches!(p, Param::Sampler(SamplerParam::SampleSelect(_))))
            .unwrap() = Param::sample_select(1);
        assert!(
            plan.prepare_sampler_parameters(node(&owner), &not_fresh, &descriptor)
                .is_err()
        );
        let (_, draft, effective) =
            prepare(&owner, r#"{"sample_select":{"sample_id":1},"level":1.5}"#).unwrap();
        assert!(matches!(
            draft.admit(&effective),
            Err(SavedSamplerError::Parameters(
                SavedParameterError::Fidelity { .. }
            ))
        ));
        let (_, draft, mut effective) =
            prepare(&owner, r#"{"sample_select":{"sample_id":1}}"#).unwrap();
        let selected = effective
            .iter_mut()
            .find(|p| matches!(p, Param::Sampler(SamplerParam::SampleSelect(_))))
            .unwrap();
        *selected = Param::sample_select(16_777_217);
        assert!(matches!(
            draft.admit(&effective),
            Err(SavedSamplerError::Selection { .. })
        ));
        effective.pop();
        assert!(draft.admit(&effective).is_err());
    }

    #[test]
    fn explicit_binding_rejects_missing_duplicate_zero_and_wrong_map_sample_relationships() {
        let owner = destination();
        let original = declarations(&owner);
        let captured = owner.snapshot();
        let sampling = &captured.document().data().sampling;
        let other_sample = sampling
            .samples()
            .iter()
            .find(|sample| Some(sample.id()) != original[0].sample)
            .unwrap()
            .id();
        let multiple = sampling
            .maps()
            .iter()
            .find(|map| map.zones().len() == 2)
            .unwrap()
            .id();
        let empty = original
            .iter()
            .find(|entry| entry.source.as_u64() == 0)
            .unwrap()
            .map;
        let mut bad_sets = Vec::new();
        let mut duplicate = original.clone();
        duplicate.push(original[0]);
        bad_sets.push(duplicate);
        for mutation in 0..6 {
            let mut values = original.clone();
            match mutation {
                0 => values[0].map = SampleMapId::try_from(u64::MAX).unwrap(),
                1 => values[0].sample = None,
                2 => {
                    values[0].sample =
                        Some(synth_project_v2::identity::SampleId::try_from(u64::MAX).unwrap())
                }
                3 => values[0].sample = Some(other_sample),
                4 => values[0].map = empty,
                5 => values[0].map = multiple,
                _ => unreachable!(),
            }
            bad_sets.push(values);
        }
        let mut wrong_zero = original.clone();
        let zero = wrong_zero
            .iter_mut()
            .find(|entry| entry.source.as_u64() == 0)
            .unwrap();
        zero.map = original[0].map;
        bad_sets.push(wrong_zero);
        let mut wrong_zero = original.clone();
        wrong_zero
            .iter_mut()
            .find(|entry| entry.source.as_u64() == 0)
            .unwrap()
            .sample = original[0].sample;
        bad_sets.push(wrong_zero);
        for values in bad_sets {
            let saved = SavedNativeParameters::parse(node(&owner), "{}", limits()).unwrap();
            assert!(
                owner
                    .plan_legacy_sampler_bindings(saved, &values, LegacySamplerBindingCount::new(8))
                    .is_err()
            );
        }
        let (host, descriptor) = Host::new(ModuleType::Sampler);
        let mut host = host;
        let constructor = host.snapshot(ModuleType::Sampler);
        let map_id = original[0].map.as_u64();
        assert!(!original.iter().any(|entry| entry.source.as_u64() == map_id));
        assert!(
            plan(
                &owner,
                &format!("{{\"sample_select\":{{\"sample_id\":{map_id}}}}}")
            )
            .unwrap()
            .prepare_sampler_parameters(node(&owner), &constructor, &descriptor)
            .is_err(),
            "equal numeric map ID cannot be inferred"
        );
        let saved = SavedNativeParameters::parse(
            node(&owner),
            r#"{"sample_select":{"sample_id":1}}"#,
            limits(),
        )
        .unwrap();
        let missing = owner
            .plan_legacy_sampler_bindings(saved, &[], LegacySamplerBindingCount::new(0))
            .unwrap();
        assert!(
            missing
                .prepare_sampler_parameters(node(&owner), &constructor, &descriptor)
                .is_err()
        );
        assert_eq!(owner.snapshot().revision(), captured.revision());
        assert_eq!(
            owner.snapshot().document().data().allocation,
            captured.document().data().allocation
        );
    }
    #[test]
    fn parser_and_binding_count_limits_refuse_exact_one_over_without_publication() {
        let owner = destination();
        let text = r#"{"sample_select":{"sample_id":18446744073709551615},"level":0.5}"#;
        let exact = SavedParameterLimits {
            bytes: SavedParameterBytes::new(text.len()),
            entries: SavedParameterCount::new(2),
        };
        let _exact = SavedNativeParameters::parse(node(&owner), text, exact).unwrap();
        for limited in [
            SavedParameterLimits {
                bytes: SavedParameterBytes::new(text.len() - 1),
                ..exact
            },
            SavedParameterLimits {
                entries: SavedParameterCount::new(1),
                ..exact
            },
        ] {
            assert!(SavedNativeParameters::parse(node(&owner), text, limited).is_err());
        }
        let saved = SavedNativeParameters::parse(node(&owner), text, exact).unwrap();
        assert!(matches!(
            owner.plan_legacy_sampler_bindings(
                saved,
                &declarations(&owner),
                LegacySamplerBindingCount::new(4)
            ),
            Err(LegacySamplerBindingError::Count { .. })
        ));
    }
    #[test]
    fn source_capture_publication_reload_and_central_copy_preserve_bound_sampler_identity() {
        use synth_project_v2::{
            document::ProjectDocument,
            identity_table::EntityIdentity,
            json::{CanonicalJsonBytes, CanonicalJsonDepth, CanonicalJsonLimits},
        };
        let mut owner = destination();
        let source = owner.snapshot();
        let original_bytes = serde_json::to_vec(source.document()).unwrap();
        let text = r#"{"sample_select":{"sample_id":18446744073709551615},"pitch_tracking":false,"level":0.5,"play_mode":"loop","direction":"reverse","velocity_sensitivity":0.25,"fine_tune":-17.5,"start_offset":0.125}"#;
        let (plan, draft, effective) = prepare(&owner, text).unwrap();
        let other_plan = plan_for_same_source(&owner, text);
        assert!(draft.check_source(&other_plan).is_err());
        assert!(draft.check_destination(&destination()).is_err());
        let admitted = draft.admit(&effective).unwrap();
        let expected = admitted.definition().clone();
        let binding = admitted.draft().binding();
        let mut candidate = source.document().candidate();
        candidate
            .master
            .effects
            .nodes
            .iter_mut()
            .find(|value| value.id == node(&owner))
            .unwrap()
            .definition = admitted.into_definition();
        candidate.sampling = SamplingData::new(
            candidate.sampling.samples().iter().rev().cloned().collect(),
            candidate.sampling.maps().iter().rev().cloned().collect(),
        )
        .unwrap();
        plan.check_destination(&owner).unwrap();
        let prepared = owner
            .prepare(
                source.revision().expected(),
                candidate,
                source.assets().clone(),
            )
            .unwrap();
        let published = owner.commit(prepared).unwrap();
        assert_eq!(published.effect(), SnapshotEffect::Published);
        assert!(plan.check_destination(&owner).is_err());
        assert!(draft.check_destination(&owner).is_err());
        let current = published.snapshot();
        assert_eq!(
            current.document().data().allocation,
            source.document().data().allocation
        );
        assert_eq!(
            &current.document().data().master.effects.nodes[0].definition,
            &expected
        );
        let text = serde_json::to_string(current.document()).unwrap();
        let restored = ProjectDocument::decode_json(
            &text,
            current.assets(),
            CanonicalJsonLimits {
                bytes: CanonicalJsonBytes::new(text.len()),
                depth: CanonicalJsonDepth::MAX,
            },
        )
        .unwrap();
        assert_eq!(restored.data(), current.document().data());
        let graph = &current.document().data().master.effects;
        let copied = owner
            .plan_copy_identities(
                current.clone(),
                [
                    EntityIdentity::of(graph.id),
                    EntityIdentity::of(binding.map),
                    EntityIdentity::of(binding.sample.unwrap()),
                ],
            )
            .unwrap();
        let graph_copy = copied
            .copy_dsp_graph(graph.id, &copied.reference_bindings().unwrap())
            .unwrap();
        let sampling = copied
            .copy_sampling(&copied.model_bindings().unwrap())
            .unwrap();
        let (new_graph, order) = graph_copy.into_parts();
        let NodeDefinition::Sampler(new_sampler) = &new_graph.nodes[0].definition else {
            panic!("sampler")
        };
        let NodeDefinition::Sampler(old_sampler) = &expected else {
            panic!("sampler")
        };
        assert_ne!(new_sampler.map, old_sampler.map);
        let new_map = sampling
            .sampling()
            .maps()
            .iter()
            .find(|map| map.id() == new_sampler.map)
            .unwrap();
        assert_ne!(Some(new_map.zones()[0].sample()), binding.sample);
        let new_sample = sampling
            .sampling()
            .samples()
            .iter()
            .find(|sample| sample.id() == new_map.zones()[0].sample())
            .unwrap();
        let original_sample = current
            .document()
            .data()
            .sampling
            .samples()
            .iter()
            .find(|sample| Some(sample.id()) == binding.sample)
            .unwrap();
        assert_eq!(new_sample.pcm(), original_sample.pcm());
        let mut expected_sampler = old_sampler.clone();
        expected_sampler.map = new_sampler.map;
        assert_eq!(new_sampler, &expected_sampler);
        let (sampling, assets) = sampling.into_parts();
        let mut candidate = current.document().candidate();
        candidate.allocation = copied.candidate_allocation().clone();
        candidate.master.effects = new_graph;
        candidate.master.effect_order = order.unwrap();
        candidate.sampling = sampling;
        copied.check_destination(&owner).unwrap();
        let prepared = owner
            .prepare(current.revision().expected(), candidate, assets)
            .unwrap();
        let published = owner.commit(prepared).unwrap();
        assert_eq!(published.effect(), SnapshotEffect::Published);
        assert_eq!(
            serde_json::to_vec(source.document()).unwrap(),
            original_bytes
        );
        // The original immutable capture still resolves its original binding and values.
        assert!(draft.admit(&effective).is_ok());
        assert_eq!(draft.definition(), &expected);
    }
    fn plan_for_same_source(owner: &DocumentRevisionOwner, text: &str) -> LegacySamplerBindingPlan {
        plan(owner, text).unwrap()
    }
}

mod bound_sampler_modules {
    use super::legacy_module_identities::contexts;
    use super::whole_modules::{context, declaration, loaded, module_limits};
    use super::*;
    use synth_project_v2::{authoring::revision::DocumentRevisionOwner, sampling::SamplingData};
    use synth_v1_import::authoring::{
        copy::{
            legacy_modules::{LegacyModuleIdentityPlan, bound::*, connections::*},
            legacy_sampler::*,
        },
        saved_modules::{
            DefaultedModuleField, SavedNativeModuleContext, SavedNativeModuleEffective,
            SavedNativeModules,
        },
    };
    fn plan(owner: &DocumentRevisionOwner, states: &[ModuleState]) -> LegacyModuleIdentityPlan {
        let graph = owner.snapshot().document().data().master.effects.id;
        let raw = SavedNativeModules::parse(
            graph,
            &serde_json::to_string(states).unwrap(),
            module_limits(),
        )
        .unwrap();
        owner.plan_legacy_module_identities(raw).unwrap()
    }
    fn states(kinds: &[(ModuleType, u16)]) -> Vec<ModuleState> {
        kinds
            .iter()
            .map(|(kind, id)| {
                let name = format!("{}-{id:02}", kind.prefix());
                let params = if *kind == ModuleType::Sampler {
                    if *id == 1 {
                        r#"{"sample_select":{"sample_id":18446744073709551615},"level":0.5}"#
                    } else {
                        r#"{"sample_select":{"sample_id":0}}"#
                    }
                } else {
                    "{}"
                };
                let mut module = declaration(&context(*kind, &name, 1), params);
                module.description = "Equal descriptive names Ω\n".into();
                module
            })
            .collect()
    }
    fn connection_input(plan: &LegacyModuleIdentityPlan, text: &str) -> SavedLegacyConnections {
        SavedLegacyConnections::parse(
            plan.graph(),
            text,
            LegacyConnectionLimits {
                bytes: LegacyConnectionBytes::new(262144),
                connections: LegacyConnectionCount::new(4096),
            },
        )
        .unwrap()
    }
    fn batch(
        plan: &LegacyModuleIdentityPlan,
        owner: &DocumentRevisionOwner,
        ctx: &[SavedNativeModuleContext],
    ) -> Result<BoundLegacyModuleBatchDraft, LegacyBoundModuleError> {
        plan.prepare_bound_modules(
            ctx,
            &super::saved_sampler::declarations(owner),
            LegacySamplerBindingCount::new(5),
        )
    }
    #[test]
    fn mixed_native_and_two_sampler_modules_keep_complete_headers_values_and_fresh_ids() {
        let owner = super::saved_sampler::destination();
        let kinds: Vec<_> = KINDS
            .iter()
            .map(|kind| (*kind, 1))
            .chain([(ModuleType::Sampler, 1), (ModuleType::Sampler, 2)])
            .collect();
        let source = states(&kinds);
        let plan = plan(&owner, &source);
        let ctx = contexts(&plan);
        assert!(plan.prepare_modules(&ctx).is_err());
        let draft = batch(&plan, &owner, &ctx).unwrap();
        assert_eq!(draft.modules().len(), 69);
        let raw = serde_json::to_string(&source).unwrap();
        let effective = loaded(&raw, &ctx);
        for module in draft.modules() {
            let source = source
                .iter()
                .find(|state| state.id == module.source().as_str())
                .unwrap();
            assert_eq!(module.description(), source.description);
            assert_eq!(module.position().x.as_f32(), source.position.x);
            assert_eq!(module.position().y.as_f32(), source.position.y);
            assert!(
                module.node().as_u64()
                    > owner
                        .snapshot()
                        .document()
                        .data()
                        .allocation
                        .high_water()
                        .as_u64()
            );
            if module.kind() == ModuleType::Sampler {
                assert!(module.native_parameters().is_none());
                assert!(
                    module
                        .sampler_parameters()
                        .unwrap()
                        .hydration_raw()
                        .is_some()
                );
            } else {
                assert!(module.native_parameters().is_some());
                assert!(module.sampler_parameters().is_none());
            }
        }
        draft.check_source(&plan).unwrap();
        draft.check_destination(&owner).unwrap();
        let admitted = draft.admit(&effective).unwrap();
        admitted.check_source(&plan).unwrap();
        assert_eq!(admitted.modules().len(), 69);
        for module in admitted.modules() {
            assert_eq!(
                module.native_parameters().is_some(),
                module.kind() != ModuleType::Sampler
            );
            assert_eq!(
                module.sampler_parameters().is_some(),
                module.kind() == ModuleType::Sampler
            );
            assert_eq!(module.description(), "Equal descriptive names Ω\n");
        }
        let (_, floor, nodes, positions) = admitted.into_parts();
        assert_eq!(floor, *plan.candidate_allocation());
        assert_eq!(nodes.len(), positions.len());
        let mut reordered = source;
        reordered.reverse();
        let other = plan_for(&owner, &reordered);
        let mut other_ctx = contexts(&other);
        other_ctx.reverse();
        let other_draft = batch(&other, &owner, &other_ctx).unwrap();
        assert!(other_draft.check_source(&plan).is_err());
        let other_effective = loaded(&serde_json::to_string(&reordered).unwrap(), &other_ctx);
        let (_, other_floor, other_nodes, other_positions) =
            other_draft.admit(&other_effective).unwrap().into_parts();
        assert_eq!(floor, other_floor);
        assert_eq!(nodes, other_nodes);
        assert_eq!(positions, other_positions);
    }
    fn plan_for(owner: &DocumentRevisionOwner, source: &[ModuleState]) -> LegacyModuleIdentityPlan {
        plan(owner, source)
    }
    #[test]
    fn combined_topology_uses_same_sampler_nodes_ports_and_stereo_source_dispositions() {
        let owner = super::saved_sampler::destination();
        let source = states(&[
            (ModuleType::Sampler, 1),
            (ModuleType::Sampler, 2),
            (ModuleType::Envelope, 1),
            (ModuleType::Amplifier, 1),
            (ModuleType::StereoOutput, 1),
        ]);
        let plan = plan(&owner, &source);
        let ctx = contexts(&plan);
        let sampler = format!("{}-1", ModuleType::Sampler.prefix());
        let second = format!("{}-2", ModuleType::Sampler.prefix());
        let text = json!([
            {"from":[sampler,"out"],"to":["amp-1","in"]},
            {"from":[second,"out"],"to":["amp-1","in"]},
            {"from":["env-1","out"],"to":["amp-1","cv"]},
            {"from":["amp-1","left"],"to":["out-1","in_l"]},
            {"from":["amp-1","out_l"],"to":["out-1","in_l"]},
            {"from":["amp-1","right"],"to":["out-1","in_r"]},
        ])
        .to_string();
        let saved = connection_input(&plan, &text);
        assert!(plan.prepare_voice_connections(&saved, &ctx).is_err());
        let prepared = plan
            .prepare_bound_voice_graph(
                &saved,
                &ctx,
                &super::saved_sampler::declarations(&owner),
                LegacySamplerBindingCount::new(5),
            )
            .unwrap();
        prepared.check_source(&plan).unwrap();
        prepared.check_destination(&owner).unwrap();
        assert_eq!(prepared.topology().edges().len(), 5);
        assert_eq!(prepared.topology().resolutions().len(), 6);
        let output = plan
            .bindings()
            .find(|binding| binding.address().kind() == ModuleType::StereoOutput)
            .unwrap()
            .node();
        assert_eq!(prepared.topology().voice_outputs().terminal(), Some(output));
        let effective = loaded(&serde_json::to_string(&source).unwrap(), &ctx);
        let admitted = prepared.admit(&effective).unwrap();
        admitted.check_source(&plan).unwrap();
        admitted.check_destination(&owner).unwrap();
        assert_eq!(admitted.modules().modules().len(), 5);
        assert_eq!(admitted.topology().processing_order().len(), 5);
        let (graph, positions, proof) = admitted.into_parts();
        assert_eq!(graph.id, plan.graph());
        assert_eq!(positions.len(), 5);
        assert_eq!(graph.edges, proof.edges());
        assert_eq!(graph.output.as_ref(), proof.output());
        assert!(
            proof.candidate_allocation().high_water() > plan.candidate_allocation().high_water()
        );
        let endpoints: std::collections::BTreeSet<_> =
            graph.nodes.iter().map(|node| node.id).collect();
        assert!(
            graph.edges.iter().all(
                |edge| endpoints.contains(&edge.from.node) && endpoints.contains(&edge.to.node)
            )
        );
        for bad in [
            r#"[{"from":["amp-1","out"],"to":["amp-1","in"]}]"#,
            r#"[{"from":["env-1","missing"],"to":["amp-1","cv"]}]"#,
            r#"[{"from":["amp-99","out"],"to":["amp-1","in"]}]"#,
        ] {
            assert!(
                plan.prepare_bound_voice_graph(
                    &connection_input(&plan, bad),
                    &ctx,
                    &super::saved_sampler::declarations(&owner),
                    LegacySamplerBindingCount::new(5)
                )
                .is_err()
            );
        }
    }
    #[test]
    fn whole_batch_refuses_later_value_loss_and_all_missing_duplicate_foreign_snapshots_or_contexts()
     {
        let owner = super::saved_sampler::destination();
        let before = owner.snapshot();
        let source = states(&[(ModuleType::Amplifier, 1), (ModuleType::Sampler, 1)]);
        let plan = plan(&owner, &source);
        let ctx = contexts(&plan);
        let effective = loaded(&serde_json::to_string(&source).unwrap(), &ctx);
        let mut cases = Vec::new();
        let mut missing = effective.clone();
        missing.pop();
        cases.push(missing);
        let mut duplicate = effective.clone();
        duplicate.push(effective[0].clone());
        cases.push(duplicate);
        let mut foreign = effective.clone();
        foreign.push(SavedNativeModuleEffective {
            node: NodeId::try_from(u64::MAX).unwrap(),
            parameters: Vec::new(),
        });
        cases.push(foreign);
        let mut changed = effective.clone();
        let sampler = changed
            .iter_mut()
            .find(|value| {
                value
                    .parameters
                    .iter()
                    .any(|p| matches!(p, Param::Sampler(_)))
            })
            .unwrap();
        sampler
            .parameters
            .iter_mut()
            .filter(|p| matches!(p, Param::Sampler(SamplerParam::SampleSelect(_))))
            .for_each(|p| *p = Param::sample_select(1));
        cases.push(changed);
        for snapshots in cases {
            assert!(
                batch(&plan, &owner, &ctx)
                    .unwrap()
                    .admit(&snapshots)
                    .is_err()
            );
        }
        let mut missing = ctx.clone();
        missing.pop();
        assert!(batch(&plan, &owner, &missing).is_err());
        let mut duplicate = ctx.clone();
        duplicate.push(ctx[0].clone());
        assert!(batch(&plan, &owner, &duplicate).is_err());
        let mut extra = ctx.clone();
        extra.push(context(ModuleType::Envelope, "env-99", u64::MAX));
        assert!(batch(&plan, &owner, &extra).is_err());
        let mut wrong_kind = ctx.clone();
        wrong_kind[0].kind = ModuleType::Filter;
        assert!(batch(&plan, &owner, &wrong_kind).is_err());
        let mut foreign = ctx.clone();
        foreign[0].node = NodeId::try_from(u64::MAX).unwrap();
        assert!(batch(&plan, &owner, &foreign).is_err());
        assert!(
            plan.prepare_bound_modules(&ctx, &[], LegacySamplerBindingCount::new(0))
                .is_err()
        );
        assert!(
            plan.prepare_bound_modules(
                &ctx,
                &super::saved_sampler::declarations(&owner),
                LegacySamplerBindingCount::new(4)
            )
            .is_err()
        );
        let mut lossy = source;
        lossy
            .iter_mut()
            .find(|m| m.module_type == ModuleType::Sampler)
            .unwrap()
            .parameters
            .insert("level".into(), ParamValue::Float(1.5));
        let lossy_plan = plan_for(&owner, &lossy);
        let lossy_ctx = contexts(&lossy_plan);
        let values = loaded(&serde_json::to_string(&lossy).unwrap(), &lossy_ctx);
        assert!(
            batch(&lossy_plan, &owner, &lossy_ctx)
                .unwrap()
                .admit(&values)
                .is_err()
        );
        assert_eq!(owner.snapshot().revision(), before.revision());
        assert_eq!(
            owner.snapshot().document().data().allocation,
            before.document().data().allocation
        );
    }
    #[test]
    fn captured_module_plan_keeps_old_sample_map_and_refuses_current_destination_after_edit() {
        let mut owner = super::saved_sampler::destination();
        let before = owner.snapshot();
        let declarations = super::saved_sampler::declarations(&owner);
        let source = states(&[(ModuleType::Sampler, 1)]);
        let plan = plan(&owner, &source);
        let ctx = contexts(&plan);
        let other = plan_for(&owner, &source);
        assert!(
            batch(&plan, &owner, &ctx)
                .unwrap()
                .check_source(&other)
                .is_err()
        );
        assert!(
            batch(&plan, &owner, &ctx)
                .unwrap()
                .check_destination(&super::saved_sampler::destination())
                .is_err()
        );
        let assigned = declarations
            .iter()
            .find(|d| d.source.as_u64() == u64::MAX)
            .unwrap()
            .map;
        let empty = declarations
            .iter()
            .find(|d| d.source.as_u64() == 0)
            .unwrap()
            .map;
        let mut candidate = before.document().candidate();
        let NodeDefinition::Sampler(original) = &mut candidate.master.effects.nodes[0].definition
        else {
            panic!("fixture")
        };
        original.map = empty;
        candidate.sampling = SamplingData::new(
            candidate.sampling.samples().to_vec(),
            candidate
                .sampling
                .maps()
                .iter()
                .filter(|m| m.id() != assigned)
                .cloned()
                .collect(),
        )
        .unwrap();
        let prepared = owner
            .prepare(
                before.revision().expected(),
                candidate,
                before.assets().clone(),
            )
            .unwrap();
        let _published = owner.commit(prepared).unwrap();
        let draft = plan
            .prepare_bound_modules(&ctx, &declarations, LegacySamplerBindingCount::new(5))
            .unwrap();
        assert_eq!(
            draft.modules()[0]
                .sampler_parameters()
                .unwrap()
                .binding()
                .map,
            assigned
        );
        assert!(draft.check_destination(&owner).is_err());
        let current = plan_for(&owner, &source);
        assert!(
            current
                .prepare_bound_modules(
                    &contexts(&current),
                    &declarations,
                    LegacySamplerBindingCount::new(5)
                )
                .is_err()
        );
        let (_, _, nodes, _) = draft
            .admit(&loaded(&serde_json::to_string(&source).unwrap(), &ctx))
            .unwrap()
            .into_parts();
        assert!(
            owner
                .prepare(
                    before.revision().expected(),
                    before.document().candidate(),
                    before.assets().clone()
                )
                .is_err()
        );
        assert_eq!(nodes.len(), 1);
        assert_eq!(
            before
                .document()
                .data()
                .sampling
                .maps()
                .iter()
                .filter(|m| m.id() == assigned)
                .count(),
            1
        );
    }
    #[test]
    fn shared_header_walk_preserves_defaults_and_old_source_order_error_precedence() {
        let owner = super::saved_sampler::destination();
        let graph = owner.snapshot().document().data().master.effects.id;
        let name = format!("{}-1", ModuleType::Sampler.prefix());
        let text =
            json!([{"id":name,"type":"sampler","position":{"x":-0.0,"y":17.25}}]).to_string();
        let raw = SavedNativeModules::parse(graph, &text, module_limits()).unwrap();
        let plan = owner.plan_legacy_module_identities(raw).unwrap();
        let ctx = contexts(&plan);
        let draft = batch(&plan, &owner, &ctx).unwrap();
        let module = &draft.modules()[0];
        assert_eq!(
            module.defaulted_fields(),
            [
                DefaultedModuleField::Description,
                DefaultedModuleField::Parameters,
                DefaultedModuleField::Scripts
            ]
        );
        assert_eq!(
            module
                .sampler_parameters()
                .unwrap()
                .binding()
                .source
                .as_u64(),
            0
        );
        let _admitted = draft.admit(&loaded(&text, &ctx)).unwrap();
        let a = context(ModuleType::Amplifier, "amp-1", 1);
        let b = context(ModuleType::Amplifier, "amp-2", 2);
        let mut bad = declaration(&a, r#"{"level":-1}"#);
        bad.description.clear();
        let mut later = declaration(&b, "{}");
        later.module_type = ModuleType::Envelope;
        let source = serde_json::to_string(&[bad, later]).unwrap();
        let raw = SavedNativeModules::parse(graph, &source, module_limits()).unwrap();
        assert!(matches!(
            raw.prepare(&[a, b]),
            Err(synth_v1_import::authoring::saved_modules::SavedModuleError::Parameters(_))
        ));
    }
    #[test]
    fn sampler_headers_scripts_later_references_and_one_over_inputs_refuse_atomically() {
        let owner = super::saved_sampler::destination();
        let before = owner.snapshot();
        let graph = before.document().data().master.effects.id;
        let mut source = states(&[(ModuleType::Sampler, 1), (ModuleType::Sampler, 2)]);
        source[1].parameters.insert(
            "sample_select".into(),
            ParamValue::SampleId { sample_id: 19 },
        );
        let later = plan_for(&owner, &source);
        assert!(batch(&later, &owner, &contexts(&later)).is_err());
        source[1].parameters.insert(
            "sample_select".into(),
            ParamValue::SampleId { sample_id: 0 },
        );
        source[1]
            .scripts
            .insert("1".into(), "source must not be dropped".into());
        let scripts = plan_for(&owner, &source);
        assert!(batch(&scripts, &owner, &contexts(&scripts)).is_err());
        let name = format!("{}-1", ModuleType::Sampler.prefix());
        for patch in [
            json!({"position":null}),
            json!({"position":[0,0]}),
            json!({"description":null}),
            json!({"parameters":null}),
            json!({"scripts":null}),
            json!({"unknown":0}),
        ] {
            let mut value = json!({"id":name,"type":"sampler","position":{"x":0,"y":0}});
            value
                .as_object_mut()
                .unwrap()
                .extend(patch.as_object().unwrap().clone());
            let text = json!([value]).to_string();
            let parsed = SavedNativeModules::parse(graph, &text, module_limits()).unwrap();
            match owner.plan_legacy_module_identities(parsed) {
                Err(_) => {}
                Ok(plan) => assert!(batch(&plan, &owner, &contexts(&plan)).is_err()),
            }
        }
        let many = states(
            &(1..=u16::try_from(module_limits().modules.get() + 1).unwrap())
                .map(|id| (ModuleType::Sampler, id))
                .collect::<Vec<_>>(),
        );
        let text = serde_json::to_string(&many).unwrap();
        assert!(SavedNativeModules::parse(graph, &text, module_limits()).is_err());
        let text = serde_json::to_string(&states(&[(ModuleType::Sampler, 1)])).unwrap();
        let mut limited = module_limits();
        limited.bytes =
            synth_v1_import::authoring::saved_modules::SavedModuleBytes::new(text.len() - 1);
        assert!(SavedNativeModules::parse(graph, &text, limited).is_err());
        let plan = plan_for(&owner, &states(&[(ModuleType::Sampler, 1)]));
        let text = r#"[{"from":["amp-1","out"],"to":["amp-2","in"]},{"from":["amp-2","out"],"to":["amp-3","in"]}]"#;
        assert!(
            SavedLegacyConnections::parse(
                plan.graph(),
                text,
                LegacyConnectionLimits {
                    bytes: LegacyConnectionBytes::new(4096),
                    connections: LegacyConnectionCount::new(1)
                }
            )
            .is_err()
        );
        assert_eq!(owner.snapshot().revision(), before.revision());
        assert_eq!(
            serde_json::to_vec(owner.snapshot().document()).unwrap(),
            serde_json::to_vec(before.document()).unwrap()
        );
    }
}

mod legacy_sample_asset_capture {
    use super::*;
    use std::io::{Cursor, Write};
    use synth_project_v2::identity::SampleId as CanonicalSampleId;
    use synth_v1_import::authoring::legacy_sample_assets::*;
    pub(super) fn wave(bits: u16, float: bool, rate: u32, channels: u16) -> Vec<u8> {
        let mut cursor = Cursor::new(Vec::new());
        let mut writer = hound::WavWriter::new(
            &mut cursor,
            hound::WavSpec {
                channels,
                sample_rate: rate,
                bits_per_sample: bits,
                sample_format: if float {
                    hound::SampleFormat::Float
                } else {
                    hound::SampleFormat::Int
                },
            },
        )
        .unwrap();
        for index in 0..(8 * usize::from(channels)) {
            if float {
                writer
                    .write_sample([0.0_f32, -0.0, 0.125, -0.25, 1.5, -1.5, 0.5, -0.5][index % 8])
                    .unwrap();
            } else if bits == 16 {
                writer
                    .write_sample([i16::MIN, i16::MAX, -1, 0, 1, 16384, -16384, 31][index % 8])
                    .unwrap();
            } else if bits == 24 {
                writer
                    .write_sample(
                        [
                            -8_388_608_i32,
                            8_388_607,
                            -1,
                            0,
                            1,
                            123456,
                            -234567,
                            7654321,
                        ][index % 8],
                    )
                    .unwrap();
            } else {
                writer.write_sample(0_i8).unwrap();
            }
        }
        writer.finalize().unwrap();
        cursor.into_inner()
    }
    fn loaded(path: &str, bytes: &[u8], metadata: Option<&str>) -> synth_sampler::Sample {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("captured.ptz.zip");
        let output = std::fs::File::create(&file).unwrap();
        let mut zip = zip::ZipWriter::new(output);
        let options = zip::write::SimpleFileOptions::default();
        let project = pertylizer::project::ProjectFile::new(
            Vec::new(),
            0,
            None,
            synth_sequencer::Song::new("Sample source"),
            Default::default(),
        );
        zip.start_file("project.json", options).unwrap();
        zip.write_all(serde_json::to_string(&project).unwrap().as_bytes())
            .unwrap();
        zip.start_file(path, options).unwrap();
        zip.write_all(bytes).unwrap();
        if let Some(metadata) = metadata {
            zip.start_file("metadata.json", options).unwrap();
            zip.write_all(metadata.as_bytes()).unwrap();
        }
        let _file = zip.finish().unwrap();
        let mut library = synth_sampler::SampleLibrary::new();
        let _project = pertylizer::bundle::load_bundle(&file, &mut library).unwrap();
        let key = LegacyWaveKey::parse(path.to_owned()).unwrap();
        library.get(key.source()).unwrap().clone()
    }
    fn limits() -> LegacyWaveLimits {
        LegacyWaveLimits {
            source: LegacyWaveBytes::new(65536),
            pcm: LegacyPcmBytes::new(65536),
        }
    }
    fn metadata_limits() -> LegacyMetadataLimits {
        LegacyMetadataLimits {
            bytes: LegacyMetadataBytes::new(65536),
            entries: LegacyMetadataEntryCount::new(32),
        }
    }
    pub(super) fn capture(path: &str, bytes: &[u8]) -> LegacyWaveCapture {
        LegacyWaveCapture::decode(
            LegacyWaveKey::parse(path.to_owned()).unwrap(),
            bytes.to_vec().into_boxed_slice(),
            limits(),
        )
        .unwrap()
    }
    pub(super) fn entry(id: u64, rate: u32, channels: u16) -> serde_json::Value {
        json!({"id":id,"name":"Ω source\u{0000}","sample_rate":rate,"channels":channels,"frame_count":8,"root_note":null,"loop_region":null,"crop":null})
    }
    pub(super) fn manifest(entries: Vec<serde_json::Value>) -> String {
        json!({"samples":entries}).to_string()
    }
    pub(super) fn parsed(text: &str) -> LegacyBundleMetadata {
        LegacyBundleMetadata::parse(text, metadata_limits()).unwrap()
    }
    fn target() -> CanonicalSampleId {
        CanonicalSampleId::try_from(999_u64).unwrap()
    }
    pub(super) fn bits(asset: &synth_project_v2::assets::CanonicalAsset) -> Vec<u32> {
        asset.bytes()[24..]
            .as_chunks::<4>()
            .0
            .iter()
            .map(|bytes| u32::from_le_bytes(*bytes))
            .collect()
    }
    #[test]
    fn sealed_wav_capture_matches_actual_v1_bundle_decode_bits_shape_and_original_bytes() {
        for rate in [8000, 44100, 48000, 96000] {
            for channels in [1, 2, 3] {
                for (depth, float) in [(32, true), (16, false), (24, false)] {
                    let bytes = wave(depth, float, rate, channels);
                    let actual = loaded("samples/16777217.wav", &bytes, None);
                    let decoded = capture("samples/16777217.wav", &bytes);
                    assert_eq!(decoded.key().source().as_u64(), 16_777_217);
                    assert_eq!(decoded.original().bytes(), bytes);
                    assert_eq!(
                        decoded.shape().rate().as_device_rate().as_u32(),
                        actual.meta.sample_rate.as_u32()
                    );
                    assert_eq!(
                        decoded.shape().channels().as_u32(),
                        u32::from(actual.meta.channels.count())
                    );
                    assert_eq!(
                        decoded.shape().frames().as_u64(),
                        u64::try_from(actual.meta.frame_count.as_usize()).unwrap()
                    );
                    assert_eq!(
                        bits(decoded.pcm()),
                        actual
                            .data
                            .iter()
                            .map(|value| value.to_bits())
                            .collect::<Vec<_>>()
                    );
                    assert_eq!(
                        decoded.encoding(),
                        if float {
                            LegacyWaveEncoding::Float32
                        } else if depth == 16 {
                            LegacyWaveEncoding::Pcm16
                        } else {
                            LegacyWaveEncoding::Pcm24
                        }
                    );
                    if !float {
                        assert!(actual.data[0] < -1.0);
                    }
                }
            }
        }
    }
    #[test]
    fn source_filename_spelling_and_large_u64_ids_never_become_canonical_identity() {
        let bytes = wave(32, true, 44100, 1);
        for path in [
            "samples/0001.wav",
            "samples/+16777217.wav",
            "samples/18446744073709551614.wav",
        ] {
            let actual = loaded(path, &bytes, None);
            let captured = capture(path, &bytes);
            let key = captured.key().source();
            assert_eq!(actual.meta.id, key);
            let draft = LegacyBundleMetadata::absent()
                .prepare_sample(captured, target())
                .unwrap();
            assert_eq!(draft.sample().id(), target());
            assert_ne!(draft.sample().id().as_u64(), key.as_u64());
            let _admitted = draft.admit().unwrap();
        }
        for path in [
            "1.wav",
            "samples/0.wav",
            "samples/-1.wav",
            "samples/1.WAV",
            "samples/1.wav/other",
            "samples/../1.wav",
            "samples/18446744073709551616.wav",
        ] {
            assert!(LegacyWaveKey::parse(path.into()).is_err(), "{path}");
        }
    }
    #[test]
    fn metadata_defaults_optional_values_last_duplicate_and_all_entry_text_remain_visible() {
        let bytes = wave(32, true, 44100, 1);
        let mut first = entry(1, 44100, 1);
        first["name"] = json!("first");
        let mut last = first.clone();
        last["name"] = json!("last\u{0000}Ω");
        last["root_note"] = json!(69);
        last["crop"] = json!({"start":1,"end":7});
        last["loop_region"] = json!({"start":2,"end":6,"crossfade":4096});
        let text = manifest(vec![first, entry(99, 44100, 1), last]);
        let actual = loaded("samples/1.wav", &bytes, Some(&text));
        let metadata = parsed(&text);
        assert_eq!(metadata.entries().len(), 3);
        assert!(metadata.entries()[2].raw().contains("last"));
        let draft = metadata
            .prepare_sample(capture("samples/1.wav", &bytes), target())
            .unwrap();
        assert_eq!(draft.sample().name(), actual.meta.name);
        assert_eq!(draft.sample().description(), actual.meta.description);
        assert_eq!(
            draft.sample().defaults().root_key().map(|n| n.as_u8()),
            actual.meta.root_note.map(|n| n.as_u8())
        );
        let crop = draft.sample().defaults().crop().unwrap();
        let source = actual.meta.crop.unwrap();
        assert_eq!(
            crop.start().as_u64(),
            u64::try_from(source.start.as_usize()).unwrap()
        );
        assert_eq!(
            crop.end().as_u64(),
            u64::try_from(source.end.as_usize()).unwrap()
        );
        assert_eq!(
            draft
                .sample()
                .defaults()
                .loop_region()
                .unwrap()
                .crossfade()
                .as_u64(),
            4096
        );
        assert_eq!(draft.resolution().selected().unwrap().get(), 2);
        assert_eq!(draft.resolution().shadowed()[0].get(), 0);
        let _admitted = draft.admit().unwrap();
        for text in [
            None,
            Some(r#"{"samples":[]}"#),
            Some(
                r#"{"samples":[{"id":1,"name":"N","sample_rate":44100,"channels":1,"frame_count":8}]}"#,
            ),
        ] {
            let actual = loaded("samples/1.wav", &bytes, text);
            let metadata = text.map_or_else(LegacyBundleMetadata::absent, parsed);
            let draft = metadata
                .prepare_sample(capture("samples/1.wav", &bytes), target())
                .unwrap();
            assert_eq!(draft.sample().name(), actual.meta.name);
            assert_eq!(
                draft.sample().defaults().root_key().map(|n| n.as_u8()),
                actual.meta.root_note.map(|n| n.as_u8())
            );
            assert_eq!(
                draft.resolution().presence(),
                if text.is_some() {
                    LegacyMetadataPresence::Present
                } else {
                    LegacyMetadataPresence::Absent
                }
            );
            let _admitted = draft.admit().unwrap();
        }
    }
    #[test]
    fn actual_v1_ignores_manifest_shape_but_new_draft_reports_and_refuses_each_conflict() {
        let bytes = wave(32, true, 44100, 2);
        let mut value = entry(1, 8000, 1);
        value["frame_count"] = json!(999);
        let text = manifest(vec![value]);
        let actual = loaded("samples/1.wav", &bytes, Some(&text));
        assert_eq!(actual.meta.sample_rate.as_u32(), 44100);
        assert_eq!(actual.meta.channels.count(), 2);
        assert_eq!(actual.meta.frame_count.as_usize(), 8);
        let draft = parsed(&text)
            .prepare_sample(capture("samples/1.wav", &bytes), target())
            .unwrap();
        assert_eq!(draft.conflicts().len(), 3);
        assert_eq!(draft.wave().shape().rate().as_device_rate().as_u32(), 44100);
        for (conflict, field, declared, decoded) in [
            (
                &draft.conflicts()[0],
                LegacyShapeField::Rate,
                "8000",
                "44100",
            ),
            (&draft.conflicts()[1], LegacyShapeField::Channels, "1", "2"),
            (&draft.conflicts()[2], LegacyShapeField::Frames, "999", "8"),
        ] {
            assert_eq!(conflict.field(), field);
            assert_eq!(conflict.declared(), declared);
            assert_eq!(conflict.decoded(), decoded);
        }
        assert!(matches!(
            draft.admit(),
            Err(LegacySampleAssetError::Conflicts { .. })
        ));
    }
    #[test]
    fn metadata_closed_shapes_numeric_domains_and_exact_limits_refuse_before_admitted_sample() {
        for text in [
            "null",
            "[]",
            "{}",
            r#"{"samples":null}"#,
            r#"{"samples":[],"extra":0}"#,
            r#"{"samples":[],"samples":[]}"#,
            r#"{"samples":[[1,"N",44100,1,8,null,null,null]]}"#,
            r#"{"samples":[{"id":1,"id":2,"name":"N","sample_rate":44100,"channels":1,"frame_count":8}]}"#,
            r#"{"samples":[{"id":1,"\u0069d":2,"name":"N","sample_rate":44100,"channels":1,"frame_count":8}]}"#,
        ] {
            assert!(
                LegacyBundleMetadata::parse(text, metadata_limits()).is_err(),
                "{text}"
            );
        }
        for (field, value) in [
            ("id", json!(-1)),
            ("id", json!(1.5)),
            ("root_note", json!(128)),
            ("sample_rate", json!("44100")),
            ("channels", json!(65536)),
            ("frame_count", json!(-1)),
            ("extra", json!(0)),
        ] {
            let mut row = entry(1, 44100, 1);
            row[field] = value;
            assert!(LegacyBundleMetadata::parse(&manifest(vec![row]), metadata_limits()).is_err());
        }
        let bytes = wave(32, true, 44100, 1);
        for (field, value) in [
            ("crop", json!({"start":0,"end":9})),
            ("crop", json!({"start":7,"end":1})),
            ("loop_region", json!({"start":0,"end":9,"crossfade":0})),
        ] {
            let mut row = entry(1, 44100, 1);
            row[field] = value;
            assert!(
                parsed(&manifest(vec![row]))
                    .prepare_sample(capture("samples/1.wav", &bytes), target())
                    .is_err()
            );
        }
        let text = manifest(vec![entry(1, 44100, 1)]);
        let exact = LegacyMetadataLimits {
            bytes: LegacyMetadataBytes::new(text.len()),
            entries: LegacyMetadataEntryCount::new(1),
        };
        let _exact = LegacyBundleMetadata::parse(&text, exact).unwrap();
        assert!(matches!(
            LegacyBundleMetadata::parse(
                &text,
                LegacyMetadataLimits {
                    bytes: LegacyMetadataBytes::new(text.len() - 1),
                    ..exact
                }
            ),
            Err(LegacySampleAssetError::MetadataBytes { .. })
        ));
        assert!(matches!(
            LegacyBundleMetadata::parse(
                &text,
                LegacyMetadataLimits {
                    entries: LegacyMetadataEntryCount::new(0),
                    ..exact
                }
            ),
            Err(LegacySampleAssetError::MetadataEntries { .. })
        ));
    }
    #[test]
    fn wav_limits_and_malformed_nonfinite_empty_unsupported_inputs_leave_no_capture() {
        let bytes = wave(32, true, 44100, 2);
        let key = || LegacyWaveKey::parse("samples/1.wav".into()).unwrap();
        let exact = LegacyWaveLimits {
            source: LegacyWaveBytes::new(bytes.len()),
            pcm: LegacyPcmBytes::new(24 + 8 * 2 * 4),
        };
        let _exact =
            LegacyWaveCapture::decode(key(), bytes.clone().into_boxed_slice(), exact).unwrap();
        assert!(matches!(
            LegacyWaveCapture::decode(
                key(),
                bytes.clone().into_boxed_slice(),
                LegacyWaveLimits {
                    source: LegacyWaveBytes::new(bytes.len() - 1),
                    ..exact
                }
            ),
            Err(LegacySampleAssetError::SourceBytes { .. })
        ));
        assert!(matches!(
            LegacyWaveCapture::decode(
                key(),
                bytes.clone().into_boxed_slice(),
                LegacyWaveLimits {
                    pcm: LegacyPcmBytes::new(24 + 8 * 2 * 4 - 1),
                    ..exact
                }
            ),
            Err(LegacySampleAssetError::PcmBytes { .. })
        ));
        for data in [
            Vec::new(),
            b"RIFF".to_vec(),
            bytes[..bytes.len() - 1].to_vec(),
            wave(8, false, 44100, 1),
        ] {
            assert!(LegacyWaveCapture::decode(key(), data.into_boxed_slice(), limits()).is_err());
        }

        let mut ragged = bytes.clone();
        let data = ragged
            .windows(4)
            .position(|value| value == b"data")
            .unwrap();
        ragged[data + 4..data + 8].copy_from_slice(&12_u32.to_le_bytes());
        ragged.truncate(data + 8 + 12);
        let riff_length = u32::try_from(ragged.len() - 8).unwrap();
        ragged[4..8].copy_from_slice(&riff_length.to_le_bytes());
        assert!(matches!(
            LegacyWaveCapture::decode(key(), ragged.into_boxed_slice(), limits()),
            Err(LegacySampleAssetError::Shape | LegacySampleAssetError::Wav(_))
        ));
        for value in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
            let mut cursor = Cursor::new(Vec::new());
            let mut w = hound::WavWriter::new(
                &mut cursor,
                hound::WavSpec {
                    channels: 1,
                    sample_rate: 44100,
                    bits_per_sample: 32,
                    sample_format: hound::SampleFormat::Float,
                },
            )
            .unwrap();
            w.write_sample(value).unwrap();
            w.finalize().unwrap();
            assert!(
                LegacyWaveCapture::decode(key(), cursor.into_inner().into_boxed_slice(), limits())
                    .is_err()
            );
        }
        let mut cursor = Cursor::new(Vec::new());
        let w = hound::WavWriter::new(
            &mut cursor,
            hound::WavSpec {
                channels: 1,
                sample_rate: 44100,
                bits_per_sample: 32,
                sample_format: hound::SampleFormat::Float,
            },
        )
        .unwrap();
        w.finalize().unwrap();
        assert!(
            LegacyWaveCapture::decode(key(), cursor.into_inner().into_boxed_slice(), limits())
                .is_err()
        );
    }
    #[test]
    fn decoded_original_and_pcm_publish_reload_and_centrally_copy_as_one_sample() {
        use synth_project_v2::{
            authoring::AllocationAuthority,
            document::ProjectDocument,
            identity_table::EntityIdentity,
            json::{CanonicalJsonBytes, CanonicalJsonDepth, CanonicalJsonLimits},
            sampling::SamplingData,
        };
        let mut owner = super::saved_sampler::destination();
        let before = owner.snapshot();
        let bytes = wave(24, false, 48000, 2);
        let legacy = 18_446_744_073_709_551_614;
        let path = format!("samples/{legacy}.wav");
        let text = manifest(vec![entry(legacy, 48000, 2)]);
        let authority = AllocationAuthority::open(before.document().data().allocation.clone());
        let mut batch = authority.begin();
        let id = batch.allocate().unwrap();
        let draft = parsed(&text)
            .prepare_sample(capture(&path, &bytes), id)
            .unwrap();
        let original = draft.wave().original().id();
        let pcm = draft.wave().pcm().id();
        let (sample, assets) = draft.admit().unwrap().into_parts();
        assert_eq!(sample.source().original_bytes(), Some(original));
        assert_eq!(sample.pcm(), pcm);
        assert_ne!(sample.id().as_u64(), legacy);
        let assets = before.assets().admit_batch(assets).unwrap();
        let mut candidate = before.document().candidate();
        candidate.allocation = batch.candidate_snapshot(&authority).unwrap();
        let mut samples = candidate.sampling.samples().to_vec();
        samples.push(sample.clone());
        candidate.sampling =
            SamplingData::new(samples, candidate.sampling.maps().to_vec()).unwrap();
        let prepared = owner
            .prepare(before.revision().expected(), candidate, assets)
            .unwrap();
        let publication = owner.commit(prepared).unwrap();
        let current = publication.snapshot();
        assert_eq!(
            current
                .assets()
                .get(
                    original,
                    synth_project_v2::assets::AssetEncoding::SourceBytesV1
                )
                .unwrap()
                .bytes(),
            bytes
        );
        let json = serde_json::to_string(current.document()).unwrap();
        let restored = ProjectDocument::decode_json(
            &json,
            current.assets(),
            CanonicalJsonLimits {
                bytes: CanonicalJsonBytes::new(json.len()),
                depth: CanonicalJsonDepth::MAX,
            },
        )
        .unwrap();
        assert_eq!(restored.data(), current.document().data());
        let plan = owner
            .plan_copy_identities(current.clone(), [EntityIdentity::of(id)])
            .unwrap();
        let copied = plan.copy_sampling(&plan.model_bindings().unwrap()).unwrap();
        let copied_sample = copied
            .sampling()
            .samples()
            .iter()
            .find(|value| value.id() != id && value.source().original_bytes() == Some(original))
            .unwrap();
        assert_ne!(copied_sample.id(), id);
        assert_eq!(copied_sample.pcm(), pcm);
        assert_eq!(copied_sample.defaults(), sample.defaults());
        assert_eq!(
            copied
                .assets()
                .get(
                    original,
                    synth_project_v2::assets::AssetEncoding::SourceBytesV1
                )
                .unwrap()
                .bytes(),
            bytes
        );
        let (sampling, assets) = copied.into_parts();
        let mut candidate = current.document().candidate();
        candidate.allocation = plan.candidate_allocation().clone();
        candidate.sampling = sampling;
        plan.check_destination(&owner).unwrap();
        let prepared = owner
            .prepare(current.revision().expected(), candidate, assets)
            .unwrap();
        let _publication = owner.commit(prepared).unwrap();
        assert!(
            before
                .assets()
                .get(
                    original,
                    synth_project_v2::assets::AssetEncoding::SourceBytesV1
                )
                .is_err()
        );
    }
    #[test]
    fn pcm24_exact_conversion_matches_v1_across_every_high_word_and_six_low_byte_boundaries() {
        let mut cursor = Cursor::new(Vec::new());
        let mut writer = hound::WavWriter::new(
            &mut cursor,
            hound::WavSpec {
                channels: 1,
                sample_rate: 48000,
                bits_per_sample: 24,
                sample_format: hound::SampleFormat::Int,
            },
        )
        .unwrap();
        for high in i16::MIN..=i16::MAX {
            for low in [0_u8, 1, 127, 128, 254, 255] {
                writer
                    .write_sample(i32::from(high) * 256 + i32::from(low))
                    .unwrap();
            }
        }
        writer.finalize().unwrap();
        let bytes = cursor.into_inner();
        let actual = loaded("samples/1.wav", &bytes, None);
        let capture = LegacyWaveCapture::decode(
            LegacyWaveKey::parse("samples/1.wav".into()).unwrap(),
            bytes.into_boxed_slice(),
            LegacyWaveLimits {
                source: LegacyWaveBytes::new(2_000_000),
                pcm: LegacyPcmBytes::new(2_000_000),
            },
        )
        .unwrap();
        assert_eq!(actual.data.len(), 393216);
        assert_eq!(
            bits(capture.pcm()),
            actual
                .data
                .iter()
                .map(|value| value.to_bits())
                .collect::<Vec<_>>()
        );
    }
}

mod atomic_library_graph {
    use super::legacy_module_identities::contexts;
    use super::legacy_sample_asset_capture::{bits, capture, entry, manifest, parsed, wave};
    use super::whole_modules::{context, declaration, loaded, module_limits};
    use super::*;
    use synth_project_v2::{
        assets::AssetEncoding,
        authoring::revision::{
            DocumentRevisionOwner, OpenInstanceCount, OpenInstanceRegistry, SnapshotEffect,
        },
        document::ProjectDocument,
        editor::GraphLayout,
        json::{CanonicalJsonBytes, CanonicalJsonDepth, CanonicalJsonLimits},
    };
    use synth_v1_import::authoring::{
        copy::{
            legacy_modules::{connections::*, library::*},
            legacy_sampler::LegacySamplerBindingCount,
        },
        legacy_sample_assets::*,
        saved_modules::SavedNativeModules,
    };
    fn destination(floor: Option<u64>) -> (DocumentRevisionOwner, GraphLayout) {
        let (mut data, assets) = super::legacy_sampler_fixture::fixture();
        let mut scaffold = data.editor.layouts.pop().unwrap();
        scaffold.nodes.clear();
        scaffold.groups.clear();
        data.editor.layouts.clear();
        data.master.effects.nodes.clear();
        data.master.effects.edges.clear();
        data.master.effects.output = None;
        data.master.effect_order.clear();
        if let Some(floor) = floor {
            let mut raw = serde_json::to_value(&data.allocation).unwrap();
            raw["high_water"] = json!(floor.to_string());
            data.allocation = serde_json::from_value(raw).unwrap();
        }
        let owner = OpenInstanceRegistry::new(OpenInstanceCount::new(1))
            .open_with(data, assets, |bytes| {
                bytes.fill(211);
                Ok(())
            })
            .unwrap();
        (owner, scaffold)
    }
    fn source(owner: &DocumentRevisionOwner, refs: &[u64]) -> (SavedNativeModules, String) {
        let states: Vec<_> = refs
            .iter()
            .enumerate()
            .map(|(i, id)| {
                let name = format!("{}-{}", ModuleType::Sampler.prefix(), i + 1);
                declaration(
                    &context(ModuleType::Sampler, &name, 1),
                    &format!("{{\"sample_select\":{{\"sample_id\":{id}}}}}"),
                )
            })
            .chain(std::iter::once(declaration(
                &context(ModuleType::Amplifier, "amp-1", 1),
                "{}",
            )))
            .collect();
        let raw = serde_json::to_string(&states).unwrap();
        (
            SavedNativeModules::parse(
                owner.snapshot().document().data().master.effects.id,
                &raw,
                module_limits(),
            )
            .unwrap(),
            raw,
        )
    }
    fn limits() -> LegacyLibraryLimits {
        LegacyLibraryLimits {
            entries: LegacyLibraryEntries::new(16),
            bytes: LegacyLibraryBytes::new(1_000_000),
        }
    }
    fn waves() -> Vec<LegacyWaveCapture> {
        vec![
            capture("samples/0001.wav", &wave(16, false, 48000, 1)),
            capture("samples/42.wav", &wave(24, false, 48000, 1)),
            capture("samples/+16777217.wav", &wave(32, true, 48000, 1)),
            capture("samples/1.wav", &wave(32, true, 48000, 1)),
        ]
    }
    fn metadata() -> LegacyBundleMetadata {
        let first = entry(1, 48000, 1);
        let mut last = first.clone();
        last["name"] = json!("Last selected metadata");
        last["root_note"] = json!(69);
        last["crop"] = json!({"start":1,"end":7});
        last["loop_region"] = json!({"start":2,"end":6,"crossfade":4096});
        parsed(&manifest(vec![first, entry(999, 48000, 1), last]))
    }
    fn connections(plan: &LegacyLibraryGraphPlan, rows: &str) -> SavedLegacyConnections {
        SavedLegacyConnections::parse(
            plan.module_plan().graph(),
            rows,
            LegacyConnectionLimits {
                bytes: LegacyConnectionBytes::new(4096),
                connections: LegacyConnectionCount::new(32),
            },
        )
        .unwrap()
    }
    fn plan(owner: &DocumentRevisionOwner, refs: &[u64]) -> (LegacyLibraryGraphPlan, String) {
        let (source, raw) = source(owner, refs);
        (
            owner
                .plan_legacy_library_graph(source, metadata(), waves(), limits())
                .unwrap(),
            raw,
        )
    }
    fn unchanged(
        owner: &DocumentRevisionOwner,
        before: &synth_project_v2::authoring::revision::ProjectSnapshot,
    ) {
        let now = owner.snapshot();
        assert_eq!(now.revision(), before.revision());
        assert_eq!(now.document().data(), before.document().data());
        for sample in before.document().data().sampling.samples() {
            assert_eq!(
                now.assets()
                    .get(sample.pcm(), AssetEncoding::PcmF32LeV1)
                    .unwrap()
                    .bytes(),
                before
                    .assets()
                    .get(sample.pcm(), AssetEncoding::PcmF32LeV1)
                    .unwrap()
                    .bytes()
            );
        }
    }
    #[test]
    fn library_and_shared_distinct_zero_sampler_graph_publish_in_exactly_one_revision() {
        let (mut owner, scaffold) = destination(None);
        let before = owner.snapshot();
        let (plan, raw) = plan(&owner, &[1, 16_777_217, 1, 0]);
        let ctx = contexts(plan.module_plan());
        assert!(
            plan.module_plan()
                .prepare_bound_modules(&ctx, plan.bindings(), LegacySamplerBindingCount::new(4))
                .is_err(),
            "old API must not see private staged library"
        );
        let effective = loaded(&raw, &ctx);
        let edges = format!(
            "[{{\"from\":[\"{}-1\",\"out\"],\"to\":[\"amp-1\",\"in\"]}}]",
            ModuleType::Sampler.prefix()
        );
        let prepared = plan
            .prepare(
                &owner,
                &connections(&plan, &edges),
                &ctx,
                &effective,
                scaffold,
            )
            .unwrap();
        unchanged(&owner, &before);
        assert_eq!(plan.report().entries().len(), 4);
        assert_eq!(
            plan.report()
                .entries()
                .iter()
                .map(|e| e.selected())
                .collect::<Vec<_>>(),
            [false, true, true, true]
        );
        assert_eq!(
            plan.report()
                .unmatched_metadata()
                .iter()
                .map(|i| i.get())
                .collect::<Vec<_>>(),
            [1]
        );
        assert_eq!(
            plan.report().samples()[0]
                .metadata()
                .selected()
                .unwrap()
                .get(),
            2
        );
        assert_eq!(plan.report().samples()[0].metadata().shadowed()[0].get(), 0);
        assert!(!plan.report().samples()[0].root_defaulted());
        assert!(plan.report().samples()[1].root_defaulted());
        assert!(
            plan.report()
                .samples()
                .iter()
                .all(|s| s.uses_full_frames_without_loop())
        );
        let data = prepared.snapshot().candidate().data();
        assert_eq!(
            data.sampling.samples().len(),
            before.document().data().sampling.samples().len() + 3
        );
        assert_eq!(
            data.sampling.maps().len(),
            before.document().data().sampling.maps().len() + 4
        );
        assert_eq!(data.master.effects.nodes.len(), 5);
        assert_eq!(data.master.effects.edges.len(), 1);
        assert_eq!(
            data.master.effect_order,
            prepared.topology().processing_order()
        );
        assert_eq!(data.editor.layouts.last().unwrap().nodes.len(), 5);
        let binding = plan
            .bindings()
            .iter()
            .find(|b| b.source.as_u64() == 1)
            .unwrap();
        let map = data
            .sampling
            .maps()
            .iter()
            .find(|m| m.id() == binding.map)
            .unwrap();
        let sample = data
            .sampling
            .samples()
            .iter()
            .find(|s| Some(s.id()) == binding.sample)
            .unwrap();
        assert_eq!(map.zones()[0].settings().region().start().as_u64(), 0);
        assert_eq!(map.zones()[0].settings().region().end().as_u64(), 8);
        assert!(map.zones()[0].settings().loop_region().is_none());
        assert_eq!(map.zones()[0].settings().root_key().as_u8(), 69);
        assert!(sample.defaults().crop().is_some());
        assert!(sample.defaults().loop_region().is_some());
        let original = sample.source().original_bytes().unwrap();
        let pcm = sample.pcm();
        let (snapshot, report, topology) = prepared.into_parts();
        assert_eq!(report.entries()[3].original(), original);
        assert!(
            snapshot.candidate().data().allocation.high_water()
                > topology.candidate_allocation().high_water()
        );
        let published = owner.commit(snapshot).unwrap();
        assert_eq!(published.effect(), SnapshotEffect::Published);
        assert_eq!(
            published.snapshot().revision().ordinal().as_u64(),
            before.revision().ordinal().as_u64() + 1
        );
        let current = published.snapshot();
        assert_eq!(
            current
                .assets()
                .get(original, AssetEncoding::SourceBytesV1)
                .unwrap()
                .bytes(),
            wave(32, true, 48000, 1)
        );
        assert_eq!(
            bits(
                current
                    .assets()
                    .get(pcm, AssetEncoding::PcmF32LeV1)
                    .unwrap()
            ),
            bits(capture("samples/1.wav", &wave(32, true, 48000, 1)).pcm())
        );
        let text = serde_json::to_string(current.document()).unwrap();
        let restored = ProjectDocument::decode_json(
            &text,
            current.assets(),
            CanonicalJsonLimits {
                bytes: CanonicalJsonBytes::new(text.len()),
                depth: CanonicalJsonDepth::MAX,
            },
        )
        .unwrap();
        assert_eq!(restored.data(), current.document().data());
        use synth_project_v2::identity_table::EntityIdentity;
        let copy = owner
            .plan_copy_identities(
                current.clone(),
                [
                    EntityIdentity::of(binding.sample.unwrap()),
                    EntityIdentity::of(binding.map),
                ],
            )
            .unwrap();
        let copied = copy.copy_sampling(&copy.model_bindings().unwrap()).unwrap();
        assert!(
            copied
                .sampling()
                .samples()
                .iter()
                .any(|s| s.id() != binding.sample.unwrap()
                    && s.pcm() == pcm
                    && s.source().original_bytes() == Some(original))
        );
        assert_eq!(
            copied
                .assets()
                .get(original, AssetEncoding::SourceBytesV1)
                .unwrap()
                .bytes(),
            wave(32, true, 48000, 1)
        );
    }
    #[test]
    fn late_reference_topology_effective_layout_and_stale_failures_never_publish_library() {
        let (mut owner, scaffold) = destination(None);
        let before = owner.snapshot();
        let (plan, raw) = plan(&owner, &[1, 16_777_217]);
        let ctx = contexts(plan.module_plan());
        let effective = loaded(&raw, &ctx);
        let mut bad = effective.clone();
        bad.pop();
        assert!(
            plan.prepare(
                &owner,
                &connections(&plan, "[]"),
                &ctx,
                &bad,
                scaffold.clone()
            )
            .is_err()
        );
        assert!(
            plan.prepare(
                &owner,
                &connections(&plan, r#"[{"from":["amp-99","out"],"to":["amp-1","in"]}]"#),
                &ctx,
                &effective,
                scaffold.clone()
            )
            .is_err()
        );
        let (dangling, dangling_raw) = self::plan(&owner, &[99]);
        let dangling_ctx = contexts(dangling.module_plan());
        assert!(
            dangling
                .prepare(
                    &owner,
                    &connections(&dangling, "[]"),
                    &dangling_ctx,
                    &loaded(&dangling_raw, &dangling_ctx),
                    scaffold.clone()
                )
                .is_err()
        );
        let (foreign, _) = destination(None);
        assert!(
            plan.prepare(
                &foreign,
                &connections(&plan, "[]"),
                &ctx,
                &effective,
                scaffold.clone()
            )
            .is_err()
        );
        let mut nonempty = scaffold.clone();
        nonempty
            .nodes
            .push(super::legacy_sampler_fixture::fixture().0.editor.layouts[0].nodes[0].clone());
        assert!(matches!(
            plan.prepare(
                &owner,
                &connections(&plan, "[]"),
                &ctx,
                &effective,
                nonempty
            ),
            Err(LegacyLibraryGraphError::NonemptyLayout)
        ));
        let prepared = plan
            .prepare(
                &owner,
                &connections(&plan, "[]"),
                &ctx,
                &effective,
                scaffold.clone(),
            )
            .unwrap();
        unchanged(&owner, &before);
        let mut edit = before.document().candidate();
        edit.metadata.name = "Intervening edit".into();
        let change = owner
            .prepare(before.revision().expected(), edit, before.assets().clone())
            .unwrap();
        let _intervening_publication = owner.commit(change).unwrap();
        let intervening = owner.snapshot();
        assert!(owner.commit(prepared.into_parts().0).is_err());
        assert!(
            plan.prepare(
                &owner,
                &connections(&plan, "[]"),
                &ctx,
                &effective,
                scaffold
            )
            .is_err()
        );
        unchanged(&owner, &intervening);
    }
    #[test]
    fn count_payload_conflict_nonempty_and_exhaustion_refusals_preserve_live_floor() {
        let (owner, _) = destination(None);
        let before = owner.snapshot();
        let bytes: usize = waves()
            .iter()
            .map(|w| w.original().bytes().len() + w.pcm().bytes().len())
            .sum();
        for bound in [
            LegacyLibraryLimits {
                entries: LegacyLibraryEntries::new(3),
                ..limits()
            },
            LegacyLibraryLimits {
                bytes: LegacyLibraryBytes::new(bytes - 1),
                ..limits()
            },
        ] {
            assert!(
                owner
                    .plan_legacy_library_graph(source(&owner, &[1]).0, metadata(), waves(), bound)
                    .is_err()
            );
        }
        let exact = LegacyLibraryLimits {
            entries: LegacyLibraryEntries::new(4),
            bytes: LegacyLibraryBytes::new(bytes),
        };
        assert!(
            owner
                .plan_legacy_library_graph(source(&owner, &[1]).0, metadata(), waves(), exact)
                .is_ok()
        );
        let wrong = parsed(&manifest(vec![entry(1, 8000, 2)]));
        assert!(
            owner
                .plan_legacy_library_graph(source(&owner, &[1]).0, wrong, waves(), limits())
                .is_err()
        );
        unchanged(&owner, &before);
        let nonempty = super::saved_sampler::destination();
        assert!(matches!(
            nonempty.plan_legacy_library_graph(
                source(&nonempty, &[1]).0,
                metadata(),
                waves(),
                limits()
            ),
            Err(LegacyLibraryGraphError::NonemptyGraph(_))
        ));
        let (exhausted, _) = destination(Some(u64::MAX));
        let before = exhausted.snapshot();
        assert!(matches!(
            exhausted.plan_legacy_library_graph(
                source(&exhausted, &[1]).0,
                metadata(),
                waves(),
                limits()
            ),
            Err(LegacyLibraryGraphError::Allocation(_))
        ));
        unchanged(&exhausted, &before);
    }
    #[test]
    fn empty_library_unassigned_map_is_private_until_one_graph_commit() {
        let (mut owner, scaffold) = destination(None);
        let before = owner.snapshot();
        let (input, raw) = source(&owner, &[0]);
        let plan = owner
            .plan_legacy_library_graph(
                input,
                LegacyBundleMetadata::absent(),
                Vec::new(),
                LegacyLibraryLimits {
                    entries: LegacyLibraryEntries::new(0),
                    bytes: LegacyLibraryBytes::new(0),
                },
            )
            .unwrap();
        let ctx = contexts(plan.module_plan());
        let prepared = plan
            .prepare(
                &owner,
                &connections(&plan, "[]"),
                &ctx,
                &loaded(&raw, &ctx),
                scaffold,
            )
            .unwrap();
        assert!(plan.bindings()[0].sample.is_none());
        assert!(
            plan.sampling()
                .maps()
                .iter()
                .find(|m| m.id() == plan.bindings()[0].map)
                .unwrap()
                .zones()
                .is_empty()
        );
        unchanged(&owner, &before);
        let _published = owner.commit(prepared.into_parts().0).unwrap();
        assert_eq!(
            owner.snapshot().document().data().sampling.samples().len(),
            before.document().data().sampling.samples().len()
        );
    }
    #[test]
    fn actual_v1_last_alias_and_sorted_source_identity_match_the_import_report() {
        use std::io::Write;
        fn actual(rows: &[(&str, Vec<u8>)], text: &str) -> synth_sampler::SampleLibrary {
            let dir = tempfile::tempdir().unwrap();
            let path = dir.path().join("aliases.ptz.zip");
            let mut zip = zip::ZipWriter::new(std::fs::File::create(&path).unwrap());
            let options = zip::write::SimpleFileOptions::default();
            let project = pertylizer::project::ProjectFile::new(
                Vec::new(),
                0,
                None,
                synth_sequencer::Song::new("Aliases"),
                Default::default(),
            );
            zip.start_file("project.json", options).unwrap();
            zip.write_all(serde_json::to_string(&project).unwrap().as_bytes())
                .unwrap();
            zip.start_file("metadata.json", options).unwrap();
            zip.write_all(text.as_bytes()).unwrap();
            for (name, bytes) in rows {
                zip.start_file(*name, options).unwrap();
                zip.write_all(bytes).unwrap();
            }
            let _file = zip.finish().unwrap();
            let mut library = synth_sampler::SampleLibrary::new();
            let _loaded = pertylizer::bundle::load_bundle(&path, &mut library).unwrap();
            library
        }
        let (owner, _) = destination(None);
        let mut last = entry(1, 48000, 1);
        last["name"] = json!("Last manifest value");
        last["root_note"] = json!(69);
        let text = manifest(vec![entry(1, 48000, 1), last]);
        let rows = vec![
            ("samples/0001.wav", wave(16, false, 48000, 1)),
            ("samples/+1.wav", wave(32, true, 48000, 1)),
        ];
        let mut source_ids = None;
        for rows in [rows.clone(), rows.into_iter().rev().collect()] {
            let legacy = actual(&rows, &text);
            let old = legacy.get(synth_core::SampleId::new(1)).unwrap();
            let waves = rows
                .iter()
                .map(|(key, bytes)| capture(key, bytes))
                .collect();
            let plan = owner
                .plan_legacy_library_graph(source(&owner, &[1]).0, parsed(&text), waves, limits())
                .unwrap();
            let b = plan
                .bindings()
                .iter()
                .find(|b| b.source.as_u64() == 1)
                .unwrap();
            let sample = plan
                .sampling()
                .samples()
                .iter()
                .find(|s| Some(s.id()) == b.sample)
                .unwrap();
            assert_eq!(sample.name(), old.meta.name);
            assert_eq!(
                sample.defaults().root_key().map(|n| n.as_u8()),
                old.meta.root_note.map(|n| n.as_u8())
            );
            assert_eq!(sample.pcm(), capture(rows[1].0, &rows[1].1).pcm().id());
            assert_eq!(
                old.data.iter().map(|s| s.to_bits()).collect::<Vec<_>>(),
                bits(capture(rows[1].0, &rows[1].1).pcm())
            );
            assert!(!plan.report().entries()[0].selected());
            assert!(plan.report().entries()[1].selected());
            let ids = (b.sample, b.map);
            if let Some(previous) = source_ids {
                assert_eq!(previous, ids);
            } else {
                source_ids = Some(ids);
            }
        }
    }
    #[test]
    fn final_layout_allocation_exhaustion_drops_already_staged_library_and_graph() {
        // Three unique samples use ten ordinals, two modules use two more.
        // No cables: topology fits exactly, then the fresh layout cannot allocate.
        let (owner, scaffold) = destination(Some(u64::MAX - 12));
        let before = owner.snapshot();
        let (plan, raw) = plan(&owner, &[1]);
        let ctx = contexts(plan.module_plan());
        assert_eq!(
            plan.module_plan()
                .candidate_allocation()
                .high_water()
                .as_u64(),
            u64::MAX
        );
        assert!(matches!(
            plan.prepare(
                &owner,
                &connections(&plan, "[]"),
                &ctx,
                &loaded(&raw, &ctx),
                scaffold
            ),
            Err(LegacyLibraryGraphError::Allocation(_))
        ));
        unchanged(&owner, &before);
    }
    #[test]
    fn foreign_layout_scope_fails_full_candidate_validation_before_any_publication() {
        fn replace(
            value: &mut serde_json::Value,
            old: &serde_json::Value,
            new: &serde_json::Value,
        ) -> usize {
            if value == old {
                *value = new.clone();
                return 1;
            }
            match value {
                serde_json::Value::Object(fields) => {
                    fields.values_mut().map(|v| replace(v, old, new)).sum()
                }
                serde_json::Value::Array(values) => {
                    values.iter_mut().map(|v| replace(v, old, new)).sum()
                }
                _ => 0,
            }
        }
        let (owner, scaffold) = destination(None);
        let before = owner.snapshot();
        let (plan, raw) = plan(&owner, &[1]);
        let ctx = contexts(plan.module_plan());
        let mut value = serde_json::to_value(scaffold).unwrap();
        let old = serde_json::to_value(plan.module_plan().graph()).unwrap();
        let foreign = serde_json::to_value(
            synth_project_v2::identity::GraphId::try_from(9000000_u64).unwrap(),
        )
        .unwrap();
        assert_eq!(replace(&mut value, &old, &foreign), 1);
        let scaffold = serde_json::from_value(value).unwrap();
        assert!(matches!(
            plan.prepare(
                &owner,
                &connections(&plan, "[]"),
                &ctx,
                &loaded(&raw, &ctx),
                scaffold
            ),
            Err(LegacyLibraryGraphError::LayoutScope { .. })
        ));
        unchanged(&owner, &before);
    }
    #[test]
    fn empty_source_refuses_a_layout_on_another_existing_empty_graph() {
        use synth_project_v2::{authoring::AllocationAuthority, graph::GraphDefinition};
        let (mut owner, scaffold) = destination(None);
        let before = owner.snapshot();
        let authority = AllocationAuthority::open(before.document().data().allocation.clone());
        let mut batch = authority.begin();
        let graph = batch.allocate().unwrap();
        let mut candidate = before.document().candidate();
        candidate.returns.push(
            serde_json::from_value(json!({
                "id":batch.allocate::<synth_project_v2::identity::BusId>().unwrap(),
                "metadata":{"name":"Other existing graph","description":"","color":[1,2,3,255]},
                "mix":{"volume":1.0,"pan":0.0,"mute":false},
                "effects":GraphDefinition{id:graph,nodes:Vec::new(),edges:Vec::new(),output:None},
                "effect_order":[],"sends":[]
            }))
            .unwrap(),
        );
        candidate.allocation = batch.candidate_snapshot(&authority).unwrap();
        let changed = owner
            .prepare(
                before.revision().expected(),
                candidate,
                before.assets().clone(),
            )
            .unwrap();
        let _published = owner.commit(changed).unwrap();
        let before = owner.snapshot();
        let raw = SavedNativeModules::parse(graph, "[]", module_limits()).unwrap();
        let plan = owner
            .plan_legacy_library_graph(raw, LegacyBundleMetadata::absent(), Vec::new(), limits())
            .unwrap();
        assert!(matches!(
            plan.prepare(
                &owner,
                &connections(&plan, "[]"),
                &[],
                &[],
                scaffold.clone()
            ),
            Err(LegacyLibraryGraphError::LayoutScope { .. })
        ));
        unchanged(&owner, &before);
        let raw = SavedNativeModules::parse(
            before.document().data().master.effects.id,
            "[]",
            module_limits(),
        )
        .unwrap();
        let valid = owner
            .plan_legacy_library_graph(raw, LegacyBundleMetadata::absent(), Vec::new(), limits())
            .unwrap();
        let _prepared = valid
            .prepare(&owner, &connections(&valid, "[]"), &[], &[], scaffold)
            .unwrap();
        unchanged(&owner, &before);
    }
}

mod library_graph_set {
    use super::legacy_module_identities::contexts;
    use super::legacy_sample_asset_capture::{capture, wave};
    use super::whole_modules::{context, declaration, module_limits};
    use super::*;
    use synth_project_v2::{
        authoring::{
            AllocationAuthority,
            revision::{DocumentRevisionOwner, SnapshotEffect},
        },
        document::ProjectDocument,
        editor::GraphLayout,
        graph::DspGraphRole,
        identity::{BusId, GraphId},
        json::{CanonicalJsonBytes, CanonicalJsonDepth, CanonicalJsonLimits},
    };
    use synth_v1_import::authoring::{
        copy::legacy_modules::{
            connections::*,
            effects::LegacyEffectOrderCount,
            library::{batch::*, *},
        },
        legacy_sample_assets::*,
        saved_modules::{SavedModuleSourceKey, SavedNativeModuleEffective, SavedNativeModules},
        saved_parameters::global_effects::prepare_reported_global_effect_parameters,
    };
    fn limits() -> LegacyGraphSetLimits {
        LegacyGraphSetLimits {
            graphs: LegacyGraphCount::new(8),
            order: LegacyEffectOrderCount::new(16),
        }
    }
    fn library_limits() -> LegacyLibraryLimits {
        LegacyLibraryLimits {
            entries: LegacyLibraryEntries::new(1),
            bytes: LegacyLibraryBytes::new(10000),
        }
    }
    fn owner() -> DocumentRevisionOwner {
        let (mut owner, _) = super::legacy_effect_settings::owner(219);
        let before = owner.snapshot();
        let mut data = before.document().candidate();
        let authority = AllocationAuthority::open(data.allocation.clone());
        let mut batch = authority.begin();
        data.returns.push(serde_json::from_value(json!({"id":batch.allocate::<BusId>().unwrap(),"metadata":{"name":"Return","description":"","color":[1,2,3,255]},"mix":{"volume":1.0,"pan":0.0,"mute":false},"effects":{"id":batch.allocate::<GraphId>().unwrap(),"nodes":[],"edges":[],"output":null},"effect_order":[],"sends":[]})).unwrap());
        data.allocation = batch.candidate_snapshot(&authority).unwrap();
        let prepared = owner
            .prepare(before.revision().expected(), data, before.assets().clone())
            .unwrap();
        let _published = owner.commit(prepared).unwrap();
        owner
    }
    pub(super) fn layout(graph: GraphId) -> GraphLayout {
        fn rebind(v: &mut serde_json::Value, old: &serde_json::Value, new: &serde_json::Value) {
            if v == old {
                *v = new.clone();
                return;
            }
            match v {
                serde_json::Value::Object(m) => {
                    for v in m.values_mut() {
                        rebind(v, old, new);
                    }
                }
                serde_json::Value::Array(a) => {
                    for v in a {
                        rebind(v, old, new);
                    }
                }
                _ => {}
            }
        }
        let (mut data, _) = super::legacy_sampler_fixture::fixture();
        let mut layout = data.editor.layouts.pop().unwrap();
        layout.nodes.clear();
        layout.groups.clear();
        let mut value = serde_json::to_value(layout).unwrap();
        rebind(&mut value, &json!(data.master.effects.id), &json!(graph));
        serde_json::from_value(value).unwrap()
    }
    fn slots(
        data: &synth_project_v2::document::ProjectCandidate,
    ) -> Vec<(
        &synth_project_v2::graph::GraphDefinition,
        DspGraphRole,
        Option<&[NodeId]>,
    )> {
        let mut slots = Vec::new();
        for instrument in &data.instruments {
            slots.push((&instrument.patch.graph, DspGraphRole::Patch, None));
            slots.push((
                &instrument.channel.inserts,
                DspGraphRole::Channel,
                Some(instrument.channel.insert_order.as_slice()),
            ));
        }
        slots.push((
            &data.master.effects,
            DspGraphRole::Master,
            Some(data.master.effect_order.as_slice()),
        ));
        for bus in &data.returns {
            slots.push((
                &bus.effects,
                DspGraphRole::Return,
                Some(bus.effect_order.as_slice()),
            ));
        }
        slots
    }
    fn raw(owner: &DocumentRevisionOwner) -> Vec<(GraphId, DspGraphRole, String)> {
        let captured = owner.snapshot();
        slots(captured.document().data())
            .into_iter()
            .map(|(graph, role, _)| {
                let rows = match role {
                    DspGraphRole::Patch => vec![
                        declaration(
                            &context(
                                ModuleType::Sampler,
                                &format!("{}-1", ModuleType::Sampler.prefix()),
                                1,
                            ),
                            r#"{"sample_select":{"sample_id":1}}"#,
                        ),
                        declaration(&context(ModuleType::Amplifier, "amp-1", 1), "{}"),
                    ],
                    DspGraphRole::Channel => vec![
                        declaration(
                            &context(ModuleType::Delay, "dly-2", 1),
                            r#"{"TIME_RIGHT":0.375}"#,
                        ),
                        declaration(&context(ModuleType::Reverb, "rev-1", 1), "{}"),
                    ],
                    DspGraphRole::Master => vec![declaration(
                        &context(ModuleType::Delay, "dly-1", 1),
                        r#"{"TIME_RIGHT":0.875,"time_right":0.375}"#,
                    )],
                    DspGraphRole::Return => {
                        vec![declaration(&context(ModuleType::Chorus, "chr-1", 1), "{}")]
                    }
                };
                (graph.id, role, serde_json::to_string(&rows).unwrap())
            })
            .collect()
    }
    fn plan(
        owner: &DocumentRevisionOwner,
        reverse: bool,
    ) -> (
        LegacyLibraryGraphSetPlan,
        Vec<(GraphId, DspGraphRole, String)>,
    ) {
        let mut rows = raw(owner);
        if reverse {
            rows.reverse();
        }
        let sources = rows
            .iter()
            .map(|(g, _, text)| SavedNativeModules::parse(*g, text, module_limits()).unwrap())
            .collect();
        (
            owner
                .plan_legacy_library_graph_set(
                    sources,
                    LegacyBundleMetadata::absent(),
                    vec![capture("samples/1.wav", &wave(32, true, 48000, 1))],
                    library_limits(),
                    limits(),
                )
                .unwrap(),
            rows,
        )
    }
    fn inputs(
        plan: &LegacyLibraryGraphSetPlan,
        raw: &[(GraphId, DspGraphRole, String)],
    ) -> Vec<LegacyGraphInput> {
        plan.graphs()
            .map(|p| {
                let (_, role, text) = raw.iter().find(|(g, _, _)| *g == p.graph()).unwrap();
                let contexts = contexts(p);
                let old: Vec<ModuleState> = serde_json::from_str(text).unwrap();
                let effective = contexts
                    .iter()
                    .map(|c| {
                        let mut host = Host::new(c.kind).0;
                        let source = old.iter().find(|m| m.id == c.source.as_str()).unwrap();
                        if matches!(role, DspGraphRole::Master | DspGraphRole::Return) {
                            for (key, value) in &source.parameters {
                                if let Some(d) =
                                    c.descriptor.parameters.iter().find(|d| d.type_id == *key)
                                {
                                    host.set(value.to_param(d));
                                }
                            }
                        } else {
                            host.load(source, &c.descriptor, LegacyParameterLookup::Patch);
                        }
                        SavedNativeModuleEffective {
                            node: c.node,
                            parameters: host.snapshot(c.kind),
                        }
                    })
                    .collect();
                let topology = if *role == DspGraphRole::Patch {
                    let text = format!(
                        "[{{\"from\":[\"{}-1\",\"out\"],\"to\":[\"amp-1\",\"in\"]}}]",
                        ModuleType::Sampler.prefix()
                    );
                    LegacyGraphTopologyInput::Voice(
                        SavedLegacyConnections::parse(
                            p.graph(),
                            &text,
                            LegacyConnectionLimits {
                                bytes: LegacyConnectionBytes::new(4096),
                                connections: LegacyConnectionCount::new(4),
                            },
                        )
                        .unwrap(),
                    )
                } else {
                    LegacyGraphTopologyInput::Effects(if *role == DspGraphRole::Channel {
                        vec![
                            SavedModuleSourceKey::try_from("dly-02".to_owned()).unwrap(),
                            SavedModuleSourceKey::try_from("dly-2".to_owned()).unwrap(),
                        ]
                    } else {
                        Vec::new()
                    })
                };
                LegacyGraphInput {
                    graph: p.graph(),
                    contexts,
                    effective,
                    layout: layout(p.graph()),
                    topology,
                }
            })
            .collect()
    }
    #[test]
    fn all_four_roles_one_library_one_revision_retained_ledgers_reload_and_copy() {
        let mut owner = owner();
        let before = owner.snapshot();
        let (plan, rows) = plan(&owner, false);
        let prepared = plan.prepare(&owner, inputs(&plan, &rows)).unwrap();
        assert_eq!(owner.snapshot().document().data(), before.document().data());
        assert_eq!(owner.snapshot().revision(), before.revision());
        assert_eq!(prepared.graphs().len(), 4);
        let master = prepared
            .graphs()
            .iter()
            .find(|r| r.role() == DspGraphRole::Master)
            .unwrap();
        let m = &master.modules().modules()[0];
        assert_eq!(m.ignored_global_parameters()[0].key(), "TIME_RIGHT");
        assert_eq!(m.ignored_global_parameters()[0].raw(), "0.875");
        let NodeDefinition::Delay(d) = m.definition() else {
            panic!("delay")
        };
        assert_eq!(d.time_right.as_seconds().as_f32(), 0.375);
        let channel = prepared
            .graphs()
            .iter()
            .find(|r| r.role() == DspGraphRole::Channel)
            .unwrap();
        let LegacyGraphTopologyReport::Effects(order) = channel.topology() else {
            panic!("order")
        };
        assert_eq!(order.rows().len(), 2);
        assert_eq!(order.appended_unlisted().len(), 1);
        assert_eq!(order.order().len(), 2);
        assert!(
            channel
                .modules()
                .modules()
                .iter()
                .all(|m| m.ignored_global_parameters().is_empty())
        );
        let snapshot = prepared.snapshot().candidate();
        assert_eq!(snapshot.data().sampling.samples().len(), 1);
        assert_eq!(snapshot.data().sampling.maps().len(), 2);
        for (graph, _, order) in slots(snapshot.data()) {
            assert!(!graph.nodes.is_empty());
            if let Some(order) = order {
                assert_eq!(order.len(), graph.nodes.len());
                assert!(graph.edges.is_empty());
                assert!(graph.output.is_none());
            }
        }
        let published = owner.commit(prepared.into_parts().0).unwrap();
        assert_eq!(published.effect(), SnapshotEffect::Published);
        assert_eq!(
            published.snapshot().revision().ordinal().as_u64(),
            before.revision().ordinal().as_u64() + 1
        );
        let current = published.snapshot();
        let text = serde_json::to_string(current.document()).unwrap();
        let restored = ProjectDocument::decode_json(
            &text,
            current.assets(),
            CanonicalJsonLimits {
                bytes: CanonicalJsonBytes::new(text.len()),
                depth: CanonicalJsonDepth::MAX,
            },
        )
        .unwrap();
        assert_eq!(restored.data(), current.document().data());
        let id = current.document().data().instruments[0].id;
        let copy = owner.plan_instrument_copy(current.clone(), id).unwrap();
        let duplicated = copy
            .copy_instrument(id, &copy.model_bindings().unwrap())
            .unwrap();
        assert_ne!(duplicated.instrument().id, id);
    }
    #[test]
    fn source_and_request_reordering_preserve_fresh_global_identities_and_document() {
        let owner = owner();
        let (a, ar) = plan(&owner, false);
        let (b, br) = plan(&owner, true);
        assert_eq!(a.candidate_allocation(), b.candidate_allocation());
        let first = a.prepare(&owner, inputs(&a, &ar)).unwrap();
        let mut second = inputs(&b, &br);
        second.reverse();
        let second = b.prepare(&owner, second).unwrap();
        assert_eq!(
            first.snapshot().candidate().data(),
            second.snapshot().candidate().data()
        );
    }
    #[test]
    fn late_failures_and_incomplete_requests_keep_original_root_and_allocation() {
        let mut owner = owner();
        let before = owner.snapshot();
        let (plan, rows) = plan(&owner, false);
        let mut bad = inputs(&plan, &rows);
        bad.last_mut().unwrap().effective.clear();
        assert!(plan.prepare(&owner, bad).is_err());
        let mut bad = inputs(&plan, &rows);
        bad.pop();
        assert!(plan.prepare(&owner, bad).is_err());
        let mut bad = inputs(&plan, &rows);
        let duplicate = inputs(&plan, &rows).remove(0);
        bad.push(duplicate);
        assert!(plan.prepare(&owner, bad).is_err());
        let mut bad = inputs(&plan, &rows);
        bad.last_mut().unwrap().topology = LegacyGraphTopologyInput::Effects(vec![
            SavedModuleSourceKey::try_from("dly-99".to_owned()).unwrap(),
        ]);
        assert!(plan.prepare(&owner, bad).is_err());
        let mut bad = inputs(&plan, &rows);
        let voice = bad
            .iter_mut()
            .find(|i| matches!(i.topology, LegacyGraphTopologyInput::Voice(_)))
            .unwrap();
        voice.topology = LegacyGraphTopologyInput::Voice(
            SavedLegacyConnections::parse(
                voice.graph,
                r#"[{"from":["amp-99","out"],"to":["amp-1","in"]}]"#,
                LegacyConnectionLimits {
                    bytes: LegacyConnectionBytes::new(4096),
                    connections: LegacyConnectionCount::new(1),
                },
            )
            .unwrap(),
        );
        assert!(plan.prepare(&owner, bad).is_err());
        let foreign = self::owner();
        assert!(plan.prepare(&foreign, inputs(&plan, &rows)).is_err());
        let prepared = plan.prepare(&owner, inputs(&plan, &rows)).unwrap();
        assert_eq!(owner.snapshot().document().data(), before.document().data());
        let mut edit = before.document().candidate();
        edit.metadata.name = "Later edit".into();
        let p = owner
            .prepare(before.revision().expected(), edit, before.assets().clone())
            .unwrap();
        let _publication = owner.commit(p).unwrap();
        let now = owner.snapshot();
        assert!(owner.commit(prepared.into_parts().0).is_err());
        assert!(plan.prepare(&owner, inputs(&plan, &rows)).is_err());
        assert_eq!(owner.snapshot().document().data(), now.document().data());
    }
    #[test]
    fn zero_graphs_preserve_unreferenced_library_without_a_synthetic_graph() {
        let mut owner = owner();
        let before = owner.snapshot();
        let plan = owner
            .plan_legacy_library_graph_set(
                Vec::new(),
                LegacyBundleMetadata::absent(),
                vec![capture("samples/1.wav", &wave(16, false, 48000, 1))],
                library_limits(),
                LegacyGraphSetLimits {
                    graphs: LegacyGraphCount::new(0),
                    ..limits()
                },
            )
            .unwrap();
        let prepared = plan.prepare(&owner, Vec::new()).unwrap();
        assert!(prepared.graphs().is_empty());
        let _published = owner.commit(prepared.into_parts().0).unwrap();
        assert_eq!(
            owner.snapshot().document().data().master,
            before.document().data().master
        );
        assert_eq!(
            owner.snapshot().document().data().sampling.samples().len(),
            1
        );
    }
    #[test]
    fn reported_global_values_keep_exact_ignored_tokens_and_the_strict_api_still_refuses() {
        let text = r#"{"TIME_RIGHT":0.875,"time_right":0.375,"unused_bool":true,"unused_choice":"Ω","unused_ref":{"sample_id":18446744073709551615}}"#;
        let (mut host, descriptor) = Host::new(ModuleType::Delay);
        let constructor = host.snapshot(ModuleType::Delay);
        let saved = SavedNativeParameters::parse(super::owner(), text, super::limits()).unwrap();
        assert!(
            prepare_saved_native_parameters(
                super::owner(),
                ModuleType::Delay,
                &constructor,
                &descriptor,
                &saved,
                LegacyParameterLookup::GlobalEffect
            )
            .is_err()
        );
        let draft = prepare_reported_global_effect_parameters(
            super::owner(),
            ModuleType::Delay,
            &constructor,
            &descriptor,
            &saved,
        )
        .unwrap();
        assert_eq!(draft.ignored().len(), 4);
        assert!(
            draft
                .ignored()
                .iter()
                .any(|r| r.raw() == r#"{"sample_id":18446744073709551615}"#)
        );
        host.load(
            &source(ModuleType::Delay, r#"{"time_right":0.375}"#),
            &descriptor,
            LegacyParameterLookup::GlobalEffect,
        );
        admit(draft.native(), &host.snapshot(ModuleType::Delay));
        for raw in [
            "null",
            "[]",
            r#"{"sample_id":1,"extra":2}"#,
            r#"{"sample_id":1,"sample_id":2}"#,
            r#"{"sample_id":18446744073709551616}"#,
            "1e50",
        ] {
            let raw = format!("{{\"unknown\":{raw}}}");
            let input =
                SavedNativeParameters::parse(super::owner(), &raw, super::limits()).unwrap();
            assert!(
                prepare_reported_global_effect_parameters(
                    super::owner(),
                    ModuleType::Delay,
                    &constructor,
                    &descriptor,
                    &input
                )
                .is_err(),
                "{raw}"
            );
        }
    }
    #[test]
    fn graph_count_duplicates_wrong_roles_and_order_capacity_refuse_without_mutation() {
        let owner = owner();
        let before = owner.snapshot();
        let rows = raw(&owner);
        let sources = || {
            rows.iter()
                .map(|(g, _, t)| SavedNativeModules::parse(*g, t, module_limits()).unwrap())
                .collect::<Vec<_>>()
        };
        assert!(
            owner
                .plan_legacy_library_graph_set(
                    sources(),
                    LegacyBundleMetadata::absent(),
                    Vec::new(),
                    library_limits(),
                    LegacyGraphSetLimits {
                        graphs: LegacyGraphCount::new(3),
                        ..limits()
                    }
                )
                .is_err()
        );
        let mut duplicate = sources();
        duplicate.push(SavedNativeModules::parse(rows[0].0, &rows[0].2, module_limits()).unwrap());
        assert!(
            owner
                .plan_legacy_library_graph_set(
                    duplicate,
                    LegacyBundleMetadata::absent(),
                    Vec::new(),
                    library_limits(),
                    limits()
                )
                .is_err()
        );
        let (plan, rows) = plan(&owner, false);
        let mut wrong = inputs(&plan, &rows);
        let patch = wrong
            .iter_mut()
            .find(|i| matches!(i.topology, LegacyGraphTopologyInput::Voice(_)))
            .unwrap();
        patch.topology = LegacyGraphTopologyInput::Effects(Vec::new());
        assert!(plan.prepare(&owner, wrong).is_err());
        let source = rows
            .iter()
            .map(|(g, _, t)| SavedNativeModules::parse(*g, t, module_limits()).unwrap())
            .collect();
        let limited = owner
            .plan_legacy_library_graph_set(
                source,
                LegacyBundleMetadata::absent(),
                vec![capture("samples/1.wav", &wave(32, true, 48000, 1))],
                library_limits(),
                LegacyGraphSetLimits {
                    order: LegacyEffectOrderCount::new(1),
                    ..limits()
                },
            )
            .unwrap();
        assert!(limited.prepare(&owner, inputs(&limited, &rows)).is_err());
        assert_eq!(owner.snapshot().document().data(), before.document().data());
        assert_eq!(owner.snapshot().revision(), before.revision());
    }
    #[test]
    fn multiple_voice_graphs_share_the_library_and_allocate_distinct_edges_and_layouts() {
        let mut owner = owner();
        let before = owner.snapshot();
        let id = before.document().data().instruments[0].id;
        let copy = owner.plan_instrument_copy(before.clone(), id).unwrap();
        let copied = copy
            .copy_instrument(id, &copy.model_bindings().unwrap())
            .unwrap();
        let (instrument, layouts) = copied.into_parts();
        let mut data = before.document().candidate();
        data.allocation = copy.candidate_allocation().clone();
        data.instruments.push(instrument);
        data.editor.layouts.extend(layouts);
        let p = owner
            .prepare(before.revision().expected(), data, before.assets().clone())
            .unwrap();
        let _published = owner.commit(p).unwrap();
        let (plan, rows) = plan(&owner, false);
        let prepared = plan.prepare(&owner, inputs(&plan, &rows)).unwrap();
        assert_eq!(
            prepared
                .graphs()
                .iter()
                .filter(|g| g.role() == DspGraphRole::Patch)
                .count(),
            2
        );
        let data = prepared.snapshot().candidate().data();
        assert_eq!(data.sampling.samples().len(), 1);
        let a = &data.instruments[0].patch.graph;
        let b = &data.instruments[1].patch.graph;
        assert_ne!(a.edges[0].id, b.edges[0].id);
        let selected = |g: &synth_project_v2::graph::GraphDefinition| {
            g.nodes
                .iter()
                .find_map(|n| {
                    if let NodeDefinition::Sampler(s) = &n.definition {
                        Some(s.map)
                    } else {
                        None
                    }
                })
                .unwrap()
        };
        assert_eq!(selected(a), selected(b));
        assert_eq!(data.editor.layouts.len(), 6);
    }
    #[test]
    fn actual_v1_project_global_loader_ignores_alias_that_the_new_path_reports() {
        use pertylizer::{
            SynthEngine,
            project::{GlobalProjectState, ProjectFile},
            session::SynthSession,
        };
        use std::sync::Arc;
        use synth_core::{
            AudioCallbackContext, AudioProcessor, BufferSize, ChannelCount, StreamInfo,
            audio::DeviceSampleRate,
        };
        let (mut engine, handle) = SynthEngine::new();
        engine.on_stream_start(&StreamInfo {
            sample_rate: DeviceSampleRate::CD_QUALITY,
            buffer_size: BufferSize::new(32),
            channels: ChannelCount::Stereo,
            output_latency: std::time::Duration::ZERO,
            input_latency: None,
        });
        let session = SynthSession::new(handle.command_sender(), Arc::clone(&handle.state));
        let (constructor, _) =
            prepare(ModuleType::Delay, "{}", LegacyParameterLookup::GlobalEffect).unwrap();
        let NodeDefinition::Delay(constructor) = constructor.definition() else {
            panic!("delay constructor")
        };
        let constructor_right = constructor.time_right.as_seconds().as_f32();
        assert_ne!(constructor_right, 0.875);
        let text = r#"{"TIME_RIGHT":0.875,"mix":0.375}"#;
        let global = GlobalProjectState {
            master_effects: vec![source(ModuleType::Delay, text)],
            ..Default::default()
        };
        let mut project = ProjectFile::new(
            Vec::new(),
            0,
            None,
            synth_sequencer::Song::new("Global source"),
            global,
        );
        let song = Arc::new(synth_sequencer::SharedSong::new(
            synth_sequencer::Song::new("Before"),
        ));
        let library = Arc::new(std::sync::RwLock::new(
            synth_sampler::SampleLibrary::default(),
        ));
        let report =
            pertylizer::project_apply::apply_project(&project, &session, &song, &library).unwrap();
        assert!(report.diagnostics.is_empty());
        let callback = AudioCallbackContext {
            sample_rate: DeviceSampleRate::CD_QUALITY,
            frames: 32,
            channels: 2,
            stream_time: 0.0,
            sample_position: 0,
            output_latency: synth_core::Seconds::ZERO,
        };
        let mut output = [0.0; 64];
        for _ in 0..4 {
            engine.process(&mut output, &callback);
        }
        assert!(session.wait_for_pending_commands(0));
        assert_eq!(session.dropped_commands(), 0);
        let saved = pertylizer::project_apply::build_project_from_engine(
            &session,
            &song,
            &library,
            Default::default(),
        );
        let actual = &saved.global.master_effects[0].parameters["time_right"];
        assert_eq!(actual, &ParamValue::Float(constructor_right));
        assert_eq!(
            saved.global.master_effects[0].parameters["mix"],
            ParamValue::Float(0.375)
        );
        assert!(
            !saved.global.master_effects[0]
                .parameters
                .contains_key("TIME_RIGHT")
        );
        let (mut host, desc) = Host::new(ModuleType::Delay);
        let ctor = host.snapshot(ModuleType::Delay);
        let raw = SavedNativeParameters::parse(super::owner(), text, super::limits()).unwrap();
        let draft = prepare_reported_global_effect_parameters(
            super::owner(),
            ModuleType::Delay,
            &ctor,
            &desc,
            &raw,
        )
        .unwrap();
        assert_eq!(draft.ignored()[0].key(), "TIME_RIGHT");
        let NodeDefinition::Delay(d) = draft.native().definition() else {
            panic!("delay")
        };
        assert_eq!(d.time_right.as_seconds().as_f32(), constructor_right);
        let _previous = project.global.master_effects[0]
            .parameters
            .insert("time_right".to_owned(), ParamValue::Float(0.875));
        let report =
            pertylizer::project_apply::apply_project(&project, &session, &song, &library).unwrap();
        assert!(report.diagnostics.is_empty());
        for _ in 0..4 {
            engine.process(&mut output, &callback);
        }
        assert!(session.wait_for_pending_commands(0));
        assert_eq!(session.dropped_commands(), 0);
        let applied = pertylizer::project_apply::build_project_from_engine(
            &session,
            &song,
            &library,
            Default::default(),
        );
        assert_eq!(
            applied.global.master_effects[0].parameters["time_right"],
            ParamValue::Float(0.875)
        );
    }
    #[test]
    fn empty_sources_still_check_every_layout_and_extra_requests_refuse() {
        let owner = owner();
        let before = owner.snapshot();
        let rows = raw(&owner);
        let sources = rows
            .iter()
            .map(|(g, _, _)| SavedNativeModules::parse(*g, "[]", module_limits()).unwrap())
            .collect();
        let plan = owner
            .plan_legacy_library_graph_set(
                sources,
                LegacyBundleMetadata::absent(),
                Vec::new(),
                library_limits(),
                limits(),
            )
            .unwrap();
        let inputs = || {
            plan.graphs()
                .map(|p| {
                    let role = rows.iter().find(|(g, _, _)| *g == p.graph()).unwrap().1;
                    LegacyGraphInput {
                        graph: p.graph(),
                        contexts: Vec::new(),
                        effective: Vec::new(),
                        layout: layout(p.graph()),
                        topology: if role == DspGraphRole::Patch {
                            LegacyGraphTopologyInput::Voice(
                                SavedLegacyConnections::parse(
                                    p.graph(),
                                    "[]",
                                    LegacyConnectionLimits {
                                        bytes: LegacyConnectionBytes::new(2),
                                        connections: LegacyConnectionCount::new(0),
                                    },
                                )
                                .unwrap(),
                            )
                        } else {
                            LegacyGraphTopologyInput::Effects(Vec::new())
                        },
                    }
                })
                .collect::<Vec<_>>()
        };
        let _valid = plan.prepare(&owner, inputs()).unwrap();
        let mut bad = inputs();
        bad[1].layout = bad[0].layout.clone();
        assert!(plan.prepare(&owner, bad).is_err());
        let mut extra = inputs();
        extra[0].graph = GraphId::try_from(999999_u64).unwrap();
        assert!(plan.prepare(&owner, extra).is_err());
        assert_eq!(owner.snapshot().document().data(), before.document().data());
        assert_eq!(owner.snapshot().revision(), before.revision());
    }
    #[test]
    fn library_node_edge_and_last_layout_exhaustion_never_consume_live_floor() {
        fn exhausted(error: LegacyGraphSetError) -> bool {
            use synth_project_v2::identity::AllocationError::Exhausted;
            use synth_v1_import::authoring::copy::legacy_modules::{
                LegacyModuleIdentityError, bound::LegacyBoundModuleError,
            };
            matches!(
                error,
                LegacyGraphSetError::Library(
                    LegacyLibraryGraphError::Allocation(Exhausted)
                        | LegacyLibraryGraphError::Identity(LegacyModuleIdentityError::Allocation(
                            Exhausted
                        ))
                        | LegacyLibraryGraphError::Modules(LegacyBoundModuleError::Connections(
                            LegacyConnectionError::Allocation(Exhausted)
                        ))
                )
            )
        }
        for remaining in [0_u64, 4, 10, 11, 14] {
            let mut owner = owner();
            let before = owner.snapshot();
            let mut data = before.document().candidate();
            let mut allocation = serde_json::to_value(&data.allocation).unwrap();
            allocation["high_water"] = json!((u64::MAX - remaining).to_string());
            data.allocation = serde_json::from_value(allocation).unwrap();
            let p = owner
                .prepare(before.revision().expected(), data, before.assets().clone())
                .unwrap();
            let _published = owner.commit(p).unwrap();
            let before = owner.snapshot();
            let rows = raw(&owner);
            let sources = rows
                .iter()
                .map(|(g, _, t)| SavedNativeModules::parse(*g, t, module_limits()).unwrap())
                .collect();
            let plan = owner.plan_legacy_library_graph_set(
                sources,
                LegacyBundleMetadata::absent(),
                vec![capture("samples/1.wav", &wave(32, true, 48000, 1))],
                library_limits(),
                limits(),
            );
            if remaining <= 4 {
                assert!(exhausted(plan.unwrap_err()));
            } else {
                let plan = plan.unwrap();
                assert!(
                    exhausted(plan.prepare(&owner, inputs(&plan, &rows)).unwrap_err()),
                    "remaining={remaining}"
                );
            }
            assert_eq!(owner.snapshot().document().data(), before.document().data());
            assert_eq!(owner.snapshot().revision(), before.revision());
        }
    }
}

mod imported_instrument_shells {
    use super::legacy_module_identities::contexts;
    use super::legacy_sample_asset_capture::{capture, wave};
    use super::whole_modules::{context, declaration, loaded, module_limits};
    use super::*;
    use synth_project_v2::{
        authoring::revision::{
            DocumentRevisionOwner, OpenInstanceCount, OpenInstanceRegistry, SnapshotEffect,
        },
        document::{MidiChannelSelection, ProjectDocument},
        json::{CanonicalJsonBytes, CanonicalJsonDepth, CanonicalJsonLimits},
    };
    use synth_v1_import::authoring::{
        copy::legacy_modules::{
            connections::{LegacyConnectionBytes, LegacyConnectionCount, LegacyConnectionLimits},
            effects::{EmbeddedSettingsBytes, EmbeddedSettingsLimits, LegacyEffectOrderCount},
            library::{batch::*, instruments::*, *},
        },
        legacy_sample_assets::LegacyBundleMetadata,
        saved_metadata::{SavedMetadataBytes, SavedMetadataLimits, SavedMetadataTagCount},
    };
    fn owner() -> DocumentRevisionOwner {
        let (data, assets) = canonical_fixture::fixture();
        OpenInstanceRegistry::new(OpenInstanceCount::new(1))
            .open_with(data, assets, |b| {
                b.fill(231);
                Ok(())
            })
            .unwrap()
    }
    fn source_limits() -> LegacyInstrumentSourceLimits {
        LegacyInstrumentSourceLimits {
            bytes: LegacyInstrumentBytes::new(2_000_000),
            entries: LegacyInstrumentCount::new(1024),
        }
    }
    fn limits() -> LegacyInstrumentImportLimits {
        LegacyInstrumentImportLimits {
            metadata: SavedMetadataLimits {
                bytes: SavedMetadataBytes::new(65536),
                tags: SavedMetadataTagCount::new(64),
            },
            settings: EmbeddedSettingsLimits {
                bytes: EmbeddedSettingsBytes::new(65536),
                order: LegacyEffectOrderCount::new(64),
            },
            modules: module_limits(),
            connections: LegacyConnectionLimits {
                bytes: LegacyConnectionBytes::new(65536),
                connections: LegacyConnectionCount::new(64),
            },
            library: LegacyLibraryLimits {
                entries: LegacyLibraryEntries::new(8),
                bytes: LegacyLibraryBytes::new(1_000_000),
            },
            graphs: LegacyGraphSetLimits {
                graphs: LegacyGraphCount::new(2048),
                order: LegacyEffectOrderCount::new(64),
            },
        }
    }
    fn instrument(id: u64, full: bool) -> serde_json::Value {
        let modules = if full {
            vec![
                declaration(
                    &context(
                        ModuleType::Sampler,
                        &format!("{}-1", ModuleType::Sampler.prefix()),
                        1,
                    ),
                    r#"{"sample_select":{"sample_id":1}}"#,
                ),
                declaration(&context(ModuleType::Amplifier, "amp-1", 1), "{}"),
                declaration(
                    &context(ModuleType::Delay, "dly-1", 1),
                    r#"{"time_right":0.375}"#,
                ),
            ]
        } else {
            Vec::new()
        };
        let connections = if full {
            json!([{"from":[format!("{}-1",ModuleType::Sampler.prefix()),"out"],"to":["amp-1","in"]}])
        } else {
            json!([])
        };
        json!({"id":id,"name":"Equal source names Ω","channel":0,"volume":0.75,"pan":-0.25,"muted":false,"solo":true,
            "patch":{"name":"Captured patch","modules":modules,"connections":connections}})
    }
    fn parse(rows: Vec<serde_json::Value>) -> SavedLegacyInstruments {
        SavedLegacyInstruments::parse(&json!(rows).to_string(), source_limits()).unwrap()
    }
    fn plan(
        owner: &DocumentRevisionOwner,
        rows: Vec<serde_json::Value>,
    ) -> LegacyInstrumentImportPlan {
        owner
            .plan_legacy_instrument_import(
                parse(rows),
                LegacyInstrumentFocus::Source(synth_core::InstrumentId::new(0)),
                LegacyBundleMetadata::absent(),
                vec![capture("samples/1.wav", &wave(32, true, 48000, 1))],
                limits(),
            )
            .unwrap()
    }
    fn inputs(plan: &LegacyInstrumentImportPlan) -> Vec<LegacyInstrumentGraphContext> {
        plan.graphs()
            .map(|p| {
                let c = contexts(p);
                let binding = plan
                    .bindings()
                    .find(|b| b.voice() == p.graph() || b.effects() == p.graph())
                    .unwrap();
                let raw = plan
                    .report()
                    .source()
                    .entries()
                    .iter()
                    .find(|e| e.source() == binding.source())
                    .unwrap()
                    .raw();
                let old: pertylizer::patch::InstrumentState = serde_json::from_str(raw).unwrap();
                let states: Vec<_> = old
                    .patch
                    .modules
                    .into_iter()
                    .filter(|s| c.iter().any(|c| c.source.as_str() == s.id))
                    .collect();
                LegacyInstrumentGraphContext {
                    graph: p.graph(),
                    effective: loaded(&serde_json::to_string(&states).unwrap(), &c),
                    contexts: c,
                    layout: super::library_graph_set::layout(p.graph()),
                }
            })
            .collect()
    }
    #[test]
    fn fresh_owned_shells_graphs_library_and_focus_publish_together_without_intermediate_owner() {
        let mut owner = owner();
        let before = owner.snapshot();
        assert!(before.document().data().instruments.is_empty());
        let mut first = instrument(0, true);
        first["category"] = json!(6);
        first["description"] = json!("Instrument intent");
        first["color"] = json!("#11223344");
        first["allocation_mode"] = json!("Mono");
        first["stealing_strategy"] = json!("SameNote");
        first["max_voices"] = json!(6);
        first["patch"]["tags"] = json!(["z", "a", "z"]);
        first["patch"]["settings"] =
            json!({"octave_offset":-2,"effect_chain_order":["dly-01","dly-1"],"master_volume":0.2});
        let plan = plan(&owner, vec![instrument(u64::MAX - 1, true), first]);
        assert_eq!(plan.bindings().next().unwrap().source().as_u64(), 0);
        for p in plan.graphs() {
            assert!(p.destination().document().data().instruments.is_empty());
            assert!(owner.is_current(p.destination()));
        }
        let prepared = plan.prepare(&owner, inputs(&plan)).unwrap();
        assert_eq!(owner.snapshot().document().data(), before.document().data());
        assert_eq!(owner.snapshot().revision(), before.revision());
        let data = prepared.snapshot().candidate().data();
        assert_eq!(data.instruments.len(), 2);
        assert_eq!(data.editor.layouts.len(), 4);
        assert_eq!(
            data.editor.focused_instrument,
            Some(plan.bindings().next().unwrap().instance())
        );
        let i = &data.instruments[0];
        assert_eq!(i.name, "Equal source names Ω");
        assert_eq!(i.description, "Instrument intent");
        assert_eq!(i.performance.max_voices.as_u32(), 6);
        assert_eq!(i.performance.preview_octave.as_i32(), -2);
        assert!(!i.channel.mix.mute);
        assert_eq!(i.patch.metadata.tags, ["z", "a", "z"]);
        assert_eq!(i.channel.mix.volume.as_normalized().as_f32(), 0.75);
        assert_eq!(i.channel.mix.pan.as_f32(), -0.25);
        assert_eq!(i.trim.as_gain().as_f32(), 1.0);
        assert_eq!(i.patch.output_trim.as_gain().as_f32(), 1.0);
        let solo = prepared.report().instruments()[0]
            .fields()
            .iter()
            .find(|r| r.key() == "solo")
            .unwrap();
        assert_eq!(solo.raw(), Some("true"));
        assert_eq!(solo.removal_authority(), Some("ADR-0013"));
        assert_eq!(
            prepared.report().instruments()[0]
                .settings()
                .requested_order()
                .len(),
            2
        );
        let (snapshot, headers, library, graphs) = prepared.into_parts();
        assert_eq!(headers.source().entries().len(), 2);
        assert_eq!(library.samples().len(), 1);
        assert_eq!(graphs.len(), 4);
        let publication = owner.commit(snapshot).unwrap();
        assert_eq!(publication.effect(), SnapshotEffect::Published);
        assert_eq!(
            publication.snapshot().revision().ordinal().as_u64(),
            before.revision().ordinal().as_u64() + 1
        );
        let current = publication.snapshot();
        let text = serde_json::to_string(current.document()).unwrap();
        let restored = ProjectDocument::decode_json(
            &text,
            current.assets(),
            CanonicalJsonLimits {
                bytes: CanonicalJsonBytes::new(text.len()),
                depth: CanonicalJsonDepth::MAX,
            },
        )
        .unwrap();
        assert_eq!(restored.data(), current.document().data());
        let id = current.document().data().instruments[0].id;
        let copy = owner.plan_instrument_copy(current.clone(), id).unwrap();
        let copied = copy
            .copy_instrument(id, &copy.model_bindings().unwrap())
            .unwrap();
        assert_ne!(copied.instrument().id, id);
        assert_eq!(
            copied.instrument().performance,
            current.document().data().instruments[0].performance
        );
    }
    #[test]
    fn all_u8_header_projections_match_actual_v1_serde_and_category_meanings() {
        let owner = owner();
        let rows = (0_u8..=255)
            .map(|code| {
                let mut row = instrument(u64::from(code), false);
                row["channel"] = json!(code);
                row["category"] = json!(code);
                row["oversampling"] = json!(code);
                row["max_voices"] = json!(code);
                row["key_range"] = json!([code, 255 - code]);
                row["pan"] = json!(f32::from(code) / 64.0 - 1.0);
                row["unison_spread"] = json!(f32::from(code) / 64.0 - 1.0);
                row
            })
            .collect::<Vec<_>>();
        let source = parse(rows.clone());
        let old: Vec<pertylizer::patch::InstrumentState> =
            serde_json::from_value(json!(rows)).unwrap();
        let plan = owner
            .plan_legacy_instrument_import(
                source,
                LegacyInstrumentFocus::Unfocused,
                LegacyBundleMetadata::absent(),
                Vec::new(),
                limits(),
            )
            .unwrap();
        let prepared = plan.prepare(&owner, inputs(&plan)).unwrap();
        for (native, old) in prepared
            .snapshot()
            .candidate()
            .data()
            .instruments
            .iter()
            .zip(old)
        {
            match native.performance.midi_channel {
                MidiChannelSelection::Omni {} => assert_eq!(old.channel, 0),
                MidiChannelSelection::Channel(ch) => assert_eq!(ch.as_u8(), old.channel),
            }
            assert_eq!(
                native.performance.max_voices.as_u32(),
                u32::from(old.max_voices.as_u8())
            );
            assert_eq!(
                native.performance.unison_spread.as_normalized().as_f32(),
                old.unison_spread.as_f32()
            );
            assert_eq!(native.channel.mix.pan.as_f32(), old.pan.as_f32());
            let range = synth_engine::instrument::KeyRange::new(
                synth_core::MidiNote::new(old.key_range.0),
                synth_core::MidiNote::new(old.key_range.1),
            );
            assert_eq!(
                native.performance.key_range.low().as_u8(),
                range.low.as_u8()
            );
            assert_eq!(
                native.performance.key_range.high().as_u8(),
                range.high.as_u8()
            );
            let category = synth_engine::InstrumentCategory::from_u8(old.category)
                .name()
                .to_lowercase();
            assert_eq!(
                serde_json::to_value(native.category).unwrap(),
                json!(category)
            );
        }
    }
    #[test]
    fn every_u8_oversampling_projection_matches_actual_project_installation_and_save() {
        use pertylizer::{
            SynthEngine,
            project::{GlobalProjectState, ProjectFile},
            session::SynthSession,
        };
        use std::sync::Arc;
        use synth_core::{
            AudioCallbackContext, AudioProcessor, BufferSize, ChannelCount, StreamInfo,
            audio::DeviceSampleRate,
        };
        let (mut engine, handle) = SynthEngine::new();
        engine.on_stream_start(&StreamInfo {
            sample_rate: DeviceSampleRate::CD_QUALITY,
            buffer_size: BufferSize::new(32),
            channels: ChannelCount::Stereo,
            output_latency: std::time::Duration::ZERO,
            input_latency: None,
        });
        let session = SynthSession::new(handle.command_sender(), Arc::clone(&handle.state));
        let song = Arc::new(synth_sequencer::SharedSong::new(
            synth_sequencer::Song::new("Header controls"),
        ));
        let library = Arc::new(std::sync::RwLock::new(
            synth_sampler::SampleLibrary::default(),
        ));
        let callback = AudioCallbackContext {
            sample_rate: DeviceSampleRate::CD_QUALITY,
            frames: 32,
            channels: 2,
            stream_time: 0.0,
            sample_position: 0,
            output_latency: synth_core::Seconds::ZERO,
        };
        let mut output = [0.0; 64];
        let owner = owner();
        for code in 0_u8..=255 {
            let mut row = instrument(0, false);
            row["oversampling"] = json!(code);
            let old: pertylizer::patch::InstrumentState =
                serde_json::from_value(row.clone()).unwrap();
            let project = ProjectFile::new(
                vec![old],
                0,
                None,
                synth_sequencer::Song::new("Header controls"),
                GlobalProjectState::default(),
            );
            let report =
                pertylizer::project_apply::apply_project(&project, &session, &song, &library)
                    .unwrap();
            assert!(
                report.diagnostics.is_empty(),
                "code={code}: {:?}",
                report.diagnostics
            );
            for _ in 0..4 {
                engine.process(&mut output, &callback);
            }
            assert!(session.wait_for_pending_commands(0));
            assert_eq!(session.dropped_commands(), 0);
            let saved = pertylizer::project_apply::build_project_from_engine(
                &session,
                &song,
                &library,
                Default::default(),
            );
            assert_eq!(saved.instruments.len(), 1);
            let plan = plan(&owner, vec![row]);
            let native = plan.prepare(&owner, inputs(&plan)).unwrap();
            let projected = match native.snapshot().candidate().data().instruments[0]
                .performance
                .oversampling
            {
                synth_project_v2::document::Oversampling::One => 1,
                synth_project_v2::document::Oversampling::Two => 2,
                synth_project_v2::document::Oversampling::Four => 4,
            };
            assert_eq!(
                projected, saved.instruments[0].oversampling,
                "source code={code}"
            );
        }
    }
    #[test]
    fn source_order_and_every_allocation_failure_preserve_the_real_original_root() {
        let owner = owner();
        let a = plan(
            &owner,
            vec![instrument(0, true), instrument(u64::MAX - 1, true)],
        );
        let b = plan(
            &owner,
            vec![instrument(u64::MAX - 1, true), instrument(0, true)],
        );
        let pa = a.prepare(&owner, inputs(&a)).unwrap();
        let pb = b.prepare(&owner, inputs(&b)).unwrap();
        assert_eq!(
            pa.snapshot().candidate().data(),
            pb.snapshot().candidate().data()
        );
        // Find the exact identity demand from a successful complete preparation,
        // then leave each smaller budget. This includes the shell, library, node,
        // edge and last layout stages without assuming their numeric allocation order.
        let floor = |data: &synth_project_v2::document::ProjectCandidate| {
            serde_json::to_value(&data.allocation).unwrap()["high_water"]
                .as_str()
                .unwrap()
                .parse::<u64>()
                .unwrap()
        };
        let demand =
            floor(pa.snapshot().candidate().data()) - floor(owner.snapshot().document().data());
        for remaining in 0..=demand {
            let mut owner = self::owner();
            let before = owner.snapshot();
            let mut data = before.document().candidate();
            let mut allocation = serde_json::to_value(&data.allocation).unwrap();
            allocation["high_water"] = json!((u64::MAX - remaining).to_string());
            data.allocation = serde_json::from_value(allocation).unwrap();
            let edit = owner
                .prepare(before.revision().expected(), data, before.assets().clone())
                .unwrap();
            let _fixture = owner.commit(edit).unwrap();
            let before = owner.snapshot();
            let attempt = owner.plan_legacy_instrument_import(
                parse(vec![instrument(0, true), instrument(u64::MAX - 1, true)]),
                LegacyInstrumentFocus::Source(synth_core::InstrumentId::FIRST),
                LegacyBundleMetadata::absent(),
                vec![capture("samples/1.wav", &wave(32, true, 48000, 1))],
                limits(),
            );
            let outcome = attempt.and_then(|p| p.prepare(&owner, inputs(&p)));
            if remaining < demand {
                assert!(outcome.is_err(), "remaining={remaining}, demand={demand}");
            } else {
                assert!(outcome.is_ok(), "{outcome:?}");
            }
            assert_eq!(owner.snapshot().document().data(), before.document().data());
            assert_eq!(owner.snapshot().revision(), before.revision());
        }
    }
    #[test]
    fn closed_shapes_exact_limits_and_optional_presence_refuse_or_remain_reported() {
        let row = instrument(0, false);
        let text = json!([row.clone()]).to_string();
        let exact = LegacyInstrumentSourceLimits {
            bytes: LegacyInstrumentBytes::new(text.len()),
            entries: LegacyInstrumentCount::new(1),
        };
        assert!(SavedLegacyInstruments::parse(&text, exact).is_ok());
        assert!(
            SavedLegacyInstruments::parse(
                &text,
                LegacyInstrumentSourceLimits {
                    bytes: LegacyInstrumentBytes::new(text.len() - 1),
                    ..exact
                }
            )
            .is_err()
        );
        assert!(
            SavedLegacyInstruments::parse(
                &text,
                LegacyInstrumentSourceLimits {
                    entries: LegacyInstrumentCount::new(0),
                    ..exact
                }
            )
            .is_err()
        );
        for text in ["null", "{}", "[[0]]", r#"[{"id":0,"id":1}]"#] {
            assert!(SavedLegacyInstruments::parse(text, source_limits()).is_err());
        }
        for key in [
            "id", "name", "channel", "volume", "pan", "muted", "solo", "patch",
        ] {
            let mut bad = row.clone();
            bad.as_object_mut().unwrap().remove(key);
            assert!(
                SavedLegacyInstruments::parse(&json!([bad]).to_string(), source_limits()).is_err()
            );
        }
        let mut bad = row.clone();
        bad["unknown"] = json!(0);
        assert!(SavedLegacyInstruments::parse(&json!([bad]).to_string(), source_limits()).is_err());
        assert!(
            SavedLegacyInstruments::parse(&json!([row.clone(), row]).to_string(), source_limits())
                .is_err()
        );
        let owner = owner();
        let plan = plan(&owner, vec![instrument(0, false)]);
        let prepared = plan.prepare(&owner, inputs(&plan)).unwrap();
        let report = &prepared.report().instruments()[0];
        assert!(report.fields().iter().any(|r| r.key() == "max_voices"
            && r.raw().is_none()
            && r.disposition() == LegacyInstrumentFieldDisposition::Defaulted));
        assert!(
            report
                .fields()
                .iter()
                .any(|r| r.key() == "performance.tuning"
                    && r.disposition() == LegacyInstrumentFieldDisposition::NativeDefault)
        );
    }
    #[test]
    fn actual_v1_defaults_and_authored_performance_fields_have_complete_dispositions() {
        let owner = owner();
        for authored in [false, true] {
            let mut row = instrument(0, false);
            if authored {
                row["transpose"] = json!(-7.25);
                row["unison_detune"] = json!(23.5);
                row["unison_spread"] = json!(0.625);
                row["velocity_amp_sensitivity"] = json!(0.375);
                row["velocity_filter_sensitivity"] = json!(0.75);
                row["allocation_mode"] = json!("Unison");
                row["stealing_strategy"] = json!("Quietest");
                row["color"] = json!(null);
                row["sidechain_source_id"] = json!(null);
                row["patch"]["groups"] = json!([]);
            }
            let old: pertylizer::patch::InstrumentState =
                serde_json::from_value(row.clone()).unwrap();
            let plan = plan(&owner, vec![row]);
            let prepared = plan.prepare(&owner, inputs(&plan)).unwrap();
            let perf = &prepared.snapshot().candidate().data().instruments[0].performance;
            assert_eq!(
                perf.transpose.as_semitones().as_f32(),
                old.transpose.as_f32()
            );
            assert_eq!(
                perf.unison_detune.as_cents().as_f32(),
                old.unison_detune.as_f32()
            );
            assert_eq!(
                perf.unison_spread.as_normalized().as_f32(),
                old.unison_spread.as_f32()
            );
            assert_eq!(
                perf.velocity_amp_sensitivity.as_normalized().as_f32(),
                old.velocity_amp_sensitivity.as_f32()
            );
            assert_eq!(
                perf.velocity_filter_sensitivity.as_normalized().as_f32(),
                old.velocity_filter_sensitivity.as_f32()
            );
            assert_eq!(
                serde_json::to_value(perf.allocation_mode)
                    .unwrap()
                    .as_str()
                    .unwrap(),
                serde_json::to_value(old.allocation_mode)
                    .unwrap()
                    .as_str()
                    .unwrap()
                    .to_lowercase()
            );
            assert_eq!(
                serde_json::to_value(perf.stealing_strategy)
                    .unwrap()
                    .as_str()
                    .unwrap(),
                serde_json::to_value(old.stealing_strategy)
                    .unwrap()
                    .as_str()
                    .unwrap()
                    .to_lowercase()
            );
            let rows = prepared.report().instruments()[0].fields();
            for key in [
                "id",
                "name",
                "channel",
                "volume",
                "pan",
                "muted",
                "solo",
                "key_range",
                "transpose",
                "oversampling",
                "category",
                "description",
                "color",
                "allocation_mode",
                "stealing_strategy",
                "unison_detune",
                "unison_spread",
                "max_voices",
                "velocity_amp_sensitivity",
                "velocity_filter_sensitivity",
                "sidechain_source_id",
                "patch",
            ] {
                assert_eq!(rows.iter().filter(|r| r.key() == key).count(), 1, "{key}");
            }
            let sidechain = rows
                .iter()
                .find(|r| r.key() == "sidechain_source_id")
                .unwrap();
            assert_eq!(sidechain.raw(), if authored { Some("null") } else { None });
        }
    }
    #[test]
    fn invalid_late_headers_nested_shapes_and_nonfinite_raw_scalars_never_publish() {
        let owner = owner();
        let before = owner.snapshot();
        for (key, value) in [
            ("name", json!(null)),
            ("description", json!(null)),
            ("key_range", json!([0, 128, 1])),
            ("channel", json!(-1)),
            ("oversampling", json!(256)),
            ("color", json!("#wrong")),
            ("muted", json!(0)),
            ("solo", json!(null)),
            ("unison_detune", json!(null)),
            ("velocity_amp_sensitivity", json!(null)),
        ] {
            let mut bad = instrument(99, false);
            bad[key] = value;
            let captured = SavedLegacyInstruments::parse(
                &json!([instrument(0, true), bad]).to_string(),
                source_limits(),
            )
            .unwrap();
            assert!(
                owner
                    .plan_legacy_instrument_import(
                        captured,
                        LegacyInstrumentFocus::KeepDestination,
                        LegacyBundleMetadata::absent(),
                        Vec::new(),
                        limits()
                    )
                    .is_err(),
                "{key}"
            );
        }
        for key in [
            "transpose",
            "unison_detune",
            "pan",
            "unison_spread",
            "velocity_amp_sensitivity",
            "velocity_filter_sensitivity",
        ] {
            let mut row = instrument(0, false);
            row[key] = json!("REPLACE_NONFINITE");
            let text = json!([row])
                .to_string()
                .replace("\"REPLACE_NONFINITE\"", "1e1000");
            let source = SavedLegacyInstruments::parse(&text, source_limits()).unwrap();
            assert!(
                owner
                    .plan_legacy_instrument_import(
                        source,
                        LegacyInstrumentFocus::KeepDestination,
                        LegacyBundleMetadata::absent(),
                        Vec::new(),
                        limits()
                    )
                    .is_err(),
                "{key}"
            );
        }
        for key in ["name", "modules", "connections"] {
            let mut bad = instrument(0, false);
            bad["patch"].as_object_mut().unwrap().remove(key);
            assert!(
                SavedLegacyInstruments::parse(&json!([bad]).to_string(), source_limits()).is_err()
            );
        }
        let mut unknown = instrument(0, false);
        unknown["patch"]["unknown"] = json!(0);
        assert!(
            SavedLegacyInstruments::parse(&json!([unknown]).to_string(), source_limits()).is_err()
        );
        assert_eq!(owner.snapshot().document().data(), before.document().data());
        assert_eq!(owner.snapshot().revision(), before.revision());
    }
    #[test]
    fn late_failures_unsupported_fields_stale_and_wrong_focus_leave_no_shell() {
        let mut owner = owner();
        let before = owner.snapshot();
        for (key, value) in [
            ("sidechain_source_id", json!(0)),
            ("volume", json!(1.5)),
            ("allocation_mode", json!("bad")),
            ("max_voices", json!(256)),
        ] {
            let mut bad = instrument(0, false);
            bad[key] = value;
            assert!(
                owner
                    .plan_legacy_instrument_import(
                        parse(vec![bad]),
                        LegacyInstrumentFocus::KeepDestination,
                        LegacyBundleMetadata::absent(),
                        Vec::new(),
                        limits()
                    )
                    .is_err()
            );
        }
        let mut grouped = instrument(0, false);
        grouped["patch"]["groups"] = json!([{"id":1}]);
        assert!(
            owner
                .plan_legacy_instrument_import(
                    parse(vec![grouped]),
                    LegacyInstrumentFocus::KeepDestination,
                    LegacyBundleMetadata::absent(),
                    Vec::new(),
                    limits()
                )
                .is_err()
        );
        assert!(
            owner
                .plan_legacy_instrument_import(
                    parse(vec![instrument(1, false)]),
                    LegacyInstrumentFocus::Source(synth_core::InstrumentId::new(0)),
                    LegacyBundleMetadata::absent(),
                    Vec::new(),
                    limits()
                )
                .is_err()
        );
        let plan = plan(&owner, vec![instrument(0, true), instrument(9, true)]);
        let mut bad = inputs(&plan);
        bad.last_mut().unwrap().effective.clear();
        assert!(plan.prepare(&owner, bad).is_err());
        let foreign = self::owner();
        assert!(plan.prepare(&foreign, inputs(&plan)).is_err());
        let prepared = plan.prepare(&owner, inputs(&plan)).unwrap();
        assert_eq!(owner.snapshot().document().data(), before.document().data());
        let mut edit = before.document().candidate();
        edit.metadata.name = "Intervening edit".into();
        let p = owner
            .prepare(before.revision().expected(), edit, before.assets().clone())
            .unwrap();
        let _publication = owner.commit(p).unwrap();
        let now = owner.snapshot();
        assert!(owner.commit(prepared.into_parts().0).is_err());
        assert!(plan.prepare(&owner, inputs(&plan)).is_err());
        assert_eq!(owner.snapshot().document().data(), now.document().data());
    }
    mod mixer_joins {
        use super::*;
        use synth_project_v2::document::{ReturnBus, Track};
        use synth_v1_import::authoring::copy::legacy_modules::library::instruments::mixer::*;
        fn source_limits() -> LegacyMixerSourceLimits {
            LegacyMixerSourceLimits {
                bytes: LegacyMixerBytes::new(1_000_000),
                tracks: LegacyTrackCount::new(64),
                returns: LegacyReturnCount::new(64),
                sends: LegacySendCount::new(64),
                return_effects: LegacyReturnEffectCount::new(64),
            }
        }
        fn track(id: u16, instrument: u64) -> serde_json::Value {
            json!({"id":id,"name":"Equal names","instrument":instrument,"volume":0.75,"pan":-0.25,"mute":false,"solo":true,"color":{"r":1,"g":2,"b":3},"mode":"Polyphonic"})
        }
        fn bus(id: u16) -> serde_json::Value {
            json!({"id":id,"name":"Equal names","volume":0.5,"pan":0.25})
        }
        fn fx(kind: ModuleType, id: &str, parameters: &str) -> serde_json::Value {
            serde_json::to_value(declaration(&context(kind, id, 1), parameters)).unwrap()
        }
        fn capture_mix(value: &serde_json::Value) -> SavedLegacyMixer {
            SavedLegacyMixer::parse(&value.to_string(), source_limits()).unwrap()
        }
        fn raw() -> serde_json::Value {
            let mut first = track(60000, 0);
            first["sends"] = json!([{"target":65535,"level":0.375,"pre_fader":true,"enabled":false},{"target":0,"level":0.625}]);
            let mut a = bus(65535);
            a["sends"] = json!([{"target":0,"level":0.75}]);
            a["solo"] = json!(true);
            json!({"tracks":[first,track(0,u64::MAX-1)],"return_busses":[a,bus(0)],"global":{"master_volume":1.5,"glide_time":0.375,"octave_offset":-3,
                "return_bus_effects":[{"id":0,"effects":[fx(ModuleType::Reverb,"rev-9",r#"{"mix":0.5}"#)]},{"id":65535,"effects":[fx(ModuleType::Delay,"dly-1",r#"{"mix":0.25}"#)]}],
                "master_effects":[fx(ModuleType::Delay,"dly-5",r#"{"TIME_RIGHT":0.875,"mix":0.375}"#),fx(ModuleType::Limiter,"lmt-1","{}")]}})
        }
        fn plan(
            owner: &DocumentRevisionOwner,
            value: serde_json::Value,
        ) -> Result<LegacyMixerImportPlan, LegacyMixerError> {
            plan_join(owner, value, Vec::new())
        }
        fn plan_join(
            owner: &DocumentRevisionOwner,
            value: serde_json::Value,
            placements: Vec<LegacyMixerPlacementJoin>,
        ) -> Result<LegacyMixerImportPlan, LegacyMixerError> {
            owner.plan_legacy_mixer_import(
                LegacyMixerImportRequest {
                    instruments: parse(vec![instrument(u64::MAX - 1, true), instrument(0, true)]),
                    focus: LegacyInstrumentFocus::Source(synth_core::InstrumentId::FIRST),
                    mixer: capture_mix(&value),
                    placements,
                    metadata: LegacyBundleMetadata::absent(),
                    waves: vec![capture("samples/1.wav", &wave(32, true, 48000, 1))],
                },
                LegacyMixerImportLimits {
                    instruments: limits(),
                    placements: LegacyPlacementJoinCount::new(64),
                },
            )
        }
        fn inputs(plan: &LegacyMixerImportPlan) -> Vec<LegacyInstrumentGraphContext> {
            inputs_with(plan.graphs(), plan.report(), plan.instruments())
        }
        fn inputs_with<'a>(
            graphs: impl Iterator<Item=&'a synth_v1_import::authoring::copy::legacy_modules::LegacyModuleIdentityPlan>,
            report: &LegacyMixerImportReport,
            instruments: &LegacyInstrumentImportReport,
        ) -> Vec<LegacyInstrumentGraphContext> {
            inputs_with_bindings(
                graphs.map(|p| (p.graph(), p.bindings().cloned().collect())),
                report,
                instruments,
            )
        }
        fn inputs_with_bindings(
            graphs: impl Iterator<
                Item = (
                    synth_project_v2::identity::GraphId,
                    Vec<synth_v1_import::authoring::copy::legacy_modules::LegacyModuleBinding>,
                ),
            >,
            report: &LegacyMixerImportReport,
            instruments: &LegacyInstrumentImportReport,
        ) -> Vec<LegacyInstrumentGraphContext> {
            let raw: serde_json::Value = serde_json::from_str(report.source().raw()).unwrap();
            graphs
                .map(|(graph, bindings)| {
                    let c: Vec<_> = bindings
                        .iter()
                        .map(|binding| {
                            let mut c =
                                context(binding.address().kind(), binding.source().as_str(), 1);
                            c.node = binding.node();
                            c
                        })
                        .collect();
                    let mut states: Vec<pertylizer::patch::ModuleState> = if let Some(binding) =
                        instruments
                            .instruments()
                            .iter()
                            .map(|r| r.binding())
                            .find(|b| b.voice() == graph || b.effects() == graph)
                    {
                        let entry = instruments
                            .source()
                            .entries()
                            .iter()
                            .find(|e| e.source() == binding.source())
                            .unwrap();
                        let old: pertylizer::patch::InstrumentState =
                            serde_json::from_str(entry.raw()).unwrap();
                        old.patch.modules
                    } else if let Some(binding) = report.returns().iter().find(|b| b.graph == graph)
                    {
                        raw.get("global")
                            .and_then(|g| g.get("return_bus_effects"))
                            .and_then(|v| v.as_array())
                            .and_then(|rows| {
                                rows.iter().find(|r| r["id"] == json!(binding.source.get()))
                            })
                            .map(|row| serde_json::from_value(row["effects"].clone()).unwrap())
                            .unwrap_or_default()
                    } else {
                        raw.get("global")
                            .and_then(|g| g.get("master_effects"))
                            .map(|v| serde_json::from_value(v.clone()).unwrap())
                            .unwrap_or_default()
                    };
                    states.retain(|s| c.iter().any(|c| c.source.as_str() == s.id));
                    let instrument = instruments
                        .instruments()
                        .iter()
                        .any(|r| r.binding().voice() == graph || r.binding().effects() == graph);
                    if !instrument {
                        for state in &mut states {
                            let descriptor = &c
                                .iter()
                                .find(|c| c.source.as_str() == state.id)
                                .unwrap()
                                .descriptor;
                            state.parameters.retain(|key, _| {
                                descriptor.parameters.iter().any(|p| p.type_id == *key)
                            });
                        }
                    }
                    LegacyInstrumentGraphContext {
                        graph,
                        effective: loaded(&serde_json::to_string(&states).unwrap(), &c),
                        contexts: c,
                        layout: crate::library_graph_set::layout(graph),
                    }
                })
                .collect()
        }
        fn imported_track(
            data: &synth_project_v2::document::ProjectCandidate,
            binding: LegacyTrackBinding,
        ) -> &synth_project_v2::document::InstrumentTrack {
            data.tracks
                .iter()
                .find_map(|t| match t {
                    Track::Instrument(t) if t.id == binding.track => Some(t),
                    _ => None,
                })
                .unwrap()
        }
        fn imported_bus(
            data: &synth_project_v2::document::ProjectCandidate,
            binding: LegacyReturnBinding,
        ) -> &ReturnBus {
            data.returns.iter().find(|b| b.id == binding.bus).unwrap()
        }
        fn independent_copy(
            source: synth_project_v2::authoring::revision::ProjectSnapshot,
        ) -> DocumentRevisionOwner {
            use synth_project_v2::authoring::copy::{
                CopyByteCount, CopyChoiceCount, CopyEntityCount, CopyLimits,
            };
            OpenInstanceRegistry::new(OpenInstanceCount::new(1))
                .copy_independent_with(
                    source,
                    &[],
                    CopyLimits {
                        selected_entities: CopyEntityCount::new(10000),
                        binding_choices: CopyChoiceCount::new(10000),
                        captured_document_bytes: CopyByteCount::new(10_000_000),
                        prepared_document_bytes: CopyByteCount::new(10_000_000),
                        referenced_asset_bytes: CopyByteCount::new(10_000_000),
                    },
                    |b| {
                        b.fill(213);
                        Ok(())
                    },
                    |b| {
                        b.fill(214);
                        Ok(())
                    },
                )
                .unwrap()
        }
        #[test]
        fn actual_v1_global_installation_and_save_controls_define_clamp_interpretations() {
            use pertylizer::{
                SynthEngine,
                project::{GlobalProjectState, ProjectFile},
                session::SynthSession,
            };
            use std::sync::Arc;
            use synth_core::{
                AudioCallbackContext, AudioProcessor, BufferSize, ChannelCount, StreamInfo,
                audio::DeviceSampleRate,
            };
            let (mut engine, handle) = SynthEngine::new();
            engine.on_stream_start(&StreamInfo {
                sample_rate: DeviceSampleRate::CD_QUALITY,
                buffer_size: BufferSize::new(32),
                channels: ChannelCount::Stereo,
                output_latency: std::time::Duration::ZERO,
                input_latency: None,
            });
            let session = SynthSession::new(handle.command_sender(), Arc::clone(&handle.state));
            let song = Arc::new(synth_sequencer::SharedSong::new(
                synth_sequencer::Song::new("Global mixer controls"),
            ));
            let library = Arc::new(std::sync::RwLock::new(
                synth_sampler::SampleLibrary::default(),
            ));
            let callback = AudioCallbackContext {
                sample_rate: DeviceSampleRate::CD_QUALITY,
                frames: 32,
                channels: 2,
                stream_time: 0.0,
                sample_position: 0,
                output_latency: synth_core::Seconds::ZERO,
            };
            let mut output = [0.0; 64];
            let owner = owner();
            for value in [
                -7.0_f32, -0.25, 0.0, 0.125, 0.8, 1.0, 1.5, 2.0, 3.0, 5.0, 7.0, 1000.0,
            ] {
                let global: GlobalProjectState =
                    serde_json::from_value(json!({"master_volume":value,"glide_time":value}))
                        .unwrap();
                let project = ProjectFile::new(
                    Vec::new(),
                    0,
                    None,
                    synth_sequencer::Song::new("Global mixer controls"),
                    global,
                );
                let report =
                    pertylizer::project_apply::apply_project(&project, &session, &song, &library)
                        .unwrap();
                assert!(report.diagnostics.is_empty());
                for _ in 0..4 {
                    engine.process(&mut output, &callback);
                }
                assert!(session.wait_for_pending_commands(0));
                assert_eq!(session.dropped_commands(), 0);
                let actual = pertylizer::project_apply::build_project_from_engine(
                    &session,
                    &song,
                    &library,
                    pertylizer::project_apply::ProjectBuildOptions {
                        glide_time: Some(synth_core::Seconds::new(handle.state.glide_time.load())),
                        ..Default::default()
                    },
                );
                let p = plan(
                    &owner,
                    json!({"tracks":[],"global":{"master_volume":value,"glide_time":value}}),
                )
                .unwrap();
                let native = p.prepare(&owner, inputs(&p)).unwrap();
                assert_eq!(
                    native
                        .snapshot()
                        .candidate()
                        .data()
                        .master
                        .volume
                        .as_gain()
                        .as_f32(),
                    actual.global.master_volume.as_f32(),
                    "{value}"
                );
                assert_eq!(
                    native
                        .snapshot()
                        .candidate()
                        .data()
                        .default_glide
                        .as_seconds()
                        .as_f32(),
                    actual.global.glide_time.as_f32(),
                    "{value}"
                );
                for key in ["global.master_volume", "global.glide_time"] {
                    let row = native
                        .report()
                        .fields()
                        .iter()
                        .find(|r| r.field() == key)
                        .unwrap();
                    assert_eq!(
                        row.disposition(),
                        LegacyMixerFieldDisposition::InterpretedV1
                    );
                    assert_eq!(
                        serde_json::from_str::<f32>(row.raw().unwrap()).unwrap(),
                        value
                    );
                }
            }
        }
        #[test]
        fn typed_placement_join_and_foreign_stale_checks_publish_no_intermediate_track() {
            let mut owner = owner();
            let before = owner.snapshot();
            let placement = before.document().data().placements[0].id();
            let join = LegacyMixerPlacementJoin {
                placement,
                track: LegacyTrackKey::new(60000),
            };
            let p = plan_join(&owner, raw(), vec![join]).unwrap();
            let prepared = p.prepare(&owner, inputs(&p)).unwrap();
            let mapping = p.report().placements()[0];
            assert_eq!(mapping.placement, placement);
            assert_ne!(mapping.original, mapping.imported);
            assert_eq!(
                prepared.snapshot().candidate().data().placements[0].track(),
                mapping.imported
            );
            assert_eq!(owner.snapshot().document().data(), before.document().data());
            assert!(plan_join(&owner, raw(), vec![join, join]).is_err());
            assert!(
                plan_join(
                    &owner,
                    raw(),
                    vec![LegacyMixerPlacementJoin {
                        placement,
                        track: LegacyTrackKey::new(7)
                    }]
                )
                .is_err()
            );
            assert!(
                plan_join(
                    &owner,
                    raw(),
                    vec![LegacyMixerPlacementJoin {
                        placement: synth_project_v2::identity::PlacementId::try_from(u64::MAX)
                            .unwrap(),
                        track: join.track
                    }]
                )
                .is_err()
            );
            {
                use synth_project_v2::{authoring::AllocationAuthority, timeline::Placement};
                let (mut data, assets) = canonical_fixture::fixture();
                let authority = AllocationAuthority::open(data.allocation.clone());
                let mut batch = authority.begin();
                let clip: synth_project_v2::identity::ClipId = batch.allocate().unwrap();
                data.automation_clips.push(serde_json::from_value(json!({"id":clip,"name":"Native automation source","description":"","length":960,"node_slots":[],"lanes":[]})).unwrap());
                let old = &data.placements[0];
                let id = old.id();
                let target = old.track();
                data.placements[0]=serde_json::from_value::<Placement>(json!({"automation":{"id":id,"clip":clip,"track":target,"start":0,"length_override":null,"loop_mode":"clip","node_bindings":[]}})).unwrap();
                data.allocation = batch.candidate_snapshot(&authority).unwrap();
                let automation_owner = OpenInstanceRegistry::new(OpenInstanceCount::new(1))
                    .open_with(data, assets, |b| {
                        b.fill(227);
                        Ok(())
                    })
                    .unwrap();
                let error = plan_join(
                    &automation_owner,
                    raw(),
                    vec![LegacyMixerPlacementJoin {
                        placement: id,
                        track: join.track,
                    }],
                )
                .unwrap_err();
                assert!(error.to_string().contains("not Pattern kind"));
            }
            let foreign = super::owner();
            assert!(p.prepare(&foreign, inputs(&p)).is_err());
            let mut changed = before.document().candidate();
            changed.metadata.name = "Intervening mixer edit".into();
            let edit = owner
                .prepare(
                    before.revision().expected(),
                    changed,
                    before.assets().clone(),
                )
                .unwrap();
            let _publication = owner.commit(edit).unwrap();
            let now = owner.snapshot();
            assert!(
                owner
                    .commit(prepared.into_parts().0.into_parts().0)
                    .is_err()
            );
            assert!(p.prepare(&owner, inputs(&p)).is_err());
            assert_eq!(owner.snapshot().document().data(), now.document().data());
        }
        #[test]
        fn retained_old_instrument_node_binding_is_explicitly_refused_by_import_scope_check() {
            use synth_project_v2::{
                authoring::AllocationAuthority,
                timeline::{NodeBinding, NodeBindingSlot, Placement},
            };
            let mut owner = owner();
            let old = super::plan(&owner, vec![instrument(0, true)]);
            let prepared = old.prepare(&owner, super::inputs(&old)).unwrap();
            let old_id = old.bindings().next().unwrap().instance();
            let node = prepared.snapshot().candidate().data().instruments[0]
                .patch
                .graph
                .nodes[0]
                .id;
            let _published = owner.commit(prepared.into_parts().0).unwrap();
            let before = owner.snapshot();
            let mut data = before.document().candidate();
            let authority = AllocationAuthority::open(data.allocation.clone());
            let mut batch = authority.begin();
            let slot = batch.allocate().unwrap();
            data.patterns[0].node_slots.push(NodeBindingSlot {
                id: slot,
                name: "Existing bound slot".into(),
            });
            let Placement::Pattern(placed) = &mut data.placements[0] else {
                panic!("pattern")
            };
            let placement = placed.id;
            placed.node_bindings.push(NodeBinding {
                slot,
                node: Some(node),
            });
            let Track::Instrument(track) = &mut data.tracks[0] else {
                panic!("instrument track")
            };
            track.instrument = Some(old_id);
            data.allocation = batch.candidate_snapshot(&authority).unwrap();
            let edit = owner
                .prepare(before.revision().expected(), data, before.assets().clone())
                .unwrap();
            let _published = owner.commit(edit).unwrap();
            let before = owner.snapshot();
            let error = plan_join(
                &owner,
                raw(),
                vec![LegacyMixerPlacementJoin {
                    placement,
                    track: LegacyTrackKey::new(60000),
                }],
            )
            .unwrap_err();
            assert!(error.to_string().contains("retained node binding"));
            assert_eq!(owner.snapshot().document().data(), before.document().data());
            assert_eq!(owner.snapshot().revision(), before.revision());
        }
        #[test]
        fn complete_identity_demand_and_source_allocation_maps_are_deterministic_without_consuming_floor()
         {
            let owner = owner();
            let a = plan(&owner, raw()).unwrap();
            let pa = a.prepare(&owner, inputs(&a)).unwrap();
            let mut reordered = raw();
            reordered["tracks"].as_array_mut().unwrap().reverse();
            reordered["return_busses"].as_array_mut().unwrap().reverse();
            reordered["global"]["return_bus_effects"]
                .as_array_mut()
                .unwrap()
                .reverse();
            let b = plan(&owner, reordered).unwrap();
            let pb = b.prepare(&owner, inputs(&b)).unwrap();
            for binding in a.report().tracks() {
                let other = b
                    .report()
                    .tracks()
                    .iter()
                    .find(|t| t.source == binding.source)
                    .unwrap();
                assert_eq!(binding.track, other.track);
                assert_eq!(binding.instrument, other.instrument);
            }
            for binding in a.report().returns() {
                let other = b
                    .report()
                    .returns()
                    .iter()
                    .find(|t| t.source == binding.source)
                    .unwrap();
                assert_eq!(binding.bus, other.bus);
                assert_eq!(binding.graph, other.graph);
            }
            assert_eq!(
                pa.snapshot().candidate().data().allocation,
                pb.snapshot().candidate().data().allocation
            );
            let floor = |data: &synth_project_v2::document::ProjectCandidate| {
                serde_json::to_value(&data.allocation).unwrap()["high_water"]
                    .as_str()
                    .unwrap()
                    .parse::<u64>()
                    .unwrap()
            };
            let demand =
                floor(pa.snapshot().candidate().data()) - floor(owner.snapshot().document().data());
            for remaining in 0..=demand {
                let mut owner = super::owner();
                let before = owner.snapshot();
                let mut data = before.document().candidate();
                let mut allocation = serde_json::to_value(&data.allocation).unwrap();
                allocation["high_water"] = json!((u64::MAX - remaining).to_string());
                data.allocation = serde_json::from_value(allocation).unwrap();
                let fixture = owner
                    .prepare(before.revision().expected(), data, before.assets().clone())
                    .unwrap();
                let _published = owner.commit(fixture).unwrap();
                let before = owner.snapshot();
                let attempt = plan(&owner, raw()).and_then(|p| p.prepare(&owner, inputs(&p)));
                if remaining < demand {
                    assert!(attempt.is_err(), "remaining={remaining}, demand={demand}");
                } else {
                    assert!(attempt.is_ok(), "{attempt:?}");
                }
                assert_eq!(owner.snapshot().document().data(), before.document().data());
                assert_eq!(owner.snapshot().revision(), before.revision());
            }
        }
        #[test]
        fn central_independent_document_copy_preserves_mixer_joins_in_a_new_namespace() {
            use synth_project_v2::authoring::copy::{
                CopyByteCount, CopyChoiceCount, CopyEntityCount, CopyLimits,
            };
            let mut owner = owner();
            let p = plan(&owner, raw()).unwrap();
            let prepared = p.prepare(&owner, inputs(&p)).unwrap();
            let publication = owner
                .commit(prepared.into_parts().0.into_parts().0)
                .unwrap();
            let source = publication.snapshot();
            let mut registry = OpenInstanceRegistry::new(OpenInstanceCount::new(1));
            let copied = registry
                .copy_independent_with(
                    source.clone(),
                    &[],
                    CopyLimits {
                        selected_entities: CopyEntityCount::new(10000),
                        binding_choices: CopyChoiceCount::new(10000),
                        captured_document_bytes: CopyByteCount::new(10_000_000),
                        prepared_document_bytes: CopyByteCount::new(10_000_000),
                        referenced_asset_bytes: CopyByteCount::new(10_000_000),
                    },
                    |b| {
                        b.fill(213);
                        Ok(())
                    },
                    |b| {
                        b.fill(214);
                        Ok(())
                    },
                )
                .unwrap();
            let target = copied.snapshot();
            let a = source.document().data();
            let b = target.document().data();
            assert_ne!(a.allocation.namespace(), b.allocation.namespace());
            assert_eq!(a.tracks.len(), b.tracks.len());
            assert_eq!(a.returns.len(), b.returns.len());
            for (original, copy) in a.tracks.iter().zip(&b.tracks) {
                let (Track::Instrument(original), Track::Instrument(copy)) = (original, copy)
                else {
                    continue;
                };
                assert_eq!(original.metadata, copy.metadata);
                assert_eq!(original.mix, copy.mix);
                let original_instance = original
                    .instrument
                    .map(|id| a.instruments.iter().position(|i| i.id == id).unwrap());
                let copied_instance = copy
                    .instrument
                    .map(|id| b.instruments.iter().position(|i| i.id == id).unwrap());
                assert_eq!(original_instance, copied_instance);
                for (old, new) in original.sends.iter().zip(&copy.sends) {
                    assert_eq!(
                        a.returns.iter().position(|r| r.id == old.target),
                        b.returns.iter().position(|r| r.id == new.target)
                    );
                    assert_eq!(old.level, new.level);
                    assert_eq!(old.pre_fader, new.pre_fader);
                    assert_eq!(old.enabled, new.enabled);
                }
            }
            for (old, new) in a.returns.iter().zip(&b.returns) {
                assert_eq!(old.metadata, new.metadata);
                assert_eq!(old.mix, new.mix);
                for (old, new) in old.sends.iter().zip(&new.sends) {
                    assert_eq!(
                        a.returns.iter().position(|r| r.id == old.target),
                        b.returns.iter().position(|r| r.id == new.target)
                    );
                    assert_eq!(old.level, new.level);
                    assert_eq!(old.enabled, new.enabled);
                }
            }
        }
        #[test]
        fn missing_duplicate_cyclic_and_shared_instrument_routes_fail_without_partial_state() {
            let owner = owner();
            let before = owner.snapshot();
            let mut cases = Vec::new();
            let mut bad = raw();
            bad["tracks"][0]["instrument"] = json!(19);
            cases.push(bad);
            let mut bad = raw();
            bad["tracks"][0]["sends"][0]["target"] = json!(7);
            cases.push(bad);
            let mut bad = raw();
            bad["tracks"][0]["sends"] = json!([{"target":0,"level":0.5},{"target":0,"level":0.25,"enabled":false,"pre_fader":true}]);
            cases.push(bad);
            let mut bad = raw();
            bad["return_busses"][1]["sends"] = json!([{"target":65535,"level":0.5}]);
            cases.push(bad);
            let mut bad = raw();
            bad["return_busses"][1]["sends"] = json!([{"target":0,"level":0.5}]);
            cases.push(bad);
            let mut bad = raw();
            bad["return_busses"][0]["sends"] =
                json!([{"target":0,"level":0.5},{"target":0,"level":0.25}]);
            cases.push(bad);
            let mut bad = raw();
            bad["global"]["return_bus_effects"][0]["id"] = json!(7);
            cases.push(bad);
            let mut bad = raw();
            bad["tracks"][1]["instrument"] = json!(0);
            cases.push(bad);
            let mut bad = raw();
            bad["global"]["master_effects"][0]["id"] = json!("wrong-prefix");
            cases.push(bad);
            for bad in cases {
                let attempt = plan(&owner, bad);
                assert!(attempt.is_err(), "unexpectedly admitted {attempt:?}");
                assert_eq!(owner.snapshot().document().data(), before.document().data());
                assert_eq!(owner.snapshot().revision(), before.revision());
            }
            // A disabled edge closes an authored cycle but not an active one.
            let mut valid = raw();
            valid["return_busses"][1]["sends"] =
                json!([{"target":65535,"level":0.5,"enabled":false}]);
            let p = plan(&owner, valid).unwrap();
            let prepared = p.prepare(&owner, inputs(&p)).unwrap();
            assert!(
                !prepared
                    .snapshot()
                    .candidate()
                    .data()
                    .returns
                    .last()
                    .unwrap()
                    .sends[0]
                    .enabled
            );
            let mut valid = raw();
            valid["tracks"][1] = valid["tracks"][0].clone();
            valid["tracks"][1]["id"] = json!(0);
            let p = plan(&owner, valid).unwrap();
            let prepared = p.prepare(&owner, inputs(&p)).unwrap();
            let tracks = p.report().tracks();
            assert_eq!(tracks[0].instrument, tracks[1].instrument);
            assert_ne!(tracks[0].track, tracks[1].track);
            assert_eq!(
                imported_track(prepared.snapshot().candidate().data(), tracks[0]).sends,
                imported_track(prepared.snapshot().candidate().data(), tracks[1]).sends
            );
            let returns = (0_u16..17).map(bus).collect::<Vec<_>>();
            let mut t = track(0, 0);
            t["sends"] = json!(
                (0_u16..17)
                    .map(|id| json!({"target":id,"level":0.5}))
                    .collect::<Vec<_>>()
            );
            let error = plan(&owner, json!({"tracks":[t],"return_busses":returns})).unwrap_err();
            assert!(error.to_string().contains("sixteen"));
        }
        #[test]
        fn exact_capture_limits_closed_nested_shapes_and_late_graph_failures_preserve_owner() {
            let owner = owner();
            let before = owner.snapshot();
            let raw = raw();
            let text = raw.to_string();
            let cap = LegacyMixerSourceLimits {
                bytes: LegacyMixerBytes::new(text.len()),
                tracks: LegacyTrackCount::new(2),
                returns: LegacyReturnCount::new(2),
                sends: LegacySendCount::new(2),
                return_effects: LegacyReturnEffectCount::new(2),
            };
            assert!(SavedLegacyMixer::parse(&text, cap).is_ok());
            for cap in [
                LegacyMixerSourceLimits {
                    bytes: LegacyMixerBytes::new(text.len() - 1),
                    ..cap
                },
                LegacyMixerSourceLimits {
                    tracks: LegacyTrackCount::new(1),
                    ..cap
                },
                LegacyMixerSourceLimits {
                    returns: LegacyReturnCount::new(1),
                    ..cap
                },
                LegacyMixerSourceLimits {
                    sends: LegacySendCount::new(1),
                    ..cap
                },
                LegacyMixerSourceLimits {
                    return_effects: LegacyReturnEffectCount::new(1),
                    ..cap
                },
            ] {
                assert!(SavedLegacyMixer::parse(&text, cap).is_err());
            }
            for key in [
                "id", "name", "volume", "pan", "mute", "solo", "color", "mode",
            ] {
                let mut bad = raw.clone();
                bad["tracks"][0].as_object_mut().unwrap().remove(key);
                assert!(
                    SavedLegacyMixer::parse(&bad.to_string(), source_limits()).is_err(),
                    "{key}"
                );
            }
            let mut bad = raw.clone();
            bad["tracks"][0]["sends"][0]["extra"] = json!(0);
            assert!(SavedLegacyMixer::parse(&bad.to_string(), source_limits()).is_err());
            let mut bad = raw.clone();
            bad["return_busses"][0]["sends"][0]["pre_fader"] = json!(true);
            assert!(SavedLegacyMixer::parse(&bad.to_string(), source_limits()).is_err());
            let mut bad = raw.clone();
            bad["global"]["return_bus_effects"][1]["id"] = json!(0);
            assert!(SavedLegacyMixer::parse(&bad.to_string(), source_limits()).is_err());
            assert!(
                SavedLegacyMixer::parse(r#"{"tracks":[],"tracks":[]}"#, source_limits()).is_err()
            );
            for (key, value) in [
                ("mode", json!("Mono")),
                ("instrument", json!(null)),
                ("description", json!(null)),
                ("color", json!({"r":0,"g":0,"b":0,"a":255})),
            ] {
                let mut bad = raw.clone();
                bad["tracks"][0][key] = value;
                assert!(plan(&owner, bad).is_err());
            }
            for key in ["master_volume", "glide_time"] {
                let mut bad = raw.clone();
                bad["global"][key] = json!("REPLACE");
                let text = bad.to_string().replace("\"REPLACE\"", "1e1000");
                let captured = SavedLegacyMixer::parse(&text, source_limits()).unwrap();
                let request = LegacyMixerImportRequest {
                    instruments: parse(vec![instrument(0, true), instrument(u64::MAX - 1, true)]),
                    focus: LegacyInstrumentFocus::Unfocused,
                    mixer: captured,
                    placements: Vec::new(),
                    metadata: LegacyBundleMetadata::absent(),
                    waves: Vec::new(),
                };
                let error = owner
                    .plan_legacy_mixer_import(
                        request,
                        LegacyMixerImportLimits {
                            instruments: limits(),
                            placements: LegacyPlacementJoinCount::new(0),
                        },
                    )
                    .unwrap_err();
                assert!(error.to_string().contains(key), "{error}");
            }
            let p = plan(&owner, raw).unwrap();
            let mut late = inputs(&p);
            late.last_mut().unwrap().effective.clear();
            assert!(p.prepare(&owner, late).is_err());
            let mut duplicate = inputs(&p);
            let first = duplicate.remove(0);
            let mut extra = inputs(&p);
            duplicate.push(extra.remove(0));
            duplicate.push(first);
            assert!(p.prepare(&owner, duplicate).is_err());
            let mut missing = inputs(&p);
            let _removed = missing.pop();
            assert!(p.prepare(&owner, missing).is_err());
            assert_eq!(owner.snapshot().document().data(), before.document().data());
            assert_eq!(owner.snapshot().revision(), before.revision());
        }
        #[test]
        fn existing_master_layout_identity_viewport_and_empty_groups_survive() {
            use synth_project_v2::authoring::AllocationAuthority;
            let (mut data, assets) = canonical_fixture::fixture();
            let authority = AllocationAuthority::open(data.allocation.clone());
            let mut batch = authority.begin();
            let mut layout = crate::library_graph_set::layout(data.master.effects.id);
            layout.id = batch.allocate().unwrap();
            layout.viewport = Some(
                serde_json::from_value(json!({"origin":{"x":13.5,"y":-27.25},"zoom":1.75}))
                    .unwrap(),
            );
            let group: synth_project_v2::identity::GroupId = batch.allocate().unwrap();
            layout.groups.push(serde_json::from_value(json!({"id":group,"name":"Existing empty group","color":[1,3,5,7],"position":{"x":31,"y":37},"collapsed":true,"members":[],"inputs":[],"outputs":[]})).unwrap());
            data.editor.layouts.push(layout.clone());
            data.allocation = batch.candidate_snapshot(&authority).unwrap();
            let mut owner = OpenInstanceRegistry::new(OpenInstanceCount::new(1))
                .open_with(data, assets, |b| {
                    b.fill(197);
                    Ok(())
                })
                .unwrap();
            let before = owner.snapshot();
            let p = plan(&owner, raw()).unwrap();
            let prepared = p.prepare(&owner, inputs(&p)).unwrap();
            let preserved = prepared
                .snapshot()
                .candidate()
                .data()
                .editor
                .layouts
                .iter()
                .find(|l| l.id == layout.id)
                .unwrap();
            assert_eq!(preserved.viewport, layout.viewport);
            assert_eq!(preserved.groups, layout.groups);
            assert_eq!(preserved.nodes.len(), 2);
            assert_eq!(owner.snapshot().document().data(), before.document().data());
            let publication = owner
                .commit(prepared.into_parts().0.into_parts().0)
                .unwrap();
            let text = serde_json::to_string(publication.snapshot().document()).unwrap();
            let restored = ProjectDocument::decode_json(
                &text,
                publication.snapshot().assets(),
                CanonicalJsonLimits {
                    bytes: CanonicalJsonBytes::new(text.len()),
                    depth: CanonicalJsonDepth::MAX,
                },
            )
            .unwrap();
            assert_eq!(restored.data(), publication.snapshot().document().data());
            let copied = independent_copy(publication.snapshot().clone());
            let copied = copied.snapshot();
            assert_ne!(
                copied.document().data().allocation.namespace(),
                publication
                    .snapshot()
                    .document()
                    .data()
                    .allocation
                    .namespace()
            );
            fn surface(layout: &synth_project_v2::editor::GraphLayout) -> serde_json::Value {
                let mut value = serde_json::to_value(layout).unwrap();
                for key in ["id", "nodes", "groups", "viewport"] {
                    let _previous = value.as_object_mut().unwrap().remove(key);
                }
                value
            }
            let expected_surface = surface(&crate::library_graph_set::layout(
                copied.document().data().master.effects.id,
            ));
            let copied_layout = copied
                .document()
                .data()
                .editor
                .layouts
                .iter()
                .find(|layout| surface(layout) == expected_surface)
                .unwrap();
            assert_eq!(copied_layout.viewport, layout.viewport);
            assert_eq!(copied_layout.groups.len(), 1);
            let group = &copied_layout.groups[0];
            let original = &layout.groups[0];
            assert_eq!(group.name, original.name);
            assert_eq!(group.color, original.color);
            assert_eq!(group.position, original.position);
            assert_eq!(group.collapsed, original.collapsed);
            assert!(
                group.members.is_empty() && group.inputs.is_empty() && group.outputs.is_empty()
            );
            assert_eq!(
                copied_layout
                    .nodes
                    .iter()
                    .map(|n| n.node)
                    .collect::<std::collections::BTreeSet<_>>(),
                copied
                    .document()
                    .data()
                    .master
                    .effects
                    .nodes
                    .iter()
                    .map(|n| n.id)
                    .collect()
            );
        }
        #[test]
        fn source_ids_join_instruments_tracks_returns_and_effect_carriers_in_one_publication() {
            let mut owner = owner();
            let before = owner.snapshot();
            let raw = raw();
            let plan = plan(&owner, raw.clone()).unwrap();
            assert_eq!(
                plan.report()
                    .tracks()
                    .iter()
                    .map(|b| b.source.get())
                    .collect::<Vec<_>>(),
                [60000, 0]
            );
            assert!(plan.report().tracks()[0].track > plan.report().tracks()[1].track);
            assert_eq!(
                plan.report()
                    .returns()
                    .iter()
                    .map(|b| b.source.get())
                    .collect::<Vec<_>>(),
                [65535, 0]
            );
            let prepared = plan.prepare(&owner, inputs(&plan)).unwrap();
            let data = prepared.snapshot().candidate().data();
            assert_eq!(owner.snapshot().document().data(), before.document().data());
            assert_eq!(owner.snapshot().revision(), before.revision());
            let old_tracks: Vec<synth_sequencer::SequencerTrack> =
                serde_json::from_value(raw["tracks"].clone()).unwrap();
            for (binding, old) in plan.report().tracks().iter().zip(&old_tracks) {
                let native = imported_track(data, *binding);
                assert_eq!(native.instrument, Some(binding.instrument));
                assert_eq!(
                    native.mix.volume.as_normalized().as_f32(),
                    old.volume.as_f32()
                );
                assert_eq!(native.mix.pan.as_f32(), old.pan.as_f32());
                assert_eq!(native.mix.mute, old.mute);
                assert_eq!(
                    native.metadata.color.as_rgba(),
                    [old.color.r, old.color.g, old.color.b, 255]
                );
                for (actual, old) in native.sends.iter().zip(&old.sends) {
                    let target = plan
                        .report()
                        .returns()
                        .iter()
                        .find(|r| r.source.get() == old.target.0)
                        .unwrap();
                    assert_eq!(actual.target, target.bus);
                    assert_eq!(actual.level.as_normalized().as_f32(), old.level.as_f32());
                    assert_eq!(actual.enabled, old.enabled);
                    assert_eq!(actual.pre_fader, old.pre_fader);
                }
            }
            let first = imported_bus(data, plan.report().returns()[0]);
            let second = imported_bus(data, plan.report().returns()[1]);
            assert_eq!(first.sends[0].target, second.id);
            assert!(matches!(
                first.effects.nodes[0].definition,
                NodeDefinition::Delay(_)
            ));
            assert!(matches!(
                second.effects.nodes[0].definition,
                NodeDefinition::Reverb(_)
            ));
            assert_eq!(data.master.volume.as_gain().as_f32(), 1.5);
            assert_eq!(data.default_glide.as_seconds().as_f32(), 0.375);
            assert!(prepared.report().fields().iter().any(
                |r| r.field() == "tracks[0].solo" && r.removal_authority() == Some("ADR-0013")
            ));
            assert!(
                prepared
                    .report()
                    .fields()
                    .iter()
                    .any(|r| r.field() == "tracks[0].mode"
                        && r.removal_authority() == Some("STATE-0039"))
            );
            let master = prepared
                .instruments()
                .graph_set()
                .graphs()
                .iter()
                .find(|r| r.role() == synth_project_v2::graph::DspGraphRole::Master)
                .unwrap();
            assert_eq!(
                master.modules().modules()[0].ignored_global_parameters()[0].key(),
                "TIME_RIGHT"
            );
            let (prepared, mixer) = prepared.into_parts();
            assert_eq!(mixer.source().raw(), raw.to_string());
            let publication = owner.commit(prepared.into_parts().0).unwrap();
            assert_eq!(publication.effect(), SnapshotEffect::Published);
            assert_eq!(
                publication.snapshot().revision().ordinal().as_u64(),
                before.revision().ordinal().as_u64() + 1
            );
            let text = serde_json::to_string(publication.snapshot().document()).unwrap();
            let restored = ProjectDocument::decode_json(
                &text,
                publication.snapshot().assets(),
                CanonicalJsonLimits {
                    bytes: CanonicalJsonBytes::new(text.len()),
                    depth: CanonicalJsonDepth::MAX,
                },
            )
            .unwrap();
            assert_eq!(restored.data(), publication.snapshot().document().data());
        }
        #[test]
        fn actual_legacy_defaults_saturation_and_field_presence_remain_explicit() {
            let owner = owner();
            let mut t = track(0, 0);
            t.as_object_mut().unwrap().remove("instrument");
            t["volume"] = json!(3.0);
            t["pan"] = json!(-4.0);
            let mut b = bus(0);
            b["volume"] = json!(-3.0);
            b["pan"] = json!(4.0);
            let raw = json!({"tracks":[t],"return_busses":[b]});
            let old_t: synth_sequencer::SequencerTrack =
                serde_json::from_value(raw["tracks"][0].clone()).unwrap();
            let old_b: synth_sequencer::ReturnBus =
                serde_json::from_value(raw["return_busses"][0].clone()).unwrap();
            let plan = plan(&owner, raw).unwrap();
            let prepared = plan.prepare(&owner, inputs(&plan)).unwrap();
            let data = prepared.snapshot().candidate().data();
            let t = imported_track(data, plan.report().tracks()[0]);
            let b = imported_bus(data, plan.report().returns()[0]);
            assert_eq!(t.mix.volume.as_normalized().as_f32(), old_t.volume.as_f32());
            assert_eq!(t.mix.pan.as_f32(), old_t.pan.as_f32());
            assert_eq!(b.mix.volume.as_normalized().as_f32(), old_b.volume.as_f32());
            assert_eq!(b.mix.pan.as_f32(), old_b.pan.as_f32());
            assert_eq!(
                b.metadata.color.as_rgba(),
                [old_b.color.r, old_b.color.g, old_b.color.b, 255]
            );
            assert_eq!(data.master.volume.as_gain().as_f32(), 0.8);
            assert_eq!(data.default_glide.as_seconds().as_f32(), 0.0);
            assert!(
                prepared
                    .report()
                    .fields()
                    .iter()
                    .any(|r| r.field() == "tracks[0].instrument"
                        && r.raw().is_none()
                        && r.disposition() == LegacyMixerFieldDisposition::Defaulted)
            );
            assert!(
                prepared
                    .report()
                    .fields()
                    .iter()
                    .any(|r| r.field() == "global" && r.raw().is_none())
            );
            for value in [
                json!({"tracks":[],"global":null}),
                json!({"tracks":[],"return_busses":null}),
                json!({"tracks":null}),
                json!({"tracks":[],"extra":0}),
            ] {
                assert!(SavedLegacyMixer::parse(&value.to_string(), source_limits()).is_err());
            }
        }
        mod song_headers {
            use super::*;
            use synth_v1_import::authoring::copy::legacy_modules::library::instruments::mixer::song::*;
            use synth_project_v2::note_clock::{NoteClockSegmentCount,ProjectClockPoint,SignedSongTick};
            fn header_limits() -> LegacySongSourceLimits {
                LegacySongSourceLimits {
                    bytes: LegacySongBytes::new(1_000_000),
                    tempo_changes: LegacyTempoChangeCount::new(64),
                    meter_changes: LegacyMeterChangeCount::new(64),
                    sections: LegacySectionCount::new(64),
                }
            }
            fn header() -> serde_json::Value {
                json!({"name":"Source song Ω","author":"Free-form author","default_tempo":120.0,"default_time_signature":{"numerator":4,"denominator":4},"tempo_changes":[],"time_signature_changes":[]})
            }
            fn section(id: u32, start: u64, kind: &str) -> serde_json::Value {
                json!({"id":id,"name":"Equal section names","kind":kind,"start":start,"length":960,"color":{"red":13,"green":17,"blue":19}})
            }
            fn request() -> LegacyMixerImportRequest {
                LegacyMixerImportRequest {
                    instruments: parse(vec![instrument(u64::MAX - 1, true), instrument(0, true)]),
                    focus: LegacyInstrumentFocus::Source(synth_core::InstrumentId::FIRST),
                    mixer: capture_mix(&raw()),
                    placements: Vec::new(),
                    metadata: LegacyBundleMetadata::absent(),
                    waves: vec![capture("samples/1.wav", &wave(32, true, 48000, 1))],
                }
            }
            fn plan(
                owner: &DocumentRevisionOwner,
                raw: serde_json::Value,
                tempo: LegacySongTempoInterpretation,
            ) -> Result<LegacySongImportPlan, LegacySongError> {
                owner.plan_legacy_song_import(
                    LegacySongImportRequest {
                        mixer: request(),
                        song: SavedLegacySong::parse(&raw.to_string(), header_limits())?,
                        tempo,
                    },
                    LegacyMixerImportLimits {
                        instruments: limits(),
                        placements: LegacyPlacementJoinCount::new(64),
                    },
                )
            }
            fn inputs(plan: &LegacySongImportPlan) -> Vec<LegacyInstrumentGraphContext> {
                super::inputs(plan.mixer())
            }
            fn old_song(header: &serde_json::Value) -> synth_sequencer::Song {
                let mut raw = serde_json::to_value(synth_sequencer::Song::new("Before")).unwrap();
                for key in [
                    "description",
                    "row_resolution",
                    "sections",
                    "transport_loop",
                ] {
                    let _removed = raw.as_object_mut().unwrap().remove(key);
                }
                for (key, value) in header.as_object().unwrap() {
                    if key != "project_author" {
                        raw[key] = value.clone();
                    }
                }
                serde_json::from_value(raw).unwrap()
            }
            fn seconds(prepared: &PreparedLegacySongImport, tick: u64) -> f64 {
                prepared
                    .snapshot()
                    .candidate()
                    .prepare_project_note_clock(NoteClockSegmentCount::new(64))
                    .unwrap()
                    .seconds_at(
                        ProjectClockPoint::at_tick(SignedSongTick::new(i128::from(tick))).unwrap(),
                    )
                    .unwrap()
                    .as_f64()
            }
            #[test]
            fn private_clock_preparation_and_foreign_stale_or_late_graph_failures_leave_original_intact()
             {
                let mut owner = owner();
                let before = owner.snapshot();
                let p = plan(
                    &owner,
                    header(),
                    LegacySongTempoInterpretation::RequireV1Timing,
                )
                .unwrap();
                let mut bad = inputs(&p);
                bad.last_mut().unwrap().effective.clear();
                assert!(p.prepare(&owner, bad).is_err());
                let mut missing = inputs(&p);
                let _removed = missing.pop();
                assert!(p.prepare(&owner, missing).is_err());
                let foreign = super::super::owner();
                assert!(p.prepare(&foreign, inputs(&p)).is_err());
                let prepared = p.prepare(&owner, inputs(&p)).unwrap();
                assert_eq!(owner.snapshot().document().data(), before.document().data());
                let mut edit = before.document().candidate();
                edit.metadata.description = "Intervening song edit".into();
                let edit = owner
                    .prepare(before.revision().expected(), edit, before.assets().clone())
                    .unwrap();
                let _published = owner.commit(edit).unwrap();
                let now = owner.snapshot();
                assert!(owner.commit(prepared.into_parts().0).is_err());
                assert!(p.prepare(&owner, inputs(&p)).is_err());
                assert_eq!(owner.snapshot().document().data(), now.document().data());
                assert_eq!(owner.snapshot().revision(), now.revision());
            }
            #[test]
            fn every_smaller_combined_section_library_graph_budget_fails_without_consuming_live_floor()
             {
                let owner = owner();
                let mut raw = header();
                raw["sections"] = json!([
                    section(u32::MAX, 1920, "bridge"),
                    section(0, 0, "intro"),
                    section(41, 960, "verse")
                ]);
                let p = plan(
                    &owner,
                    raw.clone(),
                    LegacySongTempoInterpretation::RequireV1Timing,
                )
                .unwrap();
                let prepared = p.prepare(&owner, inputs(&p)).unwrap();
                let floor = |data: &synth_project_v2::document::ProjectCandidate| {
                    serde_json::to_value(&data.allocation).unwrap()["high_water"]
                        .as_str()
                        .unwrap()
                        .parse::<u64>()
                        .unwrap()
                };
                let demand = floor(prepared.snapshot().candidate().data())
                    - floor(owner.snapshot().document().data());
                for remaining in 0..=demand {
                    let mut owner = super::super::owner();
                    let before = owner.snapshot();
                    let mut data = before.document().candidate();
                    let mut allocation = serde_json::to_value(&data.allocation).unwrap();
                    allocation["high_water"] = json!((u64::MAX - remaining).to_string());
                    data.allocation = serde_json::from_value(allocation).unwrap();
                    let fixture = owner
                        .prepare(before.revision().expected(), data, before.assets().clone())
                        .unwrap();
                    let _published = owner.commit(fixture).unwrap();
                    let before = owner.snapshot();
                    let attempt = plan(
                        &owner,
                        raw.clone(),
                        LegacySongTempoInterpretation::RequireV1Timing,
                    )
                    .and_then(|p| p.prepare(&owner, inputs(&p)));
                    if remaining < demand {
                        assert!(attempt.is_err(), "remaining={remaining}, demand={demand}");
                    } else {
                        assert!(attempt.is_ok(), "{attempt:?}");
                    }
                    assert_eq!(owner.snapshot().document().data(), before.document().data());
                    assert_eq!(owner.snapshot().revision(), before.revision());
                }
            }
            #[test]
            fn closed_source_exact_caps_and_malformed_transport_values_refuse_without_publication()
            {
                let owner = owner();
                let before = owner.snapshot();
                let mut raw = header();
                raw["tempo_changes"] = json!([{"tick":0,"bpm":90},{"tick":960,"bpm":180}]);
                raw["time_signature_changes"] = json!([{"tick":0,"signature":{"numerator":3,"denominator":4}},{"tick":960,"signature":{"numerator":5,"denominator":8}}]);
                raw["sections"] =
                    json!([section(0, 0, "verse"), section(u32::MAX, 1920, "chorus")]);
                let text = raw.to_string();
                let cap = LegacySongSourceLimits {
                    bytes: LegacySongBytes::new(text.len()),
                    tempo_changes: LegacyTempoChangeCount::new(2),
                    meter_changes: LegacyMeterChangeCount::new(2),
                    sections: LegacySectionCount::new(2),
                };
                assert!(SavedLegacySong::parse(&text, cap).is_ok());
                for cap in [
                    LegacySongSourceLimits {
                        bytes: LegacySongBytes::new(text.len() - 1),
                        ..cap
                    },
                    LegacySongSourceLimits {
                        tempo_changes: LegacyTempoChangeCount::new(1),
                        ..cap
                    },
                    LegacySongSourceLimits {
                        meter_changes: LegacyMeterChangeCount::new(1),
                        ..cap
                    },
                    LegacySongSourceLimits {
                        sections: LegacySectionCount::new(1),
                        ..cap
                    },
                ] {
                    assert!(SavedLegacySong::parse(&text, cap).is_err());
                }
                for key in [
                    "name",
                    "author",
                    "default_tempo",
                    "default_time_signature",
                    "tempo_changes",
                    "time_signature_changes",
                ] {
                    let mut bad = raw.clone();
                    let _removed = bad.as_object_mut().unwrap().remove(key);
                    assert!(
                        SavedLegacySong::parse(&bad.to_string(), header_limits()).is_err(),
                        "{key}"
                    );
                }
                for bad in [r#"{"name":"a","name":"b"}"#, r#"[]"#, r#"null"#] {
                    assert!(SavedLegacySong::parse(bad, header_limits()).is_err());
                }
                let mut cases = Vec::new();
                let mut bad = raw.clone();
                bad["extra"] = json!(0);
                cases.push(bad);
                let mut bad = raw.clone();
                bad["tempo_changes"][0]["extra"] = json!(0);
                cases.push(bad);
                let mut bad = raw.clone();
                bad["time_signature_changes"][0]["signature"]["extra"] = json!(0);
                cases.push(bad);
                let mut bad = raw.clone();
                bad["project_author"] = json!({"name":null});
                cases.push(bad);
                let mut bad = raw.clone();
                bad["project_author"] = json!({"extra":"x"});
                cases.push(bad);
                let mut bad = raw.clone();
                bad["row_resolution"] = json!({"rows":64,"ticks_per_row":1,"extra":0});
                cases.push(bad);
                let mut bad = raw.clone();
                bad["default_time_signature"] = json!({"numerator":0,"denominator":4});
                cases.push(bad);
                let mut bad = raw.clone();
                bad["default_time_signature"] = json!({"numerator":4,"denominator":0});
                cases.push(bad);
                let mut bad = raw.clone();
                bad["row_resolution"] = json!(null);
                cases.push(bad);
                let mut bad = raw.clone();
                bad["tempo_changes"].as_array_mut().unwrap().reverse();
                cases.push(bad);
                let mut bad = raw.clone();
                bad["tempo_changes"][1]["tick"] = json!(0);
                cases.push(bad);
                let mut bad = raw.clone();
                bad["time_signature_changes"]
                    .as_array_mut()
                    .unwrap()
                    .reverse();
                cases.push(bad);
                let mut bad = raw.clone();
                bad["time_signature_changes"][1]["tick"] = json!(0);
                cases.push(bad);
                let mut bad = raw.clone();
                bad["transport_loop"] = json!({"start":960,"end":960,"enabled":false});
                cases.push(bad);
                let mut bad = raw.clone();
                bad["transport_loop"] = json!({"start":961,"end":960,"enabled":true});
                cases.push(bad);
                let mut bad = raw.clone();
                bad["sections"][1]["id"] = json!(0);
                cases.push(bad);
                let mut bad = raw.clone();
                bad["sections"][0]["length"] = json!(0);
                cases.push(bad);
                let mut bad = raw.clone();
                bad["sections"][0]["start"] = json!(u64::MAX);
                cases.push(bad);
                let mut bad = raw.clone();
                bad["sections"][0]["color"]["alpha"] = json!(255);
                cases.push(bad);
                let mut bad = raw.clone();
                bad["sections"][0]["kind"] = json!("invented");
                cases.push(bad);
                for bad in cases {
                    assert!(
                        plan(&owner, bad, LegacySongTempoInterpretation::RequireV1Timing).is_err()
                    );
                    assert_eq!(owner.snapshot().document().data(), before.document().data());
                    assert_eq!(owner.snapshot().revision(), before.revision());
                }
                let mut bad = header();
                bad["default_tempo"] = json!("REPLACE");
                let text = bad.to_string().replace("\"REPLACE\"", "1e1000");
                let source = SavedLegacySong::parse(&text, header_limits()).unwrap();
                let error = owner
                    .plan_legacy_song_import(
                        LegacySongImportRequest {
                            mixer: request(),
                            song: source,
                            tempo: LegacySongTempoInterpretation::RequireV1Timing,
                        },
                        LegacyMixerImportLimits {
                            instruments: limits(),
                            placements: LegacyPlacementJoinCount::new(64),
                        },
                    )
                    .unwrap_err();
                assert!(error.to_string().contains("default_tempo"));
            }
            #[test]
            fn section_kinds_source_ids_and_equal_start_order_preserve_existing_destination_sections()
             {
                use synth_project_v2::{authoring::AllocationAuthority, transport::Section};
                let (mut data, assets) = canonical_fixture::fixture();
                let authority = AllocationAuthority::open(data.allocation.clone());
                let mut batch = authority.begin();
                let id: synth_project_v2::identity::SectionId = batch.allocate().unwrap();
                let existing:Section=serde_json::from_value(json!({"id":id,"name":"Existing section","kind":"custom","start":0,"length":17,"color":[1,2,3,4]})).unwrap();
                data.transport.sections.push(existing.clone());
                data.allocation = batch.candidate_snapshot(&authority).unwrap();
                let owner = OpenInstanceRegistry::new(OpenInstanceCount::new(1))
                    .open_with(data, assets, |b| {
                        b.fill(229);
                        Ok(())
                    })
                    .unwrap();
                let kinds = [
                    "intro",
                    "verse",
                    "pre_chorus",
                    "chorus",
                    "bridge",
                    "break",
                    "solo",
                    "outro",
                    "custom",
                ];
                let mut raw = header();
                raw["sections"] = json!(
                    kinds
                        .iter()
                        .enumerate()
                        .map(|(i, kind)| section(
                            if i == 8 {
                                u32::MAX
                            } else {
                                u32::try_from(i).unwrap()
                            },
                            0,
                            kind
                        ))
                        .collect::<Vec<_>>()
                );
                let old = old_song(&raw);
                let p = plan(
                    &owner,
                    raw.clone(),
                    LegacySongTempoInterpretation::RequireV1Timing,
                )
                .unwrap();
                let prepared = p.prepare(&owner, inputs(&p)).unwrap();
                let data = prepared.snapshot().candidate().data();
                assert_eq!(data.transport.sections[0], existing);
                assert_eq!(data.transport.sections.len(), 10);
                for (binding, old) in p.report().sections().iter().zip(old.sections()) {
                    let native = data
                        .transport
                        .sections
                        .iter()
                        .find(|s| s.id == binding.section)
                        .unwrap();
                    assert_eq!(
                        serde_json::to_value(native.kind).unwrap(),
                        serde_json::to_value(old.kind).unwrap()
                    );
                    assert_eq!(
                        native.color.as_rgba(),
                        [old.color.red, old.color.green, old.color.blue, 255]
                    );
                    assert_eq!(native.name, old.name);
                    assert_ne!(native.id, id);
                }
                let mut reversed = raw;
                reversed["sections"].as_array_mut().unwrap().reverse();
                let q = plan(
                    &owner,
                    reversed,
                    LegacySongTempoInterpretation::RequireV1Timing,
                )
                .unwrap();
                let other = q.prepare(&owner, inputs(&q)).unwrap();
                for binding in p.report().sections() {
                    assert_eq!(
                        binding.section,
                        q.report()
                            .sections()
                            .iter()
                            .find(|b| b.source == binding.source)
                            .unwrap()
                            .section
                    );
                }
                assert_eq!(
                    prepared.snapshot().candidate().data().allocation,
                    other.snapshot().candidate().data().allocation
                );
                assert_ne!(
                    data.transport.sections[1].id,
                    other.snapshot().candidate().data().transport.sections[1].id
                );
            }
            #[test]
            fn exact_u64_ticks_and_source_f32_tempo_promotion_are_retained_before_clock_admission()
            {
                let owner = owner();
                let mut raw = header();
                raw["default_tempo"] = json!(0.1);
                raw["tempo_changes"] = json!([{"tick":9007199254740993_u64,"bpm":177.123456789}]);
                raw["time_signature_changes"] =
                    json!([{"tick":u64::MAX-1,"signature":{"numerator":255,"denominator":7}}]);
                raw["sections"] = json!([{"id":u32::MAX,"name":"Large ticks","kind":"custom","start":u64::MAX-960,"length":960,"color":{"red":0,"green":128,"blue":255}}]);
                let old = old_song(&raw);
                let p = plan(&owner, raw, LegacySongTempoInterpretation::RequireV1Timing).unwrap();
                let prepared = p.prepare(&owner, inputs(&p)).unwrap();
                let data = prepared.snapshot().candidate().data();
                assert_eq!(
                    data.transport.default_tempo.as_f64(),
                    f64::from(old.default_tempo.as_f32())
                );
                assert_eq!(
                    data.transport.tempo_changes[0].at.as_u64(),
                    9007199254740993
                );
                assert_eq!(
                    data.transport.tempo_changes[0].bpm.as_f64(),
                    f64::from(old.tempo_changes()[0].bpm.as_f32())
                );
                assert_eq!(data.transport.meter_changes[0].at.as_u64(), u64::MAX - 1);
                assert_eq!(data.transport.sections[0].start.as_u64(), u64::MAX - 960);
                assert!(matches!(
                    prepared
                        .snapshot()
                        .candidate()
                        .prepare_project_note_clock(NoteClockSegmentCount::new(64)),
                    Err(synth_project_v2::note_clock::NoteClockError::Position { .. })
                ));
            }
            #[test]
            fn metadata_clock_grid_and_fresh_sections_publish_together_and_copy_independently() {
                let mut owner = owner();
                let before = owner.snapshot();
                let mut raw = header();
                raw["description"] = json!("Exact authored intent\n<script>inert</script>");
                raw["project_author"] = json!({"name":"Structured project credit","website":"https://example.invalid/credit"});
                raw["default_tempo"] = json!(97.25);
                raw["default_time_signature"] = json!({"numerator":7,"denominator":8});
                raw["row_resolution"] = json!({"rows":128,"ticks_per_row":1});
                raw["tempo_changes"] = json!([{"tick":960,"bpm":181.5}]);
                raw["time_signature_changes"] =
                    json!([{"tick":1920,"signature":{"numerator":5,"denominator":16}}]);
                raw["transport_loop"] = json!({"start":240,"end":3840,"enabled":false});
                raw["sections"] = json!([
                    section(u32::MAX, 960, "outro"),
                    section(0, 0, "intro"),
                    section(41, 0, "chorus")
                ]);
                let old = old_song(&raw);
                let p = plan(
                    &owner,
                    raw.clone(),
                    LegacySongTempoInterpretation::RequireV1Timing,
                )
                .unwrap();
                let prepared = p.prepare(&owner, inputs(&p)).unwrap();
                let data = prepared.snapshot().candidate().data();
                assert_eq!(owner.snapshot().document().data(), before.document().data());
                assert_eq!(owner.snapshot().revision(), before.revision());
                assert_eq!(data.metadata.name, old.name);
                assert_eq!(data.metadata.description, old.description);
                assert_eq!(data.metadata.song_author, old.author);
                assert_eq!(
                    data.metadata.author.as_ref().unwrap().name,
                    "Structured project credit"
                );
                assert_eq!(data.metadata.author.as_ref().unwrap().email, "");
                assert_eq!(
                    data.transport.default_tempo.as_f64(),
                    f64::from(old.default_tempo.as_f32())
                );
                assert_eq!(data.transport.default_meter.numerator.as_u16(), 7);
                assert_eq!(data.editor.row_grid.rows.as_u32(), 128);
                assert_eq!(data.editor.row_grid.ticks_per_row.as_u64(), 1);
                assert_eq!(
                    data.transport
                        .sections
                        .iter()
                        .map(|s| s.kind)
                        .collect::<Vec<_>>(),
                    [
                        synth_project_v2::transport::SectionKind::Intro,
                        synth_project_v2::transport::SectionKind::Chorus,
                        synth_project_v2::transport::SectionKind::Outro
                    ]
                );
                assert_eq!(
                    p.report()
                        .sections()
                        .iter()
                        .map(|b| b.source.get())
                        .collect::<Vec<_>>(),
                    [u32::MAX, 0, 41]
                );
                assert!(p.report().sections()[0].section > p.report().sections()[1].section);
                for binding in p.report().sections() {
                    let native = data
                        .transport
                        .sections
                        .iter()
                        .find(|s| s.id == binding.section)
                        .unwrap();
                    let original: &serde_json::Value = &raw["sections"][binding.source_index.get()];
                    assert_eq!(native.name, original["name"].as_str().unwrap());
                    assert_eq!(native.color.as_rgba(), [13, 17, 19, 255]);
                    assert_eq!(native.start.as_u64(), original["start"].as_u64().unwrap());
                }
                assert_eq!(
                    prepared.report().timing(),
                    LegacySongTimingDisposition::StepOrTrailingRamp
                );
                assert!(
                    prepared
                        .report()
                        .fields()
                        .iter()
                        .any(|r| r.field() == "project_author.email"
                            && r.raw().is_none()
                            && r.disposition() == LegacySongFieldDisposition::Defaulted)
                );
                let (prepared, reports) = prepared.into_parts();
                assert_eq!(reports.song().source().raw(), raw.to_string());
                assert_eq!(reports.mixer().tracks().len(), 2);
                assert_eq!(reports.instruments().instruments().len(), 2);
                assert_eq!(reports.library().samples().len(), 1);
                assert_eq!(reports.graphs().len(), 7);
                let publication = owner.commit(prepared).unwrap();
                assert_eq!(publication.effect(), SnapshotEffect::Published);
                assert_eq!(
                    publication.snapshot().revision().ordinal().as_u64(),
                    before.revision().ordinal().as_u64() + 1
                );
                let text = serde_json::to_string(publication.snapshot().document()).unwrap();
                let restored = ProjectDocument::decode_json(
                    &text,
                    publication.snapshot().assets(),
                    CanonicalJsonLimits {
                        bytes: CanonicalJsonBytes::new(text.len()),
                        depth: CanonicalJsonDepth::MAX,
                    },
                )
                .unwrap();
                assert_eq!(restored.data(), publication.snapshot().document().data());
                let copied = independent_copy(publication.snapshot().clone());
                let copy = copied.snapshot();
                assert_eq!(copy.document().data().metadata, restored.data().metadata);
                assert_eq!(
                    copy.document().data().transport.default_tempo,
                    restored.data().transport.default_tempo
                );
                assert_eq!(
                    copy.document().data().transport.tempo_changes,
                    restored.data().transport.tempo_changes
                );
                assert_eq!(
                    copy.document().data().transport.meter_changes,
                    restored.data().transport.meter_changes
                );
                assert_eq!(
                    copy.document().data().transport.loop_region,
                    restored.data().transport.loop_region
                );
                assert_ne!(
                    copy.document().data().allocation.namespace(),
                    restored.data().allocation.namespace()
                );
                for (old, new) in restored
                    .data()
                    .transport
                    .sections
                    .iter()
                    .zip(&copy.document().data().transport.sections)
                {
                    assert_eq!(old.name, new.name);
                    assert_eq!(old.kind, new.kind);
                    assert_eq!(old.start, new.start);
                    assert_eq!(old.length, new.length);
                    assert_eq!(old.color, new.color);
                }
            }
            #[test]
            fn actual_step_and_trailing_ramp_times_agree_and_followed_ramp_requires_explicit_law() {
                let owner = owner();
                let before = owner.snapshot();
                let mut raw = header();
                raw["default_tempo"] = json!(135.5);
                raw["tempo_changes"] = json!([{"tick":960,"bpm":90.0},{"tick":1920,"bpm":180.0},{"tick":2880,"bpm":120.0,"ramp":true}]);
                let old = old_song(&raw);
                let p = plan(&owner, raw, LegacySongTempoInterpretation::RequireV1Timing).unwrap();
                let native = p.prepare(&owner, inputs(&p)).unwrap();
                for tick in [0, 1, 959, 960, 1001, 1919, 1920, 2879, 2880, 4000, 1000000] {
                    assert_eq!(
                        seconds(&native, tick).to_bits(),
                        old.tick_to_seconds(synth_sequencer::Tick(tick)).to_bits(),
                        "tick={tick}"
                    );
                }
                let mut ramp = header();
                ramp["tempo_changes"] =
                    json!([{"tick":0,"bpm":90.0,"ramp":true},{"tick":1920,"bpm":180.0}]);
                let old = old_song(&ramp);
                let error = plan(
                    &owner,
                    ramp.clone(),
                    LegacySongTempoInterpretation::RequireV1Timing,
                )
                .unwrap_err();
                assert!(
                    matches!(error,LegacySongError::TempoLaw{index,at} if index.get()==0&&at.as_u64()==0)
                );
                let p = plan(
                    &owner,
                    ramp,
                    LegacySongTempoInterpretation::UseAcceptedPeriodLaw,
                )
                .unwrap();
                let prepared = p.prepare(&owner, inputs(&p)).unwrap();
                assert_eq!(
                    prepared.report().timing(),
                    LegacySongTimingDisposition::AcceptedPeriodLaw
                );
                assert_eq!(prepared.report().changed_tempo_laws().len(), 1);
                assert!(
                    prepared
                        .report()
                        .fields()
                        .iter()
                        .any(|r| r.field() == "tempo_changes[0].ramp"
                            && r.authority() == Some("ADR-0049"))
                );
                assert_eq!(seconds(&prepared, 1920), 1.0);
                let legacy = old.tick_to_seconds(synth_sequencer::Tick(1920));
                assert!((legacy - 0.9241962407465937).abs() < 1e-12);
                assert!(seconds(&prepared, 1920) - legacy > 0.075);
                let mut flat = header();
                flat["tempo_changes"] =
                    json!([{"tick":0,"bpm":120.0,"ramp":true},{"tick":960,"bpm":120.0}]);
                assert!(matches!(
                    plan(
                        &owner,
                        flat.clone(),
                        LegacySongTempoInterpretation::RequireV1Timing
                    ),
                    Err(LegacySongError::TempoLaw { .. })
                ));
                let old = old_song(&flat);
                let q = plan(
                    &owner,
                    flat,
                    LegacySongTempoInterpretation::UseAcceptedPeriodLaw,
                )
                .unwrap();
                let flat = q.prepare(&owner, inputs(&q)).unwrap();
                assert_eq!(flat.report().changed_tempo_laws().len(), 1);
                assert_eq!(
                    seconds(&flat, 960),
                    old.tick_to_seconds(synth_sequencer::Tick(960))
                );
                assert_eq!(owner.snapshot().document().data(), before.document().data());
                assert_eq!(owner.snapshot().revision(), before.revision());
            }
            #[test]
            fn actual_serde_defaults_partial_credit_and_positive_raw_grid_bypass_constructor_floors()
             {
                let owner = owner();
                for credit in [
                    None,
                    Some(json!(null)),
                    Some(json!({})),
                    Some(json!({"email":"a@example.invalid"})),
                ] {
                    let mut raw = header();
                    if let Some(value) = credit {
                        raw["project_author"] = value;
                    }
                    let old = old_song(&raw);
                    let p = plan(
                        &owner,
                        raw.clone(),
                        LegacySongTempoInterpretation::RequireV1Timing,
                    )
                    .unwrap();
                    let prepared = p.prepare(&owner, inputs(&p)).unwrap();
                    let data = prepared.snapshot().candidate().data();
                    assert_eq!(
                        data.editor.row_grid.rows.as_u32(),
                        u32::from(old.row_resolution.rows.as_u16())
                    );
                    assert_eq!(
                        data.editor.row_grid.ticks_per_row.as_u64(),
                        u64::from(old.row_resolution.ticks_per_row.as_u32())
                    );
                    let old_author: Option<pertylizer::patch::Author> = raw
                        .get("project_author")
                        .map(|v| serde_json::from_value(v.clone()).unwrap())
                        .unwrap_or(None);
                    assert_eq!(
                        data.metadata
                            .author
                            .as_ref()
                            .map(|a| (&a.name, &a.email, &a.website, &a.license)),
                        old_author
                            .as_ref()
                            .map(|a| (&a.name, &a.email, &a.website, &a.license))
                    );
                    let row = prepared
                        .report()
                        .fields()
                        .iter()
                        .find(|r| r.field() == "project_author")
                        .unwrap();
                    assert_eq!(row.raw().is_some(), raw.get("project_author").is_some());
                }
                for ticks in [1_u16, 39, 40, 240, u16::MAX] {
                    let mut raw = header();
                    raw["row_resolution"] = json!({"rows":65535,"ticks_per_row":ticks});
                    let old = old_song(&raw);
                    assert_eq!(old.row_resolution.ticks_per_row.as_u32(), u32::from(ticks));
                    let p =
                        plan(&owner, raw, LegacySongTempoInterpretation::RequireV1Timing).unwrap();
                    let prepared = p.prepare(&owner, inputs(&p)).unwrap();
                    assert_eq!(
                        prepared
                            .snapshot()
                            .candidate()
                            .data()
                            .editor
                            .row_grid
                            .ticks_per_row
                            .as_u64(),
                        u64::from(ticks)
                    );
                }
                for raw in [
                    json!({"rows":0,"ticks_per_row":240}),
                    json!({"rows":64,"ticks_per_row":0}),
                ] {
                    let mut h = header();
                    h["row_resolution"] = raw;
                    let _old = old_song(&h);
                    assert!(
                        plan(&owner, h, LegacySongTempoInterpretation::RequireV1Timing).is_err()
                    );
                }
                for bpm in [0.0_f32, -1.0] {
                    let mut h = header();
                    h["default_tempo"] = json!(bpm);
                    assert_eq!(old_song(&h).default_tempo.as_f32(), 120.0);
                    let error = plan(&owner, h, LegacySongTempoInterpretation::RequireV1Timing)
                        .unwrap_err();
                    assert!(error.to_string().contains("nonpositive source tempo"));
                }
            }
            mod timeline_sources {
                use super::*;
                use synth_v1_import::authoring::copy::legacy_modules::library::instruments::mixer::song::timeline::*;
                fn source_limits() -> LegacyTimelineSourceLimits {
                    LegacyTimelineSourceLimits {
                        bytes: LegacyTimelineBytes::new(1_000_000),
                        patterns: LegacyPatternCount::new(64),
                        notes: LegacyNoteCount::new(256),
                        notes_per_pattern: LegacyNoteCount::new(64),
                        placements: LegacyArrangementCount::new(64),
                    }
                }
                fn source_note(id: u64, start: u32) -> serde_json::Value {
                    json!({"id":id,"start":start,"pitch":60,"velocity":0.75})
                }
                fn source_pattern(id: u32, notes: Vec<serde_json::Value>) -> serde_json::Value {
                    json!({"id":id,"name":"Same source name Ω","length":1920,"notes":notes,"automation":[],"next_note_id":100})
                }
                fn source_placement(pattern: u32, track: u16, start: u64) -> serde_json::Value {
                    json!({"pattern_id":pattern,"track_id":track,"start":start,"transpose":0.0,"gain":0.5})
                }
                fn source_timeline() -> serde_json::Value {
                    json!({"patterns":[source_pattern(900,vec![source_note(11,0),source_note(2,0)]),source_pattern(0,vec![source_note(2,17)])],"arrangement":[source_placement(900,60000,0),source_placement(900,60000,0),source_placement(0,0,960)]})
                }
                fn timeline_request(raw: &serde_json::Value) -> LegacyTimelineImportRequest {
                    LegacyTimelineImportRequest {
                        song: LegacySongImportRequest {
                            mixer: request(),
                            song: SavedLegacySong::parse(&header().to_string(), header_limits())
                                .unwrap(),
                            tempo: LegacySongTempoInterpretation::RequireV1Timing,
                        },
                        timeline: SavedLegacyTimeline::parse(&raw.to_string(), source_limits())
                            .unwrap(),
                    }
                }
                fn timeline_plan(
                    owner: &DocumentRevisionOwner,
                    raw: &serde_json::Value,
                ) -> Result<LegacyTimelineImportPlan, LegacyTimelineError> {
                    owner.plan_legacy_timeline_import(
                        timeline_request(raw),
                        LegacyMixerImportLimits {
                            instruments: limits(),
                            placements: LegacyPlacementJoinCount::new(64),
                        },
                    )
                }
                fn timeline_inputs(
                    p: &LegacyTimelineImportPlan,
                ) -> Vec<LegacyInstrumentGraphContext> {
                    inputs(p.song())
                }
                #[test]
                fn actual_v1_note_track_is_vestigial_for_placed_and_orphan_preview_events() {
                    use std::sync::Arc;
                    use synth_core::{InstrumentId, SampleCount, SampleRate};
                    use synth_sequencer::{
                        Duration, PatternTick, Pitch, SequencerEvent, SharedSong, Song, Tick,
                        Velocity,
                    };
                    let mut song = Song::new("Note track control");
                    let pattern = song.create_pattern(Duration(1920));
                    let _note = song.pattern_mut(pattern).unwrap().add_note(
                        PatternTick(0),
                        Pitch::MIDDLE_C,
                        Velocity::MF,
                    );
                    let placed = song.create_track("Actual placement context");
                    let alternate = song.create_track("Alternative source");
                    song.track_mut(placed).unwrap().instrument = InstrumentId::new(17);
                    song.track_mut(alternate).unwrap().instrument = InstrumentId::new(71);
                    song.place_pattern(pattern, placed, Tick(0));
                    let raw = serde_json::to_value(&song).unwrap();
                    for preview in [false, true] {
                        let mut expected = None;
                        for note_track in [
                            None,
                            Some(json!(null)),
                            Some(json!(placed)),
                            Some(json!(alternate)),
                            Some(json!(65535)),
                        ] {
                            let mut raw = raw.clone();
                            if preview {
                                raw["arrangement"] = json!([]);
                            }
                            if let Some(track) = note_track {
                                raw["patterns"][0]["notes"][0]["track"] = track;
                            } else {
                                let _removed = raw["patterns"][0]["notes"][0]
                                    .as_object_mut()
                                    .unwrap()
                                    .remove("track");
                            }
                            let song: Song = serde_json::from_value(raw).unwrap();
                            let mut sequencer = synth_engine::SequencerEngine::with_song(
                                Arc::new(SharedSong::new(song)),
                                SampleRate::DVD_QUALITY,
                            );
                            if preview {
                                sequencer
                                    .set_preview_pattern(Some((pattern, InstrumentId::new(91))));
                            }
                            sequencer.play();
                            let mut events = Vec::new();
                            sequencer.process(SampleCount::new(48000), &mut events);
                            assert!(events.iter().any(|e|matches!(e,SequencerEvent::NoteOn{instrument,track,..} if *instrument==InstrumentId::new(if preview{91}else{17}) && *track==if preview{None}else{Some(placed)})));
                            let events = serde_json::to_value(events).unwrap();
                            if let Some(expected) = &expected {
                                assert_eq!(&events, expected);
                            } else {
                                expected = Some(events);
                            }
                        }
                    }
                }
                #[test]
                fn captured_scoped_ids_note_order_duplicate_placements_and_lanes_publish_atomically()
                 {
                    let mut owner = owner();
                    let before = owner.snapshot();
                    let mut raw = source_timeline();
                    raw["patterns"][0]["notes"][0]["lane"] = json!(255);
                    raw["patterns"][0]["notes"][0]["track"] = json!(65535);
                    let p = timeline_plan(&owner, &raw).unwrap();
                    assert_eq!(p.report().patterns().len(), 2);
                    assert_eq!(p.report().notes().len(), 3);
                    assert_eq!(p.report().placements().len(), 3);
                    let prep = p.prepare(&owner, timeline_inputs(&p)).unwrap();
                    assert_eq!(owner.snapshot().document().data(), before.document().data());
                    let (snapshot, receipts) = prep.into_parts();
                    let _published = owner.commit(snapshot).unwrap();
                    let after = owner.snapshot();
                    let data = after.document().data();
                    let report = receipts.timeline();
                    let bind = report
                        .patterns()
                        .iter()
                        .find(|b| b.source == LegacyPatternKey::new(900))
                        .unwrap();
                    let pattern = data.patterns.iter().find(|x| x.id == bind.pattern).unwrap();
                    let first = report
                        .notes()
                        .iter()
                        .find(|b| {
                            b.source
                                == LegacyScopedNoteKey {
                                    pattern: bind.source,
                                    note: LegacyLocalNoteKey::new(11),
                                }
                        })
                        .unwrap()
                        .note;
                    assert_eq!(pattern.note_order[0], first);
                    assert_eq!(
                        data.editor
                            .note_lanes
                            .iter()
                            .find(|l| l.note == first)
                            .unwrap()
                            .lane
                            .as_u8(),
                        255
                    );
                    let others: Vec<_> = report
                        .notes()
                        .iter()
                        .filter(|b| b.source.note == LegacyLocalNoteKey::new(2))
                        .collect();
                    assert_eq!(others.len(), 2);
                    assert_ne!(others[0].note, others[1].note);
                    assert_ne!(
                        report.placements()[0].placement,
                        report.placements()[1].placement
                    );
                    assert!(report.fields().iter().any(|f| f.disposition()
                        == LegacyTimelineDisposition::RemovedVestigial
                        && f.raw() == Some("65535")
                        && f.projected() == "null"));
                    assert_eq!(receipts.song().mixer().tracks().len(), 2);
                    use synth_project_v2::{
                        document::ProjectDocument,
                        json::{CanonicalJsonBytes, CanonicalJsonDepth, CanonicalJsonLimits},
                    };
                    let text = serde_json::to_string(data).unwrap();
                    let decoded = ProjectDocument::decode_json(
                        &text,
                        after.assets(),
                        CanonicalJsonLimits {
                            bytes: CanonicalJsonBytes::new(text.len()),
                            depth: CanonicalJsonDepth::MAX,
                        },
                    )
                    .unwrap();
                    assert_eq!(decoded.data(), data);
                }
                fn attempt(
                    owner: &DocumentRevisionOwner,
                    raw: &serde_json::Value,
                    limits: LegacyTimelineSourceLimits,
                ) -> Result<PreparedLegacyTimelineImport, LegacyTimelineError> {
                    let mut req = timeline_request(&source_timeline());
                    req.timeline = SavedLegacyTimeline::parse(&raw.to_string(), limits)?;
                    let p = owner.plan_legacy_timeline_import(
                        req,
                        LegacyMixerImportLimits {
                            instruments: super::super::limits(),
                            placements: LegacyPlacementJoinCount::new(64),
                        },
                    )?;
                    p.prepare(owner, timeline_inputs(&p))
                }
                #[test]
                fn actual_v1_defaults_units_and_all_nested_note_variants_have_explicit_projection()
                {
                    let owner = owner();
                    for (interp, from) in [
                        ("Continuous", json!({"Semitones":-7.25})),
                        ("Stepped", json!({"Pitch":127})),
                    ] {
                        for shape in ["Sine", "Triangle", "Square", "Saw"] {
                            for (spacing, dynamics, placement) in [
                                ("Even", "Flat", "LeadIn"),
                                ("Accelerate", "Crescendo", "OnBeat"),
                                ("Decelerate", "Decrescendo", "LeadIn"),
                            ] {
                                let mut raw = source_timeline();
                                let n = &mut raw["patterns"][0]["notes"][0];
                                n["duration"] = json!(0);
                                n["velocity"] = json!(1.5);
                                n["legato"] = json!(true);
                                n["glide"] = json!({"from":from,"time":17.25,"interp":interp});
                                n["expression"] = json!({"vibrato":{"depth":2.25,"rate":0.0,"delay":3.5,"shape":shape},"accent":2.5,"gate":-0.5,"ghost":true,"probability":1.5});
                                n["ornament"] = json!({"count":255,"spacing":0,"spacing_curve":spacing,"dynamics":dynamics,"placement":placement,"pitch_offset":-1.5,"grace_gate":1.5});
                                let old: synth_sequencer::Pattern =
                                    serde_json::from_value(raw["patterns"][0].clone()).unwrap();
                                let old = &old.notes()[0];
                                let p = timeline_plan(&owner, &raw).unwrap();
                                let prepared = p.prepare(&owner, timeline_inputs(&p)).unwrap();
                                let id = p
                                    .report()
                                    .notes()
                                    .iter()
                                    .find(|b| {
                                        b.source.pattern == LegacyPatternKey::new(900)
                                            && b.source.note == LegacyLocalNoteKey::new(11)
                                    })
                                    .unwrap()
                                    .note;
                                let note = prepared
                                    .snapshot()
                                    .candidate()
                                    .data()
                                    .patterns
                                    .iter()
                                    .flat_map(|p| &p.notes)
                                    .find(|n| n.id == id)
                                    .unwrap();
                                assert_eq!(
                                    note.velocity.as_unit().as_normalized().as_f32(),
                                    old.velocity.as_f32()
                                );
                                assert_eq!(note.duration.unwrap().as_u64(), 0);
                                assert!(note.legato);
                                let expr = note.expression.as_ref().unwrap();
                                let old_expr = old.expression.unwrap();
                                assert_eq!(
                                    expr.gate.unwrap().as_normalized().as_f32(),
                                    old_expr.gate.unwrap().as_f32()
                                );
                                assert_eq!(
                                    expr.probability.unwrap().as_normalized().as_f32(),
                                    old_expr.probability.unwrap().as_f32()
                                );
                                assert_eq!(
                                    expr.vibrato.as_ref().unwrap().rate.as_hertz().as_f32(),
                                    0.0
                                );
                                assert_eq!(note.ornament.as_ref().unwrap().count.as_u32(), 255);
                                assert_eq!(note.ornament.as_ref().unwrap().spacing.as_u64(), 0);
                                assert_eq!(
                                    note.ornament
                                        .as_ref()
                                        .unwrap()
                                        .grace_gate
                                        .as_normalized()
                                        .as_f32(),
                                    old.ornament.unwrap().grace_gate.as_f32()
                                );
                            }
                        }
                    }
                    let mut raw = source_timeline();
                    raw["patterns"][0]["notes"][0]["ornament"] = json!({});
                    raw["patterns"][0]["notes"][0]["expression"] = json!({});
                    let old: synth_sequencer::Pattern =
                        serde_json::from_value(raw["patterns"][0].clone()).unwrap();
                    let expected_ornament = synth_sequencer::Ornament {
                        dynamics: synth_sequencer::OrnamentDynamics::Flat,
                        ..synth_sequencer::Ornament::default()
                    };
                    assert_eq!(old.notes()[0].ornament.unwrap(), expected_ornament);
                    assert!(old.notes()[0].expression.unwrap().normalized().is_none());
                    let p = timeline_plan(&owner, &raw).unwrap();
                    let prepared = p.prepare(&owner, timeline_inputs(&p)).unwrap();
                    let note = prepared
                        .snapshot()
                        .candidate()
                        .data()
                        .patterns
                        .iter()
                        .flat_map(|p| &p.notes)
                        .find(|n| n.ornament.is_some())
                        .unwrap();
                    assert!(note.expression.is_none());
                    assert_eq!(note.ornament.as_ref().unwrap().count.as_u32(), 2);
                    assert_eq!(note.ornament.as_ref().unwrap().spacing.as_u64(), 120);
                    assert_eq!(
                        note.ornament.as_ref().unwrap().dynamics,
                        synth_project_v2::notes::OrnamentDynamics::Flat
                    );
                    assert!(p.report().fields().iter().any(|f| f.disposition()
                        == LegacyTimelineDisposition::NormalizedEmptyExpression
                        && f.raw() == Some("{}")));
                    for count in [0, 1] {
                        raw["patterns"][0]["notes"][0]["ornament"] =
                            json!({"count":count,"spacing":0});
                        let prepared = attempt(&owner, &raw, source_limits()).unwrap();
                        let o = prepared
                            .snapshot()
                            .candidate()
                            .data()
                            .patterns
                            .iter()
                            .flat_map(|p| &p.notes)
                            .find_map(|n| n.ornament.as_ref())
                            .unwrap();
                        assert_eq!(o.count.as_u32(), count);
                        assert_eq!(o.spacing.as_u64(), 0);
                    }
                }
                #[test]
                fn source_shapes_caps_and_invalid_or_unjoined_content_refuse_without_publication() {
                    let owner = owner();
                    let before = owner.snapshot();
                    let raw = source_timeline();
                    let text = raw.to_string();
                    let mut limits = source_limits();
                    limits.bytes = LegacyTimelineBytes::new(text.len());
                    assert!(SavedLegacyTimeline::parse(&text, limits).is_ok());
                    limits.bytes = LegacyTimelineBytes::new(text.len() - 1);
                    assert!(SavedLegacyTimeline::parse(&text, limits).is_err());
                    for (p, n, np, a) in [
                        (1, 256, 64, 64),
                        (64, 2, 64, 64),
                        (64, 256, 1, 64),
                        (64, 256, 64, 2),
                    ] {
                        let mut limits = source_limits();
                        limits.patterns = LegacyPatternCount::new(p);
                        limits.notes = LegacyNoteCount::new(n);
                        limits.notes_per_pattern = LegacyNoteCount::new(np);
                        limits.placements = LegacyArrangementCount::new(a);
                        assert!(SavedLegacyTimeline::parse(&text, limits).is_err());
                    }
                    let mut exact = source_limits();
                    exact.patterns = LegacyPatternCount::new(2);
                    exact.notes = LegacyNoteCount::new(3);
                    exact.notes_per_pattern = LegacyNoteCount::new(2);
                    exact.placements = LegacyArrangementCount::new(3);
                    assert!(SavedLegacyTimeline::parse(&text, exact).is_ok());
                    for (pointer, value) in [
                        ("/patterns/0/unknown", json!(true)),
                        ("/patterns/0/length", json!(0)),
                        ("/patterns/0/next_note_id", json!(11)),
                        ("/patterns/0/next_note_id", json!(u64::MAX)),
                        ("/patterns/0/automation", json!([{}])),
                        ("/patterns/0/processors", json!([{}])),
                        ("/patterns/0/note_graph", json!(0)),
                        ("/patterns/0/notes/0/note_graph", json!(0)),
                        ("/patterns/0/notes/0/pitch", json!(128)),
                        ("/patterns/0/notes/0/track", json!(65536)),
                        ("/patterns/0/notes/0/lane", json!(256)),
                        (
                            "/patterns/0/notes/0/glide",
                            json!({"from":{"Pitch":60},"time":-1.0,"interp":"Continuous"}),
                        ),
                        (
                            "/patterns/0/notes/0/glide",
                            json!({"from":{"Pitch":60},"time":1.0,"interp":"wrong"}),
                        ),
                        ("/patterns/0/notes/0/expression", json!({"accent":-1.0})),
                        (
                            "/patterns/0/notes/0/expression",
                            json!({"gate":null,"typo":true}),
                        ),
                        ("/patterns/0/notes/0/ornament", json!({"count":256})),
                        ("/patterns/0/notes/0/ornament", json!({"typo":true})),
                        ("/arrangement/0/track_id", json!(7)),
                        ("/arrangement/0/pattern_id", json!(7)),
                        ("/arrangement/0/gain", json!(-1.0)),
                        ("/arrangement/0/start", json!(u64::MAX)),
                        ("/arrangement/0/loop_mode", json!("wrong")),
                    ] {
                        let mut bad = raw.clone();
                        let (parent, key) = pointer.rsplit_once('/').unwrap();
                        let _previous = bad
                            .pointer_mut(parent)
                            .unwrap()
                            .as_object_mut()
                            .unwrap()
                            .insert(key.to_owned(), value.clone());
                        assert_eq!(
                            bad.pointer(pointer),
                            Some(&value),
                            "mutated intended field: {pointer}"
                        );
                        assert!(
                            attempt(&owner, &bad, source_limits()).is_err(),
                            "{pointer}: {bad}"
                        );
                    }
                    for key in [
                        "id",
                        "name",
                        "length",
                        "notes",
                        "automation",
                        "next_note_id",
                    ] {
                        let mut bad = raw.clone();
                        let _removed = bad["patterns"][0].as_object_mut().unwrap().remove(key);
                        assert!(attempt(&owner, &bad, source_limits()).is_err(), "{key}");
                    }
                    let mut bad = raw.clone();
                    bad["patterns"][1]["id"] = bad["patterns"][0]["id"].clone();
                    assert!(attempt(&owner, &bad, source_limits()).is_err());
                    let mut bad = raw.clone();
                    bad["patterns"][0]["notes"][1]["id"] =
                        bad["patterns"][0]["notes"][0]["id"].clone();
                    assert!(attempt(&owner, &bad, source_limits()).is_err());
                    let duplicate = text.replacen("\"pitch\":60", "\"pitch\":60,\"pitch\":61", 1);
                    assert!(SavedLegacyTimeline::parse(&duplicate, source_limits()).is_err());
                    let nonfinite = text.replacen("\"velocity\":0.75", "\"velocity\":1e1000", 1);
                    let mut req = timeline_request(&raw);
                    req.timeline = SavedLegacyTimeline::parse(&nonfinite, source_limits()).unwrap();
                    let plan = owner.plan_legacy_timeline_import(
                        req,
                        LegacyMixerImportLimits {
                            instruments: super::super::limits(),
                            placements: LegacyPlacementJoinCount::new(64),
                        },
                    );
                    assert!(plan.is_err());
                    assert_eq!(owner.snapshot().document().data(), before.document().data());
                    assert_eq!(owner.snapshot().revision(), before.revision());
                }
                #[test]
                fn reordering_sources_preserves_fresh_maps_and_authored_ties_but_never_coalesces_placements()
                 {
                    let owner = owner();
                    let raw = source_timeline();
                    let a = timeline_plan(&owner, &raw).unwrap();
                    let mut changed = raw.clone();
                    changed["patterns"].as_array_mut().unwrap().reverse();
                    changed["patterns"][1]["notes"]
                        .as_array_mut()
                        .unwrap()
                        .reverse();
                    let b = timeline_plan(&owner, &changed).unwrap();
                    for bind in a.report().patterns() {
                        assert_eq!(
                            bind.pattern,
                            b.report()
                                .patterns()
                                .iter()
                                .find(|x| x.source == bind.source)
                                .unwrap()
                                .pattern
                        );
                    }
                    for bind in a.report().notes() {
                        assert_eq!(
                            bind.note,
                            b.report()
                                .notes()
                                .iter()
                                .find(|x| x.source == bind.source)
                                .unwrap()
                                .note
                        );
                    }
                    let a = a.prepare(&owner, timeline_inputs(&a)).unwrap();
                    let b = b.prepare(&owner, timeline_inputs(&b)).unwrap();
                    let id = b
                        .report()
                        .patterns()
                        .iter()
                        .find(|p| p.source == LegacyPatternKey::new(900))
                        .unwrap()
                        .pattern;
                    let pa = a
                        .snapshot()
                        .candidate()
                        .data()
                        .patterns
                        .iter()
                        .find(|p| p.id == id)
                        .unwrap();
                    let pb = b
                        .snapshot()
                        .candidate()
                        .data()
                        .patterns
                        .iter()
                        .find(|p| p.id == id)
                        .unwrap();
                    assert_eq!(pa.notes, pb.notes);
                    assert_eq!(
                        pa.note_order.iter().rev().copied().collect::<Vec<_>>(),
                        pb.note_order
                    );
                    assert_eq!(a.report().placements().len(), 3);
                    assert_ne!(
                        a.report().placements()[0].placement,
                        a.report().placements()[1].placement
                    );
                    let mut large = raw;
                    large["patterns"][0]["id"] = json!(u32::MAX);
                    large["patterns"][0]["next_note_id"] = json!(u64::MAX - 1);
                    large["patterns"][0]["notes"][0]["id"] = json!(u64::MAX - 2);
                    large["patterns"][0]["notes"][0]["start"] = json!(u32::MAX);
                    large["patterns"][0]["notes"][0]["duration"] = json!(u32::MAX);
                    large["arrangement"][0]["pattern_id"] = json!(u32::MAX);
                    large["arrangement"][1]["pattern_id"] = json!(u32::MAX);
                    assert!(attempt(&owner, &large, source_limits()).is_ok());
                }
                #[test]
                fn foreign_stale_late_failures_and_allocation_budget_preserve_real_owner() {
                    let mut owner = owner();
                    let raw = source_timeline();
                    let before = owner.snapshot();
                    let p = timeline_plan(&owner, &raw).unwrap();
                    let mut bad = timeline_inputs(&p);
                    bad.last_mut().unwrap().effective.clear();
                    assert!(p.prepare(&owner, bad).is_err());
                    let foreign = super::super::super::owner();
                    assert!(p.prepare(&foreign, timeline_inputs(&p)).is_err());
                    let prepared = p.prepare(&owner, timeline_inputs(&p)).unwrap();
                    let floor = |d: &synth_project_v2::document::ProjectCandidate| {
                        d.allocation.high_water().as_u64()
                    };
                    let demand = floor(prepared.snapshot().candidate().data())
                        - floor(before.document().data());
                    for remaining in 0..=demand {
                        let mut probe = super::super::super::owner();
                        let snap = probe.snapshot();
                        let mut data = snap.document().candidate();
                        let mut allocation = serde_json::to_value(&data.allocation).unwrap();
                        allocation["high_water"] = json!((u64::MAX - remaining).to_string());
                        data.allocation = serde_json::from_value(allocation).unwrap();
                        let edit = probe
                            .prepare(snap.revision().expected(), data, snap.assets().clone())
                            .unwrap();
                        let _published = probe.commit(edit).unwrap();
                        let before = probe.snapshot();
                        let result = attempt(&probe, &raw, source_limits());
                        assert_eq!(
                            result.is_ok(),
                            remaining == demand,
                            "remaining={remaining} demand={demand}: {result:?}"
                        );
                        assert_eq!(probe.snapshot().document().data(), before.document().data());
                    }
                    let mut data = before.document().candidate();
                    data.metadata.name = "Intervening source edit".into();
                    let edit = owner
                        .prepare(before.revision().expected(), data, before.assets().clone())
                        .unwrap();
                    let _published = owner.commit(edit).unwrap();
                    let after = owner.snapshot();
                    assert!(p.prepare(&owner, timeline_inputs(&p)).is_err());
                    assert!(owner.commit(prepared.into_parts().0).is_err());
                    assert_eq!(owner.snapshot().document().data(), after.document().data());
                }
                #[test]
                fn central_independent_copy_preserves_timeline_and_remaps_every_owned_identity() {
                    let mut owner = owner();
                    let p = timeline_plan(&owner, &source_timeline()).unwrap();
                    let prep = p.prepare(&owner, timeline_inputs(&p)).unwrap();
                    let _published = owner.commit(prep.into_parts().0).unwrap();
                    let source = owner.snapshot();
                    let copied = independent_copy(source.clone());
                    let after = copied.snapshot();
                    assert_ne!(
                        source.document().data().allocation.namespace(),
                        after.document().data().allocation.namespace()
                    );
                    assert_eq!(
                        source.document().data().patterns.len(),
                        after.document().data().patterns.len()
                    );
                    assert_eq!(
                        source.document().data().placements.len(),
                        after.document().data().placements.len()
                    );
                    assert_eq!(
                        source.document().data().editor.note_lanes.len(),
                        after.document().data().editor.note_lanes.len()
                    );
                    for pattern in &source.document().data().patterns {
                        let other = after
                            .document()
                            .data()
                            .patterns
                            .iter()
                            .find(|p| {
                                p.name == pattern.name && p.notes.len() == pattern.notes.len()
                            })
                            .unwrap();
                        assert_eq!(pattern.length, other.length);
                        assert_eq!(
                            pattern.notes.iter().map(|n| n.start).collect::<Vec<_>>(),
                            other.notes.iter().map(|n| n.start).collect::<Vec<_>>()
                        );
                        assert_eq!(pattern.note_order.len(), other.note_order.len());
                    }
                }

                #[test]
                fn source_duration_hidden_notes_loop_modes_and_required_fields_remain_distinct() {
                    let owner = owner();
                    for mode in ["clip", "repeat"] {
                        for override_length in [None, Some(0), Some(3840)] {
                            let mut raw = source_timeline();
                            raw["patterns"][0]["notes"][0]["start"] = json!(u32::MAX);
                            raw["patterns"][0]["notes"][0]["duration"] = json!(0);
                            raw["patterns"][0]["notes"][1]["duration"] = json!(null);
                            raw["arrangement"][0]["loop_mode"] = json!(mode);
                            if let Some(length) = override_length {
                                raw["arrangement"][0]["length_override"] = json!(length);
                            }
                            let old: synth_sequencer::PatternPlacement =
                                serde_json::from_value(raw["arrangement"][0].clone()).unwrap();
                            assert_eq!(old.length_override.map(|d| d.0), override_length);
                            let p = timeline_plan(&owner, &raw).unwrap();
                            let prep = p.prepare(&owner, timeline_inputs(&p)).unwrap();
                            let binding = p.report().placements()[0];
                            let placed = prep
                                .snapshot()
                                .candidate()
                                .data()
                                .placements
                                .iter()
                                .find(|x| x.id() == binding.placement)
                                .unwrap();
                            let synth_project_v2::timeline::Placement::Pattern(placed) = placed
                            else {
                                panic!("pattern")
                            };
                            assert_eq!(
                                placed.length_override.map(|d| d.as_u64()),
                                override_length.map(u64::from)
                            );
                            assert_eq!(
                                serde_json::to_value(placed.loop_mode).unwrap(),
                                json!(mode.to_ascii_lowercase())
                            );
                            let pattern = prep
                                .snapshot()
                                .candidate()
                                .data()
                                .patterns
                                .iter()
                                .find(|p| p.id == binding.pattern)
                                .unwrap();
                            let first = pattern
                                .notes
                                .iter()
                                .find(|n| n.start.as_u64() == u64::from(u32::MAX))
                                .unwrap();
                            assert_eq!(first.duration.unwrap().as_u64(), 0);
                            assert!(pattern.notes.iter().any(|n| n.duration.is_none()));
                        }
                    }
                    for key in ["id", "start", "pitch", "velocity"] {
                        let mut raw = source_timeline();
                        let _removed = raw["patterns"][0]["notes"][0]
                            .as_object_mut()
                            .unwrap()
                            .remove(key);
                        assert!(
                            attempt(&owner, &raw, source_limits()).is_err(),
                            "note.{key}"
                        );
                    }
                    for key in ["pattern_id", "track_id", "start", "transpose", "gain"] {
                        let mut raw = source_timeline();
                        let _removed = raw["arrangement"][0].as_object_mut().unwrap().remove(key);
                        assert!(
                            attempt(&owner, &raw, source_limits()).is_err(),
                            "placement.{key}"
                        );
                    }
                }

                #[test]
                fn raw_scalar_midpoints_match_real_v1_headers_clock_mixer_and_full_note_fields() {
                    let lexeme = "0.5000000298023224";
                    let owner = owner();
                    let mut req = timeline_request(&source_timeline());
                    let mut row = instrument(0, true);
                    for key in [
                        "volume",
                        "pan",
                        "transpose",
                        "unison_detune",
                        "unison_spread",
                        "velocity_amp_sensitivity",
                        "velocity_filter_sensitivity",
                    ] {
                        row[key] = json!(0.5);
                    }
                    let row_text = row.to_string().replace("0.5", lexeme);
                    let old: pertylizer::patch::InstrumentState =
                        serde_json::from_str(&row_text).unwrap();
                    let text = format!("[{row_text},{}]", instrument(u64::MAX - 1, true));
                    req.song.mixer.instruments = SavedLegacyInstruments::parse(
                        &text,
                        LegacyInstrumentSourceLimits {
                            bytes: LegacyInstrumentBytes::new(1_000_000),
                            entries: LegacyInstrumentCount::new(2),
                        },
                    )
                    .unwrap();
                    let mut mix = raw();
                    mix["global"]["master_volume"] = json!(0.5);
                    let mix_text = mix.to_string().replace("0.5", lexeme);
                    let old_global: pertylizer::project::GlobalProjectState =
                        serde_json::from_str(&mix["global"].to_string().replace("0.5", lexeme))
                            .unwrap();
                    req.song.mixer.mixer = SavedLegacyMixer::parse(
                        &mix_text,
                        LegacyMixerSourceLimits {
                            bytes: LegacyMixerBytes::new(1_000_000),
                            tracks: LegacyTrackCount::new(64),
                            returns: LegacyReturnCount::new(64),
                            sends: LegacySendCount::new(64),
                            return_effects: LegacyReturnEffectCount::new(64),
                        },
                    )
                    .unwrap();
                    let mut song = header();
                    song["default_tempo"] = json!(0.5);
                    let song_text = song.to_string().replace("0.5", lexeme);
                    req.song.song = SavedLegacySong::parse(&song_text, header_limits()).unwrap();
                    let old_tempo: synth_core::Bpm = serde_json::from_str(lexeme).unwrap();
                    let mut raw = source_timeline();
                    let note = &mut raw["patterns"][0]["notes"][0];
                    note["velocity"] = json!(0.5);
                    note["glide"] =
                        json!({"from":{"Semitones":0.5},"time":0.5,"interp":"Continuous"});
                    note["expression"] = json!({"accent":0.5,"gate":0.5,"probability":0.5,"vibrato":{"depth":0.5,"rate":0.5,"delay":0.5,"shape":"Sine"}});
                    note["ornament"] = json!({"pitch_offset":0.5,"grace_gate":0.5});
                    let old_note: synth_sequencer::Note =
                        serde_json::from_str(&note.to_string().replace("0.5", lexeme)).unwrap();
                    let old_placement: synth_sequencer::PatternPlacement = serde_json::from_str(
                        &raw["arrangement"][0].to_string().replace("0.5", lexeme),
                    )
                    .unwrap();
                    req.timeline = SavedLegacyTimeline::parse(
                        &raw.to_string().replace("0.5", lexeme),
                        source_limits(),
                    )
                    .unwrap();
                    let p = owner
                        .plan_legacy_timeline_import(
                            req,
                            LegacyMixerImportLimits {
                                instruments: super::super::limits(),
                                placements: LegacyPlacementJoinCount::new(64),
                            },
                        )
                        .unwrap();
                    let prep = p.prepare(&owner, timeline_inputs(&p)).unwrap();
                    let data = prep.snapshot().candidate().data();
                    let instance = p
                        .song()
                        .mixer()
                        .instruments()
                        .instruments()
                        .iter()
                        .find(|i| i.binding().source() == synth_core::InstrumentId::FIRST)
                        .unwrap()
                        .binding()
                        .instance();
                    let imported = data.instruments.iter().find(|i| i.id == instance).unwrap();
                    assert_eq!(
                        imported.channel.mix.volume.as_normalized().as_f32(),
                        old.volume.as_f32()
                    );
                    assert_eq!(imported.channel.mix.pan.as_f32(), old.pan.as_f32());
                    assert_eq!(
                        imported.performance.transpose.as_semitones().as_f32(),
                        old.transpose.as_f32()
                    );
                    assert_eq!(
                        imported.performance.unison_detune.as_cents().as_f32(),
                        old.unison_detune.as_f32()
                    );
                    assert_eq!(
                        imported.performance.unison_spread.as_normalized().as_f32(),
                        old.unison_spread.as_f32()
                    );
                    assert_eq!(
                        data.master.volume.as_gain().as_f32(),
                        old_global.master_volume.as_f32()
                    );
                    assert_eq!(
                        data.transport.default_tempo.as_f64(),
                        f64::from(old_tempo.as_f32())
                    );
                    let id = p
                        .report()
                        .notes()
                        .iter()
                        .find(|n| {
                            n.source
                                == LegacyScopedNoteKey {
                                    pattern: LegacyPatternKey::new(900),
                                    note: LegacyLocalNoteKey::new(11),
                                }
                        })
                        .unwrap()
                        .note;
                    let n = data
                        .patterns
                        .iter()
                        .flat_map(|p| &p.notes)
                        .find(|n| n.id == id)
                        .unwrap();
                    assert_eq!(
                        n.velocity.as_unit().as_normalized().as_f32(),
                        old_note.velocity.as_f32()
                    );
                    let glide = n.glide.as_ref().unwrap();
                    let old_glide = old_note.glide.unwrap();
                    assert_eq!(
                        glide.time.as_milliseconds().as_f32(),
                        old_glide.time.as_f32()
                    );
                    let synth_project_v2::notes::GlideFrom::Semitones(from) = &glide.from else {
                        panic!()
                    };
                    let synth_sequencer::GlideFrom::Semitones(old_from) = old_glide.from else {
                        panic!()
                    };
                    assert_eq!(from.as_semitones().as_f32(), old_from.as_f32());
                    let e = n.expression.as_ref().unwrap();
                    let old_e = old_note.expression.unwrap();
                    assert_eq!(e.accent.unwrap().as_gain().as_f32(), old_e.accent.unwrap());
                    assert_eq!(
                        e.gate.unwrap().as_normalized().as_f32(),
                        old_e.gate.unwrap().as_f32()
                    );
                    assert_eq!(
                        e.probability.unwrap().as_normalized().as_f32(),
                        old_e.probability.unwrap().as_f32()
                    );
                    let vib = e.vibrato.as_ref().unwrap();
                    let old_v = old_e.vibrato.unwrap();
                    assert_eq!(vib.depth.as_semitones().as_f32(), old_v.depth.as_f32());
                    assert_eq!(vib.rate.as_hertz().as_f32(), old_v.rate.as_f32());
                    assert_eq!(vib.delay.as_milliseconds().as_f32(), old_v.delay.as_f32());
                    let ornament = n.ornament.as_ref().unwrap();
                    let old_o = old_note.ornament.unwrap();
                    assert_eq!(
                        ornament.pitch_offset.as_semitones().as_f32(),
                        old_o.pitch_offset.as_f32()
                    );
                    assert_eq!(
                        ornament.grace_gate.as_normalized().as_f32(),
                        old_o.grace_gate.as_f32()
                    );
                    let placed = p.report().placements()[0].placement;
                    let synth_project_v2::timeline::Placement::Pattern(placed) =
                        data.placements.iter().find(|p| p.id() == placed).unwrap()
                    else {
                        panic!()
                    };
                    assert_eq!(placed.gain.as_gain().as_f32(), old_placement.gain.as_f32());
                }

                mod note_pool_joins {
                    use super::*;
                    use synth_project_v2::{identity::PersistentId, note_grid::{GraphEdgeCapacity, GraphNodeCapacity, NoteGridAnalysisLimits, NoteGridOutput}, note_transforms::NoteTransformWork};
                    use synth_v1_import::{authoring::{saved_note_config::*, saved_note_pool::*}, authoring::copy::legacy_modules::library::instruments::mixer::song::timeline::note_pool::*};
                    fn config_limits() -> LegacyNoteConfigLimits {
                        LegacyNoteConfigLimits {
                            bytes: LegacyNoteConfigBytes::new(65536),
                            step_levels: LegacyNoteConfigEntries::new(128),
                            custom_offsets: LegacyNoteConfigEntries::new(16),
                        }
                    }
                    fn pool(raw: &serde_json::Value) -> SavedLegacyNotePool {
                        SavedLegacyNotePool::parse(
                            &raw.to_string(),
                            LegacyNotePoolLimits {
                                bytes: LegacyNotePoolBytes::new(1_000_000),
                                graphs: LegacyNotePoolGraphCount::new(32),
                                nodes: LegacyNotePoolNodeCount::new(256),
                                nodes_per_graph: LegacyNotePoolNodeCount::new(64),
                                edges: LegacyNotePoolEdgeCount::new(256),
                                edges_per_graph: LegacyNotePoolEdgeCount::new(128),
                                configuration: config_limits(),
                            },
                        )
                        .unwrap()
                    }
                    fn join_limits() -> LegacyNotePoolJoinLimits {
                        LegacyNotePoolJoinLimits {
                            mixer: LegacyMixerImportLimits {
                                instruments: limits(),
                                placements: LegacyPlacementJoinCount::new(64),
                            },
                            graph: NoteGridAnalysisLimits {
                                nodes: GraphNodeCapacity::try_from(64).unwrap(),
                                edges: GraphEdgeCapacity::try_from(128).unwrap(),
                            },
                            script_source_work: NoteTransformWork::new(65536),
                            racks: LegacyRetiredRackLimits {
                                stages: LegacyRetiredStageCount::new(128),
                                stages_per_pattern: LegacyRetiredStageCount::new(32),
                                configuration: config_limits(),
                            },
                        }
                    }
                    fn sources() -> (serde_json::Value, serde_json::Value) {
                        let mut raw = source_timeline();
                        raw["patterns"][0]["note_graph"] = json!(19);
                        raw["patterns"][0]["notes"][0]["note_graph"] = json!(0);
                        for pattern in raw["patterns"].as_array_mut().unwrap() {
                            pattern["processors"] = json!([{"ScaleQuantize":{"root":0,"mask":1}},{"Humanize":{"velocity":0.0,"gate":0.0}}]);
                        }
                        let pool = json!([{"id":19,"name":"Same source name","description":"pool","nodes":{"0":{"ProbabilityGate":{}}},"node_descriptions":{"0":"pooled gate"},"node_positions":{"0":{"x":-12.5,"y":47.25}}},{"id":0,"name":"Same source name","nodes":{"0":{"Processor":{"ScaleQuantize":{"root":2,"mask":1}}},"9":{"Processor":{"ScaleQuantize":{"root":2,"mask":1}}}},"connections":[{"from":0,"to":9,"port":"NoteStream","to_input":255}]}]);
                        (raw, pool)
                    }
                    fn plan(
                        owner: &DocumentRevisionOwner,
                        raw: &serde_json::Value,
                        pools: &serde_json::Value,
                    ) -> Result<LegacyNotePoolImportPlan, LegacyNotePoolJoinError>
                    {
                        owner.plan_legacy_note_pool_import(
                            LegacyNotePoolImportRequest {
                                timeline: timeline_request(raw),
                                pool: pool(pools),
                            },
                            join_limits(),
                        )
                    }
                    fn contexts(p: &LegacyNotePoolImportPlan) -> Vec<LegacyInstrumentGraphContext> {
                        super::super::super::inputs_with(p.graphs(), p.mixer(), p.instruments())
                    }
                    #[test]
                    fn pooled_and_note_scope_refs_layout_and_shadowed_rack_publish_with_fresh_ids()
                    {
                        let mut owner = owner();
                        let before = owner.snapshot();
                        let (raw, pools) = sources();
                        let p = plan(&owner, &raw, &pools).unwrap();
                        assert_eq!(p.report().graphs().len(), 2);
                        assert_eq!(p.report().racks().len(), 2);
                        let prep = p.prepare(&owner, contexts(&p)).unwrap();
                        assert_eq!(owner.snapshot().document().data(), before.document().data());
                        let candidate = prep.snapshot().candidate().data();
                        let data_before = before.document().data();
                        assert_eq!(
                            candidate.note_graphs.len(),
                            data_before.note_graphs.len() + 4
                        );
                        let graph = |source| {
                            p.report()
                                .graphs()
                                .iter()
                                .find(|g| g.source == LegacyNoteGraphKey::new(source))
                                .unwrap()
                                .graph
                        };
                        let rack = |source| {
                            p.report()
                                .racks()
                                .iter()
                                .find(|g| g.source == LegacyPatternKey::new(source))
                                .unwrap()
                        };
                        assert_eq!(
                            rack(900).disposition,
                            LegacyRetiredRackDisposition::ShadowedByPool { graph: graph(19) }
                        );
                        assert_eq!(rack(0).disposition, LegacyRetiredRackDisposition::Active);
                        for binding in p.timeline().patterns() {
                            let pattern = candidate
                                .patterns
                                .iter()
                                .find(|v| v.id == binding.pattern)
                                .unwrap();
                            assert_eq!(
                                pattern.note_graph,
                                Some(if binding.source == LegacyPatternKey::new(900) {
                                    graph(19)
                                } else {
                                    rack(0).graph
                                })
                            );
                            let path =
                                format!("patterns[{}].note_graph", binding.source_index.get());
                            let row = p
                                .timeline()
                                .fields()
                                .iter()
                                .find(|f| f.field() == path)
                                .unwrap();
                            assert_eq!(
                                row.projected(),
                                serde_json::to_string(&pattern.note_graph).unwrap()
                            );
                            for note in &pattern.notes {
                                let source = p
                                    .timeline()
                                    .notes()
                                    .iter()
                                    .find(|n| n.note == note.id)
                                    .unwrap();
                                assert_eq!(
                                    note.note_graph,
                                    if source.source
                                        == (LegacyScopedNoteKey {
                                            pattern: LegacyPatternKey::new(900),
                                            note: LegacyLocalNoteKey::new(11)
                                        })
                                    {
                                        Some(graph(0))
                                    } else {
                                        None
                                    }
                                );
                            }
                        }
                        let first = p
                            .report()
                            .nodes()
                            .iter()
                            .find(|n| {
                                n.source
                                    == LegacyScopedNoteNodeKey {
                                        graph: LegacyNoteGraphKey::new(0),
                                        node: LegacyNoteNodeKey::new(0),
                                    }
                            })
                            .unwrap();
                        let other = p
                            .report()
                            .nodes()
                            .iter()
                            .find(|n| {
                                n.source
                                    == LegacyScopedNoteNodeKey {
                                        graph: LegacyNoteGraphKey::new(19),
                                        node: LegacyNoteNodeKey::new(0),
                                    }
                            })
                            .unwrap();
                        assert_ne!(first.node, other.node);
                        for g in p.report().graphs() {
                            assert!(
                                g.graph.ordinal().as_u64()
                                    > data_before.allocation.high_water().as_u64()
                            );
                            let native = candidate
                                .note_graphs
                                .iter()
                                .find(|x| x.id == g.graph)
                                .unwrap();
                            let source = p
                                .report()
                                .source()
                                .graphs()
                                .iter()
                                .find(|x| x.key() == g.source)
                                .unwrap();
                            assert_eq!(native.name, source.name());
                            assert_eq!(native.description, source.description());
                            assert_eq!(native.color, source.color());
                            let expected = source.output().map(|key| {
                                p.report()
                                    .nodes()
                                    .iter()
                                    .find(|n| {
                                        n.source
                                            == LegacyScopedNoteNodeKey {
                                                graph: g.source,
                                                node: key,
                                            }
                                    })
                                    .unwrap()
                                    .node
                            });
                            assert_eq!(
                                native.output,
                                expected.map_or(NoteGridOutput::Source, NoteGridOutput::Node)
                            );
                            let layout = candidate
                                .editor
                                .layouts
                                .iter()
                                .find(|x| x.id == g.layout)
                                .unwrap();
                            assert_eq!(layout.nodes.len(), usize::from(g.source.get() == 19));
                            if g.source.get() == 19 {
                                assert_eq!(layout.nodes[0].node, other.node);
                                assert_eq!(layout.nodes[0].position.x.as_f32(), -12.5);
                            }
                        }
                        let (snapshot, receipts) = prep.into_parts();
                        let publication = owner.commit(snapshot).unwrap();
                        assert_eq!(
                            publication.snapshot().revision().ordinal().as_u64(),
                            before.revision().ordinal().as_u64() + 1
                        );
                        assert_eq!(receipts.pool().racks()[0].stages().len(), 2);
                        assert_eq!(receipts.timeline().timeline().notes().len(), 3);
                        let text =
                            serde_json::to_string(publication.snapshot().document()).unwrap();
                        let decoded = synth_project_v2::document::ProjectDocument::decode_json(
                            &text,
                            publication.snapshot().assets(),
                            synth_project_v2::json::CanonicalJsonLimits {
                                bytes: synth_project_v2::json::CanonicalJsonBytes::new(text.len()),
                                depth: synth_project_v2::json::CanonicalJsonDepth::MAX,
                            },
                        )
                        .unwrap();
                        assert_eq!(decoded.data(), publication.snapshot().document().data());
                    }
                    #[test]
                    fn source_pool_and_pattern_reorder_keep_scoped_allocations_and_graph_binding() {
                        let owner = owner();
                        let (mut raw, mut pools) = sources();
                        let a = plan(&owner, &raw, &pools).unwrap();
                        raw["patterns"].as_array_mut().unwrap().reverse();
                        pools.as_array_mut().unwrap().reverse();
                        let b = plan(&owner, &raw, &pools).unwrap();
                        assert_eq!(a.report().graphs(), b.report().graphs());
                        assert_eq!(a.report().nodes(), b.report().nodes());
                        assert_eq!(a.report().edges(), b.report().edges());
                        let a = a.prepare(&owner, contexts(&a)).unwrap();
                        let b = b.prepare(&owner, contexts(&b)).unwrap();
                        assert_eq!(
                            a.snapshot().candidate().data().note_graphs,
                            b.snapshot().candidate().data().note_graphs
                        );
                        assert_eq!(
                            a.snapshot().candidate().data().editor.layouts,
                            b.snapshot().candidate().data().editor.layouts
                        );
                    }
                    #[test]
                    fn dangling_refs_dsp_collisions_automation_and_rack_budgets_never_publish() {
                        let owner = owner();
                        let before = owner.snapshot();
                        let (raw, pools) = sources();
                        for scope in [0, 1] {
                            let mut bad = raw.clone();
                            if scope == 0 {
                                bad["patterns"][0]["note_graph"] = json!(123456)
                            } else {
                                bad["patterns"][0]["notes"][0]["note_graph"] = json!(123456)
                            };
                            assert!(plan(&owner, &bad, &pools).is_err());
                        }
                        let mut bad = raw.clone();
                        bad["patterns"][0]["note_graph"] = json!(
                            before
                                .document()
                                .data()
                                .master
                                .effects
                                .id
                                .ordinal()
                                .as_u64()
                        );
                        assert!(plan(&owner, &bad, &json!([])).is_err());
                        let mut bad = raw.clone();
                        bad["patterns"][0]["automation"] = json!([{}]);
                        assert!(plan(&owner, &bad, &pools).is_err());
                        for limit in [0, 1, 3] {
                            let mut limits = join_limits();
                            limits.racks.stages = LegacyRetiredStageCount::new(limit);
                            assert!(
                                owner
                                    .plan_legacy_note_pool_import(
                                        LegacyNotePoolImportRequest {
                                            timeline: timeline_request(&raw),
                                            pool: pool(&pools)
                                        },
                                        limits
                                    )
                                    .is_err()
                            );
                        }
                        for limit in [0, 1] {
                            let mut limits = join_limits();
                            limits.racks.stages_per_pattern = LegacyRetiredStageCount::new(limit);
                            assert!(
                                owner
                                    .plan_legacy_note_pool_import(
                                        LegacyNotePoolImportRequest {
                                            timeline: timeline_request(&raw),
                                            pool: pool(&pools)
                                        },
                                        limits
                                    )
                                    .is_err()
                            );
                        }
                        let mut limits = join_limits();
                        limits.racks.configuration.bytes = LegacyNoteConfigBytes::new(1);
                        assert!(
                            owner
                                .plan_legacy_note_pool_import(
                                    LegacyNotePoolImportRequest {
                                        timeline: timeline_request(&raw),
                                        pool: pool(&pools)
                                    },
                                    limits
                                )
                                .is_err()
                        );
                        assert_eq!(owner.snapshot().document().data(), before.document().data());
                        assert_eq!(owner.snapshot().revision(), before.revision());
                    }
                    #[test]
                    fn active_native_controls_scripts_and_non_edge_cycles_fail_before_snapshot_escape()
                     {
                        let owner = owner();
                        let before = owner.snapshot();
                        let mut raw = source_timeline();
                        raw["patterns"][0]["note_graph"] = json!(0);
                        for nodes in [
                            json!({"0":{"NoteScriptTransform":{"source":"out.pitch = missing"}}}),
                            json!({"0":{"ProbabilityGate":{}},"1":{"StepLfo":{"steps":vec![0.5;65]}}}),
                            json!({"0":{"ProbabilityGate":{}},"1":{"NoteEnvelope":{"trigger":"StreamOnset"}}}),
                        ] {
                            let connections = if nodes.get("1").is_some() {
                                json!([{"from":1,"to":0,"port":"Value"}])
                            } else {
                                json!([])
                            };
                            let pools = json!([{"id":0,"name":"Admission control","nodes":nodes,"connections":connections}]);
                            let p = plan(&owner, &raw, &pools).unwrap();
                            assert!(p.prepare(&owner, contexts(&p)).is_err());
                        }
                        let pools = json!([{"id":0,"name":"Inert source","nodes":{"0":{"ProbabilityGate":{}},"99":{"NoteScriptTransform":{"source":"out.pitch = missing"}}}}]);
                        let p = plan(&owner, &raw, &pools).unwrap();
                        let prep = p.prepare(&owner, contexts(&p)).unwrap();
                        assert_eq!(prep.inactive_scripts().len(), 1);
                        assert!(prep.diagnostics().is_empty());
                        let pools = json!([{"id":0,"name":"Valid Script","nodes":{"0":{"NoteScriptTransform":{"source":"out.vel = 0.5"}}}}]);
                        let mut limits = join_limits();
                        limits.script_source_work = NoteTransformWork::new(0);
                        let p = owner
                            .plan_legacy_note_pool_import(
                                LegacyNotePoolImportRequest {
                                    timeline: timeline_request(&raw),
                                    pool: pool(&pools),
                                },
                                limits,
                            )
                            .unwrap();
                        assert!(p.prepare(&owner, contexts(&p)).is_err());
                        let p = plan(&owner, &raw, &pools).unwrap();
                        assert!(p.prepare(&owner, contexts(&p)).is_ok());
                        assert_eq!(owner.snapshot().document().data(), before.document().data());
                        assert_eq!(owner.snapshot().revision(), before.revision());
                    }
                    #[test]
                    fn exact_floor_late_foreign_stale_failures_and_independent_copy_cover_pool_closure()
                     {
                        let mut owner = owner();
                        let before = owner.snapshot();
                        let (raw, pools) = sources();
                        let p = plan(&owner, &raw, &pools).unwrap();
                        let mut bad = contexts(&p);
                        bad.last_mut().unwrap().effective.clear();
                        assert!(p.prepare(&owner, bad).is_err());
                        let foreign = super::super::super::super::owner();
                        assert!(p.prepare(&foreign, contexts(&p)).is_err());
                        let prep = p.prepare(&owner, contexts(&p)).unwrap();
                        let demand = prep
                            .snapshot()
                            .candidate()
                            .data()
                            .allocation
                            .high_water()
                            .as_u64()
                            - before.document().data().allocation.high_water().as_u64();
                        for remaining in 0..=demand {
                            let mut probe = super::super::super::super::owner();
                            let snap = probe.snapshot();
                            let mut data = snap.document().candidate();
                            let mut alloc = serde_json::to_value(&data.allocation).unwrap();
                            alloc["high_water"] = json!((u64::MAX - remaining).to_string());
                            data.allocation = serde_json::from_value(alloc).unwrap();
                            let edit = probe
                                .prepare(snap.revision().expected(), data, snap.assets().clone())
                                .unwrap();
                            let _published = probe.commit(edit).unwrap();
                            let snap = probe.snapshot();
                            let result = plan(&probe, &raw, &pools)
                                .and_then(|p| p.prepare(&probe, contexts(&p)));
                            assert_eq!(
                                result.is_ok(),
                                remaining == demand,
                                "remaining={remaining} demand={demand}: {result:?}"
                            );
                            assert_eq!(probe.snapshot().document().data(), snap.document().data());
                        }
                        let publication = owner.commit(prep.into_parts().0).unwrap();
                        let source = publication.snapshot().clone();
                        let copied = independent_copy(source.clone());
                        let copy = copied.snapshot();
                        assert_eq!(
                            source.document().data().note_graphs.len(),
                            copy.document().data().note_graphs.len()
                        );
                        let old: std::collections::BTreeSet<_> = source
                            .document()
                            .data()
                            .note_graphs
                            .iter()
                            .map(|g| g.id)
                            .collect();
                        let new: std::collections::BTreeSet<_> = copy
                            .document()
                            .data()
                            .note_graphs
                            .iter()
                            .map(|g| g.id)
                            .collect();
                        let old_namespace = source.document().data().allocation.namespace();
                        let new_namespace = copy.document().data().allocation.namespace();
                        assert_ne!(old_namespace, new_namespace);
                        let old_qualified: std::collections::BTreeSet<_> =
                            old.iter().map(|id| (old_namespace, *id)).collect();
                        let new_qualified: std::collections::BTreeSet<_> =
                            new.iter().map(|id| (new_namespace, *id)).collect();
                        assert!(old_qualified.is_disjoint(&new_qualified));
                        for pattern in &copy.document().data().patterns {
                            if let Some(graph) = pattern.note_graph {
                                assert!(new.contains(&graph));
                            }
                            for note in &pattern.notes {
                                if let Some(graph) = note.note_graph {
                                    assert!(new.contains(&graph));
                                }
                            }
                        }
                        for (a, b) in source
                            .document()
                            .data()
                            .note_graphs
                            .iter()
                            .zip(&copy.document().data().note_graphs)
                        {
                            assert_eq!(a.name, b.name);
                            assert_eq!(a.description, b.description);
                            assert_eq!(
                                a.nodes.iter().map(|n| &n.config).collect::<Vec<_>>(),
                                b.nodes.iter().map(|n| &n.config).collect::<Vec<_>>()
                            );
                            assert_eq!(a.edges.len(), b.edges.len());
                        }
                        assert!(p.prepare(&owner, contexts(&p)).is_err());
                        assert_eq!(owner.snapshot().document().data(), source.document().data());
                    }
                    #[test]
                    fn actual_v1_pool_precedence_and_active_rack_have_matching_native_note_pitches()
                    {
                        use std::sync::Arc;
                        use synth_project_v2::{
                            note_sources::NoteSourceCount,
                            note_transforms::{NoteMaterialCount, NoteTransformLimits},
                            occurrence::{PlacementPass, TransportPass},
                        };
                        use synth_sequencer::{Duration, SequencerEvent, SharedSong, Song, Tick};
                        for pooled in [false, true] {
                            let mut source_song = Song::new("Precedence observer");
                            let pattern_id = source_song.create_pattern(Duration(1920));
                            let track = source_song.create_track("Observer");
                            source_song.track_mut(track).unwrap().instrument =
                                synth_core::InstrumentId::new(17);
                            source_song.place_pattern(pattern_id, track, Tick(0));
                            let mut pattern = source_pattern(
                                pattern_id.0,
                                vec![
                                    json!({"id":2,"start":0,"duration":8,"pitch":61,"velocity":1.0}),
                                ],
                            );
                            pattern["processors"] = json!([{"ScaleQuantize":{"root":0,"mask":1}}]);
                            if pooled {
                                pattern["note_graph"] = json!(19);
                            }
                            let pools = json!([{"id":19,"name":"D-only","nodes":{"0":{"Processor":{"ScaleQuantize":{"root":2,"mask":1}}}}}]);
                            let raw = json!({"patterns":[pattern],"arrangement":[source_placement(pattern_id.0,0,0)]});
                            let mut serialized = serde_json::to_value(source_song).unwrap();
                            serialized["patterns"] = raw["patterns"].clone();
                            serialized["note_graphs"] = pools.clone();
                            let mut old: Song = serde_json::from_value(serialized).unwrap();
                            old.rebuild_note_graphs();
                            let mut sequencer = synth_engine::SequencerEngine::with_song(
                                Arc::new(SharedSong::new(old)),
                                synth_core::SampleRate::DVD_QUALITY,
                            );
                            sequencer.play();
                            let mut events = Vec::new();
                            sequencer.process(synth_core::SampleCount::new(48000), &mut events);
                            let pitches: Vec<_> = events
                                .iter()
                                .filter_map(|e| {
                                    if let SequencerEvent::NoteOn { pitch, .. } = e {
                                        Some(pitch.as_midi())
                                    } else {
                                        None
                                    }
                                })
                                .collect();
                            assert_eq!(pitches, vec![if pooled { 62 } else { 60 }]);
                            let owner = owner();
                            let p = plan(&owner, &raw, &pools).unwrap();
                            let prep = p.prepare(&owner, contexts(&p)).unwrap();
                            let placement = p.timeline().placements()[0].placement;
                            let material = prep
                                .snapshot()
                                .candidate()
                                .prepare_note_transforms(
                                    placement,
                                    PlacementPass::new(0),
                                    TransportPass::new(0),
                                    NoteTransformLimits {
                                        graph: join_limits().graph,
                                        sources: NoteSourceCount::new(64),
                                        material: NoteMaterialCount::new(64),
                                        work: NoteTransformWork::new(65536),
                                    },
                                )
                                .unwrap();
                            assert_eq!(
                                material
                                    .notes()
                                    .iter()
                                    .map(|n| n.pitch().as_u8())
                                    .collect::<Vec<_>>(),
                                pitches
                            );
                        }
                    }
                    #[test]
                    fn retired_four_kind_order_raw_banks_seeds_and_pending_domains_are_preserved() {
                        let owner = owner();
                        let mut raw = source_timeline();
                        raw["patterns"][0]["processors"] = json!([{"Arpeggiator":{}},{"ScaleQuantize":{}},{"Chord":{"count":8}},{"Humanize":{"seed":u64::MAX}}]);
                        let old: synth_sequencer::Pattern =
                            serde_json::from_value(raw["patterns"][0].clone()).unwrap();
                        assert_eq!(old.processors().len(), 4);
                        let p = plan(&owner, &raw, &json!([])).unwrap();
                        let prep = p.prepare(&owner, contexts(&p)).unwrap();
                        let rack = p
                            .report()
                            .racks()
                            .iter()
                            .find(|r| r.source == LegacyPatternKey::new(900))
                            .unwrap();
                        assert_eq!(rack.stages().len(), 4);
                        let kinds: Vec<_> = rack
                            .stages()
                            .iter()
                            .map(|s| s.receipt().source().kind())
                            .collect();
                        assert_eq!(
                            kinds,
                            vec![
                                LegacyNoteKind::Arpeggiator,
                                LegacyNoteKind::ScaleQuantize,
                                LegacyNoteKind::Chord,
                                LegacyNoteKind::Humanize
                            ]
                        );
                        let graph = prep
                            .snapshot()
                            .candidate()
                            .data()
                            .note_graphs
                            .iter()
                            .find(|g| g.id == rack.graph)
                            .unwrap();
                        assert_eq!(graph.nodes.len(), 4);
                        assert_eq!(graph.edges.len(), 3);
                        for (index, stage) in rack.stages().iter().enumerate() {
                            assert_eq!(stage.source_index.get(), index);
                            assert_eq!(graph.nodes[index].id, stage.node);
                            if index > 0 {
                                assert_eq!(
                                    graph.edges[index - 1].from,
                                    rack.stages()[index - 1].node
                                );
                                assert_eq!(graph.edges[index - 1].to, stage.node);
                            }
                        }
                        assert!(
                            rack.stages()[3]
                                .receipt()
                                .source()
                                .raw()
                                .contains("18446744073709551615")
                        );
                        let pending = serde_json::from_value::<synth_project_v2::note_grid::NoteGridConfig>(json!({"chord":{"intervals":[0],"selection":{"prefix":1},"strum":0,"direction":"up"}})).is_ok();
                        for count in [0, 3, 8, 255] {
                            raw["patterns"][0]["processors"] = json!([{"Chord":{"count":count}}]);
                            assert_eq!(
                                plan(&owner, &raw, &json!([])).is_ok(),
                                pending || count == 8
                            );
                        }
                    }
                    mod source_projects {
                        use super::*;
                        use synth_v1_import::authoring::saved_legacy_project::*;
                        fn root_limits() -> LegacyProjectSourceLimits {
                            LegacyProjectSourceLimits {
                                bytes: LegacyProjectBytes::new(2_000_000),
                                instruments: LegacyInstrumentSourceLimits {
                                    bytes: LegacyInstrumentBytes::new(1_000_000),
                                    entries: LegacyInstrumentCount::new(16),
                                },
                                mixer: super::super::super::super::source_limits(),
                                song: header_limits(),
                                timeline: source_limits(),
                                note_pool: LegacyNotePoolLimits {
                                    bytes: LegacyNotePoolBytes::new(1_000_000),
                                    graphs: LegacyNotePoolGraphCount::new(32),
                                    nodes: LegacyNotePoolNodeCount::new(256),
                                    nodes_per_graph: LegacyNotePoolNodeCount::new(64),
                                    edges: LegacyNotePoolEdgeCount::new(256),
                                    edges_per_graph: LegacyNotePoolEdgeCount::new(128),
                                    configuration: config_limits(),
                                },
                            }
                        }
                        fn project() -> serde_json::Value {
                            let (timeline, pools) = sources();
                            let request = timeline_request(&timeline);
                            let mixer: serde_json::Value =
                                serde_json::from_str(request.song.mixer.mixer.raw()).unwrap();
                            let mut song: serde_json::Value =
                                serde_json::from_str(request.song.song.raw()).unwrap();
                            let credit = song
                                .as_object_mut()
                                .unwrap()
                                .remove("project_author")
                                .unwrap_or(json!(null));
                            for key in ["tracks", "return_busses"] {
                                song[key] = mixer.get(key).cloned().unwrap_or(json!([]));
                            }
                            for key in ["patterns", "arrangement"] {
                                song[key] = timeline[key].clone();
                            }
                            song["note_graphs"] = pools;
                            song["mod_graphs"] = json!([]);
                            for key in [
                                "next_pattern_id",
                                "next_track_id",
                                "next_section_id",
                                "next_return_bus_id",
                                "next_note_graph_id",
                                "next_mod_graph_id",
                            ] {
                                song[key] = json!(0);
                            }
                            let instruments: Vec<serde_json::Value> = request
                                .song
                                .mixer
                                .instruments
                                .entries()
                                .iter()
                                .map(|i| serde_json::from_str(i.raw()).unwrap())
                                .collect();
                            json!({"file_type":"project","version":"1.1","instruments":instruments,"active_instrument_id":0,"author":credit,"song":song,"global":mixer["global"]})
                        }
                        fn root_request(
                            raw: &str,
                            focus: LegacyProjectFocusInterpretation,
                        ) -> LegacyProjectImportRequest {
                            let request = timeline_request(&source_timeline());
                            LegacyProjectImportRequest {
                                project: SavedLegacyProject::parse(raw, root_limits()).unwrap(),
                                metadata: request.song.mixer.metadata,
                                waves: request.song.mixer.waves,
                                focus,
                                tempo: LegacySongTempoInterpretation::RequireV1Timing,
                            }
                        }
                        fn root_plan(
                            owner: &DocumentRevisionOwner,
                            raw: &serde_json::Value,
                            focus: LegacyProjectFocusInterpretation,
                        ) -> Result<LegacyProjectImportPlan, LegacyProjectSourceError>
                        {
                            owner.plan_legacy_project_import(
                                root_request(&raw.to_string(), focus),
                                join_limits(),
                            )
                        }
                        fn contexts(
                            plan: &LegacyProjectImportPlan,
                        ) -> Vec<LegacyInstrumentGraphContext> {
                            super::super::super::super::inputs_with(
                                plan.graphs(),
                                plan.mixer(),
                                plan.instruments(),
                            )
                        }
                        mod mod_grid_imports {
                            use super::*;
                            use synth_project_v2::{
                                automation::TargetOwner,
                                mod_grid::{ModGridConfig, ModGridTarget, ModMidiChannelSelection},
                            };
                            use synth_v1_import::authoring::{
                                saved_mod_import::{
                                    LegacyModPortDisposition, LegacyScopedModNodeKey,
                                },
                                saved_mod_pool::*,
                            };
                            fn mod_limits() -> LegacyModPoolLimits {
                                LegacyModPoolLimits {
                                    bytes: LegacyModPoolBytes::new(100_000),
                                    graphs: LegacyModGraphCount::new(8),
                                    nodes: LegacyModNodeCount::new(128),
                                    nodes_per_graph: LegacyModNodeCount::new(64),
                                    edges: LegacyModEdgeCount::new(128),
                                    edges_per_graph: LegacyModEdgeCount::new(64),
                                    assignments: LegacyModAssignmentCount::new(32),
                                    parameters: LegacyModParameterCount::new(128),
                                    parameters_per_module: LegacyModParameterCount::new(32),
                                }
                            }
                            fn source() -> serde_json::Value {
                                let mut raw = project();
                                let track = raw["song"]["tracks"][0]["id"].clone();
                                let instrument = raw["instruments"][0]["id"].clone();
                                let module = &raw["instruments"][0]["patch"]["modules"][0];
                                let address: synth_v1_import::authoring::copy::legacy_modules::LegacyModuleAddress=module["id"].as_str().unwrap().parse().unwrap();
                                raw["song"]["mod_graphs"] = json!([
                                    {"id":u32::MAX,"name":"Control source","description":"complete candidate","scope":"Track","assigned_tracks":[track],"color":null,
                                    "nodes":{
                                        "0":{"Module":{"module_type":ModuleType::Lfo,"params":{"rate":3.125,"depth":0.25},"seed":u64::MAX}},
                                        "1":{"Macro":{"name":"macro","value":0.375}},"2":{"Transport":{}},"3":{"MidiCc":{"cc":127,"channel":255}},
                                        "4":{"AudioTap":{"source":"Master"}},"5":{"AudioTap":{"source":{"Track":track}}},
                                        "6":{"Target":{"target":{"Global":"MasterVolume"},"amount":0.25}},
                                        "7":{"Target":{"target":{"Instrument":{"instrument":instrument,"param":"Volume"}},"amount":0.125}},
                                        "8":{"Target":{"target":{"Track":{"param":"Pitch"}},"amount":12.0}},
                                        "9":{"Target":{"target":{"Track":{"track":track,"param":"Pan"}},"amount":0.25}},
                                        "10":{"Target":{"target":{"Module":{"instrument":instrument,"module_type":address.kind(),"instance":address.instance().as_u16(),"param_id":"level"}},"amount":0.125}}
                                    },"node_descriptions":{"0":"source LFO"},"node_positions":{"0":{"x":-12.5,"y":0.25}},
                                    "connections":[{"from":0,"from_port":"out","to":6,"to_port":"in"},{"from":1,"from_port":"ignored/source/label","to":7,"to_port":"in"}]},
                                    {"id":0,"name":"Other local zero","nodes":{"0":{"Macro":{"name":"other","value":0.5}}}}
                                ]);
                                raw
                            }
                            fn request(raw: &serde_json::Value) -> LegacyProjectImportRequest {
                                let mut request = root_request(
                                    &project().to_string(),
                                    LegacyProjectFocusInterpretation::V1LoadFallback,
                                );
                                request.project = SavedLegacyProject::parse_with_mod_grids(
                                    &raw.to_string(),
                                    root_limits(),
                                    mod_limits(),
                                )
                                .unwrap();
                                request
                            }
                            fn mod_contexts(
                                source: &SavedLegacyModPool,
                            ) -> Vec<LegacyModModuleContext> {
                                let mut contexts = Vec::new();
                                for graph in source.graphs() {
                                    for (&key, node) in graph.nodes() {
                                        let LegacyModConfig::Module(source) = node.config() else {
                                            continue;
                                        };
                                        let (module, descriptor) =
                                            pertylizer::module_factory::create_voice_module(
                                                source.kind(),
                                            )
                                            .unwrap();
                                        let mut host = crate::Host::Module(module);
                                        let constructor = host.snapshot(source.kind());
                                        for (key, value) in source.parameters() {
                                            let declaration = descriptor
                                                .parameters
                                                .iter()
                                                .find(|p| p.type_id == *key)
                                                .unwrap();
                                            host.set(
                                                declaration.id.with_f32(value.value().as_f32()),
                                            );
                                        }
                                        contexts.push(LegacyModModuleContext {
                                            source: LegacyScopedModNodeKey {
                                                graph: graph.key(),
                                                node: key,
                                            },
                                            kind: source.kind(),
                                            constructor,
                                            descriptor,
                                            effective: host.snapshot(source.kind()),
                                        });
                                    }
                                }
                                contexts
                            }
                            fn all_contexts(
                                plan: &LegacyProjectImportPlan,
                            ) -> LegacyProjectImportContexts {
                                LegacyProjectImportContexts {
                                    instruments: contexts(plan),
                                    mod_modules: mod_contexts(plan.mod_grid_source()),
                                }
                            }
                            include!(concat!(
                                env!("CARGO_MANIFEST_DIR"),
                                "/tests/support/mod_grid_sampler_import.rs"
                            ));
                            include!(concat!(
                                env!("CARGO_MANIFEST_DIR"),
                                "/tests/support/mod_grid_reference_import.rs"
                            ));
                            #[test]
                            fn complete_source_pool_joins_notes_assets_mixer_targets_layout_and_allocation_once()
                             {
                                let mut owner = owner();
                                let before = owner.snapshot();
                                let raw = source();
                                let old: pertylizer::project::ProjectFile =
                                    serde_json::from_value(raw.clone()).unwrap();
                                assert_eq!(old.song.mod_graphs().count(), 2);
                                assert!(
                                    SavedLegacyProject::parse(&raw.to_string(), root_limits())
                                        .is_err()
                                );
                                let plan = owner
                                    .plan_legacy_project_import(request(&raw), join_limits())
                                    .unwrap();
                                let prepared = plan
                                    .prepare_with_mod_grids(&owner, all_contexts(&plan))
                                    .unwrap();
                                let candidate = prepared.snapshot().candidate().data();
                                assert_eq!(candidate.mod_grids.len(), 2);
                                assert!(
                                    !candidate.patterns.is_empty()
                                        && !candidate.note_graphs.is_empty()
                                        && !candidate.sampling.samples().is_empty()
                                );
                                assert_eq!(
                                    owner.snapshot().document().data(),
                                    before.document().data()
                                );
                                assert!(
                                    candidate.allocation.high_water().as_u64()
                                        < u64::from(u32::MAX)
                                );
                                let binding = plan
                                    .mod_grids()
                                    .graphs()
                                    .iter()
                                    .find(|g| g.source().get() == u32::MAX)
                                    .unwrap();
                                let graph = candidate
                                    .mod_grids
                                    .iter()
                                    .find(|g| g.data().id == binding.graph())
                                    .unwrap()
                                    .data();
                                assert_eq!(graph.nodes.len(), 11);
                                assert_eq!(graph.description, "complete candidate");
                                let lfo = plan
                                    .mod_grids()
                                    .nodes()
                                    .iter()
                                    .find(|n| {
                                        n.source()
                                            == LegacyScopedModNodeKey {
                                                graph: LegacyModGraphKey::new(u32::MAX),
                                                node: LegacyModNodeKey::new(0),
                                            }
                                    })
                                    .unwrap()
                                    .node();
                                let other = plan
                                    .mod_grids()
                                    .nodes()
                                    .iter()
                                    .find(|n| {
                                        n.source()
                                            == LegacyScopedModNodeKey {
                                                graph: LegacyModGraphKey::new(0),
                                                node: LegacyModNodeKey::new(0),
                                            }
                                    })
                                    .unwrap()
                                    .node();
                                assert_ne!(lfo, other);
                                assert!(
                                    matches!(graph.nodes.iter().find(|n|n.id==lfo).unwrap().config,ModGridConfig::Module{seed:Some(seed),..} if seed.as_u64()==u64::MAX)
                                );
                                assert!(graph.nodes.iter().any(|n|matches!(n.config,ModGridConfig::MidiCc{channel:ModMidiChannelSelection::ChannelRequest(request),..} if request.as_u8()==255)));
                                let source_instrument: synth_core::InstrumentId =
                                    serde_json::from_value(raw["instruments"][0]["id"].clone())
                                        .unwrap();
                                let channel = plan
                                    .instruments()
                                    .instruments()
                                    .iter()
                                    .find(|row| row.binding().source() == source_instrument)
                                    .unwrap()
                                    .binding()
                                    .channel();
                                assert!(graph.nodes.iter().any(|n|matches!(&n.config,ModGridConfig::Target{target:ModGridTarget::Absolute(target),..} if target.owner==TargetOwner::Channel(channel))));
                                let layout = candidate
                                    .editor
                                    .layouts
                                    .iter()
                                    .find(|l| l.id == binding.layout())
                                    .unwrap();
                                assert_eq!(layout.nodes[0].node, lfo);
                                assert_eq!(layout.nodes[0].position.x.as_f32(), -12.5);
                                let (snapshot, receipts) = prepared.into_parts();
                                assert_eq!(receipts.mod_grids().modules().len(), 1);
                                assert_eq!(receipts.mod_grids().modules()[0].parameters().len(), 2);
                                assert!(
                                    !receipts.mod_grids().modules()[0]
                                        .defaulted_fields()
                                        .is_empty()
                                );
                                assert!(receipts.mod_grids().ports().iter().any(
                                    |p| p.disposition()
                                        == LegacyModPortDisposition::IgnoredCheapSourceLabel
                                        && p.raw() == "ignored/source/label"
                                        && p.projected().as_str() == "out"
                                ));
                                let publication = owner.commit(snapshot).unwrap();
                                let snap = publication.snapshot();
                                let encoded = serde_json::to_string(snap.document()).unwrap();
                                let decoded =
                                    synth_project_v2::document::ProjectDocument::decode_json(
                                        &encoded,
                                        snap.assets(),
                                        synth_project_v2::json::CanonicalJsonLimits {
                                            bytes: synth_project_v2::json::CanonicalJsonBytes::new(
                                                encoded.len(),
                                            ),
                                            depth: synth_project_v2::json::CanonicalJsonDepth::MAX,
                                        },
                                    )
                                    .unwrap();
                                assert_eq!(decoded.data(), snap.document().data());
                                let copied = independent_copy(snap.clone());
                                assert_eq!(copied.snapshot().document().data().mod_grids.len(), 2);
                                assert_ne!(
                                    copied.snapshot().document().data().allocation.namespace(),
                                    snap.document().data().allocation.namespace()
                                );
                                assert!(
                                    plan.prepare_with_mod_grids(&owner, all_contexts(&plan))
                                        .is_err()
                                );
                            }
                            #[test]
                            fn missing_extra_duplicate_context_and_late_target_failure_preserve_real_owner()
                             {
                                let owner = owner();
                                let before = owner.snapshot();
                                let raw = source();
                                let plan = owner
                                    .plan_legacy_project_import(request(&raw), join_limits())
                                    .unwrap();
                                let mut missing = all_contexts(&plan);
                                missing.mod_modules.clear();
                                assert!(plan.prepare_with_mod_grids(&owner, missing).is_err());
                                let mut duplicate = all_contexts(&plan);
                                duplicate.mod_modules.push(duplicate.mod_modules[0].clone());
                                assert!(plan.prepare_with_mod_grids(&owner, duplicate).is_err());
                                let mut foreign = all_contexts(&plan);
                                foreign.mod_modules[0].source.graph = LegacyModGraphKey::new(123);
                                assert!(plan.prepare_with_mod_grids(&owner, foreign).is_err());
                                let mut invalid = raw.clone();
                                invalid["song"]["mod_graphs"][0]["nodes"]["9"]["Target"]["target"]
                                    ["Track"]["track"] = json!(65535);
                                let late = owner
                                    .plan_legacy_project_import(request(&invalid), join_limits())
                                    .unwrap();
                                assert!(
                                    late.prepare_with_mod_grids(&owner, all_contexts(&late))
                                        .is_err()
                                );
                                assert_eq!(owner.snapshot().revision(), before.revision());
                                assert_eq!(
                                    owner.snapshot().document().data(),
                                    before.document().data()
                                );
                                assert!(
                                    plan.prepare_with_mod_grids(&owner, all_contexts(&plan))
                                        .is_ok()
                                );
                            }
                            fn open_contexts(
                                report: &LegacyProjectOpenContextReport<'_>,
                            ) -> LegacyProjectImportContexts {
                                LegacyProjectImportContexts {
                                    instruments:
                                        super::super::super::super::super::inputs_with_bindings(
                                            report.graphs().iter().map(|graph| {
                                                (graph.graph(), graph.bindings().to_vec())
                                            }),
                                            report.mixer(),
                                            report.instruments(),
                                        ),
                                    mod_modules: mod_contexts(report.mod_grid_source()),
                                }
                            }
                            #[test]
                            fn fresh_open_keeps_complete_pool_and_data_only_receipts_at_revision_zero()
                             {
                                let raw = source();
                                let mut registry =
                                    OpenInstanceRegistry::new(OpenInstanceCount::new(4));
                                let (owner, receipts) = registry
                                    .open_legacy_project_contexts_with(
                                        request(&raw),
                                        LegacyProjectOpenOptions {
                                            seed: None,
                                            excluded_namespaces: &[],
                                        },
                                        join_limits(),
                                        |report| {
                                            Ok::<_, std::convert::Infallible>(open_contexts(report))
                                        },
                                        |bytes| {
                                            bytes.fill(91);
                                            Ok(())
                                        },
                                        |bytes| {
                                            bytes.fill(92);
                                            Ok(())
                                        },
                                    )
                                    .unwrap();
                                assert_eq!(owner.snapshot().revision().ordinal().as_u64(), 0);
                                assert_eq!(owner.snapshot().document().data().mod_grids.len(), 2);
                                assert_eq!(receipts.mod_grids().bindings().graphs().len(), 2);
                                assert_eq!(receipts.mod_grids().modules().len(), 1);
                                assert_eq!(
                                    receipts.mod_grids().source().graphs()[0].key().get(),
                                    u32::MAX
                                );
                                let debug = format!("{receipts:?}");
                                for name in [
                                    "ProjectSnapshot",
                                    "PreparedDocumentSnapshot",
                                    "ExpectedRevision",
                                    "LegacyModuleIdentityPlan",
                                ] {
                                    assert!(
                                        !debug.contains(name),
                                        "staging authority escaped in {name}"
                                    );
                                }
                                let snap = owner.snapshot();
                                let copied = independent_copy(snap.clone());
                                assert_eq!(copied.snapshot().document().data().mod_grids.len(), 2);
                            }
                            #[test]
                            fn failed_mod_context_admission_does_not_mint_the_actual_registry_instance()
                             {
                                let raw = source();
                                let calls = std::cell::Cell::new(0);
                                let mut registry =
                                    OpenInstanceRegistry::new(OpenInstanceCount::new(4));
                                let result = registry.open_legacy_project_contexts_with(
                                    request(&raw),
                                    LegacyProjectOpenOptions {
                                        seed: None,
                                        excluded_namespaces: &[],
                                    },
                                    join_limits(),
                                    |report| {
                                        let mut contexts = open_contexts(report);
                                        contexts.mod_modules.clear();
                                        Ok::<_, std::convert::Infallible>(contexts)
                                    },
                                    |bytes| {
                                        bytes.fill(93);
                                        Ok(())
                                    },
                                    |bytes| {
                                        calls.set(calls.get() + 1);
                                        bytes.fill(94);
                                        Ok(())
                                    },
                                );
                                assert!(result.is_err());
                                assert_eq!(calls.get(), 0);
                                let successful = registry.open_legacy_project_contexts_with(
                                    request(&raw),
                                    LegacyProjectOpenOptions {
                                        seed: None,
                                        excluded_namespaces: &[],
                                    },
                                    join_limits(),
                                    |report| {
                                        Ok::<_, std::convert::Infallible>(open_contexts(report))
                                    },
                                    |bytes| {
                                        bytes.fill(93);
                                        Ok(())
                                    },
                                    |bytes| {
                                        calls.set(calls.get() + 1);
                                        bytes.fill(94);
                                        Ok(())
                                    },
                                );
                                assert!(successful.is_ok());
                                assert_eq!(calls.get(), 1);
                            }
                            #[test]
                            fn every_qualified_voice_family_uses_actual_constructor_and_effective_contexts()
                             {
                                let mut count = 0;
                                for kind in
                                    crate::KINDS.into_iter().filter(|kind| !kind.is_effect())
                                {
                                    let mut raw = source();
                                    raw["song"]["mod_graphs"][0]["nodes"]["0"]["Module"]["module_type"] =
                                        json!(kind);
                                    raw["song"]["mod_graphs"][0]["nodes"]["0"]["Module"]["params"] =
                                        json!({});
                                    let (_, descriptor) =
                                        pertylizer::module_factory::create_voice_module(kind)
                                            .unwrap();
                                    if let Some(port) = descriptor.ports.iter().find(|port| {
                                        port.direction == synth_core::PortDirection::Output
                                    }) {
                                        raw["song"]["mod_graphs"][0]["connections"][0]["from_port"] =
                                            json!(port.name.as_str());
                                    } else {
                                        raw["song"]["mod_graphs"][0]["connections"]
                                            .as_array_mut()
                                            .unwrap()
                                            .remove(0);
                                    }
                                    let owner = owner();
                                    let plan = owner
                                        .plan_legacy_project_import(request(&raw), join_limits())
                                        .unwrap();
                                    let prepared = plan
                                        .prepare_with_mod_grids(&owner, all_contexts(&plan))
                                        .unwrap();
                                    let (_, receipts) = prepared.into_parts();
                                    assert_eq!(receipts.mod_grids().modules().len(), 1);
                                    assert!(
                                        receipts.mod_grids().modules()[0].parameters().is_empty()
                                    );
                                    assert!(
                                        !receipts.mod_grids().modules()[0]
                                            .defaulted_fields()
                                            .is_empty()
                                    );
                                    count += 1;
                                }
                                assert_eq!(count, 41);
                            }
                            #[test]
                            fn wrong_kind_fidelity_ports_assignments_and_foreign_owner_fail_without_partial_state()
                             {
                                let owner = owner();
                                let before = owner.snapshot();
                                let raw = source();
                                let plan = owner
                                    .plan_legacy_project_import(request(&raw), join_limits())
                                    .unwrap();
                                let mut wrong = all_contexts(&plan);
                                wrong.mod_modules[0].kind = ModuleType::Noise;
                                assert!(plan.prepare_with_mod_grids(&owner, wrong).is_err());
                                let mut wrong = all_contexts(&plan);
                                wrong.mod_modules[0].effective.clear();
                                assert!(plan.prepare_with_mod_grids(&owner, wrong).is_err());
                                let other = super::owner();
                                assert!(
                                    plan.prepare_with_mod_grids(&other, all_contexts(&plan))
                                        .is_err()
                                );
                                for mutation in 0..3 {
                                    let mut invalid = raw.clone();
                                    match mutation {
                                        0 => {
                                            invalid["song"]["mod_graphs"][0]["connections"][0]["from_port"] =
                                                json!("unknown")
                                        }
                                        1 => {
                                            invalid["song"]["mod_graphs"][0]["connections"][0]["to_port"] =
                                                json!("ignored-target-label")
                                        }
                                        _ => {
                                            invalid["song"]["mod_graphs"][0]["assigned_tracks"] =
                                                json!([65535])
                                        }
                                    }
                                    let p = owner
                                        .plan_legacy_project_import(
                                            request(&invalid),
                                            join_limits(),
                                        )
                                        .unwrap();
                                    assert!(
                                        p.prepare_with_mod_grids(&owner, all_contexts(&p)).is_err()
                                    );
                                }
                                assert_eq!(
                                    owner.snapshot().document().data(),
                                    before.document().data()
                                );
                                assert_eq!(owner.snapshot().revision(), before.revision());
                                assert!(
                                    plan.prepare_with_mod_grids(&owner, all_contexts(&plan))
                                        .is_ok()
                                );
                            }
                            #[test]
                            fn exact_allocator_capacity_covers_grid_reservations_and_later_library_topology()
                             {
                                let baseline = owner();
                                let before = baseline.snapshot();
                                let raw = source();
                                let plan = baseline
                                    .plan_legacy_project_import(request(&raw), join_limits())
                                    .unwrap();
                                let prepared = plan
                                    .prepare_with_mod_grids(&baseline, all_contexts(&plan))
                                    .unwrap();
                                let demand = prepared
                                    .snapshot()
                                    .candidate()
                                    .data()
                                    .allocation
                                    .high_water()
                                    .as_u64()
                                    - before.document().data().allocation.high_water().as_u64();
                                for remaining in [0, demand - 1, demand] {
                                    let mut probe = owner();
                                    let before = probe.snapshot();
                                    let mut data = before.document().candidate();
                                    let mut allocation =
                                        serde_json::to_value(&data.allocation).unwrap();
                                    allocation["high_water"] =
                                        json!((u64::MAX - remaining).to_string());
                                    data.allocation = serde_json::from_value(allocation).unwrap();
                                    let edit = probe
                                        .prepare(
                                            before.revision().expected(),
                                            data,
                                            before.assets().clone(),
                                        )
                                        .unwrap();
                                    let _publication = probe.commit(edit).unwrap();
                                    let original = probe.snapshot();
                                    let result = probe
                                        .plan_legacy_project_import(request(&raw), join_limits())
                                        .and_then(|plan| {
                                            plan.prepare_with_mod_grids(&probe, all_contexts(&plan))
                                        });
                                    assert_eq!(
                                        result.is_ok(),
                                        remaining == demand,
                                        "remaining={remaining},demand={demand}: {result:?}"
                                    );
                                    assert_eq!(
                                        probe.snapshot().document().data(),
                                        original.document().data()
                                    );
                                }
                            }
                        }
                        mod fresh_open {
                            use super::*;
                            include!(concat!(
                                env!("CARGO_MANIFEST_DIR"),
                                "/tests/support/fresh_legacy_open.rs"
                            ));
                        }
                        #[test]
                        fn actual_whole_project_routes_credit_focus_graphs_and_publishes_once() {
                            let mut owner = owner();
                            let before = owner.snapshot();
                            let raw = project();
                            let text = format!(" \n{}\t ", raw);
                            let old: pertylizer::project::ProjectFile =
                                serde_json::from_str(&text).unwrap();
                            assert_eq!(
                                old.version,
                                pertylizer::project::ProjectFile::FORMAT_VERSION
                            );
                            let request = root_request(
                                &text,
                                LegacyProjectFocusInterpretation::ExactReference,
                            );
                            assert_eq!(request.project.report().raw(), text);
                            let plan = owner
                                .plan_legacy_project_import(request, join_limits())
                                .unwrap();
                            assert_eq!(plan.focus().source, old.resolved_active_instrument());
                            assert_eq!(plan.pool().graphs().len(), 2);
                            assert_eq!(plan.pool().racks().len(), 2);
                            let prepared = plan.prepare(&owner, contexts(&plan)).unwrap();
                            let data = prepared.snapshot().candidate().data();
                            assert_eq!(data.metadata.name, old.song.name);
                            assert_eq!(data.metadata.song_author, old.song.author);
                            assert_eq!(
                                data.metadata.author.as_ref().map(|a| a.name.as_str()),
                                old.author.as_ref().map(|a| a.name.as_str())
                            );
                            assert_eq!(
                                owner.snapshot().document().data(),
                                before.document().data()
                            );
                            let (snapshot, receipts) = prepared.into_parts();
                            let publication = owner.commit(snapshot).unwrap();
                            let after = publication.snapshot();
                            assert_eq!(
                                after.revision().ordinal().as_u64(),
                                before.revision().ordinal().as_u64() + 1
                            );
                            assert_eq!(
                                receipts.native_focus(),
                                after.document().data().editor.focused_instrument
                            );
                            assert_eq!(receipts.allocation(), &after.document().data().allocation);
                            assert_eq!(receipts.source().cursors().len(), 6);
                            assert_eq!(receipts.pool().timeline().timeline().notes().len(), 3);
                            let text = serde_json::to_string(after.document()).unwrap();
                            let decoded = synth_project_v2::document::ProjectDocument::decode_json(
                                &text,
                                after.assets(),
                                synth_project_v2::json::CanonicalJsonLimits {
                                    bytes: synth_project_v2::json::CanonicalJsonBytes::new(
                                        text.len(),
                                    ),
                                    depth: synth_project_v2::json::CanonicalJsonDepth::MAX,
                                },
                            )
                            .unwrap();
                            assert_eq!(decoded.data(), after.document().data());
                        }
                        #[test]
                        fn focus_requires_explicit_policy_and_matches_real_v1_load_helper_in_source_order()
                         {
                            let owner = owner();
                            let mut raw = project();
                            for requested in [0, 1, u64::MAX - 1, u64::MAX] {
                                raw["active_instrument_id"] = json!(requested);
                                for reverse in [false, true] {
                                    if reverse {
                                        raw["instruments"].as_array_mut().unwrap().reverse();
                                    }
                                    let old: pertylizer::project::ProjectFile =
                                        serde_json::from_value(raw.clone()).unwrap();
                                    let p = root_plan(
                                        &owner,
                                        &raw,
                                        LegacyProjectFocusInterpretation::V1LoadFallback,
                                    )
                                    .unwrap();
                                    assert_eq!(p.focus().source, old.resolved_active_instrument());
                                    let prepared = p.prepare(&owner, contexts(&p)).unwrap();
                                    let source = p.focus().source.unwrap();
                                    let native = p
                                        .instruments()
                                        .instruments()
                                        .iter()
                                        .find(|i| i.binding().source() == source)
                                        .unwrap()
                                        .binding()
                                        .instance();
                                    assert_eq!(
                                        prepared
                                            .snapshot()
                                            .candidate()
                                            .data()
                                            .editor
                                            .focused_instrument,
                                        Some(native)
                                    );
                                    let exact =
                                        old.instruments.iter().any(|i| i.id.as_u64() == requested);
                                    assert_eq!(
                                        root_plan(
                                            &owner,
                                            &raw,
                                            LegacyProjectFocusInterpretation::ExactReference
                                        )
                                        .is_ok(),
                                        exact
                                    );
                                }
                            }
                            raw["instruments"] = json!([]);
                            raw["song"]["tracks"] = json!([]);
                            raw["song"]["patterns"] = json!([]);
                            raw["song"]["arrangement"] = json!([]);
                            raw["song"]["note_graphs"] = json!([]);
                            raw["song"]["return_busses"] = json!([]);
                            raw["global"]["return_bus_effects"] = json!([]);
                            raw["global"]["master_effects"] = json!([]);
                            raw["active_instrument_id"] = json!(0);
                            let mut request = root_request(
                                &raw.to_string(),
                                LegacyProjectFocusInterpretation::V1LoadFallback,
                            );
                            request.waves.clear();
                            let p = owner
                                .plan_legacy_project_import(request, join_limits())
                                .unwrap();
                            assert_eq!(p.focus().source, None);
                            assert_eq!(
                                p.focus().disposition,
                                LegacyProjectFocusDisposition::V1UnfocusedEmpty
                            );
                            assert!(
                                root_plan(
                                    &owner,
                                    &raw,
                                    LegacyProjectFocusInterpretation::ExactReference
                                )
                                .is_err()
                            );
                            let prepared = p.prepare(&owner, contexts(&p)).unwrap();
                            assert!(
                                prepared
                                    .snapshot()
                                    .candidate()
                                    .data()
                                    .editor
                                    .focused_instrument
                                    .is_none()
                            );
                        }
                        #[test]
                        fn six_source_cursors_preserve_raw_defaults_widths_without_becoming_native_authority()
                         {
                            let owner = owner();
                            let raw = project();
                            let p = root_plan(
                                &owner,
                                &raw,
                                LegacyProjectFocusInterpretation::ExactReference,
                            )
                            .unwrap();
                            let prepared = p.prepare(&owner, contexts(&p)).unwrap();
                            let allocation =
                                prepared.snapshot().candidate().data().allocation.clone();
                            let mut maximum = raw.clone();
                            for key in [
                                "next_pattern_id",
                                "next_section_id",
                                "next_note_graph_id",
                                "next_mod_graph_id",
                            ] {
                                maximum["song"][key] = json!(u32::MAX);
                            }
                            for key in ["next_track_id", "next_return_bus_id"] {
                                maximum["song"][key] = json!(u16::MAX);
                            }
                            let old: pertylizer::project::ProjectFile =
                                serde_json::from_value(maximum.clone()).unwrap();
                            let old = serde_json::to_value(old).unwrap();
                            let p = root_plan(
                                &owner,
                                &maximum,
                                LegacyProjectFocusInterpretation::ExactReference,
                            )
                            .unwrap();
                            for row in p.source().cursors() {
                                let key = row.field().strip_prefix("song.").unwrap();
                                assert_eq!(row.raw().unwrap(), old["song"][key].to_string());
                            }
                            assert!(
                                matches!(p.source().cursors()[0].value(),LegacyProjectCursorValue::Pattern(v) if v.get()==u32::MAX)
                            );
                            assert!(
                                matches!(p.source().cursors()[1].value(),LegacyProjectCursorValue::Track(v) if v.get()==u16::MAX)
                            );
                            let result = p.prepare(&owner, contexts(&p)).unwrap();
                            assert_eq!(result.snapshot().candidate().data().allocation, allocation);
                            let (_, receipts) = result.into_parts();
                            assert_eq!(receipts.allocation(), &allocation);
                            let mut defaults = raw;
                            for key in [
                                "next_section_id",
                                "next_return_bus_id",
                                "next_note_graph_id",
                                "next_mod_graph_id",
                            ] {
                                let _removed =
                                    defaults["song"].as_object_mut().unwrap().remove(key);
                            }
                            let captured =
                                SavedLegacyProject::parse(&defaults.to_string(), root_limits())
                                    .unwrap();
                            assert!(
                                captured.report().cursors()[2..]
                                    .iter()
                                    .all(|c| c.raw().is_none())
                            );
                            for (key, value) in [
                                ("next_pattern_id", json!(u64::from(u32::MAX) + 1)),
                                ("next_track_id", json!(65536)),
                                ("next_return_bus_id", json!(-1)),
                                ("next_mod_graph_id", json!(1.5)),
                            ] {
                                let mut invalid = defaults.clone();
                                invalid["song"][key] = value;
                                assert!(
                                    SavedLegacyProject::parse(&invalid.to_string(), root_limits())
                                        .is_err()
                                );
                            }
                        }
                        #[test]
                        fn raw_midpoint_scalars_route_without_value_buffering_and_keep_credit_absence()
                         {
                            let owner = owner();
                            let mut raw = project();
                            raw["instruments"][0]["volume"] = json!(0.5);
                            raw["global"]["glide_time"] = json!(0.5);
                            raw["song"]["tracks"][0]["pan"] = json!(0.5);
                            raw["song"]["note_graphs"][0]["node_positions"]["0"]["x"] = json!(0.5);
                            let text = raw.to_string().replace("0.5", "0.5000000298023224");
                            let old: pertylizer::project::ProjectFile =
                                serde_json::from_str(&text).unwrap();
                            let plan = owner
                                .plan_legacy_project_import(
                                    root_request(
                                        &text,
                                        LegacyProjectFocusInterpretation::ExactReference,
                                    ),
                                    join_limits(),
                                )
                                .unwrap();
                            let prepared = plan.prepare(&owner, contexts(&plan)).unwrap();
                            let data = prepared.snapshot().candidate().data();
                            let native = plan
                                .instruments()
                                .instruments()
                                .iter()
                                .find(|i| i.binding().source() == old.instruments[0].id)
                                .unwrap()
                                .binding()
                                .instance();
                            let instrument =
                                data.instruments.iter().find(|i| i.id == native).unwrap();
                            assert_eq!(
                                instrument.channel.mix.volume.as_normalized().as_f32(),
                                old.instruments[0].volume.as_f32()
                            );
                            let parsed: synth_project_v2::values::GlideTime = serde_json::from_str(
                                &serde_json::to_string(&old.global.glide_time).unwrap(),
                            )
                            .unwrap();
                            assert_eq!(data.default_glide, parsed);
                            let track = plan
                                .mixer()
                                .tracks()
                                .iter()
                                .find(|t| t.source.get() == old.song.tracks().next().unwrap().id.0)
                                .unwrap()
                                .track;
                            let synth_project_v2::document::Track::Instrument(track) =
                                data.tracks.iter().find(|t| t.id() == track).unwrap()
                            else {
                                panic!("instrument track")
                            };
                            assert_eq!(
                                track.mix.pan.as_f32(),
                                old.song.tracks().next().unwrap().pan.as_f32()
                            );
                            let source_graph = &old.song.note_graph_pool()[0];
                            let graph = plan
                                .pool()
                                .graphs()
                                .iter()
                                .find(|g| g.source.get() == source_graph.id.0)
                                .unwrap();
                            let layout = data
                                .editor
                                .layouts
                                .iter()
                                .find(|l| l.id == graph.layout)
                                .unwrap();
                            assert_eq!(
                                layout.nodes[0].position.x.as_f32(),
                                source_graph.node_positions[&synth_sequencer::NoteModuleId::new(0)]
                                    .x
                            );
                            for author in [
                                None,
                                Some(json!(null)),
                                Some(json!({})),
                                Some(json!({"email":"a@example.invalid"})),
                            ] {
                                let mut raw = project();
                                if let Some(author) = author {
                                    raw["author"] = author;
                                } else {
                                    let _removed = raw.as_object_mut().unwrap().remove("author");
                                }
                                let old: pertylizer::project::ProjectFile =
                                    serde_json::from_value(raw.clone()).unwrap();
                                let p = root_plan(
                                    &owner,
                                    &raw,
                                    LegacyProjectFocusInterpretation::ExactReference,
                                )
                                .unwrap();
                                let prep = p.prepare(&owner, contexts(&p)).unwrap();
                                assert_eq!(
                                    prep.snapshot().candidate().data().metadata.author.is_some(),
                                    old.author.is_some()
                                );
                            }
                        }
                        #[test]
                        fn closed_actual_root_and_song_reject_unknown_missing_runtime_and_pending_content()
                         {
                            let original = project();
                            for key in [
                                "file_type",
                                "version",
                                "instruments",
                                "active_instrument_id",
                                "song",
                            ] {
                                let mut bad = original.clone();
                                let _removed = bad.as_object_mut().unwrap().remove(key);
                                assert!(
                                    SavedLegacyProject::parse(&bad.to_string(), root_limits())
                                        .is_err()
                                );
                            }
                            for key in ["next_pattern_id", "next_track_id"] {
                                let mut bad = original.clone();
                                let _removed = bad["song"].as_object_mut().unwrap().remove(key);
                                assert!(
                                    SavedLegacyProject::parse(&bad.to_string(), root_limits())
                                        .is_err()
                                );
                            }
                            for (key, value) in [
                                ("file_type", json!("patch")),
                                ("version", json!("1.0")),
                                ("version", json!(1.1)),
                                ("global", json!(null)),
                                ("active_instrument_id", json!(-1)),
                                ("unknown", json!(0)),
                            ] {
                                let mut bad = original.clone();
                                bad[key] = value;
                                assert!(
                                    SavedLegacyProject::parse(&bad.to_string(), root_limits())
                                        .is_err()
                                );
                            }
                            for (key, value) in [
                                ("structure_generation", json!(0)),
                                ("mod_grid_generation", json!(0)),
                                ("project_author", json!({})),
                                ("mod_graphs", json!([{}])),
                                ("note_graphs", json!(null)),
                            ] {
                                let mut bad = original.clone();
                                bad["song"][key] = value;
                                assert!(
                                    SavedLegacyProject::parse(&bad.to_string(), root_limits())
                                        .is_err()
                                );
                            }
                            let text = original.to_string();
                            let duplicate = text.replacen(
                                "\"file_type\":\"project\"",
                                "\"file_type\":\"project\",\"file_type\":\"project\"",
                                1,
                            );
                            assert_ne!(text, duplicate);
                            assert!(SavedLegacyProject::parse(&duplicate, root_limits()).is_err());
                            let mut defaults = original;
                            let _removed = defaults.as_object_mut().unwrap().remove("global");
                            let old: pertylizer::project::ProjectFile =
                                serde_json::from_value(defaults.clone()).unwrap();
                            assert_eq!(old.global.master_volume.as_f32(), 0.8);
                            let captured =
                                SavedLegacyProject::parse(&defaults.to_string(), root_limits())
                                    .unwrap();
                            assert_eq!(captured.report().version().as_str(), "1.1");
                        }
                        #[test]
                        fn root_and_fragment_byte_admission_and_foreign_stale_late_errors_preserve_owner()
                         {
                            let mut owner = owner();
                            let before = owner.snapshot();
                            let raw = project();
                            let text = raw.to_string();
                            let mut exact = root_limits();
                            exact.bytes = LegacyProjectBytes::new(text.len());
                            assert!(SavedLegacyProject::parse(&text, exact).is_ok());
                            exact.bytes = LegacyProjectBytes::new(text.len() - 1);
                            assert!(SavedLegacyProject::parse(&text, exact).is_err());
                            let routed = root_plan(
                                &owner,
                                &raw,
                                LegacyProjectFocusInterpretation::ExactReference,
                            )
                            .unwrap();
                            let mut boundaries = root_limits();
                            boundaries.instruments.bytes =
                                LegacyInstrumentBytes::new(raw["instruments"].to_string().len());
                            boundaries.mixer.bytes =
                                LegacyMixerBytes::new(routed.mixer().source().raw().len());
                            boundaries.song.bytes =
                                LegacySongBytes::new(routed.song().source().raw().len());
                            boundaries.timeline.bytes =
                                LegacyTimelineBytes::new(routed.timeline().source().raw().len());
                            boundaries.note_pool.bytes =
                                LegacyNotePoolBytes::new(routed.pool().source().raw().len());
                            assert!(SavedLegacyProject::parse(&text, boundaries).is_ok());
                            for key in 0..5 {
                                let mut below = boundaries;
                                match key {
                                    0 => {
                                        below.instruments.bytes = LegacyInstrumentBytes::new(
                                            boundaries.instruments.bytes.get() - 1,
                                        )
                                    }
                                    1 => {
                                        below.mixer.bytes =
                                            LegacyMixerBytes::new(boundaries.mixer.bytes.get() - 1)
                                    }
                                    2 => {
                                        below.song.bytes =
                                            LegacySongBytes::new(boundaries.song.bytes.get() - 1)
                                    }
                                    3 => {
                                        below.timeline.bytes = LegacyTimelineBytes::new(
                                            boundaries.timeline.bytes.get() - 1,
                                        )
                                    }
                                    _ => {
                                        below.note_pool.bytes = LegacyNotePoolBytes::new(
                                            boundaries.note_pool.bytes.get() - 1,
                                        )
                                    }
                                }
                                assert!(
                                    SavedLegacyProject::parse(&text, below).is_err(),
                                    "fragment{key}"
                                );
                            }
                            for key in 0..5 {
                                let mut below = root_limits();
                                match key {
                                    0 => below.instruments.bytes = LegacyInstrumentBytes::new(1),
                                    1 => below.mixer.bytes = LegacyMixerBytes::new(1),
                                    2 => below.song.bytes = LegacySongBytes::new(1),
                                    3 => below.timeline.bytes = LegacyTimelineBytes::new(1),
                                    _ => below.note_pool.bytes = LegacyNotePoolBytes::new(1),
                                }
                                assert!(SavedLegacyProject::parse(&text, below).is_err());
                            }
                            let p = root_plan(
                                &owner,
                                &raw,
                                LegacyProjectFocusInterpretation::ExactReference,
                            )
                            .unwrap();
                            let mut bad = contexts(&p);
                            bad.last_mut().unwrap().effective.clear();
                            assert!(p.prepare(&owner, bad).is_err());
                            let foreign = super::super::super::super::super::owner();
                            assert!(p.prepare(&foreign, contexts(&p)).is_err());
                            let prepared = p.prepare(&owner, contexts(&p)).unwrap();
                            assert_eq!(
                                owner.snapshot().document().data(),
                                before.document().data()
                            );
                            let mut edited = before.document().candidate();
                            edited.metadata.description = "Intervening whole source edit".into();
                            let edit = owner
                                .prepare(
                                    before.revision().expected(),
                                    edited,
                                    before.assets().clone(),
                                )
                                .unwrap();
                            let _published = owner.commit(edit).unwrap();
                            let after = owner.snapshot();
                            assert!(p.prepare(&owner, contexts(&p)).is_err());
                            assert!(owner.commit(prepared.into_parts().0).is_err());
                            assert_eq!(owner.snapshot().document().data(), after.document().data());
                        }
                    }
                }
            }
        }
    }
}

mod native_note_configs {
    //! Actual V1 serde controls for captured native Note Grid configurations.
    #![allow(clippy::unwrap_used)]
    use serde_json::{Value, json};
    use synth_project_v2::note_grid::NoteGridConfig;
    use synth_sequencer::note_graph::NoteModuleConfig;
    use synth_v1_import::authoring::saved_note_config::*;
    fn limits() -> LegacyNoteConfigLimits {
        LegacyNoteConfigLimits {
            bytes: LegacyNoteConfigBytes::new(65536),
            step_levels: LegacyNoteConfigEntries::new(128),
            custom_offsets: LegacyNoteConfigEntries::new(16),
        }
    }
    fn convert(raw: &Value) -> Result<LegacyNoteConfigProjection, LegacyNoteConfigError> {
        SavedLegacyNoteConfig::parse(&raw.to_string(), limits())?.project()
    }
    fn chord_model() -> bool {
        serde_json::from_value::<NoteGridConfig>(
            json!({"chord":{"intervals":[0],"selection":{"prefix":1},"strum":0,"direction":"up"}}),
        )
        .is_ok()
    }
    fn octave_model() -> bool {
        serde_json::from_value::<NoteGridConfig>(json!({"arpeggiator":{"mode":"up","rate":"sixteenth","octaves":0,"gate":0.75,"swing":0.0,"velocity":"as_played","latch":false,"legato":false,"continuous_phase":false,"custom":[]}})).is_ok()
    }
    fn token(v: &Value) -> Value {
        json!(match v.as_str().unwrap() {
            "Up" => "up",
            "Down" => "down",
            "UpDown" => "up_down",
            "DownUp" => "down_up",
            "AsPlayed" => "as_played",
            "Random" => "random",
            "Chord" => "chord",
            "Custom" => "custom",
            "RampUp" => "ramp_up",
            "RampDown" => "ramp_down",
            "Sine" => "sine",
            "Triangle" => "triangle",
            "Saw" => "saw",
            "Square" => "square",
            "SourceOnset" => "source_onset",
            "StreamOnset" => "stream_onset",
            other => panic!("unknown oracle token {other}"),
        })
    }
    fn expected(old: &NoteModuleConfig) -> Value {
        let serialized = serde_json::to_value(old).unwrap();
        let (outer, mut body) = serialized
            .as_object()
            .unwrap()
            .iter()
            .next()
            .map(|(k, v)| (k.as_str(), v.clone()))
            .unwrap();
        let (kind, mut body) = if outer == "Processor" {
            let (key, value) = body.as_object_mut().unwrap().iter_mut().next().unwrap();
            (key.clone(), value.clone())
        } else {
            (outer.to_owned(), body)
        };
        let out = match kind.as_str() {
            "ScaleQuantize" => "scale_quantize",
            "Chord" => "chord",
            "Arpeggiator" => "arpeggiator",
            "Humanize" => "humanize",
            "Euclidean" => "euclidean",
            "ProbabilityGate" => "probability_gate",
            "NoteLfo" => "note_lfo",
            "StepLfo" => "step_lfo",
            "NoteEnvelope" => "envelope",
            "NoteScriptTransform" => "script",
            "NoteDelay" => "delay",
            "Ratchet" => "ratchet",
            other => panic!("unknown oracle kind {other}"),
        };
        let map = body.as_object_mut().unwrap();
        if kind == "NoteDelay" {
            let _prior = map.insert("version".into(), json!(2));
        }
        for (old, new) in [
            ("step_len", "step_length"),
            ("delay_ticks", "delay"),
            ("sub_ticks", "step_length"),
        ] {
            if let Some(value) = map.remove(old) {
                let _prior = map.insert(new.into(), value);
            }
        }
        for key in ["mode", "velocity", "direction", "shape", "trigger"] {
            if let Some(value) = map.get(key).filter(|v| v.is_string()) {
                let changed = token(value);
                let _prior = map.insert(key.into(), changed);
            }
        }
        if let Some(value) = map.get("seed") {
            let exact = value.as_u64().unwrap().to_string();
            let _prior = map.insert("seed".into(), json!(exact));
        }
        if let Some(rate) = map.get("rate").cloned() {
            let mapped = if let Some(name) = rate.as_str() {
                json!(match name {
                    "Quarter" => "quarter",
                    "QuarterDotted" => "quarter_dotted",
                    "QuarterTriplet" => "quarter_triplet",
                    "Eighth" => "eighth",
                    "EighthDotted" => "eighth_dotted",
                    "EighthTriplet" => "eighth_triplet",
                    "Sixteenth" => "sixteenth",
                    "SixteenthDotted" => "sixteenth_dotted",
                    "SixteenthTriplet" => "sixteenth_triplet",
                    "ThirtySecond" => "thirty_second",
                    "ThirtySecondDotted" => "thirty_second_dotted",
                    "ThirtySecondTriplet" => "thirty_second_triplet",
                    other => panic!("unknown source rate {other}"),
                })
            } else if let Some(ticks) = rate.get("Ticks") {
                json!({"ticks":ticks})
            } else {
                json!({"milli_hertz":rate["MilliHz"]})
            };
            let _prior = map.insert("rate".into(), mapped);
        }
        if kind == "Chord" {
            let count = map.remove("count").unwrap();
            if chord_model() {
                let _prior = map.insert("selection".into(), json!({"prefix":count}));
            } else {
                assert_eq!(count, json!(8));
            }
        }
        json!({out:body})
    }
    fn check(raw: &Value) -> LegacyNoteConfigProjection {
        let old: NoteModuleConfig = serde_json::from_value(raw.clone()).unwrap();
        let projection = convert(raw).unwrap();
        let value = serde_json::to_value(projection.config()).unwrap();
        assert_eq!(value, expected(&old), "source {raw}");
        let decoded: NoteGridConfig =
            serde_json::from_str(&serde_json::to_string(projection.config()).unwrap()).unwrap();
        assert_eq!(&decoded, projection.config());
        projection
    }
    fn defaults() -> Vec<Value> {
        vec![
            json!({"Processor":{"ScaleQuantize":{}}}),
            json!({"Processor":{"Chord":{"count":8}}}),
            json!({"Processor":{"Arpeggiator":{}}}),
            json!({"Processor":{"Humanize":{}}}),
            json!({"Euclidean":{}}),
            json!({"ProbabilityGate":{}}),
            json!({"NoteLfo":{}}),
            json!({"StepLfo":{}}),
            json!({"NoteEnvelope":{}}),
            json!({"NoteScriptTransform":{"source":"authored source\nnot compiled here"}}),
            json!({"NoteDelay":{}}),
            json!({"Ratchet":{}}),
        ]
    }
    #[test]
    fn all_twelve_kinds_and_source_defaults_match_actual_serde_with_explicit_chord_domain() {
        for raw in defaults() {
            let text = raw.to_string();
            let p = check(&raw);
            assert_eq!(p.receipt().source().raw(), text);
            let old: NoteModuleConfig = serde_json::from_value(raw).unwrap();
            let old = serde_json::to_value(old).unwrap();
            let body = old.as_object().unwrap().values().next().unwrap();
            let body = if p.receipt().source().kind() == LegacyNoteKind::ScaleQuantize
                || p.receipt().source().kind() == LegacyNoteKind::Chord
                || p.receipt().source().kind() == LegacyNoteKind::Arpeggiator
                || p.receipt().source().kind() == LegacyNoteKind::Humanize
            {
                body.as_object().unwrap().values().next().unwrap()
            } else {
                body
            };
            for key in body.as_object().unwrap().keys() {
                assert!(
                    p.receipt().fields().iter().any(|f| f.field() == key),
                    "{key}: {old}"
                );
            }
        }
        let p = check(&json!({"StepLfo":{}}));
        assert!(
            p.receipt()
                .fields()
                .iter()
                .filter(|f| f.field().starts_with("steps"))
                .all(|f| f.raw().is_none()
                    && f.disposition() == LegacyNoteConfigDisposition::Defaulted)
        );
    }
    #[test]
    fn every_named_arp_mode_rate_velocity_and_exact_clock_width_matches_actual_source() {
        let mut rates = vec![
            json!("Quarter"),
            json!("QuarterDotted"),
            json!("QuarterTriplet"),
            json!("Eighth"),
            json!("EighthDotted"),
            json!("EighthTriplet"),
            json!("Sixteenth"),
            json!("SixteenthDotted"),
            json!("SixteenthTriplet"),
            json!("ThirtySecond"),
            json!("ThirtySecondDotted"),
            json!("ThirtySecondTriplet"),
        ];
        for value in [0, 1, u32::MAX] {
            rates.push(json!({"Ticks":value}));
            rates.push(json!({"MilliHz":value}));
        }
        for mode in [
            "Up", "Down", "UpDown", "DownUp", "AsPlayed", "Random", "Chord", "Custom",
        ] {
            for velocity in ["AsPlayed", "RampUp", "RampDown"] {
                for rate in &rates {
                    let p = check(
                        &json!({"Processor":{"Arpeggiator":{"mode":mode,"velocity":velocity,"rate":rate,"octaves":4,"latch":true,"legato":true,"continuous_phase":true,"custom":[-128,0,127],"gate":1.5,"swing":-0.5}}}),
                    );
                    assert!(p.receipt().fields().iter().any(|f| f.field() == "gate"
                        && f.raw() == Some("1.5")
                        && f.projected() == "1.0"));
                }
            }
        }
    }
    #[test]
    fn every_source_chord_count_and_octave_request_is_preserved_or_clearly_refused() {
        let bank = [-128, -12, 0, 4, 7, 12, 64, 127];
        for raw in u8::MIN..=u8::MAX {
            let chord = json!({"Processor":{"Chord":{"intervals":bank,"count":raw,"strum":u32::MAX,"direction":"Down"}}});
            let old: NoteModuleConfig = serde_json::from_value(chord.clone()).unwrap();
            let result = convert(&chord);
            if chord_model() || raw == 8 {
                let p = result.unwrap();
                assert_eq!(serde_json::to_value(p.config()).unwrap(), expected(&old));
                assert!(
                    p.receipt()
                        .fields()
                        .iter()
                        .any(|f| f.field() == "count" && f.raw() == Some(raw.to_string().as_str()))
                );
            } else {
                assert!(
                    matches!(result,Err(LegacyNoteConfigError::PendingChord{requested})if requested==LegacyChordCount::new(raw))
                );
            }
            let arp = json!({"Processor":{"Arpeggiator":{"octaves":raw}}});
            let result = convert(&arp);
            if octave_model() || (1..=4).contains(&raw) {
                let p = result.unwrap();
                let value = serde_json::to_value(p.config()).unwrap();
                assert_eq!(value["arpeggiator"]["octaves"], json!(raw));
            } else {
                let error = result.unwrap_err().to_string();
                assert!(error.contains("octaves") && error.contains("pending octave contract"));
            }
        }
    }
    #[test]
    fn source_saturation_zero_cases_shapes_and_exact_seeds_remain_separate_from_admission() {
        for seed in [0, 1, 9007199254740993, u64::MAX] {
            for value in [-100.0, 0.0, 0.25, 1.0, 100.0] {
                let _projection =
                    check(&json!({"ProbabilityGate":{"probability":value,"seed":seed}}));
                let _projection = check(
                    &json!({"Processor":{"Humanize":{"velocity":value,"gate":value,"seed":seed}}}),
                );
            }
        }
        for shape in ["Sine", "Triangle", "Saw", "Square"] {
            let _projection =
                check(&json!({"NoteLfo":{"shape":shape,"period":0,"phase":1.5,"depth":-1.0}}));
        }
        for trigger in ["SourceOnset", "StreamOnset"] {
            let _projection = check(
                &json!({"NoteEnvelope":{"trigger":trigger,"attack":u32::MAX,"decay":0,"peak":1.5}}),
            );
        }
        for count in [0, 1, 16, 255] {
            let _projection =
                check(&json!({"Ratchet":{"sub_ticks":u32::MAX,"count":count,"decay":-1.0}}));
        }
        let _projection = check(
            &json!({"Euclidean":{"steps":0,"pulses":255,"rotation":255,"step_len":0,"pitch":127,"velocity":1.5}}),
        );
        let _projection = check(&json!({"Processor":{"ScaleQuantize":{"root":11,"mask":0}}}));
        let _projection = check(&json!({"StepLfo":{"steps":[],"step_len":0}}));
        let long = vec![0.5; 65];
        let p = check(&json!({"StepLfo":{"steps":long}}));
        let NoteGridConfig::StepLfo { steps, .. } = p.config() else {
            panic!()
        };
        assert_eq!(steps.len(), 65);
    }
    #[test]
    fn array_and_byte_caps_apply_to_next_owned_entry_and_to_actual_defaults() {
        let raw = json!({"StepLfo":{"steps":[0.0,0.5,1.0]}}).to_string();
        let mut l = limits();
        l.bytes = LegacyNoteConfigBytes::new(raw.len());
        l.step_levels = LegacyNoteConfigEntries::new(3);
        assert!(SavedLegacyNoteConfig::parse(&raw, l).is_ok());
        l.bytes = LegacyNoteConfigBytes::new(raw.len() - 1);
        assert!(matches!(
            SavedLegacyNoteConfig::parse(&raw, l),
            Err(LegacyNoteConfigError::Bytes { .. })
        ));
        l.bytes = limits().bytes;
        l.step_levels = LegacyNoteConfigEntries::new(2);
        assert!(
            matches!(SavedLegacyNoteConfig::parse(&raw,l),Err(LegacyNoteConfigError::Entries{required,limit,..})if required.get()==3&&limit.get()==2)
        );
        l.step_levels = LegacyNoteConfigEntries::new(3);
        assert!(SavedLegacyNoteConfig::parse("{\"StepLfo\":{}}", l).is_err());
        l.step_levels = LegacyNoteConfigEntries::new(4);
        assert!(SavedLegacyNoteConfig::parse("{\"StepLfo\":{}}", l).is_ok());
        let raw = json!({"Processor":{"Arpeggiator":{"custom":vec![127;16]}}});
        assert!(convert(&raw).is_ok());
        let raw = json!({"Processor":{"Arpeggiator":{"custom":vec![127;17]}}});
        let old: NoteModuleConfig = serde_json::from_value(raw.clone()).unwrap();
        let NoteModuleConfig::Processor(synth_sequencer::NoteProcessor::Arpeggiator(old)) = old
        else {
            panic!()
        };
        assert_eq!(old.custom.len(), 16);
        let mut l = limits();
        l.custom_offsets = LegacyNoteConfigEntries::new(100);
        assert!(SavedLegacyNoteConfig::parse(&raw.to_string(), l).is_err());
    }
    #[test]
    fn malformed_tags_missing_closed_fields_and_nested_invalid_values_reject_at_intended_paths() {
        for raw in [
            json!({}),
            json!({"Unknown":{}}),
            json!({"StepLfo":{},"NoteLfo":{}}),
            json!({"Processor":{"Unknown":{}}}),
            json!({"Processor":{"Chord":{},"Humanize":{}}}),
            json!({"NoteScriptTransform":{}}),
            json!({"NoteScriptTransform":{"source":null}}),
            json!({"NoteScriptTransform":{"source":"x","compiled":{}}}),
        ] {
            assert!(convert(&raw).is_err(), "{raw}");
        }
        for (base, key, value) in [
            (json!({"Euclidean":{}}), "steps", json!(256)),
            (json!({"Euclidean":{}}), "pitch", json!(128)),
            (json!({"NoteLfo":{}}), "shape", json!("sine")),
            (json!({"NoteLfo":{}}), "phase", json!(null)),
            (
                json!({"NoteDelay":{}}),
                "delay_ticks",
                json!(u64::from(u32::MAX) + 1),
            ),
            (json!({"NoteDelay":{}}), "repeats", json!(256)),
            (json!({"NoteEnvelope":{}}), "attack", json!(-1)),
            (json!({"ProbabilityGate":{}}), "seed", json!("13")),
            (json!({"StepLfo":{}}), "steps", json!([true])),
            (json!({"Ratchet":{}}), "count", json!(256)),
        ] {
            let mut raw = base;
            let body = raw.as_object_mut().unwrap().values_mut().next().unwrap();
            body[key] = value.clone();
            assert_eq!(body[key], value);
            assert!(convert(&raw).is_err(), "{raw}");
        }
        for raw in defaults() {
            let mut bad = raw;
            let outer = bad.as_object_mut().unwrap().values_mut().next().unwrap();
            let body = if outer.get("ScaleQuantize").is_some()
                || outer.get("Chord").is_some()
                || outer.get("Arpeggiator").is_some()
                || outer.get("Humanize").is_some()
            {
                outer.as_object_mut().unwrap().values_mut().next().unwrap()
            } else {
                outer
            };
            body["typo"] = json!(true);
            assert!(convert(&bad).is_err(), "{bad}");
        }
        for text in [
            "{\"NoteLfo\":{\"depth\":0.5,\"depth\":0.6}}",
            "{\"Processor\":{\"Arpeggiator\":{\"rate\":{\"Ticks\":1,\"MilliHz\":2}}}}",
            "{\"Processor\":{\"Chord\":{\"intervals\":[0,4],\"count\":8}}}",
            "{\"NoteLfo\":{\"depth\":1e1000}}",
            "{\"NoteLfo\":{\"depth\":1e-1000}}",
        ] {
            assert!(
                SavedLegacyNoteConfig::parse(text, limits())
                    .and_then(SavedLegacyNoteConfig::project)
                    .is_err(),
                "{text}"
            );
        }
    }
    #[test]
    fn raw_lexemes_receipts_and_converted_values_survive_source_drop_and_native_roundtrip() {
        let raw = " { \"ProbabilityGate\" : { \"probability\" : 2e0 , \"seed\" : 18446744073709551615 } } ";
        let p = SavedLegacyNoteConfig::parse(raw, limits())
            .unwrap()
            .project()
            .unwrap();
        assert_eq!(p.receipt().source().raw(), raw);
        let (native, receipt) = p.into_parts();
        assert!(receipt.fields().iter().any(|f| f.field() == "probability"
            && f.raw() == Some("2e0")
            && f.projected() == "1.0"));
        assert!(
            receipt
                .fields()
                .iter()
                .any(|f| f.field() == "seed" && f.projected() == "\"18446744073709551615\"")
        );
        let text = serde_json::to_string(&native).unwrap();
        drop(receipt);
        assert_eq!(
            serde_json::from_str::<NoteGridConfig>(&text).unwrap(),
            native
        );
    }
    #[test]
    fn explicit_source_fields_and_absent_defaults_have_different_disposition_receipts() {
        let absent = check(&json!({"NoteLfo":{}}));
        let explicit =
            check(&json!({"NoteLfo":{"shape":"Sine","period":960,"phase":0.0,"depth":1.0}}));
        assert_eq!(absent.config(), explicit.config());
        assert!(absent.receipt().fields().iter().all(|f| f.disposition()
            == LegacyNoteConfigDisposition::Defaulted
            && f.raw().is_none()));
        assert!(explicit.receipt().fields().iter().all(|f| f.disposition()
            != LegacyNoteConfigDisposition::Defaulted
            && f.raw().is_some()));
        let raw = json!({"Processor":{"Chord":{}}});
        if chord_model() {
            let _p = check(&raw);
        } else {
            assert!(
                matches!(convert(&raw),Err(LegacyNoteConfigError::PendingChord{requested})if requested==LegacyChordCount::new(3))
            );
        }
    }

    #[test]
    fn raw_text_midpoint_rounding_uses_actual_v1_serde_and_keeps_native_rounding_independent() {
        for raw in [
            "0.5000000298023224",
            "0.5000000298023225",
            "0.2500000149011612",
            "0.9999999701976776",
            "5.000000298023224e-1",
            "-0.0",
            "0.0",
            "1.0",
        ] {
            let text = format!("{{\"ProbabilityGate\":{{\"probability\":{raw}}}}}");
            let old: NoteModuleConfig = serde_json::from_str(&text).unwrap();
            let NoteModuleConfig::ProbabilityGate(old) = old else {
                panic!()
            };
            let p = SavedLegacyNoteConfig::parse(&text, limits())
                .unwrap()
                .project()
                .unwrap();
            let NoteGridConfig::ProbabilityGate { probability, .. } = p.config() else {
                panic!()
            };
            assert_eq!(
                probability.as_normalized().as_f32(),
                old.probability.as_f32(),
                "raw {raw}"
            );
        }
        let raw = "0.5000000298023224";
        let source: synth_core::NormalizedValue = serde_json::from_str(raw).unwrap();
        let converted = SavedLegacyNoteConfig::parse(
            &format!("{{\"ProbabilityGate\":{{\"probability\":{raw}}}}}"),
            limits(),
        )
        .unwrap()
        .project()
        .unwrap();
        let NoteGridConfig::ProbabilityGate { probability, .. } = converted.config() else {
            panic!()
        };
        assert_eq!(probability.as_normalized().as_f32(), source.as_f32());
        let native: synth_project_v2::sampling::UnitValue = serde_json::from_str(raw).unwrap();
        assert_eq!(native.as_normalized().as_f32(), raw.parse::<f32>().unwrap());
        for text in [
            "{\"ProbabilityGate\":{\"probability\":1e1000}}",
            "{\"ProbabilityGate\":{\"probability\":1e-1000}}",
        ] {
            assert!(
                SavedLegacyNoteConfig::parse(text, limits())
                    .and_then(SavedLegacyNoteConfig::project)
                    .is_err()
            );
        }
    }
}

mod native_note_pool {
    #![allow(clippy::unwrap_used)]
    use serde_json::{Value, json};
    use synth_project_v2::note_grid::{NoteInput, NoteSignal};
    use synth_sequencer::note_graph::NoteGraph;
    use synth_v1_import::authoring::{saved_note_config::*, saved_note_pool::*};
    fn limits() -> LegacyNotePoolLimits {
        LegacyNotePoolLimits {
            bytes: LegacyNotePoolBytes::new(262144),
            graphs: LegacyNotePoolGraphCount::new(16),
            nodes: LegacyNotePoolNodeCount::new(128),
            nodes_per_graph: LegacyNotePoolNodeCount::new(32),
            edges: LegacyNotePoolEdgeCount::new(128),
            edges_per_graph: LegacyNotePoolEdgeCount::new(64),
            configuration: LegacyNoteConfigLimits {
                bytes: LegacyNoteConfigBytes::new(65536),
                step_levels: LegacyNoteConfigEntries::new(128),
                custom_offsets: LegacyNoteConfigEntries::new(16),
            },
        }
    }
    fn gate() -> Value {
        json!({"ProbabilityGate":{}})
    }
    fn edge(from: u32, to: u32) -> Value {
        json!({"from":from,"to":to,"port":"NoteStream"})
    }
    fn graph(nodes: Value, edges: Value) -> Value {
        json!({"id":0,"name":"Source pool","nodes":nodes,"connections":edges})
    }
    fn parse(value: &Value) -> Result<SavedLegacyNotePool, LegacyNotePoolError> {
        SavedLegacyNotePool::parse(&value.to_string(), limits())
    }
    fn observe(value: &Value) -> Option<u32> {
        let mut source: NoteGraph = serde_json::from_value(value.clone()).unwrap();
        source.rebuild_derived().unwrap();
        source.stream_output_node().map(|id| id.0)
    }
    #[test]
    fn source_terminal_selection_matches_actual_v1_longest_chain_and_ties() {
        for (nodes, edges) in [
            (json!({}), json!([])),
            (json!({"0":{"NoteLfo":{}},"8":{"StepLfo":{}}}), json!([])),
            (json!({"0":gate(),"8":gate(),"3":gate()}), json!([])),
            (
                json!({"0":gate(),"8":gate(),"3":gate()}),
                json!([edge(0, 8)]),
            ),
            (
                json!({"0":gate(),"8":gate(),"3":gate(),"9":gate()}),
                json!([edge(0, 9), edge(8, 3)]),
            ),
            (
                json!({"0":gate(),"8":gate(),"3":gate(),"9":gate()}),
                json!([edge(8, 9), edge(0, 3)]),
            ),
        ] {
            let source = graph(nodes, edges);
            let expected = observe(&source);
            let pool = parse(&json!([source.clone()])).unwrap();
            let actual = &pool.graphs()[0];
            assert_eq!(actual.output().map(LegacyNoteNodeKey::get), expected);
            assert_eq!(
                actual.nodes().len(),
                source["nodes"].as_object().unwrap().len()
            );
            // Reversing edge declarations cannot change source identity selection.
            let mut reversed = source;
            reversed["connections"].as_array_mut().unwrap().reverse();
            assert_eq!(
                parse(&json!([reversed])).unwrap().graphs()[0].output(),
                actual.output()
            );
        }
    }
    #[test]
    fn source_pool_retains_scoped_identity_metadata_layout_and_raw_defaults() {
        let text = " \n[{\"id\":4294967295,\"name\":\" a \",\"description\":\"detail\",\"color\":{\"r\":1,\"g\":2,\"b\":255},\"nodes\":{\"0\":{\"ProbabilityGate\":{}}},\"node_descriptions\":{\"0\":\"node\"},\"node_positions\":{\"0\":{\"x\":0.5000000298023224,\"y\":-2.25}}},{\"id\":0,\"name\":\"other\",\"nodes\":{\"0\":{\"ProbabilityGate\":{}}}}] \t";
        let pool = SavedLegacyNotePool::parse(text, limits()).unwrap();
        assert_eq!(pool.raw(), text);
        assert_eq!(pool.graphs().len(), 2);
        let first = &pool.graphs()[0];
        assert_eq!(first.key().get(), u32::MAX);
        assert_eq!(first.source_index().get(), 0);
        assert_eq!(first.name(), " a ");
        assert_eq!(first.description(), "detail");
        assert_eq!(first.color().unwrap().as_rgba(), [1, 2, 255, 255]);
        let node = first.nodes().get(&LegacyNoteNodeKey::new(0)).unwrap();
        assert_eq!(node.description(), "node");
        let raw: Vec<NoteGraph> = serde_json::from_str(text).unwrap();
        let position = raw[0].node_positions.values().next().unwrap();
        assert_eq!(node.position().unwrap().x.as_f32(), position.x);
        assert_eq!(node.position().unwrap().y.as_f32(), position.y);
        assert_eq!(node.receipt().source().raw(), "{\"ProbabilityGate\":{}}");
        assert_eq!(pool.graphs()[1].key().get(), 0);
        assert_eq!(pool.graphs()[1].nodes().len(), 1);
        assert!(
            pool.graphs()[1]
                .nodes()
                .values()
                .next()
                .unwrap()
                .position()
                .is_none()
        );
        assert_eq!(
            parse(&json!([{"id":0,"name":"empty"}])).unwrap().graphs()[0].output(),
            None
        );
    }
    #[test]
    fn source_control_indices_map_to_semantic_ports_and_stream_index_stays_raw() {
        for (kind, indices) in [
            (json!({"ProbabilityGate":{}}), 1u8),
            (json!({"NoteScriptTransform":{"source":"return notes;"}}), 4),
        ] {
            for index in 0..indices {
                for signal in ["Value", "Gate"] {
                    let source = graph(
                        json!({"2":{"NoteLfo":{}},"5":kind}),
                        json!([{"from":2,"to":5,"port":signal,"to_input":index}]),
                    );
                    assert_eq!(observe(&source), Some(5));
                    let capture = parse(&json!([source])).unwrap();
                    let edge = &capture.graphs()[0].connections()[0];
                    assert_eq!(
                        edge.signal(),
                        if signal == "Value" {
                            NoteSignal::Value
                        } else {
                            NoteSignal::Gate
                        }
                    );
                    let NoteInput::Control(port) = edge.input() else {
                        panic!("control expected")
                    };
                    assert_eq!(
                        port.as_str(),
                        if indices == 1 {
                            "threshold".to_owned()
                        } else {
                            format!("in{}", index + 1)
                        }
                    );
                    assert_eq!(edge.source_input().get(), index);
                    assert!(!edge.input_defaulted());
                }
            }
        }
        for input in [None, Some(0), Some(255)] {
            let mut connection = edge(0, 1);
            if let Some(input) = input {
                connection["to_input"] = json!(input);
            }
            let source = graph(json!({"0":gate(),"1":gate()}), json!([connection]));
            assert_eq!(observe(&source), Some(1));
            let capture = parse(&json!([source])).unwrap();
            let connection = &capture.graphs()[0].connections()[0];
            assert_eq!(connection.input(), &NoteInput::Notes);
            assert_eq!(connection.source_input().get(), input.unwrap_or(0));
            assert_eq!(connection.input_defaulted(), input.is_none());
        }
    }
    #[test]
    fn source_drawn_edge_rejections_match_v1_validation() {
        let nodes = json!({"0":gate(),"1":gate(),"2":{"NoteLfo":{}},"3":{"StepLfo":{}},"4":{"Euclidean":{}}});
        for edges in [
            json!([edge(0, 9)]),
            json!([edge(9, 0)]),
            json!([edge(2, 0)]),
            json!([edge(0, 2)]),
            json!([edge(0, 4)]),
            json!([edge(0, 1), edge(0, 1)]),
            json!([edge(0, 1), edge(0, 4)]),
            json!([edge(0, 1), edge(4, 1)]),
            json!([edge(0, 1), edge(1, 0)]),
            json!([{"from":0,"to":1,"port":"Value"}]),
            json!([{"from":2,"to":1,"port":"Value","to_input":1}]),
            json!([{"from":2,"to":1,"port":"Value"},{"from":3,"to":1,"port":"Gate"}]),
        ] {
            let source = graph(nodes.clone(), edges);
            let mut old: NoteGraph = serde_json::from_value(source.clone()).unwrap();
            assert!(old.rebuild_derived().is_err(), "{source}");
            assert!(parse(&json!([source])).is_err());
        }
    }
    #[test]
    fn source_closed_fields_numeric_and_normalized_identity_ambiguities_refuse() {
        for text in [
            "[{\"id\":0,\"name\":\"x\",\"id\":1}]",
            "[{\"id\":0,\"name\":\"x\",\"nodes\":{\"1\":{\"ProbabilityGate\":{}},\"01\":{\"ProbabilityGate\":{}}}}]",
            "[{\"id\":0,\"name\":\"x\",\"nodes\":{\"1\":{\"ProbabilityGate\":{}},\"1\":{\"ProbabilityGate\":{}}}}]",
        ] {
            assert!(
                SavedLegacyNotePool::parse(text, limits()).is_err(),
                "{text}"
            );
        }
        for value in [
            json!([{"id":0}]),
            json!([{"name":"x"}]),
            json!([{"id":4294967296u64,"name":"x"}]),
            json!([{"id":0,"name":"x","unknown":0}]),
            json!([{"id":0,"name":"x","nodes":null}]),
            json!([{"id":0,"name":"x","node_positions":{"0":{"x":0,"y":0}}}]),
            json!([{"id":0,"name":"x","node_descriptions":{"0":"orphan"}}]),
            json!([{"id":0,"name":"x"},{"id":0,"name":"y"}]),
            json!([{"id":0,"name":"x","color":{"r":0,"g":0,"b":0,"a":255}}]),
        ] {
            assert!(parse(&value).is_err(), "{value}");
        }
        for raw in ["1e400", "1e-1000"] {
            let text = format!(
                "[{{\"id\":0,\"name\":\"x\",\"nodes\":{{\"0\":{{\"ProbabilityGate\":{{}}}}}},\"node_positions\":{{\"0\":{{\"x\":{raw},\"y\":0}}}}}}]"
            );
            assert!(SavedLegacyNotePool::parse(&text, limits()).is_err());
        }
    }
    #[test]
    fn source_collection_capacities_cover_nested_and_aggregate_maps_and_arrays() {
        let value = json!([graph(json!({"0":gate(),"1":gate()}),json!([edge(0,1)])),{"id":1,"name":"second","nodes":{"0":{"ProbabilityGate":{}}}}]);
        let text = value.to_string();
        let mut exact = limits();
        exact.bytes = LegacyNotePoolBytes::new(text.len());
        exact.graphs = LegacyNotePoolGraphCount::new(2);
        exact.nodes = LegacyNotePoolNodeCount::new(3);
        exact.nodes_per_graph = LegacyNotePoolNodeCount::new(2);
        exact.edges = LegacyNotePoolEdgeCount::new(1);
        exact.edges_per_graph = LegacyNotePoolEdgeCount::new(1);
        assert!(SavedLegacyNotePool::parse(&text, exact).is_ok());
        for index in 0..6 {
            let mut below = exact;
            match index {
                0 => below.bytes = LegacyNotePoolBytes::new(text.len() - 1),
                1 => below.graphs = LegacyNotePoolGraphCount::new(1),
                2 => below.nodes = LegacyNotePoolNodeCount::new(2),
                3 => below.nodes_per_graph = LegacyNotePoolNodeCount::new(1),
                4 => below.edges = LegacyNotePoolEdgeCount::new(0),
                _ => below.edges_per_graph = LegacyNotePoolEdgeCount::new(0),
            }
            assert!(SavedLegacyNotePool::parse(&text, below).is_err(), "{index}");
        }
        // A full map refuses before requesting decoding of even an escaped,
        // oversized, invalid numeric key. This is source capture capacity,
        // independent of the key's domain validity.
        let escaped_key = "\\u0061".repeat(4096);
        let excessive = format!(
            "[{{\"id\":0,\"name\":\"x\",\"nodes\":{{\"{escaped_key}\":{{\"ProbabilityGate\":{{}}}}}}}}]"
        );
        let zero = LegacyNotePoolLimits {
            nodes_per_graph: LegacyNotePoolNodeCount::new(0),
            ..limits()
        };
        let failure = SavedLegacyNotePool::parse(&excessive, zero)
            .unwrap_err()
            .to_string();
        assert!(failure.contains("source entry capacity"), "{failure}");
        assert!(
            SavedLegacyNotePool::parse(
                "[]",
                LegacyNotePoolLimits {
                    graphs: LegacyNotePoolGraphCount::new(0),
                    ..limits()
                }
            )
            .is_ok()
        );
        let metadata = json!([{"id":0,"name":"x","nodes":{"0":{"ProbabilityGate":{}}},"node_descriptions":{"0":"a","1":"b"}}]);
        assert!(
            SavedLegacyNotePool::parse(
                &metadata.to_string(),
                LegacyNotePoolLimits {
                    nodes_per_graph: LegacyNotePoolNodeCount::new(1),
                    ..limits()
                }
            )
            .is_err()
        );
    }
    #[test]
    fn source_u32_key_spellings_match_actual_note_graph_serde() {
        for key in [
            "0",
            "00",
            "01",
            "+0",
            "-0",
            " 0",
            "0 ",
            "4294967295",
            "4294967296",
            "x",
            "",
        ] {
            let raw = format!(
                "{{\"id\":0,\"name\":\"keys\",\"nodes\":{{{}:{{\"ProbabilityGate\":{{}}}}}}}}",
                serde_json::to_string(key).unwrap()
            );
            let old = serde_json::from_str::<NoteGraph>(&raw);
            let new = SavedLegacyNotePool::parse(&format!("[{raw}]"), limits());
            assert_eq!(
                new.is_ok(),
                old.is_ok(),
                "key={key:?}; old={old:?}, new={new:?}"
            );
        }
    }
}

#[test]
fn every_canonical_mod_midi_request_reads_the_actual_v1_cell_without_losing_storage() {
    use synth_project_v2::{
        document::MidiChannelSelection,
        mod_grid::{ModMidiChannelRequest, ModMidiChannelSelection},
    };
    let mut state = synth_engine::mod_grid::MidiCcState::default();
    for channel in 0..16_u8 {
        state.set(channel, 127, f32::from(channel + 1) / 17.0);
    }
    for raw in u8::MIN..=u8::MAX {
        let source: synth_sequencer::MidiCcNode =
            serde_json::from_str(&json!({"cc":127,"channel":raw}).to_string()).unwrap();
        let request = ModMidiChannelRequest::new(source.channel.unwrap());
        let selector = ModMidiChannelSelection::ChannelRequest(request);
        let MidiChannelSelection::Channel(effective) = selector.effective() else {
            panic!("a channel request cannot become omni");
        };
        assert_eq!(
            state.get(127, Some(raw)),
            state.get(127, Some(effective.as_zero_based()))
        );
        assert_eq!(
            serde_json::to_value(selector).unwrap(),
            json!({"channel_request":raw})
        );
        assert_eq!(request.as_u8(), raw);
    }
    assert_eq!(
        ModMidiChannelSelection::Omni {}.effective(),
        MidiChannelSelection::Omni {}
    );
    assert_eq!(state.get(127, None), state.get(127, Some(15)));
}

mod mod_grid_parameters {
    use super::*;
    use synth_sequencer::ModuleNode;
    use synth_v1_import::authoring::saved_parameters::prepare_saved_mod_grid_parameters;

    fn prepare_grid(
        kind: ModuleType,
        text: &str,
    ) -> Result<(SavedNativeParameterDraft, Vec<Param>), SavedParameterError> {
        // Decode the actual V1 numeric source and use its actual voice factory,
        // independently of the new preparation entry and its key policy.
        let wire: ModuleNode = serde_json::from_str(&format!(
            "{{\"module_type\":{},\"params\":{text}}}",
            serde_json::to_string(&kind).unwrap()
        ))
        .unwrap();
        let (module, descriptor) = module_factory::create_voice_module(wire.module_type).unwrap();
        let mut host = Host::Module(module);
        let constructor = host.snapshot(kind);
        let saved = SavedNativeParameters::parse(owner(), text, limits())?;
        let draft =
            prepare_saved_mod_grid_parameters(owner(), kind, &constructor, &descriptor, &saved)?;
        for (key, value) in &wire.params {
            let declaration = descriptor
                .parameters
                .iter()
                .find(|parameter| parameter.type_id == *key)
                .unwrap();
            host.set(declaration.id.with_f32(*value));
        }
        Ok((draft, host.snapshot(kind)))
    }

    #[test]
    fn defaults_match_every_currently_represented_actual_voice_constructor() {
        let mut voices = 0;
        for kind in KINDS.into_iter().filter(|kind| !kind.is_effect()) {
            let (draft, effective) = prepare_grid(kind, "{}").unwrap();
            admit(&draft, &effective);
            assert!(draft.resolutions().is_empty());
            assert!(!draft.defaulted_fields().is_empty());
            let encoded = serde_json::to_string(draft.definition()).unwrap();
            let reloaded: NodeDefinition = serde_json::from_str(&encoded).unwrap();
            assert_eq!(encoded, serde_json::to_string(&reloaded).unwrap());
            voices += 1;
        }
        assert_eq!(voices, 41);
    }

    #[test]
    fn numeric_source_loads_and_raw_lexemes_match_actual_set_get() {
        for (kind, text) in [
            (
                ModuleType::Oscillator,
                r#"{"waveform":3.0,"frequency":880.25,"unison":4.2,"fm_mode":1}"#,
            ),
            (
                ModuleType::Lfo,
                r#"{"rate":3.125,"waveform":2e0,"tempo_sync":0.50000006,"retrigger":0.5}"#,
            ),
            (ModuleType::Amplifier, r#"{"level":0.375,"cv_bipolar":-1}"#),
            (ModuleType::Filter, r#"{"cutoff":880.25,"type":1}"#),
            (ModuleType::Noise, r#"{"type":1,"level":0.25}"#),
            (ModuleType::Envelope, r#"{"attack":0.125,"sustain":0.25}"#),
            (ModuleType::AudioInput, r#"{"level":0.375}"#),
        ] {
            let (draft, effective) = prepare_grid(kind, text).unwrap();
            admit(&draft, &effective);
            let raw: std::collections::BTreeMap<String, Box<serde_json::value::RawValue>> =
                serde_json::from_str(text).unwrap();
            assert_eq!(draft.resolutions().len(), raw.len());
            for resolution in draft.resolutions() {
                assert_eq!(resolution.raw(), raw[resolution.key()].get());
                assert!(resolution.shadowed_paths().is_empty());
                assert!(!resolution.paths().is_empty());
            }
        }
        let (draft, _) = prepare_grid(ModuleType::Oscillator, r#"{"unison":4.2}"#).unwrap();
        assert_eq!(
            draft.resolutions()[0].encoding(),
            SavedValueEncoding::LegacyNumericInteger
        );
        let (draft, _) = prepare_grid(ModuleType::Lfo, r#"{"waveform":2e0}"#).unwrap();
        assert_eq!(
            draft.resolutions()[0].encoding(),
            SavedValueEncoding::LegacyNumericChoice
        );
    }

    #[test]
    fn exact_type_id_law_does_not_inherit_patch_aliases_or_value_shapes() {
        let (mut host, descriptor) = Host::new(ModuleType::Lfo);
        let constructor = host.snapshot(ModuleType::Lfo);
        for text in [
            r#"{"Rate":1}"#,
            r#"{"RATE":1}"#,
            r#"{"Tempo Sync":1}"#,
            r#"{"tempo_sync":true}"#,
            r#"{"waveform":"sine"}"#,
            r#"{"rate":null}"#,
            r#"{"rate":[]}"#,
            r#"{"unknown":1}"#,
            r#"{"waveform":0.5}"#,
            r#"{"waveform":999}"#,
            r#"{"waveform":-1}"#,
            r#"{"rate":-1}"#,
            r#"{"depth":1.0000000000000000001}"#,
            r#"{"depth":1e-100}"#,
            r#"{"rate":1e100}"#,
        ] {
            let saved = SavedNativeParameters::parse(owner(), text, limits()).unwrap();
            assert!(
                prepare_saved_mod_grid_parameters(
                    owner(),
                    ModuleType::Lfo,
                    &constructor,
                    &descriptor,
                    &saved
                )
                .is_err(),
                "accepted {text}"
            );
        }
        // The old Patch entry still accepts its documented aliases and scalar
        // encodings; the private key-policy refactor must not tighten it.
        for text in [
            r#"{"Rate":1}"#,
            r#"{"RATE":1}"#,
            r#"{"Tempo Sync":true}"#,
            r#"{"waveform":"sine"}"#,
        ] {
            let (draft, effective) =
                prepare(ModuleType::Lfo, text, LegacyParameterLookup::Patch).unwrap();
            admit(&draft, &effective);
        }
        assert!(SavedNativeParameters::parse(owner(), r#"{"rate":1,"rate":2}"#, limits()).is_err());
    }

    #[test]
    fn actual_effect_factory_cannot_be_used_as_a_mod_grid_voice_context() {
        for kind in KINDS.into_iter().filter(|kind| kind.is_effect()) {
            assert!(module_factory::create_voice_module(kind).is_none());
            let (mut host, descriptor) = Host::new(kind);
            let constructor = host.snapshot(kind);
            let saved = SavedNativeParameters::parse(owner(), "{}", limits()).unwrap();
            assert!(matches!(
                prepare_saved_mod_grid_parameters(owner(), kind, &constructor, &descriptor, &saved),
                Err(SavedParameterError::Input { field, .. }) if field == "module"
            ));
            let (draft, effective) =
                prepare(kind, "{}", LegacyParameterLookup::GlobalEffect).unwrap();
            admit(&draft, &effective);
        }
    }

    #[test]
    fn authored_wide_intent_survives_failed_fidelity_admission_and_retry() {
        let (draft, clamped) = prepare_grid(ModuleType::Oscillator, r#"{"unison":200}"#).unwrap();
        let original = serde_json::to_string(draft.definition()).unwrap();
        assert!(matches!(
            draft.admit(&clamped),
            Err(SavedParameterError::Fidelity { .. })
        ));
        assert_eq!(draft.resolutions()[0].raw(), "200");
        assert_eq!(original, serde_json::to_string(draft.definition()).unwrap());
        let mut matching = clamped;
        let parameter = matching
            .iter_mut()
            .find(|parameter| {
                matches!(
                    parameter,
                    Param::Oscillator(OscillatorParam::UnisonVoices(_))
                )
            })
            .unwrap();
        *parameter = Param::Oscillator(OscillatorParam::UnisonVoices(200));
        // This synthetic retry verifies draft custody only. The actual V1 host
        // above clamps to seven and therefore does not qualify the wide value.
        admit(&draft, &matching);
        assert!(draft.admit(&[]).is_err());
        let foreign = [Param::Lfo(LfoParam::Rate(synth_core::Hertz::A4))];
        assert!(draft.admit(&foreign).is_err());
    }
    #[test]
    fn direct_numeric_decoder_matches_v1_at_decimal_midpoints() {
        for token in [
            "0.5000000298023224",
            "0.4999999850988388",
            "0.2500000149011612",
            "0.7500000298023224",
        ] {
            let text = format!("{{\"depth\":{token},\"tempo_sync\":{token}}}");
            let wire: ModuleNode = serde_json::from_str(&format!(
                "{{\"module_type\":{},\"params\":{text}}}",
                serde_json::to_string(&ModuleType::Lfo).unwrap()
            ))
            .unwrap();
            let (draft, effective) = prepare_grid(ModuleType::Lfo, &text).unwrap();
            admit(&draft, &effective);
            let NodeDefinition::Lfo(value) = draft.definition() else {
                unreachable!()
            };
            assert_eq!(
                value.depth.as_normalized().as_f32().to_bits(),
                wire.params["depth"].to_bits()
            );
            assert_eq!(value.tempo_sync, wire.params["tempo_sync"] > 0.5);
            assert!(draft.resolutions().iter().all(|row| row.raw() == token));
        }
    }

    #[test]
    fn dormant_mseg_values_need_the_complete_constructor_and_effective_snapshot() {
        let text = r#"{"segments":1,"seg15_time":0.375,"seg15_level":0.75,"seg15_curve":-0.25}"#;
        let (draft, effective) = prepare_grid(ModuleType::Mseg, text).unwrap();
        admit(&draft, &effective);
        let mut missing_dormant = effective.clone();
        missing_dormant
            .retain(|parameter| !matches!(parameter, Param::Mseg(MsegParam::SegmentTime(15, _))));
        assert!(draft.admit(&missing_dormant).is_err());
        assert_eq!(draft.resolutions().len(), 4);
        let (module, descriptor) = module_factory::create_voice_module(ModuleType::Mseg).unwrap();
        let incomplete = module.get_params();
        let saved = SavedNativeParameters::parse(owner(), text, limits()).unwrap();
        assert!(
            prepare_saved_mod_grid_parameters(
                owner(),
                ModuleType::Mseg,
                &incomplete,
                &descriptor,
                &saved
            )
            .is_err()
        );
        admit(&draft, &effective);
    }

    #[test]
    fn every_descriptor_emitted_numeric_map_reloads_through_the_actual_voice_host() {
        let mut cases = 0;
        for kind in KINDS.into_iter().filter(|kind| !kind.is_effect()) {
            let (module, descriptor) = module_factory::create_voice_module(kind).unwrap();
            drop(module);
            for declaration in &descriptor.parameters {
                let controls = declaration.choices.as_ref().map_or_else(
                    || {
                        vec![
                            declaration.range.min,
                            declaration.range.max,
                            declaration.range.min
                                + (declaration.range.max - declaration.range.min) * 0.375,
                        ]
                    },
                    |choices| {
                        (0..choices.len())
                            .map(|index| f32::from(u16::try_from(index).unwrap()))
                            .collect()
                    },
                );
                for requested in controls {
                    let (module, _) = module_factory::create_voice_module(kind).unwrap();
                    let mut host = Host::Module(module);
                    host.set(declaration.id.with_f32(requested));
                    let snapshot = host.snapshot(kind);
                    let numeric: std::collections::BTreeMap<_, _> = descriptor
                        .parameters
                        .iter()
                        .filter_map(|declaration| {
                            snapshot
                                .iter()
                                .find(|value| value.same_kind(&declaration.id))
                                .map(|value| (declaration.type_id.clone(), value.as_f32()))
                        })
                        .collect();
                    let text = serde_json::to_string(&numeric).unwrap();
                    let (draft, effective) = prepare_grid(kind, &text).unwrap_or_else(|error| {
                        panic!("{kind:?}.{} {requested}: {error}", declaration.type_id)
                    });
                    let admitted = draft.admit(&effective).unwrap_or_else(|error| {
                        panic!("{kind:?}.{} {requested}: {error}", declaration.type_id)
                    });
                    assert_eq!(admitted.resolutions().len(), numeric.len());
                    cases += 1;
                }
            }
        }
        println!("mod_grid_numeric_descriptor_corpus cases={cases}");
        assert!(cases > 350);
    }
}

mod saved_mod_pool {
    use super::*;
    use synth_project_v2::mod_grid::{ModGridScope, ModMidiChannelSelection, ModTransportSource};
    use synth_sequencer::{ModGraph, ModNodeConfig};
    use synth_v1_import::authoring::saved_mod_pool::*;

    fn pool_limits() -> LegacyModPoolLimits {
        LegacyModPoolLimits {
            bytes: LegacyModPoolBytes::new(65_536),
            graphs: LegacyModGraphCount::new(8),
            nodes: LegacyModNodeCount::new(128),
            nodes_per_graph: LegacyModNodeCount::new(64),
            edges: LegacyModEdgeCount::new(128),
            edges_per_graph: LegacyModEdgeCount::new(64),
            assignments: LegacyModAssignmentCount::new(32),
            parameters: LegacyModParameterCount::new(128),
            parameters_per_module: LegacyModParameterCount::new(64),
        }
    }
    fn graph() -> serde_json::Value {
        json!({"id":42,"name":"pool","description":"source description","color":{"r":1,"g":2,"b":3},
            "scope":"Track","assigned_tracks":[7,2,7],
            "nodes":{
                "0":{"Module":{"module_type":ModuleType::Lfo,"params":{"rate":0.5},"seed":u64::MAX}},
                "1":{"Macro":{"name":"knob","value":0.25}},
                "2":{"Transport":{"source":"BarPhase"}},
                "3":{"MidiCc":{"cc":127,"channel":255}},
                "4":{"AudioTap":{"source":{"Track":7}}},
                "5":{"Target":{"target":{"Instrument":{"instrument":9,"param":"FilterCutoff"}},"amount":-12.5,"combine":"Add"}},
                "6":{"Target":{"target":{"Track":{"track":null,"param":"Pitch"}}}},
                "7":{"Target":{"target":{"Global":"MasterVolume"}}},
                "8":{"Target":{"target":{"Module":{"instrument":9,"module_type":ModuleType::Oscillator,"instance":0,"param_id":"frequency"}}}} ,
                "9":{"AudioTap":{"source":"Master"}}
            },
            "node_descriptions":{"0":"dormant module","9":"delayed tap"},
            "node_positions":{"0":{"x":-12.5,"y":0.5}},
            "connections":[{"from":0,"from_port":"odd/source","to":5,"to_port":"in"},
                           {"from":1,"from_port":"not-out","to":6,"to_port":"in"}]})
    }
    fn capture(value: &serde_json::Value) -> SavedLegacyModPool {
        SavedLegacyModPool::parse(&json!([value]).to_string(), pool_limits()).unwrap()
    }
    fn node(pool: &SavedLegacyModPool, key: u32) -> &LegacyPooledModNode {
        &pool.graphs()[0].nodes()[&LegacyModNodeKey::new(key)]
    }
    fn field<'a>(fields: &'a [LegacyModField], key: &str) -> &'a LegacyModField {
        fields.iter().find(|value| value.field() == key).unwrap()
    }

    #[test]
    fn every_node_and_target_family_retains_actual_v1_wire_data_and_metadata() {
        let source = graph();
        let old: ModGraph = serde_json::from_value(source.clone()).unwrap();
        old.validate().unwrap();
        let pool = capture(&source);
        let saved = &pool.graphs()[0];
        assert_eq!(saved.key().get(), old.id.0);
        assert_eq!(saved.name(), old.name);
        assert_eq!(saved.description(), old.description);
        assert_eq!(saved.color().unwrap().as_rgba(), [1, 2, 3, 255]);
        assert_eq!(saved.scope(), ModGridScope::Track);
        assert_eq!(
            saved
                .assigned_tracks()
                .iter()
                .map(|id| id.get())
                .collect::<Vec<_>>(),
            [7, 2, 7]
        );
        assert_eq!(saved.nodes().len(), old.nodes().len());
        assert_eq!(node(&pool, 0).description(), "dormant module");
        assert_eq!(node(&pool, 0).position().unwrap().x.as_f32(), -12.5);
        assert_eq!(node(&pool, 9).description(), "delayed tap");
        assert_eq!(saved.connections()[0].from_port(), "odd/source");
        assert_eq!(saved.connections()[1].from_port(), "not-out");
        for (index, edge) in saved.connections().iter().enumerate() {
            assert_eq!(edge.source_index().get(), index);
            assert_eq!(edge.from().get(), old.connections()[index].from.0);
            assert_eq!(edge.to().get(), old.connections()[index].to.0);
            assert_eq!(edge.to_port(), old.connections()[index].to_port);
        }
        let LegacyModConfig::Module(module) = node(&pool, 0).config() else {
            unreachable!()
        };
        assert_eq!(module.kind(), ModuleType::Lfo);
        assert_eq!(module.seed().unwrap().as_u64(), u64::MAX);
        assert_eq!(module.parameters()["rate"].value().as_f32(), 0.5);
        let LegacyModConfig::Macro { name, value } = node(&pool, 1).config() else {
            unreachable!()
        };
        assert_eq!(name, "knob");
        assert_eq!(value.as_normalized().as_f32(), 0.25);
        assert!(matches!(
            node(&pool, 2).config(),
            LegacyModConfig::Transport {
                source: ModTransportSource::BarPhase
            }
        ));
        assert!(
            matches!(node(&pool, 4).config(), LegacyModConfig::AudioTap { source: LegacyModAudioTap::Track(id) } if id.get() == 7)
        );
        assert!(matches!(
            node(&pool, 9).config(),
            LegacyModConfig::AudioTap {
                source: LegacyModAudioTap::Master
            }
        ));
        assert!(
            matches!(node(&pool, 5).config(), LegacyModConfig::Target { target: LegacyModTarget::Instrument { instrument, param: LegacyModInstrumentParameter::FilterCutoff }, amount, .. } if instrument.as_u64() == 9 && amount.as_f32() == -12.5)
        );
        assert!(matches!(
            node(&pool, 6).config(),
            LegacyModConfig::Target {
                target: LegacyModTarget::Track {
                    track: None,
                    param: LegacyModTrackParameter::Pitch
                },
                ..
            }
        ));
        assert!(matches!(
            node(&pool, 7).config(),
            LegacyModConfig::Target {
                target: LegacyModTarget::Global(LegacyModGlobalParameter::MasterVolume),
                ..
            }
        ));
        assert!(
            matches!(node(&pool, 8).config(), LegacyModConfig::Target { target: LegacyModTarget::Module { instrument, module_type: ModuleType::Oscillator, instance, param_id }, .. } if instrument.as_u64() == 9 && instance.as_u16() == 0 && param_id == "frequency")
        );
    }

    #[test]
    fn all_request_channels_and_omni_match_real_v1_serde_without_effective_rewrite() {
        for channel in 0..=u8::MAX {
            let value = json!({"id":0,"name":"cc","nodes":{"0":{"MidiCc":{"channel":channel}}}});
            let old: ModGraph = serde_json::from_value(value.clone()).unwrap();
            let pool = capture(&value);
            let LegacyModConfig::MidiCc {
                cc,
                channel: ModMidiChannelSelection::ChannelRequest(request),
            } = node(&pool, 0).config()
            else {
                unreachable!()
            };
            assert_eq!(cc.as_u8(), 0);
            assert_eq!(request.as_u8(), channel);
            let ModNodeConfig::MidiCc(old) = old.node(synth_sequencer::ModNodeId::new(0)).unwrap()
            else {
                unreachable!()
            };
            assert_eq!(old.channel, Some(request.as_u8()));
        }
        for payload in [json!({}), json!({"channel":null})] {
            let pool = capture(&json!({"id":0,"name":"cc","nodes":{"0":{"MidiCc":payload}}}));
            assert!(matches!(
                node(&pool, 0).config(),
                LegacyModConfig::MidiCc {
                    channel: ModMidiChannelSelection::Omni {},
                    ..
                }
            ));
            assert_eq!(
                field(node(&pool, 0).fields(), "channel").defaulted(),
                payload.get("channel").is_none()
            );
        }
    }

    #[test]
    fn defaults_are_source_defaults_and_presence_distinguishes_null() {
        let minimal = json!({"id":0,"name":"defaults"});
        let old: ModGraph = serde_json::from_value(minimal.clone()).unwrap();
        old.validate().unwrap();
        let pool = capture(&minimal);
        let saved = &pool.graphs()[0];
        assert_eq!(saved.scope(), ModGridScope::Global);
        assert!(
            saved.nodes().is_empty()
                && saved.connections().is_empty()
                && saved.assigned_tracks().is_empty()
        );
        assert_eq!(saved.description(), "");
        assert_eq!(saved.color(), None);
        assert!(field(saved.fields(), "scope").defaulted());
        assert!(field(saved.fields(), "color").defaulted());
        let explicit = capture(&json!({"id":0,"name":"defaults","color":null}));
        assert_eq!(
            field(explicit.graphs()[0].fields(), "color").raw(),
            Some("null")
        );
        let value = json!({"id":0,"name":"defaults","nodes":{
            "0":{"Module":{"module_type":ModuleType::Sampler}},
            "1":{"Macro":{"name":"macro"}},"2":{"Transport":{}},
            "3":{"MidiCc":{}},"4":{"Target":{"target":{"Track":{"param":"Volume"}}}}
        }});
        let pool = capture(&value);
        assert!(
            matches!(node(&pool, 1).config(), LegacyModConfig::Macro { value, .. } if value.as_normalized().as_f32() == 0.0)
        );
        assert!(matches!(
            node(&pool, 2).config(),
            LegacyModConfig::Transport {
                source: ModTransportSource::BeatPhase
            }
        ));
        let LegacyModConfig::Module(module) = node(&pool, 0).config() else {
            unreachable!()
        };
        assert!(module.parameters().is_empty() && module.seed().is_none());
        assert!(field(node(&pool, 0).fields(), "params").defaulted());
        assert!(field(node(&pool, 4).fields(), "amount").defaulted());
        assert!(field(node(&pool, 4).fields(), "target.track").defaulted());
    }

    #[test]
    fn all_source_module_kinds_and_dormant_unhostable_data_are_captured() {
        for kind in ModuleType::all() {
            let value = json!({"id":0,"name":"dormant","nodes":{"0":{"Module":{"module_type":kind,"params":{"arbitrary_request":-17.25},"seed":0}}}});
            let old: ModGraph = serde_json::from_value(value.clone()).unwrap();
            old.validate().unwrap();
            let pool = capture(&value);
            let LegacyModConfig::Module(module) = node(&pool, 0).config() else {
                unreachable!()
            };
            assert_eq!(module.kind(), kind);
            assert_eq!(
                module.parameters()["arbitrary_request"].value().as_f32(),
                -17.25
            );
            assert_eq!(module.seed().unwrap().as_u64(), 0);
        }
    }

    #[test]
    fn raw_lexemes_and_source_keys_survive_buffer_drop_and_scope_reuse() {
        let source = r#" [ {"id":4294967295,"name":"raw","nodes":{"0":{"Module":{"module_type":"Lfo","params": { "rate" : 0.5000000298023224 },"seed":18446744073709551615}}}}, {"id":0,"name":"other","nodes":{"0":{"Macro":{"name":"zero"}}}} ] "#;
        let mut source = source.to_owned();
        // ModuleType follows its actual serde spelling rather than assuming an
        // enum name in this exact-lexeme fixture.
        source = source.replace("\"Lfo\"", &serde_json::to_string(&ModuleType::Lfo).unwrap());
        let old: Vec<ModGraph> = serde_json::from_str(&source).unwrap();
        let pool = SavedLegacyModPool::parse(&source, pool_limits()).unwrap();
        let original = source.clone();
        drop(source);
        assert_eq!(pool.raw(), original);
        assert_eq!(pool.graphs()[0].key().get(), u32::MAX);
        assert_eq!(pool.graphs()[1].key().get(), 0);
        assert_eq!(pool.graphs()[1].source_index().get(), 1);
        let LegacyModConfig::Module(module) = node(&pool, 0).config() else {
            unreachable!()
        };
        assert_eq!(module.parameters()["rate"].raw(), "0.5000000298023224");
        assert_eq!(
            module.parameters_raw(),
            r#"{ "rate" : 0.5000000298023224 }"#
        );
        let ModNodeConfig::Module(old) = old[0].node(synth_sequencer::ModNodeId::new(0)).unwrap()
        else {
            unreachable!()
        };
        assert_eq!(
            module.parameters()["rate"].value().as_f32().to_bits(),
            old.params["rate"].to_bits()
        );
    }

    #[test]
    fn actual_graph_validator_and_capture_reject_the_same_invalid_topologies() {
        let base = graph();
        let original = base["connections"].as_array().unwrap()[0].clone();
        for connections in [
            json!([original.clone(), original.clone()]),
            json!([original.clone(), {"from":1,"from_port":"out","to":5,"to_port":"in"}]),
            json!([{"from":999,"from_port":"out","to":5,"to_port":"in"}]),
            json!([{"from":0,"from_port":"out","to":999,"to_port":"in"}]),
            json!([{"from":5,"from_port":"out","to":0,"to_port":"in"}]),
            json!([{"from":0,"from_port":"out","to":1,"to_port":"in"},{"from":1,"from_port":"out","to":0,"to_port":"in"}]),
            json!([{"from":0,"from_port":"out","to":0,"to_port":"in"}]),
        ] {
            let mut value = base.clone();
            value["connections"] = connections;
            let old: ModGraph = serde_json::from_value(value.clone()).unwrap();
            assert!(old.validate().is_err());
            assert!(SavedLegacyModPool::parse(&json!([value]).to_string(), pool_limits()).is_err());
        }
    }
    fn refuses(value: &serde_json::Value) {
        assert!(
            SavedLegacyModPool::parse(&json!([value]).to_string(), pool_limits()).is_err(),
            "accepted {value}"
        );
    }
    #[test]
    fn closed_objects_reject_unknown_fields_in_every_node_and_target_family() {
        for key in ["0", "1", "2", "3", "4", "5"] {
            let mut value = graph();
            let body = value["nodes"][key]
                .as_object_mut()
                .unwrap()
                .values_mut()
                .next()
                .unwrap();
            body["unknown"] = json!(1);
            refuses(&value);
        }
        for key in ["5", "6", "8"] {
            let mut value = graph();
            let body = value["nodes"][key]["Target"]["target"]
                .as_object_mut()
                .unwrap()
                .values_mut()
                .next()
                .unwrap();
            body["unknown"] = json!(1);
            refuses(&value);
        }
        for (pointer, field) in [
            ("", "future"),
            ("/color", "alpha"),
            ("/node_positions/0", "z"),
        ] {
            let mut value = graph();
            value.pointer_mut(pointer).unwrap()[field] = json!(1);
            refuses(&value);
        }
        for (pointer, replacement) in [
            ("/nodes/0", json!({"Unknown":{}})),
            ("/nodes/7/Target/target", json!({"Global":"Tempo"})),
            ("/nodes/5/Target/target/Instrument/param", json!("Unknown")),
            ("/nodes/6/Target/target/Track/param", json!("Unknown")),
            ("/nodes/2/Transport/source", json!("Unknown")),
            ("/nodes/4/AudioTap/source", json!("Unknown")),
            ("/nodes/5/Target/combine", json!("Multiply")),
        ] {
            let mut value = graph();
            *value.pointer_mut(pointer).unwrap() = replacement;
            refuses(&value);
        }
    }

    #[test]
    fn missing_required_fields_nulls_invalid_numbers_and_orphan_metadata_refuse() {
        for (pointer, field) in [
            ("", "id"),
            ("", "name"),
            ("/nodes/0/Module", "module_type"),
            ("/nodes/1/Macro", "name"),
            ("/nodes/4/AudioTap", "source"),
            ("/nodes/5/Target", "target"),
            ("/nodes/8/Target/target/Module", "param_id"),
            ("/connections/0", "from"),
            ("/connections/0", "from_port"),
            ("/connections/0", "to"),
            ("/connections/0", "to_port"),
        ] {
            let mut value = graph();
            let _removed = value
                .pointer_mut(pointer)
                .unwrap()
                .as_object_mut()
                .unwrap()
                .remove(field);
            refuses(&value);
        }
        for (pointer, replacement) in [
            ("/nodes", json!(null)),
            ("/connections", json!(null)),
            ("/assigned_tracks", json!(null)),
            ("/description", json!(null)),
            ("/scope", json!("global")),
            ("/nodes/0/Module/params", json!(null)),
            ("/nodes/0/Module/seed", json!(-1)),
            ("/nodes/0/Module/seed", json!(1.5)),
            ("/nodes/0/Module/params/rate", json!(true)),
            ("/nodes/0/Module/params/rate", json!("1")),
            ("/nodes/0/Module/params/rate", json!(null)),
            ("/nodes/1/Macro/value", json!(-0.001)),
            ("/nodes/1/Macro/value", json!(1.1)),
            ("/nodes/3/MidiCc/cc", json!(128)),
            ("/nodes/3/MidiCc/channel", json!(256)),
            ("/nodes/5/Target/amount", json!(null)),
            ("/nodes/8/Target/target/Module/instance", json!(65536)),
            ("/node_positions/0/x", json!(null)),
            ("/color/r", json!(256)),
        ] {
            let mut value = graph();
            *value.pointer_mut(pointer).unwrap() = replacement;
            refuses(&value);
        }
        for (name, value) in [
            ("node_descriptions", json!({"999":"orphan"})),
            ("node_positions", json!({"999":{"x":0,"y":0}})),
        ] {
            let mut input = graph();
            input[name] = value;
            refuses(&input);
        }
        let body = graph().to_string();
        for replacement in ["1e100", "1e-100", "NaN"] {
            let raw = format!(
                "[{}]",
                body.replace("\"rate\":0.5", &format!("\"rate\":{replacement}"))
            );
            assert!(SavedLegacyModPool::parse(&raw, pool_limits()).is_err());
        }
        let raw = format!(
            "[{}]",
            body.replace("\"value\":0.25", "\"value\":1.0000000000000000001")
        );
        assert!(SavedLegacyModPool::parse(&raw, pool_limits()).is_err());
    }

    #[test]
    fn duplicate_literal_and_normalized_keys_cannot_vanish_in_maps() {
        let kind = serde_json::to_string(&ModuleType::Lfo).unwrap();
        let nodes = [
            r#"{"0":{"Macro":{"name":"a"}},"0":{"Macro":{"name":"b"}}}"#.to_owned(),
            r#"{"01":{"Macro":{"name":"a"}},"1":{"Macro":{"name":"b"}}}"#.to_owned(),
            r#"{"\u0031":{"Macro":{"name":"a"}},"1":{"Macro":{"name":"b"}}}"#.to_owned(),
            format!(
                "{{\"0\":{{\"Module\":{{\"module_type\":{kind},\"params\":{{\"rate\":1,\"rate\":2}}}}}}}}"
            ),
            r#"{"0":{"Macro":{"name":"a","name":"b"}}}"#.to_owned(),
        ];
        for nodes in nodes {
            let text = format!("[{{\"id\":0,\"name\":\"dup\",\"nodes\":{nodes}}}]");
            assert!(SavedLegacyModPool::parse(&text, pool_limits()).is_err());
        }
        for raw in [
            r#"[{"id":0,"id":1,"name":"dup"}]"#,
            r#"[{"id":0,"name":"a"},{"id":0,"name":"b"}]"#,
            r#"[{"id":0,"name":"x","nodes":{"0":{"Macro":{"name":"a"}}},"node_descriptions":{"0":"a","00":"b"}}]"#,
        ] {
            assert!(SavedLegacyModPool::parse(raw, pool_limits()).is_err());
        }
    }

    #[test]
    fn exact_byte_and_collection_budgets_pass_and_each_one_under_refuses() {
        let text = json!([graph()]).to_string();
        let exact = LegacyModPoolLimits {
            bytes: LegacyModPoolBytes::new(text.len()),
            graphs: LegacyModGraphCount::new(1),
            nodes: LegacyModNodeCount::new(10),
            nodes_per_graph: LegacyModNodeCount::new(10),
            edges: LegacyModEdgeCount::new(2),
            edges_per_graph: LegacyModEdgeCount::new(2),
            assignments: LegacyModAssignmentCount::new(3),
            parameters: LegacyModParameterCount::new(1),
            parameters_per_module: LegacyModParameterCount::new(1),
        };
        assert!(SavedLegacyModPool::parse(&text, exact).is_ok());
        for limit in [
            LegacyModPoolLimits {
                bytes: LegacyModPoolBytes::new(text.len() - 1),
                ..exact
            },
            LegacyModPoolLimits {
                graphs: LegacyModGraphCount::new(0),
                ..exact
            },
            LegacyModPoolLimits {
                nodes: LegacyModNodeCount::new(9),
                ..exact
            },
            LegacyModPoolLimits {
                nodes_per_graph: LegacyModNodeCount::new(9),
                ..exact
            },
            LegacyModPoolLimits {
                edges: LegacyModEdgeCount::new(1),
                ..exact
            },
            LegacyModPoolLimits {
                edges_per_graph: LegacyModEdgeCount::new(1),
                ..exact
            },
            LegacyModPoolLimits {
                assignments: LegacyModAssignmentCount::new(2),
                ..exact
            },
            LegacyModPoolLimits {
                parameters: LegacyModParameterCount::new(0),
                ..exact
            },
            LegacyModPoolLimits {
                parameters_per_module: LegacyModParameterCount::new(0),
                ..exact
            },
        ] {
            assert!(SavedLegacyModPool::parse(&text, limit).is_err());
            assert!(SavedLegacyModPool::parse(&text, exact).is_ok());
        }
        let zero = LegacyModPoolLimits {
            bytes: LegacyModPoolBytes::new(2),
            graphs: LegacyModGraphCount::new(0),
            nodes: LegacyModNodeCount::new(0),
            nodes_per_graph: LegacyModNodeCount::new(0),
            edges: LegacyModEdgeCount::new(0),
            edges_per_graph: LegacyModEdgeCount::new(0),
            assignments: LegacyModAssignmentCount::new(0),
            parameters: LegacyModParameterCount::new(0),
            parameters_per_module: LegacyModParameterCount::new(0),
        };
        assert!(SavedLegacyModPool::parse("[]", zero).is_ok());
    }

    #[test]
    fn totals_are_shared_across_graphs_and_modules_instead_of_resetting_per_graph() {
        let mut second = graph();
        second["id"] = json!(1);
        let text = json!([graph(), second]).to_string();
        let exact = LegacyModPoolLimits {
            graphs: LegacyModGraphCount::new(2),
            nodes: LegacyModNodeCount::new(20),
            nodes_per_graph: LegacyModNodeCount::new(10),
            edges: LegacyModEdgeCount::new(4),
            edges_per_graph: LegacyModEdgeCount::new(2),
            assignments: LegacyModAssignmentCount::new(6),
            parameters: LegacyModParameterCount::new(2),
            parameters_per_module: LegacyModParameterCount::new(1),
            ..pool_limits()
        };
        assert!(SavedLegacyModPool::parse(&text, exact).is_ok());
        for limit in [
            LegacyModPoolLimits {
                nodes: LegacyModNodeCount::new(19),
                ..exact
            },
            LegacyModPoolLimits {
                edges: LegacyModEdgeCount::new(3),
                ..exact
            },
            LegacyModPoolLimits {
                assignments: LegacyModAssignmentCount::new(5),
                ..exact
            },
            LegacyModPoolLimits {
                parameters: LegacyModParameterCount::new(1),
                ..exact
            },
        ] {
            assert!(SavedLegacyModPool::parse(&text, limit).is_err());
        }
    }

    #[test]
    fn all_target_and_transport_enumerators_match_actual_v1_deserialization() {
        for param in synth_sequencer::AutoInstrumentParam::ALL {
            let value = json!({"id":0,"name":"target","nodes":{"0":{"Target":{"target":{"Instrument":{"instrument":0,"param":param}}}}}});
            let old: ModGraph = serde_json::from_value(value.clone()).unwrap();
            old.validate().unwrap();
            let pool = capture(&value);
            assert!(matches!(
                node(&pool, 0).config(),
                LegacyModConfig::Target {
                    target: LegacyModTarget::Instrument { .. },
                    ..
                }
            ));
        }
        for param in synth_sequencer::TrackParam::ALL {
            for track in [None, Some(0_u16), Some(u16::MAX)] {
                let value = json!({"id":0,"name":"target","nodes":{"0":{"Target":{"target":{"Track":{"track":track,"param":param}}}}}});
                let old: ModGraph = serde_json::from_value(value.clone()).unwrap();
                old.validate().unwrap();
                let pool = capture(&value);
                let LegacyModConfig::Target {
                    target: LegacyModTarget::Track { track: actual, .. },
                    ..
                } = node(&pool, 0).config()
                else {
                    unreachable!()
                };
                assert_eq!(actual.map(|id| id.get()), track);
            }
        }
        for source in ["BeatPhase", "BarPhase", "Tempo", "PositionBeats"] {
            let value =
                json!({"id":0,"name":"transport","nodes":{"0":{"Transport":{"source":source}}}});
            let old: ModGraph = serde_json::from_value(value.clone()).unwrap();
            old.validate().unwrap();
            let _pool = capture(&value);
        }
    }

    #[test]
    fn direct_scalar_midpoints_and_optional_seed_presence_match_real_v1_wire() {
        let mut value = graph();
        value["nodes"]["0"]["Module"]["seed"] = json!(null);
        let text = json!([value])
            .to_string()
            .replace("0.5", "0.5000000298023224")
            .replace("0.25", "0.5000000298023224");
        let old: Vec<ModGraph> = serde_json::from_str(&text).unwrap();
        let pool = SavedLegacyModPool::parse(&text, pool_limits()).unwrap();
        let LegacyModConfig::Macro { value, .. } = node(&pool, 1).config() else {
            unreachable!()
        };
        let ModNodeConfig::Macro(old_macro) =
            old[0].node(synth_sequencer::ModNodeId::new(1)).unwrap()
        else {
            unreachable!()
        };
        assert_eq!(
            value.as_normalized().as_f32().to_bits(),
            old_macro.value.as_f32().to_bits()
        );
        assert_eq!(
            node(&pool, 0).position().unwrap().y.as_f32().to_bits(),
            old[0].node_positions[&synth_sequencer::ModNodeId::new(0)]
                .y
                .to_bits()
        );
        let LegacyModConfig::Module(module) = node(&pool, 0).config() else {
            unreachable!()
        };
        assert_eq!(module.seed(), None);
        assert_eq!(field(node(&pool, 0).fields(), "seed").raw(), Some("null"));
        let mut source = graph();
        source["nodes"]["0"]["Module"]
            .as_object_mut()
            .unwrap()
            .remove("seed");
        let absent = capture(&source);
        assert!(field(node(&absent, 0).fields(), "seed").defaulted());
        for param in synth_sequencer::AutoInstrumentParam::ALL {
            let source = json!({"id":0,"name":"target","nodes":{"0":{"Target":{"target":{"Instrument":{"instrument":0,"param":param}}}}}});
            let pool = capture(&source);
            let LegacyModConfig::Target {
                target: LegacyModTarget::Instrument { param: got, .. },
                ..
            } = node(&pool, 0).config()
            else {
                unreachable!()
            };
            assert_eq!(format!("{got:?}"), format!("{param:?}"));
        }
        for param in synth_sequencer::TrackParam::ALL {
            let source = json!({"id":0,"name":"target","nodes":{"0":{"Target":{"target":{"Track":{"param":param}}}}}});
            let pool = capture(&source);
            let LegacyModConfig::Target {
                target: LegacyModTarget::Track { param: got, .. },
                ..
            } = node(&pool, 0).config()
            else {
                unreachable!()
            };
            assert_eq!(format!("{got:?}"), format!("{param:?}"));
        }
    }
    #[test]
    fn source_map_key_lexical_domain_matches_actual_v1_identity_decoder() {
        for key in [
            "0",
            " 0",
            "0 ",
            "00",
            "01",
            "+0",
            "-0",
            "4294967295",
            "4294967296",
            "x",
            "",
        ] {
            let raw = format!(
                "{{\"id\":0,\"name\":\"keys\",\"nodes\":{{{}:{{\"Macro\":{{\"name\":\"m\"}}}}}}}}",
                serde_json::to_string(key).unwrap()
            );
            let old = serde_json::from_str::<ModGraph>(&raw);
            let new = SavedLegacyModPool::parse(&format!("[{raw}]"), pool_limits());
            assert_eq!(
                new.is_ok(),
                old.is_ok(),
                "key={key:?}; old={old:?}, new={new:?}"
            );
        }
    }
}
#[path = "support/application_operation_adapters.rs"]
mod application_operation_adapters;
#[path = "support/application_v2_coexistence.rs"]
mod application_v2_coexistence;

#[test]
fn frozen_converter_interpretation_matches_actual_param_value_and_effective_setters() {
    use synth_project_v2::format::LegacyProjectVersion;
    use synth_v1_import::conversion::{
        catalogue::Catalogue,
        parameters::{InterpretedParameter, ModuleValues},
    };
    let catalogue = Catalogue::builtin().unwrap();
    for kind in KINDS {
        let frozen = catalogue.module(LegacyProjectVersion::V1_1, kind).unwrap();
        let (mut host, descriptor) = Host::new(kind);
        let mut values = ModuleValues::new(frozen);
        for parameter in &descriptor.parameters {
            let frozen_parameter = frozen
                .parameter(&parameter.type_id, LegacyParameterLookup::GlobalEffect)
                .unwrap();
            let mut sources: Vec<String> = [
                "true",
                "false",
                "0",
                "-0",
                "-0.0",
                "0.1",
                "0.10000000000000002",
                "0.99999999999999999",
                "16777217",
                "2147483647",
                "2147483648",
                "-2147483649",
                "1e-100",
                "-1e-100",
                "3.4028235e38",
                "-3.4028235e38",
                "\"unknown_choice\"",
                "1e100",
                "-1e100",
                "3.4028236e38",
                "{\"sample_id\":18446744073709551615}",
            ]
            .into_iter()
            .map(str::to_owned)
            .collect();
            for choice in parameter.choices.as_deref().unwrap_or_default() {
                sources.push(serde_json::to_string(&choice.id).unwrap());
            }
            for source in sources {
                let actual: ParamValue = serde_json::from_str(&source).unwrap();
                let interpreted = InterpretedParameter::decode(frozen_parameter, &source).unwrap();
                assert_eq!(interpreted.source(), source);
                if let Some(scalar) = interpreted.scalar() {
                    assert_eq!(
                        scalar.to_bits(),
                        actual.to_f32(parameter).to_bits(),
                        "{kind:?} {} {source}",
                        parameter.type_id
                    );
                } else {
                    assert!(matches!(
                        actual,
                        ParamValue::SampleId {
                            sample_id: u64::MAX
                        }
                    ));
                    assert_eq!(
                        serde_json::to_value(interpreted.requested()).unwrap(),
                        serde_json::to_value(actual.to_param(parameter)).unwrap()
                    );
                }
                let request = actual.to_param(parameter);
                assert!(request.same_kind(interpreted.requested()));
                assert_eq!(
                    request.as_f32().to_bits(),
                    interpreted.requested().as_f32().to_bits()
                );
                host.set(request);
                let before = serde_json::to_string(values.values()).unwrap();
                let actual_nonfinite = values.values().iter().any(|parameter| {
                    let value = match &host {
                        Host::Module(value) => value.get_param(parameter),
                        Host::Effect(value) => value.get_param(parameter),
                    }
                    .unwrap();
                    !value.is_finite()
                });
                let applied = values.apply(*interpreted.requested());
                if actual_nonfinite {
                    assert!(matches!(
                        applied,
                        Err(synth_v1_import::conversion::parameters::ParameterError::Nonfinite)
                    ));
                    assert_eq!(serde_json::to_string(values.values()).unwrap(), before);
                    host = Host::new(kind).0;
                    values = ModuleValues::new(frozen);
                    continue;
                }
                let snapshot = host.snapshot(kind);
                let applied = applied.unwrap();
                if let Some(effective) = applied.effective() {
                    let getter = match &host {
                        Host::Module(value) => value.get_param(&parameter.id),
                        Host::Effect(value) => value.get_param(&parameter.id),
                    }
                    .unwrap();
                    assert_eq!(effective.as_f32().to_bits(), getter.to_bits());
                    assert_eq!(
                        applied.setter_changed_value(),
                        applied.requested().as_f32().to_bits() != getter.to_bits()
                    );
                } else {
                    assert_eq!(applied.disposition(), synth_v1_import::conversion::parameters::ParameterDisposition::IgnoredForeignSampleIdentity);
                    assert!(applied.changes().is_empty());
                    assert_eq!(serde_json::to_string(values.values()).unwrap(), before);
                }
                let unknown = match &actual {
                    ParamValue::Choice(id) => !parameter
                        .choices
                        .as_deref()
                        .unwrap_or_default()
                        .iter()
                        .any(|choice| choice.id == *id),
                    _ => false,
                };
                assert_eq!(interpreted.unknown_choice_fell_back_to_zero(), unknown);
                if let Some(scalar) = interpreted.scalar() {
                    assert_eq!(
                        interpreted.parameter_type_changed_value(),
                        scalar.to_bits() != applied.requested().as_f32().to_bits()
                    );
                }
                assert_eq!(snapshot.len(), values.values().len());
                for expected in snapshot {
                    let observed = values
                        .values()
                        .iter()
                        .find(|p| p.same_kind(&expected))
                        .unwrap();
                    assert_eq!(
                        observed.as_f32().to_bits(),
                        expected.as_f32().to_bits(),
                        "{kind:?} {} {source}: {expected:?} != {observed:?}",
                        parameter.type_id
                    );
                }
            }
        }
    }
}

#[path = "support/best_effort_graph_parts.rs"]
mod best_effort_graph_parts;

#[path = "support/best_effort_sample_library.rs"]
mod best_effort_sample_library;

#[path = "support/best_effort_sampler.rs"]
mod best_effort_sampler;

#[path = "support/best_effort_matrix.rs"]
mod best_effort_matrix;

#[path = "support/best_effort_corpus.rs"]
mod best_effort_corpus;

#[path = "support/best_effort_project.rs"]
mod best_effort_project;

#[test]
fn ignored_global_param_value_shape_admission_uses_the_actual_v1_untagged_decoder() {
    use std::sync::Arc;
    use synth_project_v2::{
        format::{FormatReadLimits, LegacyProjectVersion},
        identity::GraphId,
        json::CanonicalJsonDepth,
    };
    use synth_v1_import::conversion::{
        catalogue::Catalogue,
        parameter_object::{ParameterTarget, convert_parameters},
        report::Omission,
        source::*,
    };
    assert!(serde_json::from_str::<ParamValue>("[5]").is_err());
    for raw in [
        "[5]",
        r#"{"sample_id":5,"x":1}"#,
        "1e40",
        "0.875",
        "null",
        "true",
        r#""choice""#,
        r#"{"sample_id":5}"#,
        "[5,6]",
    ] {
        let accepted = serde_json::from_str::<ParamValue>(raw).is_ok();
        let source=Arc::new(SourceDocument::decode(Arc::from(format!(r#"{{"file_type":"project","version":"1.1","module":{{"parameters":{{"future":{raw}}}}}}}"#)),SourceLimits{envelope:FormatReadLimits::DEFAULT,values:JsonValueCount::new(1000),pointer_bytes:JsonPointerBytes::new(10000)}).unwrap());
        let catalogue = Catalogue::builtin().unwrap();
        let converted = convert_parameters(
            source,
            JsonPointer::parse("/module/parameters".into()).unwrap(),
            ParameterTarget {
                graph: GraphId::try_from(90).unwrap(),
                node: owner(),
            },
            catalogue
                .module(LegacyProjectVersion::V1_1, ModuleType::Delay)
                .unwrap(),
            LegacyParameterLookup::GlobalEffect,
        )
        .unwrap();
        let (_, trace) = converted.into_parts();
        let rows: Vec<_> = trace.omitted_global_values().collect();
        assert_eq!(rows.len(), 1);
        let matches_source = match rows[0].1 {
            Omission::SourceIgnored => accepted,
            Omission::InvalidValue => !accepted,
            _ => false,
        };
        assert!(matches_source, "{raw}: V1 accepted={accepted}");
        if raw == "0.875" {
            for lookup in [
                LegacyParameterLookup::GlobalEffect,
                LegacyParameterLookup::Patch,
            ] {
                let capture = Arc::new(SourceCapture::plain(br#"{"file_type":"project","version":"1.1","module":{"parameters":{"time_left":0.875}}}"#, CaptureLimits {
                    members: SourceMemberCount::new(1), names: SourceNameBytes::new(100), payload: SourcePayloadBytes::new(1_000_000),
                    values: JsonValueCount::new(1000), pointers: JsonPointerBytes::new(10000), depth: CanonicalJsonDepth::MAX, primary: FormatReadLimits::DEFAULT,
                }).unwrap());
                let active = capture.primary().clone();
                let (mut candidate, assets) = canonical_fixture::fixture();
                let authority = synth_project_v2::authoring::AllocationAuthority::open(
                    candidate.allocation.clone(),
                );
                let mut batch = authority.begin();
                let node = batch.allocate().unwrap();
                let converted = convert_parameters(
                    active.clone(),
                    JsonPointer::parse("/module/parameters".into()).unwrap(),
                    ParameterTarget {
                        graph: candidate.master.effects.id,
                        node,
                    },
                    catalogue
                        .module(LegacyProjectVersion::V1_1, ModuleType::Delay)
                        .unwrap(),
                    lookup,
                )
                .unwrap();
                let (definition, trace) = converted.into_parts();
                assert_eq!(
                    serde_json::to_value(&definition).unwrap()["delay"]["time_left"],
                    0.875
                );
                assert_eq!(
                    trace.source_wire_recoveries().count(),
                    usize::from(!accepted)
                );
                candidate
                    .master
                    .effects
                    .nodes
                    .push(synth_project_v2::graph::GraphNode {
                        id: node,
                        description: "Wire admission control".into(),
                        definition,
                    });
                candidate.master.effect_order.push(node);
                candidate.allocation = batch.candidate_snapshot(&authority).unwrap();
                let native = candidate.validate(&assets).unwrap();
                use synth_v1_import::conversion::report::*;
                let mut builder = ReportBuilder::new_v4(
                    capture,
                    &native,
                    &catalogue,
                    ReportLimits {
                        entries: ReportEntries::new(1000),
                        encoded_bytes: ReportBytes::new(1_000_000),
                        native_capture_bytes: ReportBytes::new(5_000_000),
                        native_index_values: JsonValueCount::new(100_000),
                        native_index_pointer_bytes: JsonPointerBytes::new(5_000_000),
                    },
                )
                .unwrap();
                trace.emit_report(&mut builder).unwrap();
                let report = builder.finish().unwrap();
                let rows: Vec<_> = report
                    .entries()
                    .filter(|row| row.path().as_str() == "/module/parameters/time_left")
                    .collect();
                let policy = if lookup == LegacyParameterLookup::GlobalEffect {
                    "v1_global_wire_rejection_native_authored_recovery_v1"
                } else {
                    "v1_patch_wire_rejection_native_authored_recovery_v1"
                };
                assert_eq!(rows.iter().filter(|row| matches!(row.action(), ReportAction::Normalized {reason: Normalization::SourceRepair, policy: actual, ..} if actual.as_str() == policy)).count(), usize::from(!accepted));
                if !accepted {
                    assert!(
                        !rows
                            .iter()
                            .any(|row| matches!(row.action(), ReportAction::Exact { .. }))
                    );
                }
            }
        }
        println!("ignored global {raw}: V1 accepted={accepted}");
    }
}

#[path = "../../synth_v1_import/tests/support/root_composition_source.rs"]
mod root_composition_source;
#[test]
fn complete_conversion_focus_policy_matches_actual_v1_source_identity_and_order() {
    for version in ["1.0", "1.1"] {
        for mode in 0..4 {
            let (source, expected) = root_composition_source::focus_case(version, mode);
            let actual: pertylizer::project::ProjectFile =
                serde_json::from_str(&source.to_string()).unwrap();
            assert_eq!(
                actual
                    .resolved_active_instrument()
                    .map(synth_core::InstrumentId::as_u64),
                expected
            );
        }
    }
}
#[test]
fn root_composition_source_fixture_is_admitted_by_the_actual_v1_project_decoder() {
    for version in ["1.0", "1.1"] {
        let mut source = root_composition_source::project();
        source["version"] = serde_json::json!(version);
        let actual: pertylizer::project::ProjectFile =
            serde_json::from_str(&source.to_string()).unwrap();
        assert_eq!(actual.instruments.len(), 2);
        assert_eq!(actual.active_instrument_id, 9);
        assert_eq!(actual.song.tracks().count(), 2);
        assert_eq!(actual.song.return_busses().len(), 2);
        assert_eq!(actual.song.patterns().count(), 1);
        assert_eq!(actual.song.arrangement().len(), 2);
        assert_eq!(actual.song.mod_graph_pool().len(), 1);
        let grid = &actual.song.mod_graph_pool()[0];
        assert!(matches!(
            grid.node(synth_sequencer::ModNodeId::new(10)),
            Some(synth_sequencer::ModNodeConfig::AudioTap(
                synth_sequencer::mod_grid::AudioTapNode {
                    source: synth_sequencer::AudioTapSource::Master,
                }
            ))
        ));
        let Some(synth_sequencer::ModNodeConfig::AudioTap(
            synth_sequencer::mod_grid::AudioTapNode {
                source: synth_sequencer::AudioTapSource::Track(track),
            },
        )) = grid.node(synth_sequencer::ModNodeId::new(11))
        else {
            panic!("track tap")
        };
        assert_eq!(
            actual
                .song
                .tracks()
                .find(|value| value.id == *track)
                .unwrap()
                .instrument,
            synth_core::InstrumentId::new(7)
        );
        let Some(synth_sequencer::ModNodeConfig::Module(script)) =
            grid.node(synth_sequencer::ModNodeId::new(12))
        else {
            panic!("fresh Script host")
        };
        assert_eq!(script.module_type, synth_core::ModuleType::Script);
        assert_eq!(script.params.get("Amount"), Some(&0.75));
        assert_eq!(script.seed, Some(u64::MAX));
        let Some(synth_sequencer::ModNodeConfig::Module(sampler)) =
            grid.node(synth_sequencer::ModNodeId::new(13))
        else {
            panic!("Sampler host")
        };
        assert_eq!(sampler.module_type, synth_core::ModuleType::Sampler);
        assert_eq!(sampler.params.get("sample_select"), Some(&0.0));
        assert_eq!(sampler.seed, Some(u64::MAX));
        let Some(synth_sequencer::ModNodeConfig::Module(matrix)) =
            grid.node(synth_sequencer::ModNodeId::new(14))
        else {
            panic!("Matrix host")
        };
        assert_eq!(matrix.module_type, synth_core::ModuleType::ModMatrix);
        assert_eq!(
            matrix.params.get("slot_1_source"),
            Some(&(f32::from(u16::try_from(synth_core::ModSource::Lfo(1).index()).unwrap())))
        );
        assert_eq!(matrix.params.get("slot_1_amount"), Some(&-0.375));

        let runtime = pertylizer::mod_grid_build::build_mod_grid_runtime(&actual.song);
        let instance = runtime.instances.first().unwrap();
        let ids: std::collections::BTreeMap<_, _> = instance.node_modules.iter().copied().collect();
        assert_eq!(ids[&synth_sequencer::ModNodeId::new(9)].instance, 1);
        assert_eq!(ids[&synth_sequencer::ModNodeId::new(16)].instance, 2);
        let matrix = instance
            .dsp
            .get_module(ids[&synth_sequencer::ModNodeId::new(14)])
            .unwrap();
        let slot = &matrix.mod_routings().unwrap()[0];
        assert_eq!(
            slot.source,
            Some(synth_core::SrcAddr::module(
                synth_core::ModuleType::Lfo,
                2,
                "out"
            ))
        );
        assert_eq!(
            slot.destination,
            Some(synth_core::DestAddr::new(
                synth_core::ModuleType::Filter,
                1,
                "cutoff"
            ))
        );
        assert!(matrix.scripts().unwrap().iter().all(Option::is_none));
        assert_eq!(
            serde_json::to_value(&actual.song.mod_graph_pool()[0].assigned_tracks).unwrap(),
            serde_json::json!([1, 1, 999])
        );
    }
}

#[path = "../../synth_v1_import/tests/support/mod_grid_unhosted_source.rs"]
mod mod_grid_unhosted_source;
#[test]
fn unhosted_mod_grid_fixture_matches_production_factory_refusal_and_standalone_setter_laws() {
    for kind in ModuleType::all() {
        assert_eq!(
            module_factory::create_voice_module(kind).is_some(),
            kind.is_voice_module(),
            "{kind:?}"
        );
    }
    for version in ["1.0", "1.1"] {
        let mut source = root_composition_source::project();
        source["version"] = json!(version);
        for (key, value) in mod_grid_unhosted_source::fields().as_object().unwrap() {
            source["song"]["mod_graphs"][0][key] = value.clone();
        }
        let actual: pertylizer::project::ProjectFile =
            serde_json::from_str(&source.to_string()).unwrap();
        let runtime = pertylizer::mod_grid_build::build_mod_grid_runtime(&actual.song);
        assert_eq!(runtime.instances.len(), 1);
        let instance = &runtime.instances[0];
        let hosted: std::collections::BTreeMap<_, _> =
            instance.node_modules.iter().copied().collect();
        for key in [2, 3, 4, 5] {
            assert!(!hosted.contains_key(&synth_sequencer::ModNodeId::new(key)));
        }
        for key in [7, 8, 10] {
            assert!(hosted.contains_key(&synth_sequencer::ModNodeId::new(key)));
        }
        assert_eq!(instance.targets.len(), 2);
        assert!(
            instance
                .targets
                .iter()
                .all(|target| target.source.is_none())
        );
        for kind in [
            ModuleType::Chorus,
            ModuleType::Delay,
            ModuleType::LevelMeter,
            ModuleType::Compressor,
        ] {
            assert!(module_factory::create_voice_module(kind).is_none());
        }
        let (mut chorus, descriptor) = module_factory::create_effect(ModuleType::Chorus).unwrap();
        let synth_sequencer::ModNodeConfig::Module(saved) = actual.song.mod_graph_pool()[0]
            .node(synth_sequencer::ModNodeId::new(2))
            .unwrap()
        else {
            panic!("module")
        };
        for (key, value) in &saved.params {
            if let Some(parameter) = descriptor
                .parameters
                .iter()
                .find(|parameter| parameter.type_id == *key)
            {
                chorus.set_param(parameter.id.with_f32(*value));
            }
        }
        for (key, expected) in [("rate", 0.1), ("voices", 4.0), ("mix", 0.375)] {
            let parameter = descriptor
                .parameters
                .iter()
                .find(|parameter| parameter.type_id == key)
                .unwrap();
            assert_eq!(chorus.get_param(&parameter.id), Some(expected));
        }
    }
}

#[test]
fn automation_source_loader_keeps_duplicate_ticks_and_applies_normalized_value_decode() {
    use synth_project_v2::format::FormatReadLimits;
    use synth_v1_import::conversion::{project::*, source::*};
    for version in ["1.0", "1.1"] {
        let mut source = root_composition_source::project();
        source["version"] = json!(version);
        source["song"]["patterns"][0]["automation"] = json!([{
            "target":{"Track":{"param":"Volume"}},
            "points":[
                {"tick":0,"value":-2.0,"curve":"Linear"},
                {"tick":10,"value":0.25,"curve":{"Step":null}},
                {"tick":10,"value":0.75,"curve":"Linear"},
                {"tick":20,"value":2.0,"curve":{"Exponential":127}}
            ]
        }]);
        let text = source.to_string();
        let actual: pertylizer::project::ProjectFile = serde_json::from_str(&text).unwrap();
        let pattern = actual
            .song
            .pattern(synth_sequencer::PatternId::new(4))
            .unwrap();
        let lane = &pattern.automation[0];
        assert_eq!(
            lane.points()
                .iter()
                .map(|point| point.tick.0)
                .collect::<Vec<_>>(),
            [0, 10, 10, 20]
        );
        assert_eq!(lane.points()[0].value.as_f32(), 0.0);
        assert_eq!(lane.points()[3].value.as_f32(), 1.0);
        assert_eq!(
            lane.value_at(synth_sequencer::PatternTick(10))
                .unwrap()
                .as_f32(),
            0.75
        );
        assert_eq!(
            lane.value_at(synth_sequencer::PatternTick(99))
                .unwrap()
                .as_f32(),
            1.0
        );
        let document = std::sync::Arc::new(
            SourceDocument::decode(
                text.into(),
                SourceLimits {
                    envelope: FormatReadLimits::DEFAULT,
                    values: JsonValueCount::new(100_000),
                    pointer_bytes: JsonPointerBytes::new(5_000_000),
                },
            )
            .unwrap(),
        );
        let fields = SourceRecordFieldCount::new(100);
        let record = ProjectSourceRecord::capture(
            document,
            JsonPointer::parse("/song/patterns/0".into()).unwrap(),
            ProjectRecordKind::Pattern,
            fields,
        )
        .unwrap();
        let mut budget = SourceAutomationBudget::new(SourceAutomationLimits {
            fields,
            lanes: SourceAutomationLaneCount::new(10),
            lanes_per_pattern: SourceAutomationLaneCount::new(10),
            points: SourceAutomationPointCount::new(100),
            points_per_lane: SourceAutomationPointCount::new(100),
        });
        let SourceAutomationArray::Present { entries, .. } =
            capture_pattern_automation(&record, &mut budget).unwrap()
        else {
            panic!("source lanes");
        };
        let native = prepare_automation_points(&entries[0]).unwrap();
        assert_eq!(
            native
                .points()
                .iter()
                .map(|point| point.at.as_u64())
                .collect::<Vec<_>>(),
            [0, 20]
        );
        for (native, source) in native
            .points()
            .iter()
            .zip([&lane.points()[0], &lane.points()[3]])
        {
            assert_eq!(native.value.as_normalized().as_f32(), source.value.as_f32());
        }
    }
    assert!(serde_json::from_str::<synth_sequencer::CurveType>(r#"{"Exponential":-128}"#).is_err());
    for raw in [r#"{"Step":5}"#, r#""Exponential""#, r#""Unknown""#] {
        assert!(serde_json::from_str::<synth_sequencer::CurveType>(raw).is_err());
    }
    let negative_zero: synth_core::NormalizedValue = serde_json::from_str("-0.0").unwrap();
    assert_eq!(negative_zero.as_f32().to_bits(), (-0.0_f32).to_bits());
    let narrowed: synth_core::NormalizedValue =
        serde_json::from_str("0.10000000000000002").unwrap();
    assert_eq!(narrowed.as_f32(), 0.1_f32);
    assert_ne!(f64::from(narrowed.as_f32()), 0.10000000000000002_f64);
    let decreasing: synth_sequencer::AutomationLane = serde_json::from_str(
        r#"{"target":{"Track":{"param":"Volume"}},"points":[[10,0.25,"Step"],[5,0.5,"Linear"],[10,0.75,"SCurve"]]}"#,
    ).unwrap();
    assert_eq!(
        decreasing
            .points()
            .iter()
            .map(|point| point.tick.0)
            .collect::<Vec<_>>(),
        [10, 5, 10]
    );
}

#[test]
fn automation_instrument_lookup_uses_lowest_voice_graph_id_before_descriptor_matching() {
    use synth_engine::{ModuleGraph, ModuleId};
    for kind in [ModuleType::Filter, ModuleType::Envelope] {
        let mut graph = ModuleGraph::new();
        for instance in [3, 2] {
            let (module, _) = module_factory::create_voice_module(kind).unwrap();
            graph.add_module_with_id(ModuleId::new(kind, instance), module);
        }
        assert_eq!(
            graph.find_module_by_type(kind),
            Some(ModuleId::new(kind, 2))
        );
    }
    let mut graph = ModuleGraph::new();
    for (kind, instance) in [(ModuleType::Filter, 3), (ModuleType::EnvelopeFollower, 2)] {
        let (module, _) = module_factory::create_voice_module(kind).unwrap();
        graph.add_module_with_id(ModuleId::new(ModuleType::Filter, instance), module);
    }
    let first = graph.find_module_by_type(ModuleType::Filter).unwrap();
    assert_eq!(first, ModuleId::new(ModuleType::Filter, 2));
    assert!(
        !graph
            .module_descriptor(first)
            .unwrap()
            .parameters
            .iter()
            .any(|parameter| matches!(parameter.id, Param::Filter(_)))
    );
}
