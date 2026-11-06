//! The crate can be deleted, and it reaches nothing it may not.
//!
//! The Phase 1 exit gate's last bullet is "the crate can be deleted without affecting V1
//! behavior or public APIs". That is a claim about coupling, and coupling is what rots
//! first, so it is checked from the manifests rather than asserted in prose. Two halves:
//! only named non-shipping consumers depend on this crate, and it depends on nothing the work list
//! forbids. An earlier form of this check tested only the first, which would have passed
//! while the crate imported the GUI.

use std::path::{Path, PathBuf};

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(Path::parent)
        .expect("the crate sits two levels below the workspace root")
        .to_path_buf()
}

fn read(path: &Path) -> String {
    std::fs::read_to_string(path).unwrap_or_else(|e| panic!("cannot read {}: {e}", path.display()))
}

/// The application measurement consumer's dev-dependency exception.
///
/// EVD-0014 compares V1 against V2, and EVD-0016 embeds the V2 quantum in its
/// release-platform artifact. Neither can do that without linking the
/// experimental crate into a non-shipping target. Cargo forbids an optional
/// dev-dependency, so the exception has to be named here instead.
const MEASUREMENT_CONSUMER: &str = "pertylizer";

/// Project's physical-clock oracle is test-only; its normal model stays independent.
const PROJECT_CONFORMANCE_CONSUMER: &str = "synth_project_v2";
const PROJECT_CONFORMANCE_DECLARATION: &str =
    r#"synth_engine_v2 = { path = "../synth_engine_v2", default-features = false }"#;
const PROJECT_CONFORMANCE_SOURCE: &str = "tests/document.rs";
const PROJECT_MIXED_CONFORMANCE_FEATURE: &str = "mixed-source-rehearsal";

/// The **exact** line the measurement exception is permitted to be.
///
/// Pinning the literal rather than classifying tables is deliberate. TOML has
/// many valid spellings of the same dependency — a quoted key, a sub-table, a
/// target-specific table, a renamed package, single or double quotes — and an
/// earlier form of this check tried to recognise them all and kept missing one.
/// A scan for a *grammar* fails open; a scan for a *literal* fails closed. Any
/// other spelling changes either the occurrence count or this line, and either
/// one fails the test.
///
/// Changing the dependency's form therefore means changing this constant, which
/// is the point: a named exception to a phase gate should not be quietly
/// reshaped.
const PERMITTED_DECLARATION: &str = r#"synth_engine_v2 = { path = "../synth_engine_v2" }"#;

/// The **exact** line the Phase 4 lowering exception is permitted to be.
///
/// Pinned for the same reason as the declaration above, and separately from it
/// because the two are different exceptions with different strengths: the
/// dev-dependency reaches only harnesses that do not ship, while this one is a
/// normal edge that a feature can switch on. ADR-0056 selects it.
const PERMITTED_OPTIONAL_DECLARATION: &str =
    r#"synth_engine_v2 = { path = "../synth_engine_v2", optional = true }"#;

/// The original base feature enabling the optional edge.
///
/// ADR-0088 adds one exact default-off mixed application forwarding rule;
/// both names and that rule are checked below.
const LOWERING_FEATURE: &str = "pertylizer/v2-lowering";

/// The same feature, unqualified, as the consumer's own `[features]` table spells it.
const LOWERING_FEATURE_NAME: &str = "v2-lowering";

/// ADR-0088 permits exactly this default-off forwarding route.
const MIXED_APP_FEATURE_NAME: &str = "v2-mixed-app";

/// The module tree the lowering feature gates.
///
/// Files under this prefix may name the experimental crate; other files need
/// a named harness permission. Line-leading literal `#[path]` edges into this
/// prefix are audited separately. This is an inventory check, not a Rust resolver;
/// it does not cover `cfg_attr`, alternate token spellings or macro expansion.
/// A prefix rather than a file list because the lowerer is
/// a growing module tree, and a list would have to be edited for every file it
/// gains — which is the kind of edit that gets made without thought.
const LOWERING_MODULE_PREFIX: &str = "src/lowering/";

/// The only files permitted to reach the experimental crate from that consumer.
///
/// This is what keeps the exception from widening into a real coupling: the
/// dependency may exist, but only these named targets and the Linux harness's
/// named support modules may name it, and none ships. The PCM shim has one
/// separately pinned indirect include into the lowering subtree.
const MEASUREMENT_HARNESSES: [&str; 19] = [
    "examples/evd_0013_equivalence.rs",
    "examples/evd_0014_cost.rs",
    "examples/evd_0016_cpal_timestamps.rs",
    "examples/v2_cpal_output.rs",
    "examples/v2_live_session.rs",
    "examples/support/v2_pcm.rs",
    "examples/support/v2_duplex.rs",
    "examples/support/v2_input_host/swaps.rs",
    "examples/support/v2_plan_transfer.rs",
    "examples/support/v2_loop_journal.rs",
    "examples/support/v2_input_host.rs",
    "examples/support/v2_input_driver.rs",
    "examples/support/v2_input_host/tests.rs",
    "examples/support/v2_input_host/source.rs",
    "examples/support/v2_input_host/archive.rs",
    "examples/support/v2_input_host/prepare.rs",
    "examples/support/v2_input_host/managed.rs",
    "examples/support/v2_input_host/audition.rs",
    "examples/support/v2_input_host/metronome.rs",
];

const PCM_SHARED_SHIM: &str = "examples/support/v2_pcm.rs";
const PCM_SHARED_SOURCE: &str = "src/lowering/pcm.rs";

fn is_pcm_shared_shim(relative: &str, body: &str) -> bool {
    if relative != PCM_SHARED_SHIM {
        return false;
    }
    let code: Vec<_> = body
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with("//"))
        .collect();
    assert_eq!(
        code,
        [
            r#"#[path = "../../src/lowering/pcm.rs"]"#,
            "mod shared;",
            "pub use shared::*;"
        ],
        "the one indirect PCM shim must keep its exact target and re-export"
    );
    true
}

fn harness_has_v2_use(relative: &str, body: &str) -> bool {
    // Check the exact shim even when a comment also mentions the crate name.
    let shared_shim = is_pcm_shared_shim(relative, body);
    body.contains("synth_engine_v2") || shared_shim
}

#[test]
fn the_shared_shim_pin_rejects_extra_items_even_with_a_direct_name_mention() {
    let consumer = repo_root().join("crates").join(MEASUREMENT_CONSUMER);
    let valid = read(&consumer.join(PCM_SHARED_SHIM));
    assert!(harness_has_v2_use(PCM_SHARED_SHIM, &valid));
    let changed = format!("// synth_engine_v2\n{valid}\npub const UNPERMITTED: bool = true;\n");
    assert!(std::panic::catch_unwind(|| harness_has_v2_use(PCM_SHARED_SHIM, &changed)).is_err());
}

fn permits_lowering_path(source: &str, target: &str) -> bool {
    source.starts_with(LOWERING_MODULE_PREFIX)
        || (source == PCM_SHARED_SHIM && target == PCM_SHARED_SOURCE)
}

#[test]
fn line_leading_lowering_path_attributes_keep_declared_entry_points() {
    let consumer = repo_root().join("crates").join(MEASUREMENT_CONSUMER);
    let canonical = consumer.canonicalize().expect("consumer exists");
    let lowering = canonical.join("src/lowering");
    let mut shared_includes = 0;
    for source in rust_sources(&consumer) {
        let relative = source
            .strip_prefix(&consumer)
            .expect("consumer source")
            .to_string_lossy()
            .replace('\\', "/");
        for line in read(&source).lines() {
            let Some(attribute) = line.trim().strip_prefix("#[path") else {
                continue;
            };
            let (_, quoted) = attribute
                .split_once('"')
                .expect("literal path opening quote");
            let (path, _) = quoted.split_once('"').expect("literal path closing quote");
            let target = source
                .parent()
                .expect("source directory")
                .join(path)
                .canonicalize()
                .expect("literal path target exists");
            if target.starts_with(&lowering) {
                let target = target
                    .strip_prefix(&canonical)
                    .expect("consumer target")
                    .to_string_lossy()
                    .replace('\\', "/");
                assert!(
                    permits_lowering_path(&relative, &target),
                    "{relative} includes {target} outside the permitted feature or harness boundary"
                );
                if relative == PCM_SHARED_SHIM {
                    shared_includes += 1;
                }
            }
        }
    }
    assert_eq!(
        shared_includes, 1,
        "the single shared PCM include must actually be checked"
    );
    assert!(!permits_lowering_path(
        "src/audio/backend.rs",
        PCM_SHARED_SOURCE
    ));
    assert!(!permits_lowering_path(
        "examples/unlisted.rs",
        PCM_SHARED_SOURCE
    ));
    assert!(!permits_lowering_path(
        PCM_SHARED_SHIM,
        "src/lowering/mixed/mod.rs"
    ));
}

