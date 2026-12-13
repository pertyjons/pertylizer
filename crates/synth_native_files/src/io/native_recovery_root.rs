//! Reserved native recovery namespace, independent of store availability.
//! Callers serialize namespace changes across admission and the following I/O.
use std::{
    fs, io,
    path::{Path, PathBuf},
};

#[derive(Debug, thiserror::Error)]
pub enum RecoveryRootError {
    #[error("native recovery root must be an absolute directory path")]
    InvalidRoot,
    #[error("project path is reserved for native recovery storage: {0}")]
    Reserved(PathBuf),
    #[error("cannot resolve native recovery namespace: {0}")]
    Io(#[from] io::Error),
}

/// Configuration only: construction does not create a cache or acquire locks.
/// The reserved directory remains excluded when recovery is unavailable.
#[derive(Debug, Clone)]
#[must_use]
pub struct NativeRecoveryRoot {
    configured: PathBuf,
    admitted: PathBuf,
}
impl NativeRecoveryRoot {
    pub fn new(path: PathBuf) -> Result<Self, RecoveryRootError> {
        if !path.is_absolute() || path.parent().is_none() {
            return Err(RecoveryRootError::InvalidRoot);
        }
        // A regular file obstructing the cache still reserves its name. The
        // recovery store reports the obstruction when opened; independent
        // manual project paths stay available.
        let admitted = location(&path)?;
        Ok(Self {
            configured: path,
            admitted,
        })
    }
    #[cfg(all(
        target_os = "linux",
        any(target_arch = "x86_64", target_arch = "aarch64")
    ))]
    pub(crate) fn configured(&self) -> &Path {
        &self.configured
    }

    pub(crate) fn admit(&self, path: &Path) -> Result<(), RecoveryRootError> {
        // Resolve on every operation: a missing configured root may have been
        // created since construction. Parent symlinks and existing aliases are
        // resolved without reading any cache metadata, head or archive payload.
        let root = location(&self.configured)?;
        let destination = location(path)?;
        let missing_ancestor = (possible_prefix(&destination, &root)?
            || possible_prefix(&destination, &self.admitted)?)
            && !destination.try_exists()?;
        if possible_prefix(&root, &destination)?
            || possible_prefix(&self.admitted, &destination)?
            || missing_ancestor
        {
            return Err(RecoveryRootError::Reserved(path.into()));
        }
        Ok(())
    }
}

/// Missing names have no filesystem identity. Conservatively reserve ASCII
/// case variants on every platform. Non-ASCII differences in a candidate
/// ancestor are also unresolved without a filesystem-specific case table.
fn possible_prefix(prefix: &Path, path: &Path) -> io::Result<bool> {
    let mut components = path.components();
    let mut left_path = PathBuf::new();
    let mut right_path = PathBuf::new();
    for left in prefix.components() {
        let Some(right) = components.next() else {
            return Ok(false);
        };
        left_path.push(left.as_os_str());
        right_path.push(right.as_os_str());
        let left = left.as_os_str().as_encoded_bytes();
        let right = right.as_os_str().as_encoded_bytes();
        if left == right {
            continue;
        }
        // Canonicalization need not normalize case on every filesystem.
        // Compare existing components by identity; only one existing side
        // proves that the differently named components cannot alias.
        match (left_path.try_exists()?, right_path.try_exists()?) {
            (true, true) => {
                if same_existing_identity(&left_path, &right_path)? {
                    continue;
                }
                return Ok(false);
            }
            (true, false) | (false, true) => return Ok(false),
            (false, false) => {}
        }
        if left.is_ascii() && right.is_ascii() && !left.eq_ignore_ascii_case(right) {
            return Ok(false);
        }
    }
    Ok(true)
}

