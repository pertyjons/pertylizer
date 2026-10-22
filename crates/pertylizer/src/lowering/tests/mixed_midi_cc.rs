//! Phase 9: live MIDI CC through the actual mixed application host.
//!
//! Every test starts from the saved `subtractive-voice` corpus project with a Mod Grid
//! MIDI CC source added to it, lowered by the application's own mixed lowering, and
//! drives the actual `SongSwitch`: software notes and control changes go in through its
//! input calls, the control half polls, and the audio half renders measured callbacks
//! that neither allocate nor free. Each falsifier compares the callbacks of two runs that
//! differ in exactly one input.
use super::*;
use crate::lowering::app::{EngineSwitch, SoftwareSource, SongSwitch, wrap};
use crate::lowering::midi_cc::MidiCcSelector;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use synth_core::audio::{
    AudioCallbackContext, AudioProcessor, BufferSize, ChannelCount, DeviceSampleRate, StreamInfo,
};
use synth_engine_v2::recording::notes::Midi1Input;

const FRAMES: usize = 256;
/// Callbacks each scripted run renders after enabling.
const CALLBACKS: usize = 96;

struct Silent(Arc<AtomicUsize>);
impl AudioProcessor for Silent {
    fn process(&mut self, output: &mut [f32], _context: &AudioCallbackContext) {
        self.0.fetch_add(1, Ordering::Relaxed);
        output.fill(0.0);
    }
}

fn switch() -> (SongSwitch, EngineSwitch<Silent>) {
    let (mut control, processor) = wrap(Silent(Arc::new(AtomicUsize::new(0))));
    control.set_stream(&StreamInfo {
        sample_rate: DeviceSampleRate::DVD_QUALITY,
        buffer_size: BufferSize::MEDIUM,
        channels: ChannelCount::Stereo,
        output_latency: std::time::Duration::ZERO,
        input_latency: None,
    });
    (control, processor)
}

/// One measured callback: the switch neither allocates nor frees on the audio thread.
fn callback(processor: &mut EngineSwitch<Silent>) -> Vec<f32> {
    let mut output = vec![9.0; FRAMES * 2];
    let context = AudioCallbackContext {
        sample_rate: DeviceSampleRate::DVD_QUALITY,
        frames: FRAMES,
        channels: 2,
        stream_time: 0.0,
        sample_position: 0,
        output_latency: synth_core::Seconds::ZERO,
    };
    let measured = allocation_counter::measure(|| processor.process(&mut output, &context));
    assert_eq!(
        (measured.count_total, measured.count_current),
        (0, 0),
        "the switch allocated or freed on the callback"
    );
    output
}

/// The saved corpus project with one global Mod Grid graph: CC 74 on `channel`
/// (zero-indexed, `None` omni) into the filter's cutoff at `amount`.
fn saved(channel: Option<u8>, amount: f32) -> crate::project::ProjectFile {
    let mut project = corpus_project("subtractive-voice");
    let instrument = project.instruments[0].id;
    let graph = project.song.create_mod_graph("cc");
    let graph = project.song.mod_graph_mut(graph).expect("graph");
    graph
        .try_insert_node(ModNodeId::new(0), cc(74, channel))
        .expect("inserts");
    graph
        .try_insert_node(ModNodeId::new(1), target(cutoff(instrument), amount))
        .expect("inserts");
    graph
        .try_connect(ModConnection::new(
            ModNodeId::new(0),
            "out",
            ModNodeId::new(1),
            "in",
        ))
        .expect("connects");
    project
}

/// The same project with a changed envelope attack: a changed voice program, which the
/// application can only install by a whole-owner reset.
fn reset_edit(mut project: crate::project::ProjectFile) -> crate::project::ProjectFile {
    project.instruments[0]
        .patch
        .modules
        .iter_mut()
        .find(|module| module.module_type == ModuleType::Envelope)
        .expect("envelope")
        .parameters
        .insert("attack".to_owned(), crate::patch::ParamValue::Float(0.025));
    project
}

/// The same project at another master volume. Without a live controller this is a
/// fixed-layout continuation; with one it is a reset too, because neither continuation
/// law admits a Controller node and no controller cell crosses a continuation.
fn compatible_edit(mut project: crate::project::ProjectFile) -> crate::project::ProjectFile {
    project.global.master_volume = synth_core::Gain::new(0.37);
    project
}

#[derive(Clone)]
enum Step {
    Key(u8, bool),
    Cc([u8; 3]),
    /// A control change from the named software source.
    SourceCc(SoftwareSource, [u8; 3]),
    Pause,
    Play,
    Loop(bool),
    Edit(Box<crate::project::ProjectFile>),
}

