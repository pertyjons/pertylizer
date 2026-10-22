//! Linux midir/ALSA providers. Safe APIs only.
//!
//! The input path is midir's: it allocates a locked queue, creates the
//! receiving port with real-time timestamps from that queue, subscribes the
//! selected source and starts the queue. The observer is a separate ALSA client
//! that discovers that port by this run's labels and queries the queue status.
//! The fixture is a third, probe-owned client whose events are addressed
//! directly to the receiving port, never broadcast to its subscribers.

use std::{
    ffi::CString,
    thread::{self, JoinHandle},
    time::Duration,
};

use alsa::seq::{
    Addr, ClientIter, EvCtrl, Event, EventType, PortCap, PortIter, PortSubscribeIter, PortType,
    QuerySubsType, Seq,
};
use midir::{Ignore, MidiInput, MidiInputConnection, MidiInputPort};

use super::{
    binding::{EndpointRow, PortView, SelectionRefusal, select_unique},
    model::{
        AlsaAddress, AlsaClientId, AlsaPortId, AlsaQueueId, Availability, FixtureContentRule,
        FixtureDelivery, FixturePlan, FixtureReport, InputConfig, Micros, Tally, Text,
        UnavailableReason,
    },
    session::{Connector, QueueStatusView, Sequencer, Stimulus},
};

pub(crate) const IGNORE: Ignore = Ignore::None;

pub(crate) fn input_config() -> InputConfig {
    InputConfig {
        ignore_sysex: IGNORE.contains(Ignore::Sysex),
        ignore_time: IGNORE.contains(Ignore::Time),
        ignore_active_sense: IGNORE.contains(Ignore::ActiveSense),
    }
}

fn c_label(label: &str) -> Result<CString, String> {
    CString::new(label).map_err(|_| format!("label {label:?} contains a NUL byte"))
}

/// Lists input endpoints from the safe midir port objects.
pub(crate) fn input_rows(
    client_label: &str,
) -> Result<(MidiInput, Vec<EndpointRow<MidiInputPort>>), String> {
    let input = MidiInput::new(client_label)
        .map_err(|error| format!("midir input unavailable: {error}"))?;
    let rows = input
        .ports()
        .into_iter()
        .map(|port| EndpointRow {
            display: input
                .port_name(&port)
                .unwrap_or_else(|error| format!("<name unavailable: {error}>")),
            native_id: port.id(),
            port,
        })
        .collect();
    Ok((input, rows))
}

/// midir input bound to one selected port object.
pub(crate) struct MidirConnector {
    input: Option<MidiInput>,
    port: MidiInputPort,
    port_label: String,
}

impl MidirConnector {
    pub(crate) fn new(mut input: MidiInput, port: MidiInputPort, port_label: String) -> Self {
        input.ignore(IGNORE);
        Self {
            input: Some(input),
            port,
            port_label,
        }
    }
}

impl Connector for MidirConnector {
    type Connection = MidiInputConnection<()>;

    fn connect<F>(&mut self, callback: F) -> Result<Self::Connection, String>
    where
        F: FnMut(u64, &[u8], &mut ()) + Send + 'static,
    {
        let input = self.input.take().ok_or("midir input already consumed")?;
        input
            .connect(&self.port, &self.port_label, callback, ())
            .map_err(|error| format!("midir connect failed: {error}"))
    }

    fn close(&mut self, connection: Self::Connection) {
        // The returned input and empty userdata carry no observation.
        drop(connection.close());
    }
}

/// The cold-side observer client.
pub(crate) struct AlsaSequencer {
    seq: Seq,
}

impl AlsaSequencer {
    pub(crate) fn open(label: &str) -> Result<Self, String> {
        let seq =
            Seq::open(None, None, false).map_err(|error| format!("observer client: {error}"))?;
        seq.set_client_name(&c_label(label)?)
            .map_err(|error| format!("observer client name: {error}"))?;
        Ok(Self { seq })
    }
}

impl Sequencer for AlsaSequencer {
    fn ports(&mut self) -> Result<Vec<PortView>, String> {
        let mut views = Vec::new();
        for client in ClientIter::new(&self.seq) {
            let client_name = client.get_name().ok().map(str::to_owned);
            for port in PortIter::new(&self.seq, client.get_client()) {
                views.push(PortView {
                    client: port.get_client(),
                    client_name: client_name.clone(),
                    port: port.get_port(),
                    port_name: port.get_name().ok().map(str::to_owned),
                    timestamping: port.get_timestamping(),
                    timestamp_real: port.get_timestamp_real(),
                    timestamp_queue: port.get_timestamp_queue(),
                });
            }
        }
        Ok(views)
    }

