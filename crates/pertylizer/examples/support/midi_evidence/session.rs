//! Acquisition orchestration over replaceable source, sequencer and clock
//! providers. The fake providers in the controls drive this same code.
//!
//! Order: allocate recorder storage, open (inside a panic boundary), bind the
//! receiving port and queue, start any fixture stimulus, query the bound queue
//! on the cold side while draining callbacks, close the finite window, recheck
//! identity, close explicitly outside unwinding (inside a panic boundary), then
//! freeze the counters.
//!
//! Once the input is open, every outcome is retained in the returned record:
//! a refused binding, a failed stage, a lost or changed receiving port and a
//! panicking close all keep the callback prefix and counters. In pinned midir
//! a handler panic drops the handler-owned ALSA client, removing the receiving
//! port and its queue before `close` panics on join, so that path must still
//! produce a record. Only a failure to open returns `Err`.

use std::{
    panic::{AssertUnwindSafe, catch_unwind},
    thread,
    time::{Duration, Instant},
};

use thiserror::Error;

use super::{
    binding::{Binding, PortView, ReceiverLabels, bind, recheck},
    model::{
        AcquisitionOutcome, AlsaAddress, AlsaQueueId, Availability, BindingFailure, BindingOutcome,
        CallbackLine, CloseOutcome, ConnectionGeneration, FailureStage, FixturePlan, FixtureReport,
        FooterBody, IgnoredByLibrary, MAX_QUERY_CAPACITY, QueryLine, QueryPhase, QueryResult,
        QuerySequence, QuerySummary, QueueNanos, QueueTick, RecheckOutcome, StopReason,
        SubscriberSnapshot, Tally, Termination, Text, UnavailableReason, Unproven,
    },
    observer::ObserverClock,
    recorder::{RecorderConfig, RecorderConsumer, library_callback, recorder},
};

/// A native input that delivers callbacks to the supplied closure.
pub(crate) trait Connector {
    type Connection;

    fn connect<F>(&mut self, callback: F) -> Result<Self::Connection, String>
    where
        F: FnMut(u64, &[u8], &mut ()) + Send + 'static;

    /// May panic, as the library's join does; called inside a panic boundary.
    fn close(&mut self, connection: Self::Connection);
}

/// One raw queue-status reply.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct QueueStatusView {
    pub(crate) queue: i32,
    pub(crate) real_time: Duration,
    pub(crate) tick: u32,
    pub(crate) running: u32,
    pub(crate) events: i32,
}

/// The cold-side observer client.
pub(crate) trait Sequencer {
    fn ports(&mut self) -> Result<Vec<PortView>, String>;
    fn subscribers(&mut self, receiver: AlsaAddress) -> Result<Vec<AlsaAddress>, String>;
    /// `Err` carries the library's negative result code.
    fn queue_status(&mut self, queue: AlsaQueueId) -> Result<QueueStatusView, i32>;
}

/// An optional probe-owned event generator addressed to the bound receiver.
pub(crate) trait Stimulus {
    fn plan(&self) -> Availability<FixturePlan>;
    fn start(&mut self, receiver: AlsaAddress) -> Result<(), String>;
    fn finish(&mut self) -> Availability<FixtureReport>;
}

/// Synthetic runs have no stimulus beyond the fake connector's script.
pub(crate) struct NoStimulus;

impl Stimulus for NoStimulus {
    fn plan(&self) -> Availability<FixturePlan> {
        Availability::unavailable(UnavailableReason::SyntheticControl, "fake connector script")
    }

    fn start(&mut self, _receiver: AlsaAddress) -> Result<(), String> {
        Ok(())
    }

    fn finish(&mut self) -> Availability<FixtureReport> {
        Availability::unavailable(UnavailableReason::SyntheticControl, "fake connector script")
    }
}

#[derive(Debug, Clone)]
pub(crate) struct SessionConfig {
    pub(crate) generation: ConnectionGeneration,
    pub(crate) recorder: RecorderConfig,
    pub(crate) labels: ReceiverLabels,
    pub(crate) target_invocations: u64,
    pub(crate) deadline: Duration,
    pub(crate) query_interval: Duration,
    pub(crate) query_capacity: u64,
}