const KEYBOARD: SoftwareSource = SoftwareSource::ComputerKeyboard;
const SCREEN: SoftwareSource = SoftwareSource::OnScreenKeyboard;

/// One scripted run: every callback's output and rendered plan, and the live switch.
struct Run {
    outputs: Vec<Vec<f32>>,
    plans: Vec<Option<synth_engine_v2::plan::PlanId>>,
    control: SongSwitch,
    processor: EngineSwitch<Silent>,
    project: crate::project::ProjectFile,
}

impl Run {
    fn quiet(mut self) -> Self {
        let notices = self.control.take_notices();
        assert!(notices.is_empty(), "{notices:?}");
        self
    }

    /// Release the software source and tear the owner down cleanly.
    fn close(mut self) -> (Vec<Vec<f32>>, Vec<Option<synth_engine_v2::plan::PlanId>>) {
        self.control.release_mixed_sources();
        for _ in 0..4 {
            self.control.poll(|| self.project.clone());
            callback(&mut self.processor);
        }
        self.control.disable();
        callback(&mut self.processor);
        self.control.poll(|| self.project.clone());
        assert!(
            self.control.is_released(),
            "{:?}",
            self.control.take_notices()
        );
        (self.outputs, self.plans)
    }
}

/// Run `script` against `project`: each step at its callback index, then one poll and one
/// measured callback per index.
fn run(project: &crate::project::ProjectFile, script: &[(usize, Step)]) -> Run {
    let (control, processor) = switch();
    drive(control, processor, project, script, CALLBACKS)
}

/// [`run`] for `callbacks` callbacks on a switch that may already hold retained state or
/// retired owners.
fn drive(
    mut control: SongSwitch,
    mut processor: EngineSwitch<Silent>,
    project: &crate::project::ProjectFile,
    script: &[(usize, Step)],
    callbacks: usize,
) -> Run {
    assert!(
        control.enable_mixed(project, project.instruments[0].id),
        "{:?}",
        control.take_notices()
    );
    let mut current = project.clone();
    let mut outputs = Vec::with_capacity(callbacks);
    let mut plans = Vec::with_capacity(callbacks);
    for index in 0..callbacks {
        for (_, step) in script.iter().filter(|(at, _)| *at == index) {
            match step.clone() {
                Step::Key(key, down) => control.mixed_input(
                    KEYBOARD,
                    Midi1Input::from_bytes([if down { 0x90 } else { 0x80 }, key, 100])
                        .expect("a note"),
                ),
                Step::Cc(bytes) => control.mixed_control_change(KEYBOARD, bytes),
                Step::SourceCc(source, bytes) => control.mixed_control_change(source, bytes),
                Step::Pause => control.pause(),
                Step::Play => control.play(|| current.clone()),
                Step::Loop(enabled) => control.mixed_loop(enabled),
                Step::Edit(edited) => {
                    current = *edited;
                    control.project_changed(|| current.clone());
                }
            }
        }
        control.poll(|| current.clone());
        outputs.push(callback(&mut processor));
        plans.push(control.rendered_plan().map(|plan| plan.plan_id()));
    }
    Run {
        outputs,
        plans,
        control,
        processor,
        project: current,
    }
}

/// A quiet run, closed: its outputs.
fn heard(project: &crate::project::ProjectFile, script: &[(usize, Step)]) -> Vec<Vec<f32>> {
    run(project, script).quiet().close().0
}

/// The callbacks from `from` on, as one signal.
fn tail(outputs: &[Vec<f32>], from: usize) -> Vec<u32> {
    outputs[from..]
        .iter()
        .flatten()
        .map(|s| s.to_bits())
        .collect()
}

fn head(outputs: &[Vec<f32>], to: usize) -> Vec<u32> {
    outputs[..to]
        .iter()
        .flatten()
        .map(|s| s.to_bits())
        .collect()
}

fn rms_difference(a: &[Vec<f32>], b: &[Vec<f32>], from: usize) -> f32 {
    let (a, b): (Vec<f32>, Vec<f32>) = (
        a[from..].iter().flatten().copied().collect(),
        b[from..].iter().flatten().copied().collect(),
    );
    let sum: f32 = a.iter().zip(&b).map(|(x, y)| (x - y) * (x - y)).sum();
    (sum / a.len() as f32).sqrt()
}

/// When the held note sounds and the change at callback 8 is heard.
const NOTE: usize = 2;
const CHANGE: usize = 8;
/// A few callbacks after the change: staged, pumped inside the window, served, drained.
const HEARD: usize = CHANGE + 4;

fn held_note() -> Vec<(usize, Step)> {
    vec![(NOTE, Step::Key(48, true))]
}

fn with(mut script: Vec<(usize, Step)>, more: &[(usize, Step)]) -> Vec<(usize, Step)> {
    script.extend_from_slice(more);
    script
}

