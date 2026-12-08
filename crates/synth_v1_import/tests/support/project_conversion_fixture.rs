//! Shared canonical candidate and source capture for project conversion controls.
#[path = "../../../synth_project_v2/tests/support/note_rack_fixture.rs"]
mod root;
use std::sync::Arc;
use synth_project_v2::{
    assets::CanonicalAssets,
    authoring::{AllocationAuthority, AllocationBatch},
    document::ProjectCandidate,
    format::FormatReadLimits,
    json::CanonicalJsonDepth,
};
use synth_v1_import::{
    authoring::{
        copy::legacy_modules::library::instruments::{
            LegacyInstrumentCount,
            mixer::{
                LegacyReturnCount, LegacyTrackCount,
                song::{LegacySectionCount, timeline::LegacyPatternCount},
            },
        },
        saved_mod_pool::LegacyModGraphCount,
        saved_note_pool::LegacyNotePoolGraphCount,
    },
    conversion::{project::*, source::*},
};
pub struct Fixture {
    pub capture: Arc<SourceCapture>,
    pub authority: AllocationAuthority,
    pub owners: ReservedProjectOwners,
    pub allocation: AllocationBatch,
    pub candidate: ProjectCandidate,
    pub assets: CanonicalAssets,
}
impl Fixture {
    pub fn new(rows: &str) -> Self {
        let text = format!(r#"{{"file_type":"project","version":"1.1","instruments":{rows}}}"#);
        let capture = Arc::new(
            SourceCapture::plain(
                text.as_bytes(),
                CaptureLimits {
                    members: SourceMemberCount::new(1),
                    names: SourceNameBytes::new(100),
                    payload: SourcePayloadBytes::new(2_000_000),
                    values: JsonValueCount::new(10_000),
                    pointers: JsonPointerBytes::new(1_000_000),
                    depth: CanonicalJsonDepth::MAX,
                    primary: FormatReadLimits::DEFAULT,
                },
            )
            .unwrap(),
        );
        Self::from_capture(capture)
    }
    pub fn from_capture(capture: Arc<SourceCapture>) -> Self {
        let (candidate, assets) = root::fixture();
        let authority = AllocationAuthority::open(candidate.allocation.clone());
        let census = ProjectOwnerCensus::capture(
            capture.primary().clone(),
            ProjectCensusLimits {
                instruments: LegacyInstrumentCount::new(100),
                tracks: LegacyTrackCount::new(0),
                patterns: LegacyPatternCount::new(0),
                returns: LegacyReturnCount::new(0),
                sections: LegacySectionCount::new(0),
                note_graphs: LegacyNotePoolGraphCount::new(0),
                mod_graphs: LegacyModGraphCount::new(0),
                total: ProjectOwnerCount::new(100),
            },
        )
        .unwrap();
        let (owners, allocation) = reserve_project_owners(census, authority.begin(), &authority)
            .unwrap()
            .into_parts();
        Self {
            capture,
            authority,
            owners,
            allocation,
            candidate,
            assets,
        }
    }
}
#[path = "project_instrument_fixture.rs"]
mod native_instrument;
pub use native_instrument::instrument;
