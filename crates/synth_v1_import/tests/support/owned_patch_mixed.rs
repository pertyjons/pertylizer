//! Actual fresh project source bound to the existing mixed owner.
use super::*;
use synth_engine_v2::{
    host::mixed_targets::MixedTargetAdmission, quantities::HeldNoteCount, stream::MixedJoinedStream,
};
fn fixture() -> (ProjectSnapshot, owned_patch::NativeProgram) {
    sampler_fixture(120)
}

fn sampler_fixture(first_duration: u16) -> (ProjectSnapshot, owned_patch::NativeProgram) {
    let mut recipe = dsp_recipe(MidiNote::A4);
    recipe.voices = 4.try_into().unwrap();
    recipe.notes = json!([
        {"id":0,"start":0,"duration":first_duration,"pitch":69,"velocity":0.25},
        {"id":1,"start":60,"duration":120,"pitch":69,"velocity":0.875}
    ]);
    let snapshot = captured_source_with_recipe(CapturedSource::FreshProject, Some(&recipe));
    let split =
        owned_patch::MixedVoiceSplit::new(HeldNoteCount::measured(2), HeldNoteCount::measured(2))
            .unwrap();
    let program = owned_patch::compile_mixed(
        &snapshot,
        &requests(&snapshot),
        profile(),
        limits(),
        MixPolicy::FloatHeadroom,
        split,
    )
    .unwrap();
    (snapshot, program)
}
#[test]
fn actual_fresh_source_keeps_its_graph_and_exact_edges_under_an_explicit_host_split() {
    let (snapshot, input) = fixture();
    let exclusive = program(&snapshot);
    assert_eq!(input.authored(), exclusive.authored());
    assert_eq!(input.derived(), exclusive.derived());
    assert_eq!(input.plan().voice_instances().get(), 4);
    assert_eq!(
        input
            .plan()
            .note_producer_ranges()
            .iter()
            .map(|n| n.get())
            .collect::<Vec<_>>(),
        [2, 2]
    );
    let binding = MixedTargetAdmission::admit_exact(
        input.plan().clone(),
        input.notes().stream().clone(),
        input.target().unwrap(),
    )
    .unwrap();
    let prepared = MixedJoinedStream::open(
        binding,
        StreamAnchor::new(SampleTime::ZERO, PlanPosition::ZERO),
    )
    .unwrap()
    .prepare_initial()
    .unwrap();
    let history = prepared
        .prepare_history(SampleTime::new(64), PlanPosition::new(700))
        .unwrap();
    let suffix = prepared.prepare_suffix(history).unwrap();
    let candidate = prepared.stamp_suffix(suffix).unwrap();
    assert!(candidate.event_count().get() > 0);
}

