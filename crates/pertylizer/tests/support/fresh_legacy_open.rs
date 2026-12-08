#[allow(unused_imports)]
use synth_v1_import::prelude::*;
// Included in the actual ProjectFile source-oracle module to share its fixtures.
use std::convert::Infallible;
use synth_project_v2::{
    authoring::{
        NamespaceGenerationError,
        revision::{InstanceMintError, RevisionError},
    },
    identity::ProjectNamespace,
    values::ProjectSeed,
};

fn open_contexts(report: &LegacyProjectOpenContextReport<'_>) -> Vec<LegacyInstrumentGraphContext> {
    super::super::super::super::super::inputs_with_bindings(
        report
            .graphs()
            .iter()
            .map(|g| (g.graph(), g.bindings().to_vec())),
        report.mixer(),
        report.instruments(),
    )
}
fn options(excluded: &[ProjectNamespace]) -> LegacyProjectOpenOptions<'_> {
    LegacyProjectOpenOptions {
        seed: None,
        excluded_namespaces: excluded,
    }
}
fn open(
    registry: &mut OpenInstanceRegistry,
    raw: &serde_json::Value,
    namespace: u8,
    instance: u8,
    excluded: &[ProjectNamespace],
) -> (DocumentRevisionOwner, LegacyProjectOpenReceipts) {
    registry
        .open_legacy_project_with(
            root_request(
                &raw.to_string(),
                LegacyProjectFocusInterpretation::V1LoadFallback,
            ),
            options(excluded),
            join_limits(),
            |r| Ok::<_, Infallible>(open_contexts(r)),
            |b| {
                b.fill(namespace);
                Ok(())
            },
            |b| {
                b.fill(instance);
                Ok(())
            },
        )
        .unwrap()
}
fn assert_reload(owner: &DocumentRevisionOwner) {
    use synth_project_v2::json::{CanonicalJsonBytes, CanonicalJsonDepth, CanonicalJsonLimits};
    let snapshot = owner.snapshot();
    let encoded = serde_json::to_string(snapshot.document()).unwrap();
    let decoded = synth_project_v2::document::ProjectDocument::decode_json(
        &encoded,
        snapshot.assets(),
        CanonicalJsonLimits {
            bytes: CanonicalJsonBytes::new(encoded.len()),
            depth: CanonicalJsonDepth::MAX,
        },
    )
    .unwrap();
    assert_eq!(decoded.data(), snapshot.document().data());
}

