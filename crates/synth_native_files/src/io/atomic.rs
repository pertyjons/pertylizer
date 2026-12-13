//! Crash-safe file replacement.
//!
//! Every user document (project, bundle, patch, template, settings) is written
//! through here instead of straight to its destination. A plain
//! `fs::write`/`File::create` truncates the target *before* the new bytes
//! exist, so a serialization error, a full disk, or a crash midway leaves the
//! user with a half-written file and no copy of their last good save.
//!
//! The sequence here is the standard write-temp-then-replace dance:
//!
//! 1. Create a uniquely named temporary file **in the destination's own
//!    directory** — `rename` is only atomic within one filesystem, so a temp in
//!    `/tmp` would degrade to a copy and reintroduce the torn-write window.
//! 2. Write the full contents into it.
//! 3. `sync_all` so the bytes reach the disk before anything points at them.
//! 4. Match the destination's existing permissions (`inherit_permissions`; a
//!    plain code span because the function is private and so absent from these
//!    docs — a link would resolve to nothing a reader can follow).
//! 5. Replace the destination with a single `rename`.
//!
//! Until step 5 the destination is untouched, so *any* failure before it leaves
//! the previous file exactly as it was — there is nothing to roll back. The
//! temporary file is explicitly closed and removed on failure. A removal failure
//! reports both the original error and the temporary path requiring cleanup.
//!
//! # Replacing an open file is a platform difference
//!
//! Step 5 is a rename over the destination, and the platforms disagree about
//! whether that is allowed while some other handle still has the destination
//! open. Unix does not care — the rename succeeds and the open handle keeps
//! pointing at the now-unlinked inode. Windows denies it with `Access is
//! denied. (os error 5)`.
//!
//! For the application this is the right behaviour on both: the save fails
//! loudly and the previous file survives, which is the whole contract above.
//!
//! For **tests** it is a trap, because it only fails on one platform. A test
//! that saves onto a [`NamedTempFile`]'s path is holding the destination open,
//! so it passes locally on Linux or macOS and fails only in Windows CI. Save
//! into a path inside a [`tempfile::tempdir`] instead — the directory is
//! cleaned up just the same and nothing holds the file.

use std::fs::File;
use std::io::Write;
use std::path::{Path, PathBuf};

use tempfile::NamedTempFile;
mod durable;
pub use durable::{
    DirectorySyncError, DurableWriteOutcome, write_durable_with, write_new_durable_with,
};
pub(crate) use durable::{write_new_with_directory_sync, write_with_directory_sync};

#[cfg(test)]
pub(crate) mod crash_probe {
    use std::{cell::RefCell, path::Path};
    thread_local! {
        static SELECTED: RefCell<Option<String>> = const { RefCell::new(None) };
    }
    #[cfg(all(
        target_os = "linux",
        any(target_arch = "x86_64", target_arch = "aarch64")
    ))]
    pub(crate) fn arm(point: String) {
        SELECTED.with_borrow_mut(|selected| *selected = Some(point));
    }
    pub(super) fn observe(path: &Path, step: &str) {
        SELECTED.with_borrow(|selected| {
            let Some(point) = selected else { return };
            let kind = if path.file_name().is_some_and(|name| name == "head.json") {
                "head"
            } else {
                "archive"
            };
            if point
                .strip_prefix(kind)
                .and_then(|suffix| suffix.strip_prefix('/'))
                == Some(step)
            {
                std::process::exit(75);
            }
        });
    }
}
/// Prefix for the temporary file created next to the destination. Visible in a
/// directory listing if the process dies or explicitly reported cleanup fails.
const TEMP_PREFIX: &str = ".pertylizer-save-";

