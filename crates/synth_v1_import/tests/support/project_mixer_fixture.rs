//! Canonical unpublished mixer owners for conversion component controls.
#[path = "../../../synth_project_v2/tests/support/note_rack_fixture.rs"]
mod root;
use serde_json::Value;
use std::sync::Arc;
use synth_project_v2::{
    assets::CanonicalAssets,
    authoring::{AllocationAuthority, AllocationBatch},
    document::{
        InstrumentTrack, ProjectCandidate, ProjectDocument, ReturnBus, Track, TrackMetadata,
        TrackPerformanceMix,
    },
    format::FormatReadLimits,
    graph::GraphDefinition,
    identity::BusId,
    json::CanonicalJsonDepth,
    sampling::UnitValue,
    values::{Pan, ProjectColor},
};
use synth_v1_import::{
    authoring::{
        copy::legacy_modules::library::instruments::{
            LegacyInstrumentCount,
            mixer::{
                LegacyReturnCount, LegacyReturnKey, LegacyTrackCount, LegacyTrackKey,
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
    pub allocation: AllocationBatch,
    pub owners: ReservedProjectOwners,
    pub candidate: ProjectCandidate,
    pub assets: CanonicalAssets,
}
pub fn metadata() -> TrackMetadata {
    TrackMetadata {
        name: "Owner".into(),
        description: String::new(),
        color: ProjectColor::new([1, 2, 3, 255]),
    }
}
fn mix() -> TrackPerformanceMix {
    TrackPerformanceMix {
        volume: UnitValue::try_from(1.0).unwrap(),
        pan: Pan::CENTER,
        mute: false,
    }
}
impl Fixture {
    pub fn new(input: Value, tracks: &[u16], returns: &[u16]) -> Self {
        Self::from_text(&input.to_string(), tracks, returns)
    }
    pub fn from_text(input: &str, tracks: &[u16], returns: &[u16]) -> Self {
        let capture = Arc::new(
            SourceCapture::plain(
                input.as_bytes(),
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
        Self::from_capture(capture, tracks, returns)
    }
    pub fn from_capture(capture: Arc<SourceCapture>, tracks: &[u16], returns: &[u16]) -> Self {
        let (mut candidate, assets) = root::fixture();
        candidate.tracks.clear();
        candidate.placements.clear();
        let authority = AllocationAuthority::open(candidate.allocation.clone());
        let census = ProjectOwnerCensus::capture(
            capture.primary().clone(),
            ProjectCensusLimits {
                instruments: LegacyInstrumentCount::new(100),
                tracks: LegacyTrackCount::new(100),
                patterns: LegacyPatternCount::new(100),
                returns: LegacyReturnCount::new(100),
                sections: LegacySectionCount::new(100),
                note_graphs: LegacyNotePoolGraphCount::new(100),
                mod_graphs: LegacyModGraphCount::new(100),
                total: ProjectOwnerCount::new(100),
            },
        )
        .unwrap();
        let (owners, allocation) = reserve_project_owners(census, authority.begin(), &authority)
            .unwrap()
            .into_parts();
        for id in tracks {
            let ReservedOwnerResolution::Reserved(ReservedProjectOwner::Track(id)) = owners
                .resolve(
                    capture.primary(),
                    &allocation,
                    &authority,
                    ProjectOwnerKey::Track(LegacyTrackKey::new(*id)),
                )
                .unwrap()
            else {
                panic!("track")
            };
            candidate.tracks.push(Track::Instrument(InstrumentTrack {
                id: *id,
                metadata: metadata(),
                instrument: None,
                mix: mix(),
                sends: Vec::new(),
                automation: Vec::new(),
            }));
        }
        for id in returns {
            let ReservedOwnerResolution::Reserved(ReservedProjectOwner::ReturnBus(owner)) = owners
                .resolve(
                    capture.primary(),
                    &allocation,
                    &authority,
                    ProjectOwnerKey::ReturnBus(LegacyReturnKey::new(*id)),
                )
                .unwrap()
            else {
                panic!("return")
            };
            candidate.returns.push(ReturnBus {
                id: owner.bus(),
                metadata: metadata(),
                mix: mix(),
                effects: GraphDefinition {
                    id: owner.effects(),
                    nodes: Vec::new(),
                    edges: Vec::new(),
                    output: None,
                },
                effect_order: Vec::new(),
                sends: Vec::new(),
            });
        }
        Self {
            capture,
            authority,
            allocation,
            owners,
            candidate,
            assets,
        }
    }
    pub fn native(&self) -> ProjectDocument {
        let mut data = self.candidate.clone();
        data.allocation = self.allocation.candidate_snapshot(&self.authority).unwrap();
        data.validate(&self.assets).unwrap()
    }
    pub fn bus(&self, id: u16) -> BusId {
        let ReservedOwnerResolution::Reserved(ReservedProjectOwner::ReturnBus(bus)) = self
            .owners
            .resolve(
                self.capture.primary(),
                &self.allocation,
                &self.authority,
                ProjectOwnerKey::ReturnBus(LegacyReturnKey::new(id)),
            )
            .unwrap()
        else {
            panic!("bus")
        };
        bus.bus()
    }
}