    fn subscribers(&mut self, receiver: AlsaAddress) -> Result<Vec<AlsaAddress>, String> {
        let root = Addr {
            client: i32::from(receiver.client.get()),
            port: i32::from(receiver.port.get()),
        };
        PortSubscribeIter::new(&self.seq, root, QuerySubsType::WRITE)
            .map(|subscription| {
                let sender = subscription.get_sender();
                Ok(AlsaAddress {
                    client: AlsaClientId::try_from(sender.client)
                        .map_err(|error| error.to_string())?,
                    port: AlsaPortId::try_from(sender.port).map_err(|error| error.to_string())?,
                })
            })
            .collect()
    }

    fn queue_status(&mut self, queue: AlsaQueueId) -> Result<QueueStatusView, i32> {
        let status = self
            .seq
            .get_queue_status(i32::from(queue.get()))
            .map_err(|error| error.errno())?;
        Ok(QueueStatusView {
            queue: status.get_queue(),
            real_time: status.get_real_time(),
            tick: status.get_tick_time(),
            running: status.get_status(),
            events: status.get_events(),
        })
    }
}

/// Fixed fixture parameters; content encodes the generation index.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct FixtureSpec {
    pub(crate) control_messages: u16,
    pub(crate) sysex_length: u16,
    pub(crate) spacing: Duration,
}

impl FixtureSpec {
    pub(crate) const MAX_CONTROLS: u16 = 16_384;

    pub(crate) fn expected_callbacks(self) -> u64 {
        u64::from(self.control_messages) + 1
    }

    /// `[0xB0, index >> 7, index & 0x7F]` for each control index.
    pub(crate) fn control_bytes(index: u16) -> [u8; 3] {
        [0xb0, ((index >> 7) & 0x7f) as u8, (index & 0x7f) as u8]
    }

    /// `F0 7D <i mod 128 for i in 0..len-3> F7` (non-commercial manufacturer ID).
    pub(crate) fn sysex_bytes(self) -> Vec<u8> {
        let body = usize::from(self.sysex_length).saturating_sub(3);
        let mut bytes = Vec::with_capacity(usize::from(self.sysex_length));
        bytes.extend_from_slice(&[0xf0, 0x7d]);
        bytes.extend((0..body).map(|index| (index % 128) as u8));
        bytes.push(0xf7);
        bytes
    }
}

/// A probe-owned sender client with one readable port.
pub(crate) struct FixtureStimulus {
    seq: Option<Seq>,
    port: i32,
    address: AlsaAddress,
    spec: FixtureSpec,
    sender: Option<JoinHandle<(FixtureReport, Seq)>>,
    retired: Option<Seq>,
}

impl FixtureStimulus {
    pub(crate) fn open(label: &str, spec: FixtureSpec) -> Result<Self, String> {
        if spec.control_messages == 0
            || spec.control_messages > FixtureSpec::MAX_CONTROLS
            || spec.sysex_length < 4
        {
            return Err(
                "fixture needs 1..=16384 controls and a SysEx of at least 4 bytes".to_owned(),
            );
        }
        let seq =
            Seq::open(None, None, false).map_err(|error| format!("fixture client: {error}"))?;
        let name = c_label(label)?;
        seq.set_client_name(&name)
            .map_err(|error| format!("fixture client name: {error}"))?;
        let port = seq
            .create_simple_port(
                &name,
                PortCap::READ | PortCap::SUBS_READ,
                PortType::MIDI_GENERIC | PortType::APPLICATION,
            )
            .map_err(|error| format!("fixture port: {error}"))?;
        let client = seq
            .client_id()
            .map_err(|error| format!("fixture client id: {error}"))?;
        let address = AlsaAddress {
            client: AlsaClientId::try_from(client).map_err(|error| error.to_string())?,
            port: AlsaPortId::try_from(port).map_err(|error| error.to_string())?,
        };
        Ok(Self {
            seq: Some(seq),
            port,
            address,
            spec,
            sender: None,
            retired: None,
        })
    }

    pub(crate) fn address(&self) -> AlsaAddress {
        self.address
    }
}