/// Nothing that ships depends on the experimental crate, and the one thing that
/// may is a measurement harness.
///
/// # Why this is narrower than "nothing names it at all"
///
/// The Phase 1 exit gate's bullet is "the crate can be deleted without affecting
/// V1 behavior or public APIs", and the earlier form of this check enforced it
/// by forbidding the *name* anywhere in any manifest. That is stricter than the
/// bullet: a dev-dependency reached only by an example affects neither V1's
/// behaviour nor any public API, and deleting the crate would delete the
/// harnesses with it — which is correct, since they exist to measure it.
///
/// So the check keeps the original manifest-wide scan, which has no false
/// negatives, and carves out exactly one occurrence in exactly one crate. The
/// companion test then requires that occurrence to be used only by the
/// harnesses, which is what makes the exception falsifiable rather than a hole.
/// Ask Cargo, rather than the manifest text, who depends on this crate.
///
/// `--edges` selects which dependency kinds count and `--invert` lists the
/// crates that reach the named one. The output's first line is the crate
/// itself; every later line is a dependent.
fn dependents(edges: &str) -> Vec<String> {
    dependents_with_features(edges, &[])
}

/// The same question, asked with extra features switched on.
///
/// Separate from [`dependents`] because the two carry different claims.
/// `dependents` asks what a **default** build links, which is the sentence that
/// holds the Phase 1 exit gate's deletability claim. This one asks what a build
/// that opts in links, which is what stops ADR-0056's exception from being a
/// hole: without it the default answer would stay empty while any number of
/// crates linked the experimental crate behind features, and nothing would say so.
fn dependents_with_features(edges: &str, features: &[&str]) -> Vec<String> {
    let flags: Vec<String> = features
        .iter()
        .flat_map(|f| ["--features".to_owned(), (*f).to_owned()])
        .collect();
    let borrowed: Vec<&str> = flags.iter().map(String::as_str).collect();
    dependents_with_flags(edges, &borrowed)
}