/// Failures before any callback could be delivered; no record exists.
#[derive(Debug, Error)]
pub(crate) enum SessionError {
    #[error("query capacity must be within 1..={MAX_QUERY_CAPACITY}")]
    QueryCapacity,
    #[error("opening the input failed: {0}")]
    Open(String),
    #[error("opening the input panicked: {0}")]
    OpenPanicked(String),
}

/// Everything an opened run observed, successful or not; the caller adds
/// attribution and writes it.
#[derive(Debug, Clone)]
pub(crate) struct SessionRecord {
    pub(crate) binding: BindingOutcome,
    pub(crate) subscribers_at_bind: Availability<SubscriberSnapshot>,
    pub(crate) fixture_plan: Availability<FixturePlan>,
    pub(crate) callbacks: Vec<CallbackLine>,
    pub(crate) queries: Vec<QueryLine>,
    pub(crate) end: FooterBody,
}

pub(crate) fn panic_message(payload: &(dyn std::any::Any + Send)) -> Text {
    if let Some(text) = payload.downcast_ref::<&'static str>() {
        Text::sanitized(text)
    } else if let Some(text) = payload.downcast_ref::<String>() {
        Text::sanitized(text)
    } else {
        Text::sanitized("non-text panic payload")
    }
}

/// The stage and reason an opened run stopped acquiring.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Failure {
    stage: FailureStage,
    detail: Text,
}

impl Failure {
    fn new(stage: FailureStage, detail: &str) -> Self {
        Self {
            stage,
            detail: Text::sanitized(detail),
        }
    }
}

/// Runs cold-side work inside a panic boundary, so the connection is always
/// closed explicitly and never dropped while unwinding.
fn contain<T>(work: impl FnOnce() -> Result<T, Failure>) -> Result<T, Failure> {
    catch_unwind(AssertUnwindSafe(work)).unwrap_or_else(|payload| {
        Err(Failure {
            stage: FailureStage::ColdSidePanic,
            detail: panic_message(payload.as_ref()),
        })
    })
}

struct QueryLog {
    records: Vec<QueryLine>,
    capacity: u64,
    attempted: u64,
    observed: u64,
    failed: u64,
    skipped: u64,
}

impl QueryLog {
    fn new(capacity: u64) -> Self {
        Self {
            records: Vec::with_capacity(usize::try_from(capacity).unwrap_or(0)),
            capacity,
            attempted: 0,
            observed: 0,
            failed: 0,
            skipped: 0,
        }
    }

    /// A library error reply is retained as a failed query. Only replies that
    /// cannot be represented truthfully end the stage.
    fn query(
        &mut self,
        phase: QueryPhase,
        binding: Binding,
        sequencer: &mut impl Sequencer,
        clock: &impl ObserverClock,
    ) -> Result<(), String> {
        if self.attempted >= self.capacity {
            self.skipped += 1;
            return Ok(());
        }
        let clock_fault = |_| "cold-side observer clock read failed".to_owned();
        let before = clock.now().map_err(clock_fault)?;
        let reply = sequencer.queue_status(binding.queue);
        let after = clock.now().map_err(clock_fault)?;
        let result = match reply {
            Ok(view) => {
                let queue = AlsaQueueId::try_from(view.queue)
                    .ok()
                    .filter(|queue| *queue == binding.queue);
                let Some(queue) = queue else {
                    return Err(format!(
                        "queue status named queue {}, not the bound queue {}",
                        view.queue,
                        binding.queue.get()
                    ));
                };
                let real_time = u64::try_from(view.real_time.as_nanos())
                    .map_err(|_| "queue real time overflows u64 nanoseconds".to_owned())?;
                let events = u64::try_from(view.events)
                    .map_err(|_| "queue status reported a negative event count".to_owned())?;
                self.observed += 1;
                QueryResult::Observed {
                    queue,
                    real_time_ns: QueueNanos::new(real_time),
                    tick: QueueTick::new(u64::from(view.tick)),
                    running: view.running != 0,
                    events: Tally::new(events),
                }
            }
            Err(code) => {
                self.failed += 1;
                QueryResult::Failed {
                    alsa_result_code: code,
                }
            }
        };
        self.records.push(QueryLine {
            sequence: QuerySequence::new(self.attempted),
            phase,
            observer_before_ns: before,
            observer_after_ns: after,
            result,
        });
        self.attempted += 1;
        Ok(())
    }

