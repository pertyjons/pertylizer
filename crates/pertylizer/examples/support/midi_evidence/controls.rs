//! End-to-end controls: fake providers drive the real recorder, session,
//! schema and writer. The committed fixtures tie this writer to the offline
//! analyzer, which validates the same bytes and their mutations.

use std::{collections::VecDeque, io, time::Duration};

use serde_json::Value;

use super::{
    acquisition_succeeded,
    artifact::{Artifact, ArtifactError, canonical_line, render, write_all_to, write_new},
    model::{
        AcquisitionOutcome, AlsaAddress, Availability, BindingFailure, BindingOutcome,
        BuildProfile, CloseOutcome, FailureStage, FixturePlan, FixtureReport, Line, PanicStrategy,
        QueryPhase, QueryResult, RecheckOutcome, StopReason, Tally,
    },
    session::{
        self, NoStimulus, QueueStatusView, SessionError, Stimulus,
        fake::{ConnectBehaviour, FakeConnector},
    },
    synthetic::{self, Scenario},
};

const FIXTURE: &str =
    include_str!("../../../../../plans/v2/evidence/phase-03/evd_0016_midi_synthetic_fixture.jsonl");
const PRE_BINDING_PANIC_FIXTURE: &str = include_str!(
    "../../../../../plans/v2/evidence/phase-03/evd_0016_midi_synthetic_pre_binding_panic_fixture.jsonl"
);
const HANDLER_PANIC_FIXTURE: &str = include_str!(
    "../../../../../plans/v2/evidence/phase-03/evd_0016_midi_synthetic_handler_panic_fixture.jsonl"
);

fn synthetic_bytes(scenario: Scenario) -> Vec<u8> {
    let mut artifact = synthetic::artifact(scenario).unwrap();
    // The committed renderings were produced by the development test profile.
    artifact.header.provenance.build_profile = BuildProfile::Debug;
    artifact.header.provenance.panic_strategy = PanicStrategy::Unwind;
    render(&artifact).unwrap()
}

#[test]
fn synthetic_renderings_match_the_committed_cross_language_fixtures() {
    for (scenario, fixture) in [
        (Scenario::Nominal, FIXTURE),
        (Scenario::HandlerPanic, HANDLER_PANIC_FIXTURE),
        (Scenario::PreBindingPanic, PRE_BINDING_PANIC_FIXTURE),
    ] {
        assert_eq!(
            String::from_utf8(synthetic_bytes(scenario)).unwrap(),
            fixture,
            "regenerate {scenario:?} with `cargo run -p pertylizer --example \
             evd_0016_midi_timestamps -- synthetic-control --output <new path outside the \
             checkout> --scenario <scenario>` and review the diff"
        );
        assert_eq!(
            synthetic_bytes(scenario),
            synthetic_bytes(scenario),
            "rendering is deterministic"
        );
    }
}

fn bound_queue(artifact: &Artifact) -> Option<u8> {
    match &artifact.header.binding {
        BindingOutcome::Bound {
            timestamp_queue, ..
        } => Some(timestamp_queue.get()),
        BindingOutcome::Refused { .. } => None,
    }
}

#[test]
fn synthetic_run_retains_zeros_truncation_pressure_and_failed_queries() {
    let artifact = synthetic::artifact(Scenario::Nominal).unwrap();
    let counters = artifact.end.callback_side;
    assert_eq!(counters.invocations, Tally::new(7));
    assert_eq!(counters.retained, Tally::new(4));
    assert_eq!(counters.dropped_storage_full, Tally::new(2));
    assert_eq!(counters.outside_window, Tally::new(1));
    assert_eq!(counters.truncated_payloads, Tally::new(1));
    assert_eq!(artifact.callbacks[0].native_us.get(), 0);
    assert_eq!(bound_queue(&artifact), Some(0));
    assert!(matches!(
        artifact.queries[0].result,
        QueryResult::Observed { running: true, .. }
    ));
    assert_eq!(artifact.queries[1].phase, QueryPhase::BeforeClose);
    assert_eq!(
        artifact.queries[1].result,
        QueryResult::Failed {
            alsa_result_code: -1
        }
    );
    assert_eq!(
        artifact.end.acquisition,
        AcquisitionOutcome::Completed {
            stop_reason: StopReason::TargetReached
        }
    );
    assert_eq!(
        artifact.end.binding_recheck,
        RecheckOutcome::UnchangedBeforeClose
    );
    // A successful acquisition whose callback-side retention is incomplete.
    assert!(acquisition_succeeded(&artifact));
}

