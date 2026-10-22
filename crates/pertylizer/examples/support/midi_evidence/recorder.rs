//! Callback-side recorder.
//!
//! Storage and counters are allocated before the input opens and are shared
//! through `Arc`s held by the cold-side consumer, outside the library's
//! userdata. A handler or join panic that loses the producer therefore cannot
//! erase the retained prefix or the counters. The callback copies a bounded
//! payload prefix into a fixed-size record and makes one `try_push`: no
//! allocation, free, lock, I/O, logging or unbounded loop. Its two observer
//! clock reads are isolated measurement work, not production DSP.
//!
//! Every counter describes only publications that reached our callback.
//! Messages lost or skipped before the callback are not counted here and stay
//! unobserved; complete callback-side retention never implies native delivery.

use std::sync::{
    Arc,
    atomic::{AtomicBool, AtomicU64, Ordering},
};

use ringbuf::{
    HeapCons, HeapProd, HeapRb,
    traits::{Consumer, Producer, Split},
};
use thiserror::Error;

use super::{
    model::{
        CallbackCounters, CallbackLine, CallbackSequence, ConnectionGeneration,
        MAX_CALLBACK_WINDOW, MAX_PAYLOAD_PREFIX, NativeMicros, ObserverNanos, PayloadLength,
        PayloadPrefix, Tally,
    },
    observer::ObserverClock,
};

#[derive(Debug, Error, PartialEq, Eq)]
pub(crate) enum RecorderConfigError {
    #[error("callback window must be within 1..={MAX_CALLBACK_WINDOW}")]
    Window,
    #[error("storage capacity must be within 1..=callback window")]
    Storage,
    #[error("payload prefix must be within 1..={MAX_PAYLOAD_PREFIX} bytes")]
    Prefix,
}

/// Validated finite recorder bounds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[must_use]
pub(crate) struct RecorderConfig {
    window: u64,
    storage_capacity: usize,
    prefix_bytes: usize,
}

impl RecorderConfig {
    pub(crate) fn new(
        window: u64,
        storage_capacity: usize,
        prefix_bytes: usize,
    ) -> Result<Self, RecorderConfigError> {
        if window == 0 || window > MAX_CALLBACK_WINDOW {
            return Err(RecorderConfigError::Window);
        }
        let storage_fits = u64::try_from(storage_capacity).is_ok_and(|capacity| capacity <= window);
        if storage_capacity == 0 || !storage_fits {
            return Err(RecorderConfigError::Storage);
        }
        if prefix_bytes == 0 || prefix_bytes > MAX_PAYLOAD_PREFIX {
            return Err(RecorderConfigError::Prefix);
        }
        Ok(Self {
            window,
            storage_capacity,
            prefix_bytes,
        })
    }

    pub(crate) const fn window(self) -> u64 {
        self.window
    }

    pub(crate) const fn storage_capacity(self) -> usize {
        self.storage_capacity
    }

    pub(crate) const fn prefix_bytes(self) -> usize {
        self.prefix_bytes
    }
}

/// Fixed counters shared by the producer and the cold side.
#[derive(Debug, Default)]
pub(crate) struct SharedCounters {
    stop: AtomicBool,
    invocations: AtomicU64,
    retained: AtomicU64,
    dropped_storage_full: AtomicU64,
    outside_window: AtomicU64,
    after_stop: AtomicU64,
    record_faults: AtomicU64,
    truncated_payloads: AtomicU64,
    observer_backsteps: AtomicU64,
}

impl SharedCounters {
    pub(crate) fn invocations(&self) -> u64 {
        self.invocations.load(Ordering::Acquire)
    }

    fn snapshot(&self) -> CallbackCounters {
        let read = |counter: &AtomicU64| Tally::new(counter.load(Ordering::Acquire));
        CallbackCounters {
            invocations: read(&self.invocations),
            retained: read(&self.retained),
            dropped_storage_full: read(&self.dropped_storage_full),
            outside_window: read(&self.outside_window),
            after_stop: read(&self.after_stop),
            record_faults: read(&self.record_faults),
            truncated_payloads: read(&self.truncated_payloads),
            observer_backsteps: read(&self.observer_backsteps),
        }
    }
}

/// The producer moved into the library callback.
pub(crate) struct RecorderProducer<C: ObserverClock> {
    shared: Arc<SharedCounters>,
    ring: HeapProd<CallbackLine>,
    clock: C,
    config: RecorderConfig,
    generation: ConnectionGeneration,
    /// The previous successful observer reading on this serial callback
    /// thread, entry or exit. Every reading must be at or after it.
    last_reading: Option<ObserverNanos>,
}

