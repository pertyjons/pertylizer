//! The named observer clock shared by callback and queue-query observations.
//!
//! On Linux this is a safe `CLOCK_MONOTONIC` read attributed to a boot and a
//! time namespace, so an independently supplied reference can name the same
//! domain. Resolution is recorded but is not freshness. Without complete
//! attribution the domain stays unavailable and no join is permitted.

use super::model::{
    Availability, ObserverClockKind, ObserverDomain, ObserverNanos, Tally, Text, UnavailableReason,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct ClockFault;

/// One observer domain. Reads must not allocate, lock, log or perform I/O
/// beyond the clock read itself.
pub(crate) trait ObserverClock: Send + Sync + 'static {
    fn now(&self) -> Result<ObserverNanos, ClockFault>;
}

/// Converts a `timespec` without wrapping; negative or overflowing readings fault.
pub(crate) fn timespec_nanos(seconds: i64, nanoseconds: i64) -> Result<ObserverNanos, ClockFault> {
    let seconds = u64::try_from(seconds).map_err(|_| ClockFault)?;
    let nanoseconds = u64::try_from(nanoseconds).map_err(|_| ClockFault)?;
    if nanoseconds >= 1_000_000_000 {
        return Err(ClockFault);
    }
    seconds
        .checked_mul(1_000_000_000)
        .and_then(|total| total.checked_add(nanoseconds))
        .map(ObserverNanos::new)
        .ok_or(ClockFault)
}

#[cfg(target_os = "linux")]
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct MonotonicClock;

#[cfg(target_os = "linux")]
impl ObserverClock for MonotonicClock {
    fn now(&self) -> Result<ObserverNanos, ClockFault> {
        let reading = rustix::time::clock_gettime(rustix::time::ClockId::Monotonic);
        timespec_nanos(reading.tv_sec, reading.tv_nsec)
    }
}

/// Raw attribution inputs, gathered on the cold side before acquisition.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct DomainInputs {
    pub(crate) clock: ObserverClockKind,
    pub(crate) boot_id: Availability<Text>,
    pub(crate) time_namespace: Availability<Text>,
    pub(crate) timens_monotonic_offset: Availability<Text>,
    pub(crate) resolution_ns: Availability<Tally>,
}

/// Derives the domain name only from complete attribution.
pub(crate) fn attribute_domain(inputs: DomainInputs) -> ObserverDomain {
    let domain = match (
        inputs.clock,
        inputs.boot_id.observed(),
        inputs.time_namespace.observed(),
        inputs.timens_monotonic_offset.observed(),
    ) {
        (ObserverClockKind::LinuxClockMonotonic, Some(boot), Some(namespace), Some(offset)) => {
            match Text::new(format!(
                "linux-monotonic/boot={}/timens={}/offset={}",
                boot.as_str(),
                namespace.as_str(),
                offset.as_str()
            )) {
                Ok(name) => Availability::Observed { value: name },
                Err(_) => Availability::unavailable(
                    UnavailableReason::Unattributed,
                    "attribution inputs do not form a bounded domain name",
                ),
            }
        }
        (ObserverClockKind::Synthetic, ..) => Availability::unavailable(
            UnavailableReason::SyntheticControl,
            "synthetic observer clock has no physical domain",
        ),
        _ => Availability::unavailable(
            UnavailableReason::Unattributed,
            "boot, time namespace or namespace offset unavailable",
        ),
    };
    ObserverDomain {
        clock: inputs.clock,
        boot_id: inputs.boot_id,
        time_namespace: inputs.time_namespace,
        timens_monotonic_offset: inputs.timens_monotonic_offset,
        resolution_ns: inputs.resolution_ns,
        domain,
    }
}

/// Parses `/proc/self/timens_offsets` to the monotonic line's `<s> <ns>` text.
pub(crate) fn monotonic_offset(contents: &str) -> Option<Text> {
    let mut found = None;
    for line in contents.lines() {
        let mut fields = line.split_whitespace();
        if fields.next() != Some("monotonic") {
            continue;
        }
        let (Some(seconds), Some(nanoseconds), None) =
            (fields.next(), fields.next(), fields.next())
        else {
            return None;
        };
        if seconds.parse::<i64>().is_err() || nanoseconds.parse::<u32>().is_err() || found.is_some()
        {
            return None;
        }
        found = Text::new(format!("{seconds} {nanoseconds}")).ok();
    }
    found
}

#[cfg(target_os = "linux")]
pub(crate) fn linux_domain_inputs() -> DomainInputs {
    fn read_text(path: &str, transform: impl FnOnce(&str) -> Option<Text>) -> Availability<Text> {
        match std::fs::read_to_string(path) {
            Ok(contents) => match transform(&contents) {
                Some(text) => Availability::Observed { value: text },
                None => Availability::unavailable(
                    UnavailableReason::ReadFailed,
                    &format!("{path} has an unexpected form"),
                ),
            },
            Err(error) => Availability::unavailable(
                UnavailableReason::ReadFailed,
                &format!("{path}: {error}"),
            ),
        }
    }
    let boot_id = read_text("/proc/sys/kernel/random/boot_id", |text| {
        let trimmed = text.trim();
        let uuid_like = trimmed.len() == 36
            && trimmed
                .bytes()
                .all(|byte| byte.is_ascii_hexdigit() || byte == b'-');
        uuid_like.then(|| Text::new(trimmed).ok()).flatten()
    });
    let time_namespace = match std::fs::read_link("/proc/self/ns/time") {
        Ok(target) => match target.to_str().and_then(|text| Text::new(text).ok()) {
            Some(text) if text.as_str().starts_with("time:[") => {
                Availability::Observed { value: text }
            }
            _ => Availability::unavailable(
                UnavailableReason::ReadFailed,
                "/proc/self/ns/time has an unexpected form",
            ),
        },
        Err(error) => Availability::unavailable(
            UnavailableReason::ReadFailed,
            &format!("/proc/self/ns/time: {error}"),
        ),
    };
    let timens_monotonic_offset = read_text("/proc/self/timens_offsets", monotonic_offset);
    let resolution = rustix::time::clock_getres(rustix::time::ClockId::Monotonic);
    let resolution_ns = match timespec_nanos(resolution.tv_sec, resolution.tv_nsec) {
        Ok(value) => Availability::Observed {
            value: Tally::new(value.get()),
        },
        Err(ClockFault) => Availability::unavailable(
            UnavailableReason::ReadFailed,
            "clock_getres returned an unrepresentable resolution",
        ),
    };
    DomainInputs {
        clock: ObserverClockKind::LinuxClockMonotonic,
        boot_id,
        time_namespace,
        timens_monotonic_offset,
        resolution_ns,
    }
}