pub(super) fn same_existing_identity(left: &Path, right: &Path) -> io::Result<bool> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        let left = fs::metadata(left)?;
        let right = fs::metadata(right)?;
        Ok((left.dev(), left.ino()) == (right.dev(), right.ino()))
    }
    #[cfg(windows)]
    {
        same_file::is_same_file(left, right)
    }
    #[cfg(not(any(unix, windows)))]
    {
        let _paths = (left, right);
        Err(io::Error::new(
            io::ErrorKind::Unsupported,
            "cannot establish recovery namespace identity on this platform",
        ))
    }
}

/// Resolve an existing path or its nearest existing ancestor. Missing children
/// remain literal names; dangling symlinks and inaccessible parents fail closed.
fn location(path: &Path) -> io::Result<PathBuf> {
    let mut ancestor = path;
    let mut suffix = Vec::new();
    loop {
        match fs::canonicalize(ancestor) {
            Ok(mut resolved) => {
                for name in suffix.into_iter().rev() {
                    resolved.push(name);
                }
                return Ok(resolved);
            }
            Err(error) if error.kind() == io::ErrorKind::NotFound => {
                match fs::symlink_metadata(ancestor) {
                    Ok(_) => return Err(error),
                    Err(missing) if missing.kind() == io::ErrorKind::NotFound => {}
                    Err(other) => return Err(other),
                }
                let name = ancestor
                    .file_name()
                    .ok_or_else(|| io::Error::other("unresolved path component"))?;
                suffix.push(name);
                ancestor = ancestor
                    .parent()
                    .ok_or_else(|| io::Error::other("path has no existing ancestor"))?;
            }
            Err(error) => return Err(error),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_root_case_variants_reserve_descendants_without_creating_storage() {
        let dir = tempfile::tempdir().unwrap();
        let cache = dir.path().join("native-recovery");
        let root = NativeRecoveryRoot::new(cache.clone()).unwrap();
        for name in ["native-recovery", "NATIVE-RECOVERY"] {
            let destination = dir.path().join(name).join("capture.ptz.zip");
            assert!(matches!(
                root.admit(&destination),
                Err(RecoveryRootError::Reserved(_))
            ));
        }
        root.admit(&dir.path().join("ordinary.ptz.zip")).unwrap();
        assert!(!cache.exists());
        assert!(!dir.path().join("NATIVE-RECOVERY").exists());
    }

    #[test]
    fn existing_root_uses_identity_for_case_variants() {
        let dir = tempfile::tempdir().unwrap();
        let cache = dir.path().join("native-recovery");
        let variant = dir.path().join("NATIVE-RECOVERY");
        let other = dir.path().join("other");
        fs::create_dir(&cache).unwrap();
        fs::create_dir(&other).unwrap();
        assert!(same_existing_identity(&cache, &cache).unwrap());
        assert!(!same_existing_identity(&cache, &other).unwrap());
        let root = NativeRecoveryRoot::new(cache.clone()).unwrap();
        if variant.exists() {
            assert!(same_existing_identity(&cache, &variant).unwrap());
            assert!(matches!(
                root.admit(&variant.join("capture.ptz.zip")),
                Err(RecoveryRootError::Reserved(_))
            ));
        } else {
            fs::create_dir(&variant).unwrap();
            assert!(!same_existing_identity(&cache, &variant).unwrap());
            root.admit(&variant.join("capture.ptz.zip")).unwrap();
        }
    }

    #[test]
    #[cfg(unix)]
    fn existing_alias_prefix_is_compared_by_identity_before_missing_children() {
        let dir = tempfile::tempdir().unwrap();
        let cache = dir.path().join("cache");
        let alias = dir.path().join("alias");
        fs::create_dir(&cache).unwrap();
        std::os::unix::fs::symlink(&cache, &alias).unwrap();
        assert!(same_existing_identity(&cache, &alias).unwrap());
        assert!(possible_prefix(&cache, &alias.join("capture.ptz.zip")).unwrap());
        assert!(possible_prefix(&alias, &cache.join("capture.ptz.zip")).unwrap());
    }
}