#[test]
fn a_live_control_change_reaches_the_saved_mod_grid_audibly_and_only_on_its_cell() {
    let project = saved(Some(0), -0.5);
    let baseline = heard(&project, &held_note());
    assert!(baseline[HEARD..].iter().flatten().any(|s| s.abs() > 0.001));

    let full = run(
        &project,
        &with(held_note(), &[(CHANGE, Step::Cc([0xB0, 74, 127]))]),
    )
    .quiet();
    assert_eq!(
        full.control
            .mixed_control_value(MidiCcSelector::from_saved(74, Some(0)).unwrap())
            .map(|level| level.as_f32()),
        Some(1.0)
    );
    let full = full.close().0;
    assert_eq!(
        head(&full, CHANGE),
        head(&baseline, CHANGE),
        "nothing before it"
    );
    assert!(
        rms_difference(&full, &baseline, HEARD) > 0.001,
        "CC 74 at full darkens the filter by 24 semitones"
    );

    // Half the controller is a different darkening: V1's byte / 127, not a gate.
    let half = heard(
        &project,
        &with(held_note(), &[(CHANGE, Step::Cc([0xB0, 74, 64]))]),
    );
    assert!(rms_difference(&half, &baseline, HEARD) > 0.0001);
    assert!(rms_difference(&half, &full, HEARD) > 0.0001);
    // Zero is V1's unseen value: the audio of no change at all.
    let zero = heard(
        &project,
        &with(held_note(), &[(CHANGE, Step::Cc([0xB0, 74, 0]))]),
    );
    assert_eq!(tail(&zero, 0), tail(&baseline, 0));

    // Another channel, another controller, the mod wheel: no cell of this source.
    for (bytes, why) in [
        ([0xB1, 74, 127], "channel 2"),
        ([0xBF, 74, 127], "channel 16"),
        ([0xB0, 75, 127], "CC 75"),
        ([0xB0, 1, 127], "the mod wheel"),
    ] {
        let other = heard(&project, &with(held_note(), &[(CHANGE, Step::Cc(bytes))]));
        assert_eq!(
            tail(&other, 0),
            tail(&baseline, 0),
            "{why} changed the audio"
        );
    }

    // An omni source hears channel 10 exactly as the channel-1 source heard channel 1.
    let omni = saved(None, -0.5);
    let tenth = heard(
        &omni,
        &with(held_note(), &[(CHANGE, Step::Cc([0xB9, 74, 127]))]),
    );
    assert_eq!(tail(&tenth, 0), tail(&full, 0));
}

/// A burst of changes of one controller coalesces into one stage cell: no refusal, and
/// the audio is that of the last value alone. The held key's release is never displaced.
#[test]
fn a_continuous_controller_coalesces_and_never_displaces_a_release() {
    let project = saved(Some(0), -0.5);
    let mut burst = held_note();
    for value in 0..=127 {
        burst.push((CHANGE, Step::Cc([0xB0, 74, value])));
    }
    for value in (0..=127).rev().step_by(3) {
        burst.push((CHANGE, Step::Cc([0xB0, 74, value])));
    }
    burst.push((CHANGE, Step::Cc([0xB0, 74, 90])));
    burst.push((CHANGE + 1, Step::Key(48, false)));
    let flooded = heard(&project, &burst);
    let single = heard(
        &project,
        &with(
            held_note(),
            &[
                (CHANGE, Step::Cc([0xB0, 74, 90])),
                (CHANGE + 1, Step::Key(48, false)),
            ],
        ),
    );
    assert_eq!(tail(&flooded, 0), tail(&single, 0));
}

/// Pause, play and the whole-song loop leave a live controller where it was: V1 never
/// clears its CC state, and V2's activations restore only compiled rows.
#[test]
fn transport_keeps_the_live_controller() {
    let project = saved(Some(0), -0.5);
    for transport in [
        vec![(14, Step::Pause), (20, Step::Play)],
        vec![(14, Step::Loop(true))],
    ] {
        let without = with(held_note(), &transport);
        let changed = with(without.clone(), &[(CHANGE, Step::Cc([0xB0, 74, 127]))]);
        // The same value sent again after the transport changes nothing if it was kept.
        let resent = with(changed.clone(), &[(30, Step::Cc([0xB0, 74, 127]))]);
        let none = heard(&project, &without);
        let kept = heard(&project, &changed);
        let again = heard(&project, &resent);
        assert_eq!(
            tail(&kept, 0),
            tail(&again, 0),
            "the transport reset the controller"
        );
        assert!(rms_difference(&kept, &none, 34) > 0.001);
        // The transport did act: the same change without it renders otherwise.
        let still = heard(
            &project,
            &with(held_note(), &[(CHANGE, Step::Cc([0xB0, 74, 127]))]),
        );
        assert!(
            rms_difference(&kept, &still, 20) > 0.001,
            "no transport happened"
        );
    }
}

