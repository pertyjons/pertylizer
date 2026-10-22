//! EVD-0016's isolated, non-shipping MIDI timestamp observation probe.
//!
//! `list` prints input endpoints from midir's port objects without opening one.
//! `capture` refuses: no physical collection method has been reviewed.
//! `virtual-smoke --output PATH` drives the real Linux midir/ALSA path from a
//! probe-owned fixture client addressed only to the probe's receiving port; its
//! artifact is a software/virtual diagnostic, never physical timing evidence.
//! `synthetic-control --output PATH [--scenario SCENARIO]` renders a
//! fake-provider control artifact: `nominal`, `handler-panic` or
//! `pre-binding-panic`.
//! The offline analyzer is `plans/v2/evidence/phase-03/evd_0016_midi_analyse.py`.

#[path = "support/midi_evidence/mod.rs"]
mod midi_evidence;

use std::{
    path::{Path, PathBuf},
    process::ExitCode,
};

use midi_evidence::{
    artifact::{render, write_new},
    synthetic::Scenario,
};

const USAGE: &str = "usage: evd_0016_midi_timestamps list\n\
    \x20      evd_0016_midi_timestamps capture\n\
    \x20      evd_0016_midi_timestamps virtual-smoke --output PATH [--controls N]\n\
    \x20      evd_0016_midi_timestamps synthetic-control --output PATH [--scenario nominal|handler-panic|pre-binding-panic]";

/// Printed by `capture` regardless of its arguments. No argument can assert
/// that a physical method was reviewed.
const CAPTURE_REFUSAL: &str = "capture refused: no physical MIDI timestamp collection method is authorized.\n\
    A separate, independently reviewed physical method must predeclare counts, cadence, duration,\n\
    retention, candidate estimator/analysis, uncertainty and the actual reference rig before any\n\
    physical observation. This build provides only reusable acquisition primitives:\n\
    \x20 - endpoint listing from midir port objects (`list`), display-only rows;\n\
    \x20 - a bounded allocation-free callback recorder with callback-side loss counters;\n\
    \x20 - receiving-port and queue binding by unique run labels and timestamp flags;\n\
    \x20 - cold-side queue-status queries bracketed by the attributed observer clock;\n\
    \x20 - a closed, versioned artifact writer and the offline analyzer.\n\
    Pre-callback loss, native wire time, queue freshness, stamp/query equivalence and\n\
    query non-perturbation remain unobserved or unestablished in every artifact.";

#[derive(Debug, Clone, PartialEq, Eq)]
enum Command {
    List,
    Capture,
    VirtualSmoke { output: String, controls: u16 },
    SyntheticControl { output: String, scenario: Scenario },
    Help,
}

const DEFAULT_CONTROLS: u16 = 512;

fn parse(arguments: &[String]) -> Result<Command, String> {
    let output_of = |rest: &[String]| -> Result<(String, Vec<String>), String> {
        let mut output = None;
        let mut extra = Vec::new();
        let mut iter = rest.iter();
        while let Some(argument) = iter.next() {
            if argument == "--output" {
                let value = iter.next().ok_or("--output needs a path")?;
                if output.replace(value.clone()).is_some() {
                    return Err("--output given twice".to_owned());
                }
            } else {
                extra.push(argument.clone());
            }
        }
        Ok((output.ok_or("--output PATH is required")?, extra))
    };
    match arguments.split_first() {
        None => Ok(Command::Help),
        Some((command, rest)) => match command.as_str() {
            "list" if rest.is_empty() => Ok(Command::List),
            // Every argument form refuses; flags cannot stand in for review.
            "capture" => Ok(Command::Capture),
            "virtual-smoke" => {
                let (output, extra) = output_of(rest)?;
                let controls = match extra.as_slice() {
                    [] => DEFAULT_CONTROLS,
                    [flag, value] if flag == "--controls" => value
                        .parse::<u16>()
                        .ok()
                        .filter(|count| (1..=16_384).contains(count))
                        .ok_or("--controls must be within 1..=16384")?,
                    _ => return Err(format!("unexpected arguments: {extra:?}")),
                };
                Ok(Command::VirtualSmoke { output, controls })
            }
            "synthetic-control" => {
                let (output, extra) = output_of(rest)?;
                let scenario = match extra.as_slice() {
                    [] => Scenario::Nominal,
                    [flag, value] if flag == "--scenario" => Scenario::parse(value)
                        .ok_or("--scenario must be nominal, handler-panic or pre-binding-panic")?,
                    _ => return Err(format!("unexpected arguments: {extra:?}")),
                };
                Ok(Command::SyntheticControl { output, scenario })
            }
            "help" | "--help" | "-h" => Ok(Command::Help),
            other => Err(format!("unknown command {other:?}")),
        },
    }
}