use ringbuf::{
    HeapCons, HeapProd, HeapRb,
    traits::{Consumer, Observer, Producer, Split},
};
use synth_engine_v2::{
    quantities::EventCount,
    stream::{
        MixedActivationKind, MixedSourceKeyUp, MixedSourceNoteOn, MixedTransferArmed,
        MixedTransferCommand, MixedTransferConsumer, MixedTransferCustody, MixedTransferPlaces,
        MixedTransferProducer, MixedTransferQueue, MixedTransferResult,
    },
    transport::LoopInterval,
};
struct Queue<T>(HeapRb<T>);
struct Sender<T>(HeapProd<T>);
struct Receiver<T>(HeapCons<T>);
impl<T> MixedTransferQueue<T> for Queue<T> {
    type Producer = Sender<T>;
    type Consumer = Receiver<T>;
    fn capacity(&self) -> MixedTransferPlaces {
        MixedTransferPlaces::new(self.0.capacity().get())
    }
    fn occupied(&self) -> MixedTransferPlaces {
        MixedTransferPlaces::new(self.0.occupied_len())
    }
    fn split(self) -> (Self::Producer, Self::Consumer) {
        let (sender, receiver) = self.0.split();
        (Sender(sender), Receiver(receiver))
    }
}
impl<T> MixedTransferProducer<T> for Sender<T> {
    fn try_push(&mut self, packet: T) -> std::result::Result<(), T> {
        self.0.try_push(packet)
    }
}
impl<T> MixedTransferConsumer<T> for Receiver<T> {
    fn try_pop(&mut self) -> Option<T> {
        self.0.try_pop()
    }
}
type Rig = MixedTransferArmed<Queue<MixedTransferCommand>, Queue<MixedTransferResult>>;
fn arm(input: &owned_patch::NativeProgram) -> Rig {
    let binding = MixedTargetAdmission::admit_exact(
        input.plan().clone(),
        input.notes().stream().clone(),
        input.target().unwrap(),
    )
    .unwrap();
    let prepared = MixedJoinedStream::open(
        binding,
        StreamAnchor::new(SampleTime::ZERO, PlanPosition::ZERO),
    )
    .unwrap()
    .prepare_initial()
    .unwrap();
    let history = prepared
        .prepare_history(SampleTime::new(64), PlanPosition::new(700))
        .unwrap();
    let suffix = prepared.prepare_suffix(history).unwrap();
    assert!(suffix.omitted_release_count().get() > 0);
    let candidate = prepared.stamp_suffix(suffix).unwrap();
    let depth = profile()
        .limits()
        .events()
        .queues()
        .performance_ingress_capacity()
        .as_usize()
        .unwrap();
    prepared
        .arm_transfer_rehearsal(
            candidate,
            &profile(),
            Queue(HeapRb::new(depth)),
            Queue(HeapRb::new(depth)),
        )
        .unwrap()
}
fn advance(
    rig: &mut Rig,
    frames: usize,
    partition: usize,
    out: &mut Vec<f32>,
) -> Vec<synth_engine_v2::stream::MixedTransferCommandId> {
    let mut collected = Vec::new();
    let mut samples = vec![9.0; frames * 2];
    for chunk in samples.chunks_mut(partition * 2) {
        let count = chunk.len() / 2;
        let block = AudioBlockMut::new(chunk, count, ChannelLayout::Stereo).unwrap();
        let measured =
            allocation_counter::measure(|| rig.audio.render(&mut rig.audio_port, block).unwrap());
        assert_eq!(measured.count_total, 0, "mixed source callback allocated");
        assert_eq!(
            measured.count_current, 0,
            "mixed source callback reclaimed heap storage"
        );
        while let Some(report) = rig.control.collect(&mut rig.control_port).unwrap() {
            collected.push(report.id());
        }
    }
    out.extend(samples);
    collected
}
fn reopened(snapshot: &ProjectSnapshot) -> ProjectSnapshot {
    use synth_project_v2::json::{CanonicalJsonBytes, CanonicalJsonDepth, CanonicalJsonLimits};
    let encoded = serde_json::to_string(snapshot.document()).unwrap();
    let decoded = synth_project_v2::document::ProjectDocument::decode_json(
        &encoded,
        snapshot.assets(),
        CanonicalJsonLimits {
            bytes: CanonicalJsonBytes::new(encoded.len()),
            depth: CanonicalJsonDepth::MAX,
        },
    )
    .unwrap();
    let reopened = capture(decoded.candidate(), snapshot.assets().clone());
    assert_ne!(
        reopened.revision().instance(),
        snapshot.revision().instance()
    );
    reopened
}
fn compile_mixed(snapshot: &ProjectSnapshot) -> owned_patch::NativeProgram {
    owned_patch::compile_mixed(
        snapshot,
        &requests(snapshot),
        profile(),
        limits(),
        MixPolicy::FloatHeadroom,
        owned_patch::MixedVoiceSplit::new(HeldNoteCount::measured(2), HeldNoteCount::measured(2))
            .unwrap(),
    )
    .unwrap()
}
#[test]
fn actual_exact_source_seek_and_loops_preserve_a_live_sampler_through_cuts_and_cold_retirement() {
    let (snapshot, input) = fixture();
    let original_events = input.notes().stream().events().to_vec();
    let origin_audio = render(&input, 8192);
    let notes = admitted(&input);
    assert_eq!(notes.len(), 2);
    assert_eq!(notes[0].pitch, notes[1].pitch);
    let first = program(&reference(&snapshot, &[notes[0].clone()]));
    let second = program(&reference(&snapshot, &[notes[1].clone()]));
    let mut live = notes[0].clone();
    live.velocity = synth_project_v2::notes::NoteVelocity::new(
        synth_project_v2::sampling::UnitValue::try_from(0.5).unwrap(),
    );
    live.duration = Some(TickSpan::new(960));
    let live = program(&reference(&snapshot, &[live]));
    let frames = 10_200_usize;
    let first_audio = render(&first, frames + QUANTUM_FRAMES as usize);
    let second_audio = render(&second, frames + 700 + QUANTUM_FRAMES as usize);
    let live_audio = render(&live, frames + QUANTUM_FRAMES as usize);
    assert!(
        live_audio[3412 * 2..3600 * 2]
            .iter()
            .any(|sample| *sample != 0.0),
        "live PCM must still sound at the first wrap"
    );
    assert!(
        live_audio[6000 * 2..].iter().all(|sample| *sample == 0.0),
        "finite PCM end must remain observable"
    );
    let reload = reopened(&snapshot);
    let reloaded = compile_mixed(&reload);
    assert_eq!(admitted(&reloaded), notes);
    for input in [&input, &reloaded] {
        for looped in [false, true] {
            let mut partition_reference = None;
            for partition in [17, 64, 127, 256] {
                let mut rig = arm(input);
                let (on_id, handle) = rig
                    .control
                    .submit_note_on(
                        &mut rig.control_port,
                        MixedSourceNoteOn {
                            at: SampleTime::ZERO,
                            channel: synth_engine_v2::quantities::MidiChannel::CH1,
                            key: synth_engine_v2::quantities::MidiNote::new(69).unwrap(),
                            velocity: synth_engine_v2::quantities::Velocity::new(0.5).unwrap(),
                        },
                    )
                    .unwrap();
                let mut samples = Vec::new();
                let mut collected = advance(&mut rig, 256, partition, &mut samples);
                if looped {
                    let interval =
                        LoopInterval::new(PlanPosition::new(700), PlanPosition::new(3600)).unwrap();
                    let offer = rig
                        .control
                        .prepare_loop_activation(
                            SampleTime::new(512),
                            interval.start(),
                            interval,
                            SampleTime::new(512),
                            MixedActivationKind::Seek,
                        )
                        .unwrap();
                    rig.audio.offer_activation(offer).unwrap();
                }
                collected.extend(advance(
                    &mut rig,
                    frames + QUANTUM_FRAMES as usize - 256,
                    partition,
                    &mut samples,
                ));
                let (audio_frames, remainder) =
                    samples[QUANTUM_FRAMES as usize * 2..].as_chunks::<2>();
                assert!(remainder.is_empty());
                for (at, actual) in audio_frames.iter().enumerate() {
                    let compiled_position = if looped && at >= 512 {
                        700 + (at - 512) % 2900
                    } else if at >= 64 {
                        700 + at - 64
                    } else {
                        at
                    };
                    let compiled = if at < 64 {
                        &first_audio[compiled_position * 2..compiled_position * 2 + 2]
                    } else {
                        &second_audio[compiled_position * 2..compiled_position * 2 + 2]
                    };
                    for channel in 0..2 {
                        let expected = compiled[channel] + live_audio[at * 2 + channel];
                        assert!(
                            (actual[channel] - expected).abs() < 1e-6,
                            "loop={looped}, partition={partition}, frame={at}, channel={channel}: {} vs {expected}",
                            actual[channel]
                        );
                    }
                }
                if let Some(reference) = &partition_reference {
                    assert_eq!(&samples, reference);
                } else {
                    partition_reference = Some(samples);
                }
                if looped {
                    assert!(rig.audio.compiled_loop().wraps().get() >= 3);
                    assert!(rig.audio.compiled_loop().wrap_releases().get() >= 3);
                    let retired = rig.audio.take_retired_activation().unwrap();
                    let receipt = rig.control.collect_activation(retired).unwrap();
                    let synth_engine_v2::stream::MixedActivationOutcome::Adopted(adopted) =
                        receipt.outcome()
                    else {
                        panic!("mixed exact loop must actually adopt");
                    };
                    assert_eq!(adopted.effective(), SampleTime::new(512));
                }
                assert_eq!(rig.audio.live_holds_outstanding(), EventCount::measured(1));
                let up_at = u64::try_from((frames / 64 + 2) * 64).unwrap();
                let up_id = rig
                    .control
                    .submit_key_up(
                        &mut rig.control_port,
                        MixedSourceKeyUp {
                            at: SampleTime::new(up_at),
                            handle,
                        },
                    )
                    .unwrap();
                collected.extend(advance(&mut rig, 256, partition, &mut Vec::new()));
                assert_eq!(
                    collected,
                    [on_id, up_id],
                    "each accepted command must settle once"
                );
                assert_eq!(rig.audio.live_holds_outstanding(), EventCount::NONE);
                assert_eq!(rig.audio.fault(), None);
                let Rig {
                    control,
                    audio,
                    control_port,
                    audio_port,
                } = rig;
                let ended = control
                    .join(audio, Some(control_port), Some(audio_port))
                    .unwrap();
                assert_eq!(ended.custody(), MixedTransferCustody::Complete);
                assert!(ended.sounding_live().unwrap().is_empty());
                assert!(ended.handles().is_empty());
                assert!(ended.outstanding().is_empty());
                assert_eq!(ended.audio_fault(), None);
                assert_eq!(ended.control_fault(), None);
            }
        }
    }
    assert_eq!(input.notes().stream().events(), original_events);
    assert_eq!(render(&input, 8192), origin_audio);
}

