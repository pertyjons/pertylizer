//! The deterministic synthetic-control runs: fake connector, sequencer and
//! clock driving the real recorder, session and writer. Their renderings are
//! the committed cross-language fixtures the offline analyzer validates: one
//! nominal run, one whose handler panics mid-run and loses its port, and one
//! whose observer panics before any binding exists.

use std::{collections::VecDeque, time::Duration};

use super::{
    HeaderParts,
    artifact::Artifact,
    assemble,
    binding::{PortView, ReceiverLabels},
    model::{
        AlsaAddress, AlsaClientId, AlsaPortId, Availability, ConnectionGeneration,
        EnvironmentSection, InputConfig, LibrarySection, ObserverClockKind, Profile,
        ProvenanceSection, RunId, Sha256Digest, SourceSelection, SourceSnapshot, UnavailableReason,
    },
    observer::{DomainInputs, attribute_domain, fake::ScriptedClock},
    provenance::{self, EMBEDDED_SOURCES, reviewed_dependencies},
    recorder::RecorderConfig,
    session::{
        self, NoStimulus, QueueStatusView, SessionConfig,
        fake::{FakeConnector, FakeSequencer, handler_panic_with_topology_loss},
    },
};

pub(crate) const RUN_ID: RunId = RunId::from_bytes([
    0x00, 0x11, 0x22, 0x33, 0x44, 0x55, 0x66, 0x77, 0x88, 0x99, 0xaa, 0xbb, 0xcc, 0xdd, 0xee, 0xff,
]);

fn synthetic<T>() -> Availability<T> {
    Availability::unavailable(UnavailableReason::SyntheticControl, "fake provider")
}

pub(crate) fn labels() -> ReceiverLabels {
    ReceiverLabels {
        client: RUN_ID.label("r"),
        port: RUN_ID.label("r"),
    }
}

pub(crate) fn receiver_view(client: i32, port: i32, queue: i32) -> PortView {
    let labels = labels();
    PortView {
        client,
        client_name: Some(labels.client),
        port,
        port_name: Some(labels.port),
        timestamping: true,
        timestamp_real: true,
        timestamp_queue: queue,
    }
}

pub(crate) fn config() -> Result<SessionConfig, String> {
    Ok(SessionConfig {
        generation: ConnectionGeneration::FIRST,
        recorder: RecorderConfig::new(6, 4, 4).map_err(|error| error.to_string())?,
        labels: labels(),
        target_invocations: 7,
        deadline: Duration::from_secs(5),
        query_interval: Duration::from_millis(1),
        query_capacity: 16,
    })
}

/// Zero timestamps, a duplicate native time, a truncated SysEx, storage
/// pressure and one callback outside the finite window.
pub(crate) fn connector() -> FakeConnector {
    FakeConnector::immediate(vec![
        (0, vec![0xb0, 0x00, 0x00]),
        (0, vec![0xb0, 0x00, 0x01]),
        (250, vec![0xf0, 0x7d, 0x01, 0x02, 0x03, 0xf7]),
        (1_000, vec![0x90, 0x3c, 0x40]),
        (1_500, vec![0xb0, 0x00, 0x04]),
        (2_000, vec![0xb0, 0x00, 0x05]),
        (2_500, vec![0xb0, 0x00, 0x06]),
    ])
}

/// A zero-numbered queue that answers once and then refuses a foreign query.
pub(crate) fn sequencer() -> FakeSequencer {
    FakeSequencer {
        enumerations: VecDeque::from([vec![receiver_view(128, 0, 0)]]),
        subscribers: Ok(vec![AlsaAddress {
            client: AlsaClientId::from(129),
            port: AlsaPortId::from(0),
        }]),
        statuses: VecDeque::from([
            Ok(QueueStatusView {
                queue: 0,
                real_time: Duration::from_micros(3_000),
                tick: 0,
                running: 1,
                events: 0,
            }),
            Err(-1),
        ]),
        loss: None,
        ports_panic: false,
    }
}

pub(crate) fn clock() -> ScriptedClock {
    ScriptedClock::stepping(1_000, 10, 64)
}