#[test]
fn handler_panic_that_drops_the_receiving_client_keeps_prefix_and_failure_facts() {
    let artifact = synthetic::artifact(Scenario::HandlerPanic).unwrap();
    assert_eq!(artifact.callbacks.len(), 4, "retained prefix survives");
    assert_eq!(artifact.end.callback_side.invocations, Tally::new(7));
    assert_eq!(
        artifact.end.callback_side.dropped_storage_full,
        Tally::new(2)
    );
    assert_eq!(bound_queue(&artifact), Some(0), "bound before the panic");
    assert_eq!(artifact.queries.len(), 2);
    assert!(artifact.queries.iter().all(|query| query.result
        == QueryResult::Failed {
            alsa_result_code: -22
        }));
    assert_eq!(artifact.queries[1].phase, QueryPhase::BeforeClose);
    assert!(matches!(
        &artifact.end.binding_recheck,
        RecheckOutcome::Failed {
            failure: BindingFailure::NoReceiver,
            ..
        }
    ));
    assert!(matches!(
        &artifact.end.subscribers_before_close,
        Availability::Observed { value } if value.senders.is_empty()
    ));
    assert!(matches!(
        &artifact.end.termination.close,
        CloseOutcome::Panicked { message } if message.as_str().contains("joining fake handler")
    ));
    assert!(!acquisition_succeeded(&artifact));
}

#[test]
fn every_line_is_canonical_closed_and_round_trips() {
    for text in FIXTURE
        .lines()
        .chain(HANDLER_PANIC_FIXTURE.lines())
        .chain(PRE_BINDING_PANIC_FIXTURE.lines())
    {
        let line: Line = serde_json::from_str(text).unwrap();
        assert_eq!(canonical_line(&line).unwrap(), format!("{text}\n"));
    }
}

fn header_value() -> Value {
    serde_json::from_str(FIXTURE.lines().next().unwrap()).unwrap()
}

fn rejects(value: &Value) -> bool {
    serde_json::from_value::<Line>(value.clone()).is_err()
}

#[test]
fn schema_rejects_unknown_missing_invalid_and_other_version_fields() {
    let valid = header_value();
    assert!(!rejects(&valid));
    let mutate = |edit: &dyn Fn(&mut Value)| {
        let mut value = valid.clone();
        edit(&mut value);
        value
    };
    let cases: Vec<(&str, Value)> = vec![
        (
            "unknown top-level field",
            mutate(&|v| v["qualified"] = Value::Bool(true)),
        ),
        (
            "unknown nested field",
            mutate(&|v| v["limits"]["extra"] = 1.into()),
        ),
        (
            "unknown availability field",
            mutate(&|v| v["fixture"]["value"] = 1.into()),
        ),
        (
            "missing required field",
            mutate(&|v| drop(v.as_object_mut().unwrap().remove("fixture"))),
        ),
        (
            "missing unavailable detail",
            mutate(&|v| drop(v["fixture"].as_object_mut().unwrap().remove("detail"))),
        ),
        (
            "null is not unavailable",
            mutate(&|v| v["fixture"] = Value::Null),
        ),
        (
            "future version",
            mutate(&|v| v["schema_version"] = 2.into()),
        ),
        ("old version", mutate(&|v| v["schema_version"] = 0.into())),
        (
            "other schema",
            mutate(&|v| v["schema"] = "pertylizer.evd-0016.audio".into()),
        ),
        (
            "zero generation",
            mutate(&|v| v["connection_generation"] = 0.into()),
        ),
        ("short run id", mutate(&|v| v["run_id"] = "00".into())),
        (
            "uppercase run id",
            mutate(&|v| v["run_id"] = "00112233445566778899AABBCCDDEEFF".into()),
        ),
        (
            "loss claimed zero",
            mutate(&|v| v["library"]["pre_callback_loss"] = 0.into()),
        ),
        (
            "loss claimed complete",
            mutate(&|v| v["library"]["pre_callback_loss"] = "complete".into()),
        ),
        (
            "freshness claimed",
            mutate(&|v| v["unestablished"]["queue_status_freshness"] = "fresh".into()),
        ),
        (
            "queue id overflow",
            mutate(&|v| v["binding"]["timestamp_queue"] = 256.into()),
        ),
        (
            "unknown profile",
            mutate(&|v| v["profile"] = "physical-capture".into()),
        ),
        (
            "unknown reason",
            mutate(&|v| v["fixture"]["reason"] = "trust-me".into()),
        ),
    ];
    for (label, value) in cases {
        assert!(rejects(&value), "{label} was accepted");
    }
}

