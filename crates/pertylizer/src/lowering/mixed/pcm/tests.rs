use super::*;
fn configuration(rate: u32, layout: ChannelLayout) -> (MixedPcmConfig, HostProfile) {
    let device = DeviceSampleRate::new(rate);
    (
        MixedPcmConfig::new(device, layout, FrameCount::new(u64::from(rate))).unwrap(),
        HostProfile::harness(
            synth_engine_v2::quantities::SampleRate::new(device.as_f32()).unwrap(),
            FrameCount::new(4096),
            layout,
        )
        .unwrap(),
    )
}
#[test]
fn maximum_pcm_reservation_covers_real_allocations() {
    for output_rate in [44_100, 48_000, 96_000, 192_000] {
        let (config, _) = configuration(192_000, ChannelLayout::Stereo);
        let (_, profile) = configuration(output_rate, ChannelLayout::Stereo);
        let mut owners = None;
        let allocated = allocation_counter::measure(|| {
            owners = Some(prepare(config, &profile, Arc::new(AtomicBool::new(false))).unwrap())
        });
        let (input, _audio, mut capture) = owners.unwrap();
        assert!(allocated.bytes_total <= capture.prepared_bytes().get());
        assert!(capture.prepared_bytes().get() <= capture.bytes_reserved().get());
        assert!(capture.complete(input.stop(MixedPcmStop::Finished)).is_ok());
        assert_eq!(capture.status(), MixedPcmStatus::Complete);
    }
}
#[test]
fn destruction_marker_cannot_release_roots_before_the_last_input_reference() {
    let (config, profile) = configuration(48_000, ChannelLayout::Mono);
    let (mut input, _audio, mut capture) =
        prepare(config, &profile, Arc::new(AtomicBool::new(false))).unwrap();
    input.process(&[0.25; 64], None).unwrap();
    let trailing_reference = Arc::clone(&input.life);
    let dropped = allocation_counter::measure(|| drop(input));
    assert_eq!((dropped.count_total, dropped.count_current), (0, 0));
    capture.poll();
    assert!(capture.worker.is_some());
    assert_eq!(capture.status(), MixedPcmStatus::AwaitingSource);
    assert!(capture.take().is_none());
    drop(trailing_reference);
    capture.poll();
    assert_eq!(
        capture.status(),
        MixedPcmStatus::Interrupted(MixedPcmInterruption::SourceDestroyed)
    );
    assert_eq!(
        capture.take().unwrap().samples().collect::<Vec<_>>(),
        vec![0.25; 64]
    );
}
#[test]
fn abandoning_a_stop_token_retains_an_explicitly_interrupted_take() {
    let (config, profile) = configuration(48_000, ChannelLayout::Mono);
    let (mut input, _audio, mut capture) =
        prepare(config, &profile, Arc::new(AtomicBool::new(false))).unwrap();
    input.process(&[0.5; 64], None).unwrap();
    let token = input.stop(MixedPcmStop::Finished);
    assert_eq!(capture.status(), MixedPcmStatus::AwaitingSource);
    capture.poll();
    assert!(capture.take().is_none());
    drop(token);
    capture.poll();
    assert_eq!(
        capture.status(),
        MixedPcmStatus::Interrupted(MixedPcmInterruption::SourceDestroyed)
    );
    assert_eq!(capture.take().unwrap().frames(), FrameCount::new(64));
    assert!(capture.can_dispose());
}
#[test]
fn host_mix_saturates_only_finite_range_and_preserves_zero_wet_bits_without_heap() {
    let (config, profile) = configuration(48_000, ChannelLayout::Mono);
    let (_input, mut audio, _capture) =
        prepare(config, &profile, Arc::new(AtomicBool::new(false))).unwrap();
    audio.scratch[..3].copy_from_slice(&[f32::MAX, -f32::MAX, 0.0]);
    let mut dry = [f32::MAX, -f32::MAX, -0.0];
    let measured = allocation_counter::measure(|| {
        audio.mix(&mut AudioBlockMut::new(&mut dry, 3, ChannelLayout::Mono).unwrap())
    });
    assert_eq!((measured.count_total, measured.count_current), (0, 0));
    assert_eq!(
        dry.map(f32::to_bits),
        [f32::MAX, -f32::MAX, -0.0].map(f32::to_bits)
    );
}