/// Every edit of a plan holding a live controller is the explicit whole-owner reset, and
/// its successor starts each source from V1's retained state: an unchanged voice program
/// at a new master volume and a changed voice program alike. A reset to a plan whose
/// source listens elsewhere seeds that cell, which has seen nothing.
#[test]
fn edits_keep_or_reseed_the_live_controller_from_retained_state() {
    let project = saved(Some(0), -0.5);
    for (edited, law) in [
        (compatible_edit(project.clone()), "master-volume reset"),
        (reset_edit(project.clone()), "voice-program reset"),
    ] {
        let edit = vec![(16, Step::Edit(Box::new(edited.clone())))];
        let without = with(held_note(), &edit);
        let changed = with(without.clone(), &[(CHANGE, Step::Cc([0xB0, 74, 127]))]);
        let none = heard(&project, &without);
        let kept = run(&project, &changed).quiet();
        assert!(
            !kept.control.playback_view().edit_pending,
            "{law} still pending"
        );
        let (kept, plans) = kept.close();
        assert_ne!(plans[15], plans[CALLBACKS - 1], "the {law} never installed");
        let installed = plans
            .iter()
            .position(|plan| *plan == plans[CALLBACKS - 1])
            .expect("installed");
        assert!(
            rms_difference(&kept, &none, installed + 1) > 0.001,
            "the {law} lost the controller"
        );
        // A change after the edit reaches the plan in force through its own table.
        let after = installed + 4;
        let later = heard(
            &project,
            &with(without.clone(), &[(after, Step::Cc([0xB0, 74, 127]))]),
        );
        assert_eq!(head(&later, after), head(&none, after));
        assert!(
            rms_difference(&later, &none, after + 4) > 0.001,
            "a change after the {law} was not heard"
        );
    }

    // The reset's successor listens on channel 2, whose cell has seen nothing: it starts
    // at V1's zero although channel 1 was moved.
    let edit = vec![(16, Step::Edit(Box::new(reset_edit(saved(Some(1), -0.5)))))];
    let none = heard(&project, &with(held_note(), &edit));
    let moved = heard(
        &project,
        &with(
            with(held_note(), &edit),
            &[(CHANGE, Step::Cc([0xB0, 74, 127]))],
        ),
    );
    assert_eq!(tail(&moved, 70), tail(&none, 70));
    assert!(
        rms_difference(&moved, &none, HEARD) > 0.001,
        "channel 1 was heard first"
    );
}

/// A refused whole-owner edit keeps the old owner's sound, controller included, and its
/// rendered metadata; the refusal is reported, not silent.
#[test]
fn a_refused_reset_keeps_the_old_owner_and_its_controller() {
    let project = saved(Some(0), -0.5);
    let looping = with(
        held_note(),
        &[
            (4, Step::Loop(true)),
            (16, Step::Edit(Box::new(reset_edit(project.clone())))),
        ],
    );
    let mut refused = run(&project, &looping);
    let notices = refused.control.take_notices();
    assert!(
        notices
            .iter()
            .any(|notice| notice.contains("leave the compiled loop")),
        "{notices:?}"
    );
    let (none, plans) = refused.close();
    assert_eq!(
        plans[15],
        plans[CALLBACKS - 1],
        "a refused edit changed the plan"
    );
    let mut kept = run(
        &project,
        &with(looping, &[(CHANGE, Step::Cc([0xB0, 74, 127]))]),
    );
    assert!(!kept.control.take_notices().is_empty());
    let (kept, plans) = kept.close();
    assert_eq!(plans[15], plans[CALLBACKS - 1]);
    assert!(rms_difference(&kept, &none, 30) > 0.001);
}

/// CC 123 is V1's All Notes Off: the mixed owner's Panic, never controller state. The
/// held key's later release is consumed after the Panic without a refusal.
#[test]
fn all_notes_off_is_the_owners_panic_and_never_controller_state() {
    let project = saved(Some(0), -0.5);
    let panicked = run(
        &project,
        &with(
            held_note(),
            &[
                (CHANGE, Step::Cc([0xB0, 123, 0])),
                (CHANGE + 6, Step::Key(48, false)),
            ],
        ),
    )
    .quiet();
    assert_eq!(
        panicked
            .control
            .mixed_control_value(MidiCcSelector::from_saved(123, Some(0)).unwrap()),
        None
    );
    let panicked = panicked.close().0;
    let held = heard(&project, &held_note());
    assert_eq!(head(&panicked, CHANGE), head(&held, CHANGE));
    assert!(
        rms_difference(&panicked, &held, HEARD) > 0.001,
        "the Panic was not heard"
    );
}