#[test]
fn callback_and_query_lines_reject_oversized_or_mistyped_values() {
    let callback: Value = serde_json::from_str(FIXTURE.lines().nth(1).unwrap()).unwrap();
    assert!(!rejects(&callback));
    for (label, field, replacement) in [
        (
            "prefix above bound",
            "payload_prefix",
            Value::from("00".repeat(65)),
        ),
        ("odd hex prefix", "payload_prefix", Value::from("abc")),
        ("negative native time", "native_us", Value::from(-1)),
        ("float native time", "native_us", Value::from(1.5)),
        ("boolean length", "payload_length", Value::Bool(true)),
    ] {
        let mut value = callback.clone();
        value[field] = replacement;
        assert!(rejects(&value), "{label} was accepted");
    }
    let mut renamed = callback;
    renamed["kind"] = "arrival".into();
    assert!(rejects(&renamed), "an unknown line kind was accepted");
}

#[test]
fn writer_refuses_existing_files_and_propagates_write_failures() {
    let directory = std::env::temp_dir().join(format!("evd16-midi-writer-{}", std::process::id()));
    std::fs::create_dir_all(&directory).unwrap();
    let path = directory.join("artifact.jsonl");
    std::fs::write(&path, b"previous").unwrap();
    assert!(matches!(
        write_new(&path, b"new"),
        Err(ArtifactError::Io(error)) if error.kind() == io::ErrorKind::AlreadyExists
    ));
    assert_eq!(std::fs::read(&path).unwrap(), b"previous");
    std::fs::remove_dir_all(&directory).unwrap();

    struct Failing;
    impl io::Write for Failing {
        fn write(&mut self, _: &[u8]) -> io::Result<usize> {
            Err(io::Error::other("disk full"))
        }
        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }
    struct FailingFlush;
    impl io::Write for FailingFlush {
        fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
            Ok(bytes.len())
        }
        fn flush(&mut self) -> io::Result<()> {
            Err(io::Error::other("flush failed"))
        }
    }
    assert!(write_all_to(Failing, b"x").is_err());
    assert!(write_all_to(FailingFlush, b"x").is_err());
}

#[test]
fn writer_rejects_out_of_order_records() {
    let mut artifact = synthetic::artifact(Scenario::Nominal).unwrap();
    artifact.callbacks.swap(0, 1);
    assert!(matches!(
        render(&artifact),
        Err(ArtifactError::Order { kind: "callback" })
    ));
}

fn run_with(
    connector: &mut FakeConnector,
    sequencer: &mut session::fake::FakeSequencer,
) -> session::SessionRecord {
    session::run(
        &synthetic::config().unwrap(),
        connector,
        sequencer,
        &mut NoStimulus,
        synthetic::clock(),
    )
    .unwrap()
}

fn failed_stage(record: &session::SessionRecord) -> Option<FailureStage> {
    match &record.end.acquisition {
        AcquisitionOutcome::Failed { stage, .. } => Some(*stage),
        AcquisitionOutcome::Completed { .. } => None,
    }
}

fn assert_refused_binding_record(record: &session::SessionRecord, failure: BindingFailure) {
    assert!(matches!(
        &record.binding,
        BindingOutcome::Refused { failure: found, .. } if *found == failure
    ));
    assert_eq!(failed_stage(record), Some(FailureStage::Binding));
    assert!(record.queries.is_empty(), "no queue is queried unbound");
    assert!(matches!(
        record.end.binding_recheck,
        RecheckOutcome::NotPerformed { .. }
    ));
    assert_eq!(record.callbacks.len(), 4, "the callback prefix is retained");
}