#[test]
fn invalid_source_samples_freeze_the_original_prefix_with_a_visible_fault() {
    let (config, profile) = configuration(48_000, ChannelLayout::Mono);
    let (mut input, _audio, mut capture) =
        prepare(config, &profile, Arc::new(AtomicBool::new(false))).unwrap();
    input.process(&[0.25; 64], None).unwrap();
    assert!(input.process(&[f32::NAN; 64], None).is_err());
    assert!(input.process(&[0.5; 64], None).is_err());
    assert_eq!(capture.status(), MixedPcmStatus::AwaitingSource);
    assert!(capture.complete(input.stop(MixedPcmStop::Finished)).is_ok());
    assert_eq!(
        capture.status(),
        MixedPcmStatus::Interrupted(MixedPcmInterruption::SourceFault)
    );
    assert_eq!(capture.first_gap(), Some(InputFrame::new(64)));
    assert_eq!(
        capture.take().unwrap().samples().collect::<Vec<_>>(),
        vec![0.25; 64]
    );
}

#[test]
fn every_shared_host_fault_stops_source_admission_without_a_control_poll() {
    let (config, profile) = configuration(48_000, ChannelLayout::Mono);
    let fault = Arc::new(AtomicBool::new(false));
    let (mut input, _audio, mut capture) = prepare(config, &profile, Arc::clone(&fault)).unwrap();
    input.process(&[0.25; 64], None).unwrap();
    fault.store(true, Ordering::Release);
    assert!(input.process(&[0.5; 64], None).is_err());
    assert_eq!(capture.status(), MixedPcmStatus::AwaitingSource);
    assert!(capture.complete(input.stop(MixedPcmStop::Finished)).is_ok());
    assert_eq!(
        capture.status(),
        MixedPcmStatus::Interrupted(MixedPcmInterruption::SessionEnded)
    );
    assert_eq!(capture.take().unwrap().frames(), FrameCount::new(64));
}

#[test]
fn empty_callbacks_preserve_the_actual_pcm_buffer_and_recording_position() {
    for layout in [ChannelLayout::Mono, ChannelLayout::Stereo] {
        let (config, profile) = configuration(48_000, layout);
        let (mut input, mut audio, mut capture) =
            prepare(config, &profile, Arc::new(AtomicBool::new(false))).unwrap();
        let report = input
            .process(&vec![0.25; 4096 * layout.channels()], None)
            .unwrap();
        audio.prepare_callback(64, layout).unwrap();
        let buffered = audio.monitor.buffered();
        let counters = audio.monitor.counters();
        assert!(buffered.as_u64() > 0);
        let empty = input.process(&[], None).unwrap();
        assert_eq!(empty.next, report.next);
        assert_eq!(empty.gap, report.gap);
        audio.prepare_callback(0, layout).unwrap();
        assert_eq!(audio.monitor.buffered(), buffered);
        assert_eq!(audio.monitor.counters(), counters);
        assert!(capture.complete(input.stop(MixedPcmStop::Finished)).is_ok());
        assert_eq!(capture.status(), MixedPcmStatus::Complete);
        assert_eq!(capture.take().unwrap().frames(), FrameCount::new(4096));
    }
}

#[test]
fn rate_conversion_does_not_raise_the_native_source_callback_limit() {
    let (config, _) = configuration(192_000, ChannelLayout::Stereo);
    let (_, profile) = configuration(44_100, ChannelLayout::Stereo);
    let (mut input, _audio, mut capture) =
        prepare(config, &profile, Arc::new(AtomicBool::new(false))).unwrap();
    let samples = vec![0.25; 4097 * 2];
    let measured = allocation_counter::measure(|| {
        assert!(input.process(&samples, None).is_err());
    });
    assert_eq!((measured.count_total, measured.count_current), (0, 0));
    assert!(capture.complete(input.stop(MixedPcmStop::Finished)).is_ok());
    assert_eq!(
        capture.status(),
        MixedPcmStatus::Interrupted(MixedPcmInterruption::SourceFault)
    );
    assert_eq!(capture.take().unwrap().frames(), FrameCount::ZERO);
    assert_eq!(capture.first_gap(), Some(InputFrame::new(0)));
}

#[test]
fn unequal_rate_preparation_still_rejects_unselected_output_rates() {
    let (config, _) = configuration(48_000, ChannelLayout::Stereo);
    let profile = HostProfile::harness(
        synth_engine_v2::quantities::SampleRate::new(88_200.0).unwrap(),
        FrameCount::new(4096),
        ChannelLayout::Stereo,
    )
    .unwrap();
    assert!(matches!(
        prepare(config, &profile, Arc::new(AtomicBool::new(false))),
        Err(PcmError::Configuration)
    ));
}