    fn summary(&self) -> QuerySummary {
        QuerySummary {
            attempted: Tally::new(self.attempted),
            observed: Tally::new(self.observed),
            failed: Tally::new(self.failed),
            skipped_capacity: Tally::new(self.skipped),
        }
    }
}

/// A subscriber-list failure is an unavailable observation, not a refusal.
fn snapshot(
    sequencer: &mut impl Sequencer,
    receiver: AlsaAddress,
) -> Availability<SubscriberSnapshot> {
    match sequencer
        .subscribers(receiver)
        .and_then(|senders| SubscriberSnapshot::new(senders).map_err(|error| error.to_string()))
    {
        Ok(value) => Availability::Observed { value },
        Err(error) => Availability::unavailable(UnavailableReason::ReadFailed, &error),
    }
}

/// Facts filled in progressively, so a contained panic keeps what was known.
struct Progress {
    binding: Option<Binding>,
    binding_outcome: BindingOutcome,
    subscribers_at_bind: Availability<SubscriberSnapshot>,
}

fn not_bound<T>() -> Availability<T> {
    Availability::unavailable(
        UnavailableReason::NotApplicable,
        "no binding was established",
    )
}

fn acquire(
    config: &SessionConfig,
    progress: &mut Progress,
    sequencer: &mut impl Sequencer,
    stimulus: &mut impl Stimulus,
    clock: &impl ObserverClock,
    consumer: &mut RecorderConsumer,
    queries: &mut QueryLog,
) -> Result<StopReason, Failure> {
    let refuse = |progress: &mut Progress, failure: BindingFailure, detail: &str| {
        progress.binding_outcome = BindingOutcome::Refused {
            failure,
            detail: Text::sanitized(detail),
        };
        Failure::new(FailureStage::Binding, detail)
    };
    let ports = match sequencer.ports() {
        Ok(ports) => ports,
        Err(error) => return Err(refuse(progress, BindingFailure::EnumerationFailed, &error)),
    };
    let binding = match bind(&ports, &config.labels) {
        Ok(binding) => binding,
        Err(refusal) => return Err(refuse(progress, refusal.failure(), &refusal.to_string())),
    };
    progress.binding = Some(binding);
    progress.binding_outcome = binding.outcome();
    progress.subscribers_at_bind = snapshot(sequencer, binding.receiver);
    stimulus
        .start(binding.receiver)
        .map_err(|error| Failure::new(FailureStage::StimulusStart, &error))?;
    let started = Instant::now();
    loop {
        queries
            .query(QueryPhase::Running, binding, sequencer, clock)
            .map_err(|error| Failure::new(FailureStage::QueueQuery, &error))?;
        consumer.drain();
        if consumer.shared().invocations() >= config.target_invocations {
            return Ok(StopReason::TargetReached);
        }
        if started.elapsed() >= config.deadline {
            return Ok(StopReason::DeadlineElapsed);
        }
        thread::sleep(config.query_interval);
    }
}

/// Recheck, subscriber snapshot and the closing query, after the window has
/// closed. Each result is retained; none can relabel a lost port unchanged.
struct Settlement {
    recheck: RecheckOutcome,
    subscribers_before_close: Availability<SubscriberSnapshot>,
}