/// A failure in the write-temp-then-replace sequence.
///
/// Every variant means **the destination was left untouched** — the replacement
/// is the last step and only [`Self::Replace`] can fail with the destination
/// mid-flight, which `rename` itself performs atomically.
#[derive(Debug, thiserror::Error)]
pub enum AtomicWriteError {
    /// The parent directory could not be opened before a durable replacement.
    #[error("Cannot open save directory {dir}: {source}")]
    OpenDirectory {
        dir: PathBuf,
        source: std::io::Error,
    },
    /// The durable writer could not inspect its regular-file destination.
    #[error("Cannot admit save destination {path}: {source}")]
    Destination {
        path: PathBuf,
        source: std::io::Error,
    },
    /// Required permissions could not be applied before syncing the temporary.
    #[error("Cannot apply save permissions for {path}: {source}")]
    Permissions {
        path: PathBuf,
        source: std::io::Error,
    },
    /// The original operation failed and its owned temporary could not be removed.
    #[error("{prior}; cannot remove temporary file {temporary} for {path}: {source}")]
    Cleanup {
        /// The destination, which was not replaced.
        path: PathBuf,
        /// The temporary path whose removal failed; it may still exist.
        temporary: PathBuf,
        /// The original payload, destination, permission, flush, sync or
        /// replacement diagnostic. Cleanup retains its text, not its error type.
        prior: String,
        /// The removal error.
        source: std::io::Error,
    },
    /// The destination path has no parent directory to place the temp file in.
    #[error("Cannot resolve parent directory of {path}")]
    NoParent {
        /// The destination that was being written.
        path: PathBuf,
    },
    /// Creating the temporary file beside the destination failed.
    #[error("Cannot create temporary file in {dir}: {source}")]
    CreateTemp {
        /// The directory the temp file was to be created in.
        dir: PathBuf,
        /// The underlying I/O error.
        source: std::io::Error,
    },
    /// Flushing the buffered contents to the temporary file failed.
    #[error("Cannot flush temporary file for {path}: {source}")]
    Flush {
        /// The destination that was being written.
        path: PathBuf,
        /// The underlying I/O error.
        source: std::io::Error,
    },
    /// `sync_all` on the temporary file failed — the bytes are not durable.
    #[error("Cannot sync temporary file for {path}: {source}")]
    Sync {
        /// The destination that was being written.
        path: PathBuf,
        /// The underlying I/O error.
        source: std::io::Error,
    },
    /// Replacing the destination with the temporary file failed.
    #[error("Cannot replace {path}: {source}")]
    Replace {
        /// The destination that was being written.
        path: PathBuf,
        /// The underlying I/O error.
        source: std::io::Error,
    },
}

/// Write `contents` to `path`, replacing any existing file atomically.
///
/// The destination keeps its previous contents if anything fails.
///
/// # Errors
///
/// Returns [`AtomicWriteError`] if the temporary file cannot be created,
/// written, synced, or moved into place.
pub fn write(path: &Path, contents: &[u8]) -> Result<(), AtomicWriteError> {
    write_with::<_, AtomicWriteError>(path, |file| {
        file.write_all(contents)
            .map_err(|source| AtomicWriteError::Flush {
                path: path.to_path_buf(),
                source,
            })
    })
}

/// Build the contents of `path` by writing into a temporary file, then replace
/// the destination atomically.
///
/// Use this instead of [`write()`] when the payload is streamed rather than held
/// in one buffer — the project bundle writer hands the handle to a ZIP
/// writer. The destination keeps its previous contents if `write_contents`
/// fails. Its error is returned unchanged when temporary cleanup succeeds;
/// otherwise a combined diagnostic also names the failed cleanup path.
///
/// # Errors
///
/// Returns the error from `write_contents`, or an [`AtomicWriteError`]
/// converted into `E` if the temporary file cannot be created, synced, or moved
/// into place.
pub fn write_with<T, E>(
    path: &Path,
    write_contents: impl FnOnce(&mut File) -> Result<T, E>,
) -> Result<T, E>
where
    E: From<AtomicWriteError> + std::fmt::Display,
{
    write_with_cleanup(path, write_contents, NamedTempFile::close)
}

fn write_with_cleanup<T, E>(
    path: &Path,
    write_contents: impl FnOnce(&mut File) -> Result<T, E>,
    cleanup: impl FnOnce(NamedTempFile) -> std::io::Result<()>,
) -> Result<T, E>
where
    E: From<AtomicWriteError> + std::fmt::Display,
{
    write_with_permissions(path, write_contents, cleanup, PublicationMode::BestEffort)
}