/// The same question again, with arbitrary resolution flags appended.
///
/// Split out because `--all-features` is a flag rather than a feature name, and
/// the strongest form of the question — does *any* feature add an edge — can
/// only be asked with it.
fn dependents_with_flags(edges: &str, flags: &[&str]) -> Vec<String> {
    let cargo = std::env::var("CARGO").unwrap_or_else(|_| "cargo".to_owned());
    let mut command = std::process::Command::new(cargo);
    let output = command
        .args([
            "tree",
            "--workspace",
            "--edges",
            edges,
            "--invert",
            "synth_engine_v2",
            // Every target, not just this machine's. Cargo resolves for the host
            // by default, so a `[target.'cfg(windows)'.dependencies]` entry is
            // invisible on Linux — a shipping dependency that would prevent
            // deletion, reported as absent. This was found by probing, not by
            // reading: the earlier form of this call passed while a Windows-only
            // dependency on the crate sat in the manifest.
            "--target",
            "all",
            // Plain text, whatever the environment asks for. CI sets
            // `CARGO_TERM_COLOR=always`, under which Cargo wraps the tree glyphs
            // and kind headers in ANSI escapes; the parser below then reads an
            // escape-prefixed `└──` as a crate name and every dependent
            // disappears behind it. Found when CI failed on a test that passed
            // locally, not by reading.
            "--color",
            "never",
        ])
        // After the subcommand, not before it: `cargo --features X tree` is not a
        // valid invocation and fails before Cargo resolves anything, which would
        // make this check pass on an error rather than on an empty answer.
        .args(flags.iter().copied())
        .current_dir(repo_root())
        .output()
        .expect("cargo tree runs");
    assert!(
        output.status.success(),
        "cargo tree --edges {edges} {flags:?} failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8_lossy(&output.stdout)
        .lines()
        .skip(1)
        .map(str::trim)
        // The kind headers `cargo tree` prints between groups.
        .filter(|line| !line.is_empty() && !line.starts_with('['))
        .map(|line| {
            line.trim_start_matches(['└', '├', '─', '│', ' '])
                .split_whitespace()
                .next()
                .unwrap_or("")
                .to_owned()
        })
        .filter(|name| !name.is_empty())
        // The same approved package can occur through several dev-only paths.
        // Count consumers, not traversal paths, without widening the allowlist.
        .collect::<std::collections::BTreeSet<_>>()
        .into_iter()
        .collect()
}

/// Nothing that ships depends on the experimental crate.
///
/// # Why this asks Cargo instead of reading the manifests
///
/// The Phase 1 exit gate's bullet is "the crate can be deleted without affecting
/// V1 behavior or public APIs". An earlier form of this check enforced it by
/// forbidding the crate's *name* anywhere in any `crates/*/Cargo.toml`, and a
/// later one classified dependency tables — and both were scans for a spelling.
/// TOML has many valid spellings of one dependency: a quoted key, a sub-table, a
/// target-specific table, a renamed package, a `[workspace.dependencies]` alias
/// inherited by a member, and string escapes inside any of them. A scan for a
/// grammar fails **open**, one spelling at a time.
///
/// `cargo tree --edges normal --invert` answers the question Cargo itself
/// resolves: which crates reach this one through edges that build and ship.
/// Aliases, inheritance and escapes are already resolved by the time it
/// answers, so there is no spelling left to miss.
#[test]
fn nothing_that_ships_depends_on_the_experimental_crate() {
    let shipping = dependents("normal");
    assert!(
        shipping.is_empty(),
        "these crates reach the experimental crate through a shipping edge, so it can no \
         longer be deleted: {shipping:?}"
    );
    // `build` is a separate edge kind and is equally fatal to deletability.
    let building = dependents("build");
    assert!(
        building.is_empty(),
        "these crates reach the experimental crate through a build-dependency edge: \
         {building:?}"
    );
}

/// Only the named measurement and Project conformance consumers may reach it.
///
/// The dev edge is where the measurement exceptions live: EVD-0014 requires
/// both engines in one binary, while EVD-0016 reads V2's quantum. Cargo forbids
/// an optional dev-dependency, so a feature gate is not available. Resolved by
/// Cargo for the same reason as above.
#[test]
fn only_named_nonshipping_consumers_reach_it_by_default() {
    let all = dependents("normal,build,dev");
    assert_eq!(
        all,
        vec![
            MEASUREMENT_CONSUMER.to_owned(),
            PROJECT_CONFORMANCE_CONSUMER.to_owned()
        ],
        "only the named measurement and project conformance dev-dependencies are permitted"
    );
}

/// Pin the test-only oracle's spelling and source, as for the measurement edge.
/// Normal/build edges remain forbidden by the resolved default/all-feature checks.
#[test]
fn only_project_conformance_tests_may_name_the_project_oracle() {
    let consumer = repo_root()
        .join("crates")
        .join(PROJECT_CONFORMANCE_CONSUMER);
    let manifest = read(&consumer.join("Cargo.toml"));
    assert_eq!(
        manifest.matches("synth_engine_v2").count(),
        3,
        "one exact dev declaration and one opt-in conformance feature; aliases refuse"
    );
    assert_eq!(
        manifest
            .lines()
            .filter(|line| line.trim() == PROJECT_CONFORMANCE_DECLARATION)
            .count(),
        1
    );
    assert_eq!(
        manifest
            .lines()
            .filter(|line| line.trim()
                == "mixed-source-rehearsal = [\"synth_engine_v2/mixed-transfer-rehearsal\"]")
            .count(),
        1
    );
    assert_eq!(
        manifest.matches("mixed-source-rehearsal").count(),
        1,
        "the conformance feature is never enabled by a default feature"
    );
    let mut section = "";
    for line in manifest.lines().map(str::trim) {
        if line.starts_with('[') && line.ends_with(']') {
            section = line;
        }
        if line == PROJECT_CONFORMANCE_DECLARATION || line == "ringbuf = { workspace = true }" {
            assert_eq!(section, "[dev-dependencies]");
        }
    }
    assert_eq!(manifest.matches("ringbuf").count(), 1);
    let mut named_sources = Vec::new();
    for path in rust_sources(&consumer) {
        if read(&path).contains("synth_engine_v2") {
            named_sources.push(
                path.strip_prefix(&consumer)
                    .unwrap()
                    .to_string_lossy()
                    .replace('\\', "/"),
            );
        }
    }
    named_sources.sort();
    assert_eq!(
        named_sources,
        vec![
            PROJECT_CONFORMANCE_SOURCE.to_owned(),
            "tests/recording_exact.rs".to_owned(),
            "tests/sampler_runtime_bridge.rs".to_owned(),
            "tests/support/exact_recording_backend.rs".to_owned(),
            "tests/support/owned_patch.rs".to_owned(),
            "tests/support/owned_patch_application.rs".to_owned(),
            "tests/support/owned_patch_cases.rs".to_owned(),
            "tests/support/owned_patch_core_original.rs".to_owned(),
            "tests/support/owned_patch_core_storage.rs".to_owned(),
            "tests/support/owned_patch_core_storage_tests.rs".to_owned(),
            "tests/support/owned_patch_distortion_cases.rs".to_owned(),
            "tests/support/owned_patch_effect_cases.rs".to_owned(),
            "tests/support/owned_patch_effects.rs".to_owned(),
            "tests/support/owned_patch_effects_original.rs".to_owned(),
            "tests/support/owned_patch_graph_aux_original.rs".to_owned(),
            "tests/support/owned_patch_ir_original.rs".to_owned(),
            "tests/support/owned_patch_ir_storage.rs".to_owned(),
            "tests/support/owned_patch_ir_storage_tests.rs".to_owned(),
            "tests/support/owned_patch_jobs.rs".to_owned(),
            "tests/support/owned_patch_mixed.rs".to_owned(),
            "tests/support/owned_patch_modulation.rs".to_owned(),
            "tests/support/owned_patch_modulation_cases.rs".to_owned(),
            "tests/support/owned_patch_native_dsp.rs".to_owned(),
            "tests/support/owned_patch_native_kinds.rs".to_owned(),
            "tests/support/owned_patch_note_corpus.rs".to_owned(),
            "tests/support/owned_patch_pcm.rs".to_owned(),
            "tests/support/owned_patch_pcm_tests.rs".to_owned(),
            "tests/support/owned_patch_program_storage.rs".to_owned(),
            "tests/support/owned_patch_program_storage_tests.rs".to_owned(),
            "tests/support/owned_patch_project_graph.rs".to_owned(),
            "tests/support/owned_patch_project_graph_tests.rs".to_owned(),
            "tests/support/owned_patch_runtime.rs".to_owned(),
            "tests/support/owned_patch_runtime_capture.rs".to_owned(),
            "tests/support/owned_patch_runtime_capture_tests.rs".to_owned(),
            "tests/support/owned_patch_runtime_family.rs".to_owned(),
            "tests/support/owned_patch_runtime_running_tests.rs".to_owned(),
            "tests/support/owned_patch_runtime_tests.rs".to_owned(),
            "tests/support/owned_patch_sampler_original.rs".to_owned(),
            "tests/support/owned_patch_saved_passes.rs".to_owned(),
            "tests/support/owned_patch_saved_resources.rs".to_owned(),
            "tests/support/owned_patch_source_storage.rs".to_owned(),
            "tests/support/owned_patch_source_storage_tests.rs".to_owned(),
            "tests/support/owned_patch_sources.rs".to_owned(),
            "tests/support/sampler_bank_original.rs".to_owned(),
            "tests/support/sampler_core_bridge.rs".to_owned(),
        ],
        "only the named integration conformance tests may name Sound Core; normal model sources may not"
    );
}

/// Only the measurement harnesses **mention** the experimental crate.
///
/// Without this, the exception would be a hole rather than an exception: the
/// manifest would permit a dependency that any file in the crate could then
/// quietly use.
///
/// # What it establishes, and what it does not
///
/// It is a scan for a literal name, and it claims no more than that. It shows
/// which files spell `synth_engine_v2`, which — given the pinned declaration
/// above, so there is no alias to import under — is the only way a file can
/// reach it directly. It does **not** establish reachability: a harness could
/// re-export what it imports, and another module could then use it without
/// naming the crate. The PCM shim is one intentional indirect path, pinned
/// below together with its target and re-export. Line-leading `#[path]` edges into
/// lowering are checked separately; `cfg_attr`, alternate token spellings,
/// arbitrary macro expansion and item re-export
/// reachability would still require resolving the item graph, not this scan.
#[test]
fn only_the_measurement_harnesses_reach_the_experimental_crate() {
    let consumer = repo_root().join("crates").join(MEASUREMENT_CONSUMER);
    let manifest = read(&consumer.join("Cargo.toml"));
    if !manifest.contains("synth_engine_v2") {
        // No exception is in force, so there is nothing to constrain.
        return;
    }

    // The declaration is pinned to the crate's own name, so a source file that
    // reaches it has to write that name. Without this, an alias would let a file
    // import the crate as `whatever::...` and the scan below would not see it.
    //
    // This does **not** prove the manifest names the crate nowhere else — Cargo
    // answers that, in the previous test. It establishes one narrower thing: the
    // spelling a source file would have to use.
    let declared = manifest
        .lines()
        .filter(|line| line.trim() == PERMITTED_DECLARATION)
        .count();
    assert_eq!(
        declared, 1,
        "the measurement dev-dependency must be declared exactly once, as \
         `{PERMITTED_DECLARATION}`, so the source scan below can rely on the name"
    );

    // ADR-0056's fifth consequence. The optional edge is pinned separately from
    // the dev edge because it is a different exception: this one is a normal
    // dependency that a feature switches on, and reshaping it quietly would
    // reshape what ships.
    let declared_optional = manifest
        .lines()
        .filter(|line| line.trim() == PERMITTED_OPTIONAL_DECLARATION)
        .count();
    assert_eq!(
        declared_optional, 1,
        "the lowering dependency must be declared exactly once, as \
         `{PERMITTED_OPTIONAL_DECLARATION}`, so the source scan below can rely on the name"
    );

    // The module tree may name the crate only because a feature gates it. If the
    // gate is removed the tree becomes ordinary library code, the scan below keeps
    // permitting it, and the crate reaches a default build with nothing objecting.
    let lib = read(&consumer.join("src").join("lib.rs"));
    // `test` rides beside the feature so that `cargo test --workspace` — which resolves
    // default features and would otherwise never compile the module — actually runs the
    // lowering tests. It adds no shipping reach: a `cfg(test)` build is not a build that
    // ships, and the crate it reaches there is the dev-dependency this file already permits.
    // An independent review found the tests ungated without it.
    assert!(
        lib.contains("#[cfg(any(feature = \"v2-lowering\", test))]\npub mod lowering;"),
        "the lowering module must be gated on the v2-lowering feature or a test build; \
         without the gate the permitted module tree below would reach a default build"
    );

    let mut offenders = Vec::new();
    let mut harnesses_found = 0_usize;
    let mut lowering_found = 0_usize;
    for path in rust_sources(&consumer) {
        let relative = path
            .strip_prefix(&consumer)
            .unwrap_or(&path)
            .to_string_lossy()
            .replace('\\', "/");
        let body = read(&path);
        let uses = body.contains("synth_engine_v2");
        if MEASUREMENT_HARNESSES.contains(&relative.as_str()) {
            if harness_has_v2_use(&relative, &body) {
                harnesses_found += 1;
            }
        } else if relative.starts_with(LOWERING_MODULE_PREFIX) {
            if uses {
                lowering_found += 1;
            }
        } else if uses {
            offenders.push(relative);
        }
    }

    assert!(
        offenders.is_empty(),
        "the experimental crate is a measurement-only dev-dependency, but these files reach \
         it: {offenders:?}"
    );
    assert_eq!(
        harnesses_found,
        MEASUREMENT_HARNESSES.len(),
        "the dev-dependency is declared but the named harnesses do not use it, so this check \
         would pass vacuously"
    );
    assert!(
        lowering_found > 0,
        "the lowering dependency is declared but no file under `{LOWERING_MODULE_PREFIX}` uses \
         it, so the permitted prefix would pass vacuously"
    );
}

/// Enabling the lowering feature adds exactly one dependent, and no other.
///
/// This is ADR-0056's second consequence, and the control on its exception. The
/// default-features check above is what carries the Phase 1 exit gate's
/// deletability claim, and on its own it is now weaker than it reads: an optional
/// dependency that no default feature enables is invisible to it, so any number
/// of crates could link the experimental crate behind features while it still
/// reported an empty answer. Asking Cargo again with the one permitted feature
/// switched on is what sees them.
///
/// It asserts the whole list rather than membership, so a second consumer appears
/// as a failure rather than as an unremarked extra line.
#[test]
fn enabling_the_lowering_feature_adds_exactly_one_dependent() {
    let shipping = dependents_with_features("normal", &[LOWERING_FEATURE]);
    assert_eq!(
        shipping,
        vec![MEASUREMENT_CONSUMER.to_owned()],
        "`{LOWERING_FEATURE}` may add exactly one normal dependent, and only \
         `{MEASUREMENT_CONSUMER}`"
    );

    // A build edge is as fatal to deletability as a normal one, and the feature
    // must not have created one.
    let building = dependents_with_features("build", &[LOWERING_FEATURE]);
    assert!(
        building.is_empty(),
        "`{LOWERING_FEATURE}` created a build-dependency edge: {building:?}"
    );
}

/// **No** feature of **any** workspace crate adds a second dependent.
///
/// The check above names one feature, and an independent review found that
/// naming is exactly its weakness: a second optional edge — another crate's own
/// non-default feature, a second feature inside the consumer, or a renamed
/// dependency — is invisible to an invocation that enables only
/// `v2-lowering`, so that check would keep reporting one dependent while two
/// existed. `--all-features` enables every feature of every workspace member at
/// once, so an edge that any feature combination can switch on is switched on
/// here.
///
/// This is the assertion that actually carries ADR-0056's second consequence;
/// the named-feature check above carries the narrower claim that the *permitted*
/// feature does what the record says it does.
#[test]
fn no_feature_of_any_crate_adds_a_second_dependent() {
    let shipping = dependents_with_flags("normal", &["--all-features"]);
    assert_eq!(
        shipping,
        vec![MEASUREMENT_CONSUMER.to_owned()],
        "with every workspace feature enabled, exactly one crate may reach the experimental \
         crate through a normal edge, and only `{MEASUREMENT_CONSUMER}`"
    );

    let building = dependents_with_flags("build", &["--all-features"]);
    assert!(
        building.is_empty(),
        "some feature created a build-dependency edge: {building:?}"
    );
}

/// Only the two ADR-0088 features activate the optional dependency.
///
/// The two tree checks above cannot see this. `--all-features` enables every feature at once,
/// so a second feature that also activates the dependency produces the *same* single
/// dependent and every assertion stays green — an independent review found exactly that.
/// What distinguishes one activating feature from two is not the resolved graph but the
/// feature table, so this reads the table.
///
/// The scan is for the crate's **name**, not for one activation syntax. An earlier form
/// matched `dep:synth_engine_v2` alone, and an independent review pointed out that Cargo has
/// more than one way to switch an optional dependency on: `foo = ["synth_engine_v2/some-feature"]`
/// activates it through the strong dependency-feature syntax and contains no `dep:` at all.
/// Matching the bare name covers every spelling that can name the crate, and consequence 7's
/// literal pinning of both declarations is what rules out a renamed alias naming it under some
/// other word.
///
/// A **forwarded** activation is a feature list containing `v2-lowering`, which would let an
/// innocuous-looking feature switch the edge on at one remove. ADR-0088 permits only
/// the exact `v2-mixed-app` declaration and refuses all other forwarders.
#[test]
fn only_the_lowering_feature_activates_the_optional_dependency() {
    let manifest = read(
        &repo_root()
            .join("crates")
            .join(MEASUREMENT_CONSUMER)
            .join("Cargo.toml"),
    );

    // The `[features]` table, up to whichever table follows it.
    let table = manifest
        .split_once("\n[features]\n")
        .map(|(_, rest)| rest.split("\n[").next().unwrap_or(rest))
        .unwrap_or_default();
    assert!(
        !table.is_empty(),
        "the consumer must declare a [features] table for this check to mean anything"
    );

    let feature_name = |line: &str| -> Option<String> {
        let (name, _) = line.split_once('=')?;
        let name = name.trim();
        (!name.is_empty() && !name.starts_with('#')).then(|| name.to_owned())
    };

    // A feature's value list may span lines, so track which feature each line belongs to.
    let mut current: Option<String> = None;
    let mut direct = Vec::new();
    let mut forwarding = Vec::new();
    for line in table.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with('#') {
            continue;
        }
        if let Some(name) = feature_name(trimmed) {
            current = Some(name);
        }
        let Some(name) = current.clone() else {
            continue;
        };
        if trimmed.contains("synth_engine_v2") {
            direct.push(name.clone());
        }
        // The declaration line of `v2-lowering` itself is not a forward to it.
        if trimmed.contains(LOWERING_FEATURE_NAME) && name != LOWERING_FEATURE_NAME {
            forwarding.push(name);
        }
    }
    direct.dedup();
    forwarding.dedup();

    assert_eq!(
        direct,
        vec![
            LOWERING_FEATURE_NAME.to_owned(),
            MIXED_APP_FEATURE_NAME.to_owned()
        ],
        "only the two ADR-0088 features may activate the optional dependency"
    );
    assert_eq!(
        forwarding,
        vec![MIXED_APP_FEATURE_NAME.to_owned()],
        "only ADR-0088's named feature may forward to the lowering feature"
    );
    assert!(
        table.lines().any(|line| line.trim()
            == r#"v2-mixed-app = ["v2-lowering", "synth_engine_v2/mixed-transfer-rehearsal"]"#),
        "the mixed application forwarding rule must retain its exact approved shape"
    );
}

/// ADR-0078's non-shipping rehearsal feature.
const REHEARSAL_FEATURE: &str = "mixed-transfer-rehearsal";

/// The one feature the rehearsal may switch on beside itself.
const REHEARSAL_PREREQUISITE: &str = "simulated-ingress";

/// Ask Cargo which features it resolves for `synth_engine_v2` when `package` is built
/// with `flags`, over every target and every edge kind. One entry per node Cargo
/// printed for the crate, each a sorted feature list; empty when `package` does not
/// reach the crate.
///
/// Cargo, not the manifest text, answers: `default`, every forward through another
/// feature, a renamed or inherited dependency, and a `dep/feature` activation are
/// already resolved by the time it prints `{f}`, so no spelling is left to miss.
fn resolved_experimental_features(package: Option<&str>, flags: &[&str]) -> Vec<Vec<String>> {
    let cargo = std::env::var("CARGO").unwrap_or_else(|_| "cargo".to_owned());
    let mut command = std::process::Command::new(cargo);
    command.arg("tree");
    match package {
        Some(package) => command.args(["--package", package]),
        None => command.arg("--workspace"),
    };
    let output = command
        .args([
            "--edges",
            "normal,build,dev",
            "--target",
            "all",
            "--prefix",
            "none",
            "--format",
            "{p}|{f}",
            "--color",
            "never",
        ])
        .args(flags.iter().copied())
        .current_dir(repo_root())
        .output()
        .expect("cargo tree runs");
    assert!(
        output.status.success(),
        "cargo tree {package:?} {flags:?} failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let mut resolved: Vec<Vec<String>> = String::from_utf8_lossy(&output.stdout)
        .lines()
        .filter_map(|line| line.split_once('|'))
        .filter(|(node, _)| node.split_whitespace().next() == Some("synth_engine_v2"))
        .map(|(_, features)| {
            // A repeated node is suffixed ` (*)`; the feature list precedes it.
            let mut features: Vec<String> = features
                .trim()
                .trim_end_matches("(*)")
                .split(',')
                .map(str::trim)
                .filter(|feature| !feature.is_empty())
                .map(str::to_owned)
                .collect();
            features.sort();
            features
        })
        .collect();
    resolved.sort();
    resolved.dedup();
    resolved
}

/// Every workspace member, as Cargo lists them.
fn workspace_members() -> Vec<String> {
    let cargo = std::env::var("CARGO").unwrap_or_else(|_| "cargo".to_owned());
    let output = std::process::Command::new(cargo)
        .args([
            "tree",
            "--workspace",
            "--depth",
            "0",
            "--edges",
            "normal",
            "--prefix",
            "none",
            "--format",
            "{p}",
            "--color",
            "never",
        ])
        .current_dir(repo_root())
        .output()
        .expect("cargo tree runs");
    assert!(
        output.status.success(),
        "cargo tree --workspace --depth 0 failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let mut members: Vec<String> = String::from_utf8_lossy(&output.stdout)
        .lines()
        .filter_map(|line| line.split_whitespace().next())
        .map(str::to_owned)
        .collect();
    members.sort();
    members.dedup();
    members
}

/// Every feature `package` declares, as Cargo resolves them under `--all-features`.
fn declared_features(package: &str) -> Vec<String> {
    let cargo = std::env::var("CARGO").unwrap_or_else(|_| "cargo".to_owned());
    let output = std::process::Command::new(cargo)
        .args([
            "tree",
            "--package",
            package,
            "--all-features",
            "--depth",
            "0",
            "--edges",
            "normal",
            "--prefix",
            "none",
            "--format",
            "{f}",
            "--color",
            "never",
        ])
        .current_dir(repo_root())
        .output()
        .expect("cargo tree runs");
    assert!(
        output.status.success(),
        "cargo tree --package {package} --all-features failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let mut features: Vec<String> = String::from_utf8_lossy(&output.stdout)
        .lines()
        .flat_map(|line| line.split(','))
        .map(str::trim)
        .filter(|feature| !feature.is_empty())
        .map(str::to_owned)
        .collect();
    features.sort();
    features.dedup();
    features
}

/// The feature sets a build of `package` can select: its default set, none, each declared
/// feature alone with and without the defaults, and all of them at once.
fn feature_sets(package: &str) -> Vec<Vec<String>> {
    let mut sets = vec![Vec::new(), vec!["--no-default-features".to_owned()]];
    for feature in declared_features(package) {
        if feature == "default" {
            continue;
        }
        sets.push(vec!["--features".to_owned(), feature.clone()]);
        sets.push(vec![
            "--no-default-features".to_owned(),
            "--features".to_owned(),
            feature,
        ]);
    }
    // Last, so a failure names the single feature that forwards before the union does.
    sets.push(vec!["--all-features".to_owned()]);
    sets
}

/// The mixed transfer rehearsal stays opt-in: Cargo's own feature resolution shows it is
/// not a default, forwards only to its prerequisite, is forwarded by no other feature of
/// the crate, and is forwarded only by the named application route or the named
/// development-only project conformance feature.
///
/// # Why this asks Cargo instead of reading the manifests
///
/// An earlier form searched the manifests for the feature's name. That proves only a
/// spelling: it cannot see `default` reaching the feature through another feature, a
/// renamed dependency's `alias/feature` activation, or a `[workspace.dependencies]` entry
/// a member inherits, and a comment naming the feature fails it for nothing. `cargo tree
/// --format {f}` prints the features Cargo resolved, after all of those are applied.
///
/// # What it covers
///
/// For the crate itself, each feature set selects exactly what the declared graph says.
/// For every other member, each selectable feature set is resolved over normal, build
/// and dev edges on every target. Cargo features are additive, so `--all-features`
/// already dominates every combination; the per-feature sets keep a failure naming the
/// feature that forwards. `cargo test --workspace` unifies features across members, so
/// the workspace default build is checked too.
#[test]
fn no_shipping_feature_forwards_the_mixed_transfer_rehearsal() {
    let crate_features = |flags: &[&str]| {
        let resolved = resolved_experimental_features(Some("synth_engine_v2"), flags);
        assert_eq!(
            resolved.len(),
            1,
            "the crate resolves as one node under {flags:?}: {resolved:?}"
        );
        resolved.into_iter().next().unwrap_or_default()
    };
    let owned = |features: &[&str]| -> Vec<String> {
        features
            .iter()
            .map(|feature| (*feature).to_owned())
            .collect()
    };

    assert_eq!(
        crate_features(&[]),
        owned(&["default", REHEARSAL_PREREQUISITE]),
        "the default build must not carry the rehearsal"
    );
    assert_eq!(
        crate_features(&["--no-default-features", "--features", REHEARSAL_FEATURE]),
        owned(&[REHEARSAL_FEATURE, REHEARSAL_PREREQUISITE]),
        "the rehearsal must switch on its prerequisite and nothing else"
    );
    for feature in declared_features("synth_engine_v2") {
        if feature == REHEARSAL_FEATURE {
            continue;
        }
        let resolved = crate_features(&["--no-default-features", "--features", &feature]);
        assert!(
            !resolved.iter().any(|enabled| enabled == REHEARSAL_FEATURE),
            "feature `{feature}` of the crate forwards the rehearsal: {resolved:?}"
        );
    }

    let workspace = resolved_experimental_features(None, &[]);
    assert!(
        !workspace.is_empty(),
        "the workspace build must resolve the crate for this check to mean anything"
    );
    assert!(
        workspace
            .iter()
            .all(|features| !features.iter().any(|enabled| enabled == REHEARSAL_FEATURE)),
        "the unified workspace build carries the rehearsal: {workspace:?}"
    );

    let members = workspace_members();
    assert!(
        members.iter().any(|member| member == MEASUREMENT_CONSUMER),
        "the workspace member list must include `{MEASUREMENT_CONSUMER}`: {members:?}"
    );
    // The project exception reaches only its existing development edge. All
    // features and targets must retain a headless normal/build model closure.
    let project = repo_root().join("crates/synth_project_v2/Cargo.toml");
    let graph = serialization_graph(&project, "normal,build", false);
    assert_headless_serialization_graph(&graph, PROJECT_CONFORMANCE_CONSUMER);
    let mut reached = false;
    for member in members.iter().filter(|member| *member != "synth_engine_v2") {
        for set in feature_sets(member) {
            let flags: Vec<&str> = set.iter().map(String::as_str).collect();
            let resolved = resolved_experimental_features(Some(member), &flags);
            reached |= !resolved.is_empty();
            let selects = |feature| {
                flags.contains(&"--all-features")
                    || flags.windows(2).any(|pair| pair == ["--features", feature])
            };
            let approved = (member == MEASUREMENT_CONSUMER && selects(MIXED_APP_FEATURE_NAME))
                || (member == PROJECT_CONFORMANCE_CONSUMER
                    && selects(PROJECT_MIXED_CONFORMANCE_FEATURE));
            assert!(
                resolved.iter().all(|features| {
                    features.iter().any(|enabled| enabled == REHEARSAL_FEATURE) == approved
                }),
                "`{member}` with {flags:?} violates ADR-0088's exact forwarding boundary: {resolved:?}"
            );
            if approved {
                assert!(
                    !resolved.is_empty(),
                    "the approved route must reach the crate"
                );
            }
        }
    }
    assert!(
        reached,
        "no member reached the crate under any feature set, so the member check is vacuous"
    );
}

/// Authored `.rs` files under a crate directory, excluding Cargo build output.
fn rust_sources(root: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    let mut stack = vec![root.to_path_buf()];
    while let Some(directory) = stack.pop() {
        let Ok(entries) = std::fs::read_dir(&directory) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                if path.file_name().is_some_and(|name| name != "target") {
                    stack.push(path);
                }
            } else if path.extension().is_some_and(|ext| ext == "rs") {
                out.push(path);
            }
        }
    }
    out
}

/// The dependency names in a manifest's `[dependencies]` table.
///
/// Only that table: `edition.workspace = true` is a package key, not a
/// dependency, and a scan over the whole file cannot tell them apart. Distinct
/// from [`names_the_crate`], which asks whether one specific crate is reached
/// by any table of a kind; this one enumerates a single table's entries so the
/// allowlist below can be checked against them.
fn dependency_names(manifest: &str) -> Vec<String> {
    let mut names = Vec::new();
    let mut inside = false;
    for line in manifest.lines() {
        let line = line.trim();
        if line.starts_with('[') {
            inside = line == "[dependencies]";
            continue;
        }
        if !inside || line.is_empty() || line.starts_with('#') {
            continue;
        }
        if let Some((key, _)) = line.split_once('=') {
            names.push(key.trim().to_owned());
        }
    }
    names
}

#[test]
fn the_experimental_crate_reaches_nothing_the_work_list_forbids() {
    let manifest = read(&repo_root().join("crates/synth_engine_v2/Cargo.toml"));
    let dependencies = dependency_names(&manifest);
    assert!(
        !dependencies.is_empty(),
        "no `[dependencies]` table was found, so this check would pass vacuously"
    );

    // The Phase 1 work list fixes the surface: `synth_core` for existing domain
    // newtypes, selected DSP kernels or module implementations, and no GUI, MCP, OSC,
    // CPAL, filesystem, or project-loading dependency. `thiserror` is the repository's
    // mandated error-derive crate.
    // P07-S005 adds the off-thread compiler named by Phase 7; its closure is system-library-free.
    let allowed = [
        "synth_core",
        "synth_dsp",
        "synth_modules",
        "synth_script",
        "thiserror",
    ];
    for name in &dependencies {
        assert!(
            allowed.contains(&name.as_str()),
            "`{name}` is not on this crate's dependency allowlist; widening the surface is a \
             deliberate change to the Phase 1 work list, not a manifest edit"
        );
    }

    // Named explicitly as well as excluded by the allowlist, so the failure message says
    // *why* rather than only that the name is unfamiliar.
    for forbidden in [
        "egui",
        "eframe",
        "cpal",
        "midir",
        "rmcp",
        "rosc",
        "tokio",
        "axum",
        "hound",
        "zip",
        "dirs",
        "synth_engine",
        "synth_mcp",
        "synth_osc",
        "synth_sequencer",
        "pertylizer",
    ] {
        assert!(
            !dependencies.iter().any(|name| name == forbidden),
            "the experimental crate must not depend on {forbidden}: the renderer cannot query a \
             device, a protocol, a project, or a file"
        );
    }
}

#[test]
fn line_leading_path_attributes_in_the_experimental_crate_stay_in_its_package() {
    let root = repo_root().join("crates/synth_engine_v2");
    let canonical_root = std::fs::canonicalize(&root).expect("experimental crate exists");
    let mut checked = 0;
    for source in rust_sources(&root) {
        let body = read(&source);
        for line in body.lines() {
            let Some(attribute) = line.trim().strip_prefix("#[path") else {
                continue;
            };
            checked += 1;
            let (_, quoted) = attribute
                .split_once('"')
                .expect("path attribute has an opening quote");
            let (relative, _) = quoted
                .split_once('"')
                .expect("path attribute has a closing quote");
            let target = source
                .parent()
                .expect("Rust source has a parent")
                .join(relative);
            let canonical_target = std::fs::canonicalize(&target)
                .unwrap_or_else(|error| panic!("{}: {error}", target.display()));
            assert!(
                canonical_target.starts_with(&canonical_root),
                "{} includes source outside synth_engine_v2: {}",
                source.display(),
                canonical_target.display()
            );
        }
    }
    assert!(checked > 0, "no line-leading path attributes were checked");
}

#[test]
fn the_workspace_lists_the_crate_as_a_member() {
    // Otherwise none of these tests run, and a green build would mean nothing.
    let workspace = read(&repo_root().join("Cargo.toml"));
    assert!(
        workspace.contains("\"crates/synth_engine_v2\""),
        "the workspace must list the crate, or `cargo test --workspace` skips it entirely"
    );
}

/// Named V1 test oracle only: resolved normal/build edges and direct source
/// spellings are checked separately. This does not prove indirect test-module
/// reachability or make the harness a shipping V1 dependency.
#[test]
fn project_legacy_oracle_is_dev_only_and_named_by_conformance_tests() {
    const DECLARATION: &str = r#"synth_sequencer = { path = "../synth_sequencer" }"#;
    let consumer = repo_root().join("crates/synth_project_v2");
    let manifest = read(&consumer.join("Cargo.toml"));
    assert_eq!(
        manifest.matches("synth_sequencer").count(),
        2,
        "one exact key/path declaration only"
    );
    let mut section = "";
    let mut declarations = 0;
    for line in manifest.lines().map(str::trim) {
        if line.starts_with('[') && line.ends_with(']') {
            section = line;
        }
        if line == DECLARATION {
            assert_eq!(section, "[dev-dependencies]");
            declarations += 1;
        }
    }
    assert_eq!(declarations, 1);
    let mut named: Vec<_> = rust_sources(&consumer)
        .into_iter()
        .filter(|path| read(path).contains("synth_sequencer"))
        .map(|path| {
            path.strip_prefix(&consumer)
                .unwrap()
                .to_string_lossy()
                .replace('\\', "/")
        })
        .collect();
    named.sort();
    assert_eq!(
        named,
        [
            "tests/delay_semantic_audit.rs",
            "tests/mod_midi_request.rs",
            "tests/note_request_source_values.rs",
            "tests/support/owned_patch_note_corpus.rs",
            "tests/support/owned_patch_saved_joins.rs",
            "tests/support/owned_patch_saved_passes.rs"
        ]
    );
    let cargo = std::env::var("CARGO").unwrap_or_else(|_| "cargo".into());
    let output = std::process::Command::new(cargo)
        .args([
            "tree",
            "--locked",
            "--package",
            "synth_project_v2",
            "--edges",
            "normal,build",
            "--target",
            "all",
            "--all-features",
            "--prefix",
            "none",
            "--format",
            "{p}",
            "--color",
            "never",
        ])
        .current_dir(repo_root())
        .output()
        .expect("cargo resolves Project's dependency kinds");
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let tree = String::from_utf8(output.stdout).unwrap();
    let names: std::collections::BTreeSet<_> = tree
        .lines()
        .filter_map(|line| line.split_whitespace().next())
        .collect();
    for required in ["synth_project_v2", "synth_core", "synth_script"] {
        assert!(
            names.contains(required),
            "resolved dependency tree omitted {required}: {tree}"
        );
    }
    for forbidden in [
        "synth_sequencer",
        "synth_modules",
        "synth_dsp",
        "synth_sampler",
    ] {
        assert!(
            !names.contains(forbidden),
            "V1 package {forbidden} reaches normal authoring through a feature, target or build edge: {tree}"
        );
    }
}

#[test]
fn project_native_value_oracle_is_test_only_and_named_by_conformance_consumers() {
    let consumer = repo_root().join("crates/synth_project_v2");
    let manifest = read(&consumer.join("Cargo.toml"));
    assert_eq!(manifest.matches("synth_modules").count(), 2);
    let mut section = "";
    let mut declarations = 0;
    for line in manifest.lines().map(str::trim) {
        if line.starts_with('[') && line.ends_with(']') {
            section = line;
        }
        if line == r#"synth_modules = { path = "../synth_modules" }"# {
            assert_eq!(section, "[dev-dependencies]");
            declarations += 1;
        }
    }
    assert_eq!(declarations, 1);
    let mut named: Vec<_> = rust_sources(&consumer)
        .into_iter()
        .filter(|path| read(path).contains("synth_modules"))
        .map(|path| {
            path.strip_prefix(&consumer)
                .unwrap()
                .to_string_lossy()
                .replace('\\', "/")
        })
        .collect();
    named.sort();
    assert_eq!(
        named,
        [
            "tests/native_parameter_values.rs",
            "tests/support/owned_patch_cases.rs",
            "tests/support/owned_patch_matrix_contract.rs",
            "tests/support/owned_patch_modulation.rs",
            "tests/support/owned_patch_modulation_original.rs"
        ]
    );
    let matrix_includes: Vec<_> = rust_sources(&consumer)
        .into_iter()
        .filter(|path| read(path).contains("support/owned_patch_matrix_contract.rs"))
        .map(|path| path.strip_prefix(&consumer).unwrap().to_path_buf())
        .collect();
    assert_eq!(
        matrix_includes,
        [std::path::PathBuf::from(
            "src/authoring/saved_parameters/matrix.rs"
        )]
    );
    assert!(read(&consumer.join("src/authoring/saved_parameters/matrix.rs"))
        .contains("#[cfg(test)]\n#[path = \"../../../tests/support/owned_patch_matrix_contract.rs\"]\nmod tests;"));
    let includes: Vec<_> = rust_sources(&consumer)
        .into_iter()
        .filter(|path| read(path).contains("support/owned_patch_cases.rs"))
        .map(|path| path.strip_prefix(&consumer).unwrap().to_path_buf())
        .collect();
    assert_eq!(
        includes,
        [std::path::PathBuf::from("tests/sampler_runtime_bridge.rs")]
    );
    assert!(
        read(&consumer.join("tests/sampler_runtime_bridge.rs"))
            .contains("#[path = \"support/owned_patch_cases.rs\"]\nmod owned_patch_cases;")
    );
}

#[test]
fn application_saved_value_project_consumer_is_dev_only_under_every_feature_and_target() {
    let application = repo_root().join("crates/pertylizer");
    let manifest = read(&application.join("Cargo.toml"));
    assert_eq!(manifest.matches("synth_project_v2").count(), 2);
    let mut section = "";
    let mut declarations = 0;
    for line in manifest.lines().map(str::trim) {
        if line.starts_with('[') && line.ends_with(']') {
            section = line;
        }
        if line == r#"synth_project_v2 = { path = "../synth_project_v2" }"# {
            assert_eq!(section, "[dev-dependencies]");
            declarations += 1;
        }
    }
    assert_eq!(declarations, 1);
    let mut sources: Vec<_> = rust_sources(&application)
        .into_iter()
        .filter(|path| read(path).contains("synth_project_v2"))
        .map(|path| {
            path.strip_prefix(&application)
                .unwrap()
                .to_string_lossy()
                .replace('\\', "/")
        })
        .collect();
    sources.sort();
    assert_eq!(
        sources,
        [
            "tests/native_project_parameters.rs",
            "tests/support/application_operation_adapters.rs",
            "tests/support/application_v2_coexistence.rs",
            "tests/support/canonical_save.rs",
            "tests/support/fresh_legacy_open.rs",
            "tests/support/legacy_editor_groups.rs",
            "tests/support/mod_grid_reference_import.rs",
            "tests/support/mod_grid_sampler_import.rs"
        ]
    );
    let save_includes: Vec<_> = rust_sources(&application)
        .into_iter()
        .filter(|path| read(path).contains("#[path = \"canonical_save.rs\"]"))
        .map(|path| path.strip_prefix(&application).unwrap().to_path_buf())
        .collect();
    assert_eq!(
        save_includes,
        [std::path::PathBuf::from(
            "tests/support/application_v2_coexistence.rs"
        )]
    );
    for support in [
        "application_operation_adapters.rs",
        "application_v2_coexistence.rs",
        "fresh_legacy_open.rs",
        "mod_grid_reference_import.rs",
        "mod_grid_sampler_import.rs",
    ] {
        let include = format!("support/{support}");
        let includes: Vec<_> = rust_sources(&application)
            .into_iter()
            .filter(|path| read(path).contains(&include))
            .map(|path| path.strip_prefix(&application).unwrap().to_path_buf())
            .collect();
        assert_eq!(
            includes,
            [std::path::PathBuf::from(
                "tests/native_project_parameters.rs"
            )]
        );
    }
    let group_include = "/tests/support/legacy_editor_groups.rs";
    let group_includes: Vec<_> = rust_sources(&application)
        .into_iter()
        .filter(|path| read(path).contains(group_include))
        .map(|path| path.strip_prefix(&application).unwrap().to_path_buf())
        .collect();
    assert_eq!(
        group_includes,
        [std::path::PathBuf::from(
            "tests/support/fresh_legacy_open.rs"
        )]
    );
    let dependents = |edges| {
        let cargo = std::env::var("CARGO").unwrap_or_else(|_| "cargo".into());
        let output = std::process::Command::new(cargo)
            .args([
                "tree",
                "--locked",
                "--workspace",
                "--all-features",
                "--target",
                "all",
                "--invert",
                "synth_project_v2",
                "--edges",
                edges,
                "--prefix",
                "none",
                "--format",
                "{p}",
                "--color",
                "never",
            ])
            .current_dir(repo_root())
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        let text = String::from_utf8(output.stdout).unwrap();
        let mut packages: std::collections::BTreeSet<_> = text
            .lines()
            .filter(|line| !line.starts_with('['))
            .filter_map(|line| line.split_whitespace().next())
            .map(str::to_owned)
            .collect();
        assert!(
            packages.remove("synth_project_v2"),
            "missing positive root control: {text}"
        );
        packages
    };
    assert!(dependents("normal,build").is_empty());
    assert_eq!(
        dependents("normal,build,dev"),
        ["pertylizer".to_owned()].into_iter().collect()
    );
}

