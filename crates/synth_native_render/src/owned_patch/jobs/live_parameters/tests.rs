use super::*;
use crate::owned_patch::jobs::offline_export;
use crate::owned_patch::{GraphRoute, MixPolicy, VoiceOwnership, compile_route};
use std::io::Cursor;
use synth_project_v2::archive::{self, ArchiveLimits, DecodedArchive};

#[test]
fn for_audition_reports_cap_excluded_filter_cutoffs() -> Result<(), Box<dyn std::error::Error>> {
    let source = include_bytes!(
        "../../../../../../corpus/v2-reference/native-projects/subtractive-voice.ptz.zip"
    );
    let DecodedArchive::Native {
        document, assets, ..
    } = archive::decode(&mut Cursor::new(source), ArchiveLimits::DEFAULT)?
    else {
        return Err("native project".into());
    };
    let snapshot = crate::owned_patch_cases::capture(document.into_candidate(), assets);
    let instance = &snapshot.document().data().instruments[0];
    let filter_id = instance
        .patch
        .graph
        .nodes
        .iter()
        .find(|n| matches!(n.definition, NodeDefinition::Filter(_)))
        .map(|n| n.id)
        .ok_or("missing filter")?;
    let (_, host, limits) = offline_export::settings(DeviceSampleRate::DVD_QUALITY)?;
    let graph = compile_route(
        &snapshot,
        GraphRoute::Audition(instance),
        host,
        &limits,
        MixPolicy::FloatHeadroom,
        VoiceOwnership::Exclusive,
    )?;

    let (table_full, missing_full) = LiveParameterTable::for_audition(
        &snapshot,
        instance,
        &graph,
        DeviceSampleRate::DVD_QUALITY,
        None,
        Some(16),
    );
    assert!(missing_full.is_empty());
    assert!(
        table_full
            .entry(&LiveParameterTarget::filter_cutoff(filter_id))
            .is_some()
    );

    // When the slot cap excludes the filter cutoff, it must be reported in `missing_cutoffs`.
    let (table_capped, missing_capped) = LiveParameterTable::for_audition(
        &snapshot,
        instance,
        &graph,
        DeviceSampleRate::DVD_QUALITY,
        None,
        Some(0),
    );
    assert!(table_capped.is_empty());
    assert_eq!(missing_capped, vec![filter_id]);
    Ok(())
}