fn settle(
    config: &SessionConfig,
    binding: Binding,
    settlement: &mut Settlement,
    sequencer: &mut impl Sequencer,
    clock: &impl ObserverClock,
    queries: &mut QueryLog,
) -> Result<(), Failure> {
    settlement.recheck = match sequencer.ports() {
        Err(error) => RecheckOutcome::Failed {
            failure: BindingFailure::EnumerationFailed,
            detail: Text::sanitized(&error),
        },
        Ok(ports) => match recheck(binding, &ports, &config.labels) {
            Ok(()) => RecheckOutcome::UnchangedBeforeClose,
            Err(refusal) => RecheckOutcome::Failed {
                failure: refusal.failure(),
                detail: Text::sanitized(&refusal.to_string()),
            },
        },
    };
    settlement.subscribers_before_close = snapshot(sequencer, binding.receiver);
    queries
        .query(QueryPhase::BeforeClose, binding, sequencer, clock)
        .map_err(|error| Failure::new(FailureStage::BeforeCloseQuery, &error))
}

/// Runs one finite acquisition. After the input opens, every outcome is
/// returned as a record; a panic in the library's close is retained too.
pub(crate) fn run<C, Q, S, K>(
    config: &SessionConfig,
    connector: &mut C,
    sequencer: &mut Q,
    stimulus: &mut S,
    clock: K,
) -> Result<SessionRecord, SessionError>
where
    C: Connector,
    Q: Sequencer,
    S: Stimulus,
    K: ObserverClock + Clone,
{
    if config.query_capacity == 0 || config.query_capacity > MAX_QUERY_CAPACITY {
        return Err(SessionError::QueryCapacity);
    }
    let (producer, mut consumer) = recorder(config.recorder, config.generation, clock.clone());
    let mut queries = QueryLog::new(config.query_capacity);
    let callback = library_callback(producer);
    let connection = match catch_unwind(AssertUnwindSafe(|| connector.connect(callback))) {
        Ok(Ok(connection)) => connection,
        Ok(Err(error)) => return Err(SessionError::Open(error)),
        Err(payload) => {
            return Err(SessionError::OpenPanicked(
                panic_message(payload.as_ref()).into(),
            ));
        }
    };

    let mut progress = Progress {
        binding: None,
        // Replaced by the binding result; it remains only if binding panics.
        binding_outcome: BindingOutcome::Refused {
            failure: BindingFailure::Interrupted,
            detail: Text::sanitized("the binding attempt panicked before a result"),
        },
        subscribers_at_bind: not_bound(),
    };
    let acquired = contain(|| {
        acquire(
            config,
            &mut progress,
            sequencer,
            stimulus,
            &clock,
            &mut consumer,
            &mut queries,
        )
    });
    consumer.request_stop();
    let mut settlement = Settlement {
        recheck: RecheckOutcome::NotPerformed {
            detail: Text::sanitized("no binding was established"),
        },
        subscribers_before_close: not_bound(),
    };
    let settled = match progress.binding {
        Some(binding) => {
            settlement.recheck = RecheckOutcome::NotPerformed {
                detail: Text::sanitized("settlement did not complete"),
            };
            contain(|| {
                settle(
                    config,
                    binding,
                    &mut settlement,
                    sequencer,
                    &clock,
                    &mut queries,
                )
            })
        }
        None => Ok(()),
    };
    let close = match catch_unwind(AssertUnwindSafe(|| connector.close(connection))) {
        Ok(()) => CloseOutcome::Returned,
        Err(payload) => CloseOutcome::Panicked {
            message: panic_message(payload.as_ref()),
        },
    };
    let fixture_delivery = stimulus.finish();
    let (callbacks, counters) = consumer.finish();

    // The first failed stage is the run's outcome; later ones stay visible in
    // the retained recheck, query and termination facts.
    let acquisition = match (acquired, settled) {
        (Err(failure), _) | (Ok(_), Err(failure)) => AcquisitionOutcome::Failed {
            stage: failure.stage,
            detail: failure.detail,
        },
        (Ok(stop_reason), Ok(())) => AcquisitionOutcome::Completed { stop_reason },
    };
    let summary = queries.summary();
    Ok(SessionRecord {
        binding: progress.binding_outcome,
        subscribers_at_bind: progress.subscribers_at_bind,
        fixture_plan: stimulus.plan(),
        callbacks,
        queries: queries.records,
        end: FooterBody {
            acquisition,
            callback_side: counters,
            binding_recheck: settlement.recheck,
            subscribers_before_close: settlement.subscribers_before_close,
            queries: summary,
            termination: Termination {
                close,
                native_cleanup: IgnoredByLibrary::Value,
                native_quiescence: Unproven::Value,
            },
            fixture_delivery,
        },
    })
}

