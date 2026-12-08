//! Real captured source cases for the bounded timing-site scratch storage.
use super::*;
fn full_requests(snapshot: &ProjectSnapshot) -> Vec<PlacementSourceRequest> {
    requests(snapshot)
        .into_iter()
        .map(|r| {
            PlacementSourceRequest::new(
                r.placement(),
                r.placement_pass(),
                r.transport_pass(),
                SongTick::new(8000),
            )
        })
        .collect()
}
fn sites(
    program: &owned_patch::NativeProgram,
) -> Vec<(synth_project_v2::identity::NoteId, GraphId, NodeId)> {
    program
        .dispositions()
        .iter()
        .filter_map(|d| match d {
            owned_patch::Disposition::NativeNoteScopeTiming { note, graph, node } => {
                Some((*note, *graph, *node))
            }
            _ => None,
        })
        .collect()
}
#[test]
fn quote_uses_source_graph_capacity_and_counts_inactive_sites_without_emitting_them() {
    let case = recipe(LegacyNoteKind::Delay, Scope::Note);
    let snapshot = captured_source_with_recipe(CapturedSource::Project, Some(&case));
    // Import uses its own smaller analysis grant. Add inactive canonical nodes
    // afterwards so this compiler test can isolate source and DSP node caps.
    let mut data = snapshot.document().candidate();
    let graph_id = data.patterns[0].notes[0].note_graph.unwrap();
    let authority = AllocationAuthority::open(data.allocation.clone());
    let mut batch = authority.begin();
    let graph = data
        .note_graphs
        .iter_mut()
        .find(|g| g.id == graph_id)
        .unwrap();
    let delay = graph.nodes[0].clone();
    for _ in 1..100 {
        let mut node = delay.clone();
        node.id = mint(&mut batch);
        graph.nodes.push(node);
    }
    data.allocation = batch.candidate_snapshot(&authority).unwrap();
    let snapshot = capture(data, snapshot.assets().clone());
    let requests = full_requests(&snapshot);
    let mut cap = limits();
    assert_eq!(cap.graph_nodes.get(), 64);
    let notes = &snapshot.document().data().patterns[0].notes;
    let graph = notes[0].note_graph.unwrap();
    let graph_nodes = snapshot
        .document()
        .data()
        .note_graphs
        .iter()
        .find(|g| g.id == graph)
        .unwrap()
        .nodes
        .len();
    assert_eq!(graph_nodes, 100);
    cap.source.graph.nodes = u32::try_from(graph_nodes).unwrap().try_into().unwrap();
    cap.source.sources = NoteSourceCount::new(2 * notes.len());
    let analysis = snapshot
        .document()
        .analyze_note_graph(graph, cap.source.graph)
        .unwrap();
    assert_eq!(analysis.stream_spine().len(), 1);
    let active = analysis.stream_spine()[0];
    let mut expected = notes
        .iter()
        .map(|n| (n.id, graph, active))
        .collect::<Vec<_>>();
    expected.sort_unstable();
    let mut quote = None;
    let measured = allocation_counter::measure(|| {
        quote = Some(
            owned_patch::NativeProgram::timing_site_storage_quote(&snapshot, &requests, cap)
                .unwrap(),
        );
    });
    assert_eq!(measured.count_total, 0);
    let quote = quote.unwrap();
    let global: owned_patch::BindingEntries = quote.global_entries();
    assert_eq!(global.get(), notes.len() * 100);
    assert_eq!(quote.local_peak_entries().get(), notes.len() * 100);
    for policy in [MixPolicy::FloatHeadroom, MixPolicy::V1Saturation] {
        let actual = owned_patch::compile(&snapshot, &requests, profile(), cap, policy).unwrap();
        assert_eq!(sites(&actual), expected);
    }
}
#[test]
fn shared_graph_requests_deduplicate_sites_and_preserve_order_under_source_reordering() {
    let mut case = recipe(LegacyNoteKind::Ratchet, Scope::Note);
    case.placements = 2;
    let snapshot = captured_source_with_recipe(CapturedSource::Project, Some(&case));
    let requests = full_requests(&snapshot);
    let quote =
        owned_patch::NativeProgram::timing_site_storage_quote(&snapshot, &requests, limits())
            .unwrap();
    assert_eq!(
        quote.global_entries().get(),
        2 * quote.local_peak_entries().get()
    );
    let actual = owned_patch::compile(
        &snapshot,
        &requests,
        profile(),
        limits(),
        MixPolicy::FloatHeadroom,
    )
    .unwrap();
    let expected = sites(&actual);
    assert_eq!(
        expected.len(),
        snapshot.document().data().patterns[0].notes.len()
    );
    assert!(expected.windows(2).all(|w| w[0] < w[1]));
    let mut data = snapshot.document().candidate();
    for pattern in &mut data.patterns {
        pattern.notes.reverse();
    }
    for graph in &mut data.note_graphs {
        graph.nodes.reverse();
    }
    let reordered = capture(data, snapshot.assets().clone());
    let mut reverse = full_requests(&reordered);
    reverse.reverse();
    let reordered_quote =
        owned_patch::NativeProgram::timing_site_storage_quote(&reordered, &reverse, limits())
            .unwrap();
    assert_eq!(quote, reordered_quote);
    let again = owned_patch::compile(
        &reordered,
        &reverse,
        profile(),
        limits(),
        MixPolicy::FloatHeadroom,
    )
    .unwrap();
    assert_eq!(sites(&again), expected);
    // Reordering declarations and requests does not change actual audio.
    assert_eq!(render(&actual, 256), render(&again, 256));
    assert!(matches!(
        owned_patch::compile(
            &snapshot,
            &[requests[0], requests[0]],
            profile(),
            limits(),
            MixPolicy::FloatHeadroom
        ),
        Err(owned_patch::Fault::Notes(_))
    ));
}
#[test]
fn unused_oversized_note_graphs_stay_unused_and_active_over_cap_sources_keep_refusing() {
    let mut case = recipe(LegacyNoteKind::Delay, Scope::Note);
    case.nodes["9"] = recipe(LegacyNoteKind::Script, Scope::Note).nodes["0"].clone();
    for unused in [false, true] {
        case.pattern_generator = unused;
        let snapshot = captured_source_with_recipe(CapturedSource::Project, Some(&case));
        let requests = full_requests(&snapshot);
        let mut cap = limits();
        cap.source.graph.nodes = 1.try_into().unwrap();
        let raw = snapshot.document().data().patterns[0].notes.len();
        cap.source.sources = NoteSourceCount::new(if unused { raw } else { 2 * raw });
        let mut quote = None;
        let measured = allocation_counter::measure(|| {
            quote = Some(
                owned_patch::NativeProgram::timing_site_storage_quote(&snapshot, &requests, cap)
                    .unwrap(),
            );
        });
        assert_eq!(measured.count_total, 0);
        let quote = quote.unwrap();
        assert!(quote.local_peak_entries().get() <= cap.source.sources.get());
        let result = owned_patch::compile(
            &snapshot,
            &requests,
            profile(),
            cap,
            MixPolicy::FloatHeadroom,
        );
        if unused {
            assert!(sites(&result.unwrap()).is_empty());
        } else {
            assert!(matches!(result, Err(owned_patch::Fault::Source { .. })));
        }
        cap.source.sources = NoteSourceCount::new(raw - 1);
        assert!(matches!(
            owned_patch::compile(
                &snapshot,
                &requests,
                profile(),
                cap,
                MixPolicy::FloatHeadroom
            ),
            Err(owned_patch::Fault::Source { .. })
        ));
    }
}

