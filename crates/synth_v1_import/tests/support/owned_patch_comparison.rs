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
        synth_v1_import::conversion::source::SourcePayloadBytes::new(32768),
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
        let requests: Vec<_> = doc
            .data()
            .placements
            .iter()
            .map(|placement| {
                PlacementSourceRequest::new(
                    placement.id(),
                    PlacementPass::new(0),
                    TransportPass::new(0),
                    stop,
                )
            })
            .collect();
        owned_patch::compile(
            &snapshot,
            &requests,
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
    if dir.ends_with("phase-shifted") || dir.ends_with("phase-zero") {
        let partitions: [&[usize]; 3] = [&[256], &[64], &[1, 37, 128, 255, 13]];
        for sizes in partitions {
            let varied = render_partitioned(&program, count, profile(), sizes);
            assert_eq!(varied.len(), pcm.len());
            assert!(
                varied
                    .iter()
                    .zip(&pcm)
                    .all(|(a, b)| a.to_bits() == b.to_bits())
            );
        }
        fs::write(
            dir.join("partitions.json"),
            serde_json::to_vec(&partitions).unwrap(),
        )
        .unwrap();
    }
    if dir.ends_with("instrument-inserts") {
        let [edited, undone] = edit_and_undo(dir, &playable, assets);
        for (label, verified) in [("edited", edited), ("undone", undone)] {
            let path = dir.join(format!("{label}.ptz"));
            fs::write(
                &path,
                encode_envelope(
                    &verified,
                    assets,
                    PublicationId::generate().unwrap(),
                    FormatReadLimits::DEFAULT,
                )
                .unwrap(),
            )
            .unwrap();
            let saved = DecodedEnvelope::decode(
                &fs::read_to_string(path).unwrap(),
                FormatReadLimits::DEFAULT,
            )
            .unwrap()
            .validate(assets)
            .unwrap();
            assert_eq!(saved, verified);
            let audio = render(&compile(&verified).unwrap(), count);
            let replay = render(&compile(&saved).unwrap(), count);
            assert_eq!(audio.len(), replay.len());
            assert!(
                audio
                    .iter()
                    .zip(&replay)
                    .all(|(a, b)| a.to_bits() == b.to_bits())
            );
            save_wav(&dir.join(format!("{label}.wav")), audio);
        }
    }
    save_wav(&dir.join("v2.wav"), pcm);
}

fn edit_and_undo(
    dir: &Path,
    playable: &ProjectDocument,
    assets: &synth_project_v2::assets::CanonicalAssets,
) -> [ProjectDocument; 2] {
    use synth_project_v2::authoring::{
        application::ApplicationReservation,
        operations::{AtomicEdit, GraphEdit, HistoryDirection, OperationEffect, ProjectOperation},
    };
    let mut service = application::service_from_candidate(playable.candidate(), assets.clone());
    let channel = &playable.data().instruments[0].channel;
    let order = channel
        .insert_order
        .iter()
        .rev()
        .copied()
        .collect::<Vec<_>>();
    let edit = |order| {
        AtomicEdit::single(ProjectOperation::Graph(GraphEdit::SetEffectOrder {
            graph: channel.inserts.id,
            order,
        }))
    };
    let result = service
        .execute(
            service.read().snapshot().revision().expected(),
            edit(vec![channel.insert_order[0]]),
        )
        .unwrap();
    assert_eq!(result.operation().effect(), OperationEffect::None);
    assert!(
        result.operation().diagnostics()[0]
            .message
            .contains(&format!("omits node {}", channel.insert_order[1]))
    );
    assert_eq!(service.read().snapshot().document(), playable);
    fs::write(
        dir.join("incomplete-order.txt"),
        format!("{:?}", result.operation().diagnostics()),
    )
    .unwrap();
    let result = service
        .execute(
            service.read().snapshot().revision().expected(),
            edit(order.clone()),
        )
        .unwrap();
    assert_eq!(result.operation().effect(), OperationEffect::Complete);
    let edited = service.read();
    assert_eq!(
        edited.snapshot().document().data().instruments[0]
            .channel
            .insert_order,
        order
    );

    let prepared = service
        .prepare_history(
            service.read().snapshot().revision().expected(),
            HistoryDirection::Undo,
        )
        .unwrap();
    let ApplicationReservation::Ready(ready) = service.reserve(prepared) else {
        panic!("undo refused")
    };
    assert_eq!(
        ready.publish().schedule().operation().effect(),
        OperationEffect::Complete
    );
    let undone = service.read();
    assert_eq!(undone.snapshot().document(), playable);
    [
        edited.snapshot().document().clone(),
        undone.snapshot().document().clone(),
    ]
}

