//! Root source ownership and stable local reservations before graph binding.
use std::sync::Arc;
use synth_project_v2::{
    format::FormatReadLimits,
    scripts::{ScriptDomain, ScriptParameterId},
    values::ParameterKey,
};
use synth_v1_import::conversion::{scripts::*, source::*};

fn source(module: &str) -> Arc<SourceDocument> {
    Arc::new(
        SourceDocument::decode(
            Arc::from(format!(
                r#"{{"file_type":"project","version":"1.1","module":{module}}}"#
            )),
            SourceLimits {
                envelope: FormatReadLimits::DEFAULT,
                values: JsonValueCount::new(10_000),
                pointer_bytes: JsonPointerBytes::new(1_000_000),
            },
        )
        .unwrap(),
    )
}
fn capture(source: Arc<SourceDocument>, kind: ScriptSourceProfile) -> ScriptCensus {
    ScriptCensus::capture(source, JsonPointer::parse("/module".into()).unwrap(), kind).unwrap()
}
fn key(text: &str) -> ParameterKey {
    ParameterKey::try_from(text.to_owned()).unwrap()
}
fn value(prepared: &PreparedScriptValues, name: &str) -> Option<f32> {
    prepared
        .census()
        .history()
        .get(&key(name))
        .and_then(|id| prepared.parameter_state().value(id))
        .map(|value| value.as_f32())
}