#[test]
fn ambiguous_binding_retains_a_refused_record_after_closing() {
    let mut connector = synthetic::connector();
    let mut sequencer = synthetic::sequencer();
    sequencer.enumerations = VecDeque::from([vec![
        synthetic::receiver_view(128, 0, 0),
        synthetic::receiver_view(130, 0, 1),
    ]]);
    let record = run_with(&mut connector, &mut sequencer);
    assert_refused_binding_record(&record, BindingFailure::Ambiguous);
    assert_eq!(connector.close_calls, 1);
}

#[test]
fn tick_timestamp_mode_is_refused_not_bound() {
    let mut connector = synthetic::connector();
    let mut sequencer = synthetic::sequencer();
    let mut view = synthetic::receiver_view(128, 0, 0);
    view.timestamp_real = false;
    sequencer.enumerations = VecDeque::from([vec![view]]);
    let record = run_with(&mut connector, &mut sequencer);
    assert_refused_binding_record(&record, BindingFailure::NotRealTime);
    assert_eq!(connector.close_calls, 1);
}

#[test]
fn reused_native_numbers_after_identity_change_are_retained_as_changed() {
    let mut connector = synthetic::connector();
    let mut sequencer = synthetic::sequencer();
    sequencer.enumerations = VecDeque::from([
        vec![synthetic::receiver_view(128, 0, 0)],
        vec![synthetic::receiver_view(128, 1, 0)],
    ]);
    let record = run_with(&mut connector, &mut sequencer);
    assert!(matches!(
        &record.end.binding_recheck,
        RecheckOutcome::Failed {
            failure: BindingFailure::Changed,
            ..
        }
    ));
    assert_eq!(record.callbacks.len(), 4);
    assert_eq!(connector.close_calls, 1);
    // Close returned and the loop completed: the changed binding alone blocks success.
    assert_eq!(record.end.termination.close, CloseOutcome::Returned);
    let artifact = super::assemble(
        synthetic::parts().unwrap(),
        &synthetic::config().unwrap(),
        record,
    );
    assert!(!acquisition_succeeded(&artifact));
}

#[test]
fn fixture_delivery_failures_alone_block_successful_acquisition() {
    let mut artifact = synthetic::artifact(Scenario::Nominal).unwrap();
    assert!(acquisition_succeeded(&artifact));
    artifact.header.fixture = Availability::Observed {
        value: FixturePlan {
            control_messages: Tally::new(2),
            sysex_messages: Tally::new(1),
            sysex_length: Tally::new(6),
            spacing_us: super::model::Micros::new(500),
            content_rule: super::model::FixtureContentRule::Value,
            delivery: super::model::FixtureDelivery::Value,
        },
    };
    let report = |sent, failures, code: Option<i32>| FixtureReport {
        sent: Tally::new(sent),
        send_failures: Tally::new(failures),
        first_failure_code: match code {
            Some(value) => Availability::Observed { value },
            None => Availability::unavailable(
                super::model::UnavailableReason::NotApplicable,
                "no send failure observed",
            ),
        },
    };
    artifact.end.fixture_delivery = Availability::Observed {
        value: report(3, 0, None),
    };
    assert!(acquisition_succeeded(&artifact));
    artifact.end.fixture_delivery = Availability::Observed {
        value: report(2, 1, Some(-11)),
    };
    assert!(!acquisition_succeeded(&artifact), "a send failure");
    artifact.end.fixture_delivery = Availability::unavailable(
        super::model::UnavailableReason::ReadFailed,
        "fixture sender panicked",
    );
    assert!(!acquisition_succeeded(&artifact), "an unavailable report");
}

#[test]
fn a_status_reply_for_another_queue_fails_the_stage_without_a_query_record() {
    let mut connector = synthetic::connector();
    let mut sequencer = synthetic::sequencer();
    sequencer.statuses = VecDeque::from([Ok(QueueStatusView {
        queue: 1,
        real_time: Duration::ZERO,
        tick: 0,
        running: 1,
        events: 0,
    })]);
    let record = run_with(&mut connector, &mut sequencer);
    assert!(matches!(
        &record.end.acquisition,
        AcquisitionOutcome::Failed { stage: FailureStage::QueueQuery, detail }
            if detail.as_str().contains("queue 1, not the bound queue 0")
    ));
    assert!(
        record.queries.is_empty(),
        "a foreign queue is never retained"
    );
    assert_eq!(record.callbacks.len(), 4);
    assert_eq!(connector.close_calls, 1);
}