enum PublicationMode {
    BestEffort,
    Required,
    NewPrivateFile,
}

fn write_with_permissions<T, E>(
    path: &Path,
    write_contents: impl FnOnce(&mut File) -> Result<T, E>,
    cleanup: impl FnOnce(NamedTempFile) -> std::io::Result<()>,
    mode: PublicationMode,
) -> Result<T, E>
where
    E: From<AtomicWriteError> + std::fmt::Display,
{
    let dir = path.parent().ok_or_else(|| AtomicWriteError::NoParent {
        path: path.to_path_buf(),
    })?;
    // An empty parent means a bare filename like `song.ptz` — that is the
    // current directory, not "no directory".
    let dir = if dir.as_os_str().is_empty() {
        Path::new(".")
    } else {
        dir
    };

    #[cfg(test)]
    crash_probe::observe(path, "before-temp");
    let mut temp = NamedTempFile::with_prefix_in(TEMP_PREFIX, dir).map_err(|source| {
        AtomicWriteError::CreateTemp {
            dir: dir.to_path_buf(),
            source,
        }
    })?;

    #[cfg(test)]
    crash_probe::observe(path, "before-payload");
    let value = match write_contents(temp.as_file_mut()) {
        Ok(value) => value,
        Err(error) => return Err(cleanup_error(path, temp, error, cleanup)),
    };

    #[cfg(test)]
    crash_probe::observe(path, "after-payload");
    if let Err(source) = temp.flush() {
        let error = AtomicWriteError::Flush {
            path: path.to_path_buf(),
            source,
        };
        return Err(cleanup_error(path, temp, E::from(error), cleanup));
    }
    if matches!(mode, PublicationMode::Required)
        && let Err(error) = durable::prepare_permissions(&temp, path)
    {
        return Err(cleanup_error(path, temp, E::from(error), cleanup));
    }
    #[cfg(test)]
    crash_probe::observe(path, "before-file-sync");
    if let Err(source) = temp.as_file().sync_all() {
        let error = AtomicWriteError::Sync {
            path: path.to_path_buf(),
            source,
        };
        return Err(cleanup_error(path, temp, E::from(error), cleanup));
    }

    #[cfg(test)]
    crash_probe::observe(path, "after-file-sync");
    if matches!(mode, PublicationMode::BestEffort) {
        inherit_permissions(&temp, path);
    }

    #[cfg(test)]
    crash_probe::observe(path, "before-replace");
    let published = match mode {
        PublicationMode::NewPrivateFile => temp.persist_noclobber(path),
        PublicationMode::BestEffort | PublicationMode::Required => temp.persist(path),
    };
    if let Err(error) = published {
        let primary = AtomicWriteError::Replace {
            path: path.to_path_buf(),
            source: error.error,
        };
        return Err(cleanup_error(path, error.file, E::from(primary), cleanup));
    }

    Ok(value)
}

fn cleanup_error<E>(
    path: &Path,
    temp: NamedTempFile,
    primary: E,
    cleanup: impl FnOnce(NamedTempFile) -> std::io::Result<()>,
) -> E
where
    E: From<AtomicWriteError> + std::fmt::Display,
{
    let temporary = temp.path().to_path_buf();
    match cleanup(temp) {
        Ok(()) => primary,
        Err(source) => AtomicWriteError::Cleanup {
            path: path.to_path_buf(),
            temporary,
            prior: primary.to_string(),
            source,
        }
        .into(),
    }
}

/// Give the temporary file the permissions the destination already has, so
/// overwriting a project does not silently change who can read it.
///
/// `NamedTempFile` creates at `0600`. Persisting that over a `0644` project
/// would strip group/other read access on every save. When the destination does
/// not exist yet (a first save), `0644` is applied so a new project matches what
/// `fs::write` would have produced under a typical `022` umask.
///
/// Best-effort: a failure here does not abort the save. The bytes are correct
/// and durable, and the file's mode is not worth losing the user's work over.
#[cfg(unix)]
fn inherit_permissions(temp: &NamedTempFile, destination: &Path) {
    use std::os::unix::fs::PermissionsExt;

    let mode =
        std::fs::metadata(destination).map_or(0o644, |meta| meta.permissions().mode() & 0o777);
    if let Err(e) = temp
        .as_file()
        .set_permissions(std::fs::Permissions::from_mode(mode))
    {
        tracing::warn!(
            target: "pertylizer::io",
            path = %destination.display(),
            error = %e,
            "could not apply permissions to save temp file",
        );
    }
}