impl<C: ObserverClock> RecorderProducer<C> {
    /// Records one callback publication. Each invocation increments exactly one
    /// of: after-stop, outside-window, record-fault, retained or storage-full.
    /// Counts a backstep when a reading precedes the previous one, including
    /// an exit before its own entry or an entry before the previous exit.
    fn note_reading(&mut self, reading: ObserverNanos) {
        if self.last_reading.is_some_and(|last| reading < last) {
            self.shared
                .observer_backsteps
                .fetch_add(1, Ordering::AcqRel);
        }
        self.last_reading = Some(reading);
    }

    pub(crate) fn observe(&mut self, native_us: u64, payload: &[u8]) {
        let entry = self.clock.now();
        if let Ok(reading) = entry {
            self.note_reading(reading);
        }
        let sequence = self.shared.invocations.fetch_add(1, Ordering::AcqRel);
        if self.shared.stop.load(Ordering::Acquire) {
            self.shared.after_stop.fetch_add(1, Ordering::AcqRel);
            return;
        }
        if sequence >= self.config.window {
            self.shared.outside_window.fetch_add(1, Ordering::AcqRel);
            return;
        }
        let (Ok(entry), Ok(length)) = (entry, u64::try_from(payload.len())) else {
            self.shared.record_faults.fetch_add(1, Ordering::AcqRel);
            return;
        };
        let prefix = PayloadPrefix::copy_bounded(payload, self.config.prefix_bytes);
        let truncated = payload.len() > self.config.prefix_bytes;
        let Ok(exit) = self.clock.now() else {
            self.shared.record_faults.fetch_add(1, Ordering::AcqRel);
            return;
        };
        self.note_reading(exit);
        let record = CallbackLine {
            sequence: CallbackSequence::new(sequence),
            connection_generation: self.generation,
            native_us: NativeMicros::new(native_us),
            payload_length: PayloadLength::new(length),
            payload_prefix: prefix,
            observer_entry_ns: entry,
            observer_exit_ns: exit,
        };
        if self.ring.try_push(record).is_ok() {
            self.shared.retained.fetch_add(1, Ordering::AcqRel);
            if truncated {
                self.shared
                    .truncated_payloads
                    .fetch_add(1, Ordering::AcqRel);
            }
        } else {
            self.shared
                .dropped_storage_full
                .fetch_add(1, Ordering::AcqRel);
        }
    }
}

/// Builds the exact closure handed to the library, so allocation controls
/// measure the shipped callback body rather than a stand-in.
pub(crate) fn library_callback<C: ObserverClock>(
    mut producer: RecorderProducer<C>,
) -> impl FnMut(u64, &[u8], &mut ()) + Send + 'static {
    move |native_us, payload, _userdata| producer.observe(native_us, payload)
}

/// Cold-side owner of the storage and counters.
pub(crate) struct RecorderConsumer {
    shared: Arc<SharedCounters>,
    ring: HeapCons<CallbackLine>,
    retained: Vec<CallbackLine>,
}

impl RecorderConsumer {
    pub(crate) fn shared(&self) -> &Arc<SharedCounters> {
        &self.shared
    }

    /// Moves published records into the preallocated cold-side vector.
    pub(crate) fn drain(&mut self) {
        while let Some(record) = self.ring.try_pop() {
            self.retained.push(record);
        }
    }

    /// Closes the finite window: later callbacks are counted, not retained.
    pub(crate) fn request_stop(&self) {
        self.shared.stop.store(true, Ordering::Release);
    }

    /// Drains the remaining storage and freezes the counters. Call after the
    /// handler thread has been joined, or after its join panicked.
    pub(crate) fn finish(mut self) -> (Vec<CallbackLine>, CallbackCounters) {
        self.drain();
        let counters = self.shared.snapshot();
        (self.retained, counters)
    }
}