fn serialization_graph(
    manifest: &Path,
    edges: &str,
    workspace: bool,
) -> std::collections::BTreeSet<(String, String)> {
    let cargo = std::env::var("CARGO").unwrap_or_else(|_| "cargo".into());
    let mut command = std::process::Command::new(cargo);
    command
        .args(["tree", "--locked", "--manifest-path"])
        .arg(manifest)
        .args([
            "--edges",
            edges,
            "--all-features",
            "--target",
            "all",
            "--prefix",
            "none",
            "--format",
            "{p}",
            "--color",
            "never",
        ]);
    if workspace {
        command.arg("--workspace");
    }
    let output = command
        .current_dir(repo_root())
        .output()
        .expect("Cargo resolves the independent consumer");
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let stdout = String::from_utf8(output.stdout).unwrap();
    let packages: std::collections::BTreeSet<_> = stdout
        .lines()
        .filter_map(|line| {
            let mut fields = line.split_whitespace();
            let name = fields.next()?;
            let version = fields.next()?;
            assert!(
                version.starts_with('v'),
                "unexpected dependency output: {line}"
            );
            Some((name.to_owned(), version.to_owned()))
        })
        .collect();
    assert!(
        !packages.is_empty(),
        "resolved dependency output cannot be empty"
    );
    packages
}
fn assert_headless_serialization_graph(
    packages: &std::collections::BTreeSet<(String, String)>,
    root: &str,
) {
    let names: std::collections::BTreeSet<_> =
        packages.iter().map(|(name, _)| name.as_str()).collect();
    for expected in [
        root,
        "synth_project_v2",
        "synth_core",
        "synth_script",
        "serde_json",
    ] {
        assert!(
            names.contains(expected),
            "missing positive dependency control {expected}: {packages:?}"
        );
    }
    for forbidden in [
        "pertylizer",
        "synth_engine",
        "synth_engine_v2",
        "synth_sequencer",
        "synth_mcp",
        "synth_osc",
        "synth_osc_protocol",
        "synth_modules",
        "synth_dsp",
        "synth_sampler",
        "eframe",
        "egui",
        "egui-winit",
        "egui-wgpu",
        "cpal",
        "midir",
        "winit",
        "tokio",
        "rmcp",
        "axum",
        "rosc",
        "egui_extras",
    ] {
        assert!(
            !names.contains(forbidden),
            "independent authoring serialization reaches {forbidden}: {packages:?}"
        );
    }
}

