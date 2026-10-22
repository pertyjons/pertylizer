//! Source, build and dependency attribution.
//!
//! The probe embeds its own source closure at compile time and compares it
//! with the checkout at run start and end, together with the build-time and
//! runtime commit and the worktree status. Any dirty, changed or mismatched
//! input prevents a `clean-committed` label; missing inputs are unattributed.

use std::{path::Path, process::Command};

use sha2::{Digest, Sha256};
use thiserror::Error;

use super::model::{
    Availability, BuildProfile, PanicStrategy, ProvenanceSection, REVIEWED_ALSA, REVIEWED_MIDIR,
    REVIEWED_RUSTIX, Sha256Digest, SourceSnapshot, SourceState, Tally, Text, UnavailableReason,
};

/// The probe's compiled source closure, keyed by repository-relative path.
/// Registry crates are pinned by `Cargo.lock` checksums.
pub(crate) const EMBEDDED_SOURCES: &[(&str, &str)] = &[
    ("Cargo.lock", include_str!("../../../../../Cargo.lock")),
    ("Cargo.toml", include_str!("../../../../../Cargo.toml")),
    (
        "crates/pertylizer/Cargo.toml",
        include_str!("../../../Cargo.toml"),
    ),
    (
        "crates/pertylizer/examples/evd_0016_midi_timestamps.rs",
        include_str!("../../evd_0016_midi_timestamps.rs"),
    ),
    (
        "crates/pertylizer/examples/support/midi_evidence/artifact.rs",
        include_str!("artifact.rs"),
    ),
    (
        "crates/pertylizer/examples/support/midi_evidence/binding.rs",
        include_str!("binding.rs"),
    ),
    (
        "crates/pertylizer/examples/support/midi_evidence/controls.rs",
        include_str!("controls.rs"),
    ),
    (
        "crates/pertylizer/examples/support/midi_evidence/mod.rs",
        include_str!("mod.rs"),
    ),
    (
        "crates/pertylizer/examples/support/midi_evidence/model.rs",
        include_str!("model.rs"),
    ),
    (
        "crates/pertylizer/examples/support/midi_evidence/native.rs",
        include_str!("native.rs"),
    ),
    (
        "crates/pertylizer/examples/support/midi_evidence/observer.rs",
        include_str!("observer.rs"),
    ),
    (
        "crates/pertylizer/examples/support/midi_evidence/provenance.rs",
        include_str!("provenance.rs"),
    ),
    (
        "crates/pertylizer/examples/support/midi_evidence/recorder.rs",
        include_str!("recorder.rs"),
    ),
    (
        "crates/pertylizer/examples/support/midi_evidence/session.rs",
        include_str!("session.rs"),
    ),
    (
        "crates/pertylizer/examples/support/midi_evidence/synthetic.rs",
        include_str!("synthetic.rs"),
    ),
];

#[derive(Debug, Error, PartialEq, Eq)]
pub(crate) enum DependencyError {
    #[error("Cargo.lock has no single resolved {0} edge for pertylizer")]
    Unresolved(&'static str),
    #[error("resolved {name} {found} is not the reviewed {reviewed}")]
    Unreviewed {
        name: &'static str,
        found: String,
        reviewed: &'static str,
    },
}

/// Hashes `(path, bytes)` pairs in the given order with length framing.
pub(crate) fn fingerprint<'a>(
    files: impl IntoIterator<Item = (&'a str, &'a [u8])>,
) -> Sha256Digest {
    let mut digest = Sha256::new();
    for (path, bytes) in files {
        digest.update(path.as_bytes());
        digest.update([0]);
        digest.update(bytes.len().to_string().as_bytes());
        digest.update([0]);
        digest.update(bytes);
    }
    Sha256Digest::from_bytes(digest.finalize().into())
}

pub(crate) fn embedded_fingerprint() -> Sha256Digest {
    fingerprint(
        EMBEDDED_SOURCES
            .iter()
            .map(|(path, text)| (*path, text.as_bytes())),
    )
}

struct LockPackage<'a> {
    name: &'a str,
    version: &'a str,
    dependencies: Vec<&'a str>,
}