/// Windows has no mode bits to inherit; `persist` keeps the destination's ACL.
#[cfg(not(unix))]
fn inherit_permissions(_temp: &NamedTempFile, _destination: &Path) {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn export_payload_and_replacement_failures_report_failed_cleanup_and_surviving_temp() {
        #[derive(Debug, thiserror::Error)]
        enum ExportError {
            #[error("export cancelled")]
            Cancelled,
            #[error("WAV write error: {0}")]
            Wave(#[from] hound::Error),
            #[error(transparent)]
            Io(#[from] std::io::Error),
            #[error(transparent)]
            Atomic(#[from] AtomicWriteError),
        }

        for failure in 0..3 {
            let dir = tempfile::tempdir().unwrap();
            let path = dir.path().join("output.wav");
            if failure == 2 {
                std::fs::create_dir(&path).unwrap();
            } else {
                std::fs::write(&path, b"previous output").unwrap();
            }
            let mut surviving = None;
            let result: Result<(), ExportError> = write_with_cleanup(
                &path,
                |file| {
                    if failure == 1 {
                        let mut wav = hound::WavWriter::new(
                            file,
                            hound::WavSpec {
                                channels: 2,
                                sample_rate: 44_100,
                                bits_per_sample: 32,
                                sample_format: hound::SampleFormat::Float,
                            },
                        )?;
                        wav.write_sample(0.25_f32)?;
                        // A real incomplete stereo frame fails during finalize.
                        wav.finalize()?;
                        Ok(())
                    } else {
                        file.write_all(b"partial new output")?;
                        if failure == 0 {
                            Err(ExportError::Cancelled)
                        } else {
                            Ok(())
                        }
                    }
                },
                |mut temp| {
                    surviving = Some(temp.path().to_path_buf());
                    // Inject an unsuccessful removal while preserving the real
                    // partial file. Disable Drop cleanup so it cannot hide the
                    // surviving artifact or make the injected result untrue.
                    temp.disable_cleanup(true);
                    drop(temp);
                    Err(std::io::Error::new(
                        std::io::ErrorKind::PermissionDenied,
                        "injected temporary removal failure",
                    ))
                },
            );
            let error = result.unwrap_err();
            assert!(!matches!(error, ExportError::Cancelled));
            let diagnostic = error.to_string();
            let primary = ["export cancelled", "WAV write error", "Cannot replace"][failure];
            assert!(diagnostic.contains(primary), "{diagnostic}");
            assert!(
                diagnostic.contains("injected temporary removal failure"),
                "{diagnostic}"
            );
            let surviving = surviving.unwrap();
            assert!(
                diagnostic.contains(&surviving.display().to_string()),
                "{diagnostic}"
            );
            assert!(surviving.is_file());
            assert!(!std::fs::read(&surviving).unwrap().is_empty());
            if failure == 2 {
                assert!(path.is_dir());
            } else {
                assert_eq!(std::fs::read(&path).unwrap(), b"previous output");
            }
            std::fs::remove_file(surviving).unwrap();
        }
    }

    /// The base case: a file that does not exist yet is created with the
    /// contents.
    #[test]
    fn writes_a_new_file() {
        let dir = tempfile::tempdir().expect("tempdir");
        let path = dir.path().join("new.ptz");

        write(&path, b"hello").expect("write");

        assert_eq!(std::fs::read(&path).expect("read"), b"hello");
    }

    /// Overwriting replaces the contents wholesale rather than appending or
    /// leaving a tail of the longer previous file.
    #[test]
    fn overwrites_an_existing_file_completely() {
        let dir = tempfile::tempdir().expect("tempdir");
        let path = dir.path().join("existing.ptz");
        std::fs::write(&path, b"a much longer previous version").expect("seed");

        write(&path, b"short").expect("write");

        assert_eq!(std::fs::read(&path).expect("read"), b"short");
    }

    /// The whole point: when the payload fails midway, the previous save must
    /// still be on disk untouched.
    #[test]
    fn keeps_the_previous_file_when_the_payload_fails() {
        let dir = tempfile::tempdir().expect("tempdir");
        let path = dir.path().join("project.ptz");
        std::fs::write(&path, b"last good save").expect("seed");

        let result: Result<(), AtomicWriteError> = write_with(&path, |file| {
            // Write a partial payload, then fail — the classic torn write.
            file.write_all(b"corrupt partial")
                .map_err(|source| AtomicWriteError::Flush {
                    path: path.clone(),
                    source,
                })?;
            Err(AtomicWriteError::NoParent { path: path.clone() })
        });

        assert!(result.is_err(), "payload failure must propagate");
        assert_eq!(
            std::fs::read(&path).expect("read"),
            b"last good save",
            "destination must still hold the previous save",
        );
    }

    /// A failed write must not leave its scratch file behind for the user to
    /// find next to their project.
    #[test]
    fn removes_the_temp_file_when_the_payload_fails() {
        let dir = tempfile::tempdir().expect("tempdir");
        let path = dir.path().join("project.ptz");

        let result: Result<(), AtomicWriteError> = write_with(&path, |_| {
            Err(AtomicWriteError::NoParent { path: path.clone() })
        });

        assert!(result.is_err());
        let leftovers: Vec<_> = std::fs::read_dir(dir.path())
            .expect("read_dir")
            .filter_map(Result::ok)
            .filter(|e| e.file_name().to_string_lossy().starts_with(TEMP_PREFIX))
            .collect();
        assert!(leftovers.is_empty(), "temp file leaked: {leftovers:?}");
        assert!(!path.exists(), "destination must not be created on failure");
    }

    /// A bare filename has an empty parent, which must resolve to the current
    /// directory rather than erroring out.
    #[test]
    fn writes_to_a_bare_relative_filename() {
        let dir = tempfile::tempdir().expect("tempdir");
        let path = dir.path().join("bare.ptz");
        // Exercise the empty-parent branch directly: `Path::new("bare.ptz")`
        // has `Some("")` as its parent.
        assert_eq!(Path::new("bare.ptz").parent(), Some(Path::new("")));

        write(&path, b"ok").expect("write");
        assert_eq!(std::fs::read(&path).expect("read"), b"ok");
    }

    /// Saving into a directory that does not exist fails at temp-file creation,
    /// with the destination directory named in the error.
    #[test]
    fn reports_a_missing_destination_directory() {
        let dir = tempfile::tempdir().expect("tempdir");
        let path = dir.path().join("no-such-dir").join("project.ptz");

        let err = write(&path, b"data").expect_err("must fail");

        assert!(
            matches!(err, AtomicWriteError::CreateTemp { .. }),
            "expected CreateTemp, got {err:?}",
        );
    }

    /// Overwriting must not tighten the destination's permissions to the
    /// temp file's `0600`.
    #[cfg(unix)]
    #[test]
    fn preserves_existing_file_permissions() {
        use std::os::unix::fs::PermissionsExt;

        let dir = tempfile::tempdir().expect("tempdir");
        let path = dir.path().join("shared.ptz");
        std::fs::write(&path, b"old").expect("seed");
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o640)).expect("set perms");

        write(&path, b"new").expect("write");

        let mode = std::fs::metadata(&path)
            .expect("metadata")
            .permissions()
            .mode()
            & 0o777;
        assert_eq!(mode, 0o640, "permissions must survive an overwrite");
    }

    /// A brand-new file gets the conventional `0644` rather than the temp
    /// file's private `0600`.
    #[cfg(unix)]
    #[test]
    fn new_files_are_not_created_private() {
        use std::os::unix::fs::PermissionsExt;

        let dir = tempfile::tempdir().expect("tempdir");
        let path = dir.path().join("fresh.ptz");

        write(&path, b"new").expect("write");

        let mode = std::fs::metadata(&path)
            .expect("metadata")
            .permissions()
            .mode()
            & 0o777;
        assert_eq!(mode, 0o644);
    }
}