/// Raw capture keeps its meaning: a take records notes, never control changes, and
/// completes beside them.
#[test]
fn raw_capture_records_notes_and_never_control_changes() {
    let project = saved(Some(0), -0.5);
    let (mut control, mut processor) = switch();
    assert!(control.enable_mixed(&project, project.instruments[0].id));
    for _ in 0..2 {
        callback(&mut processor);
        control.poll(|| project.clone());
    }
    assert!(control.mixed_start_recording());
    callback(&mut processor);
    control.poll(|| project.clone());
    control.mixed_input(KEYBOARD, Midi1Input::from_bytes([0x90, 60, 100]).unwrap());
    for value in [10, 50, 90] {
        control.mixed_control_change(KEYBOARD, [0xB0, 74, value]);
        callback(&mut processor);
        control.poll(|| project.clone());
    }
    control.mixed_input(KEYBOARD, Midi1Input::from_bytes([0x80, 60, 0]).unwrap());
    for _ in 0..6 {
        callback(&mut processor);
        control.poll(|| project.clone());
    }
    assert!(control.mixed_stop_recording());
    for _ in 0..4 {
        callback(&mut processor);
        control.poll(|| project.clone());
    }
    let notices = control.take_notices();
    assert!(notices.is_empty(), "{notices:?}");
    let recording = control.mixed_recording().expect("recording");
    let ticket = recording.retained_results().next().expect("a take");
    let result = recording.result(ticket).expect("its result");
    assert_eq!(
        result.effective_outcome(),
        synth_engine_v2::recording::CaptureOutcome::Complete
    );
    assert_eq!(
        result.records().count(),
        2,
        "the note's two edges and nothing else"
    );
    Run {
        outputs: Vec::new(),
        plans: Vec::new(),
        control,
        processor,
        project,
    }
    .close();
}

/// The reset is the actual path: the edit seals a successor at once. A change staged
/// while that reset is sealed waits in its source's lane and reaches the successor.
#[test]
fn a_change_during_a_sealed_reset_reaches_the_successor() {
    let project = saved(Some(0), -0.5);
    let (mut control, mut processor) = switch();
    assert!(control.enable_mixed(&project, project.instruments[0].id));
    for _ in 0..4 {
        callback(&mut processor);
        control.poll(|| project.clone());
    }
    let edited = compatible_edit(project.clone());
    control.project_changed(|| edited.clone());
    assert!(
        control.mixed_reset_pending_for_test(),
        "a live controller plan continued"
    );
    Run {
        outputs: Vec::new(),
        plans: Vec::new(),
        control,
        processor,
        project: edited.clone(),
    }
    .quiet()
    .close();

    let edit = with(held_note(), &[(16, Step::Edit(Box::new(edited)))]);
    let none = heard(&project, &edit);
    let during = run(&project, &with(edit, &[(17, Step::Cc([0xB0, 74, 127]))])).quiet();
    assert!(!during.control.playback_view().edit_pending);
    let (during, plans) = during.close();
    let installed = plans
        .iter()
        .position(|plan| *plan == plans[CALLBACKS - 1])
        .expect("installed");
    assert!(
        installed > 17,
        "the reset installed before the change was staged"
    );
    assert_eq!(head(&during, 17), head(&none, 17));
    assert!(
        rms_difference(&during, &none, installed + 2) > 0.001,
        "the change staged while sealed never reached the successor"
    );
}

/// Changes of one controller on two channels within one dispatch reach the omni cell in
/// arrival order: channel 1, channel 2, channel 1 again leaves omni at the last value,
/// in the rendered audio and in V1's retained state alike.
#[test]
fn interleaved_channels_leave_the_omni_cell_at_the_last_change() {
    let omni = saved(None, -0.5);
    let last = heard(
        &omni,
        &with(held_note(), &[(CHANGE, Step::Cc([0xB0, 74, 127]))]),
    );
    let interleaved = run(
        &omni,
        &with(
            held_note(),
            &[
                (CHANGE, Step::Cc([0xB0, 74, 20])),
                (CHANGE, Step::Cc([0xB1, 74, 70])),
                (CHANGE, Step::Cc([0xB0, 74, 127])),
            ],
        ),
    )
    .quiet();
    assert_eq!(
        interleaved
            .control
            .mixed_control_value(MidiCcSelector::from_saved(74, None).unwrap())
            .map(|level| level.as_f32()),
        Some(1.0)
    );
    let interleaved = interleaved.close().0;
    assert_eq!(
        tail(&interleaved, HEARD),
        tail(&last, HEARD),
        "the rendered omni cell is not the last change"
    );
}