fn lock_packages(lock: &str) -> Vec<LockPackage<'_>> {
    let mut packages = Vec::new();
    for block in lock.split("[[package]]").skip(1) {
        let mut name = None;
        let mut version = None;
        let mut dependencies = Vec::new();
        let mut in_dependencies = false;
        for line in block.lines() {
            let line = line.trim();
            if in_dependencies {
                if line == "]" {
                    in_dependencies = false;
                } else if let Some(entry) =
                    line.strip_prefix('"').and_then(|l| l.strip_suffix("\","))
                {
                    dependencies.push(entry);
                }
            } else if let Some(value) = line
                .strip_prefix("name = \"")
                .and_then(|l| l.strip_suffix('"'))
            {
                name = Some(value);
            } else if let Some(value) = line
                .strip_prefix("version = \"")
                .and_then(|l| l.strip_suffix('"'))
            {
                version = Some(value);
            } else if line == "dependencies = [" {
                in_dependencies = true;
            }
        }
        if let (Some(name), Some(version)) = (name, version) {
            packages.push(LockPackage {
                name,
                version,
                dependencies,
            });
        }
    }
    packages
}

/// Resolves the version of `name` that the `pertylizer` package links.
pub(crate) fn resolved_dependency(
    lock: &str,
    name: &'static str,
) -> Result<String, DependencyError> {
    let packages = lock_packages(lock);
    let consumer = packages
        .iter()
        .filter(|package| package.name == "pertylizer")
        .collect::<Vec<_>>();
    let [consumer] = consumer.as_slice() else {
        return Err(DependencyError::Unresolved(name));
    };
    let edges: Vec<&str> = consumer
        .dependencies
        .iter()
        .copied()
        .filter(|entry| entry.split(' ').next() == Some(name))
        .collect();
    let [edge] = edges.as_slice() else {
        return Err(DependencyError::Unresolved(name));
    };
    if let Some(version) = edge.split(' ').nth(1) {
        return Ok(version.to_owned());
    }
    let versions: Vec<&str> = packages
        .iter()
        .filter(|package| package.name == name)
        .map(|package| package.version)
        .collect();
    match versions.as_slice() {
        [version] => Ok((*version).to_owned()),
        _ => Err(DependencyError::Unresolved(name)),
    }
}

/// The reviewed dependency profile, or a refusal naming the difference.
pub(crate) fn reviewed_dependencies(lock: &str) -> Result<[Text; 3], DependencyError> {
    let check = |name: &'static str, reviewed: &'static str| {
        let found = resolved_dependency(lock, name)?;
        if found == reviewed {
            Ok(Text::sanitized(&found))
        } else {
            Err(DependencyError::Unreviewed {
                name,
                found,
                reviewed,
            })
        }
    };
    Ok([
        check("midir", REVIEWED_MIDIR)?,
        check("alsa", REVIEWED_ALSA)?,
        check("rustix", REVIEWED_RUSTIX)?,
    ])
}

pub(crate) const fn build_profile() -> BuildProfile {
    if cfg!(debug_assertions) {
        BuildProfile::Debug
    } else {
        BuildProfile::Release
    }
}

pub(crate) const fn panic_strategy() -> PanicStrategy {
    if cfg!(panic = "unwind") {
        PanicStrategy::Unwind
    } else {
        PanicStrategy::Abort
    }
}

/// Derives the source state; the analyzer recomputes the same rule.
pub(crate) fn derive_state(
    build_commit: &Availability<Text>,
    build_tree_dirty: &Availability<bool>,
    embedded: Sha256Digest,
    start: &SourceSnapshot,
    end: &SourceSnapshot,
) -> SourceState {
    fn complete(
        snapshot: &SourceSnapshot,
    ) -> Option<(&Text, &Tally, &Sha256Digest, &Sha256Digest)> {
        Some((
            snapshot.head.observed()?,
            snapshot.status_entries.observed()?,
            snapshot.status_sha256.observed()?,
            snapshot.source_sha256.observed()?,
        ))
    }
    let (Some(commit), Some(dirty), Some(first), Some(last)) = (
        build_commit.observed(),
        build_tree_dirty.observed(),
        complete(start),
        complete(end),
    ) else {
        return SourceState::Unattributed;
    };
    let unchanged = first == last;
    if !unchanged || *first.3 != embedded || first.0 != commit {
        return SourceState::ExecutableSourceMismatch;
    }
    if first.1.get() > 0 || *dirty {
        return SourceState::Dirty;
    }
    SourceState::CleanCommitted
}