#[test]
fn actual_project_opens_fresh_at_revision_zero_with_source_receipts_and_authored_tuning() {
    let raw = project();
    let text = format!(" \n{}\t ", raw);
    let old: pertylizer::project::ProjectFile = serde_json::from_str(&text).unwrap();
    let mut registry = OpenInstanceRegistry::new(OpenInstanceCount::new(4));
    let (first, receipts) = registry
        .open_legacy_project_with(
            root_request(&text, LegacyProjectFocusInterpretation::ExactReference),
            LegacyProjectOpenOptions {
                seed: Some(ProjectSeed::new(17)),
                excluded_namespaces: &[],
            },
            join_limits(),
            |r| Ok::<_, Infallible>(open_contexts(r)),
            |b| {
                b.fill(201);
                Ok(())
            },
            |b| {
                b.fill(202);
                Ok(())
            },
        )
        .unwrap();
    let before = first.snapshot();
    let data = before.document().data();
    assert_eq!(registry.registered_count().get(), 1);
    assert_eq!(before.revision().ordinal().as_u64(), 0);
    assert_eq!(before.revision().instance().as_bytes(), [202; 16]);
    assert_eq!(
        data.allocation.namespace(),
        ProjectNamespace::from_bytes([201; 16])
    );
    assert_eq!(data.seed, Some(ProjectSeed::new(17)));
    assert_eq!(receipts.source().raw(), text);
    assert_eq!(receipts.allocation(), &data.allocation);
    assert_eq!(receipts.focus().source, old.resolved_active_instrument());
    assert_eq!(receipts.native_focus(), data.editor.focused_instrument);
    assert_eq!(data.instruments.len(), old.instruments.len());
    assert_eq!(data.metadata.name, old.song.name);
    assert_eq!(data.metadata.song_author, old.song.author);
    assert_eq!(receipts.pool().timeline().timeline().notes().len(), 3);
    assert_eq!(receipts.pool().pool().graphs().len(), 2);
    let debug_receipts = format!("{receipts:?}");
    for staging_type in [
        "ProjectSnapshot",
        "ProjectRevision",
        "ExpectedRevision",
        "OpenInstanceId",
        "PreparedLegacyVoiceTopology",
        "SavedSamplerParameterDraft",
    ] {
        assert!(
            !debug_receipts.contains(staging_type),
            "staging state escaped in {staging_type}"
        );
    }
    let graph_receipts = receipts.pool().timeline().song().graphs();
    assert!(!graph_receipts.is_empty());
    let mut sampler_reports = 0;
    for graph in graph_receipts {
        let native_graph = before.document().dsp_graph(graph.graph()).unwrap();
        for module in graph.modules() {
            let node = native_graph
                .nodes
                .iter()
                .find(|node| node.id == module.node())
                .unwrap();
            assert_eq!(module.definition(), &node.definition);
            assert_eq!(module.description(), node.description);
            if let Some(sampler) = module.sampler() {
                sampler_reports += 1;
                assert!(!sampler.reference_updates().is_empty());
                assert!(module.parameters().iter().all(|r| !r.paths().is_empty()));
            }
        }
    }
    assert!(sampler_reports > 0);
    assert_eq!(data.tunings.len(), 1);
    assert!(data.mod_grids.is_empty());
    let tuning = &data.tunings[0];
    assert_eq!(tuning.id(), data.default_tuning);
    assert_eq!(tuning.scale().degrees().len(), 12);
    // Compare the full keyboard with the actual legacy Hertz conversion. Native
    // derivation uses f64 intermediates; V1 uses f32 arithmetic throughout.
    for key in 0_u8..=127 {
        let midi = synth_core_v2::MidiNote::new(key).unwrap();
        let actual = tuning.frequency_at(midi).unwrap().as_f32();
        let legacy = synth_core::Hertz::from_midi(key).as_f32();
        assert!(
            (actual - legacy).abs() <= legacy * 0.000_001,
            "key {key}: {actual}/{legacy}"
        );
        assert_eq!(
            tuning.mapping().degree_at(midi).as_i32(),
            i32::from(key) - 69
        );
    }
    assert_reload(&first);
    let copied = super::super::super::super::super::independent_copy(before.clone());
    assert_reload(&copied);
    assert_ne!(
        copied.snapshot().document().data().allocation.namespace(),
        data.allocation.namespace()
    );
    let (second, second_receipts) = open(
        &mut registry,
        &raw,
        203,
        204,
        &[data.allocation.namespace()],
    );
    assert_eq!(registry.registered_count().get(), 2);
    assert_eq!(second.snapshot().revision().ordinal().as_u64(), 0);
    assert_ne!(
        second.snapshot().revision().instance(),
        before.revision().instance()
    );
    assert_ne!(
        second.snapshot().document().data().allocation.namespace(),
        data.allocation.namespace()
    );
    assert_eq!(second_receipts.source().raw(), raw.to_string());
    assert!(second.snapshot().document().data().seed.is_none());
    assert!(first.is_current(&before));
    assert_eq!(first.snapshot().document().data(), data);
}

#[derive(Debug, thiserror::Error)]
#[error("intentional context refusal")]
struct Refused;