#[test]
fn foreign_status_failures_are_retained_not_zeroed() {
    let mut connector = synthetic::connector();
    let mut sequencer = synthetic::sequencer();
    sequencer.statuses = VecDeque::from([Err(-1)]);
    let record = run_with(&mut connector, &mut sequencer);
    assert!(record.queries.iter().all(|query| query.result
        == QueryResult::Failed {
            alsa_result_code: -1
        }));
    assert_eq!(record.end.queries.observed, Tally::new(0));
    assert_eq!(record.end.queries.failed, Tally::new(2));
}

#[test]
fn open_failure_or_open_panic_produces_no_record() {
    for behaviour in [ConnectBehaviour::Fail, ConnectBehaviour::Panic] {
        let mut connector = synthetic::connector();
        connector.behaviour = behaviour;
        let result = session::run(
            &synthetic::config().unwrap(),
            &mut connector,
            &mut synthetic::sequencer(),
            &mut NoStimulus,
            synthetic::clock(),
        );
        assert!(
            matches!(
                result,
                Err(SessionError::Open(_) | SessionError::OpenPanicked(_))
            ),
            "{behaviour:?}"
        );
        assert_eq!(connector.close_calls, 0);
    }
}

#[test]
fn close_time_handler_panic_with_intact_topology_retains_the_close_panic() {
    let mut connector = synthetic::connector();
    connector.handler_panics = true;
    let record = run_with(&mut connector, &mut synthetic::sequencer());
    assert_eq!(record.callbacks.len(), 4);
    assert_eq!(record.end.callback_side.invocations, Tally::new(7));
    assert_eq!(
        record.end.binding_recheck,
        RecheckOutcome::UnchangedBeforeClose
    );
    assert!(matches!(
        &record.end.termination.close,
        CloseOutcome::Panicked { message } if message.as_str().contains("joining fake handler")
    ));
}

#[test]
fn mid_run_handler_panic_loses_the_port_before_settlement() {
    let (mut connector, mut sequencer) = synthetic::providers(Scenario::HandlerPanic);
    connector.threaded = vec![(3_000, vec![0xb0, 0x00, 0x07])];
    let record = run_with(&mut connector, &mut sequencer);
    assert_eq!(record.end.callback_side.invocations, Tally::new(8));
    assert_eq!(record.callbacks.len(), 4);
    assert!(matches!(
        &record.end.binding_recheck,
        RecheckOutcome::Failed {
            failure: BindingFailure::NoReceiver,
            ..
        }
    ));
    assert!(
        record
            .queries
            .iter()
            .all(|query| matches!(query.result, QueryResult::Failed { .. }))
    );
    assert!(matches!(
        record.end.termination.close,
        CloseOutcome::Panicked { .. }
    ));
    assert_eq!(connector.close_calls, 1);
}

#[test]
fn late_callbacks_during_close_are_counted_after_stop() {
    let mut connector = synthetic::connector();
    connector.late_on_close = vec![(9_000, vec![0xb0, 0, 9]), (9_001, vec![0xb0, 0, 10])];
    let record = run_with(&mut connector, &mut synthetic::sequencer());
    assert_eq!(record.end.callback_side.after_stop, Tally::new(2));
    assert_eq!(record.end.callback_side.invocations, Tally::new(9));
    assert_eq!(record.callbacks.len(), 4);
}

#[test]
fn a_silent_source_ends_at_the_deadline_with_zero_invocations() {
    let mut config = synthetic::config().unwrap();
    config.deadline = Duration::from_millis(20);
    let mut connector = FakeConnector::immediate(Vec::new());
    let record = session::run(
        &config,
        &mut connector,
        &mut synthetic::sequencer(),
        &mut NoStimulus,
        synthetic::clock(),
    )
    .unwrap();
    assert_eq!(
        record.end.acquisition,
        AcquisitionOutcome::Completed {
            stop_reason: StopReason::DeadlineElapsed
        }
    );
    assert_eq!(record.end.callback_side.invocations, Tally::new(0));
    assert!(record.callbacks.is_empty());
}

