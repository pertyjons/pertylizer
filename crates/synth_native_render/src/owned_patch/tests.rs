use super::*;

#[test]
fn audition_quotes_omit_exactly_the_track_stage() {
    use crate::owned_patch_cases::{capture, fixture, limits, profile};
    let (data, assets) = fixture();
    let snapshot = capture(data, assets);
    let instance = &snapshot.document().data().instruments[0];
    let track = bind_instance(&snapshot, instance.id).unwrap();
    let preview = GraphRoute::Audition(instance);
    let policy = MixPolicy::FloatHeadroom;
    let ownership = VoiceOwnership::Exclusive;
    let quote = |route| {
        NativeGraphArrayStorageQuote::for_binding(&snapshot, route, policy, ownership).unwrap()
    };
    let full = quote(GraphRoute::Arrangement(&track));
    let live = quote(preview);
    assert_eq!(live.node_entries().get() + 1, full.node_entries().get());
    assert_eq!(live.edge_entries().get() + 1, full.edge_entries().get());
    let graph =
        lower_graph_ir(&snapshot, preview, profile(), &limits(), policy, ownership).unwrap();
    assert_eq!(
        graph.ir.voice_instances(),
        preview.voices(ownership).unwrap()
    );
    #[cfg(feature = "mixed-source-rehearsal")]
    {
        let one = HeldNoteCount::measured(1);
        let mixed = VoiceOwnership::Mixed(MixedVoiceSplit::new(one, one).unwrap());
        let check_refusal = |error| {
            assert!(matches!(error, Some(Fault::Unsupported {
                owner, field: "preview requires exclusive ownership",
            }) if owner == EntityIdentity::of(instance.id)));
        };
        check_refusal(
            NativeGraphArrayStorageQuote::for_binding(&snapshot, preview, policy, mixed).err(),
        );
        check_refusal(
            lower_graph_ir(&snapshot, preview, profile(), &limits(), policy, mixed).err(),
        );
    }
    assert_eq!(graph.ir.nodes().len(), live.node_entries().get());
    assert_eq!(graph.ir.edges().len(), live.edge_entries().get());
}
