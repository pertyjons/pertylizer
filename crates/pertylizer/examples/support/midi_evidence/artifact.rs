//! Canonical writer for the MIDI observation artifact.
//!
//! Each line is one JSON object with recursively sorted keys and no spaces.
//! The footer carries line counts and the SHA-256 of every preceding byte, so
//! a truncated or interrupted file cannot validate. Files are created with
//! `create_new`: an existing file is never overwritten, and write, flush and
//! sync failures propagate.

use std::{fs::OpenOptions, io::Write, path::Path};

use serde_json::Value;
use sha2::{Digest, Sha256};
use thiserror::Error;

use super::model::{
    CallbackLine, Footer, FooterBody, Header, Line, QueryLine, Sha256Digest, Tally,
};

pub(crate) const MAX_LINE_BYTES: usize = 8_192;
pub(crate) const MAX_ARTIFACT_BYTES: usize = 128 * 1024 * 1024;

#[derive(Debug, Error)]
pub(crate) enum ArtifactError {
    #[error("artifact serialization failed: {0}")]
    Serialize(#[from] serde_json::Error),
    #[error("artifact contains a non-integer number")]
    NonInteger,
    #[error("{kind} records are not strictly increasing by sequence")]
    Order { kind: &'static str },
    #[error("a canonical line exceeds {MAX_LINE_BYTES} bytes")]
    LineTooLong,
    #[error("the artifact exceeds {MAX_ARTIFACT_BYTES} bytes")]
    TooLarge,
    #[error("record count does not fit the schema")]
    Count,
    #[error("artifact I/O failed: {0}")]
    Io(#[from] std::io::Error),
}

/// Everything known at the end of one run.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Artifact {
    pub(crate) header: Header,
    pub(crate) callbacks: Vec<CallbackLine>,
    pub(crate) queries: Vec<QueryLine>,
    pub(crate) end: FooterBody,
}

fn write_canonical(value: &Value, out: &mut String) -> Result<(), ArtifactError> {
    match value {
        Value::Null => out.push_str("null"),
        Value::Bool(flag) => out.push_str(if *flag { "true" } else { "false" }),
        Value::Number(number) => {
            if !(number.is_u64() || number.is_i64()) {
                return Err(ArtifactError::NonInteger);
            }
            out.push_str(&number.to_string());
        }
        Value::String(text) => out.push_str(&serde_json::to_string(text)?),
        Value::Array(items) => {
            out.push('[');
            for (index, item) in items.iter().enumerate() {
                if index > 0 {
                    out.push(',');
                }
                write_canonical(item, out)?;
            }
            out.push(']');
        }
        Value::Object(map) => {
            let mut keys: Vec<&String> = map.keys().collect();
            keys.sort_unstable();
            out.push('{');
            for (index, key) in keys.into_iter().enumerate() {
                if index > 0 {
                    out.push(',');
                }
                out.push_str(&serde_json::to_string(key)?);
                out.push(':');
                if let Some(item) = map.get(key) {
                    write_canonical(item, out)?;
                }
            }
            out.push('}');
        }
    }
    Ok(())
}

pub(crate) fn canonical_line(line: &Line) -> Result<String, ArtifactError> {
    let value = serde_json::to_value(line)?;
    let mut text = String::new();
    write_canonical(&value, &mut text)?;
    if text.len() + 1 > MAX_LINE_BYTES {
        return Err(ArtifactError::LineTooLong);
    }
    text.push('\n');
    Ok(text)
}

fn strictly_increasing(values: impl Iterator<Item = u64>) -> bool {
    let mut previous = None;
    for value in values {
        if previous.is_some_and(|last| value <= last) {
            return false;
        }
        previous = Some(value);
    }
    true
}

fn tally(count: usize) -> Result<Tally, ArtifactError> {
    u64::try_from(count)
        .map(Tally::new)
        .map_err(|_| ArtifactError::Count)
}

/// Renders the deterministic bytes of one artifact.
pub(crate) fn render(artifact: &Artifact) -> Result<Vec<u8>, ArtifactError> {
    if !strictly_increasing(
        artifact
            .callbacks
            .iter()
            .map(|record| record.sequence.get()),
    ) {
        return Err(ArtifactError::Order { kind: "callback" });
    }
    if !strictly_increasing(artifact.queries.iter().map(|record| record.sequence.get())) {
        return Err(ArtifactError::Order { kind: "query" });
    }
    let mut bytes = Vec::new();
    let mut digest = Sha256::new();
    let mut lines = 0_usize;
    let mut emit = |line: &Line, bytes: &mut Vec<u8>| -> Result<(), ArtifactError> {
        let text = canonical_line(line)?;
        digest.update(text.as_bytes());
        bytes.extend_from_slice(text.as_bytes());
        lines += 1;
        if bytes.len() > MAX_ARTIFACT_BYTES {
            return Err(ArtifactError::TooLarge);
        }
        Ok(())
    };
    emit(&Line::Header(Box::new(artifact.header.clone())), &mut bytes)?;
    for record in &artifact.callbacks {
        emit(&Line::Callback(*record), &mut bytes)?;
    }
    for record in &artifact.queries {
        emit(&Line::QueueQuery(*record), &mut bytes)?;
    }
    let footer = Footer {
        end: artifact.end.clone(),
        callback_records: tally(artifact.callbacks.len())?,
        query_records: tally(artifact.queries.len())?,
        lines_before_footer: tally(lines)?,
        sha256_before_footer: Sha256Digest::from_bytes(digest.finalize().into()),
    };
    let text = canonical_line(&Line::Footer(Box::new(footer)))?;
    bytes.extend_from_slice(text.as_bytes());
    if bytes.len() > MAX_ARTIFACT_BYTES {
        return Err(ArtifactError::TooLarge);
    }
    Ok(bytes)
}

/// Writes all bytes and flushes; any failure propagates to the caller.
pub(crate) fn write_all_to(mut sink: impl Write, bytes: &[u8]) -> Result<(), ArtifactError> {
    sink.write_all(bytes)?;
    sink.flush()?;
    Ok(())
}

/// Creates a new file, never replacing an existing one, and syncs it.
pub(crate) fn write_new(path: &Path, bytes: &[u8]) -> Result<(), ArtifactError> {
    let mut file = OpenOptions::new().write(true).create_new(true).open(path)?;
    write_all_to(&mut file, bytes)?;
    file.sync_all()?;
    Ok(())
}