/// Assert two runs rendered identical callbacks, naming the first difference rather than
/// printing either signal, with the RMS distance from there on for diagnosis.
fn assert_identical(a: &[Vec<f32>], b: &[Vec<f32>], why: &str) {
    let (left, right) = (tail(a, 0), tail(b, 0));
    assert_eq!(left.len(), right.len(), "{why}: lengths differ");
    if let Some(sample) = left.iter().zip(&right).position(|(x, y)| x != y) {
        let callback = sample / (FRAMES * 2);
        panic!(
            "{why}: first difference at sample {sample} (callback {callback}); RMS from there {}",
            rms_difference(a, b, callback)
        );
    }
}

/// The callback indices at which the rendered plan changed.
fn installs(plans: &[Option<synth_engine_v2::plan::PlanId>]) -> Vec<usize> {
    (1..plans.len())
        .filter(|&index| plans[index] != plans[index - 1])
        .collect()
}

fn retained(run: &Run, channel: Option<u8>) -> Option<f32> {
    run.control
        .mixed_control_value(MidiCcSelector::from_saved(74, channel).expect("a cell"))
        .map(|level| level.as_f32())
}

fn value(byte: u8) -> Option<f32> {
    Some(f32::from(byte) / 127.0)
}

/// The run's value retained for `cell` at its end, its closed outputs and its plans.
fn closed(
    project: &crate::project::ProjectFile,
    script: &[(usize, Step)],
    cell: Option<u8>,
) -> (
    Option<f32>,
    Vec<Vec<f32>>,
    Vec<Option<synth_engine_v2::plan::PlanId>>,
) {
    closed_for(project, script, cell, CALLBACKS)
}

/// [`closed`] over `callbacks` callbacks.
fn closed_for(
    project: &crate::project::ProjectFile,
    script: &[(usize, Step)],
    cell: Option<u8>,
    callbacks: usize,
) -> (
    Option<f32>,
    Vec<Vec<f32>>,
    Vec<Option<synth_engine_v2::plan::PlanId>>,
) {
    let (control, processor) = switch();
    let run = drive(control, processor, project, script, callbacks).quiet();
    let kept = retained(&run, cell);
    let (outputs, plans) = run.close();
    (kept, outputs, plans)
}

/// Two software sources dispatching CC 74 at one nominal stamp, the calls arriving A from
/// the computer keyboard, B from the on-screen keyboard, C from the computer keyboard. The
/// bridge applies the first source's A and C before the second source's B, so the omni
/// cell ends at B. The reference sends the same calls in that merge order, where arrival
/// and merge agree: the audio is identical, V1's retained state must be B in both, and a
/// later whole-owner reset with no further control change must reseed B in both, not the
/// last call C. Compiled arrangement notes and a held live note sound throughout.
#[test]
fn two_sources_at_one_stamp_retain_and_reseed_the_bridges_merge_order() {
    let omni = saved(None, -0.5);
    let (a, b, c) = (20, 70, 127);
    let cc = |source, byte| (CHANGE, Step::SourceCc(source, [0xB0, 74, byte]));
    let crossed = [cc(KEYBOARD, a), cc(SCREEN, b), cc(KEYBOARD, c)];
    let merged = [cc(KEYBOARD, a), cc(KEYBOARD, c), cc(SCREEN, b)];
    let edit = [(24, Step::Edit(Box::new(compatible_edit(omni.clone()))))];

    let (_, alone_b, _) = closed(&omni, &with(held_note(), &[cc(SCREEN, b)]), None);
    let (_, alone_c, _) = closed(&omni, &with(held_note(), &[cc(KEYBOARD, c)]), None);
    assert!(
        rms_difference(&alone_b, &alone_c, HEARD) > 0.001,
        "B and C must sound apart for this control to decide anything"
    );

    // Before the edit: the merge order is rendered whatever the call order, and retained.
    let (kept, heard, _) = closed(&omni, &with(held_note(), &crossed), None);
    let (reference_kept, reference, _) = closed(&omni, &with(held_note(), &merged), None);
    assert_eq!(reference_kept, value(b));
    assert_identical(
        &heard,
        &reference,
        "the bridge did not render the first source's A and C before B",
    );
    assert_eq!(
        kept,
        value(b),
        "retained state left the bridge's merge order"
    );

    // After a reset with no further control change: both successors are seeded with B.
    let (kept, heard, plans) = closed(&omni, &with(with(held_note(), &crossed), &edit), None);
    let (reference_kept, reference, reference_plans) =
        closed(&omni, &with(with(held_note(), &merged), &edit), None);
    assert_ne!(plans[23], plans[CALLBACKS - 1], "the reset never installed");
    assert_eq!(installs(&plans), installs(&reference_plans));
    assert_eq!((kept, reference_kept), (value(b), value(b)));
    assert_identical(
        &heard,
        &reference,
        "the reset reseeded the omni cell from call order, not the rendered merge",
    );
}