fn save_wav(path: &Path, pcm: Vec<f32>) {
    let mut output = hound::WavWriter::create(
        path,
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
        json!({"slot_index":route.identity().matrix_position().unwrap().as_u8(), "source_node":authored(ir.source_node()), "target_node":authored(ir.target().0), "parameter":"cutoff", "semitones":ir.depth().amount()})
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

fn keyboard_panner_audio(project: &serde_json::Value) -> Vec<f32> {
    let converted = subtractive::convert_corpus_source(
        &serde_json::to_vec(project).unwrap(),
        synth_v1_import::conversion::source::SourcePayloadBytes::new(8192),
    );
    let mut candidate = converted.document().candidate();
    candidate.seed = Some(ProjectSeed::new(42));
    let snapshot = capture(candidate, converted.assets().clone());
    let placement = snapshot.document().data().placements[0].id();
    let request = PlacementSourceRequest::new(
        placement,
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
    render(&program, 57330 + QUANTUM_FRAMES as usize)
}

#[test]
fn keyboard_panner_routes_each_note_to_the_authored_stereo_inputs() {
    let original: serde_json::Value = serde_json::from_slice(include_bytes!(
        "../../../../corpus/v2-reference/projects/keyboard-panner-stereo.ptz"
    ))
    .unwrap();
    let pcm = keyboard_panner_audio(&original);
    for (left_port, right_port, common, channels) in [
        (Some("in_r"), Some("in_l"), false, [1, 0]),
        (Some("in_l"), None, false, [0, 0]),
        (None, Some("in_r"), false, [1, 1]),
        (Some("in_l"), Some("in_r"), true, [0, 1]),
    ] {
        let mut project = original.clone();
        let wires = project["instruments"][0]["patch"]["connections"]
            .as_array_mut()
            .unwrap();
        wires.retain_mut(|wire| {
            let port = match wire["to"][1].as_str() {
                Some("in_l") => left_port,
                Some("in_r") => right_port,
                _ => return true,
            };
            if let Some(port) = port {
                wire["to"][1] = json!(port);
            }
            port.is_some()
        });
        if common {
            wires.push(json!({"from":["amp-1","out"],"to":["out-1","in"]}));
        }
        let samples = keyboard_panner_audio(&project);
        assert_eq!(samples.len(), pcm.len());
        for (actual, reference) in samples
            .as_chunks::<2>()
            .0
            .iter()
            .zip(pcm.as_chunks::<2>().0)
        {
            assert_eq!(*actual, [reference[channels[0]], reference[channels[1]]]);
        }
    }
    // Measure sustain only, 100–300 ms after each of the three attacks.
    for (start, expected_db) in [(4410, 4.60), (26460, 0.0), (48510, -4.60)] {
        let mut energy = [0.0_f64; 2];
        for frame in pcm[start * 2..(start + 8820) * 2].as_chunks::<2>().0 {
            for channel in 0..2 {
                energy[channel] += f64::from(frame[channel]).powi(2);
            }
        }
        let balance = 10.0 * (energy[0] / energy[1]).log10();
        assert!(
            (balance - expected_db).abs() < 0.01,
            "frame {start}: {balance} dB"
        );
    }
}

#[test]
fn incomplete_legacy_insert_order_reports_the_appended_native_node() {
    let original =
        include_bytes!("../../../../corpus/v2-reference/projects/instrument-inserts.ptz");
    let convert = |source: &[u8]| {
        subtractive::convert_corpus_source(
            source,
            synth_v1_import::conversion::source::SourcePayloadBytes::new(32768),
        )
    };
    let expected = convert(original);
    let mut input: serde_json::Value = serde_json::from_slice(original).unwrap();
    let order = input["instruments"][0]["patch"]["settings"]["effect_chain_order"]
        .as_array_mut()
        .unwrap();
    assert_eq!(order.pop().unwrap(), "dly-1");
    let actual = convert(&serde_json::to_vec(&input).unwrap());
    let expected_order = &expected.document().data().instruments[0]
        .channel
        .insert_order;
    assert_eq!(expected_order.len(), 2);
    assert_eq!(
        &actual.document().data().instruments[0].channel.insert_order,
        expected_order
    );
    let report: serde_json::Value = serde_json::from_str(actual.report().export_json()).unwrap();
    let row = report["entries"]
        .as_array()
        .unwrap()
        .iter()
        .find(|entry| entry["source_path"] == "/instruments/0/patch/settings/effect_chain_order")
        .unwrap();
    assert_eq!(row["action"]["kind"], "normalized");
    assert_eq!(
        row["action"]["policy"],
        "v1_embedded_patch_settings_and_order_v1"
    );
    assert_eq!(
        serde_json::from_str::<serde_json::Value>(row["native_json"].as_str().unwrap()).unwrap(),
        serde_json::json!(expected_order)
    );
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