fn record_send(result: Result<u32, alsa::Error>, report: &mut FixtureReport) {
    match result {
        Ok(_) => report.sent = Tally::new(report.sent.get() + 1),
        Err(error) => {
            report.send_failures = Tally::new(report.send_failures.get() + 1);
            if report.first_failure_code.observed().is_none() {
                report.first_failure_code = Availability::Observed {
                    value: error.errno(),
                };
            }
        }
    }
}

impl Stimulus for FixtureStimulus {
    fn plan(&self) -> Availability<FixturePlan> {
        Availability::Observed {
            value: FixturePlan {
                control_messages: Tally::new(u64::from(self.spec.control_messages)),
                sysex_messages: Tally::new(1),
                sysex_length: Tally::new(u64::from(self.spec.sysex_length)),
                spacing_us: Micros::new(
                    u64::try_from(self.spec.spacing.as_micros()).unwrap_or(u64::MAX),
                ),
                content_rule: FixtureContentRule::Value,
                delivery: FixtureDelivery::Value,
            },
        }
    }

    fn start(&mut self, receiver: AlsaAddress) -> Result<(), String> {
        let seq = self.seq.take().ok_or("fixture already started")?;
        let port = self.port;
        let spec = self.spec;
        let destination = Addr {
            client: i32::from(receiver.client.get()),
            port: i32::from(receiver.port.get()),
        };
        let sender = thread::Builder::new()
            .name("evd16 fixture sender".to_owned())
            .spawn(move || {
                let mut report = FixtureReport {
                    sent: Tally::new(0),
                    send_failures: Tally::new(0),
                    first_failure_code: Availability::unavailable(
                        UnavailableReason::NotApplicable,
                        "no send failure observed",
                    ),
                };
                for index in 0..spec.control_messages {
                    let [_, param, value] = FixtureSpec::control_bytes(index);
                    let mut event = Event::new(
                        EventType::Controller,
                        &EvCtrl {
                            channel: 0,
                            param: u32::from(param),
                            value: i32::from(value),
                        },
                    );
                    event.set_source(port);
                    event.set_dest(destination);
                    event.set_direct();
                    record_send(seq.event_output_direct(&mut event), &mut report);
                    thread::sleep(spec.spacing);
                }
                let sysex = spec.sysex_bytes();
                let mut event = Event::new_ext(EventType::Sysex, sysex.as_slice());
                event.set_source(port);
                event.set_dest(destination);
                event.set_direct();
                record_send(seq.event_output_direct(&mut event), &mut report);
                (report, seq)
            })
            .map_err(|error| format!("fixture sender thread: {error}"))?;
        self.sender = Some(sender);
        Ok(())
    }

    fn finish(&mut self) -> Availability<FixtureReport> {
        let Some(sender) = self.sender.take() else {
            return Availability::unavailable(
                UnavailableReason::NotApplicable,
                "fixture never started",
            );
        };
        match sender.join() {
            Ok((report, seq)) => {
                // Keep the fixture client alive until the run is dropped.
                self.retired = Some(seq);
                Availability::Observed { value: report }
            }
            Err(_) => {
                Availability::unavailable(UnavailableReason::ReadFailed, "fixture sender panicked")
            }
        }
    }
}

/// Selects the fixture's port from midir's listing: unique display label and
/// the fixture's current native address. The port object itself is kept.
pub(crate) fn select_fixture(
    rows: Vec<EndpointRow<MidiInputPort>>,
    fixture_label: &str,
    fixture: AlsaAddress,
) -> Result<MidiInputPort, SelectionRefusal> {
    let display_prefix = format!("{fixture_label}:{fixture_label} ");
    let native = format!("{}:{}", fixture.client.get(), fixture.port.get());
    select_unique(rows, |row| {
        row.display.starts_with(&display_prefix) && row.native_id == native
    })
    .map(|row| row.port)
}

pub(crate) fn kernel_release() -> Availability<Text> {
    match std::fs::read_to_string("/proc/sys/kernel/osrelease") {
        Ok(text) => match Text::new(text.trim()) {
            Ok(value) => Availability::Observed { value },
            Err(_) => Availability::unavailable(
                UnavailableReason::ReadFailed,
                "kernel release is not printable",
            ),
        },
        Err(error) => Availability::unavailable(UnavailableReason::ReadFailed, &error.to_string()),
    }
}
