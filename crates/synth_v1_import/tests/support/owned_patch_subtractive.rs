//! Whole-file playback through the native development compiler and the V3 envelope.
use super::*;
use crate::conversion_limits;
use std::sync::Arc;
use synth_project_v2::{
    assets::CanonicalAssets,
    format::{DecodedEnvelope, FormatReadLimits, PublicationId, encode_envelope},
    identity::ProjectNamespace,
    json::CanonicalJsonDepth,
    values::ProjectSeed,
};
use synth_v1_import::conversion::{
    catalogue::Catalogue, project::prepare_project_conversion, source::*,
};

pub(super) fn convert_corpus_source(
    bytes: &[u8],
    payload: SourcePayloadBytes,
) -> synth_v1_import::conversion::project::ValidatedProjectConversion {
    let source = SourceCapture::plain(
        bytes,
        CaptureLimits {
            members: SourceMemberCount::new(1),
            names: SourceNameBytes::new(100),
            payload,
            values: JsonValueCount::new(1000),
            pointers: JsonPointerBytes::new(100_000),
            depth: CanonicalJsonDepth::MAX,
            primary: FormatReadLimits::DEFAULT,
        },
    )
    .unwrap();
    let converted = prepare_project_conversion(
        Arc::new(source),
        ProjectNamespace::from_bytes([17; 16]),
        Arc::new(Catalogue::builtin().unwrap()),
        conversion_limits::limits(),
    )
    .unwrap()
    .validate()
    .unwrap();
    converted
        .report()
        .verify_candidate(converted.document())
        .unwrap();
    converted
}

fn comparison_candidate() -> ProjectCandidate {
    let converted = convert_corpus_source(
        include_bytes!("../../../../corpus/v2-reference/projects/subtractive-voice.ptz"),
        SourcePayloadBytes::new(8192),
    );
    let mut candidate = converted.document().candidate();
    assert_eq!(candidate.seed, None);
    candidate.seed = Some(ProjectSeed::new(42));
    candidate
}

#[test]
fn converted_subtractive_voice_renders_four_notes_and_survives_native_reopen() {
    let assets = CanonicalAssets::default();
    let playable = comparison_candidate().validate(&assets).unwrap();
    let encoded = encode_envelope(
        &playable,
        &assets,
        PublicationId::from([8; 32]),
        FormatReadLimits::DEFAULT,
    )
    .unwrap();
    let reopened = DecodedEnvelope::decode(&encoded, FormatReadLimits::DEFAULT)
        .unwrap()
        .validate(&assets)
        .unwrap();
    let render_song = |document: &synth_project_v2::document::ProjectDocument| {
        let snapshot = capture(document.candidate(), assets.clone());
        let [synth_project_v2::timeline::Placement::Pattern(placement)] =
            document.data().placements.as_slice()
        else {
            panic!("single pattern placement")
        };
        let request = PlacementSourceRequest::new(
            placement.id,
            PlacementPass::new(0),
            TransportPass::new(0),
            SongTick::new(3840),
        );
        let program = owned_patch::compile(
            &snapshot,
            &[request],
            profile(),
            limits(),
            MixPolicy::V1Saturation,
        )
        .unwrap();
        #[cfg(feature = "mixed-source-rehearsal")]
        {
            use synth_engine_v2::quantities::HeldNoteCount;
            let split = owned_patch::MixedVoiceSplit::new(
                HeldNoteCount::measured(4),
                HeldNoteCount::measured(4),
            )
            .unwrap();
            assert!(matches!(
                owned_patch::compile_mixed(
                    &snapshot,
                    &[request],
                    profile(),
                    limits(),
                    MixPolicy::V1Saturation,
                    split
                ),
                Err(owned_patch::Fault::Unsupported {
                    field: "allocation/stealing policy",
                    ..
                })
            ));
        }
        assert_eq!(
            program.plan().stealing(),
            synth_engine_v2::ir::StealingPolicy::Oldest {
                fade: FrameCount::new(128)
            }
        );
        assert_eq!(program.notes().stream().events().len(), 8);
        let audio = render(&program, 132_300 + QUANTUM_FRAMES as usize);
        for note in audio[..88_200 * 2].as_chunks::<{ 22_050 * 2 }>().0 {
            assert!(note[8820..17640].iter().any(|s| s.abs() > 0.01));
        }
        audio.into_iter().map(f32::to_bits).collect::<Vec<_>>()
    };
    assert_eq!(render_song(&playable), render_song(&reopened));
}