#[test]
fn slot_aliases_keep_last_successful_source_or_last_failed_authoring_text() {
    for kind in [
        ScriptSourceProfile::RootControl,
        ScriptSourceProfile::RootAudio,
    ] {
        let prepared = capture(source(r#"{"scripts":{"01":"param drive = 2\nout = drive","1":"param rejected = 7\nout = missing"}}"#), kind).prepare_values().unwrap();
        assert_eq!(
            prepared.census().text().as_str(),
            "param drive = 2\nout = drive"
        );
        assert_eq!(
            prepared.census().selected_source_path().unwrap().as_str(),
            "/module/scripts/01"
        );
        assert!(prepared.census().history().get(&key("rejected")).is_some());
        assert!(
            prepared
                .census()
                .diagnostics()
                .iter()
                .any(|diagnostic| diagnostic.path.as_str() == "/module/scripts/1"
                    && diagnostic.issue == ScriptCensusIssue::InvalidProgram)
        );
        let prepared = capture(source(r#"{"scripts":{"+1":"param first = 2\nout = missing","001":"param last = 7\nout = missing"},"parameters":{"last":0.25}}"#), kind).prepare_values().unwrap();
        assert_eq!(
            prepared.census().text().as_str(),
            "param last = 7\nout = missing"
        );
        assert_eq!(
            prepared.census().selected_source_path().unwrap().as_str(),
            "/module/scripts/001"
        );
        assert_eq!(value(&prepared, "last"), Some(0.25));
        assert!(prepared.events().iter().all(|event| !event.source_active));
    }
}

#[test]
fn slot_alias_default_remaps_keep_origins_and_reset_removed_names() {
    for kind in [
        ScriptSourceProfile::RootControl,
        ScriptSourceProfile::RootAudio,
    ] {
        let prepared = capture(source(r#"{"scripts":{"+1":"param a = 2\nparam b = 3\nout = a+b","01":"param b = 8\nparam a = 9\nout = a+b"}}"#),kind).prepare_values().unwrap();
        assert_eq!(value(&prepared, "a"), Some(2.0));
        assert_eq!(value(&prepared, "b"), Some(3.0));
        assert!(prepared.events().iter().all(|event| event.disposition
            == ScriptValueDisposition::AliasDefaultCarryover
            && event.path.as_str() == "/module/scripts/+1"));
        let prepared = capture(source(r#"{"scripts":{"+1":"param drive = 2\nout = drive","01":"param other = 3\nout = other","1":"param drive = 7\nout = drive"}}"#),kind).prepare_values().unwrap();
        assert_eq!(value(&prepared, "drive"), None);
        assert_eq!(prepared.census().history().entries().len(), 2);
        assert!(prepared.events().is_empty());
        let prepared = capture(source(r#"{"scripts":{"01":"param drive = 1e39\nout = drive","1":"param drive = 7\nout = drive"}}"#), kind).prepare_values().unwrap();
        assert_eq!(value(&prepared, "drive"), None);
        assert!(
            prepared
                .census()
                .diagnostics()
                .iter()
                .any(|diagnostic| diagnostic.issue == ScriptCensusIssue::NonfiniteDefault)
        );
    }
}

#[test]
fn saved_requests_shadow_carried_defaults_but_foreign_ids_keep_them() {
    for (request, expected, shadowed) in [
        ("9", Some(9.0), true),
        ("null", None, true),
        ("1e39", None, true),
        (r#"{"sample_id":18446744073709551615}"#, Some(2.0), false),
    ] {
        let raw = format!(
            r#"{{"scripts":{{"01":"param drive = 2\nout = drive","1":"param drive = 7\nout = drive"}},"parameters":{{"drive":{request}}}}}"#
        );
        let prepared = capture(source(&raw), ScriptSourceProfile::RootControl)
            .prepare_values()
            .unwrap();
        assert_eq!(value(&prepared, "drive"), expected, "{request}");
        assert_eq!(
            prepared.events()[0].disposition,
            ScriptValueDisposition::AliasDefaultCarryover
        );
        assert_eq!(prepared.events()[0].shadowed, shadowed);
    }
}

#[test]
fn saved_knobs_preserve_finite_requests_and_report_numeric_and_choice_routes() {
    let prepared = capture(source(r#"{"scripts":{"1":"param drive = 3 [2, 10]\nparam choice = 1\nparam enabled = 0\nout1 = drive"},"parameters":{"drive":-4,"enabled":true,"choice":"unknown","retired":16777217,"negative_zero":-0.0,"bad":null,"foreign":{"sample_id":18446744073709551615}}}"#), ScriptSourceProfile::RootControl).prepare_values().unwrap();
    assert_eq!(value(&prepared, "drive"), Some(-4.0));
    assert_eq!(value(&prepared, "enabled"), Some(1.0));
    assert_eq!(value(&prepared, "choice"), Some(0.0));
    assert_eq!(value(&prepared, "retired"), Some(16_777_216.0));
    assert_eq!(
        value(&prepared, "negative_zero").unwrap().to_bits(),
        (-0.0_f32).to_bits()
    );
    assert_eq!(value(&prepared, "bad"), None);
    assert_eq!(value(&prepared, "foreign"), None);
    let event = |key: &str| {
        prepared
            .events()
            .iter()
            .find(|e| e.path.as_str() == format!("/module/parameters/{key}"))
            .unwrap()
    };
    assert_eq!(
        event("choice").disposition,
        ScriptValueDisposition::UnknownChoiceZero
    );
    assert_eq!(
        event("foreign").disposition,
        ScriptValueDisposition::ForeignSampleIdentity
    );
    assert!(!event("retired").source_active);
    assert!(event("retired").numeric_changed);
    assert!(event("drive").source_active);
    assert!(prepared.compiler_diagnostics().is_empty());
}

#[test]
fn saved_aliases_use_descriptor_precedence_and_sorted_last_write_without_rekeying_history() {
    let prepared = capture(source(r#"{"scripts":{"1":"param cutoff = 3 [2, 10] \"Drive Value\"\nout1 = cutoff"},"parameters":{"cutoff":9,"Drive Value":7,"CUTOFF":5}}"#), ScriptSourceProfile::RootControl).prepare_values().unwrap();
    assert_eq!(value(&prepared, "cutoff"), Some(9.0));
    assert_eq!(value(&prepared, "CUTOFF"), None);
    let id = prepared.census().history().get(&key("cutoff")).unwrap();
    assert!(
        prepared
            .events()
            .iter()
            .all(|event| event.parameter == Some(id) && event.source_active)
    );
    assert_eq!(
        prepared
            .events()
            .iter()
            .map(|e| e.shadowed)
            .collect::<Vec<_>>(),
        [true, true, false]
    );
    assert_eq!(prepared.parameter_state().values().len(), 1);
    assert!(
        !prepared
            .census()
            .diagnostics()
            .iter()
            .any(|diagnostic| diagnostic.issue == ScriptCensusIssue::InvalidParameterName)
    );
    // A colliding display label cannot shadow a stable source declaration name.
    let prepared = capture(source(r#"{"scripts":{"1":"param other = 2 \"drive\"\nparam drive = 1\nout1 = drive"},"parameters":{"drive":6}}"#), ScriptSourceProfile::RootControl).prepare_values().unwrap();
    assert_eq!(value(&prepared, "drive"), Some(6.0));
    assert_eq!(value(&prepared, "other"), None);
}

#[test]
fn invalid_active_requests_restore_sparse_defaults_but_foreign_identity_does_not_write() {
    for (raw, disposition, expected) in [
        ("null", ScriptValueDisposition::InvalidValue, None),
        ("1e39", ScriptValueDisposition::NonfiniteValue, None),
        (
            r#"{"sample_id":0,"extra":true}"#,
            ScriptValueDisposition::ForeignSampleIdentity,
            Some(5.0),
        ),
        (
            r#"{"sample_id":-1}"#,
            ScriptValueDisposition::InvalidValue,
            None,
        ),
    ] {
        let module = format!(
            r#"{{"scripts":{{"1":"param drive = 3 [2, 10] \"Z Value\"\nout = drive"}},"parameters":{{"drive":5,"z_value":{raw}}}}}"#
        );
        let prepared = capture(source(&module), ScriptSourceProfile::RootAudio)
            .prepare_values()
            .unwrap();
        assert_eq!(value(&prepared, "drive"), expected, "{raw}");
        assert_eq!(prepared.events()[1].disposition, disposition);
        assert_eq!(
            prepared.events()[0].shadowed,
            disposition != ScriptValueDisposition::ForeignSampleIdentity
        );
        if raw == "1e39" {
            let number =
                serde_json::to_value(prepared.events()[1].scalar_request.as_ref().unwrap())
                    .unwrap();
            assert_eq!(number["kind"], "positive_infinity");
        }
    }
    let prepared = capture(
        source(r#"{"scripts":{"1":"param drive = 3\nout = drive"}}"#),
        ScriptSourceProfile::RootAudio,
    )
    .prepare_values()
    .unwrap();
    assert_eq!(value(&prepared, "drive"), None);
    assert!(prepared.events().is_empty());
}

#[test]
fn failed_compilation_keeps_inactive_values_without_inventing_choice_or_zero_defaults() {
    let raw = source(
        r#"{"scripts":{"1":"param drive = 3\nout1 = missing"},"parameters":{"drive":4,"inactive":false,"text":"unknown","bad":1e39}}"#,
    );
    let prepared = capture(Arc::clone(&raw), ScriptSourceProfile::RootControl)
        .prepare_values()
        .unwrap();
    assert!(Arc::ptr_eq(prepared.census().source(), &raw));
    assert!(
        prepared
            .compiler_diagnostics()
            .iter()
            .any(synth_script::diag::Diagnostic::is_error)
    );
    assert!(prepared.events().iter().all(|event| !event.source_active));
    assert_eq!(value(&prepared, "drive"), Some(4.0));
    assert_eq!(value(&prepared, "inactive"), Some(0.0));
    assert_eq!(value(&prepared, "text"), None);
    assert_eq!(value(&prepared, "bad"), None);
    assert!(
        prepared
            .events()
            .iter()
            .any(|event| event.path.as_str() == "/module/parameters/text"
                && event.disposition == ScriptValueDisposition::InvalidValue)
    );
}

#[test]
fn declarations_and_inactive_saved_keys_have_deterministic_local_ids() {
    let first = capture(
        source(
            r#"{"scripts":{"1":"param z = 0.5\nparam a = 1\nout1 = z"},"parameters":{"retired":0.75,"z":0.25}}"#,
        ),
        ScriptSourceProfile::RootControl,
    );
    let second = capture(
        source(
            r#"{"parameters":{"z":0.25,"retired":0.75},"scripts":{"1":"param a = 1\nparam z = 0.5\nout1 = z"}}"#,
        ),
        ScriptSourceProfile::RootControl,
    );
    assert_eq!(first.history(), second.history());
    for (name, ordinal) in [("a", 0), ("retired", 1), ("z", 2)] {
        assert_eq!(
            first.history().get(&key(name)),
            Some(ScriptParameterId::new(ordinal))
        );
    }
    assert!(first.diagnostics().is_empty());
    assert_eq!(first.domain(), ScriptDomain::Control);
}

#[test]
fn slot_one_aliases_are_censused_and_source_remains_owned() {
    let raw = source(
        r#"{"scripts":{"01":"param wrong = 1\nout = wrong","1":"out = 0","2":"param other = 1\nout = other"},"parameters":{}}"#,
    );
    let census = capture(Arc::clone(&raw), ScriptSourceProfile::RootAudio);
    assert!(Arc::ptr_eq(census.source(), &raw));
    assert_eq!(census.module().as_str(), "/module");
    assert_eq!(census.text().as_str(), "out = 0");
    assert_eq!(census.domain(), ScriptDomain::AudioStereo);
    assert_eq!(census.history().entries().len(), 1);
    assert!(census.history().get(&key("wrong")).is_some());
    assert_eq!(
        census
            .diagnostics()
            .iter()
            .map(|d| (d.path.as_str(), &d.issue))
            .collect::<Vec<_>>(),
        vec![
            ("/module/scripts/2", &ScriptCensusIssue::IgnoredSlot),
            ("/module/scripts/01", &ScriptCensusIssue::ShadowedSource),
        ]
    );
}

#[test]
fn invalid_source_is_retained_and_does_not_erase_saved_reservations() {
    let text = "param retained = 1\nout1 = (";
    let raw = format!(
        r#"{{"scripts":{{"1":{}}},"parameters":{{"inactive":false}}}}"#,
        serde_json::to_string(text).unwrap()
    );
    let census = capture(source(&raw), ScriptSourceProfile::RootAudio);
    assert_eq!(census.text().as_str(), text);
    assert!(census.history().get(&key("retained")).is_some());
    assert!(census.history().get(&key("inactive")).is_some());
    assert!(
        census
            .diagnostics()
            .iter()
            .any(|d| d.issue == ScriptCensusIssue::ParseDiagnostic)
    );
    assert_eq!(census.domain(), ScriptDomain::AudioStereo);
}

#[test]
fn lexical_selectors_match_compiler_inputs_without_resolving_identity() {
    let text = "src a = lfo.out\nsrc b = osc-0.pitch\nsrc c = lfo-1.out\nout1 = a + b + c";
    let module = format!(
        r#"{{"scripts":{{"1":{}}}}}"#,
        serde_json::to_string(text).unwrap()
    );
    let census = capture(source(&module), ScriptSourceProfile::RootControl);
    let (compiled, diagnostics) = synth_script::compile::compile(
        text,
        &synth_script::compile::CompileOptions {
            control_ports: true,
            ..Default::default()
        },
    );
    assert!(diagnostics.is_empty(), "{diagnostics:?}");
    let compiled = compiled.unwrap();
    let mut expected = compiled
        .inputs
        .iter()
        .filter_map(|input| match input {
            synth_script::compile::SourceInput::Module {
                module,
                instance,
                member,
            } => Some((module.as_str(), *instance, member.as_str())),
            _ => None,
        })
        .collect::<Vec<_>>();
    expected.sort_unstable();
    expected.dedup();
    assert_eq!(
        census
            .selectors()
            .iter()
            .map(|s| (
                s.module().as_str(),
                s.instance().as_u32(),
                s.member().as_str()
            ))
            .collect::<Vec<_>>(),
        expected
    );
    assert_eq!(expected, vec![("lfo", 1, "out"), ("osc", 0, "pitch")]);
}

#[test]
fn missing_malformed_and_inactive_sources_have_distinct_dispositions() {
    for (module, issue, path) in [
        ("{}", ScriptCensusIssue::MissingScripts, "/module/scripts"),
        (
            r#"{"scripts":null}"#,
            ScriptCensusIssue::InvalidScripts,
            "/module/scripts",
        ),
        (
            r#"{"scripts":{}}"#,
            ScriptCensusIssue::MissingActiveSource,
            "/module/scripts/1",
        ),
        (
            r#"{"scripts":{"1":12}}"#,
            ScriptCensusIssue::InvalidActiveSource,
            "/module/scripts/1",
        ),
    ] {
        let census = capture(source(module), ScriptSourceProfile::RootControl);
        assert_eq!(census.text().as_str(), "");
        assert_eq!(
            census.diagnostics(),
            &[ScriptCensusDiagnostic {
                path: JsonPointer::parse(path.into()).unwrap(),
                issue
            }]
        );
    }
    let census = capture(
        source(r#"{"scripts":{"2":"out = 1"},"parameters":{"bad/key":1,"good":null}}"#),
        ScriptSourceProfile::RootControl,
    );
    assert_eq!(census.text().as_str(), "");
    assert_eq!(census.history().entries().len(), 1);
    assert!(census.history().get(&key("good")).is_some());
    assert!(
        census
            .diagnostics()
            .iter()
            .any(|d| d.path.as_str() == "/module/parameters/bad~1key"
                && d.issue == ScriptCensusIssue::InvalidParameterName)
    );
    assert!(matches!(
        ScriptCensus::capture(
            source("null"),
            JsonPointer::parse("/module".into()).unwrap(),
            ScriptSourceProfile::RootControl
        ),
        Err(ScriptCensusError::Location)
    ));
}
