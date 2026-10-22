//! Isolated, non-shipping EVD-0016 MIDI timestamp observation support.
//!
//! It records what reaches the probe's own midir callback and independent
//! status samples of the bound ALSA queue against one attributed observer
//! clock. It does not admit native events, select a mapping estimator,
//! qualify any clock or collect physical evidence.

pub(crate) mod artifact;
pub(crate) mod binding;
#[cfg(test)]
mod controls;
pub(crate) mod model;
#[cfg(target_os = "linux")]
pub(crate) mod native;
pub(crate) mod observer;
pub(crate) mod provenance;
pub(crate) mod recorder;
pub(crate) mod session;
pub(crate) mod synthetic;

use std::time::Duration;

use artifact::Artifact;
use model::{
    AcquisitionOutcome, BindingOutcome, CloseOutcome, ConnectionGeneration, EnvironmentSection,
    Header, InputConfig, LibrarySection, Limits, Micros, ObserverDomain, Profile,
    ProvenanceSection, RecheckOutcome, RunId, SchemaNameLiteral, SchemaVersion, SourceSection,
    SourceSelection, StopReason, Tally, UnestablishedSection,
};
use session::{SessionConfig, SessionRecord};

/// Attribution gathered outside the session.
pub(crate) struct HeaderParts {
    pub(crate) profile: Profile,
    pub(crate) run_id: RunId,
    pub(crate) observer: ObserverDomain,
    pub(crate) selection: SourceSelection,
    pub(crate) input_config: InputConfig,
    pub(crate) library: LibrarySection,
    pub(crate) environment: EnvironmentSection,
    pub(crate) provenance: ProvenanceSection,
}

fn micros(duration: Duration) -> Micros {
    Micros::new(u64::try_from(duration.as_micros()).unwrap_or(u64::MAX))
}

fn limits(config: &SessionConfig) -> Limits {
    Limits {
        callback_window: Tally::new(config.recorder.window()),
        storage_capacity: Tally::new(
            u64::try_from(config.recorder.storage_capacity()).unwrap_or(u64::MAX),
        ),
        payload_prefix_bytes: Tally::new(
            u64::try_from(config.recorder.prefix_bytes()).unwrap_or(u64::MAX),
        ),
        query_capacity: Tally::new(config.query_capacity),
        query_interval_us: micros(config.query_interval),
        deadline_us: micros(config.deadline),
    }
}

/// Mirrors the analyzer's successful-acquisition rule: the finite window
/// completed, the binding held until close, close returned and any fixture
/// delivered every generated message. Callback-side retention and native
/// delivery are separate questions this does not answer.
pub(crate) fn acquisition_succeeded(artifact: &Artifact) -> bool {
    let end = &artifact.end;
    let fixture_delivered = match (
        artifact.header.fixture.observed(),
        end.fixture_delivery.observed(),
    ) {
        (None, _) => true,
        (Some(plan), Some(report)) => {
            report.send_failures.get() == 0
                && plan
                    .control_messages
                    .get()
                    .checked_add(plan.sysex_messages.get())
                    == Some(report.sent.get())
        }
        (Some(_), None) => false,
    };
    matches!(artifact.header.binding, BindingOutcome::Bound { .. })
        && end.acquisition
            == (AcquisitionOutcome::Completed {
                stop_reason: StopReason::TargetReached,
            })
        && end.binding_recheck == RecheckOutcome::UnchangedBeforeClose
        && end.termination.close == CloseOutcome::Returned
        && fixture_delivered
}

pub(crate) fn assemble(
    parts: HeaderParts,
    config: &SessionConfig,
    record: SessionRecord,
) -> Artifact {
    let generation: ConnectionGeneration = config.generation;
    Artifact {
        header: Header {
            schema: SchemaNameLiteral::Value,
            schema_version: SchemaVersion,
            profile: parts.profile,
            run_id: parts.run_id,
            connection_generation: generation,
            limits: limits(config),
            observer: parts.observer,
            source: SourceSection {
                selection: parts.selection,
                per_event_sender: model::PerEventSender::Value,
                subscribers_at_bind: record.subscribers_at_bind,
            },
            binding: record.binding,
            input_config: parts.input_config,
            library: parts.library,
            unestablished: UnestablishedSection::default(),
            environment: parts.environment,
            provenance: parts.provenance,
            fixture: record.fixture_plan,
        },
        callbacks: record.callbacks,
        queries: record.queries,
        end: record.end,
    }
}