fn git(root: &Path, arguments: &[&str]) -> Result<Vec<u8>, String> {
    let output = Command::new("git")
        .arg("-C")
        .arg(root)
        .args(arguments)
        .output()
        .map_err(|error| format!("git {}: {error}", arguments.join(" ")))?;
    if output.status.success() {
        Ok(output.stdout)
    } else {
        Err(format!(
            "git {} exited with {}",
            arguments.join(" "),
            output.status
        ))
    }
}

fn read_failed<T>(detail: &str) -> Availability<T> {
    Availability::unavailable(UnavailableReason::ReadFailed, detail)
}

/// Reads the checkout's current head, status and probe-source fingerprint.
pub(crate) fn runtime_snapshot(root: &Path) -> SourceSnapshot {
    let head = match git(root, &["rev-parse", "HEAD"]) {
        Ok(bytes) => match std::str::from_utf8(&bytes)
            .ok()
            .map(str::trim)
            .map(Text::new)
        {
            Some(Ok(text)) => Availability::Observed { value: text },
            _ => read_failed("git rev-parse returned a non-text head"),
        },
        Err(error) => read_failed(&error),
    };
    let (status_entries, status_sha256) =
        match git(root, &["status", "--porcelain=v1", "--untracked-files=all"]) {
            Ok(bytes) => {
                let entries = bytes
                    .split(|byte| *byte == b'\n')
                    .filter(|line| !line.is_empty())
                    .count();
                match u64::try_from(entries) {
                    Ok(count) => (
                        Availability::Observed {
                            value: Tally::new(count),
                        },
                        Availability::Observed {
                            value: Sha256Digest::from_bytes(Sha256::digest(&bytes).into()),
                        },
                    ),
                    Err(_) => (
                        read_failed("status count overflow"),
                        read_failed("status count overflow"),
                    ),
                }
            }
            Err(error) => (read_failed(&error), read_failed(&error)),
        };
    let mut files = Vec::with_capacity(EMBEDDED_SOURCES.len());
    let mut missing = None;
    for (path, _) in EMBEDDED_SOURCES {
        match std::fs::read(root.join(path)) {
            Ok(bytes) => files.push((*path, bytes)),
            Err(error) => {
                missing = Some(format!("{path}: {error}"));
                break;
            }
        }
    }
    let source_sha256 = match missing {
        Some(error) => read_failed(&error),
        None => Availability::Observed {
            value: fingerprint(files.iter().map(|(path, bytes)| (*path, bytes.as_slice()))),
        },
    };
    SourceSnapshot {
        head,
        status_entries,
        status_sha256,
        source_sha256,
    }
}

/// Build-time commit and dirtiness embedded by the package build script.
pub(crate) fn build_identity() -> (Availability<Text>, Availability<bool>) {
    let commit = match option_env!("GIT_COMMIT_HASH").map(Text::new) {
        Some(Ok(text)) => Availability::Observed { value: text },
        _ => read_failed("build script embedded no commit"),
    };
    let dirty = match option_env!("GIT_DIRTY") {
        Some("0") => Availability::Observed { value: false },
        Some("1") => Availability::Observed { value: true },
        _ => read_failed("build script embedded no tree state"),
    };
    (commit, dirty)
}

