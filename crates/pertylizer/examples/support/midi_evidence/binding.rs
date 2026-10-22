//! Endpoint selection and receiving-port/queue binding.
//!
//! Display labels and row order select an endpoint only; the selected native
//! port object is held for the connection. The probe's own receiving port is
//! discovered by unique run labels and must report real-time timestamps from
//! one queue. Native client/port/queue numbers are attributes that may be
//! reused, so a recheck must find the same labels with the same numbers.

use thiserror::Error;

use super::model::{
    AlsaAddress, AlsaClientId, AlsaPortId, AlsaQueueId, BindingDiscovery, BindingFailure,
    BindingOutcome,
};

/// One enumerated sequencer port, as reported by the safe ALSA iterators.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct PortView {
    pub(crate) client: i32,
    pub(crate) client_name: Option<String>,
    pub(crate) port: i32,
    pub(crate) port_name: Option<String>,
    pub(crate) timestamping: bool,
    pub(crate) timestamp_real: bool,
    pub(crate) timestamp_queue: i32,
}

/// The probe-created labels of its receiving client and port for one run.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ReceiverLabels {
    pub(crate) client: String,
    pub(crate) port: String,
}

/// The selected connection's clock binding, valid for one run only.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[must_use]
pub(crate) struct Binding {
    pub(crate) receiver: AlsaAddress,
    pub(crate) queue: AlsaQueueId,
}