/// A separate Cargo root proves the consumer cannot borrow Project's dev oracles.
/// The type-closure review remains necessary: a graph check cannot find hidden
/// runtime holders supplied by std or by an otherwise permitted dependency.
#[test]
fn project_document_serializes_in_an_independent_normal_dependency_consumer() {
    let root = repo_root();
    let model = root.join("crates/synth_project_v2/Cargo.toml");
    let fixture =
        root.join("crates/synth_project_v2/tests/fixtures/serialization_probe/Cargo.toml");
    let model_graph = serialization_graph(&model, "normal,build", false);
    assert_headless_serialization_graph(&model_graph, "synth_project_v2");
    let graph = serialization_graph(&fixture, "normal,build,dev", false);
    assert_headless_serialization_graph(&graph, "project_serialization_probe");
    let workspace = serialization_graph(&root.join("Cargo.toml"), "normal,build,dev", true);
    for package in &graph {
        assert!(
            package.0 == "project_serialization_probe" || workspace.contains(package),
            "consumer resolved a different package/version from the workspace: {package:?}"
        );
    }
    let stdout = run_normal_consumer(&root, &fixture, "project-serialization-probe");
    for test in [
        "editor_surface::scope_instrument_identity_must_exist_as_an_instrument",
        "editor_surface::source_collection_order_does_not_change_instrument_scope_ownership",
        "editor_surface::required_version_and_closed_scope_refuse_old_or_ambiguous_input",
        "editor_surface::scope_graph_coverage_is_unique_across_graph_and_instrument_layouts",
        "editor_surface::instrument_scope_refuses_foreign_graphs_in_positions_members_and_exposed_ports",
        "editor_surface::complete_instrument_copy_keeps_one_fresh_mixed_group_and_owned_scope",
        "editor_surface::mixed_surface_roundtrip_preserves_one_group_and_all_presentation_intent",
        "editor_surface::partial_graph_or_layout_selection_refuses_without_allocating_in_live_owner",
        "editor_surface::independent_document_copy_remaps_mixed_scope_and_members_to_one_new_namespace",
        "tests::captured_authoring_serializes_after_its_asset_bank_is_destroyed",
        "tests::authored_words_are_data_and_unknown_runtime_fields_are_refused",
        "automation_only::automation_only_track_round_trips_real_control_without_audio_objects",
        "automation_only::automation_only_track_rejects_audio_fields_and_missing_target_entities",
        "automation_only::automation_only_target_edits_publish_without_allocating_audio_objects",
        "asset_boundaries::second_zone_preserves_instruments_and_editor_metadata",
        "asset_boundaries::overlapping_zone_order_is_authored_and_not_identity_order",
        "strict_json::legacy_note_scalar_rounding_matches_plain_serde_without_changing_native_decimal_rules",
        "asset_boundaries::authored_tuning_selectors_round_trip_after_derived_tables_are_dropped",
        "asset_boundaries::prepared_tuning_fields_and_missing_authored_references_are_refused",
        "strict_json::all_native_kinds_hidden_scripts_and_named_authoring_reload_through_public_json",
        "strict_json::every_populated_object_refuses_positional_sequences_including_named_payloads",
        "strict_json::every_source_object_rejects_duplicate_and_escaped_equivalent_keys_before_typed_decode",
        "strict_json::raw_scalar_lexemes_seed_ids_and_inert_text_keep_existing_meaning",
        "strict_json::exact_byte_and_container_depth_limits_refuse_before_unqualified_admission",
        "strict_json::whole_root_assets_and_references_validate_before_explicit_live_publication",
        "strict_json::generic_dto_traits_remain_separate_and_raw_note_reparse_is_guarded",
        "instrument_ownership::actual_copy_owns_remapped_patch_channel_and_layouts",
        "instrument_ownership::shared_track_controls_and_automation_survive_copy_edit_and_reload",
        "sample_map_editor::one_and_two_zone_views_borrow_the_same_model_and_selection_follows_identity",
        "sample_map_editor::stale_frames_and_equal_ids_in_another_open_lifetime_cannot_select_a_zone",
        "sample_map_editor::editor_requests_check_map_membership_order_and_actual_pcm_bounds",
        "sample_map_editor::waveform_uses_current_binding_and_a_single_immutable_lease_outlives_the_capture",
        "sample_map_editor::changing_map_context_or_removing_the_map_clears_selection_without_reusing_ids",
        "reusable_sources::reusable_sources_share_explicit_contexts_and_survive_context_removal",
        "reusable_sources::track_rebinding_never_guesses_a_replacement_node_for_reusable_sources",
        "reusable_sources::reusable_source_schemas_refuse_concrete_owner_fields_and_foreign_slots",
        "parameter_reference_audit::every_parameter_target_preserves_active_and_retired_script_ids",
        "parameter_reference_audit::every_bound_target_rejects_native_names_and_unreserved_script_ids",
        "parameter_reference_audit::unbound_script_intent_is_checked_on_each_explicit_binding",
        "parameter_reference_audit::independent_copy_remaps_script_owners_and_retains_local_parameter_ids",
        "parameter_reference_audit::old_string_parameter_fields_fail_in_every_persisted_target_family",
        "parameter_reference_audit::script_ids_are_validated_against_the_explicit_owner_and_failed_publication_is_atomic",
    ] {
        assert!(
            stdout.contains(&format!("test {test} ... ok")),
            "constructive witness did not execute: {stdout}"
        );
    }
}