#[test]
fn threaded_delivery_reaches_the_target_through_cold_side_draining() {
    let mut config = synthetic::config().unwrap();
    config.recorder = super::recorder::RecorderConfig::new(64, 64, 4).unwrap();
    config.target_invocations = 64;
    let mut connector = FakeConnector::immediate(Vec::new());
    connector.threaded = (0..64_u8)
        .map(|index| (u64::from(index), vec![0xb0, 0, index]))
        .collect();
    let record = session::run(
        &config,
        &mut connector,
        &mut synthetic::sequencer(),
        &mut NoStimulus,
        super::observer::fake::ScriptedClock::stepping(1_000, 10, 4_096),
    )
    .unwrap();
    assert_eq!(
        record.end.acquisition,
        AcquisitionOutcome::Completed {
            stop_reason: StopReason::TargetReached
        }
    );
    assert_eq!(record.callbacks.len(), 64);
    assert!(
        record
            .callbacks
            .windows(2)
            .all(|pair| pair[0].sequence < pair[1].sequence)
    );
}

#[test]
fn a_pre_binding_observer_panic_keeps_unbound_callbacks_and_its_holes() {
    let (mut connector, mut sequencer) = synthetic::providers(Scenario::PreBindingPanic);
    let record = session::run(
        &synthetic::config().unwrap(),
        &mut connector,
        &mut sequencer,
        &mut NoStimulus,
        synthetic::clock_for(Scenario::PreBindingPanic),
    )
    .unwrap();
    assert_eq!(
        connector.close_calls, 1,
        "closed explicitly after the panic"
    );
    let artifact = super::assemble(
        synthetic::parts().unwrap(),
        &synthetic::config().unwrap(),
        record,
    );
    assert!(matches!(
        &artifact.end.acquisition,
        AcquisitionOutcome::Failed { stage: FailureStage::ColdSidePanic, detail }
            if detail.as_str().contains("iterator")
    ));
    assert!(matches!(
        artifact.header.binding,
        BindingOutcome::Refused {
            failure: BindingFailure::Interrupted,
            ..
        }
    ));
    assert!(artifact.queries.is_empty(), "no queue observation unbound");
    assert!(matches!(
        artifact.end.binding_recheck,
        RecheckOutcome::NotPerformed { .. }
    ));
    let sequences: Vec<u64> = artifact
        .callbacks
        .iter()
        .map(|r| r.sequence.get())
        .collect();
    assert_eq!(sequences, [0, 2, 3, 4], "early fault hole at 1, drop at 5");
    let counters = artifact.end.callback_side;
    assert_eq!(counters.record_faults, Tally::new(1));
    assert_eq!(counters.dropped_storage_full, Tally::new(1));
    assert_eq!(counters.outside_window, Tally::new(1));
    assert_eq!(artifact.end.termination.close, CloseOutcome::Returned);
    assert!(!acquisition_succeeded(&artifact));
}

#[test]
fn a_failed_stimulus_start_is_a_failed_stage_with_a_settled_binding() {
    struct FailingStimulus;
    impl Stimulus for FailingStimulus {
        fn plan(&self) -> Availability<FixturePlan> {
            NoStimulus.plan()
        }
        fn start(&mut self, _receiver: AlsaAddress) -> Result<(), String> {
            Err("fixture sender thread could not start".to_owned())
        }
        fn finish(&mut self) -> Availability<FixtureReport> {
            NoStimulus.finish()
        }
    }
    let mut connector = synthetic::connector();
    let record = session::run(
        &synthetic::config().unwrap(),
        &mut connector,
        &mut synthetic::sequencer(),
        &mut FailingStimulus,
        synthetic::clock(),
    )
    .unwrap();
    assert_eq!(failed_stage(&record), Some(FailureStage::StimulusStart));
    assert_eq!(
        record.end.binding_recheck,
        RecheckOutcome::UnchangedBeforeClose
    );
    assert_eq!(record.queries.len(), 1, "only the closing query ran");
    assert_eq!(record.queries[0].phase, QueryPhase::BeforeClose);
}