#[test]
fn oversized_quote_walks_stop_at_both_caps_even_when_all_nodes_are_timing_sites() {
    let mut case = recipe(LegacyNoteKind::Delay, Scope::Note);
    for index in 1..4 {
        case.nodes[index.to_string()] = case.nodes["0"].clone();
    }
    for unused in [false, true] {
        case.pattern_generator = unused;
        let snapshot = captured_source_with_recipe(CapturedSource::Project, Some(&case));
        let requests = full_requests(&snapshot);
        assert!(snapshot.document().data().patterns[0].notes.len() > 3);
        for (notes, nodes, expected) in [(2, 1, 2), (3, 1, 3), (2, 3, 6)] {
            let mut cap = limits();
            cap.source.sources = NoteSourceCount::new(notes);
            cap.source.graph.nodes = nodes.try_into().unwrap();
            let mut quote = None;
            let allocations = allocation_counter::measure(|| {
                quote = Some(
                    owned_patch::NativeProgram::timing_site_storage_quote(
                        &snapshot, &requests, cap,
                    )
                    .unwrap(),
                );
            });
            assert_eq!(allocations.count_total, 0);
            let quote = quote.unwrap();
            assert_eq!(quote.global_entries().get(), expected);
            assert_eq!(quote.local_peak_entries().get(), expected);
        }
    }
}

#[test]
fn per_note_generator_keeps_its_timing_sites_without_expanding_the_unused_raw_seed() {
    let mut case = recipe(LegacyNoteKind::Delay, Scope::Note);
    case.nodes["1"] = recipe(LegacyNoteKind::Euclidean, Scope::Note).nodes["0"].clone();
    case.connections = json!([{"from":1,"to":0,"port":"NoteStream"}]);
    let snapshot = captured_source_with_recipe(CapturedSource::Project, Some(&case));
    let requests = full_requests(&snapshot);
    let notes = &snapshot.document().data().patterns[0].notes;
    let mut cap = limits();
    cap.source.sources = NoteSourceCount::new(notes.len());
    cap.source.graph.nodes = 2.try_into().unwrap();
    let graph_id = notes[0].note_graph.unwrap();
    let analysis = snapshot
        .document()
        .analyze_note_graph(graph_id, cap.source.graph)
        .unwrap();
    assert_eq!(
        analysis.seeded_input(),
        synth_project_v2::note_grid::NoteGridSeedInput::Unused
    );
    assert_eq!(snapshot.document().analyze_pattern_note_graph(
        snapshot.document().data().patterns[0].id, cap.source.graph,
    ).unwrap().seeded_sources().len(), notes.len());
    let quote =
        owned_patch::NativeProgram::timing_site_storage_quote(&snapshot, &requests, cap).unwrap();
    assert_eq!(quote.global_entries().get(), notes.len());
    for policy in [MixPolicy::FloatHeadroom, MixPolicy::V1Saturation] {
        let program = owned_patch::compile(&snapshot, &requests, profile(), cap, policy).unwrap();
        assert_eq!(sites(&program).len(), notes.len());
        assert!(program.notes().stream().events().len() > notes.len());
    }
}