impl Binding {
    pub(crate) fn outcome(self) -> BindingOutcome {
        BindingOutcome::Bound {
            receiver: self.receiver,
            timestamp_queue: self.queue,
            timestamping: true,
            timestamp_real: true,
            discovery: BindingDiscovery::Value,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub(crate) enum BindRefusal {
    #[error("no enumerated port carries this run's receiver labels")]
    NoReceiver,
    #[error("{0} enumerated ports carry this run's receiver labels")]
    Ambiguous(usize),
    #[error("the receiving port does not timestamp events")]
    TimestampingDisabled,
    #[error("the receiving port timestamps in ticks, not real time")]
    NotRealTime,
    #[error("native identifier outside 0..=255: {0}")]
    IdentifierRange(i32),
    #[error("binding changed during the run: {before:?} became {after:?}")]
    Changed { before: Binding, after: Binding },
}

impl BindRefusal {
    pub(crate) const fn failure(&self) -> BindingFailure {
        match self {
            Self::NoReceiver => BindingFailure::NoReceiver,
            Self::Ambiguous(_) => BindingFailure::Ambiguous,
            Self::TimestampingDisabled => BindingFailure::TimestampingDisabled,
            Self::NotRealTime => BindingFailure::NotRealTime,
            Self::IdentifierRange(_) => BindingFailure::IdentifierRange,
            Self::Changed { .. } => BindingFailure::Changed,
        }
    }
}

/// Binds this run's receiving port and timestamp queue from one enumeration.
pub(crate) fn bind(ports: &[PortView], labels: &ReceiverLabels) -> Result<Binding, BindRefusal> {
    let matches: Vec<&PortView> = ports
        .iter()
        .filter(|view| {
            view.client_name.as_deref() == Some(labels.client.as_str())
                && view.port_name.as_deref() == Some(labels.port.as_str())
        })
        .collect();
    let view = match matches.as_slice() {
        [] => return Err(BindRefusal::NoReceiver),
        [only] => *only,
        many => return Err(BindRefusal::Ambiguous(many.len())),
    };
    if !view.timestamping {
        return Err(BindRefusal::TimestampingDisabled);
    }
    if !view.timestamp_real {
        return Err(BindRefusal::NotRealTime);
    }
    let client = AlsaClientId::try_from(view.client)
        .map_err(|_| BindRefusal::IdentifierRange(view.client))?;
    let port =
        AlsaPortId::try_from(view.port).map_err(|_| BindRefusal::IdentifierRange(view.port))?;
    let queue = AlsaQueueId::try_from(view.timestamp_queue)
        .map_err(|_| BindRefusal::IdentifierRange(view.timestamp_queue))?;
    Ok(Binding {
        receiver: AlsaAddress { client, port },
        queue,
    })
}

/// Rebinds from a fresh enumeration and refuses any identity change.
pub(crate) fn recheck(
    before: Binding,
    ports: &[PortView],
    labels: &ReceiverLabels,
) -> Result<(), BindRefusal> {
    let after = bind(ports, labels)?;
    if after == before {
        Ok(())
    } else {
        Err(BindRefusal::Changed { before, after })
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub(crate) enum SelectionRefusal {
    #[error("no listed endpoint matches the selection")]
    None,
    #[error("{0} listed endpoints match the selection")]
    Ambiguous(usize),
}

/// One row of an endpoint listing: the actual native port object plus
/// display-only text.
#[derive(Debug, Clone)]
pub(crate) struct EndpointRow<P> {
    pub(crate) port: P,
    pub(crate) display: String,
    pub(crate) native_id: String,
}

/// Selects exactly one row, keeping its port object.
pub(crate) fn select_unique<P>(
    rows: Vec<EndpointRow<P>>,
    predicate: impl Fn(&EndpointRow<P>) -> bool,
) -> Result<EndpointRow<P>, SelectionRefusal> {
    let mut matching: Vec<EndpointRow<P>> = rows.into_iter().filter(|row| predicate(row)).collect();
    match matching.len() {
        0 => Err(SelectionRefusal::None),
        1 => matching.pop().ok_or(SelectionRefusal::None),
        count => Err(SelectionRefusal::Ambiguous(count)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn labels() -> ReceiverLabels {
        ReceiverLabels {
            client: "evd16r-aa".to_owned(),
            port: "evd16r-aa".to_owned(),
        }
    }

    fn receiver(client: i32, port: i32, queue: i32) -> PortView {
        PortView {
            client,
            client_name: Some("evd16r-aa".to_owned()),
            port,
            port_name: Some("evd16r-aa".to_owned()),
            timestamping: true,
            timestamp_real: true,
            timestamp_queue: queue,
        }
    }

    fn other_run(client: i32, port: i32, queue: i32) -> PortView {
        PortView {
            client_name: Some("evd16r-bb".to_owned()),
            port_name: Some("evd16r-bb".to_owned()),
            ..receiver(client, port, queue)
        }
    }

    #[test]
    fn valid_zero_port_and_queue_identifiers_bind() {
        let binding = bind(&[receiver(128, 0, 0)], &labels()).unwrap();
        assert_eq!(binding.receiver.port.get(), 0);
        assert_eq!(binding.queue.get(), 0);
    }

    #[test]
    fn same_native_numbers_from_another_run_do_not_bind() {
        assert_eq!(
            bind(&[other_run(128, 0, 0)], &labels()),
            Err(BindRefusal::NoReceiver)
        );
    }

    #[test]
    fn duplicate_labels_are_ambiguous() {
        assert_eq!(
            bind(&[receiver(128, 0, 0), receiver(129, 0, 1)], &labels()),
            Err(BindRefusal::Ambiguous(2))
        );
    }

    #[test]
    fn unreadable_names_cannot_match() {
        let mut view = receiver(128, 0, 0);
        view.port_name = None;
        assert_eq!(bind(&[view], &labels()), Err(BindRefusal::NoReceiver));
    }

    #[test]
    fn timestamp_modes_other_than_real_queue_time_refuse() {
        let mut disabled = receiver(128, 0, 0);
        disabled.timestamping = false;
        assert_eq!(
            bind(&[disabled], &labels()),
            Err(BindRefusal::TimestampingDisabled)
        );
        let mut ticks = receiver(128, 0, 0);
        ticks.timestamp_real = false;
        assert_eq!(bind(&[ticks], &labels()), Err(BindRefusal::NotRealTime));
        assert_eq!(
            bind(&[receiver(128, 0, 256)], &labels()),
            Err(BindRefusal::IdentifierRange(256))
        );
        assert_eq!(
            bind(&[receiver(-1, 0, 0)], &labels()),
            Err(BindRefusal::IdentifierRange(-1))
        );
    }

    #[test]
    fn recheck_refuses_changed_or_vanished_identity() {
        let before = bind(&[receiver(128, 0, 0)], &labels()).unwrap();
        assert_eq!(recheck(before, &[receiver(128, 0, 0)], &labels()), Ok(()));
        assert!(matches!(
            recheck(before, &[receiver(129, 0, 0)], &labels()),
            Err(BindRefusal::Changed { .. })
        ));
        assert!(matches!(
            recheck(before, &[receiver(128, 0, 1)], &labels()),
            Err(BindRefusal::Changed { .. })
        ));
        assert_eq!(
            recheck(before, &[], &labels()),
            Err(BindRefusal::NoReceiver)
        );
    }

    #[test]
    fn selection_keeps_the_port_object_and_refuses_ambiguity() {
        let row = |port: u32, display: &str| EndpointRow {
            port,
            display: display.to_owned(),
            native_id: "20:0".to_owned(),
        };
        let selected = select_unique(vec![row(7, "fixture"), row(8, "other")], |r| {
            r.display == "fixture"
        });
        assert_eq!(selected.map(|r| r.port).ok(), Some(7));
        assert_eq!(
            select_unique(vec![row(7, "same"), row(8, "same")], |r| r.display
                == "same")
            .err(),
            Some(SelectionRefusal::Ambiguous(2))
        );
        assert_eq!(
            select_unique(vec![row(7, "x")], |r| r.display == "y").err(),
            Some(SelectionRefusal::None)
        );
    }
}
