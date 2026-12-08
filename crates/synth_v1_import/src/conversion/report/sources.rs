//! Version 3 source coordinates and streamed inventory headers.
use super::{Normalization, ReportAction, ReportError, ReportOwner, ReportVersion};
use crate::conversion::source::{SourceCapture, SourceCoordinate, SourceMemberKind};
use serde::{Serialize, ser::SerializeSeq};
use std::sync::Arc;

pub(super) struct SourceMembers(pub Arc<SourceCapture>);
impl Serialize for SourceMembers {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        #[derive(Serialize)]
        struct Member<'a> {
            name: &'a str,
            ordinal: usize,
            kind: &'static str,
            bytes: usize,
            sha256: String,
        }
        let mut sequence = serializer.serialize_seq(None)?;
        for member in self.0.members() {
            sequence.serialize_element(&Member {
                name: member.name().as_str(),
                ordinal: member.ordinal().get(),
                kind: match member.kind() {
                    SourceMemberKind::Json => "json",
                    SourceMemberKind::Blob => "blob",
                    SourceMemberKind::Directory => "directory",
                },
                bytes: member.bytes().len(),
                sha256: member.digest().hex(),
            })?;
        }
        sequence.end()
    }
}
pub(super) fn validate(
    coordinate: &SourceCoordinate,
    action: &ReportAction,
    profile: ReportVersion,
) -> Result<(), ReportError> {
    // V4's ignored/shadowed reasons require an existing JSON source value.
    if matches!(
        action,
        ReportAction::Omitted {
            reason: super::Omission::SourceIgnored | super::Omission::SourceShadowed
        }
    ) && !coordinate
        .capture()
        .member(coordinate.member())
        .is_some_and(|member| {
            member.kind() == SourceMemberKind::Json && member.value(coordinate.pointer()).is_some()
        })
    {
        return Err(ReportError::Source);
    }
    if matches!(action, ReportAction::DecodedSample { .. })
        && !coordinate
            .capture()
            .member(coordinate.member())
            .is_some_and(|member| member.kind() == SourceMemberKind::Blob)
    {
        return Err(ReportError::Source);
    }
    match coordinate.capture().member(coordinate.member()) {
        Some(member) if member.kind() != SourceMemberKind::Json => {
            if !matches!(
                action,
                ReportAction::Omitted { .. }
                    | ReportAction::Unqualified { .. }
                    | ReportAction::DecodedSample { .. }
                    | ReportAction::Captured { .. }
            ) {
                return Err(ReportError::Source);
            }
        }
        None => {
            if !matches!(
                action,
                ReportAction::Omitted { .. }
                    | ReportAction::Normalized {
                        reason: Normalization::SourceDefault
                            | Normalization::NativeDefault
                            | Normalization::NativeAbsence,
                        ..
                    }
            ) {
                return Err(ReportError::Source);
            }
        }
        Some(member) if member.value(coordinate.pointer()).is_none() => {
            validate_json_presence(false, action, profile)?;
        }
        Some(_) => {}
    }
    Ok(())
}
pub(super) fn same_coordinate(left: &SourceCoordinate, right: &SourceCoordinate) -> bool {
    left.belongs_to(right.capture())
        && left.member() == right.member()
        && left.pointer() == right.pointer()
}
/// The caller first admits an existing value or a missing field of an existing
/// object, as SourceCapture::coordinate does for JSON members.
pub(super) fn validate_json_presence(
    present: bool,
    action: &ReportAction,
    profile: ReportVersion,
) -> Result<(), ReportError> {
    let version = profile.number();
    if matches!(action, ReportAction::Captured { evidence } if evidence.default_reference()) {
        return Ok(());
    }
    if present {
        return Ok(());
    }
    if version >= 5
        && matches!(action, ReportAction::SamplerResource { evidence } if evidence.default_route())
    {
        return Ok(());
    }
    if version >= 4
        && matches!(
            action,
            ReportAction::Normalized {
                reason: Normalization::SourceRepair,
                ..
            }
        )
    {
        return Ok(());
    }
    if matches!(
        action,
        ReportAction::Normalized {
            reason: Normalization::SourceDefault
                | Normalization::NativeDefault
                | Normalization::NativeAbsence,
            ..
        }
    ) {
        return Ok(());
    }
    Err(ReportError::Source)
}
pub(super) type CapabilitySource = (ReportOwner, super::CapabilityId);