pub(crate) fn assemble(
    build_commit: Availability<Text>,
    build_tree_dirty: Availability<bool>,
    embedded: Sha256Digest,
    start: SourceSnapshot,
    end: SourceSnapshot,
) -> ProvenanceSection {
    let source_state = derive_state(&build_commit, &build_tree_dirty, embedded, &start, &end);
    ProvenanceSection {
        build_commit,
        build_tree_dirty,
        embedded_source_sha256: embedded,
        runtime_start: start,
        runtime_end: end,
        build_profile: build_profile(),
        panic_strategy: panic_strategy(),
        toolchain: Availability::unavailable(
            UnavailableReason::NotExposedBySafeApi,
            "the package build script embeds no compiler version",
        ),
        source_state,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn digest(byte: u8) -> Sha256Digest {
        Sha256Digest::from_bytes([byte; 32])
    }

    fn snapshot(head: &str, entries: u64, status: u8, source: u8) -> SourceSnapshot {
        SourceSnapshot {
            head: Availability::Observed {
                value: Text::new(head).unwrap(),
            },
            status_entries: Availability::Observed {
                value: Tally::new(entries),
            },
            status_sha256: Availability::Observed {
                value: digest(status),
            },
            source_sha256: Availability::Observed {
                value: digest(source),
            },
        }
    }

    fn commit(head: &str) -> Availability<Text> {
        Availability::Observed {
            value: Text::new(head).unwrap(),
        }
    }

    const CLEAN: Availability<bool> = Availability::Observed { value: false };

    #[test]
    fn only_a_matching_clean_commit_is_clean() {
        let clean = snapshot("abc", 0, 1, 7);
        assert_eq!(
            derive_state(&commit("abc"), &CLEAN, digest(7), &clean, &clean),
            SourceState::CleanCommitted
        );
    }

    #[test]
    fn dirty_tree_or_dirty_build_is_dirty() {
        let dirty = snapshot("abc", 2, 1, 7);
        assert_eq!(
            derive_state(&commit("abc"), &CLEAN, digest(7), &dirty, &dirty),
            SourceState::Dirty
        );
        let clean = snapshot("abc", 0, 1, 7);
        assert_eq!(
            derive_state(
                &commit("abc"),
                &Availability::Observed { value: true },
                digest(7),
                &clean,
                &clean
            ),
            SourceState::Dirty
        );
    }

    #[test]
    fn stale_executable_changed_source_or_moved_head_is_a_mismatch() {
        let clean = snapshot("abc", 0, 1, 7);
        assert_eq!(
            derive_state(&commit("abc"), &CLEAN, digest(8), &clean, &clean),
            SourceState::ExecutableSourceMismatch,
            "embedded source differs from the checkout"
        );
        assert_eq!(
            derive_state(&commit("old"), &CLEAN, digest(7), &clean, &clean),
            SourceState::ExecutableSourceMismatch,
            "binary built at another commit"
        );
        let edited = snapshot("abc", 1, 2, 9);
        assert_eq!(
            derive_state(&commit("abc"), &CLEAN, digest(7), &clean, &edited),
            SourceState::ExecutableSourceMismatch,
            "source changed during the run"
        );
    }

    #[test]
    fn any_missing_attribution_is_unattributed() {
        let clean = snapshot("abc", 0, 1, 7);
        let mut missing = clean.clone();
        missing.source_sha256 = read_failed("gone");
        assert_eq!(
            derive_state(&commit("abc"), &CLEAN, digest(7), &clean, &missing),
            SourceState::Unattributed
        );
        assert_eq!(
            derive_state(&read_failed("none"), &CLEAN, digest(7), &clean, &clean),
            SourceState::Unattributed
        );
    }

    #[test]
    fn fingerprint_frames_paths_and_lengths() {
        let joined = fingerprint([("a", b"bc".as_slice())]);
        let shifted = fingerprint([("ab", b"c".as_slice())]);
        assert_ne!(joined, shifted);
        assert_eq!(embedded_fingerprint(), embedded_fingerprint());
    }

    #[test]
    fn dependency_profile_resolves_the_consumer_edge_and_refuses_drift() {
        let lock = "[[package]]\nname = \"midir\"\nversion = \"0.11.0\"\n\n\
            [[package]]\nname = \"alsa\"\nversion = \"0.11.0\"\n\n\
            [[package]]\nname = \"rustix\"\nversion = \"0.38.44\"\n\n\
            [[package]]\nname = \"rustix\"\nversion = \"1.1.4\"\n\n\
            [[package]]\nname = \"pertylizer\"\nversion = \"0.1.0\"\ndependencies = [\n \"alsa\",\n \"midir\",\n \"rustix 1.1.4\",\n]\n";
        let resolved = reviewed_dependencies(lock).unwrap();
        assert_eq!(
            resolved.each_ref().map(Text::as_str),
            ["0.11.0", "0.11.0", "1.1.4"]
        );
        let drifted = lock.replace("\"rustix 1.1.4\"", "\"rustix 0.38.44\"");
        assert!(matches!(
            reviewed_dependencies(&drifted),
            Err(DependencyError::Unreviewed { name: "rustix", .. })
        ));
        let missing = lock.replace(" \"alsa\",\n", "");
        assert_eq!(
            reviewed_dependencies(&missing),
            Err(DependencyError::Unresolved("alsa"))
        );
    }

    #[test]
    fn this_build_links_the_reviewed_dependency_profile() {
        let lock = EMBEDDED_SOURCES
            .iter()
            .find(|(path, _)| *path == "Cargo.lock")
            .map(|(_, text)| *text)
            .unwrap();
        assert!(reviewed_dependencies(lock).is_ok());
    }
}
