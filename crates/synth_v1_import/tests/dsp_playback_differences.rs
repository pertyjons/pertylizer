//! Conversion-report tests for explicit V1-to-V2 DSP execution differences.
#[path = "../../synth_project_v2/tests/support/note_rack_fixture.rs"]
mod fixture;

use std::sync::Arc;
use synth_core::params::ModuleType;
use synth_project_v2::{
    authoring::AllocationAuthority,
    document::ProjectDocument,
    format::{FormatReadLimits, LegacyProjectVersion},
    graph::GraphNode,
    json::CanonicalJsonDepth,
};
use synth_v1_import::{
    authoring::saved_parameters::LegacyParameterLookup,
    conversion::{catalogue::Catalogue, parameter_object::*, report::*, source::*},
};

fn pointer(path: &str) -> JsonPointer {
    JsonPointer::parse(path.to_owned()).unwrap()
}

fn source_document(parameters: &str) -> Arc<SourceCapture> {
    Arc::new(
        SourceCapture::plain(
            format!(r#"{{"file_type":"project","version":"1.1","module":{{"parameters":{parameters}}}}}"#)
                .as_bytes(),
            CaptureLimits {
                members: SourceMemberCount::new(1),
                names: SourceNameBytes::new(100),
                payload: SourcePayloadBytes::new(1_000_000),
                values: JsonValueCount::new(10_000),
                pointers: JsonPointerBytes::new(1_000_000),
                depth: CanonicalJsonDepth::MAX,
                primary: FormatReadLimits::DEFAULT,
            },
        )
        .unwrap(),
    )
}

fn limits() -> ReportLimits {
    ReportLimits {
        entries: ReportEntries::new(1000),
        encoded_bytes: ReportBytes::new(1_000_000),
        native_capture_bytes: ReportBytes::new(1_000_000),
        native_index_values: JsonValueCount::new(100_000),
        native_index_pointer_bytes: JsonPointerBytes::new(1_000_000),
    }
}

fn convert_and_report(kind: ModuleType, parameters: &str) -> (ProjectDocument, ConversionReport) {
    let source = source_document(parameters);
    let (mut data, assets) = fixture::fixture();
    let authority = AllocationAuthority::open(data.allocation.clone());
    let mut batch = authority.begin();
    let node = batch.allocate().unwrap();
    let catalogue = Catalogue::builtin().unwrap();
    let result = convert_parameters(
        source.primary().clone(),
        pointer("/module/parameters"),
        ParameterTarget {
            graph: data.master.effects.id,
            node,
        },
        catalogue.module(LegacyProjectVersion::V1_1, kind).unwrap(),
        LegacyParameterLookup::Patch,
    )
    .unwrap();
    let (definition, trace) = result.into_parts();
    data.master.effects.nodes.push(GraphNode {
        id: node,
        description: "Converted".into(),
        definition,
    });
    data.master.effect_order.push(node);
    data.allocation = batch.candidate_snapshot(&authority).unwrap();
    let document = data.validate(&assets).unwrap();
    let mut builder =
        ReportBuilder::new_v2(source.primary().clone(), &document, &catalogue, limits()).unwrap();
    trace.emit_report(&mut builder).unwrap();
    let report = builder.finish().unwrap();
    (document, report)
}

fn has_capability(report: &ConversionReport, capability_id: &str) -> bool {
    report.entries().any(|row| {
        matches!(
            row.action(),
            ReportAction::Unqualified { capability, .. } if capability.as_str() == capability_id
        )
    })
}

#[test]
fn phase2_converted_modules_report_explicit_dsp_playback_differences() {
    let (_, convolver) = convert_and_report(ModuleType::Convolver, r#"{"mix":0.5}"#);
    assert!(has_capability(
        &convolver,
        "v1_convolver_dry_alignment_latency"
    ));

    let (_, vocoder) = convert_and_report(ModuleType::PhaseVocoder, r#"{"mix":0.5}"#);
    assert!(has_capability(
        &vocoder,
        "v1_phase_vocoder_dry_alignment_latency"
    ));

    let (_, blur_unfrozen) =
        convert_and_report(ModuleType::SpectralBlur, r#"{"freeze":false,"mix":0.5}"#);
    assert!(has_capability(
        &blur_unfrozen,
        "v1_spectral_blur_dry_alignment_latency"
    ));
    assert!(!has_capability(
        &blur_unfrozen,
        "v1_spectral_blur_initial_freeze_capture"
    ));

    let (_, blur_frozen) =
        convert_and_report(ModuleType::SpectralBlur, r#"{"freeze":true,"mix":0.5}"#);
    assert!(has_capability(
        &blur_frozen,
        "v1_spectral_blur_dry_alignment_latency"
    ));
    assert!(has_capability(
        &blur_frozen,
        "v1_spectral_blur_initial_freeze_capture"
    ));

    let (_, granular_unfrozen) =
        convert_and_report(ModuleType::GranularFx, r#"{"freeze":false,"mix":0.5}"#);
    assert!(!has_capability(
        &granular_unfrozen,
        "v1_granular_fx_initial_freeze_capture"
    ));

    let (_, granular_frozen) =
        convert_and_report(ModuleType::GranularFx, r#"{"freeze":true,"mix":0.5}"#);
    assert!(has_capability(
        &granular_frozen,
        "v1_granular_fx_initial_freeze_capture"
    ));

    let (_, panner) = convert_and_report(
        ModuleType::SpatialPanner,
        r#"{"er_level":0.0,"direct_level":1.0,"x":0.7}"#,
    );
    assert!(has_capability(&panner, "v1_spatial_panner_cold_start_snap"));

    let (_, reverb) = convert_and_report(ModuleType::Reverb, r#"{"damping":0.7,"mix":0.5}"#);
    assert!(has_capability(
        &reverb,
        "v1_reverb_sample_rate_scaled_damping"
    ));
}

#[test]
fn voice_synth_graph_conversion_reports_vowel_cv_block_norm_difference_only_when_connected() {
    use serde_json::json;
    use synth_project_v2::{
        authoring::AllocationAuthority,
        editor::{EditorLayoutScope, EditorLayoutVersion, GraphLayout},
        identity::{ChannelId, InstrumentId, PatchId},
    };
    use synth_v1_import::{
        authoring::{
            copy::legacy_modules::connections::LegacyConnectionCount,
            saved_modules::SavedModuleCount,
        },
        conversion::graph_parts::*,
    };

    for connected in [false, true] {
        let edges = if connected {
            r#"[{"from":["env-1","out"],"to":["vox-1","vowel_cv"]}]"#
        } else {
            "[]"
        };
        let env_ty = serde_json::to_string(&ModuleType::Envelope).unwrap();
        let vs_ty = serde_json::to_string(&ModuleType::VoiceSynth).unwrap();
        let raw = format!(
            r#"{{"file_type":"project","version":"1.1","patch":{{"modules":[{{"id":"env-1","type":{env_ty},"position":{{"x":0,"y":0}}}},{{"id":"vox-1","type":{vs_ty},"position":{{"x":0,"y":0}}}}],"connections":{edges}}}}}"#
        );
        let capture = Arc::new(
            SourceCapture::plain(
                raw.as_bytes(),
                CaptureLimits {
                    members: SourceMemberCount::new(1),
                    names: SourceNameBytes::new(100),
                    payload: SourcePayloadBytes::new(1_000_000),
                    values: JsonValueCount::new(10_000),
                    pointers: JsonPointerBytes::new(1_000_000),
                    depth: CanonicalJsonDepth::MAX,
                    primary: FormatReadLimits::DEFAULT,
                },
            )
            .unwrap(),
        );
        let (mut data, assets) = fixture::fixture();
        let authority = AllocationAuthority::open(data.allocation.clone());
        let catalogue = Catalogue::builtin().unwrap();
        let mut initial = authority.begin();
        let targets =
            InstrumentGraphTargets::new(initial.allocate().unwrap(), initial.allocate().unwrap())
                .unwrap();
        let GraphConversion {
            outcome,
            mut allocation,
        } = convert_graph_parts(
            capture.primary().clone(),
            pointer("/patch"),
            targets,
            &catalogue,
            initial,
            GraphSourceLimits {
                modules: SavedModuleCount::new(16),
                connections: LegacyConnectionCount::new(16),
            },
        )
        .unwrap();
        let GraphConversionOutcome::Retained { parts, trace } = outcome else {
            panic!("expected retained patch parts");
        };
        let instrument: InstrumentId = allocation.allocate().unwrap();
        let patch: PatchId = allocation.allocate().unwrap();
        let channel: ChannelId = allocation.allocate().unwrap();
        let order: Vec<_> = parts.effects.nodes.iter().map(|node| node.id).collect();
        data.instruments.push(
            serde_json::from_value(json!({
                "id": instrument,
                "name": "Converted",
                "description": "",
                "category": "uncategorized",
                "color": null,
                "performance": {
                    "midi_channel": {"omni": {}},
                    "key_range": {"low": 0, "high": 127},
                    "transpose": 0.0,
                    "max_voices": 2,
                    "allocation_mode": "polyphonic",
                    "stealing_strategy": "none",
                    "oversampling": "one",
                    "unison_detune": 0.0,
                    "unison_spread": 0.0,
                    "velocity_amp_sensitivity": 1.0,
                    "velocity_filter_sensitivity": 0.0,
                    "tuning": {"kind": "project_default"},
                    "preview_octave": 0,
                    "glide_override": null,
                    "sidechain": null
                },
                "trim": 1.0,
                "patch": {
                    "id": patch,
                    "metadata": {
                        "name": "Converted",
                        "version": "1",
                        "description": null,
                        "notes": null,
                        "author": null,
                        "color": null,
                        "tags": []
                    },
                    "graph": parts.voice,
                    "output_trim": 1.0
                },
                "channel": {
                    "id": channel,
                    "mix": {"volume": 1.0, "pan": 0.0, "mute": false},
                    "inserts": parts.effects,
                    "insert_order": order
                }
            }))
            .unwrap(),
        );
        data.editor.layouts.push(GraphLayout {
            version: EditorLayoutVersion,
            id: allocation.allocate().unwrap(),
            scope: EditorLayoutScope::Instrument { instrument },
            nodes: parts.positions,
            groups: vec![],
            viewport: None,
        });
        data.allocation = allocation.candidate_snapshot(&authority).unwrap();
        let document = data.validate(&assets).unwrap();
        let mut builder = ReportBuilder::new_v4(capture, &document, &catalogue, limits()).unwrap();
        trace.emit_report(&mut builder).unwrap();
        let report = builder.finish().unwrap();
        assert_eq!(
            has_capability(&report, "v1_voice_synth_mid_quantum_block_norm"),
            connected,
            "VoiceSynth graph conversion report must match vowel_cv connected={connected}"
        );
    }

    // AmFormant reports v2_am_formant_per_sample_vowel_cv in the graph conversion report only when
    // vowel_cv is connected.
    for connected in [false, true] {
        let edges = if connected {
            r#"[{"from":["env-1","out"],"to":["amf-1","vowel_cv"]}]"#
        } else {
            "[]"
        };
        let env_ty = serde_json::to_string(&ModuleType::Envelope).unwrap();
        let amf_ty = serde_json::to_string(&ModuleType::AmFormant).unwrap();
        let raw = format!(
            r#"{{"file_type":"project","version":"1.1","patch":{{"modules":[{{"id":"env-1","type":{env_ty},"position":{{"x":0,"y":0}}}},{{"id":"amf-1","type":{amf_ty},"position":{{"x":0,"y":0}}}}],"connections":{edges}}}}}"#
        );
        let capture = Arc::new(
            SourceCapture::plain(
                raw.as_bytes(),
                CaptureLimits {
                    members: SourceMemberCount::new(1),
                    names: SourceNameBytes::new(100),
                    payload: SourcePayloadBytes::new(1_000_000),
                    values: JsonValueCount::new(10_000),
                    pointers: JsonPointerBytes::new(1_000_000),
                    depth: CanonicalJsonDepth::MAX,
                    primary: FormatReadLimits::DEFAULT,
                },
            )
            .unwrap(),
        );
        let (mut data, assets) = fixture::fixture();
        let authority = AllocationAuthority::open(data.allocation.clone());
        let catalogue = Catalogue::builtin().unwrap();
        let mut initial = authority.begin();
        let targets =
            InstrumentGraphTargets::new(initial.allocate().unwrap(), initial.allocate().unwrap())
                .unwrap();
        let GraphConversion {
            outcome,
            mut allocation,
        } = convert_graph_parts(
            capture.primary().clone(),
            pointer("/patch"),
            targets,
            &catalogue,
            initial,
            GraphSourceLimits {
                modules: SavedModuleCount::new(16),
                connections: LegacyConnectionCount::new(16),
            },
        )
        .unwrap();
        let GraphConversionOutcome::Retained { parts, trace } = outcome else {
            panic!("expected retained patch parts");
        };
        let instrument: InstrumentId = allocation.allocate().unwrap();
        let patch: PatchId = allocation.allocate().unwrap();
        let channel: ChannelId = allocation.allocate().unwrap();
        let order: Vec<_> = parts.effects.nodes.iter().map(|node| node.id).collect();
        data.instruments.push(
            serde_json::from_value(json!({
                "id": instrument,
                "name": "Converted",
                "description": "",
                "category": "uncategorized",
                "color": null,
                "performance": {
                    "midi_channel": {"omni": {}},
                    "key_range": {"low": 0, "high": 127},
                    "transpose": 0.0,
                    "max_voices": 2,
                    "allocation_mode": "polyphonic",
                    "stealing_strategy": "none",
                    "oversampling": "one",
                    "unison_detune": 0.0,
                    "unison_spread": 0.0,
                    "velocity_amp_sensitivity": 1.0,
                    "velocity_filter_sensitivity": 0.0,
                    "tuning": {"kind": "project_default"},
                    "preview_octave": 0,
                    "glide_override": null,
                    "sidechain": null
                },
                "trim": 1.0,
                "patch": {
                    "id": patch,
                    "metadata": {
                        "name": "Converted",
                        "version": "1",
                        "description": null,
                        "notes": null,
                        "author": null,
                        "color": null,
                        "tags": []
                    },
                    "graph": parts.voice,
                    "output_trim": 1.0
                },
                "channel": {
                    "id": channel,
                    "mix": {"volume": 1.0, "pan": 0.0, "mute": false},
                    "inserts": parts.effects,
                    "insert_order": order
                }
            }))
            .unwrap(),
        );
        data.editor.layouts.push(GraphLayout {
            version: EditorLayoutVersion,
            id: allocation.allocate().unwrap(),
            scope: EditorLayoutScope::Instrument { instrument },
            nodes: parts.positions,
            groups: vec![],
            viewport: None,
        });
        data.allocation = allocation.candidate_snapshot(&authority).unwrap();
        let document = data.validate(&assets).unwrap();
        let mut builder = ReportBuilder::new_v4(capture, &document, &catalogue, limits()).unwrap();
        trace.emit_report(&mut builder).unwrap();
        let report = builder.finish().unwrap();
        assert_eq!(
            has_capability(&report, "v1_am_formant_per_sample_vowel_cv"),
            connected,
            "AmFormant graph conversion report must match vowel_cv connected={connected}"
        );
    }

    // Tempo-synced LFO with retrigger=true reports v1_lfo_tempo_sync_external_retrigger only when
    // an external `retrigger` edge is connected.
    for connected in [false, true] {
        let edges = if connected {
            r#"[{"from":["env-1","out"],"to":["lfo-1","retrigger"]}]"#
        } else {
            "[]"
        };
        let env_ty = serde_json::to_string(&ModuleType::Envelope).unwrap();
        let lfo_ty = serde_json::to_string(&ModuleType::Lfo).unwrap();
        let raw = format!(
            r#"{{"file_type":"project","version":"1.1","patch":{{"modules":[{{"id":"env-1","type":{env_ty},"position":{{"x":0,"y":0}}}},{{"id":"lfo-1","type":{lfo_ty},"position":{{"x":0,"y":0}},"parameters":{{"tempo_sync":true,"retrigger":true}}}}],"connections":{edges}}}}}"#
        );
        let capture = Arc::new(
            SourceCapture::plain(
                raw.as_bytes(),
                CaptureLimits {
                    members: SourceMemberCount::new(1),
                    names: SourceNameBytes::new(100),
                    payload: SourcePayloadBytes::new(1_000_000),
                    values: JsonValueCount::new(10_000),
                    pointers: JsonPointerBytes::new(1_000_000),
                    depth: CanonicalJsonDepth::MAX,
                    primary: FormatReadLimits::DEFAULT,
                },
            )
            .unwrap(),
        );
        let (mut data, assets) = fixture::fixture();
        let authority = AllocationAuthority::open(data.allocation.clone());
        let catalogue = Catalogue::builtin().unwrap();
        let mut initial = authority.begin();
        let targets =
            InstrumentGraphTargets::new(initial.allocate().unwrap(), initial.allocate().unwrap())
                .unwrap();
        let GraphConversion {
            outcome,
            mut allocation,
        } = convert_graph_parts(
            capture.primary().clone(),
            pointer("/patch"),
            targets,
            &catalogue,
            initial,
            GraphSourceLimits {
                modules: SavedModuleCount::new(16),
                connections: LegacyConnectionCount::new(16),
            },
        )
        .unwrap();
        let GraphConversionOutcome::Retained { parts, trace } = outcome else {
            panic!("expected retained patch parts");
        };
        let instrument: InstrumentId = allocation.allocate().unwrap();
        let patch: PatchId = allocation.allocate().unwrap();
        let channel: ChannelId = allocation.allocate().unwrap();
        let order: Vec<_> = parts.effects.nodes.iter().map(|node| node.id).collect();
        data.instruments.push(
            serde_json::from_value(json!({
                "id": instrument,
                "name": "Converted",
                "description": "",
                "category": "uncategorized",
                "color": null,
                "performance": {
                    "midi_channel": {"omni": {}},
                    "key_range": {"low": 0, "high": 127},
                    "transpose": 0.0,
                    "max_voices": 2,
                    "allocation_mode": "polyphonic",
                    "stealing_strategy": "none",
                    "oversampling": "one",
                    "unison_detune": 0.0,
                    "unison_spread": 0.0,
                    "velocity_amp_sensitivity": 1.0,
                    "velocity_filter_sensitivity": 0.0,
                    "tuning": {"kind": "project_default"},
                    "preview_octave": 0,
                    "glide_override": null,
                    "sidechain": null
                },
                "trim": 1.0,
                "patch": {
                    "id": patch,
                    "metadata": {
                        "name": "Converted",
                        "version": "1",
                        "description": null,
                        "notes": null,
                        "author": null,
                        "color": null,
                        "tags": []
                    },
                    "graph": parts.voice,
                    "output_trim": 1.0
                },
                "channel": {
                    "id": channel,
                    "mix": {"volume": 1.0, "pan": 0.0, "mute": false},
                    "inserts": parts.effects,
                    "insert_order": order
                }
            }))
            .unwrap(),
        );
        data.editor.layouts.push(GraphLayout {
            version: EditorLayoutVersion,
            id: allocation.allocate().unwrap(),
            scope: EditorLayoutScope::Instrument { instrument },
            nodes: parts.positions,
            groups: vec![],
            viewport: None,
        });
        data.allocation = allocation.candidate_snapshot(&authority).unwrap();
        let document = data.validate(&assets).unwrap();
        let mut builder = ReportBuilder::new_v4(capture, &document, &catalogue, limits()).unwrap();
        trace.emit_report(&mut builder).unwrap();
        let report = builder.finish().unwrap();
        assert!(
            !has_capability(&report, "v1_lfo_tempo_sync_external_retrigger"),
            "voice-scoped LFOs in instrument patches must not claim global transport-origin retrigger difference (connected={connected})"
        );
    }
}

#[test]
fn phase3_converted_modules_report_explicit_dsp_playback_differences() {
    let cases: &[(ModuleType, &str, &str)] = &[
        (
            ModuleType::Convolver,
            r#"{"mix":0.5}"#,
            "v1_convolver_stereo_rms_and_sample_rate",
        ),
        (
            ModuleType::PhaseVocoder,
            r#"{"mix":0.5}"#,
            "v1_phase_vocoder_phase_and_freeze",
        ),
        (
            ModuleType::FrequencyShifter,
            r#"{"shift":100.0,"mix":1.0}"#,
            "v1_frequency_shifter_hilbert_order",
        ),
        (
            ModuleType::Compressor,
            r#"{"threshold":-20.0,"mix":1.0}"#,
            "v1_compressor_silence_envelope_init",
        ),
        (
            ModuleType::ShimmerReverb,
            r#"{"mix":0.5}"#,
            "v1_shimmer_reverb_pitch_shifter_and_sample_rate",
        ),
        (
            ModuleType::GranularFx,
            r#"{"freeze":false,"mix":0.5}"#,
            "v1_granular_fx_cursor_relative_position_and_reset",
        ),
        (
            ModuleType::BbdDelay,
            r#"{"time":0.5,"mix":0.5}"#,
            "v1_bbd_delay_headroom_and_reset",
        ),
        (
            ModuleType::Flanger,
            r#"{"delay":5.0,"mix":0.5}"#,
            "v1_flanger_delay_line_headroom",
        ),
        (
            ModuleType::Waveshaper,
            r#"{"curve":"chebyshev","mix":1.0}"#,
            "v1_waveshaper_chebyshev_zero_dc",
        ),
        (
            ModuleType::Waveshaper,
            r#"{"curve":"fold","mix":1.0}"#,
            "v1_foldback_analytical_folding",
        ),
        (
            ModuleType::Distortion,
            r#"{"type":"foldback","drive":0.8,"mix":1.0}"#,
            "v1_foldback_analytical_folding",
        ),
        (
            ModuleType::Vocoder,
            r#"{"window_size":20.0,"mix":1.0}"#,
            "v1_vocoder_sample_rate_window",
        ),
        (
            ModuleType::ReverseGateReverb,
            r#"{"trigger":"threshold","mix":0.8}"#,
            "v1_reverse_gate_stereo_rms_and_window",
        ),
        (
            ModuleType::PadSynth,
            r#"{"base_freq":261.63,"level":0.8}"#,
            "v1_pad_synth_pitch_scaling",
        ),
        (
            ModuleType::BeatDetector,
            r#"{"filter_freq":150.0}"#,
            "v1_beat_detector_envelope_filter",
        ),
        (
            ModuleType::PitchTracker,
            r#"{"sensitivity":0.5}"#,
            "v1_pitch_tracker_confidence_and_gate",
        ),
        (
            ModuleType::FormantFilter,
            r#"{"vowel":0.3,"mix":1.0}"#,
            "v1_formant_filter_bandwidth_and_cv",
        ),
        (
            ModuleType::VoiceSynth,
            r#"{"vowel":0.3,"level":0.8}"#,
            "v1_voice_synth_formant_bandwidth",
        ),
        (
            ModuleType::Fooglers,
            r#"{"damping":0.5,"level":0.8}"#,
            "v1_fooglers_trigger_and_damping",
        ),
        (
            ModuleType::Euclidean,
            r#"{"steps":16,"pulses":4}"#,
            "v1_euclidean_step_order_and_external_gate",
        ),
        (
            ModuleType::TuringMachine,
            r#"{"range":1.0,"length":8}"#,
            "v1_turing_machine_range_and_external_gate",
        ),
        (
            ModuleType::BodyResonance,
            r#"{"freq":400.0,"mix":0.8}"#,
            "v1_body_resonance_bandpass_zeros",
        ),
        (
            ModuleType::MathOscillator,
            r#"{"algorithm":"logistic","param_a":1.0}"#,
            "v1_math_oscillator_logistic_init",
        ),
        (
            ModuleType::MathOscillator,
            r#"{"algorithm":"super_saw","param_a":0.5}"#,
            "v1_math_oscillator_super_saw_detune",
        ),
        (
            ModuleType::SidOscillator,
            r#"{"triangle":true,"sawtooth":false,"pulse":false,"noise":false}"#,
            "v1_sid_oscillator_triangle_blamp",
        ),
        (
            ModuleType::VocalTract,
            r#"{"length":0.5,"level":0.8}"#,
            "v1_vocal_tract_sample_rate_and_pitch_snap",
        ),
        (
            ModuleType::SpatialPanner,
            r#"{"x":0.5,"er_level":0.4,"direct_level":1.0}"#,
            "v1_spatial_panner_sample_rate_and_cv",
        ),
        (
            ModuleType::Noise,
            r#"{"type":"brown","level":0.5}"#,
            "v1_brown_noise_sample_rate_scaling",
        ),
        (
            ModuleType::GranularOsc,
            r#"{"grain_size":30.0,"density":0.5,"level":0.8}"#,
            "v1_granular_osc_mono_pan_normalization",
        ),
        (
            ModuleType::GranularOsc,
            r#"{"grain_size":30.0,"density":0.5,"level":0.8}"#,
            "v1_granular_osc_nyquist_suppression",
        ),
        (
            ModuleType::GranularOsc,
            r#"{"grain_size":30.0,"density":0.5,"freeze":1.0,"level":0.8}"#,
            "v1_granular_osc_freeze_playhead",
        ),
        (
            ModuleType::RingMod,
            r#"{"carrier_freq":10000.0,"carrier_wave":"sine","freq_ratio":1.0,"mix":1.0}"#,
            "v1_ring_mod_nyquist_carrier_suppression",
        ),
        (
            ModuleType::SubOscillator,
            r#"{"waveform":"sine","octave":-1,"level":1.0}"#,
            "v1_sub_oscillator_nyquist_suppression",
        ),
        (
            ModuleType::WavetableOsc,
            r#"{"position":0.0,"octave":2.0,"level":1.0}"#,
            "v1_wavetable_nyquist_suppression",
        ),
        (
            ModuleType::AmFormant,
            r#"{"vowel":0.5,"carrier_ratio":0.5,"depth":0.5,"level":0.8}"#,
            "v1_am_formant_nyquist_modulator_suppression",
        ),
        (
            ModuleType::MechanicalNoise,
            r#"{"type":"key_up","cutoff":2000.0}"#,
            "v1_mechanical_noise_cutoff_and_key_up",
        ),
        (
            ModuleType::KineticModulator,
            r#"{"loop_mode":"ping_pong","duration":0.2}"#,
            "v1_kinetic_modulator_velocity_and_idle",
        ),
        (
            ModuleType::RingMod,
            r#"{"carrier_wave":"dsf_saw","mix":1.0}"#,
            "v1_ring_mod_bandlimited_dsf_saw",
        ),
    ];
    for &(kind, params, cap) in cases {
        let (_, report) = convert_and_report(kind, params);
        assert!(
            has_capability(&report, cap),
            "converted {kind:?} ({params}) missing capability {cap}"
        );
    }
}
