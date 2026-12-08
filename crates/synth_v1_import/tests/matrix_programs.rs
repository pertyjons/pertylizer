//! Matrix's sixteen single-output Control profiles and non-authoritative drafts.
use std::sync::Arc;
use synth_core::ModuleType;
use synth_project_v2::{
    format::{FormatReadLimits, LegacyProjectVersion},
    mod_matrix::ModMatrixPosition,
    scripts::ScriptDomain,
};
use synth_v1_import::{
    authoring::saved_modules::SavedModuleCount,
    conversion::{
        catalogue::Catalogue,
        matrix::*,
        scripts::{ScriptCensus, ScriptCensusIssue, ScriptSourceProfile},
        source::*,
    },
};
fn values(scripts: Option<&str>) -> PreparedMatrixValues {
    let member = scripts
        .map(|raw| format!(",\"scripts\":{raw}"))
        .unwrap_or_default();
    let source=Arc::new(SourceDocument::decode(Arc::from(format!(r#"{{"file_type":"project","version":"1.1","patch":{{"modules":[{{"id":"mmx-1","type":"mod_matrix","parameters":{{"slot_1_amount":0.75,"unrecognized":1}}{member}}}]}}}}"#)),SourceLimits {
        envelope:FormatReadLimits::DEFAULT,values:JsonValueCount::new(1000),pointer_bytes:JsonPointerBytes::new(100_000),
    }).unwrap());
    let catalogue = Catalogue::builtin().unwrap();
    MatrixReferenceCensus::capture(
        source,
        JsonPointer::parse("/patch".into()).unwrap(),
        SavedModuleCount::new(1),
    )
    .unwrap()
    .prepare_values(
        JsonPointer::parse("/patch/modules/0".into()).unwrap(),
        catalogue
            .module(LegacyProjectVersion::V1_1, ModuleType::ModMatrix)
            .unwrap(),
    )
    .unwrap()
}
#[test]
fn all_sixteen_matrix_roles_prepare_control_sources_without_module_parameter_knobs() {
    let sources: std::collections::BTreeMap<_, _> = (1..=16)
        .map(|slot| (slot.to_string(), format!("out = {slot}")))
        .collect();
    let values = values(Some(&serde_json::to_string(&sources).unwrap()));
    let programs = values.prepare_programs().unwrap();
    assert!(Arc::ptr_eq(values.source(), programs.source()));
    assert_eq!(values.module(), programs.module());
    assert_eq!(programs.programs().len(), 16);
    assert!(programs.diagnostics().is_empty());
    for (position, program) in programs.programs() {
        assert_eq!(
            program.census().profile(),
            ScriptSourceProfile::MatrixSlot(*position)
        );
        assert_eq!(program.census().domain(), ScriptDomain::Control);
        assert_eq!(
            program.census().text().as_str(),
            format!("out = {}", position.as_u8() + 1)
        );
        assert!(program.parameter_state().history().entries().is_empty());
        assert!(program.parameter_state().values().is_empty());
        assert!(program.compiler_diagnostics().is_empty());
    }
}
#[test]
fn matrix_slot_alias_failures_and_invalid_keys_have_separate_owned_dispositions() {
    let values = values(Some(
        r#"{"016":"out = 2","16":"out = missing","2":"out = 3","3":null,"0":"out = 0","17":"out = 0","-1":"out = 0","invalid":"out = 0"}"#,
    ));
    let programs = values.prepare_programs().unwrap();
    assert_eq!(programs.programs().len(), 2);
    let last = programs
        .programs()
        .get(&ModMatrixPosition::try_from(15).unwrap())
        .unwrap();
    assert_eq!(
        last.census().selected_source_path().unwrap().as_str(),
        "/patch/modules/0/scripts/016"
    );
    assert_eq!(last.census().text().as_str(), "out = 2");
    assert!(
        last.census()
            .diagnostics()
            .iter()
            .any(
                |diagnostic| diagnostic.path.as_str() == "/patch/modules/0/scripts/16"
                    && diagnostic.issue == ScriptCensusIssue::InvalidProgram
            )
    );
    assert_eq!(
        programs
            .diagnostics()
            .iter()
            .filter(|diagnostic| diagnostic.issue == ScriptCensusIssue::InvalidSlot)
            .count(),
        4
    );
    assert!(
        programs
            .diagnostics()
            .iter()
            .any(
                |diagnostic| diagnostic.path.as_str() == "/patch/modules/0/scripts/3"
                    && diagnostic.issue == ScriptCensusIssue::InvalidActiveSource
            )
    );
}
#[test]
fn matrix_dialect_rejects_root_ports_and_knobs_but_retains_failed_authoring_text() {
    let values = values(Some(
        r#"{"1":"out1 = in1","2":"param drive = 1\nout = drive"}"#,
    ));
    let programs = values.prepare_programs().unwrap();
    assert_eq!(programs.programs().len(), 2);
    for program in programs.programs().values() {
        assert!(
            program
                .compiler_diagnostics()
                .iter()
                .any(synth_script::diag::Diagnostic::is_error)
        );
        assert!(program.parameter_state().values().is_empty());
        assert!(program.events().is_empty());
    }
    let root = ScriptCensus::capture(
        values.source().clone(),
        values.module().clone(),
        ScriptSourceProfile::RootControl,
    )
    .unwrap()
    .prepare_values()
    .unwrap();
    assert!(root.compiler_diagnostics().is_empty());
}
#[test]
fn missing_empty_or_malformed_program_objects_never_fabricate_children() {
    for (raw, expected, count) in [
        (None, MatrixObjectDisposition::Missing, 0),
        (Some("{}"), MatrixObjectDisposition::Present, 0),
        (Some("null"), MatrixObjectDisposition::Invalid, 1),
    ] {
        let programs = values(raw).prepare_programs().unwrap();
        assert_eq!(programs.object_disposition(), expected);
        assert!(programs.programs().is_empty());
        assert_eq!(programs.diagnostics().len(), count);
    }
}