/// The channel and omni cells are ordered apart. B arrives first from the on-screen
/// keyboard on channel 1, then A from the computer keyboard on channel 2, at one stamp.
/// The bridge applies A first, so omni ends at B; A's omni write is the earlier one, yet
/// channel 2's cell holds A. Each cell, retained and rendered, matches the same calls
/// sent in merge order, before and after a whole-owner reset with no further change.
#[test]
fn an_earlier_omni_write_keeps_its_own_channels_newer_value() {
    let (a, b) = (127, 70);
    let first_b = (CHANGE, Step::SourceCc(SCREEN, [0xB0, 74, b]));
    let then_a = (CHANGE, Step::SourceCc(KEYBOARD, [0xB1, 74, a]));
    let crossed = [first_b.clone(), then_a.clone()];
    let merged = [then_a, first_b];
    for (cell, expected) in [(None, b), (Some(1), a), (Some(0), b)] {
        let project = saved(cell, -0.5);
        let edit = [(24, Step::Edit(Box::new(compatible_edit(project.clone()))))];
        for script in [Vec::new(), edit.to_vec()] {
            let why = format!("cell {cell:?}, edit {}", !script.is_empty());
            let (kept, heard, plans) =
                closed(&project, &with(with(held_note(), &crossed), &script), cell);
            let (reference_kept, reference, reference_plans) =
                closed(&project, &with(with(held_note(), &merged), &script), cell);
            assert_eq!(installs(&plans), installs(&reference_plans), "{why}");
            assert_eq!(reference_kept, value(expected), "{why}");
            assert_eq!(kept, value(expected), "{why}");
            assert_identical(&heard, &reference, &why);
        }
    }
}

/// The merge order holds across the owner's lifecycle. Cross-source calls staged while a
/// whole-owner reset is sealed wait in their lanes and reach the successor in merge order,
/// and a second reset with no further control change reseeds B. Pause, play and the
/// compiled loop keep the owner's merge order, and a reset after them reseeds B too; a
/// whole-owner edit after a transport activation takes longer to install, so these runs
/// are twice as long. Each run matches the same calls sent in merge order, retained and
/// rendered.
#[test]
fn cross_source_order_holds_through_a_sealed_reset_transport_and_later_resets() {
    let omni = saved(None, -0.5);
    let (a, b, c) = (20, 70, 127);
    let cc = |at, source, byte| (at, Step::SourceCc(source, [0xB0, 74, byte]));
    let calls = |at| {
        (
            [cc(at, KEYBOARD, a), cc(at, SCREEN, b), cc(at, KEYBOARD, c)],
            [cc(at, KEYBOARD, a), cc(at, KEYBOARD, c), cc(at, SCREEN, b)],
        )
    };
    let edit = |at, project| (at, Step::Edit(Box::new(project)));
    let (sealed, sealed_merged) = calls(17);
    let (early, early_merged) = calls(CHANGE);
    let cases = [
        (
            "sealed reset, then a second reset",
            sealed.to_vec(),
            sealed_merged.to_vec(),
            vec![
                edit(16, compatible_edit(omni.clone())),
                edit(48, reset_edit(omni.clone())),
            ],
        ),
        (
            "pause, play, loop, then a reset",
            early.to_vec(),
            early_merged.to_vec(),
            vec![
                (14, Step::Pause),
                (20, Step::Play),
                (26, Step::Loop(true)),
                (30, Step::Loop(false)),
                edit(40, compatible_edit(omni.clone())),
            ],
        ),
    ];
    let long = 2 * CALLBACKS;
    for (case, crossed, merged, lifecycle) in cases {
        let (kept, heard, plans) = closed_for(
            &omni,
            &with(with(held_note(), &lifecycle), &crossed),
            None,
            long,
        );
        let (reference_kept, reference, reference_plans) = closed_for(
            &omni,
            &with(with(held_note(), &lifecycle), &merged),
            None,
            long,
        );
        let installed = installs(&plans);
        assert_eq!(installed, installs(&reference_plans), "{case}");
        assert!(!installed.is_empty(), "{case}: no reset installed");
        if case.starts_with("sealed") {
            assert_eq!(installed.len(), 2, "{case}: both resets install");
            assert!(
                installed[0] > 17,
                "{case}: the calls were not made while sealed"
            );
        }
        assert_eq!((kept, reference_kept), (value(b), value(b)), "{case}");
        assert_identical(&heard, &reference, case);
    }
}