fn repository_root() -> Result<PathBuf, String> {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .map_err(|error| format!("cannot resolve the repository root: {error}"))
}

/// New files only, outside the checkout so writing cannot alter the source state.
fn output_path(raw: &str, root: &Path) -> Result<PathBuf, String> {
    let path = PathBuf::from(raw);
    if path.symlink_metadata().is_ok() {
        return Err(format!("refusing to overwrite existing {raw}"));
    }
    let name = path.file_name().ok_or("output needs a file name")?;
    let parent = match path.parent() {
        Some(parent) if !parent.as_os_str().is_empty() => parent.to_path_buf(),
        _ => PathBuf::from("."),
    };
    let parent = parent
        .canonicalize()
        .map_err(|error| format!("output directory {}: {error}", parent.display()))?;
    if parent.starts_with(root) {
        return Err(
            "write the artifact outside the checkout to keep source attribution stable".to_owned(),
        );
    }
    Ok(parent.join(name))
}

fn write_artifact(artifact: &midi_evidence::artifact::Artifact, path: &Path) -> Result<(), String> {
    let bytes = render(artifact).map_err(|error| error.to_string())?;
    write_new(path, &bytes).map_err(|error| format!("{}: {error}", path.display()))?;
    eprintln!("wrote {} ({} bytes)", path.display(), bytes.len());
    Ok(())
}

fn list() -> Result<(), String> {
    #[cfg(target_os = "linux")]
    {
        let (_input, rows) = midi_evidence::native::input_rows("evd16-list")?;
        println!("# row and native id are display-only; neither is persistent identity");
        for (row, endpoint) in rows.iter().enumerate() {
            println!(
                "{row}\t{}\tnative-id={}",
                endpoint.display, endpoint.native_id
            );
        }
        Ok(())
    }
    #[cfg(not(target_os = "linux"))]
    {
        Err("endpoint listing for this probe is implemented for Linux ALSA only".to_owned())
    }
}

#[cfg(target_os = "linux")]
mod linux {
    use std::{io::Read, path::Path, time::Duration};

    use super::midi_evidence::{
        HeaderParts, acquisition_succeeded, assemble,
        binding::ReceiverLabels,
        model::{
            Availability, ConnectionGeneration, EnvironmentSection, LibrarySection, Profile, RunId,
            SourceSelection, UnavailableReason,
        },
        native::{self, AlsaSequencer, FixtureSpec, FixtureStimulus, MidirConnector},
        observer::{MonotonicClock, attribute_domain, linux_domain_inputs},
        provenance::{self, EMBEDDED_SOURCES},
        recorder::RecorderConfig,
        session::{self, SessionConfig},
    };

    fn fresh_run_id() -> Result<RunId, String> {
        let mut bytes = [0_u8; 16];
        std::fs::File::open("/dev/urandom")
            .and_then(|mut source| source.read_exact(&mut bytes))
            .map_err(|error| format!("cannot draw a fresh run identity: {error}"))?;
        Ok(RunId::from_bytes(bytes))
    }