#[test]
fn host_split_refuses_invalid_totals_and_compiled_overload_without_rewriting_the_source() {
    use owned_patch::{Fault, MixedVoiceSplit};
    for (compiled, live) in [(0, 2), (2, 0), (u32::MAX, 1)] {
        assert!(matches!(
            MixedVoiceSplit::new(
                HeldNoteCount::measured(compiled),
                HeldNoteCount::measured(live)
            ),
            Err(Fault::InvalidMixedVoiceSplit { .. })
        ));
    }
    let (snapshot, retained) = fixture();
    let before = render(&retained, 4096);
    let wrong =
        MixedVoiceSplit::new(HeldNoteCount::measured(2), HeldNoteCount::measured(1)).unwrap();
    assert!(matches!(
        owned_patch::compile_mixed(
            &snapshot,
            &requests(&snapshot),
            profile(),
            limits(),
            MixPolicy::FloatHeadroom,
            wrong,
        ),
        Err(Fault::MixedVoiceTotal { .. })
    ));
    let mut recipe = dsp_recipe(MidiNote::A4);
    recipe.voices = 4.try_into().unwrap();
    recipe.notes = json!([
        {"id":0,"start":0,"duration":120,"pitch":69,"velocity":0.25},
        {"id":1,"start":0,"duration":120,"pitch":69,"velocity":0.5},
        {"id":2,"start":0,"duration":120,"pitch":69,"velocity":0.875}
    ]);
    let overloaded = captured_source_with_recipe(CapturedSource::FreshProject, Some(&recipe));
    let exclusive = program(&overloaded);
    let split =
        MixedVoiceSplit::new(HeldNoteCount::measured(2), HeldNoteCount::measured(2)).unwrap();
    assert!(matches!(
        owned_patch::compile_mixed(
            &overloaded,
            &requests(&overloaded),
            profile(),
            limits(),
            MixPolicy::FloatHeadroom,
            split,
        ),
        Err(Fault::Notes(_))
    ));
    assert_eq!(exclusive.notes().stream().events().len(), 6);
    let retry = owned_patch::compile_mixed(
        &snapshot,
        &requests(&snapshot),
        profile(),
        limits(),
        MixPolicy::FloatHeadroom,
        split,
    )
    .unwrap();
    assert_eq!(render(&retry, 4096), before);
    assert_eq!(render(&retained, 4096), before);
}