fn snapshot() -> SourceSnapshot {
    SourceSnapshot {
        head: synthetic(),
        status_entries: synthetic(),
        status_sha256: synthetic(),
        source_sha256: synthetic(),
    }
}

pub(crate) fn parts() -> Result<HeaderParts, String> {
    let lock = EMBEDDED_SOURCES
        .iter()
        .find(|(path, _)| *path == "Cargo.lock")
        .map(|(_, text)| *text)
        .ok_or("embedded Cargo.lock is missing")?;
    let [midir, alsa, rustix] = reviewed_dependencies(lock).map_err(|error| error.to_string())?;
    let provenance: ProvenanceSection = provenance::assemble(
        synthetic(),
        synthetic(),
        Sha256Digest::from_bytes([0; 32]),
        snapshot(),
        snapshot(),
    );
    Ok(HeaderParts {
        profile: Profile::SyntheticControl,
        run_id: RUN_ID,
        observer: attribute_domain(DomainInputs {
            clock: ObserverClockKind::Synthetic,
            boot_id: synthetic(),
            time_namespace: synthetic(),
            timens_monotonic_offset: synthetic(),
            resolution_ns: synthetic(),
        }),
        selection: SourceSelection::SyntheticFake,
        input_config: InputConfig {
            ignore_sysex: false,
            ignore_time: false,
            ignore_active_sense: false,
        },
        library: LibrarySection::new(midir, alsa, rustix),
        environment: EnvironmentSection {
            kernel_release: synthetic(),
            libasound_runtime_version: synthetic(),
            libasound_build_version: synthetic(),
        },
        provenance,
    })
}

/// Which deterministic synthetic run to render.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Scenario {
    Nominal,
    /// The handler panics after binding, at the first queue query; its
    /// unwinding drops the receiving client, so the queue, recheck and close
    /// all fail while the callback prefix and counters must survive.
    HandlerPanic,
    /// The observer client panics while enumerating, before a binding result
    /// exists; one early clock fault and one later storage drop leave holes.
    /// The callbacks stay retained but unbound, with no queue observations.
    PreBindingPanic,
}

impl Scenario {
    pub(crate) fn parse(value: &str) -> Option<Self> {
        match value {
            "nominal" => Some(Self::Nominal),
            "handler-panic" => Some(Self::HandlerPanic),
            "pre-binding-panic" => Some(Self::PreBindingPanic),
            _ => None,
        }
    }
}

/// Fake providers for one scenario; the two sides share the fault.
pub(crate) fn providers(scenario: Scenario) -> (FakeConnector, FakeSequencer) {
    let mut connector = connector();
    let mut sequencer = sequencer();
    match scenario {
        Scenario::Nominal => {}
        Scenario::HandlerPanic => {
            let (fault, loss) = handler_panic_with_topology_loss();
            connector.fault = Some(fault);
            sequencer.loss = Some(loss);
        }
        Scenario::PreBindingPanic => sequencer.ports_panic = true,
    }
    (connector, sequencer)
}

/// The scripted observer clock for one scenario.
pub(crate) fn clock_for(scenario: Scenario) -> ScriptedClock {
    match scenario {
        Scenario::Nominal | Scenario::HandlerPanic => clock(),
        // Callback 1's entry read faults; every other reading advances.
        Scenario::PreBindingPanic => ScriptedClock::new(&[
            Some(1_000),
            Some(1_010),
            None,
            Some(1_030),
            Some(1_040),
            Some(1_050),
            Some(1_060),
            Some(1_070),
            Some(1_080),
            Some(1_090),
            Some(1_100),
            Some(1_110),
        ]),
    }
}

pub(crate) fn artifact(scenario: Scenario) -> Result<Artifact, String> {
    let config = config()?;
    let (mut connector, mut sequencer) = providers(scenario);
    let record = session::run(
        &config,
        &mut connector,
        &mut sequencer,
        &mut NoStimulus,
        clock_for(scenario),
    )
    .map_err(|error| error.to_string())?;
    Ok(assemble(parts()?, &config, record))
}