/// The native editor's GUI probe is separate from serialization's no-GUI root.
#[test]
fn native_sample_map_widget_uses_normal_project_data_without_an_engine() {
    let root = repo_root();
    let fixture =
        root.join("crates/synth_project_v2/tests/fixtures/sample_map_editor_probe/Cargo.toml");
    let graph = serialization_graph(&fixture, "normal,build,dev", false);
    let names: std::collections::BTreeSet<_> =
        graph.iter().map(|(name, _)| name.as_str()).collect();
    for expected in [
        "sample_map_editor_probe",
        "synth_project_v2",
        "synth_core",
        "egui",
    ] {
        assert!(
            names.contains(expected),
            "GUI witness lacks its actual normal dependency {expected}"
        );
    }
    for forbidden in [
        "synth_engine",
        "synth_engine_v2",
        "pertylizer",
        "eframe",
        "winit",
        "cpal",
        "alsa",
        "alsa-sys",
        "jack",
        "jack-sys",
        "midir",
    ] {
        assert!(
            !names.contains(forbidden),
            "GUI witness reaches engine/window/device dependency {forbidden}"
        );
    }
    let workspace = serialization_graph(&root.join("Cargo.toml"), "normal,build,dev", true);
    for package in &graph {
        assert!(
            package.0 == "sample_map_editor_probe" || workspace.contains(package),
            "GUI consumer resolved a different package/version: {package:?}"
        );
    }
    let stdout = run_normal_consumer(&root, &fixture, "sample-map-editor-probe");
    for name in [
        "tests::actual_widget_adds_a_second_zone_without_changing_any_model_or_sampler_reference",
        "tests::actual_widget_selection_survives_reorder_and_clears_after_its_zone_is_removed",
        "tests::stale_widget_request_is_refused_by_the_real_publication_owner",
    ] {
        assert!(
            stdout.contains(&format!("test {name} ... ok")),
            "widget witness did not execute: {stdout}"
        );
    }
}

fn run_normal_consumer(root: &Path, fixture: &Path, target_name: &str) -> String {
    let cargo = std::env::var("CARGO").unwrap_or_else(|_| "cargo".into());
    let target = std::env::var_os("CARGO_TARGET_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| root.join("target"));
    let target = if target.is_absolute() {
        target
    } else {
        root.join(target)
    }
    .join(target_name);
    let formatted = std::process::Command::new(&cargo)
        .args(["fmt", "--manifest-path"])
        .arg(fixture)
        .arg("--check")
        .current_dir(root)
        .output()
        .expect("consumer rustfmt runs");
    assert!(
        formatted.status.success(),
        "{}{}",
        String::from_utf8_lossy(&formatted.stdout),
        String::from_utf8_lossy(&formatted.stderr)
    );
    let output = std::process::Command::new(cargo)
        .args(["test", "--locked", "--offline", "--manifest-path"])
        .arg(fixture)
        .args(["--all-targets", "--color", "never"])
        .env("CARGO_TARGET_DIR", target)
        .current_dir(root)
        .output()
        .expect("normal-dependency consumer runs");
    assert!(
        output.status.success(),
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8(output.stdout).unwrap()
}