pub(crate) mod fake {
    use std::sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    };

    use super::{ClockFault, ObserverClock, ObserverNanos};

    /// A scripted observer clock; `None` scripts a fault. Reads are lock- and
    /// allocation-free; after the script ends, the last value repeats.
    #[derive(Debug, Clone)]
    pub(crate) struct ScriptedClock {
        values: Arc<[Option<u64>]>,
        index: Arc<AtomicUsize>,
    }

    impl ScriptedClock {
        pub(crate) fn new(values: &[Option<u64>]) -> Self {
            Self {
                values: values.into(),
                index: Arc::new(AtomicUsize::new(0)),
            }
        }

        /// A clock that advances by `step` on each read, starting at `start`.
        pub(crate) fn stepping(start: u64, step: u64, reads: usize) -> Self {
            let values: Vec<Option<u64>> = (0..reads)
                .map(|read| {
                    u64::try_from(read)
                        .ok()
                        .map(|read| start.saturating_add(step.saturating_mul(read)))
                })
                .collect();
            Self::new(&values)
        }
    }

    impl ObserverClock for ScriptedClock {
        fn now(&self) -> Result<ObserverNanos, ClockFault> {
            let read = self.index.fetch_add(1, Ordering::Relaxed);
            let last = self.values.len().saturating_sub(1);
            match self.values.get(read.min(last)).copied().flatten() {
                Some(value) => Ok(ObserverNanos::new(value)),
                None => Err(ClockFault),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn timespec_conversion_keeps_zero_and_rejects_negative_or_overflow() {
        assert_eq!(timespec_nanos(0, 0), Ok(ObserverNanos::new(0)));
        assert_eq!(timespec_nanos(2, 5), Ok(ObserverNanos::new(2_000_000_005)));
        assert_eq!(timespec_nanos(-1, 0), Err(ClockFault));
        assert_eq!(timespec_nanos(0, 1_000_000_000), Err(ClockFault));
        assert_eq!(timespec_nanos(i64::MAX, 0), Err(ClockFault));
    }

    #[test]
    fn domain_requires_complete_attribution() {
        let text = |value: &str| Availability::Observed {
            value: Text::new(value).unwrap(),
        };
        let complete = DomainInputs {
            clock: ObserverClockKind::LinuxClockMonotonic,
            boot_id: text("00000000-0000-0000-0000-000000000000"),
            time_namespace: text("time:[4026531834]"),
            timens_monotonic_offset: text("0 0"),
            resolution_ns: Availability::Observed {
                value: Tally::new(1),
            },
        };
        let domain = attribute_domain(complete.clone());
        assert_eq!(
            domain.domain.observed().map(Text::as_str),
            Some(
                "linux-monotonic/boot=00000000-0000-0000-0000-000000000000/timens=time:[4026531834]/offset=0 0"
            )
        );
        let mut missing_namespace = complete.clone();
        missing_namespace.time_namespace =
            Availability::unavailable(UnavailableReason::ReadFailed, "denied");
        assert!(
            attribute_domain(missing_namespace)
                .domain
                .observed()
                .is_none()
        );
        let mut synthetic = complete;
        synthetic.clock = ObserverClockKind::Synthetic;
        assert!(matches!(
            attribute_domain(synthetic).domain,
            Availability::Unavailable {
                reason: UnavailableReason::SyntheticControl,
                ..
            }
        ));
    }

    #[test]
    fn namespace_offsets_parse_only_one_well_formed_monotonic_line() {
        assert_eq!(
            monotonic_offset("monotonic 0 0\nboottime 0 0\n").map(|t| t.as_str().to_owned()),
            Some("0 0".to_owned())
        );
        assert_eq!(
            monotonic_offset("monotonic -5 7\n").map(|t| t.as_str().to_owned()),
            Some("-5 7".to_owned())
        );
        assert!(monotonic_offset("boottime 0 0\n").is_none());
        assert!(monotonic_offset("monotonic 0\n").is_none());
        assert!(monotonic_offset("monotonic 0 0 0\n").is_none());
        assert!(monotonic_offset("monotonic 0 0\nmonotonic 1 0\n").is_none());
        assert!(monotonic_offset("monotonic x 0\n").is_none());
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn linux_monotonic_reads_do_not_step_backwards_in_one_thread() {
        let clock = MonotonicClock;
        let first = clock.now().unwrap();
        let second = clock.now().unwrap();
        assert!(second >= first);
    }
}