#[test]
fn namespace_source_context_and_final_admission_failures_never_mint_in_caller_registry() {
    let raw = project();
    let mut registry = OpenInstanceRegistry::new(OpenInstanceCount::new(2));
    let (existing, _) = open(&mut registry, &raw, 205, 206, &[]);
    let retained = existing.snapshot();
    let excluded = [retained.document().data().allocation.namespace()];
    let mut attempts = 0;
    let collision = registry.open_legacy_project_with(
        root_request(
            &raw.to_string(),
            LegacyProjectFocusInterpretation::ExactReference,
        ),
        options(&excluded),
        join_limits(),
        |_| -> Result<Vec<LegacyInstrumentGraphContext>, Infallible> {
            panic!("namespace refusal must precede callback")
        },
        |b| {
            attempts += 1;
            b.fill(205);
            Ok(())
        },
        |_| panic!("no final entropy on namespace refusal"),
    );
    assert!(matches!(
        collision,
        Err(LegacyProjectOpenError::Namespace(
            NamespaceGenerationError::CollisionLimit
        ))
    ));
    assert_eq!(attempts, 8);
    let entropy = registry.open_legacy_project_with(
        root_request(
            &raw.to_string(),
            LegacyProjectFocusInterpretation::ExactReference,
        ),
        options(&excluded),
        join_limits(),
        |_| -> Result<Vec<LegacyInstrumentGraphContext>, Infallible> {
            panic!("no callback after entropy failure")
        },
        |_| Err(getrandom::Error::UNSUPPORTED),
        |_| panic!("no final entropy"),
    );
    assert!(matches!(
        entropy,
        Err(LegacyProjectOpenError::Namespace(
            NamespaceGenerationError::Entropy(_)
        ))
    ));
    let refused = registry.open_legacy_project_with(
        root_request(
            &raw.to_string(),
            LegacyProjectFocusInterpretation::ExactReference,
        ),
        options(&excluded),
        join_limits(),
        |_| Err::<Vec<LegacyInstrumentGraphContext>, _>(Refused),
        |b| {
            b.fill(207);
            Ok(())
        },
        |_| panic!("no mint after callback failure"),
    );
    assert!(matches!(
        refused,
        Err(LegacyProjectOpenError::Context(Refused))
    ));
    let bad_contexts = registry.open_legacy_project_with(
        root_request(
            &raw.to_string(),
            LegacyProjectFocusInterpretation::ExactReference,
        ),
        options(&excluded),
        join_limits(),
        |_| Ok::<_, Infallible>(vec![]),
        |b| {
            b.fill(207);
            Ok(())
        },
        |_| panic!("no mint after invalid contexts"),
    );
    assert!(matches!(
        bad_contexts,
        Err(LegacyProjectOpenError::Source(_))
    ));
    let mut missing_assets = root_request(
        &raw.to_string(),
        LegacyProjectFocusInterpretation::ExactReference,
    );
    assert!(!missing_assets.waves.is_empty());
    missing_assets.waves.clear();
    let refused_assets = registry.open_legacy_project_with(
        missing_assets,
        options(&excluded),
        join_limits(),
        |r| Ok::<_, Infallible>(open_contexts(r)),
        |b| {
            b.fill(207);
            Ok(())
        },
        |_| panic!("no final entropy after missing asset refusal"),
    );
    assert!(matches!(
        refused_assets,
        Err(LegacyProjectOpenError::Source(_))
    ));
    let mut invalid = raw.clone();
    invalid["active_instrument_id"] = json!(u64::MAX);
    let invalid_source = registry.open_legacy_project_with(
        root_request(
            &invalid.to_string(),
            LegacyProjectFocusInterpretation::ExactReference,
        ),
        options(&excluded),
        join_limits(),
        |_| -> Result<Vec<LegacyInstrumentGraphContext>, Infallible> {
            panic!("source failure precedes callback")
        },
        |b| {
            b.fill(207);
            Ok(())
        },
        |_| panic!("no mint after source failure"),
    );
    assert!(matches!(
        invalid_source,
        Err(LegacyProjectOpenError::Source(_))
    ));
    let mut retained_bindings = vec![];
    let final_entropy = registry.open_legacy_project_with(
        root_request(
            &raw.to_string(),
            LegacyProjectFocusInterpretation::ExactReference,
        ),
        options(&excluded),
        join_limits(),
        |r| {
            retained_bindings = r
                .graphs()
                .iter()
                .flat_map(|g| g.bindings().iter().cloned())
                .collect();
            Ok::<_, Infallible>(open_contexts(r))
        },
        |b| {
            b.fill(207);
            Ok(())
        },
        |_| Err(getrandom::Error::UNSUPPORTED),
    );
    assert!(!retained_bindings.is_empty()); // IDs may escape; no snapshot or capability can.
    assert!(matches!(
        final_entropy,
        Err(LegacyProjectOpenError::Open(RevisionError::Mint(
            InstanceMintError::Entropy(_)
        )))
    ));
    let mut collisions = 0;
    let final_collision = registry.open_legacy_project_with(
        root_request(
            &raw.to_string(),
            LegacyProjectFocusInterpretation::ExactReference,
        ),
        options(&excluded),
        join_limits(),
        |r| Ok::<_, Infallible>(open_contexts(r)),
        |b| {
            b.fill(207);
            Ok(())
        },
        |b| {
            collisions += 1;
            b.fill(206);
            Ok(())
        },
    );
    assert!(matches!(
        final_collision,
        Err(LegacyProjectOpenError::Open(RevisionError::Mint(
            InstanceMintError::CollisionLimit
        )))
    ));
    assert_eq!(collisions, 8);
    assert_eq!(registry.registered_count().get(), 1);
    assert!(existing.is_current(&retained));
    assert_eq!(
        existing.snapshot().document().data(),
        retained.document().data()
    );
    let (second, _) = open(&mut registry, &raw, 207, 208, &excluded);
    let full = registry.open_legacy_project_with(
        root_request(
            &raw.to_string(),
            LegacyProjectFocusInterpretation::ExactReference,
        ),
        options(&[
            excluded[0],
            second.snapshot().document().data().allocation.namespace(),
        ]),
        join_limits(),
        |r| Ok::<_, Infallible>(open_contexts(r)),
        |b| {
            b.fill(209);
            Ok(())
        },
        |_| panic!("capacity must precede final entropy"),
    );
    assert!(matches!(
        full,
        Err(LegacyProjectOpenError::Open(RevisionError::Mint(
            InstanceMintError::Capacity
        )))
    ));
    assert_eq!(registry.registered_count().get(), 2);
    assert!(existing.is_current(&retained));
}

