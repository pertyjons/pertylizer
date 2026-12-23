//! End-to-end verification for:
//! 1. Observer node compilation (`Oscilloscope`, `SignalMonitor`, `SpectrumAnalyzer`, `LevelMeter`)
//!    and Track/Return/Master tap resolution + live cross-thread telemetry in `ArrangementPlayback`
//!    and `Audition` (including running plan replacement handoff and ADR-0027 audio invariance).
//! 2. All 7 off-thread audio analyzers in `synth_native_render::analysis`.
//! 3. Renderer-agnostic 2D audio visualization scales, scene builders, and SVG export in
//!    `synth_native_render::viz`.

mod hub;
mod level;
mod observation;
mod plan_changes;
mod scenes;
mod signal;
mod waveform;

use std::collections::BTreeMap;
use std::f64::consts::TAU;
use synth_core_v2::{DeviceSampleRate, Gain, MidiNote, Seconds};
use synth_engine_v2::observe::{Decimation, DecimationFactor};
use synth_engine_v2::quantities::TapCount;
use synth_native_render::analysis::{
    AnalysisError, DecibelFloor, DisplayGain, FftSize, LevelMeterAnalyzer, LevelMeterConfig,
    OscilloscopeAnalyzer, OscilloscopeConfig, SmoothingFactor, SpectrogramAnalyzer,
    SpectrogramConfig, SpectrumAnalyzer, SpectrumConfig, TriggerLevel, TriggerMode, TunerAnalyzer,
    TunerConfig, VectorscopeAnalyzer, VectorscopeConfig, WaveformMipmap, WindowFunction,
};
use synth_native_render::owned_patch::jobs::audition::{Audition, CutoffControls};
use synth_native_render::owned_patch::jobs::{
    ArrangementPlayback, LiveObservationHub, ObservationTarget, ObserverNodeIntent,
    PreparedArrangementProgram, ReplaceAttempt, ReplacementStatus,
};
use synth_native_render::viz::{
    AxisScale, DecibelScale, LevelMeterViewSpec, LinearScale, LogFrequencyScale,
    OscilloscopeViewSpec, ResponseCurvePoint, ResponseCurveSpec, SpectrogramRows,
    SpectrogramViewSpec, SpectrumViewMode, SpectrumViewSpec, TimeScale, TimeUnit,
    VectorscopeViewSpec, VizError, VizPrimitive, VizScene, WaveformBucketCount, WaveformChannel,
    WaveformFrame, WaveformViewSpec, build_level_meter_scene, build_oscilloscope_scene,
    build_response_curve_scene, build_spectrogram_scene, build_spectrum_scene, build_tuner_scene,
    build_vectorscope_scene, build_waveform_overview_scene,
};
use synth_project_v2::archive::{self, ArchiveLimits, DecodedArchive};
use synth_project_v2::assets::CanonicalAssets;
use synth_project_v2::authoring::AllocationAuthority;
use synth_project_v2::authoring::revision::{
    OpenInstanceCount, OpenInstanceRegistry, ProjectSnapshot,
};
use synth_project_v2::document::{ProjectCandidate, ProjectDocument};
use synth_project_v2::graph::{GraphEdge, GraphEndpoint, GraphNode, NodeDefinition};
use synth_project_v2::identity::{EdgeId, NodeId};
use synth_project_v2::native::{
    AuthoredSeconds, LevelMeterDefinition, OscilloscopeDefinition, SignalMonitorDefinition,
    SpectrumAnalyzerDefinition,
};
use synth_project_v2::sampling::UnitValue;
use synth_project_v2::values::{LinearGain, PortKey};

const SUBTRACTIVE_PROJECT: &[u8] =
    include_bytes!("../../../../corpus/v2-reference/native-projects/subtractive-voice.ptz.zip");

fn decode_fixture() -> (ProjectDocument, CanonicalAssets) {
    let DecodedArchive::Native {
        document, assets, ..
    } = archive::decode(
        &mut std::io::Cursor::new(SUBTRACTIVE_PROJECT),
        ArchiveLimits::DEFAULT,
    )
    .unwrap()
    else {
        panic!("expected native archive")
    };
    (*document, assets)
}

fn snapshot_from_candidate(
    candidate: ProjectCandidate,
    assets: CanonicalAssets,
) -> ProjectSnapshot {
    let mut registry = OpenInstanceRegistry::new(OpenInstanceCount::new(4));
    registry.open(candidate, assets).unwrap().snapshot()
}

fn sec(v: f32) -> AuthoredSeconds {
    AuthoredSeconds::try_from(Seconds::new(v).unwrap()).unwrap()
}

fn gain(v: f32) -> LinearGain {
    LinearGain::try_from(Gain::new(v).unwrap()).unwrap()
}

fn unit(v: f32) -> UnitValue {
    UnitValue::try_from(v).unwrap()
}

fn sine_mono(freq_hz: f64, sr: u32, frames: usize, amp: f32, phase_rad: f64) -> Vec<f32> {
    (0..frames)
        .map(|i| (TAU * freq_hz * i as f64 / f64::from(sr) + phase_rad).sin() as f32 * amp)
        .collect()
}

fn sine_stereo(freq_hz: f64, sr: u32, frames: usize, amp_l: f32, amp_r: f32) -> Vec<f32> {
    let mut out = Vec::with_capacity(frames * 2);
    for i in 0..frames {
        let s = (TAU * freq_hz * i as f64 / f64::from(sr)).sin() as f32;
        out.push(s * amp_l);
        out.push(s * amp_r);
    }
    out
}