#[test]
fn a_third_held_note_takes_the_oldest_of_two_native_voices() {
    let mut candidate = comparison_candidate();
    candidate.instruments[0].performance.max_voices = 2.try_into().unwrap();
    let notes = &mut candidate.patterns[0].notes;
    for (note, start) in notes.iter_mut().zip([0, 120, 240]) {
        note.start = ClipTick::new(start);
        note.duration = Some(TickSpan::new(480));
    }
    let play = |data: &ProjectCandidate| {
        let snapshot = capture(data.clone(), CanonicalAssets::default());
        let placement = &snapshot.document().data().placements[0];
        let synth_project_v2::timeline::Placement::Pattern(placed) = placement else {
            panic!("pattern placement")
        };
        let request = PlacementSourceRequest::new(
            placed.id,
            PlacementPass::new(0),
            TransportPass::new(0),
            SongTick::new(3840),
        );
        let program = owned_patch::compile(
            &snapshot,
            &[request],
            profile(),
            limits(),
            MixPolicy::V1Saturation,
        )
        .unwrap();
        render(&program, 32_768)
    };
    let baseline = play(&candidate);
    // Both releases stay after the third attack and its 128-frame fade.
    candidate.patterns[0].notes[0].duration = Some(TickSpan::new(800));
    assert_eq!(
        baseline,
        play(&candidate),
        "the stolen note's release is inert"
    );
    candidate.patterns[0].notes[1].duration = Some(TickSpan::new(800));
    assert_ne!(baseline, play(&candidate), "the second voice is still held");
    candidate.patterns[0].notes[1].duration = Some(TickSpan::new(480));
    candidate.patterns[0].notes[2].pitch = synth_core_v2::MidiNote::A4;
    assert_ne!(baseline, play(&candidate), "the incoming note sounds");
}

#[test]
fn native_envelope_edit_reopens_and_reaches_the_prepared_voice_in_seconds() {
    use synth_project_v2::authoring::parameter_fields::FieldChange;
    use synth_project_v2::format::{
        DecodedEnvelope, FormatReadLimits, PublicationId, encode_envelope,
    };
    for seconds in [12.5, 0.125] {
        let mut candidate = comparison_candidate();
        let assets = CanonicalAssets::default();
        let node = candidate.instruments[0]
            .patch
            .graph
            .nodes
            .iter_mut()
            .find(|node| matches!(node.definition, NodeDefinition::Envelope(_)))
            .unwrap();
        FieldChange::new("/attack", &seconds.to_string())
            .unwrap()
            .apply(&mut node.definition)
            .unwrap();
        let document = candidate.validate(&assets).unwrap();
        let saved = encode_envelope(
            &document,
            &assets,
            PublicationId::from([9; 32]),
            FormatReadLimits::DEFAULT,
        )
        .unwrap();
        let reopened = DecodedEnvelope::decode(&saved, FormatReadLimits::DEFAULT)
            .unwrap()
            .validate(&assets)
            .unwrap();
        let snapshot = capture(reopened.candidate(), assets);
        let synth_project_v2::timeline::Placement::Pattern(placed) =
            &snapshot.document().data().placements[0]
        else {
            panic!("expected a pattern")
        };
        let request = PlacementSourceRequest::new(
            placed.id,
            PlacementPass::new(0),
            TransportPass::new(0),
            SongTick::new(3840),
        );
        let program = owned_patch::compile(
            &snapshot,
            &[request],
            profile(),
            limits(),
            MixPolicy::FloatHeadroom,
        )
        .unwrap();
        assert!(program.plan().prepared_nodes().iter().any(|node| matches!(
            node, synth_engine_v2::node::kernels::PreparedNode::Envelope {attack,rate,..}
            if attack.as_f32() == seconds && *rate == 44100.0
        )));
    }
}