#[test]
fn monophonic_and_unison_producers_sum_independently_across_the_compiled_seek() {
    use synth_project_v2::document::AllocationMode;
    // A fresh compiled attack after the cut must sound even in legato mode.
    let (snapshot, _) = sampler_fixture(45);
    for mode in [
        AllocationMode::Mono,
        AllocationMode::Legato,
        AllocationMode::Unison,
    ] {
        let mut data = snapshot.document().candidate();
        data.instruments[0].performance.allocation_mode = mode;
        let snapshot = capture(data, snapshot.assets().clone());
        let compiled = compile_mixed(&snapshot);
        let mut expected = Vec::new();
        let mut alone = arm(&compiled);
        let _receipts = advance(&mut alone, 4096, 64, &mut expected);
        let mut previous = None;
        for partition in [17, 256] {
            let mut both = arm(&compiled);
            let _accepted = both
                .control
                .submit_note_on(
                    &mut both.control_port,
                    MixedSourceNoteOn {
                        at: SampleTime::ZERO,
                        channel: synth_engine_v2::quantities::MidiChannel::CH1,
                        key: synth_engine_v2::quantities::MidiNote::new(69).unwrap(),
                        velocity: synth_engine_v2::quantities::Velocity::FULL,
                    },
                )
                .unwrap();
            let mut samples = Vec::new();
            let receipts = advance(&mut both, 4096, partition, &mut samples);
            assert_eq!(receipts.len(), 1);
            let after_seek = 256 * 2..4096 * 2;
            assert!(
                expected[after_seek.clone()]
                    .iter()
                    .any(|sample| *sample != 0.0)
            );
            assert_ne!(samples[after_seek.clone()], expected[after_seek]);
            if let Some(first) = previous.as_ref() {
                assert_eq!(&samples, first);
            }
            previous = Some(samples);
        }
    }
}