/// A change refused before the owner's bridge consumed it holds no place in the merge: it
/// is retained as the newest change, as V1 retains every change, and its refusal is
/// reported. The on-screen keyboard's B is staged at a stamp; then the computer keyboard,
/// which outranks it at that stamp, sends C, which is refused first because the source's
/// packet identities are exhausted, and in a second run because the bridge halted. C is
/// retained, and a fresh owner on the same switch is seeded with C, exactly as when C
/// arrived while no owner existed.
#[test]
fn a_change_refused_before_the_bridge_is_retained_as_the_newest() {
    let omni = saved(None, -0.5);
    let fresh = held_note();
    let (mut control, processor) = switch();
    control.mixed_control_change(KEYBOARD, [0xB0, 74, 127]);
    let reference = drive(control, processor, &omni, &fresh, CALLBACKS).quiet();
    assert_eq!(retained(&reference, None), value(127));
    let (reference, _) = reference.close();

    for refusal in ["exhausted source", "halted bridge"] {
        let (mut control, mut processor) = switch();
        assert!(control.enable_mixed(&omni, omni.instruments[0].id));
        for _ in 0..4 {
            callback(&mut processor);
            control.poll(|| omni.clone());
        }
        control.mixed_control_change(SCREEN, [0xB0, 74, 70]);
        match refusal {
            "exhausted source" => control.exhaust_mixed_source_for_test(KEYBOARD),
            _ => control.halt_mixed_bridge_for_test(),
        }
        control.mixed_control_change(KEYBOARD, [0xB0, 74, 127]);
        let notices = control.take_notices();
        assert_eq!(
            notices.len(),
            1,
            "{refusal}: the refusal is reported once: {notices:?}"
        );
        assert_eq!(
            control
                .mixed_control_value(MidiCcSelector::from_saved(74, None).unwrap())
                .map(|level| level.as_f32()),
            value(127),
            "{refusal}: an unconsumed change lost to an earlier stamped one"
        );
        // The refused owner faults on its next poll; retire it and open a fresh one.
        control.poll(|| omni.clone());
        callback(&mut processor);
        control.disable();
        for _ in 0..4 {
            callback(&mut processor);
            control.poll(|| omni.clone());
        }
        assert!(
            control.is_released(),
            "{refusal}: {:?}",
            control.take_notices()
        );
        let _faults = control.take_notices();
        let reopened = drive(control, processor, &omni, &fresh, CALLBACKS).quiet();
        assert_eq!(retained(&reopened, None), value(127), "{refusal}");
        let (reopened, _) = reopened.close();
        assert_identical(&reopened, &reference, refusal);
    }
}

/// A retired owner's late stamp never outranks a new owner's early one. The first owner
/// takes CC 74 = 127 from the on-screen keyboard late in its session and is disabled; a
/// second owner on the same switch takes CC 74 = 20 from the computer keyboard early in
/// its own, whose clock restarted. The new value is retained and reseeded by a reset,
/// exactly as when 127 arrived while no owner existed.
#[test]
fn a_new_owners_change_follows_a_retired_owners_later_stamp() {
    let omni = saved(None, -0.5);
    let script = with(
        held_note(),
        &[
            (1, Step::SourceCc(KEYBOARD, [0xB0, 74, 20])),
            (24, Step::Edit(Box::new(compatible_edit(omni.clone())))),
        ],
    );

    let (control, processor) = switch();
    let first = drive(
        control,
        processor,
        &omni,
        &[(60, Step::SourceCc(SCREEN, [0xB0, 74, 127]))],
        CALLBACKS,
    )
    .quiet();
    assert_eq!(retained(&first, None), value(127));
    let Run {
        mut control,
        mut processor,
        project,
        ..
    } = first;
    control.release_mixed_sources();
    control.poll(|| project.clone());
    callback(&mut processor);
    control.disable();
    callback(&mut processor);
    control.poll(|| project.clone());
    assert!(control.is_released(), "{:?}", control.take_notices());
    let reentered = drive(control, processor, &omni, &script, CALLBACKS).quiet();
    let kept = retained(&reentered, None);
    let (reentered, plans) = reentered.close();

    // The same retained 127, written while no owner existed.
    let (mut control, processor) = switch();
    control.mixed_control_change(SCREEN, [0xB0, 74, 127]);
    let inactive = drive(control, processor, &omni, &script, CALLBACKS).quiet();
    assert_eq!(retained(&inactive, None), value(20));
    let (inactive, inactive_plans) = inactive.close();

    assert_eq!(
        kept,
        value(20),
        "a retired owner's stamp suppressed new input"
    );
    assert_eq!(installs(&plans), installs(&inactive_plans));
    assert_identical(&reentered, &inactive, "re-entry after a retired owner");
}