    /// Returns whether the run ended without a visible failure.
    pub(super) fn virtual_smoke(output: &Path, root: &Path, controls: u16) -> Result<bool, String> {
        let lock = EMBEDDED_SOURCES
            .iter()
            .find(|(path, _)| *path == "Cargo.lock")
            .map(|(_, text)| *text)
            .ok_or("embedded Cargo.lock is missing")?;
        let [midir, alsa, rustix] =
            provenance::reviewed_dependencies(lock).map_err(|error| error.to_string())?;
        let (build_commit, build_dirty) = provenance::build_identity();
        let embedded = provenance::embedded_fingerprint();
        let start = provenance::runtime_snapshot(root);
        let observer = attribute_domain(linux_domain_inputs());
        let run_id = fresh_run_id()?;
        let receiver = run_id.label("r");
        let fixture_label = run_id.label("f");
        let spec = FixtureSpec {
            control_messages: controls,
            sysex_length: 64,
            spacing: Duration::from_micros(500),
        };
        let mut fixture = FixtureStimulus::open(&fixture_label, spec)?;
        let (input, rows) = native::input_rows(&receiver)?;
        let port = native::select_fixture(rows, &fixture_label, fixture.address())
            .map_err(|refusal| format!("fixture endpoint selection refused: {refusal}"))?;
        let mut connector = MidirConnector::new(input, port, receiver.clone());
        let mut sequencer = AlsaSequencer::open(&run_id.label("o"))?;
        let window = spec.expected_callbacks();
        let config = SessionConfig {
            generation: ConnectionGeneration::FIRST,
            recorder: RecorderConfig::new(
                window,
                usize::try_from(window).map_err(|e| e.to_string())?,
                16,
            )
            .map_err(|error| error.to_string())?,
            labels: ReceiverLabels {
                client: receiver.clone(),
                port: receiver,
            },
            target_invocations: window,
            deadline: Duration::from_secs(20),
            query_interval: Duration::from_millis(2),
            query_capacity: 16_384,
        };
        let record = session::run(
            &config,
            &mut connector,
            &mut sequencer,
            &mut fixture,
            MonotonicClock,
        )
        .map_err(|error| format!("virtual diagnostic refused: {error}"))?;
        let end = provenance::runtime_snapshot(root);
        let parts = HeaderParts {
            profile: Profile::VirtualDiagnostic,
            run_id,
            observer,
            selection: SourceSelection::ProbeOwnedVirtualFixture,
            input_config: native::input_config(),
            library: LibrarySection::new(midir, alsa, rustix),
            environment: EnvironmentSection {
                kernel_release: native::kernel_release(),
                libasound_runtime_version: Availability::unavailable(
                    UnavailableReason::NotExposedBySafeApi,
                    "alsa 0.11.0 exposes no runtime library version",
                ),
                libasound_build_version: Availability::unavailable(
                    UnavailableReason::NotExposedBySafeApi,
                    "alsa-sys 0.4.0 exposes no build library version",
                ),
            },
            provenance: provenance::assemble(build_commit, build_dirty, embedded, start, end),
        };
        let artifact = assemble(parts, &config, record);
        let end_state = &artifact.end;
        // Failed runs are written too; only a successful acquisition exits 0.
        let clean_end = acquisition_succeeded(&artifact);
        eprintln!(
            "profile=virtual-diagnostic source_state={:?} acquisition={:?} recheck={:?} close={:?}",
            artifact.header.provenance.source_state,
            end_state.acquisition,
            end_state.binding_recheck,
            end_state.termination.close
        );
        eprintln!("fixture_delivery={:?}", end_state.fixture_delivery);
        eprintln!("callback_side={:?}", end_state.callback_side);
        eprintln!("queries={:?}", end_state.queries);
        eprintln!("pre-callback loss, native wire time and queue freshness remain unobserved");
        super::write_artifact(&artifact, output)?;
        Ok(clean_end)
    }
}