#[test]
fn namespace_retry_and_six_historical_cursors_do_not_change_fresh_native_authority() {
    let raw = project();
    let mut registry = OpenInstanceRegistry::new(OpenInstanceCount::new(4));
    let (baseline, _) = open(&mut registry, &raw, 210, 211, &[]);
    let mut maximum = raw.clone();
    let keys = [
        "next_pattern_id",
        "next_track_id",
        "next_section_id",
        "next_return_bus_id",
        "next_note_graph_id",
        "next_mod_graph_id",
    ];
    for (index, key) in keys.iter().enumerate() {
        maximum["song"][key] = if matches!(index, 1 | 3) {
            json!(u16::MAX)
        } else {
            json!(u32::MAX)
        };
    }
    let excluded = [ProjectNamespace::from_bytes([210; 16])];
    let mut attempts = 0;
    let (opened, receipt) = registry
        .open_legacy_project_with(
            root_request(
                &maximum.to_string(),
                LegacyProjectFocusInterpretation::ExactReference,
            ),
            options(&excluded),
            join_limits(),
            |r| Ok::<_, Infallible>(open_contexts(r)),
            |b| {
                attempts += 1;
                b.fill(if attempts == 1 { 210 } else { 212 });
                Ok(())
            },
            |b| {
                b.fill(213);
                Ok(())
            },
        )
        .unwrap();
    assert_eq!(attempts, 2);
    assert_eq!(
        opened.snapshot().document().data().allocation.high_water(),
        baseline
            .snapshot()
            .document()
            .data()
            .allocation
            .high_water()
    );
    for cursor in receipt.source().cursors() {
        let key = cursor.field().strip_prefix("song.").unwrap();
        assert_eq!(
            cursor.raw(),
            Some(maximum["song"][key].to_string().as_str())
        );
    }
    for key in &keys[2..] {
        raw_default_remove(&mut maximum, key);
    }
    let (defaulted, receipt) = open(
        &mut registry,
        &maximum,
        214,
        215,
        &[excluded[0], ProjectNamespace::from_bytes([212; 16])],
    );
    assert!(
        receipt.source().cursors()[2..]
            .iter()
            .all(|c| c.raw().is_none())
    );
    assert_eq!(
        defaulted
            .snapshot()
            .document()
            .data()
            .allocation
            .high_water(),
        baseline
            .snapshot()
            .document()
            .data()
            .allocation
            .high_water()
    );
    assert_reload(&opened);
    assert_reload(&defaulted);
}
fn raw_default_remove(raw: &mut serde_json::Value, key: &str) {
    assert!(raw["song"].as_object_mut().unwrap().remove(key).is_some());
}

