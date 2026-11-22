//! Native half of scripts/compare_native_corpus.py. Inputs are bounded corpus fixtures.
use super::*;
use std::{fs, path::Path};
use synth_engine_v2::schedule::exact::ExactCompiledPayload;
use synth_project_v2::{
    document::ProjectDocument,
    format::{DecodedEnvelope, FormatReadLimits, PublicationId, encode_envelope},
    values::ProjectSeed,
};

fn compare_case(dir: &Path) {
    let receipt: serde_json::Value =
        serde_json::from_slice(&fs::read(dir.join("v1.json")).unwrap()).unwrap();
    let audio = &receipt["audio"];
    assert_eq!(audio["sample_rate"], 44_100);
    assert_eq!(audio["channels"], 2);
    let frames = usize::try_from(audio["frames"].as_u64().unwrap()).unwrap();
    let stop = SongTick::new(audio["end_tick"].as_u64().unwrap());
    let converted = subtractive::convert_corpus_source(
        &fs::read(dir.join("source.ptz")).unwrap(),
        synth_project_v2::conversion::source::SourcePayloadBytes::new(32768),
    );
    fs::write(
        dir.join("conversion.json"),
        converted.report().export_json(),
    )
    .unwrap();
    let assets = converted.assets();
    assert_eq!(assets.iter().count(), 0);
    fs::write(
        dir.join("converted-v3.ptz"),
        encode_envelope(
            converted.document(),
            assets,
            PublicationId::generate().unwrap(),
            FormatReadLimits::DEFAULT,
        )
        .unwrap(),
    )
    .unwrap();
    let mut candidate = converted.document().candidate();
    assert!(candidate.seed.is_none());
    candidate.seed = Some(ProjectSeed::new(42));
    let playable = candidate.validate(assets).unwrap();
    let native = dir.join("comparison-v3.ptz");
    fs::write(
        &native,
        encode_envelope(
            &playable,
            assets,
            PublicationId::generate().unwrap(),
            FormatReadLimits::DEFAULT,
        )
        .unwrap(),
    )
    .unwrap();
    let reopened = DecodedEnvelope::decode(
        &fs::read_to_string(native).unwrap(),
        FormatReadLimits::DEFAULT,
    )
    .unwrap()
    .validate(assets)
    .unwrap();
    assert_eq!(playable, reopened);
    let compile = |doc: &ProjectDocument| {
        let snapshot = capture(doc.candidate(), assets.clone());
        let [synth_project_v2::timeline::Placement::Pattern(placed)] =
            doc.data().placements.as_slice()
        else {
            panic!("one corpus placement")
        };
        let request = PlacementSourceRequest::new(
            placed.id,
            PlacementPass::new(0),
            TransportPass::new(0),
            stop,
        );
        owned_patch::compile(
            &snapshot,
            &[request],
            profile(),
            limits(),
            MixPolicy::V1Saturation,
        )
    };
    let program = match compile(&playable) {
        Ok(program) => program,
        Err(fault) => {
            fs::write(dir.join("refusal.txt"), fault.to_string()).unwrap();
            return;
        }
    };
    write_schedule(dir, &program);
    let count = frames + QUANTUM_FRAMES as usize;
    let pcm = render(&program, count);
    let again = render(&compile(&reopened).unwrap(), count);
    assert_eq!(pcm.len(), frames * 2);
    assert_eq!(again.len(), pcm.len());
    assert!(
        pcm.iter()
            .zip(&again)
            .all(|(a, b)| a.is_finite() && a.to_bits() == b.to_bits())
    );
    let mut output = hound::WavWriter::create(
        dir.join("v2.wav"),
        hound::WavSpec {
            channels: 2,
            sample_rate: 44_100,
            bits_per_sample: 32,
            sample_format: hound::SampleFormat::Float,
        },
    )
    .unwrap();
    for sample in pcm {
        output.write_sample(sample).unwrap();
    }
    output.finalize().unwrap();
}

fn write_schedule(dir: &Path, program: &owned_patch::NativeProgram) {
    let events: Vec<_> = program
        .notes()
        .stream()
        .events()
        .iter()
        .map(|event| {
            let (kind, key) = match event.payload() {
                ExactCompiledPayload::NoteOn { key, .. } => ("on", key),
                ExactCompiledPayload::NoteOff { key, .. } => ("off", key),
                other => panic!("unexpected corpus event {other:?}"),
            };
            json!({"kind":kind, "key":key.as_u8(), "frame":event.position().as_u64()})
        })
        .collect();
    let (mut control, _renderer) = StreamControl::open_shared(
        std::sync::Arc::clone(program.shared_plan()),
        StreamAnchor::new(SampleTime::ZERO, PlanPosition::ZERO),
    )
    .unwrap();
    let scheduler =
        CompiledEventScheduler::prepare_exact(&mut control, program.notes().stream()).unwrap();
    let routes: Vec<_> = program.modulations().iter().map(|route| {
        let authored = |node| program.authored().iter().find(|(_, core)| **core == node).unwrap().0.as_u64();
        let ir = route.ir();
        assert_eq!(ir.target().1, synth_engine_v2::ir::parameters::FILTER_CUTOFF);
        json!({"slot_index":route.identity().position().as_u8(), "source_node":authored(ir.source().0), "target_node":authored(ir.target().0), "parameter":"cutoff", "semitones":ir.depth().amount()})
    }).collect();
    fs::write(
        dir.join("schedule.json"),
        serde_json::to_vec_pretty(
            &json!({"voice_instances":program.plan().voice_instances().get(),"events":events,"routes":routes,"released_after_steal":scheduler.released_after_steal()}),
        )
        .unwrap(),
    )
    .unwrap();
}

#[test]
#[ignore = "run via python3 scripts/compare_native_corpus.py"]
fn render_native_corpus_comparison() {
    let root = std::path::PathBuf::from(std::env::var_os("PERTYLIZER_COMPARISON_DIR").unwrap());
    let cases: Vec<String> =
        serde_json::from_slice(&fs::read(root.join("cases.json")).unwrap()).unwrap();
    for name in cases {
        compare_case(&root.join(name));
    }
}