fn run(command: Command) -> Result<ExitCode, String> {
    match command {
        Command::Help => {
            println!("{USAGE}");
            Ok(ExitCode::SUCCESS)
        }
        Command::List => list().map(|()| ExitCode::SUCCESS),
        Command::Capture => {
            eprintln!("{CAPTURE_REFUSAL}");
            Ok(ExitCode::from(2))
        }
        Command::SyntheticControl { output, scenario } => {
            let path = output_path(&output, &repository_root()?)?;
            let artifact = midi_evidence::synthetic::artifact(scenario)?;
            write_artifact(&artifact, &path)?;
            Ok(ExitCode::SUCCESS)
        }
        Command::VirtualSmoke { output, controls } => {
            let root = repository_root()?;
            let path = output_path(&output, &root)?;
            #[cfg(target_os = "linux")]
            {
                let clean = linux::virtual_smoke(&path, &root, controls)?;
                Ok(if clean {
                    ExitCode::SUCCESS
                } else {
                    ExitCode::from(3)
                })
            }
            #[cfg(not(target_os = "linux"))]
            {
                let _ = (path, controls);
                Err("the virtual diagnostic requires Linux ALSA".to_owned())
            }
        }
    }
}

fn main() -> ExitCode {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    match parse(&arguments).and_then(run) {
        Ok(code) => code,
        Err(error) => {
            eprintln!("error: {error}");
            eprintln!("{USAGE}");
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn arguments(text: &str) -> Vec<String> {
        text.split_whitespace().map(str::to_owned).collect()
    }

    #[test]
    fn capture_refuses_for_every_argument_form() {
        for form in [
            "capture",
            "capture --reviewed",
            "capture --method-approved yes --port 0",
            "capture --i-promise-reviewed",
        ] {
            assert_eq!(parse(&arguments(form)), Ok(Command::Capture), "{form}");
        }
        assert_eq!(run(Command::Capture), Ok(ExitCode::from(2)));
        assert!(CAPTURE_REFUSAL.contains("independently reviewed physical method"));
    }

    #[test]
    fn virtual_and_synthetic_commands_require_bounded_explicit_arguments() {
        assert_eq!(
            parse(&arguments("virtual-smoke --output /tmp/x")),
            Ok(Command::VirtualSmoke {
                output: "/tmp/x".to_owned(),
                controls: DEFAULT_CONTROLS
            })
        );
        assert!(parse(&arguments("virtual-smoke")).is_err());
        assert!(parse(&arguments("virtual-smoke --output a --output b")).is_err());
        assert!(parse(&arguments("virtual-smoke --output a --controls 0")).is_err());
        assert!(parse(&arguments("virtual-smoke --output a --controls 16385")).is_err());
        assert!(parse(&arguments("virtual-smoke --output a --physical")).is_err());
        assert!(parse(&arguments("synthetic-control --output a extra")).is_err());
        assert!(parse(&arguments("list extra")).is_err());
        assert!(parse(&arguments("record")).is_err());
    }

    #[test]
    fn output_must_be_new_and_outside_the_checkout() {
        let root = repository_root().unwrap();
        let inside = root.join("target-evd16-midi-should-not-exist.jsonl");
        assert!(
            output_path(inside.to_str().unwrap(), &root)
                .unwrap_err()
                .contains("outside the checkout")
        );
        let existing = root.join("Cargo.toml");
        assert!(
            output_path(existing.to_str().unwrap(), &root)
                .unwrap_err()
                .contains("overwrite")
        );
        let directory =
            std::env::temp_dir().join(format!("evd16-midi-output-{}", std::process::id()));
        std::fs::create_dir_all(&directory).unwrap();
        let fresh = directory.join("new.jsonl");
        let resolved = output_path(fresh.to_str().unwrap(), &root).unwrap();
        assert_eq!(resolved.file_name(), fresh.file_name());
        std::fs::remove_dir_all(&directory).unwrap();
    }
}