#[test]
fn fresh_open_focus_matches_v1_fallback_and_empty_project_has_no_dummy_entities() {
    let mut raw = project();
    raw["active_instrument_id"] = json!(u64::MAX);
    for reverse in [false, true] {
        if reverse {
            raw["instruments"].as_array_mut().unwrap().reverse();
        }
        let old: pertylizer::project::ProjectFile = serde_json::from_value(raw.clone()).unwrap();
        let (_, receipt) = open(
            &mut OpenInstanceRegistry::new(OpenInstanceCount::new(1)),
            &raw,
            216,
            217,
            &[],
        );
        assert_eq!(receipt.focus().source, old.resolved_active_instrument());
        assert_eq!(
            receipt.focus().disposition,
            LegacyProjectFocusDisposition::V1FallbackToFirst
        );
    }
    raw["instruments"] = json!([]);
    for key in [
        "tracks",
        "patterns",
        "arrangement",
        "note_graphs",
        "return_busses",
    ] {
        raw["song"][key] = json!([]);
    }
    for key in ["return_bus_effects", "master_effects"] {
        raw["global"][key] = json!([]);
    }
    let mut request = root_request(
        &raw.to_string(),
        LegacyProjectFocusInterpretation::V1LoadFallback,
    );
    request.waves.clear();
    let (opened, receipt) = OpenInstanceRegistry::new(OpenInstanceCount::new(1))
        .open_legacy_project_with(
            request,
            options(&[]),
            join_limits(),
            |r| Ok::<_, Infallible>(open_contexts(r)),
            |b| {
                b.fill(218);
                Ok(())
            },
            |b| {
                b.fill(219);
                Ok(())
            },
        )
        .unwrap();
    let snapshot = opened.snapshot();
    let data = snapshot.document().data();
    assert_eq!(
        receipt.focus().disposition,
        LegacyProjectFocusDisposition::V1UnfocusedEmpty
    );
    assert!(data.editor.focused_instrument.is_none());
    assert!(data.instruments.is_empty() && data.tracks.is_empty() && data.patterns.is_empty());
    assert!(data.note_graphs.is_empty() && data.mod_grids.is_empty() && data.placements.is_empty());
    assert!(data.sampling.samples().is_empty());
    assert!(data.master.effects.nodes.is_empty());
    // The host explicitly supplies an empty layout for the imported master graph.
    assert_eq!(data.editor.layouts.len(), 1);
    assert_eq!(
        data.editor.layouts[0].scope.graph(),
        Some(data.master.effects.id)
    );
    assert!(data.editor.layouts[0].nodes.is_empty() && data.editor.layouts[0].groups.is_empty());
    assert_eq!(data.tunings.len(), 1);
    assert_reload(&opened);
}

mod editor_groups {
    use super::*;
    include!(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/support/legacy_editor_groups.rs"));
}
