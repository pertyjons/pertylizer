//! Opens, imports, saves and exports a song.
use super::*;

pub(crate) fn load() -> Result<ValidatedProjectConversion, Error> {
    let capture = SourceCapture::plain(
        include_bytes!("../../../../assets/examples/projects/Escape from Stockholm.ptz"),
        CaptureLimits {
            members: SourceMemberCount::new(1),
            names: SourceNameBytes::new(4096),
            payload: SourcePayloadBytes::new(16 << 20),
            values: JsonValueCount::new(2_000_000),
            pointers: JsonPointerBytes::new(256 << 20),
            depth: CanonicalJsonDepth::MAX,
            primary: FormatReadLimits::DEFAULT,
        },
    )?;
    let limits = synth_v1_import::conversion::limits::project_import_limits();
    Ok(prepare_project_conversion(
        Arc::new(capture),
        ProjectNamespace::from_bytes(*b"Studio Stockholm"),
        Arc::new(Catalogue::builtin()?),
        limits,
    )?
    .validate()?)
}

pub(crate) fn write_conversion_report(path: &Path, report: &ConversionReport) -> Result<(), Error> {
    use std::io::Write;
    match atomic::write_new_durable_with(path, |file| -> Result<(), Error> {
        Ok(file.write_all(report.export_json().as_bytes())?)
    })? {
        DurableWriteOutcome::Durable(()) => {}
        DurableWriteOutcome::ReplacedWithoutDurability { error, .. } => return Err(error.into()),
    }
    Ok(())
}

#[must_use]
pub(crate) enum SaveOutcome {
    Durable,
    Cleanup(String),
    Unconfirmed(std::io::Error),
}

impl Song {
    pub fn open() -> Result<Self, Error> {
        let mut bytes = std::io::Cursor::new(include_bytes!(
            "../../../../assets/examples/native-projects/Escape from Stockholm.ptz.zip"
        ));
        Self::from_native(archive::decode(&mut bytes, ArchiveLimits::DEFAULT)?)
    }

    pub fn import_v1(path: &Path) -> Result<Self, Error> {
        Self::from_document(crate::document::Workspace::new()?.initial_import(path)?)
    }

    #[cfg(test)]
    pub fn import_in(path: &Path, workspace: &crate::document::Workspace) -> Result<Self, Error> {
        Self::from_document(workspace.import(path)?)
    }

    pub fn from_document(core: crate::document::Document) -> Result<Self, Error> {
        Ok(Self {
            import_report: core.report()?,
            case: None,
            core,
            bindings: Default::default(),
            history_warning: None,
            dial_preview: None,
            rejected: None,
            followers: Default::default(),
            note_drafts: Default::default(),
        })
    }

    pub fn open_native(path: &Path) -> Result<Self, Error> {
        Self::open_in(path, &crate::document::Workspace::new()?)
    }

    pub fn open_in(path: &Path, workspace: &crate::document::Workspace) -> Result<Self, Error> {
        Self::from_document(workspace.open(path)?)
    }

    fn from_native(archive: DecodedArchive) -> Result<Self, Error> {
        let DecodedArchive::Native {
            document, assets, ..
        } = archive
        else {
            return Err("Legacy project requires explicit V1 conversion".into());
        };
        let core = crate::document::open_core(document.into_candidate(), assets)?;
        Ok(Self {
            bindings: Default::default(),
            history_warning: None,
            dial_preview: None,
            rejected: None,
            followers: Default::default(),
            note_drafts: Default::default(),
            import_report: None,
            case: None,
            core,
        })
    }

    pub fn has_unsaved_changes(&self) -> Result<bool, Error> {
        Ok(self.core.observed()?.dirty != DirtyState::Clean)
    }

    pub fn write_report(&self, path: &Path) -> Result<(), Error> {
        self.core.export_report(path)
    }

    pub fn export_portable(
        &self,
        path: &Path,
        expected: ExpectedRevision,
        policy: synth_project_v2::sampling::SourceProvenancePolicy,
    ) -> Result<Vec<synth_project_v2::sampling::ProvenanceRedaction>, Error> {
        let path = SavePath::try_from(std::path::absolute(path)?)?;
        let publication = self
            .core
            .save(expected, SaveIntent::ExportPortable(path, policy))?;
        Ok(publication.redactions)
    }

    pub fn save_native(&self, path: &Path) -> Result<SaveOutcome, Error> {
        use synth_native_files::native_project::{NativeFileError, NativeServiceError};
        let destination = std::path::absolute(path)?;
        let intent = if self.core.active_path()?.as_ref() == Some(&destination) {
            SaveIntent::Save
        } else {
            SaveIntent::SaveAs(SavePath::try_from(destination)?)
        };
        match self
            .core
            .save(self.core.snapshot().revision().expected(), intent)
        {
            Ok(publication) => {
                if publication.cleanup.is_empty() {
                    Ok(SaveOutcome::Durable)
                } else {
                    Ok(SaveOutcome::Cleanup(format!("{:?}", publication.cleanup)))
                }
            }
            Err(error) => match *error {
                NativeServiceError::Publication(failure) => match failure.cause {
                    SaveError::ReplacedWithoutDurability {
                        source: NativeFileError::Durability(error),
                        ..
                    } => Ok(SaveOutcome::Unconfirmed(error.source)),
                    other => Err(other.into()),
                },
                other => Err(other.into()),
            },
        }
    }
}
