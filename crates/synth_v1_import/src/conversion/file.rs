//! Cold bounded V1 source capture from an already admitted input stream.
use super::source::{
    CaptureError, CaptureLimits, SourceCapture, SourceCaptureBuilder, SourceMemberCount,
    SourceMemberName,
};
use std::io::{self, Read, Seek, SeekFrom};
use synth_project_v2::{
    archive::{ArchiveError, ArchiveLimits, SourceArchiveMembers},
    format::{ArchiveEntryLimit, ByteLength, FormatReadBudget, FormatReadError},
};

#[derive(Debug, Clone, Copy)]
pub struct ImportFileLimits {
    pub capture: CaptureLimits,
    pub zip_metadata: ByteLength,
    pub input_bytes: ByteLength,
}

impl Default for ImportFileLimits {
    fn default() -> Self {
        use crate::conversion::source::{
            JsonPointerBytes, JsonValueCount, SourceNameBytes, SourcePayloadBytes,
        };
        use synth_project_v2::{format::FormatReadLimits, json::CanonicalJsonDepth};
        Self {
            capture: CaptureLimits {
                members: SourceMemberCount::new(1024),
                names: SourceNameBytes::new(256 << 10),
                payload: SourcePayloadBytes::new(64 << 20),
                values: JsonValueCount::new(2_000_000),
                pointers: JsonPointerBytes::new(256 << 20),
                depth: CanonicalJsonDepth::MAX,
                primary: FormatReadLimits::DEFAULT,
            },
            zip_metadata: ByteLength::new(4 << 20),
            input_bytes: ByteLength::new(80 << 20),
        }
    }
}

#[derive(Debug, thiserror::Error)]
pub enum SourceReadError {
    #[error(transparent)]
    Io(#[from] io::Error),
    #[error(transparent)]
    Archive(#[from] ArchiveError),
    #[error(transparent)]
    Read(#[from] FormatReadError),
    #[error(transparent)]
    Capture(#[from] CaptureError),
}

pub fn read_capture(
    file: &mut (impl Read + Seek),
    limits: ImportFileLimits,
) -> Result<SourceCapture, SourceReadError> {
    let length = file.seek(SeekFrom::End(0))?;
    if length > limits.input_bytes.get() {
        return Err(ArchiveError::InputLimit.into());
    }
    file.rewind()?;
    let mut prefix = [0; 2];
    let bundle = if length >= 2 {
        file.read_exact(&mut prefix)?;
        file.rewind()?;
        &prefix == b"PK"
    } else {
        false
    };
    let mut format = limits.capture.primary;
    let payload = u64::try_from(limits.capture.payload.get()).map_err(|_| CaptureError::Budget)?;
    format.total_decoded_bytes = ByteLength::new(format.total_decoded_bytes.get().min(payload));
    if !bundle {
        let json = FormatReadBudget::new(format).read_json(file, ByteLength::new(length))?;
        return Ok(SourceCapture::plain(json.as_bytes(), limits.capture)?);
    }
    format.entries = ArchiveEntryLimit::new(format.entries.get().min(limits.capture.members.get()));
    let members = SourceArchiveMembers::open(
        file,
        ArchiveLimits::new(format, limits.zip_metadata, limits.input_bytes),
    )?;
    let mut builder = SourceCaptureBuilder::bundle(
        SourceMemberCount::new(members.remaining().get()),
        limits.capture,
    )?;
    for member in members {
        let member = member?;
        let label = SourceMemberName::parse(member.name().to_owned())?;
        builder.admit_member(&label, member.payload())?;
    }
    Ok(builder.finish()?)
}