pub(crate) mod fake {
    //! Fake providers for executable controls.

    use std::{
        collections::VecDeque,
        sync::{
            Arc,
            atomic::{AtomicBool, Ordering},
            mpsc,
        },
        thread::{self, JoinHandle},
        time::Duration,
    };

    use super::{AlsaAddress, AlsaQueueId, Connector, PortView, QueueStatusView, Sequencer};

    pub(crate) type Message = (u64, Vec<u8>);

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    #[cfg_attr(
        not(test),
        allow(dead_code, reason = "failure modes are driven by the controls")
    )]
    pub(crate) enum ConnectBehaviour {
        Deliver,
        Fail,
        Panic,
    }

    const WAIT: Duration = Duration::from_secs(10);

    /// Models the handler-owned ALSA client of pinned midir: dropping it,
    /// including while the handler unwinds, removes the receiving port and its
    /// queue from the shared topology.
    struct HandlerClient {
        gone: Arc<AtomicBool>,
        dropped: mpsc::Sender<()>,
    }

    impl Drop for HandlerClient {
        fn drop(&mut self) {
            self.gone.store(true, Ordering::SeqCst);
            // The waiting observer may already have given up.
            self.dropped.send(()).ok();
        }
    }

    /// Handler side of a mid-run handler panic.
    pub(crate) struct HandlerFault {
        trigger: mpsc::Receiver<()>,
        gone: Arc<AtomicBool>,
        dropped: mpsc::Sender<()>,
    }

    /// Observer side of the same fault: the first queue query triggers the
    /// handler panic and waits until the handler's client is gone, so the
    /// loss happens after binding and before settlement, deterministically.
    pub(crate) struct TopologyLoss {
        trigger: Option<mpsc::Sender<()>>,
        gone: Arc<AtomicBool>,
        dropped: mpsc::Receiver<()>,
    }

    #[cfg_attr(
        not(test),
        allow(dead_code, reason = "driven by the controls and fixture")
    )]
    pub(crate) fn handler_panic_with_topology_loss() -> (HandlerFault, TopologyLoss) {
        let (trigger_tx, trigger_rx) = mpsc::channel();
        let (dropped_tx, dropped_rx) = mpsc::channel();
        let gone = Arc::new(AtomicBool::new(false));
        (
            HandlerFault {
                trigger: trigger_rx,
                gone: Arc::clone(&gone),
                dropped: dropped_tx,
            },
            TopologyLoss {
                trigger: Some(trigger_tx),
                gone,
                dropped: dropped_rx,
            },
        )
    }

    /// Delivers `immediate` synchronously inside `connect`, `threaded` from a
    /// handler thread, and `late_on_close` after close is requested. With
    /// `handler_panics` the handler thread panics during close with the
    /// topology intact; with `fault` it panics mid-run and its unwinding drops
    /// the receiving client. Either way the close path's join fails and panics
    /// as the library's does.
    pub(crate) struct FakeConnector {
        pub(crate) behaviour: ConnectBehaviour,
        pub(crate) immediate: Vec<Message>,
        pub(crate) threaded: Vec<Message>,
        pub(crate) late_on_close: Vec<Message>,
        pub(crate) handler_panics: bool,
        pub(crate) fault: Option<HandlerFault>,
        pub(crate) close_calls: usize,
    }

    impl FakeConnector {
        pub(crate) fn immediate(messages: Vec<Message>) -> Self {
            Self {
                behaviour: ConnectBehaviour::Deliver,
                immediate: messages,
                threaded: Vec::new(),
                late_on_close: Vec::new(),
                handler_panics: false,
                fault: None,
                close_calls: 0,
            }
        }
    }

    pub(crate) struct FakeConnection {
        close: mpsc::Sender<()>,
        handler: JoinHandle<()>,
    }

    impl Connector for FakeConnector {
        type Connection = FakeConnection;

        fn connect<F>(&mut self, mut callback: F) -> Result<FakeConnection, String>
        where
            F: FnMut(u64, &[u8], &mut ()) + Send + 'static,
        {
            match self.behaviour {
                ConnectBehaviour::Fail => return Err("fake open failure".to_owned()),
                ConnectBehaviour::Panic => panic!("fake queue allocation panic"),
                ConnectBehaviour::Deliver => {}
            }
            for (native, payload) in &self.immediate {
                callback(*native, payload, &mut ());
            }
            let threaded = std::mem::take(&mut self.threaded);
            let late = std::mem::take(&mut self.late_on_close);
            let panics = self.handler_panics;
            let fault = self.fault.take();
            let (close, closed) = mpsc::channel();
            let handler = thread::spawn(move || {
                for (native, payload) in &threaded {
                    callback(*native, payload, &mut ());
                }
                if let Some(fault) = fault {
                    let _client = HandlerClient {
                        gone: fault.gone,
                        dropped: fault.dropped,
                    };
                    fault.trigger.recv_timeout(WAIT).ok();
                    panic!("simulated handler panic: event time unavailable");
                }
                // Either a close request or a bounded wait ends the delivery phase.
                closed.recv_timeout(WAIT).ok();
                for (native, payload) in &late {
                    callback(*native, payload, &mut ());
                }
                assert!(!panics, "fake handler panic");
            });
            Ok(FakeConnection { close, handler })
        }

        fn close(&mut self, connection: FakeConnection) {
            self.close_calls += 1;
            // A send error only means the handler already returned.
            connection.close.send(()).ok();
            if connection.handler.join().is_err() {
                panic!("Error when joining fake handler thread");
            }
        }
    }

    pub(crate) struct FakeSequencer {
        pub(crate) enumerations: VecDeque<Vec<PortView>>,
        pub(crate) subscribers: Result<Vec<AlsaAddress>, String>,
        pub(crate) statuses: VecDeque<Result<QueueStatusView, i32>>,
        pub(crate) loss: Option<TopologyLoss>,
        /// Panics inside enumeration, as the safe ALSA iterators may on an
        /// allocation failure, before any binding result exists.
        pub(crate) ports_panic: bool,
    }

    impl FakeSequencer {
        fn receiver_gone(&self) -> bool {
            self.loss
                .as_ref()
                .is_some_and(|loss| loss.gone.load(Ordering::SeqCst))
        }
    }

    impl Sequencer for FakeSequencer {
        fn ports(&mut self) -> Result<Vec<PortView>, String> {
            assert!(
                !self.ports_panic,
                "simulated observer iterator allocation panic"
            );
            if self.receiver_gone() {
                // The handler-owned client and its port no longer exist.
                return Ok(Vec::new());
            }
            match self.enumerations.len() {
                0 => Err("fake enumeration exhausted".to_owned()),
                1 => self.enumerations.front().cloned().ok_or_else(String::new),
                _ => self.enumerations.pop_front().ok_or_else(String::new),
            }
        }

        fn subscribers(&mut self, _receiver: AlsaAddress) -> Result<Vec<AlsaAddress>, String> {
            if self.receiver_gone() {
                // ALSA's subscriber iterator ends silently on a missing port.
                return Ok(Vec::new());
            }
            self.subscribers.clone()
        }

        fn queue_status(&mut self, _queue: AlsaQueueId) -> Result<QueueStatusView, i32> {
            if let Some(loss) = self.loss.as_mut()
                && let Some(trigger) = loss.trigger.take()
            {
                trigger.send(()).ok();
                loss.dropped.recv_timeout(WAIT).ok();
            }
            if self.receiver_gone() {
                // The queue was freed with its owning client: EINVAL.
                return Err(-22);
            }
            match self.statuses.len() {
                0 => Err(-22),
                1 => self.statuses.front().copied().unwrap_or(Err(-22)),
                _ => self.statuses.pop_front().unwrap_or(Err(-22)),
            }
        }
    }
}