pub(crate) fn recorder<C: ObserverClock>(
    config: RecorderConfig,
    generation: ConnectionGeneration,
    clock: C,
) -> (RecorderProducer<C>, RecorderConsumer) {
    let (ring_producer, ring_consumer) =
        HeapRb::<CallbackLine>::new(config.storage_capacity()).split();
    let shared = Arc::new(SharedCounters::default());
    let retained_capacity = usize::try_from(config.window()).unwrap_or(config.storage_capacity());
    (
        RecorderProducer {
            shared: Arc::clone(&shared),
            ring: ring_producer,
            clock,
            config,
            generation,
            last_reading: None,
        },
        RecorderConsumer {
            shared,
            ring: ring_consumer,
            retained: Vec::with_capacity(retained_capacity),
        },
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::midi_evidence::observer::fake::ScriptedClock;

    fn config(window: u64, storage: usize, prefix: usize) -> RecorderConfig {
        RecorderConfig::new(window, storage, prefix).unwrap()
    }

    fn sum(counters: &CallbackCounters) -> u64 {
        counters.retained.get()
            + counters.dropped_storage_full.get()
            + counters.outside_window.get()
            + counters.after_stop.get()
            + counters.record_faults.get()
    }

    #[test]
    fn configuration_bounds_are_finite_and_nonzero() {
        assert_eq!(
            RecorderConfig::new(0, 1, 1),
            Err(RecorderConfigError::Window)
        );
        assert_eq!(
            RecorderConfig::new(MAX_CALLBACK_WINDOW + 1, 1, 1),
            Err(RecorderConfigError::Window)
        );
        assert_eq!(
            RecorderConfig::new(4, 0, 1),
            Err(RecorderConfigError::Storage)
        );
        assert_eq!(
            RecorderConfig::new(4, 5, 1),
            Err(RecorderConfigError::Storage)
        );
        assert_eq!(
            RecorderConfig::new(4, 4, 0),
            Err(RecorderConfigError::Prefix)
        );
        assert_eq!(
            RecorderConfig::new(4, 4, MAX_PAYLOAD_PREFIX + 1),
            Err(RecorderConfigError::Prefix)
        );
        assert!(RecorderConfig::new(MAX_CALLBACK_WINDOW, 1, MAX_PAYLOAD_PREFIX).is_ok());
    }

    #[test]
    fn finite_prefix_keeps_valid_zero_timestamps_units_and_lengths() {
        let clock = ScriptedClock::new(&[Some(0), Some(0), Some(10), Some(11)]);
        let (mut producer, consumer) =
            recorder(config(2, 2, 3), ConnectionGeneration::FIRST, clock);
        producer.observe(0, &[0xb0, 0, 0]);
        producer.observe(7, &[0xf0, 1, 2, 3, 0xf7]);
        producer.observe(8, &[0x90, 1, 1]);
        let (records, counters) = consumer.finish();
        assert_eq!(records.len(), 2);
        assert_eq!(records[0].native_us, NativeMicros::new(0));
        assert_eq!(records[0].observer_entry_ns, ObserverNanos::new(0));
        assert_eq!(records[0].payload_prefix.as_bytes(), &[0xb0, 0, 0]);
        assert_eq!(records[1].payload_length, PayloadLength::new(5));
        assert_eq!(records[1].payload_prefix.as_bytes(), &[0xf0, 1, 2]);
        assert_eq!(counters.invocations, Tally::new(3));
        assert_eq!(counters.retained, Tally::new(2));
        assert_eq!(counters.outside_window, Tally::new(1));
        assert_eq!(counters.truncated_payloads, Tally::new(1));
        assert_eq!(sum(&counters), counters.invocations.get());
    }

    #[test]
    fn storage_pressure_is_counted_and_holes_are_attributed() {
        let clock = ScriptedClock::stepping(100, 1, 64);
        let (mut producer, consumer) =
            recorder(config(8, 2, 3), ConnectionGeneration::FIRST, clock);
        for value in 0..5_u8 {
            producer.observe(u64::from(value), &[0xb0, 0, value]);
        }
        let (records, counters) = consumer.finish();
        assert_eq!(
            records.iter().map(|r| r.sequence.get()).collect::<Vec<_>>(),
            [0, 1]
        );
        assert_eq!(counters.dropped_storage_full, Tally::new(3));
        assert_eq!(sum(&counters), 5);
    }

    #[test]
    fn stop_request_counts_late_callbacks_without_retaining_them() {
        let clock = ScriptedClock::stepping(0, 1, 64);
        let (mut producer, consumer) =
            recorder(config(8, 8, 3), ConnectionGeneration::FIRST, clock);
        producer.observe(1, &[0xb0, 0, 1]);
        consumer.request_stop();
        producer.observe(2, &[0xb0, 0, 2]);
        let (records, counters) = consumer.finish();
        assert_eq!(records.len(), 1);
        assert_eq!(counters.after_stop, Tally::new(1));
        assert_eq!(sum(&counters), 2);
        // A producer outliving the consumer can still be invoked safely.
        producer.observe(3, &[0xb0, 0, 3]);
    }

    #[test]
    fn clock_faults_and_backsteps_are_counted_not_hidden() {
        // entry, exit pairs: (10, 11), fault entry, (5, 6) backstep, (20, fault exit)
        let clock =
            ScriptedClock::new(&[Some(10), Some(11), None, Some(5), Some(6), Some(20), None]);
        let (mut producer, consumer) =
            recorder(config(8, 8, 3), ConnectionGeneration::FIRST, clock);
        for value in 0..4_u8 {
            producer.observe(u64::from(value), &[0xb0, 0, value]);
        }
        let (records, counters) = consumer.finish();
        assert_eq!(records.len(), 2);
        assert_eq!(counters.record_faults, Tally::new(2));
        assert_eq!(counters.observer_backsteps, Tally::new(1));
        assert_eq!(sum(&counters), 4);
    }

    #[test]
    fn backsteps_between_consecutive_brackets_and_inside_one_are_counted() {
        // (1000, 2000) then (1020, 1030): the second entry precedes the first exit.
        let clock = ScriptedClock::new(&[Some(1_000), Some(2_000), Some(1_020), Some(1_030)]);
        let (mut producer, consumer) =
            recorder(config(8, 8, 3), ConnectionGeneration::FIRST, clock);
        producer.observe(0, &[0xb0, 0, 0]);
        producer.observe(1, &[0xb0, 0, 1]);
        let (records, counters) = consumer.finish();
        assert_eq!(records.len(), 2, "readings are retained raw");
        assert_eq!(counters.observer_backsteps, Tally::new(1));

        // An exit before its own entry is a backstep as well.
        let clock = ScriptedClock::new(&[Some(50), Some(40)]);
        let (mut producer, consumer) =
            recorder(config(8, 8, 3), ConnectionGeneration::FIRST, clock);
        producer.observe(0, &[0xb0, 0, 0]);
        assert_eq!(consumer.finish().1.observer_backsteps, Tally::new(1));
    }

    #[test]
    fn retained_storage_survives_a_panicking_handler_that_owns_the_producer() {
        let clock = ScriptedClock::stepping(0, 1, 64);
        let (producer, consumer) = recorder(config(8, 8, 3), ConnectionGeneration::FIRST, clock);
        let handler = std::thread::spawn(move || {
            let mut callback = library_callback(producer);
            callback(1, &[0xb0, 0, 1], &mut ());
            callback(2, &[0xb0, 0, 2], &mut ());
            panic!("simulated handler panic after two callbacks");
        });
        assert!(handler.join().is_err());
        let (records, counters) = consumer.finish();
        assert_eq!(records.len(), 2);
        assert_eq!(counters.invocations, Tally::new(2));
    }

    #[test]
    fn library_callback_body_neither_allocates_nor_frees() {
        // (entry, exit): (1, 2) (0 backstep, 3) (4, 5) (6, fault) then entries 7 and 8.
        let clock = ScriptedClock::new(&[
            Some(1),
            Some(2),
            Some(0),
            Some(3),
            Some(4),
            Some(5),
            Some(6),
            None,
            Some(7),
            Some(8),
        ]);
        let (producer, consumer) = recorder(config(4, 2, 4), ConnectionGeneration::FIRST, clock);
        let mut callback = library_callback(producer);
        let oversized = [0xf0_u8; 512];
        let measured = allocation_counter::measure(|| {
            callback(0, &[0xb0, 0, 0], &mut ()); // retained
            callback(1, &oversized, &mut ()); // retained, truncated, backstep entry
            callback(2, &[0xb0, 0, 2], &mut ()); // storage full
            callback(3, &[0xb0, 0, 3], &mut ()); // record fault on exit read
            callback(4, &[0xb0, 0, 4], &mut ()); // outside window
        });
        assert_eq!(measured.count_total, 0, "callback allocated");
        assert_eq!(measured.count_current, 0, "callback freed or leaked");
        assert_eq!(measured.bytes_current, 0);
        consumer.request_stop();
        let measured = allocation_counter::measure(|| callback(5, &[0xb0, 0, 5], &mut ()));
        assert_eq!(measured.count_total, 0);
        assert_eq!(measured.count_current, 0);
        let (_, counters) = consumer.finish();
        assert_eq!(counters.invocations, Tally::new(6));
        assert_eq!(counters.retained, Tally::new(2));
        assert_eq!(counters.truncated_payloads, Tally::new(1));
        assert_eq!(counters.dropped_storage_full, Tally::new(1));
        assert_eq!(counters.record_faults, Tally::new(1));
        assert_eq!(counters.outside_window, Tally::new(1));
        assert_eq!(counters.after_stop, Tally::new(1));
        assert_eq!(counters.observer_backsteps, Tally::new(1));
    }

    #[test]
    fn allocation_guard_detects_allocation_and_free() {
        let owned = Box::new(1_u64);
        let measured = allocation_counter::measure(|| drop(std::hint::black_box(owned)));
        assert_eq!(measured.count_current, -1);
        let measured = allocation_counter::measure(|| drop(std::hint::black_box(Box::new(1_u64))));
        assert_eq!(measured.count_total, 1);
    }
}
